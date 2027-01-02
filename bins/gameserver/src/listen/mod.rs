use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use jx_data::DataRoot;
use jx_role::net::{read_line_capped, wire, Wire};
use jx_role::{
    ClientError, GoddessClient, GsToBishop, ItemData, MagicLineData, QuickPotionRef, RoleData,
    SkillData, SkillStateData, EQUIP_SLOTS, SCHEMA_VERSION,
};

use crate::bishop_link::{spawn_bishop_link, PendingTicket};

use crate::combat::{
    apply_deadly_strike, build_npcs, damage_roll, scene_dist, tick_npcs, NpcDeathEvent,
    NpcGoldTemplateTable, NpcInstance, NpcState, NpcTemplateTable,
};
use crate::item::{
    GroundItem, GroundKind, ItemCatalog, ItemInstance, MagicLine, PotionTemplate,
    EQUIP_SLOT_COUNT, ITEM_GENRE_MAGIC, ITEM_GENRE_MEDICINE, ITEM_GENRE_TOWNPORTAL,
};
use crate::late_maps::{ByMap, CellKey, LateMaps, Lookup, SafeCells};
use crate::lua_vm::{LuaDialog, ScriptOutcome, ScriptPlayerView};
use crate::map_rules::MapRules;
use crate::module::{Modules, WorldData};
use crate::player::{
    AbradeKind, CharacterStats, MoveState, PlayerSkill, PlayerTables, SkillDef, SkillStateEntry, StatKind,
};
use crate::map_names::MapNames;
use crate::region::LoadedMap;
use crate::world::WorldSlot;

const TICK: Duration = Duration::from_micros(1_000_000 / 18);

pub(crate) enum ActiveDialog {
    Module(crate::module::ModuleDialog),
    Talk {
        script: String,
        pages: Vec<String>,
        cursor: usize,
        callback: String,
    },
    Select {
        script: String,
        options: Vec<(String, String)>,
    },
    GiveItem {
        script: String,
        ok_cb: String,
    },
    AskNumber {
        script: String,
        callback: String,
        min: i32,
        max: i32,
    },
}

/// Ephemeral admin-only runtime flags set via `Công cụ thử` (`test_tool flag ...`).
/// Never persisted to Goddess/RoleDB; automatically cleared when a new session enters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DevFlags {
    pub god: bool,
    pub one_hit: bool,
    pub no_mana: bool,
    pub no_cd: bool,
}

pub(crate) struct Role {
    pub name: String,
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub stats: CharacterStats,
    pub stat_dirty: bool,
    pub inv_dirty: bool,
    pub last_combat_tick: u64,
    pub last_trap_id: u32,
    pub dialog: Option<ActiveDialog>,
    pub pending_events: Vec<String>,
    pub pending_msgs: Vec<String>,
    pub pending_warp: Option<(i32, i32, i32)>,
    /// Active StoreBox session opened via NPC/Object `OpenBox()` at `(world, x, y)`.
    pub open_box_at: Option<(i32, i32, i32)>,
    /// Active NPC Shop session opened via NPC `Sale()` at `(world, x, y)`.
    pub open_shop_at: Option<(i32, i32, i32)>,
    /// Active `shop_id` from `buysell.txt` for the currently open NPC shop (`0` if none).
    pub open_shop_id: i32,
    /// Active Kỳ Trân Các session (only allowed while `fight_state == 0`).
    pub open_ktc: bool,
    /// Active toggleable aura skill (`(skill_id, level)`) toggled via `cast <sid>` when `is_aura` is set in `Skills.txt`.
    pub active_aura: Option<(u16, i32)>,
    /// Shared combat status (curses, poison DoT, slow, stun) mirroring `NpcInstance`.
    pub status: crate::combat::CombatStatus,
    /// Anti-cheat timing for movement (server wall clock).
    pub last_move_at: Option<Instant>,
    /// Simulation frame (`world.frames`, 18 FPS) when the current attack/cast action ends
    /// (`KNpc::DoOrdinSkill` `0x0809c160` / `m_Frames.nTotalFrame`). Shared across skill switches.
    pub action_ready_frame: u64,
    /// Per-skill next allowed cast frame (`KSkillList::m_Skills[i].NextCastTime`).
    /// `KSkillList::CheckCD` (`0x080fc600`) rejects when `now < NextCastTime`.
    pub skill_next_cast_frame: HashMap<u16, u64>,
    pub last_chat_tick: Option<u64>,
    /// Last frame (18 FPS) `viewequip` succeeded (`KPlayer::m_nViewEquipTime`, cooldown > 29 frames).
    pub last_view_equip_frame: Option<u64>,
    /// `KPlayerMenuState::m_nState` (0=normal, 1=team open, 2=trade open, 3=trading).
    pub menu_state: u8,
    /// Trade-open banner text shown overhead (`<= 255` bytes).
    pub trade_banner: String,
    /// Bitmask of muted chat channels (`KPlayerChat::SetTakeChannel` `0x081de750`).
    /// Bit 0=near, 1=world, 2=team, 3=faction, 4=whisper, 5=tong. `system` is never mutable.
    pub muted_channels: u32,
    /// Unix timestamp (seconds) when the player last switched from Luyện công (`0`) to PK (`1|2`).
    pub pk_switch_at: Option<u64>,
    /// Cừu sát (`KPlayerPK` enmity state). Not saved.
    pub revenge: Option<crate::pk::Revenge>,
    /// Facing direction (`0..=7`, matching client `dir8_from_screen`).
    pub dir: u8,
    /// Last pushed `status_flags` (bit 0 = poison, bit 1 = slow, bit 2 = stun).
    pub last_pushed_sflags: u8,
    /// FNV-1a 64-bit hash of the last quest guide payload pushed to the client.
    pub last_quest_hash: u64,
    /// Party id from `World.teams` (0 = no party). Set only by `team::apply`.
    pub team_id: u32,
    /// True for addon-managed simbot roles (never saved to `goddess` or `bishop`).
    pub is_simbot: bool,
    /// Ephemeral admin-only combat flags from `Công cụ thử`. Never saved.
    pub dev_flags: DevFlags,
}

impl Role {
    /// Checks shared character action cadence (`KNpc::DoSkill` `m_eDoing == do_skill`)
    /// and per-skill cooldown (`KSkillList::CheckCD` `0x080fc600`: `dwTime < NextCastTime`).
    /// Allows casting when `now == action_ready_frame` and `now == NextCastTime`.
    pub fn check_skill_cadence(&self, skill_id: u16, now: u64) -> Result<(), &'static str> {
        if self.dev_flags.no_cd {
            return Ok(());
        }
        if now < self.action_ready_frame {
            return Err("too_fast");
        }
        if self
            .skill_next_cast_frame
            .get(&skill_id)
            .is_some_and(|&next| now < next)
        {
            return Err("cooldown");
        }
        Ok(())
    }

    pub fn can_pay_skill_cost(&self, cost_type: u8, cost: i32) -> bool {
        self.dev_flags.no_mana || self.stats.can_pay_skill_cost(cost_type, cost)
    }

    pub fn try_pay_skill_cost(&mut self, cost_type: u8, cost: i32) -> bool {
        self.dev_flags.no_mana || self.stats.try_pay_skill_cost(cost_type, cost)
    }

    /// Effective action cycle in 18 FPS frames, including active `castspeed_v` curses
    /// (`KNpcAttribModify::CastSpeedV` `0x080ae680` / `KNpc::DoMagic` `0x08096e80`).
    pub fn action_frames(&self, tables: &PlayerTables, skill_id: u16, now: u64) -> i32 {
        self.stats
            .action_frames_with_curse(tables, skill_id, self.status.curse_cast_speed_v(now))
    }

    /// Effective action cycle in milliseconds, including active `castspeed_v` curses.
    pub fn attack_interval_ms(&self, tables: &PlayerTables, skill_id: u16, now: u64) -> u128 {
        self.stats
            .attack_interval_ms_with_curse(tables, skill_id, self.status.curse_cast_speed_v(now))
    }

    /// Commits action cadence (`nTotalFrame`) and per-skill cooldown (`TimePerCast` /
    /// `TimePerCastOnHorse`) on the 18 FPS simulation clock (`KNpc::DoOrdinSkill` `0x0809c160`,
    /// `KNpc::SetNextSkillCastTime` `0x0809b720`, `KSkillList::SetNextCastTime` `0x080fc780`).
    ///
    /// Must only be called AFTER all zone/target/weapon/horse/range/cost checks succeed.
    pub fn commit_skill_timers(&mut self, tables: &PlayerTables, skill_id: u16, now: u64) {
        if self.dev_flags.no_cd {
            return;
        }
        let action_frames = self.action_frames(tables, skill_id, now).max(0) as u64;
        self.action_ready_frame = now.saturating_add(action_frames);
        let delay = self.stats.skill_delay_frames(tables, skill_id);
        if delay > 0 {
            self.skill_next_cast_frame
                .insert(skill_id, now.saturating_add(delay as u64));
        } else {
            self.skill_next_cast_frame.remove(&skill_id);
        }
    }

    #[cfg(test)]
    pub fn reset_action_timers(&mut self) {
        self.action_ready_frame = 0;
        self.skill_next_cast_frame.clear();
    }
}

pub(crate) fn role_status_flags(role: &Role, now: u64) -> u8 {
    let mut flags = 0u8;
    if role.status.poison_ticks > 0 {
        flags |= 1;
    }
    if now < role.status.slow_until {
        flags |= 2;
    }
    if now < role.status.stun_until {
        flags |= 4;
    }
    flags
}

pub(crate) fn active_visual_state_ids(role: &Role, tables: &PlayerTables, now: u64) -> Vec<u16> {
    let mut ids = role.status.active_curse_state_ids(now);
    // `Status50` (`\spr\skill\补充\mag_spe_眩晕.spr`, Head, Loop) — authentic stun graphic.
    if now < role.status.stun_until && !ids.contains(&50) {
        ids.push(50);
    }
    for s in &role.stats.skill_states {
        if s.remaining_frames <= 0 {
            continue;
        }
        if let Some(def) = tables.skill_def(s.skill_id) {
            if def.state_special_id > 0 && !ids.contains(&def.state_special_id) {
                ids.push(def.state_special_id);
            }
        }
    }
    if let Some((aura_sid, _)) = role.active_aura {
        if let Some(def) = tables.skill_def(aura_sid) {
            if def.state_special_id > 0 && !ids.contains(&def.state_special_id) {
                ids.push(def.state_special_id);
            }
        }
    }
    ids.sort_unstable();
    ids
}

pub(crate) fn format_curses_field(ids: &[u16]) -> String {
    if ids.is_empty() {
        "none".to_string()
    } else {
        ids.iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }
}

pub(crate) fn push_to_account(world: &World, acct: &str, line: &str) {
    let session_id = {
        let accounts = world.accounts.lock().expect("accounts");
        accounts.get(acct).and_then(|a| a.active_session)
    };
    let Some(sid) = session_id else { return };
    let sender = {
        let txs = world.push_txs.lock().expect("push_txs");
        txs.get(&sid).cloned()
    };
    if let Some(tx) = sender {
        let _ = tx.send(line.to_string());
    }
}

pub(crate) fn broadcast_all_online(world: &World, line: &str) {
    let sids: Vec<u64> = {
        let accounts = world.accounts.lock().expect("accounts");
        let mut seen = HashSet::new();
        accounts
            .values()
            .filter_map(|a| a.active_session)
            .filter(|&sid| seen.insert(sid))
            .collect()
    };
    let senders: Vec<_> = {
        let txs = world.push_txs.lock().expect("push_txs");
        sids.into_iter().filter_map(|sid| txs.get(&sid).cloned()).collect()
    };
    for tx in senders {
        let _ = tx.send(line.to_string());
    }
}

/// Sends `line` only to online players currently on `world_id` (SubWorld).
pub(crate) fn broadcast_world(world: &World, world_id: i32, line: &str) {
    let sids: Vec<u64> = {
        let accounts = world.accounts.lock().expect("accounts");
        let mut seen = HashSet::new();
        accounts
            .values()
            .filter(|a| a.role.as_ref().is_some_and(|r| r.world == world_id))
            .filter_map(|a| a.active_session)
            .filter(|&sid| seen.insert(sid))
            .collect()
    };
    let senders: Vec<_> = {
        let txs = world.push_txs.lock().expect("push_txs");
        sids.into_iter().filter_map(|sid| txs.get(&sid).cloned()).collect()
    };
    for tx in senders {
        let _ = tx.send(line.to_string());
    }
}

/// Broadcasts a plain global news message via the `#275` `LuaAddGlobalNews` (`0x081325c0`) path:
/// capped at 300 UTF-8 bytes and delivered as `news 0 <msg>\n` to every online player.
pub(crate) fn broadcast_global_news(world: &World, msg: &str) {
    let cleaned = msg.replace(['\r', '\n'], " ");
    if cleaned.trim().is_empty() {
        return;
    }
    let capped = crate::lua_vm::truncate_utf8_bytes(&cleaned, 300);
    broadcast_all_online(world, &format!("news 0 {capped}\n"));
}

/// Forwards every `BroadcastOp` emitted by a Lua script to all online players (or its SubWorld).
pub(crate) fn broadcast_script_ops(world: &World, broadcasts: &[crate::lua_vm::BroadcastOp]) {
    for op in broadcasts {
        match op {
            crate::lua_vm::BroadcastOp::SystemInfo { msg } => {
                broadcast_all_online(world, &format!("msg {}\n", msg.replace(['\r', '\n'], " ")));
            }
            crate::lua_vm::BroadcastOp::GlobalNews { msg } => {
                broadcast_all_online(world, &format!("news 0 {}\n", msg.replace(['\r', '\n'], " ")));
            }
            crate::lua_vm::BroadcastOp::GlobalCountNews { msg, count } => {
                broadcast_all_online(
                    world,
                    &format!("news 1 {count} {}\n", msg.replace(['\r', '\n'], " ")),
                );
            }
            crate::lua_vm::BroadcastOp::LocalNews { world_id, msg } => {
                broadcast_world(
                    world,
                    *world_id,
                    &format!("news 0 {}\n", msg.replace(['\r', '\n'], " ")),
                );
            }
            crate::lua_vm::BroadcastOp::LocalCountNews { world_id, msg, count } => {
                broadcast_world(
                    world,
                    *world_id,
                    &format!("news 1 {count} {}\n", msg.replace(['\r', '\n'], " ")),
                );
            }
            crate::lua_vm::BroadcastOp::LocalTimeNews { world_id, msg, secs } => {
                broadcast_world(
                    world,
                    *world_id,
                    &format!("news 2 {secs} {}\n", msg.replace(['\r', '\n'], " ")),
                );
            }
        }
    }
}

pub(crate) fn boss_spawn_news_msg(world: &World, world_id: i32, boss_name: &str) -> String {
    let map_name = world.map_names.label(world_id);
    format!("Boss {boss_name} đã xuất hiện tại {map_name}!")
}

pub(crate) fn boss_death_news_msg(
    world: &World,
    world_id: i32,
    killer_name: &str,
    boss_name: &str,
) -> String {
    let map_name = world.map_names.label(world_id);
    format!("Đại hiệp {killer_name} tại {map_name} đã tiêu diệt thành công {boss_name}!")
}

/// Lua attributes of `def` at `level`.
fn skill_attribs_ordered(world: &World, def: &SkillDef, level: i32) -> Vec<(String, (i32, i32, i32))> {
    let script = def.lvl_set_script.replace('/', "\\");
    let root = world.root.lock().expect("root");
    crate::lua_vm::eval_skill_script_attribs_ordered(&root, &script, &def.lvl_settings, level)
}

fn skill_attribs(world: &World, def: &SkillDef, level: i32) -> HashMap<String, (i32, i32, i32)> {
    skill_attribs_ordered(world, def, level).into_iter().collect()
}

/// Re-evaluates persisted timed self-buffs (`skill_states`) via Lua on login/restart
/// so their stat bonuses in `aura_bonuses` take effect immediately.
fn restore_timed_buff_bonuses(world: &World, stats: &mut CharacterStats) {
    let active: Vec<(u16, i32)> = stats
        .skill_states
        .iter()
        .filter(|s| s.skill_id > 0 && s.level > 0 && s.remaining_frames > 0)
        .map(|s| (s.skill_id, s.level))
        .collect();
    let mut restored_any = false;
    for (skill_id, lv) in active {
        let Some(d) = world.player_tables.skill_def(skill_id) else {
            continue;
        };
        if d.skill_style != 2 || d.is_aura || d.lvl_set_script.is_empty() {
            continue;
        }
        let (bonus, _) = crate::aura::extract_timed_bonus_from_attrs(&skill_attribs(world, d, lv));
        if bonus != crate::player::AuraStateBonus::default() {
            stats.set_aura_bonus(skill_id, bonus);
            restored_any = true;
        }
    }
    if restored_any {
        stats.recalc_equip_bonuses(&world.player_tables);
    }
}

pub(crate) fn push_to_world_others(world: &World, exclude_acct: &str, role_world: i32, line: &str) {
    let session_ids: Vec<u64> = {
        let accounts = world.accounts.lock().expect("accounts");
        accounts
            .iter()
            .filter(|(acct, acc)| {
                acct.as_str() != exclude_acct
                    && acc.role.as_ref().is_some_and(|r| r.world == role_world)
            })
            .filter_map(|(_, acc)| acc.active_session)
            .collect()
    };
    if session_ids.is_empty() {
        return;
    }
    let senders: Vec<mpsc::Sender<String>> = {
        let txs = world.push_txs.lock().expect("push_txs");
        session_ids.iter().filter_map(|sid| txs.get(sid).cloned()).collect()
    };
    for tx in senders {
        let _ = tx.send(line.to_string());
    }
}

pub(crate) fn push_to_world_others_locked(
    accounts: &HashMap<String, Account>,
    world: &World,
    exclude_acct: &str,
    role_world: i32,
    line: &str,
) {
    let session_ids: Vec<u64> = accounts
        .iter()
        .filter(|(acct, acc)| {
            acct.as_str() != exclude_acct
                && acc.role.as_ref().is_some_and(|r| r.world == role_world)
        })
        .filter_map(|(_, acc)| acc.active_session)
        .collect();
    if session_ids.is_empty() {
        return;
    }
    let senders: Vec<mpsc::Sender<String>> = {
        let txs = world.push_txs.lock().expect("push_txs");
        session_ids.iter().filter_map(|sid| txs.get(sid).cloned()).collect()
    };
    for tx in senders {
        let _ = tx.send(line.to_string());
    }
}

pub(crate) fn fnv1a_64(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub(crate) fn dir8_from_delta(dx: f32, dy_screen: f32) -> u8 {
    let angle = (-dx).atan2(dy_screen).rem_euclid(std::f32::consts::TAU);
    (((angle / std::f32::consts::TAU) * 8.0).round() as usize % 8) as u8
}

fn action_kind_for_skill(tables: &PlayerTables, skill_id: u16) -> &'static str {
    if tables.skill_def(skill_id).is_some_and(|d| d.is_physical || d.is_melee) {
        "attack"
    } else {
        "magic"
    }
}

fn tick_life_replenish(role: &mut Role, now: u64) {
    let cell = crate::replenish::cell_of(role.world, role.x, role.y);
    let life = role.stats.life_replenish.tick(now, cell);
    if life > 0 && role.stats.life < role.stats.life_max {
        role.stats.life = (role.stats.life + life).min(role.stats.life_max);
        role.stat_dirty = true;
    }
}

pub(crate) fn clear_role_effects_on_death(role: &mut Role) {
    role.status.clear();
    role.stats.clear_potion_states();
    role.stats.life_replenish.clear();
    let before = role.stats.skill_states.len();
    role.stats.skill_states.retain(|s| s.keep_on_death);
    if role.stats.skill_states.len() != before {
        role.stat_dirty = true;
    }
    role.active_aura = None;
}

impl Role {
    pub(crate) fn is_near_open_box(&self) -> bool {
        let Some((w, x, y)) = self.open_box_at else {
            return false;
        };
        w == self.world && scene_dist(self.x, self.y, x, y) <= 220.0
    }

    pub(crate) fn is_near_open_shop(&self) -> bool {
        let Some((w, x, y)) = self.open_shop_at else {
            return false;
        };
        w == self.world && scene_dist(self.x, self.y, x, y) <= 420.0
    }

    pub(crate) fn can_buy_shop(&self) -> bool {
        self.is_near_open_shop() || (self.open_ktc && self.stats.fight_state == 0)
    }

    pub(crate) fn is_movement_locked(&self) -> bool {
        self.open_box_at.is_some()
            || self.open_shop_at.is_some()
            || self.open_ktc
            || self.dialog.is_some()
    }
}

pub(crate) fn item_to_data(it: &ItemInstance) -> ItemData {
    ItemData {
        uid: it.uid,
        name: it.name.clone(),
        genre: it.genre,
        count: it.count,
        detail: it.detail,
        particular: it.particular,
        series: it.series,
        level: it.level,
        req_level: it.req_level,
        req_sex: it.req_sex,
        req_str: it.req_str,
        req_dex: it.req_dex,
        req_vit: it.req_vit,
        req_eng: it.req_eng,
        req_series: it.req_series,
        req_faction: it.req_faction,
        quality: it.quality,
        price: it.price,
        icon: it.icon.clone(),
        obj_idx: it.obj_idx,
        min_dmg: it.min_dmg,
        max_dmg: it.max_dmg,
        defense: it.defense,
        attack_rating_pct: it.attack_rating_pct,
        durability: it.durability,
        max_durability: it.max_durability,
        width: it.width.max(1),
        height: it.height.max(1),
        grid_x: it.grid_x,
        grid_y: it.grid_y,
        grid_tab: it.grid_tab,
        gold_id: it.gold_id,
        ma_levels: it.ma_levels,
        gold_set_id: it.gold_set_id,
        gold_set_total: it.gold_set_total,
        magic_level_sum: it.magic_level_sum,
        base_price: it.base_price,
        magic: it
            .magic
            .iter()
            .map(|m| MagicLineData {
                attr_id: m.attr_id,
                val: m.val,
                param3: m.param3,
            })
            .collect(),
    }
}

fn item_from_data(d: &ItemData, catalog: &ItemCatalog) -> ItemInstance {
    let mut it = ItemInstance {
        uid: d.uid,
        name: d.name.clone(),
        genre: d.genre,
        count: d.count.max(1),
        detail: d.detail,
        particular: d.particular,
        series: d.series,
        level: d.level,
        req_level: d.req_level,
        req_sex: d.req_sex,
        req_str: d.req_str,
        req_dex: d.req_dex,
        req_vit: d.req_vit,
        req_eng: d.req_eng,
        req_series: d.req_series,
        req_faction: d.req_faction,
        quality: d.quality,
        price: d.price,
        icon: if d.genre == ITEM_GENRE_MAGIC
            && d.detail == 1
            && d.particular == 1266
            && (d.icon.is_empty()
                || d.icon.eq_ignore_ascii_case(r"\spr\item\special\obj_townportal.spr"))
        {
            jx_item::SHENXINGFU_ICON.to_string()
        } else {
            d.icon.clone()
        },
        obj_idx: d.obj_idx,
        min_dmg: d.min_dmg,
        max_dmg: d.max_dmg,
        defense: d.defense,
        attack_rating_pct: d.attack_rating_pct,
        durability: d.durability,
        max_durability: d.max_durability,
        width: d.width.max(1),
        height: d.height.max(1),
        grid_x: d.grid_x,
        grid_y: d.grid_y,
        grid_tab: d.grid_tab,
        gold_id: d.gold_id,
        ma_levels: d.ma_levels,
        gold_set_id: d.gold_set_id,
        gold_set_total: d.gold_set_total,
        magic_level_sum: d.magic_level_sum,
        base_price: d.base_price,
        magic: d
            .magic
            .iter()
            .map(|m| MagicLine {
                attr_id: m.attr_id,
                val: m.val,
                param3: m.param3,
            })
            .collect(),
        magic_times: Vec::new(),
        forbit_sell: false,
        stack: jx_item::StackRule::NONE,
    };
    catalog.hydrate_item(&mut it);
    it
}

impl Role {
    pub(crate) fn to_role_data(&self, account: &str) -> RoleData {
        let mut equipped = [const { None }; EQUIP_SLOTS];
        for (dst, src) in equipped.iter_mut().zip(self.stats.equipped.iter()) {
            *dst = src.as_ref().map(item_to_data);
        }
        RoleData {
            version: SCHEMA_VERSION,
            name: self.name.clone(),
            account: account.to_ascii_lowercase(),
            world: self.world,
            x: self.x,
            y: self.y,
            rev_pos: self.stats.rev_pos,
            series: self.stats.series,
            sex: self.stats.sex,
            level: self.stats.level,
            exp: self.stats.exp,
            next_exp: self.stats.next_exp,
            life: self.stats.life,
            life_max: (self.stats.life_max - self.stats.equip_hp_bonus).max(1),
            mana: self.stats.mana,
            mana_max: (self.stats.mana_max - self.stats.equip_mp_bonus).max(1),
            stamina: self.stats.stamina,
            stamina_max: (self.stats.stamina_max - self.stats.equip_sp_bonus).max(1),
            strength: self.stats.strength,
            dexterity: self.stats.dexterity,
            vitality: self.stats.vitality,
            energy: self.stats.energy,
            attr_points: self.stats.attr_points,
            skill_points: self.stats.skill_points,
            faction: self.stats.faction.clone(),
            last_faction: self.stats.last_faction,
            camp: self.stats.camp,
            // A party changes cur_camp only while it lasts; parties are not saved (spec R7).
            cur_camp: if self.team_id != 0 { self.stats.camp } else { self.stats.cur_camp },
            rank: self.stats.rank,
            world_stat: self.stats.world_stat,
            mate_name: self.stats.mate_name.clone(),
            chat_forbidden: self.stats.chat_forbidden,
            disabled_use_town_p: self.stats.disabled_use_town_p,
            disabled_use_heart: self.stats.disabled_use_heart,
            disabled_stall: self.stats.disabled_stall,
            logout_rv: self.stats.logout_rv,
            social: self.stats.social.clone(),
            cash: self.stats.cash,
            fight_state: self.stats.fight_state,
            pk_mode: self.stats.pk_mode,
            pk_value: self.stats.pk_value,
            horse: self.stats.horse,
            skills: self
                .stats
                .skills
                .iter()
                .map(|s| SkillData {
                    id: s.id,
                    level: s.level,
                    exp: s.exp,
                })
                .collect(),
            tasks: self
                .stats
                .tasks
                .iter()
                .map(|(&k, &v)| (k, v))
                .collect::<BTreeMap<_, _>>(),
            event_items: self
                .stats
                .event_items
                .iter()
                .map(|(k, &v)| (k.clone(), v))
                .collect::<BTreeMap<_, _>>(),
            notes: self.stats.notes.clone(),
            equipped,
            bag: self.stats.bag.iter().map(item_to_data).collect(),
            store_box: self.stats.store_box.iter().map(item_to_data).collect(),
            store_cash: self.stats.store_cash,
            portals: 0,
            quick_potions: self.stats.quick_potions,
            lead_level: self.stats.lead_level,
            lead_exp: self.stats.lead_exp,
            skill_states: self
                .stats
                .skill_states
                .iter()
                .filter(|s| s.remaining_frames > 0)
                .map(|s| SkillStateData {
                    skill_id: s.skill_id,
                    level: s.level,
                    remaining_frames: s.remaining_frames,
                    state_type: s.state_type,
                    keep_on_death: s.keep_on_death,
                })
                .collect(),
            stations: self.stats.stations.clone(),
            waypoints: self.stats.waypoints.clone(),
            timer_task_id: self.stats.timer_task_id,
            timer_rest_frames: self.stats.timer_rest_frames,
            tong_name: self.stats.tong_name.clone(),
            tong_figure: self.stats.tong_figure,
            tong_joined_at_unix: self.stats.tong_joined_at_unix,
            saved_at_unix: 0,
        }
    }

    pub(crate) fn from_role_data(
        data: &RoleData,
        tables: &PlayerTables,
        catalog: &ItemCatalog,
        obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
        default_spawn: (i32, i32, i32),
    ) -> Self {
        let mut equipped = [const { None }; EQUIP_SLOT_COUNT];
        for (dst, src) in equipped.iter_mut().zip(data.equipped.iter()) {
            *dst = src.as_ref().map(|it| item_from_data(it, catalog));
        }
        let mut stats = CharacterStats::new_wood(tables);
        stats.series = data.series.min(4);
        stats.sex = data.sex;
        stats.level = data.level.clamp(1, 200);
        // A death in PK can take EXP below 0 (`KPlayer::DirectAddExp`).
        stats.exp = data.exp;
        stats.next_exp = if data.next_exp > 0 {
            data.next_exp
        } else {
            tables.next_exp(stats.level)
        };
        stats.life_max = data.life_max.max(1);
        stats.mana_max = data.mana_max.max(1);
        stats.stamina_max = data.stamina_max.max(1);
        stats.strength = data.strength.max(1);
        stats.dexterity = data.dexterity.max(1);
        stats.vitality = data.vitality.max(1);
        stats.energy = data.energy.max(1);
        stats.attr_points = data.attr_points.max(0);
        stats.skill_points = data.skill_points.max(0);
        stats.faction = data.faction.clone();
        stats.last_faction = data.last_faction;
        stats.camp = data.camp;
        stats.cur_camp = data.cur_camp;
        if stats.camp == 0 && !stats.faction.is_empty() {
            let c = crate::player::faction_camp(&stats.faction);
            stats.camp = c;
            stats.cur_camp = c;
        }
        stats.rank = data.rank;
        stats.world_stat = data.world_stat.max(0);
        stats.cash = data.cash.max(0);
        stats.rev_pos = data.rev_pos;
        stats.death_rev_pos = None;
        stats.fight_state = data.fight_state;
        stats.pk_mode = data.pk_mode.min(2);
        stats.set_pk_value(data.pk_value);
        stats.skills = data
            .skills
            .iter()
            .map(|s| PlayerSkill {
                id: s.id,
                level: s.level,
                exp: s.exp,
            })
            .collect();
        for &(basic, lv) in &[(53u16, 1), (1, 1), (2, 1)] {
            if !stats.skills.iter().any(|s| s.id == basic) {
                stats.skills.push(PlayerSkill { id: basic, level: lv, exp: 0 });
            }
        }
        stats.tasks = data.tasks.iter().map(|(&k, &v)| (k, v)).collect();
        stats.task_temps.clear();
        stats.event_items = data.event_items.iter().map(|(k, &v)| (k.clone(), v)).collect();
        stats.notes = data.notes.clone();
        stats.equipped = equipped;
        stats.horse = data.horse && stats.equipped[10].is_some();
        stats.bag = data.bag.iter().map(|it| item_from_data(it, catalog)).collect();
        stats.store_box = data.store_box.iter().map(|it| item_from_data(it, catalog)).collect();
        stats.ensure_grids_placed();
        stats.store_cash = data.store_cash.max(0);
        // Migrate legacy numeric `event_items` counters into real `genre = 4` bag items (#636).
        {
            let mut next_uid = stats
                .equipped
                .iter()
                .flatten()
                .chain(stats.bag.iter())
                .chain(stats.store_box.iter())
                .map(|i| i.uid)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            let legacy_keys: Vec<(String, i32)> = stats
                .event_items
                .iter()
                .filter_map(|(k, &v)| (v > 0 && k.parse::<u16>().is_ok()).then(|| (k.clone(), v)))
                .collect();
            for (k, count) in legacy_keys {
                let Ok(detail) = k.parse::<u16>() else { continue };
                let mut left = count;
                while left > 0 {
                    let uid = next_uid;
                    next_uid = next_uid.saturating_add(1);
                    let Some(item) = catalog.make_lua_item(
                        crate::item::ITEM_GENRE_QUEST,
                        detail,
                        0,
                        1,
                        0,
                        uid,
                    ) else {
                        break;
                    };
                    if stats.add_to_bag(item).is_ok() {
                        left -= 1;
                    } else {
                        break;
                    }
                }
                if left <= 0 {
                    stats.event_items.remove(&k);
                } else {
                    stats.event_items.insert(k, left);
                }
            }
        }
        // Migrate legacy portal counter to actual TownPortal items in bag.
        if data.portals > 0 {
            let mut next_uid = stats
                .equipped
                .iter()
                .flatten()
                .chain(stats.bag.iter())
                .chain(stats.store_box.iter())
                .map(|i| i.uid)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            grant_town_portals(catalog, &mut stats, data.portals, || {
                let u = next_uid;
                next_uid = next_uid.saturating_add(1);
                u
            });
        }
        stats.stations = data.stations.clone();
        stats.waypoints = data.waypoints.clone();
        stats.set_mate_name(&data.mate_name);
        stats.chat_forbidden = data.chat_forbidden;
        stats.restore_disabled_func_flags(
            data.disabled_use_town_p,
            data.disabled_use_heart,
            data.disabled_stall,
        );
        stats.logout_rv = data.logout_rv;
        stats.social = data.social.clone();
        stats.tong_name = data.tong_name.clone();
        stats.tong_figure = data.tong_figure;
        stats.tong_joined_at_unix = data.tong_joined_at_unix;
        stats.lead_level = data.lead_level.clamp(1, crate::player::MAX_LEAD_LEVEL);
        stats.lead_exp = data.lead_exp.max(0);
        if data.quick_potions.iter().all(Option::is_none) {
            for d in 0..=2u8 {
                let lv = stats
                    .bag
                    .iter()
                    .find(|i| i.genre == ITEM_GENRE_MEDICINE && i.detail == d as u16 && i.count > 0)
                    .map(|i| i.level)
                    .unwrap_or(1);
                stats.quick_potions[d as usize] = Some(QuickPotionRef {
                    genre: ITEM_GENRE_MEDICINE,
                    detail: d as u16,
                    particular: 0,
                    level: lv,
                });
            }
        } else {
            stats.quick_potions = data.quick_potions;
        }
        stats.equip_hp_bonus = 0;
        stats.equip_mp_bonus = 0;
        stats.equip_sp_bonus = 0;
        stats.equip_ws_bonus = 0;
        stats.equip_speed_bonus = 0;
        stats.walk_speed = tables.walk_speed;
        stats.run_speed = tables.run_speed;
        stats.skill_states = data
            .skill_states
            .iter()
            .filter(|s| s.skill_id > 0 && s.level > 0 && s.remaining_frames > 0)
            .map(|s| SkillStateEntry {
                skill_id: s.skill_id,
                level: s.level,
                remaining_frames: s.remaining_frames,
                state_type: s.state_type,
                keep_on_death: s.keep_on_death,
            })
            .collect();
        stats.timer_task_id = data.timer_task_id;
        stats.timer_rest_frames = data.timer_rest_frames;
        stats.recalc_equip_bonuses(tables);

        let ((rx, ry), cell, dx, dy) = jx_data::locate_with_offset(data.x, data.y);
        let pos_valid = (data.x != 0 || data.y != 0)
            && obstacles
                .get(&(data.world, rx, ry))
                .is_some_and(|g| !jx_data::is_blocked_at(g, cell, dx, dy));
        let (mut world_id, mut x, mut y) = if data.logout_rv {
            // `KPlayer::Load` (`0x080d8a90`): `pBaseInfo->cUseRevive != 0` spawns at
            // `m_sLoginRevivalPos` (`default_spawn`) in non-combat state (`fight_state = 0`).
            stats.fight_state = 0;
            stats.logout_rv = false;
            default_spawn
        } else if pos_valid {
            (data.world, data.x, data.y)
        } else {
            default_spawn
        };

        if data.life <= 0 {
            world_id = default_spawn.0;
            x = default_spawn.1;
            y = default_spawn.2;
            stats.fight_state = 0;
            stats.life = stats.life_max;
            stats.mana = stats.mana_max;
            stats.stamina = stats.stamina_max;
        } else {
            stats.life = data.life.clamp(1, stats.life_max);
            stats.mana = data.mana.clamp(0, stats.mana_max);
            stats.stamina = data.stamina.clamp(0, stats.stamina_max);
        }

        Self {
            name: data.name.clone(),
            world: world_id,
            x,
            y,
            stats,
            stat_dirty: false,
            inv_dirty: false,
            last_combat_tick: 0,
            last_trap_id: 0,
            dialog: None,
            pending_events: Vec::new(),
            pending_msgs: Vec::new(),
            pending_warp: None,
            open_box_at: None,
            open_shop_at: None,
            open_shop_id: 0,
            open_ktc: false,
            active_aura: None,
            status: crate::combat::CombatStatus::default(),
            last_move_at: None,
            action_ready_frame: 0,
            skill_next_cast_frame: HashMap::new(),
            last_chat_tick: None,
            last_view_equip_frame: None,
            menu_state: 0,
            trade_banner: String::new(),
            muted_channels: 0,
            pk_switch_at: None,
            revenge: None,
            dir: 0,
            last_pushed_sflags: 0,
            last_quest_hash: 0,
            team_id: 0,
            is_simbot: false,
            dev_flags: DevFlags::default(),
        }
    }
}

pub(crate) struct Account {
    pub password: String,
    pub role: Option<Role>,
    pub active_session: Option<u64>,
}

struct SaveJob {
    data: RoleData,
    unlock: bool,
    reply: Option<mpsc::SyncSender<Result<(), String>>>,
}


mod combat_tick;
pub(crate) use combat_tick::{apply_curse_ar_snapshot, apply_curse_phys_dmg};
pub(crate) mod commands;
pub(crate) mod world_data;
use combat_tick::*;
pub(crate) use combat_tick::hit_deadly_pct;
use commands::*;
#[cfg(all(test, feature = "simbot"))]
mod test_world;
#[cfg(all(test, feature = "simbot"))]
pub(crate) use test_world::*;
use world_data::*;
#[cfg(feature = "simbot")]
pub(crate) use world_data::sync_zone_fight_state;

/// Bitset of guaranteed-playable cells for a map (connected to revive points / live NPCs
/// inside real loaded regions, excluding hollow building/cliff/water interiors and off-map voids).
#[derive(Clone, Debug, Default)]
pub(crate) struct PlayableMask {
    /// `(rx, ry) -> 512-bit mask (16 × 32 cells, index = cx * 32 + cy)`.
    regions: HashMap<(i32, i32), [u64; 8]>,
}

impl PlayableMask {
    #[inline]
    fn locate_bit(gx: i32, gy: i32) -> ((i32, i32), usize, u64) {
        let rx = gx.div_euclid(16);
        let ry = gy.div_euclid(32);
        let cx = gx.rem_euclid(16) as usize;
        let cy = gy.rem_euclid(32) as usize;
        let idx = cx * 32 + cy;
        ((rx, ry), idx / 64, 1u64 << (idx % 64))
    }

    pub(crate) fn contains(&self, gx: i32, gy: i32) -> bool {
        let (reg, word, bit) = Self::locate_bit(gx, gy);
        self.regions
            .get(&reg)
            .is_some_and(|words| (words[word] & bit) != 0)
    }

    pub(crate) fn insert(&mut self, gx: i32, gy: i32) -> bool {
        let (reg, word, bit) = Self::locate_bit(gx, gy);
        let words = self.regions.entry(reg).or_insert([0u64; 8]);
        let was_set = (words[word] & bit) != 0;
        words[word] |= bit;
        !was_set
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.regions
            .values()
            .all(|words| words.iter().all(|&w| w == 0))
    }

    pub(crate) fn nearest_cell(
        &self,
        gx: i32,
        gy: i32,
        traps: &impl Lookup<CellKey, u32>,
        world_id: i32,
    ) -> Option<(i32, i32)> {
        let mut best: Option<((bool, i64), i32, i32)> = None;
        for (&(rx, ry), words) in &self.regions {
            for (wi, &mut_word) in words.iter().enumerate() {
                let mut w = mut_word;
                while w != 0 {
                    let tz = w.trailing_zeros() as usize;
                    w &= w - 1;
                    let idx = wi * 64 + tz;
                    let cx = (idx / 32) as i32;
                    let cy = (idx % 32) as i32;
                    let cgx = rx * 16 + cx;
                    let cgy = ry * 32 + cy;
                    let dx = (cgx - gx) as i64;
                    let dy = (cgy - gy) as i64;
                    let key = (traps.get(&(world_id, cgx, cgy)).is_some(), dx * dx + dy * dy);
                    if best.is_none_or(|b| key < b.0) {
                        best = Some((key, cgx * 32 + 16, cgy * 32 + 16));
                    }
                }
            }
        }
        best.map(|(_, cx, cy)| (cx, cy))
    }
}

pub(crate) const WORLD_CHAT_FPS: u64 = 18;
pub(crate) const DEFAULT_WORLD_CHAT_COOLDOWN_SECS: u64 = 60;
pub(crate) const QUEST_TP_COOLDOWN_TICKS: u64 = 18;

pub(crate) fn world_chat_cooldown_ticks() -> u64 {
    std::env::var("JX_WORLD_CHAT_COOLDOWN_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(DEFAULT_WORLD_CHAT_COOLDOWN_SECS)
        .saturating_mul(WORLD_CHAT_FPS)
}

/// Checks whether `key` (player account name or simbot account key) may send a world chat
/// message at frame `now`. Returns `Err(remaining_seconds)` when still on cooldown.
pub(crate) fn check_world_chat_cooldown(world: &World, key: &str, now: u64) -> Result<(), u64> {
    let cd = world_chat_cooldown_ticks();
    if cd == 0 {
        return Ok(());
    }
    let map = world.world_chat_last_tick.lock().expect("world_chat_last_tick");
    if let Some(&last) = map.get(key) {
        let elapsed = now.saturating_sub(last);
        if elapsed < cd {
            return Err((cd - elapsed).div_ceil(WORLD_CHAT_FPS).max(1));
        }
    }
    Ok(())
}

pub(crate) fn record_world_chat_tick(world: &World, key: &str, now: u64) {
    world
        .world_chat_last_tick
        .lock()
        .expect("world_chat_last_tick")
        .insert(key.to_string(), now);
}

pub(crate) struct World {
    pub(crate) accounts: Mutex<HashMap<String, Account>>,
    pub(crate) spawn_world: i32,
    pub(crate) spawn_x: i32,
    pub(crate) spawn_y: i32,
    pub(crate) frames: AtomicU64,
    next_session: AtomicU64,
    pub(crate) push_txs: Mutex<HashMap<u64, mpsc::Sender<String>>>,
    /// When a session temporarily controls a recruited companion (`simbot_swap`),
    /// maps `session_id -> original home account` so disconnect saves the real character.
    pub(crate) swapped_home: Mutex<HashMap<u64, String>>,
    /// Last frame (18 FPS) each account/bot sent a world-channel message (`SendMsgInterval=60000`).
    /// Stored on `World` (not `Role`) so relogging never resets the cooldown.
    pub(crate) world_chat_last_tick: Mutex<HashMap<String, u64>>,
    pub(crate) quest_tp_last_tick: Mutex<HashMap<String, u64>>,
    goddess: Option<Arc<GoddessClient>>,
    pub(crate) modules: Modules,
    save_tx: Option<mpsc::Sender<SaveJob>>,
    tickets: Arc<Mutex<HashMap<String, PendingTicket>>>,
    online_count: Arc<AtomicU32>,
    bishop_tx: Option<mpsc::Sender<GsToBishop>>,
    pub(crate) root: Mutex<DataRoot>,
    pub(crate) player_tables: PlayerTables,
    pub(crate) loaded_worlds: HashMap<i32, (i32, i32)>,
    indoor_worlds: HashSet<i32>,
    /// (world, rev_id) -> (x, y) from `\settings\RevivePos.ini`
    pub(crate) revive_positions: HashMap<(i32, i32), (i32, i32)>,
    /// world -> first (x, y) entry in `\settings\RevivePos.ini`
    pub(crate) default_revive: HashMap<i32, (i32, i32)>,
    /// Strictly lock `accounts` BEFORE `npcs` BEFORE `ground_items`.
    pub(crate) npcs: Mutex<Vec<NpcInstance>>,
    pub(crate) map_objs: Vec<MapObjInstance>,
    /// Maps opened when needed.
    pub(crate) late_maps: Option<Arc<LateMaps>>,
    pub(crate) gold_templates: NpcGoldTemplateTable,
    pub(crate) npc_templates: NpcTemplateTable,
    pub(crate) item_catalog: ItemCatalog,
    /// `[Repair]` scaling parameters loaded from `settings/item/ABradeRate.ini`.
    pub(crate) repair_params: crate::item::RepairParams,
    pub(crate) ground_items: Mutex<Vec<GroundItem>>,
    pub(crate) next_uid: AtomicU32,
    /// (world, region x, region y) -> obstacle kinds
    pub(crate) obstacles: ByMap<CellKey, jx_data::Obstacles>,
    /// world -> region coordinates that loaded a real `Region_S.dat` / `Region_C.dat` file
    pub(crate) real_regions: HashMap<i32, HashSet<(i32, i32)>>,
    /// Lazy cache of per-world playable masks (never held while locking `npcs`).
    pub(crate) playable_cache: Mutex<HashMap<i32, Option<Arc<PlayableMask>>>>,
    /// In-memory parties. Lock order: accounts -> trades -> teams -> ground_items.
    pub(crate) teams: Mutex<crate::team::TeamManager>,
    /// Active map missions & TimerTask/Mission script tables (`KMission`, `KTimerTaskFun`).
    pub(crate) missions: Mutex<crate::mission::MissionManager>,
    /// Per-SubWorld `KBattle` state and `GlbValue` slots (`BT_*`, `GetGlbValue`/`SetGlbValue`).
    pub(crate) battles: Mutex<crate::battle::BattleManager>,
    /// `world_id -> <id>_MapInfo` from `\settings\MapList.ini` (`GetMapInfoFile`, `0x08119ae0`).
    pub(crate) map_info_files: HashMap<i32, String>,
    /// Dynamic traps installed via `AddMapTrap` (`0x08119d00`) keyed by `(world_id, gx, gy)`.
    pub(crate) dynamic_traps: Mutex<HashMap<(i32, i32, i32), u32>>,
    /// Script paths for dynamic traps installed via `AddMapTrap`.
    pub(crate) dynamic_trap_scripts: Mutex<HashMap<u32, String>>,
    /// Worlds whose static traps were cleared via `ClearMapTrap` (`0x0811a0a0`).
    pub(crate) cleared_trap_worlds: Mutex<HashSet<i32>>,
    /// Per-NPC script parameters (`1..=10`), matching `KNpc::m_nScriptParam`
    /// (`Lua_GetNpcScriptParam` `0x081d5890`, `Lua_SetNpcScriptParam` `0x081d5350`).
    pub(crate) npc_script_params: Mutex<HashMap<u32, [i32; 11]>>,
    /// In-flight ranged/thrown projectiles awaiting impact at `impact_tick` (18 FPS).
    pub(crate) projectiles: Mutex<Vec<PendingProjectile>>,
    /// Active tick-by-tick simulated missiles (radial rings, etc., 18 FPS).
    pub(crate) missiles: Mutex<Vec<ActiveMissile>>,
    /// Scheduled child-skill strikes for `SkillStyle == 1` melee skills (`CastMeleeSkill` `0x0809bfa0`).
    pub(crate) pending_melee: Mutex<Vec<PendingMeleeStrike>>,
    /// Scheduled targeted skill casts awaiting `IsReachFrame(60)` (`KNpc::OnSkill` `0x0809bdb0`).
    pub(crate) pending_casts: Mutex<Vec<PendingSkillCast>>,
    /// Traps on the ground by missile id, for players who come to the map later.
    pub(crate) laid_traps: Mutex<HashMap<u32, LaidTrap>>,
    /// Pending offline unilateral divorces (`offline_spouse_name -> divorcer_name`).
    pub(crate) pending_dismiss_mates: Mutex<HashMap<String, String>>,
    /// Runtime social state (10-slot pending friend invite rings & offline friend-delete queue).
    pub(crate) social: Mutex<crate::social::SocialRuntime>,
    /// Guild state (`KPlayerTong`) synchronized with `goddess`.
    pub(crate) tongs: Mutex<crate::tong::TongManager>,
    /// (world, cell gx, cell gy) -> trap script ID
    pub(crate) traps: ByMap<CellKey, u32>,
    /// Pak-style filename hash -> virtual Lua script path
    pub(crate) trap_scripts: HashMap<u32, String>,
    pub(crate) map_rules: MapRules,
    /// Towns/sects with gate-bounded non-combat safe zones: world_id -> walkable safe cells (gx, gy)
    pub(crate) safe_zones: ByMap<i32, SafeCells>,
    /// Trap IDs whose scripts toggle SetFightState(0 <-> 1)
    toggle_gate_tids: HashSet<u32>,
    /// Live NPC & doorway coordinate index for the F12 Quest Guide
    pub(crate) map_names: MapNames,
    /// Worlds where NPC respawn is paused via `Công cụ thử` (`test_tool mob_no_spawn`).
    pub(crate) no_spawn_worlds: Mutex<HashSet<i32>>,
}

impl World {
    pub(crate) fn playable_mask(&self, world_id: i32) -> Option<Arc<PlayableMask>> {
        if let Some(cached) = self.playable_cache.lock().expect("playable_cache").get(&world_id) {
            return cached.clone();
        }
        let npc_cells: Vec<(i32, i32)> = {
            let npcs = self.npcs.lock().expect("npcs");
            npcs.iter()
                .filter(|n| n.world == world_id)
                .map(|n| (n.x.div_euclid(32), n.y.div_euclid(32)))
                .collect()
        };
        let mut revive_cells = Vec::new();
        if let Some(&(rx, ry)) = self.default_revive.get(&world_id) {
            revive_cells.push((rx.div_euclid(32), ry.div_euclid(32)));
        }
        for (&(w, _), &(rx, ry)) in &self.revive_positions {
            if w == world_id {
                revive_cells.push((rx.div_euclid(32), ry.div_euclid(32)));
            }
        }
        let mask = commands::build_playable_mask(
            &self.obstacles,
            &self.real_regions,
            world_id,
            self.indoor_worlds.contains(&world_id),
            &revive_cells,
            &npc_cells,
        )
        .map(Arc::new);
        self.playable_cache
            .lock()
            .expect("playable_cache")
            .insert(world_id, mask.clone());
        mask
    }
}


/// Attacks of monsters that are under way between two ticks.
#[derive(Default)]
pub(crate) struct NpcFx {
    projectiles: Vec<crate::combat::PendingNpcProjectile>,
    casts: Vec<crate::combat::PendingNpcSkillCast>,
}

/// One frame of the whole game (18 per second). Returns the number of the frame.
pub(crate) fn game_tick(world: &World, fx: &mut NpcFx) -> u64 {
    people_late_maps(world);
    let now = world.frames.fetch_add(1, Ordering::Relaxed) + 1;
    let mut autosave_batch: Vec<RoleData> = Vec::new();
    let mut accounts = world.accounts.lock().expect("accounts");
    let mut dot_caster_hits: Vec<(String, String)> = Vec::new();
    // `(victim, killer)` of this tick.
    let mut pk_kills: Vec<(String, String)> = Vec::new();
    for (acct, acc) in accounts.iter_mut() {
        if let Some(role) = acc.role.as_mut() {
            if role.stats.tick_potions() {
                role.stat_dirty = true;
            }
            if role.stats.tick_skill_states() {
                role.stats.recalc_equip_bonuses(&world.player_tables);
                role.stat_dirty = true;
            }
            if role.stats.refresh_passives(&world.player_tables, || world.root.lock().expect("root")) {
                role.stat_dirty = true;
            }
            if role.stats.is_dead() {
                clear_role_effects_on_death(role);
            } else {
                tick_life_replenish(role, now);
                role.status.prune_curses(now);
                if role.status.poison_ticks > 0 && now >= role.status.next_poison_tick {
                    let (base_rpois, max_rpois) =
                        role.stats.resistances_raw_and_max(&world.player_tables)[4];
                    let rpois_delta = role
                        .status
                        .curse_res_delta(now, Some(crate::player::SkillElement::Poison));
                    let mitigated = crate::combat::mitigate_channel(
                        role.status.poison_dmg,
                        base_rpois,
                        rpois_delta,
                        0,
                        crate::combat::MIN_RESIST_FLOOR,
                        max_rpois,
                    );
                    let caster = role.status.poison_caster.clone().unwrap_or_default();
                    let from_npc = caster.is_empty() || caster == "npc" || caster == "npc_aura";
                    // `KNpc::CalcDamage` (`KNpc_combat.c:1165`): PK rate applies ONLY between players.
                    let raw_pdmg = if from_npc {
                        mitigated
                    } else {
                        world.player_tables.pk.scale(mitigated)
                    };
                    role.status.poison_ticks -= 1;
                    let iv = if role.status.poison_interval > 0 {
                        role.status.poison_interval
                    } else {
                        18
                    };
                    role.status.next_poison_tick = now + iv;
                    let caster_hash = crate::team::fnv1a(&caster);
                    if role.status.poison_ticks == 0 {
                        role.status.poison_dmg = 0;
                        role.status.poison_interval = 0;
                        role.status.poison_caster = None;
                    }
                    let min_hp = if role.stats.fight_state == 0 { 1 } else { 0 };
                    if role.dev_flags.god {
                        role.stats.life = role.stats.life_max;
                        role.stat_dirty = true;
                        role.pending_events
                            .push(format!("phit {caster_hash} 0"));
                        continue;
                    }
                    let eb = role.stats.compute_equip_bonuses();
                    let (pdmg, new_mana) = crate::combat::apply_mana_shield(
                        raw_pdmg,
                        role.stats.mana,
                        eb.mana_shield_pct,
                    );
                    role.stats.mana = new_mana;
                    if eb.dmg_to_mana > 0 && pdmg > 0 {
                        role.stats.mana = (role.stats.mana + eb.dmg_to_mana * pdmg / 100)
                            .min(role.stats.mana_max);
                    }
                    role.stats.life = (role.stats.life - pdmg).max(min_hp);
                    role.stat_dirty = true;
                    role.pending_events
                        .push(format!("phit {caster_hash} {pdmg} elem=poison"));
                    if !from_npc && caster != *acct {
                        dot_caster_hits.push((
                            caster.clone(),
                            format!(
                                "hit {} {pdmg} {} {} elem=poison",
                                crate::team::fnv1a(acct),
                                role.stats.life,
                                role.stats.life_max
                            ),
                        ));
                    }
                    if role.stats.life <= 0 && !from_npc && caster != *acct {
                        pk_kills.push((acct.clone(), caster));
                    }
                }
            }
        }
    }
    for (caster_acct, hit_line) in dot_caster_hits {
        if let Some(crole) = accounts.get_mut(&caster_acct).and_then(|a| a.role.as_mut()) {
            crole.pending_events.push(hit_line);
        }
    }
    if now % 10 == 0 {
        for acc in accounts.values_mut() {
            if let Some(role) = acc.role.as_mut() {
                let prev = (role.stats.life, role.stats.mana, role.stats.stamina, role.stats.move_state);
                role.stats.tick_update();
                let changed = role.stats.tick_regen(false);
                let curse_hp = role.status.curse_life_replenish_v(now);
                if curse_hp != 0 && !role.stats.is_dead() {
                    let next = (role.stats.life + curse_hp).clamp(1, role.stats.life_max);
                    if next != role.stats.life {
                        role.stats.life = next;
                        role.stat_dirty = true;
                    }
                }
                let curse_mp = role.status.curse_mana_replenish_v(now);
                if curse_mp != 0 && !role.stats.is_dead() {
                    let next = (role.stats.mana + curse_mp).clamp(0, role.stats.mana_max);
                    if next != role.stats.mana {
                        role.stats.mana = next;
                        role.stat_dirty = true;
                    }
                }
                if changed || (role.stats.life, role.stats.mana, role.stats.stamina, role.stats.move_state) != prev {
                    role.stat_dirty = true;
                }
            }
        }
    }
    if now % (18 * 30) == 0 && world.save_tx.is_some() {
        for (acct_name, acc) in accounts.iter() {
            if let Some(role) = acc.role.as_ref() {
                if !role.is_simbot {
                    autosave_batch.push(role.to_role_data(acct_name));
                }
            }
        }
    }
    let team_leaders = {
        let teams = world.teams.lock().expect("teams");
        teams.leader_map()
    };
    let poison_deaths = {
        let mut npcs = world.npcs.lock().expect("npcs");
        let mut ground = world.ground_items.lock().expect("ground_items");
        let deaths = {
            let root = world.root.lock().expect("root");
            let mut d = crate::aura::tick_auras(
                now,
                &root,
                &world.player_tables,
                &world.safe_zones,
                &mut accounts,
                &mut npcs,
                &mut pk_kills,
                &team_leaders,
            );
            d.extend(crate::combat::tick_npc_projectiles(
                now,
                &mut fx.projectiles,
                &mut accounts,
                &mut npcs,
                &world.player_tables,
                &mut ground,
                &world.next_uid,
                &team_leaders,
            ));
            {
                let paused = world.no_spawn_worlds.lock().expect("no_spawn_worlds");
                if !paused.is_empty() {
                    for npc in npcs.iter_mut() {
                        if paused.contains(&npc.world) {
                            if let crate::combat::NpcState::Dead { revive_at, .. } = &mut npc.state {
                                if *revive_at <= now.saturating_add(1) {
                                    *revive_at = now.saturating_add(18);
                                }
                            }
                        }
                    }
                }
            }
            d.extend(crate::combat::tick_npcs_with_skill_casts(
                now,
                Some(&root),
                &mut fx.projectiles,
                Some(&mut fx.casts),
                &mut accounts,
                &mut npcs,
                &world.gold_templates,
                &world.player_tables,
                &mut ground,
                &world.next_uid,
                &world.obstacles,
                &world.safe_zones,
                &team_leaders,
            ));
            d
        };
        deaths
    };
    for (victim, killer) in &pk_kills {
        crate::pk::settle_death(world, &mut accounts, victim, killer, now);
        if world.save_tx.is_some() {
            for acct in [victim, killer] {
                if let Some(role) = accounts.get(acct).and_then(|a| a.role.as_ref()) {
                    autosave_batch.push(role.to_role_data(acct));
                }
            }
        }
    }
    world.modules.after_deaths(world, &mut accounts);
    crate::pk::tick(&mut accounts, now);
    let mut sflag_pushes: Vec<(i32, String)> = Vec::new();
    let mut quest_pushes: Vec<(String, String)> = Vec::new();
    let check_quests = now % 5 == 0;
    for (acct_name, acc) in accounts.iter_mut() {
        if let Some(role) = acc.role.as_mut() {
            let flags = role_status_flags(role, now);
            if flags != role.last_pushed_sflags {
                role.last_pushed_sflags = flags;
                let h = crate::team::fnv1a(acct_name);
                sflag_pushes.push((role.world, format!("pstatus {h} {flags}\n")));
            }
            if check_quests && !role.is_simbot && acc.active_session.is_some() {
                let payload = world.modules.status_lines(role);
                let qh = fnv1a_64(&payload);
                if qh != role.last_quest_hash {
                    role.last_quest_hash = qh;
                    quest_pushes.push((acct_name.clone(), payload));
                }
            }
        }
    }
    drop(accounts);
    for (victim, killer) in &pk_kills {
        commands::run_player_death_script(world, victim, killer, now);
    }
    for (sw, sline) in sflag_pushes {
        push_to_world_others(world, "", sw, &sline);
    }
    for (acct_name, payload) in quest_pushes {
        push_to_account(world, &acct_name, &payload);
    }
    for ev in &poison_deaths {
        finalize_background_npc_death(world, now, ev);
    }
    tick_projectiles(world, now);
    tick_pending_melee(world, now);
    tick_pending_casts(world, now);
    for cast in fx.casts.drain(..) {
        combat_tick::spawn_npc_skill_missiles(world, &cast, 0, now);
    }
    tick_missiles(world, now);
    world.modules.tick(world, now);
    crate::team::tick(world, now);
    tick_player_timers_and_missions(world, now);
    world.modules.after_tick(world, now);
    for data in autosave_batch {
        queue_save_data(world, data);
    }
    if now % 90 == 0 {
        let mut ground = world.ground_items.lock().expect("ground_items");
        for g in ground.iter_mut() {
            if g.owner.is_some() && now >= g.belong_until {
                g.owner = None;
                g.belong_until = 0;
            }
        }
        ground.retain(|g| now.saturating_sub(g.spawned_tick) < g.life_ticks);
    }
    now
}

/// The login gateway of an online server, and the address that it gives to the players.
struct Gateway {
    addr: String,
    public_host: String,
    port: u16,
}

/// The script numbers of the placed people. [`build_npcs`] makes one instance for each spawn, in the same order.
fn placed_params(maps: &[LoadedMap], npcs: &[NpcInstance]) -> HashMap<u32, [i32; 11]> {
    let spawns = maps.iter().flat_map(|map| &map.npcs);
    let with_param = spawns.zip(npcs).filter(|(spawn, _)| spawn.param != 0);
    with_param
        .map(|(spawn, npc)| {
            let mut params = [0; 11];
            params[1] = spawn.param;
            (npc.id, params)
        })
        .collect()
}

/// Puts the people on each late map that a player is on for the first time. The caller holds no lock.
fn people_late_maps(world: &World) {
    let Some(late) = &world.late_maps else { return };
    let mut peopled = late.peopled();
    let here: HashSet<i32> = {
        let accounts = world.accounts.lock().expect("accounts");
        accounts.values().filter_map(|account| Some(account.role.as_ref()?.world)).collect()
    };
    for map in here.into_iter().filter(|id| peopled.insert(*id)).filter_map(|id| late.map(id)) {
        let maps = std::slice::from_ref(map);
        let mut people = people_of(&late.root().lock().expect("root of the maps"), maps, &world.npc_templates, &world.player_tables);
        let mut params = placed_params(maps, &people);
        let mut npcs = world.npcs.lock().expect("npcs");
        // `build_npcs` counts from 1.
        let last = npcs.iter().map(|npc| npc.id).max().unwrap_or(0);
        for npc in &mut people {
            npc.id += last;
        }
        npcs.append(&mut people);
        drop(npcs);
        world.npc_script_params.lock().expect("npc_script_params").extend(params.drain().map(|(id, row)| (id + last, row)));
    }
}

fn people_of(root: &DataRoot, maps: &[LoadedMap], templates: &NpcTemplateTable, tables: &PlayerTables) -> Vec<NpcInstance> {
    let mut npcs = build_npcs(root, maps, templates);
    for npc in &mut npcs {
        crate::combat::apply_npc_passive_skill(npc, root, tables);
    }
    npcs
}

/// The world in its first frame. It does not run yet. With `late`, `maps` are the same maps without
/// their regions.
#[allow(clippy::too_many_arguments)]
fn build_world(
    root: DataRoot,
    maps: &[LoadedMap],
    late: Option<Vec<WorldSlot>>,
    start: jx_data::Start,
    modules: Modules,
    player_tables: PlayerTables,
    goddess: Option<GoddessClient>,
    gateway: Option<Gateway>,
) -> Arc<World> {
    let (spawn_world, spawn_x, spawn_y) = spawn_of(maps, start);
    let templates = jx_legacy_loader::load_npc_templates(&root);
    let gold_templates = jx_legacy_loader::load_npc_gold_templates(&root);
    let item_catalog = jx_legacy_loader::load_item_catalog(&root);
    let npc_instances = people_of(&root, maps, &templates, &player_tables);
    let npc_script_params = placed_params(maps, &npc_instances);
    let map_objs = build_map_objs(&root, maps);
    let loaded_worlds: HashMap<i32, (i32, i32)> = maps.iter().map(|m| (m.id, (m.spawn_x, m.spawn_y))).collect();
    let (revive_positions, default_revive) = load_revive_positions(&root);
    let trap_scripts = index_trap_scripts(&root);
    let map_rules = MapRules::load(&root);
    let gates = gate_seeds(&root, &trap_scripts);
    let toggle_gate_tids: HashSet<u32> = gates.keys().copied().collect();
    let (safe_zones, late_maps) = match late {
        Some(slots) => (HashMap::new(), Some(Arc::new(LateMaps::new(root.clone(), slots, gates, map_rules.clone())))),
        None => (safe_zones_of(maps, &gates, &map_rules), None),
    };
    let map_names = MapNames::load(&root, maps);
    modules.load(&WorldData {
        root: &root,
        maps,
        npcs: &npc_instances,
        trap_scripts: &trap_scripts,
        map_names: &map_names,
    });
    let traps: HashMap<(i32, i32, i32), u32> = maps
        .iter()
        .flat_map(|m| m.traps.iter().map(move |(&(gx, gy), &tid)| ((m.id, gx, gy), tid)))
        .collect();
    println!(
        "initialized {} npcs, {} items, {} traps ({} scripts indexed), computed safe zones for {} town maps",
        npc_instances.len(),
        item_catalog.templates.len(),
        traps.len(),
        trap_scripts.len(),
        safe_zones.len()
    );

    let (goddess, save_tx) = if let Some(client) = goddess {
        let client = Arc::new(client);
        let addr = client.addr();
        match client.ping() {
            Ok((roles, accts, locked)) => {
                let _ = client.unlock_all();
                println!("goddess: connected to {addr} ({accts} accounts, {roles} roles, {locked} locked)");
            }
            Err(err) => {
                eprintln!("goddess: not reachable at {addr} ({err}); will retry on demand and fallback to RAM if needed");
            }
        }
        let (tx, rx) = mpsc::channel::<SaveJob>();
        let bg_client = Arc::clone(&client);
        thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                let res = bg_client
                    .save_role(job.data, job.unlock)
                    .map_err(|e| e.to_string());
                if let Some(reply) = job.reply {
                    let _ = reply.send(res);
                } else if let Err(err) = res {
                    eprintln!("goddess autosave failed: {err}");
                }
            }
        });
        (Some(client), Some(tx))
    } else {
        println!("goddess: disabled (running with RAM-only accounts)");
        (None, None)
    };

    modules.start(goddess.as_ref());

    let tickets: Arc<Mutex<HashMap<String, PendingTicket>>> = Arc::new(Mutex::new(HashMap::new()));
    let online_count = Arc::new(AtomicU32::new(0));
    let bishop_tx = gateway.map(|Gateway { addr, public_host, port }| {
        let mut map_ids: Vec<i32> = loaded_worlds.keys().copied().collect();
        map_ids.sort_unstable();
        spawn_bishop_link(
            addr,
            format!("gs-{port}"),
            public_host,
            port,
            map_ids,
            500,
            Arc::clone(&tickets),
            Arc::clone(&online_count),
        )
    });
    if bishop_tx.is_none() {
        println!("bishop: disabled");
    }

    let mut root = root;
    let repair_params = jx_legacy_loader::load_repair_params(&root);
    let mission_mgr = jx_legacy_loader::load_mission_manager(&mut root);
    let map_info_files = crate::battle::load_map_info_files(&root);
    let mut tong_mgr = crate::tong::TongManager::with_config(crate::tong::TongConfig::load(&root));
    if let Some(g) = goddess.as_deref() {
        match tong_mgr.load_from_goddess(g) {
            Ok(n) => println!("tong: loaded {n} guilds from goddess"),
            Err(err) => eprintln!("tong: failed to load guilds from goddess ({err})"),
        }
    }
    Arc::new(World {
        accounts: Mutex::new(HashMap::new()),
        spawn_world,
        spawn_x,
        spawn_y,
        frames: AtomicU64::new(0),
        next_session: AtomicU64::new(1),
        push_txs: Mutex::new(HashMap::new()),
        swapped_home: Mutex::new(HashMap::new()),
            world_chat_last_tick: Mutex::new(HashMap::new()),
            quest_tp_last_tick: Mutex::new(HashMap::new()),
        goddess,
        modules,
        save_tx,
        tickets,
        online_count,
        bishop_tx,
        root: Mutex::new(root),
        player_tables,
        loaded_worlds,
        indoor_worlds: maps.iter().filter(|m| m.indoor).map(|m| m.id).collect(),
        revive_positions,
        default_revive,
        obstacles: ByMap::new(
            maps.iter()
                .flat_map(|m| m.obstacles.iter().map(move |(k, g)| ((m.id, k.0, k.1), g.clone())))
                .collect(),
            late_maps.as_ref(),
            LateMaps::obstacles,
        ),
        real_regions: maps
            .iter()
            .map(|m| (m.id, m.real_regions.clone()))
            .collect(),
        playable_cache: Mutex::new(HashMap::new()),
        traps: ByMap::new(traps, late_maps.as_ref(), LateMaps::trap),
        trap_scripts,
        map_rules,
        safe_zones: ByMap::new(safe_zones, late_maps.as_ref(), LateMaps::safe_zone),
        toggle_gate_tids,
        map_names,
        no_spawn_worlds: Mutex::new(HashSet::new()),
        npcs: Mutex::new(npc_instances),
        map_objs,
        late_maps,
        gold_templates,
        npc_templates: templates,
        item_catalog,
        repair_params,
        ground_items: Mutex::new(Vec::new()),
        next_uid: AtomicU32::new(1),
        teams: Mutex::new(crate::team::TeamManager::default()),
        missions: Mutex::new(mission_mgr),
        battles: Default::default(),
        map_info_files,
        dynamic_traps: Default::default(),
        dynamic_trap_scripts: Default::default(),
        cleared_trap_worlds: Default::default(),
        npc_script_params: Mutex::new(npc_script_params),
        projectiles: Mutex::new(Vec::new()),
        missiles: Mutex::new(Vec::new()),
        pending_melee: Mutex::new(Vec::new()),
        pending_casts: Mutex::new(Vec::new()),
        laid_traps: Default::default(),
        pending_dismiss_mates: Default::default(),
        social: Default::default(),
        tongs: Mutex::new(tong_mgr),
    })
}

/// Runs a world at 18 frames in a second.
struct Clock {
    started: Instant,
    next_tick: Instant,
    npc_fx: NpcFx,
}

impl Clock {
    fn new() -> Self {
        let started = Instant::now();
        Self { started, next_tick: started, npc_fx: NpcFx::default() }
    }

    /// One frame, and then the wait for the next one.
    fn frame(&mut self, world: &Arc<World>) {
        let now = game_tick(world, &mut self.npc_fx);
        if now % (18 * 30) == 0 {
            println!("tick {}  up {}s", now, self.started.elapsed().as_secs());
        }
        self.next_tick += TICK;
        let now_inst = Instant::now();
        if self.next_tick > now_inst {
            thread::sleep(self.next_tick - now_inst);
        } else {
            // Avoid burst catch-up if a tick stalled longer than one frame.
            self.next_tick = now_inst;
        }
    }
}

/// A world that runs in the background, for a player in the same program.
pub struct Running {
    world: Arc<World>,
    stop: Arc<AtomicBool>,
    clock: thread::JoinHandle<()>,
}

impl Running {
    pub fn new(
        root: DataRoot,
        maps: &[LoadedMap],
        late: Option<Vec<WorldSlot>>,
        start: jx_data::Start,
        modules: Modules,
        player_tables: PlayerTables,
        store: GoddessClient,
    ) -> Self {
        Self::of(build_world(root, maps, late, start, modules, player_tables, Some(store), None))
    }

    fn of(world: Arc<World>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (ticking, stopped) = (Arc::clone(&world), Arc::clone(&stop));
        let run = move || {
            let mut clock = Clock::new();
            while !stopped.load(Ordering::Relaxed) {
                clock.frame(&ticking);
            }
        };
        let clock = thread::Builder::new().stack_size(crate::local::STACK).spawn(run).expect("thread of the clock");
        Self { world, stop, clock }
    }

    /// Token, account and character of the players that may come in now.
    pub fn add_tickets(&self, tickets: impl Iterator<Item = (String, (String, String))>) {
        let expires_at = Instant::now() + Duration::from_secs(30);
        let tickets = tickets.map(|(token, (account, role))| (token, PendingTicket { account, role, expires_at }));
        self.world.tickets.lock().expect("tickets").extend(tickets);
    }

    /// The end of the player, and the thread of the session.
    pub fn connect(&self) -> (Wire, thread::JoinHandle<()>) {
        let (player, server) = wire();
        let world = Arc::clone(&self.world);
        let run = move || {
            if let Err(err) = session(server.reader, server.writer, world) {
                eprintln!("client: {err}");
            }
        };
        (player, thread::spawn(run))
    }

    /// Stops the clock, then takes every player out of the world and saves the characters.
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.clock.join();
        let players: Vec<(String, u64)> = {
            let accounts = self.world.accounts.lock().expect("accounts");
            accounts.iter().filter_map(|(name, account)| Some((name.clone(), account.active_session?))).collect()
        };
        for (account, session_id) in players {
            disconnect_session(&self.world, Some(&account), session_id);
        }
    }
}

/// The online server: it builds the world, takes the players from TCP, and runs until an error.
#[allow(clippy::too_many_arguments)]
pub fn serve(
    port: u16,
    root: DataRoot,
    maps: &[LoadedMap],
    start: jx_data::Start,
    modules: Modules,
    player_tables: PlayerTables,
    goddess_addr: Option<String>,
    bishop_addr: Option<String>,
    public_host: String,
) -> std::io::Result<()> {
    let goddess = goddess_addr.map(|addr| GoddessClient::new(addr, format!("gs-{port}-{}", std::process::id())));
    let gateway = bishop_addr.map(|addr| Gateway { addr, public_host, port });
    let world = build_world(root, maps, None, start, modules, player_tables, goddess, gateway);
    #[cfg(unix)]
    crate::admin::spawn(Arc::clone(&world));
    let listen_host = std::env::var("JX_GS_LISTEN_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let listener = TcpListener::bind((listen_host.as_str(), port))?;
    listener.set_nonblocking(true)?;
    println!("listening {listen_host}:{port}");
    println!("entry:  token <handoff-token> (login via bishop gateway only)");
    println!("spawn world {} at {},{}", world.spawn_world, world.spawn_x, world.spawn_y);

    let max_conns: usize = std::env::var("JX_MAX_CONNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(512)
        .max(1);
    let active_conns = Arc::new(AtomicU32::new(0));
    let mut clock = Clock::new();
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if active_conns.fetch_add(1, Ordering::Relaxed) as usize >= max_conns {
                    active_conns.fetch_sub(1, Ordering::Relaxed);
                    drop(stream);
                } else {
                    let world = Arc::clone(&world);
                    let guard = Arc::clone(&active_conns);
                    thread::spawn(move || {
                        if let Err(err) = tcp_session(stream, world) {
                            eprintln!("client: {err}");
                        }
                        guard.fetch_sub(1, Ordering::Relaxed);
                    });
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(err) => return Err(err),
        }
        clock.frame(&world);
    }
}

/// Where a new character begins. When the map of the pack is not loaded, it is the first map.
fn spawn_of(maps: &[LoadedMap], start: jx_data::Start) -> (i32, i32, i32) {
    if let Some(map) = maps.iter().find(|map| map.id == start.map) {
        let (x, y) = start.at.unwrap_or((map.spawn_x, map.spawn_y));
        return (map.id, x, y);
    }
    eprintln!("the start map {} of the pack is not loaded", start.map);
    if let Some(map) = maps.first() {
        return (map.id, map.spawn_x, map.spawn_y);
    }
    (0, 0, 0)
}

fn queue_save_data(world: &World, data: RoleData) {
    if let Some(tx) = &world.save_tx {
        let _ = tx.send(SaveJob {
            data,
            unlock: false,
            reply: None,
        });
    }
}

fn save_role_sync(world: &World, data: RoleData, unlock: bool) -> Result<(), String> {
    let Some(tx) = &world.save_tx else {
        return Err("goddess disabled".into());
    };
    let (rtx, rrx) = mpsc::sync_channel(1);
    tx.send(SaveJob {
        data,
        unlock,
        reply: Some(rtx),
    })
    .map_err(|_| "saver thread stopped".to_string())?;
    rrx.recv().map_err(|_| "saver worker dropped reply".to_string())?
}

pub(crate) fn save_account_snapshot(world: &World, acct_name: &str) {
    if world.save_tx.is_none() {
        return;
    }
    let data = {
        let accounts = world.accounts.lock().expect("accounts");
        accounts
            .get(acct_name)
            .and_then(|a| a.role.as_ref())
            .filter(|r| !r.is_simbot)
            .map(|r| r.to_role_data(acct_name))
    };
    if let Some(mut data) = data {
        // Include the items that a module holds, such as a trade, so a crash never deletes them.
        let escrowed = world.modules.held_items(acct_name);
        if !escrowed.is_empty() {
            data.bag.extend(escrowed.iter().map(item_to_data));
        }
        queue_save_data(world, data);
    }
}


/// Items of `acct` that lie in an open trade, in the save format.
#[cfg(feature = "simbot")]
pub(crate) fn escrowed_data(world: &World, acct: &str) -> Vec<ItemData> {
    world.modules.held_items(acct).iter().map(item_to_data).collect()
}

fn disconnect_session(world: &World, account: Option<&str>, session_id: u64) {
    world.push_txs.lock().expect("push_txs").remove(&session_id);
    // If this session was swapped into a companion, detach the bot safely and
    // run normal disconnect/save against the player's home account instead.
    let swapped_home = world.swapped_home.lock().expect("swapped_home").remove(&session_id);
    let acct_name_owned: String;
    let acct_name: &str = if let Some(home) = swapped_home {
        if let Some(bot_acct) = account {
            let mut accounts = world.accounts.lock().expect("accounts");
            if let Some(bot) = accounts.get_mut(bot_acct) {
                if bot.active_session == Some(session_id) {
                    bot.active_session = None;
                }
            }
            if let Some(h) = accounts.get_mut(&home) {
                h.active_session = Some(session_id);
            }
        }
        acct_name_owned = home;
        &acct_name_owned
    } else {
        let Some(a) = account else { return };
        a
    };
    {
        let accounts = world.accounts.lock().expect("accounts");
        let active = accounts
            .get(acct_name)
            .is_some_and(|a| a.active_session == Some(session_id));
        if !active {
            return;
        }
    }
    world.modules.on_leave(world, acct_name);
    crate::team::leave_party(world, acct_name);
    let left_missions = world
        .missions
        .lock()
        .expect("missions")
        .remove_player_everywhere(acct_name);
    if !left_missions.is_empty() {
        let now = world.frames.load(Ordering::Relaxed);
        let pid = crate::team::fnv1a(acct_name);
        for (wid, script) in left_missions {
            commands::run_mission_player_hook(
                world,
                wid,
                &script,
                "OnLeave",
                acct_name,
                pid,
                &[pid as i64],
                now,
                0,
            );
        }
    }
    let (data, is_simbot, online) = {
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(acc) = accounts.get_mut(acct_name) else {
            return;
        };
        if acc.active_session != Some(session_id) {
            return;
        }
        acc.active_session = None;
        let (data, is_simbot) = match acc.role.take() {
            Some(r) => {
                let bot = r.is_simbot;
                (Some(r.to_role_data(acct_name)), bot)
            }
            None => (None, false),
        };
        if let Some(ref d) = data {
            if !is_simbot {
                let mut social = world.social.lock().expect("social");
                social.record_known_role(&d.name, &d.social.blacklist);
                social.clear_for_disconnect(&d.name);
                drop(social);
                if !d.social.invisible {
                    crate::social::notify_presence_change(&mut accounts, acct_name, &d.name, false);
                }
            }
        }
        let online = accounts.values().filter(|a| a.role.is_some()).count() as u32;
        (data, is_simbot, online)
    };
    world.online_count.store(online, Ordering::Relaxed);
    if let Some(data) = data {
        let hash = crate::team::fnv1a(acct_name);
        push_to_world_others(world, acct_name, data.world, &format!("pleave {hash}\n"));
        if !is_simbot {
            if let Some(btx) = &world.bishop_tx {
                let _ = btx.send(GsToBishop::PlayerState {
                    account: acct_name.to_string(),
                    role: data.name.clone(),
                    online: false,
                });
            }
            if world.save_tx.is_some() {
                if let Err(err) = save_role_sync(world, data, true) {
                    eprintln!("goddess save+unlock on disconnect failed: {err}");
                }
            }
        }
    }
}

fn tcp_session(stream: TcpStream, world: Arc<World>) -> std::io::Result<()> {
    // On macOS/BSD, accepted sockets inherit O_NONBLOCK from the nonblocking listener.
    stream.set_nonblocking(false)?;
    let _ = stream.set_nodelay(true);
    stream.set_read_timeout(Some(Duration::from_secs(120)))?;
    let writer = stream.try_clone()?;
    session(stream, writer, world)
}

/// One player, from the first line to the last one. The lines can come from TCP or from memory.
fn session(reader: impl Read, mut writer: impl Write + Send + 'static, world: Arc<World>) -> std::io::Result<()> {
    let session_id = world.next_session.fetch_add(1, Ordering::Relaxed);
    let mut reader = BufReader::new(reader);
    let (push_tx, push_rx) = mpsc::channel::<String>();
    world.push_txs.lock().expect("push_txs").insert(session_id, push_tx.clone());
    let writer_handle = thread::spawn(move || {
        while let Ok(chunk) = push_rx.recv() {
            if writer.write_all(chunk.as_bytes()).is_err() {
                break;
            }
            // Coalesce queued push lines before flushing for minimal syscalls.
            while let Ok(more) = push_rx.try_recv() {
                if writer.write_all(more.as_bytes()).is_err() {
                    return;
                }
            }
            if writer.flush().is_err() {
                break;
            }
        }
    });
    let mut account: Option<String> = None;
    let mut traps_shown: Option<i32> = None;
    const MAX_LINE: usize = 4096;
    let res = loop {
        let line = match read_line_capped(&mut reader, MAX_LINE) {
            Ok(Some(l)) => l,
            Ok(None) => break Ok(()),
            Err(err) => break Err(err),
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let first = trimmed.split_whitespace().next().unwrap_or("");
        if matches!(first, "login" | "enter") {
            if push_tx.send("fail use_gateway\n".to_string()).is_err() {
                break Ok(());
            }
            continue;
        }
        let mut reply = command(trimmed, &mut account, session_id, &world);
        if reply != "bye\n" {
            reply.push_str(&missed_traps(&world, account.as_deref(), &mut traps_shown));
        }
        if reply.is_empty() {
            continue;
        }
        if reply == "bye\n" {
            disconnect_session(&world, account.as_deref(), session_id);
        }
        if push_tx.send(reply.clone()).is_err() {
            break Ok(());
        }
        if reply == "bye\n" {
            break Ok(());
        }
    };
    drop(push_tx);
    disconnect_session(&world, account.as_deref(), session_id);
    let _ = writer_handle.join();
    res
}


#[cfg(test)]
pub(crate) mod tests;
