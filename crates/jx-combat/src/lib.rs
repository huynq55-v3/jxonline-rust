//! Monster template loading (`NpcS.txt`), Lua-driven level stat scaling, combat math, and 18 FPS AI.

pub mod lookup;
pub mod npc_eval;

use std::collections::HashMap;
use jx_lua::ScriptSource;
use crate::lookup::{CellKey, Lookup};
use crate::npc_eval::{NpcFormulaParams, NpcLevelDataParams, NpcLevelScriptEvaluator};

/// Authentic Minh Phụng `defNPC_GOLD_RATE` (`KNpcGold.cpp:16`): 20% chance on revive for `bSpecialNpc` spots.
pub const NPC_GOLD_RATE: i32 = 20;

#[derive(Clone, Debug)]
pub struct NpcGoldTemplate {
    pub exp_mul: i32,
    pub life_mul: i32,
    pub ar_mul: i32,
    pub def_mul: i32,
    pub min_dmg_mul: i32,
    pub max_dmg_mul: i32,
    pub walk_speed_add: i32,
    pub fire_res: i32,
    pub cold_res: i32,
    pub light_res: i32,
    pub poison_res: i32,
    pub phys_res: i32,
    /// `NpcGoldTemplate.txt` `Treasure` bonus added when NPC rolls elite/gold (`KNpcGold.cpp:168`).
    pub treasure: i32,
}

#[derive(Clone, Default, Debug)]
pub struct NpcGoldTemplateTable {
    pub rows: Vec<NpcGoldTemplate>,
}

impl NpcGoldTemplateTable {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }
}

#[derive(Clone, Debug)]
pub struct NpcTemplate {
    pub kind: i16,
    pub series: i32,
    pub level_script: String,
    pub params: NpcFormulaParams,
    pub level_data: NpcLevelDataParams,
    pub walk_speed: i32,
    /// `NpcS.txt` `RunSpeed` (default 10 per `jx_linux_y::KNpcTemplate::InitNpcBaseData` `0x080bb000`).
    pub run_speed: i32,
    /// `NpcS.txt` `AttackSpeed` (frames per attack at 18 FPS; default 20 per `KNpcTemplate.cpp:90`).
    pub attack_frame: u64,
    /// `NpcS.txt` `CastSpeed` (frames per cast at 18 FPS; default 20 per `0x080bb000`).
    pub cast_frame: u64,
    /// `NpcS.txt` `HurtFrame` (default 10 per `jx_linux_y::KNpcTemplate::InitNpcBaseData`).
    pub hurt_frame: i32,
    /// `NpcS.txt` `HitRecover` (default 0 per `jx_linux_y::KNpcTemplate::InitNpcBaseData`).
    pub hit_recover: i32,
    pub phys_res_max: i32,
    pub fire_res_max: i32,
    pub cold_res_max: i32,
    pub light_res_max: i32,
    pub poison_res_max: i32,
    pub vision_radius: i32,
    pub active_radius: i32,
    pub ai_mode: i32,
    /// `NpcS.txt` `AIParam1..AIParam9` (`m_AiParam[0..9]` in `jx_linux_y::KNpcTemplate::InitNpcLevelData`).
    pub ai_params: [i32; 9],
    /// `NpcS.txt` `AIMaxTime` (default 25 per `0x080bb000`).
    pub ai_max_time: u8,
    /// `NpcS.txt` `Skill1/Level1 .. Skill4/Level4` (base level parsed from `base|slope` or integer).
    pub skills: [(u16, i32); 4],
    /// Raw `Level1..4` expressions from `NpcS.txt` (e.g. `"1|0.2"`), evaluated against NPC level on spawn.
    pub skill_level_exprs: [String; 4],
    /// `NpcS.txt` `AuraSkillId` / `AuraSkillLevel`.
    pub aura_skill: (u16, i32),
    /// `NpcS.txt` `PasstSkillId` / `PasstSkillLevel`.
    pub passive_skill: (u16, i32),
    /// 10 base elemental damage columns (`Physical/Poison/Cold/Fire/Lighting` × `DamageBase/MagicBase`).
    pub base_elem_damage: NpcBaseElemDamage,
    pub revive_ticks: u64,
    pub has_drops: bool,
    pub drop_rate_file: String,
    /// `NpcS.txt` `Treasure` column: number of drop rolls per death (`jx_linux_y::KNpc::DeathPunish`).
    pub treasure: i32,
}

#[derive(Default)]
pub struct NpcTemplateTable {
    pub rows: Vec<NpcTemplate>,
}

/// Ten elemental base damage columns from `NpcS.txt` copied by `KNpc::LoadDataFromTemplate` (`0x0809ffe0`).
/// Channel order: `[0] = Physical, [1] = Poison, [2] = Cold, [3] = Fire, [4] = Lightning`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NpcBaseElemDamage {
    pub damage_base: [(i32, i32); 5],
    pub magic_base: [(i32, i32); 5],
}

/// Applies an NPC's `PasstSkillId` / `PasstSkillLevel` passive attributes onto its stats.
/// Skips post-SHXT passive skills (outside the SHXT skill cap).
pub fn apply_npc_passive_skill<S: ScriptSource + ?Sized>(
    npc: &mut NpcInstance,
    root: &S,
    tables: &jx_player::PlayerTables,
) {
    let (sid, lv) = npc.passive_skill;
    if sid == 0 || lv <= 0 {
        return;
    }
    let Some(sdef) = tables.skill_def(sid) else {
        return;
    };
    if sdef.lvl_set_script.is_empty() && sdef.lvl_settings.is_empty() {
        return;
    }
    let norm_script = sdef.lvl_set_script.replace('/', "\\");
    let attribs = jx_player::skill_eval::eval_skill_script_attribs(root, &norm_script, &sdef.lvl_settings, lv);
    for (k, (v1, _, _)) in attribs {
        match k.as_str() {
            "physicsres_p" => npc.phys_res += v1,
            "fireres_p" => npc.fire_res += v1,
            "coldres_p" => npc.cold_res += v1,
            "lightingres_p" => npc.light_res += v1,
            "poisonres_p" => npc.poison_res += v1,
            "allres_p" => {
                npc.phys_res += v1;
                npc.fire_res += v1;
                npc.cold_res += v1;
                npc.light_res += v1;
                npc.poison_res += v1;
            }
            "lifemax_v" => {
                npc.hp_max = (npc.hp_max + v1).max(1);
                npc.hp = npc.hp_max;
            }
            "lifemax_p" => {
                let delta = (npc.hp_max as i64 * v1 as i64 / 100) as i32;
                npc.hp_max = (npc.hp_max + delta).max(1);
                npc.hp = npc.hp_max;
            }
            "lifereplenish_v" => npc.life_replenish += v1,
            "adddefense_v" => npc.def = (npc.def + v1).max(0),
            "attackratingenhance_p" => {
                let delta = (npc.ar as i64 * v1 as i64 / 100) as i32;
                npc.ar = (npc.ar + delta).max(0);
            }
            "fasthitrecover_v" => npc.hit_recover += v1,
            _ => {}
        }
    }
}

/// Parses an integer column that may contain a `base|slope` expression (e.g. `"1|0.2"` → `1`).
pub fn parse_pipe_base_int(raw: &str, default: i32) -> i32 {
    let s = raw.trim();
    if s.is_empty() {
        return default;
    }
    let head = s.split('|').next().unwrap_or(s).trim();
    head.parse::<i32>()
        .or_else(|_| head.parse::<f64>().map(|v| v.round() as i32))
        .unwrap_or(default)
}

/// Evaluates an `NpcS.txt` `base|slope` expression (e.g. `"1|0.2"`) at `npc_level`.
pub fn eval_pipe_level_expr(raw: &str, npc_level: i32, default: i32) -> i32 {
    let s = raw.trim();
    if s.is_empty() {
        return default;
    }
    let mut parts = s.split('|');
    let base = parts
        .next()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(default as f64);
    let slope = parts
        .next()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(0.0);
    (base + slope * npc_level.max(0) as f64).round() as i32
}

impl NpcTemplateTable {
    pub fn get(&self, template_id: i32) -> Option<&NpcTemplate> {
        usize::try_from(template_id).ok().and_then(|idx| self.rows.get(idx))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiDecision {
    Idle,
    CommonAction,
    ReturnToOrigin,
    FollowAttack { skill_slot: usize },
    SelfHealSkill(usize),
    Flee(i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowAttackAction {
    None,
    CastSkill { skill_id: u16, skill_lv: i32 },
    WalkTo { x: i32, y: i32 },
}

/// Hostility check using `pk::camp_relation` (`k71u`: select players & hostile bots by camp).
#[inline]
pub fn is_hostile_camp(npc_camp: Option<i32>, target_camp: i32) -> bool {
    match npc_camp {
        Some(c) => jx_player::pk_config::camp_relation(c, target_camp) == jx_player::pk_config::Relation::Enemy,
        None => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpcState {
    Stand,
    Walk,
    Attack { until: u64 },
    Hurt { until: u64 },
    Dead { death_tick: u64, revive_at: u64 },
}

impl NpcState {
    pub fn protocol_name(&self) -> &'static str {
        match self {
            Self::Stand => "stand",
            Self::Walk => "walk",
            Self::Attack { .. } => "attack",
            Self::Hurt { .. } => "hurt",
            Self::Dead { .. } => "dead",
        }
    }

    pub fn is_dead(&self) -> bool {
        matches!(self, Self::Dead { .. })
    }
}

/// Shared combat status container (curses, poison DoT, slow, stun) used identically
/// for both PvE (`NpcInstance`) and PvP (`Role`) targets.
#[derive(Clone, Debug, Default)]
pub struct CombatStatus {
    pub slow_until: u64,
    pub stun_until: u64,
    /// `KNpc::DoHurt` (`0x08099270`) stagger end tick (shared by PvE and PvP, `ecs8`).
    pub hurt_until: u64,
    pub poison_ticks: u16,
    pub poison_dmg: i32,
    pub next_poison_tick: u64,
    pub poison_interval: u64,
    pub poison_caster: Option<String>,
    pub curses: Vec<NpcCurseState>,
}

impl CombatStatus {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Returns `true` when stunned or staggered (`DoHurt`), blocking move/cast/attack.
    #[inline]
    pub fn is_locked(&self, now: u64) -> bool {
        now < self.stun_until || now < self.hurt_until
    }

    /// Mirrors `KNpc::DoHurt` (`jx_linux_y` `0x08099270`, SHXT scope):
    /// shared by both players (`Role`) and monsters (`NpcInstance`).
    /// - ignored if already hurt, dead, or `hit_recover >= 100`
    /// - triggers with 50% chance (`g_Random(100) > 49`)
    /// - duration is `(hurt_frame * (100 - hit_recover) / 100).max(1)` frames
    pub fn try_do_hurt(
        &mut self,
        now: u64,
        hurt_frame: i32,
        hit_recover: i32,
        is_dead: bool,
        seed: u64,
    ) -> bool {
        if is_dead || now < self.hurt_until || hit_recover >= 100 {
            return false;
        }
        if rng_percent(seed) < 50 {
            return false;
        }
        let frames = (hurt_frame.max(1) * (100 - hit_recover) / 100).max(1) as u64;
        self.hurt_until = now + frames;
        true
    }

    pub fn prune_curses(&mut self, now: u64) {
        if !self.curses.is_empty() {
            self.curses.retain(|c| now < c.until_tick);
        }
    }

    /// Applies or refreshes a curse/debuff (`KNpc::SetStateSkillEffect` `0x080a11b0`).
    /// - Lower `level`: ignored.
    /// - Same `level`: refreshes duration (`until_tick`).
    /// - Higher `level`: replaces level & attributes, KEEPS existing `until_tick`.
    /// - Does NOT retroactively modify running `m_PoisonState` (`poison_ticks`).
    pub fn apply_curse(&mut self, now: u64, curse: &jx_player::EvaluatedCurse) {
        self.prune_curses(now);
        let new_until = now.saturating_add(curse.duration_frames.max(18));
        if let Some(existing) = self.curses.iter_mut().find(|c| c.skill_id == curse.skill_id) {
            if curse.level < existing.level {
                return;
            }
            if curse.level == existing.level {
                existing.until_tick = new_until;
                return;
            }
            let keep_until = existing.until_tick;
            *existing = NpcCurseState {
                skill_id: curse.skill_id,
                level: curse.level,
                state_special_id: curse.state_special_id,
                until_tick: keep_until,
                poison_time_reduce_p: curse.poison_time_reduce_p,
                freeze_time_reduce_p: curse.freeze_time_reduce_p,
                stun_time_reduce_p: curse.stun_time_reduce_p,
                poison_res_p: curse.poison_res_p,
                fire_res_p: curse.fire_res_p,
                cold_res_p: curse.cold_res_p,
                light_res_p: curse.light_res_p,
                phys_res_p: curse.phys_res_p,
                all_res_p: curse.all_res_p,
                def_add: curse.def_add,
                walk_speed_p: curse.walk_speed_p,
                melee_return_p: curse.melee_return_p,
                ar_pct: curse.ar_pct,
                phys_dmg_p: curse.phys_dmg_p,
                hit_recover_v: curse.hit_recover_v,
                life_replenish_v: curse.life_replenish_v,
                deadly_strike_p: curse.deadly_strike_p,
                cast_speed_v: curse.cast_speed_v,
                range_return_p: curse.range_return_p,
                mana_replenish_v: curse.mana_replenish_v,
            };
            return;
        }
        self.curses.push(NpcCurseState {
            skill_id: curse.skill_id,
            level: curse.level,
            state_special_id: curse.state_special_id,
            until_tick: new_until,
            poison_time_reduce_p: curse.poison_time_reduce_p,
            freeze_time_reduce_p: curse.freeze_time_reduce_p,
            stun_time_reduce_p: curse.stun_time_reduce_p,
            poison_res_p: curse.poison_res_p,
            fire_res_p: curse.fire_res_p,
            cold_res_p: curse.cold_res_p,
            light_res_p: curse.light_res_p,
            phys_res_p: curse.phys_res_p,
            all_res_p: curse.all_res_p,
            def_add: curse.def_add,
            walk_speed_p: curse.walk_speed_p,
            melee_return_p: curse.melee_return_p,
            ar_pct: curse.ar_pct,
            phys_dmg_p: curse.phys_dmg_p,
            hit_recover_v: curse.hit_recover_v,
            life_replenish_v: curse.life_replenish_v,
            deadly_strike_p: curse.deadly_strike_p,
            cast_speed_v: curse.cast_speed_v,
            range_return_p: curse.range_return_p,
            mana_replenish_v: curse.mana_replenish_v,
        });
    }

    pub fn curse_melee_return_p(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.melee_return_p).sum()
    }

    pub fn curse_ar_pct(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.ar_pct).sum()
    }

    pub fn curse_phys_dmg_p(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.phys_dmg_p).sum()
    }

    pub fn curse_hit_recover_v(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.hit_recover_v).sum()
    }

    pub fn curse_cast_speed_v(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.cast_speed_v).sum()
    }

    pub fn curse_range_return_p(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.range_return_p).sum()
    }

    pub fn curse_life_replenish_v(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.life_replenish_v).sum()
    }

    pub fn curse_deadly_strike_p(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.deadly_strike_p).sum()
    }

    pub fn curse_mana_replenish_v(&self, now: u64) -> i32 {
        self.curses.iter().filter(|c| now < c.until_tick).map(|c| c.mana_replenish_v).sum()
    }

    pub fn curse_def_add(&self, now: u64) -> i32 {
        self.curses
            .iter()
            .filter(|c| now < c.until_tick)
            .map(|c| c.def_add)
            .sum()
    }

    pub fn curse_walk_speed_p(&self, now: u64) -> i32 {
        self.curses
            .iter()
            .filter(|c| now < c.until_tick)
            .map(|c| c.walk_speed_p)
            .sum()
    }

    pub fn poison_time_reduce_p(&self, now: u64) -> i32 {
        self.curses
            .iter()
            .filter(|c| now < c.until_tick)
            .map(|c| c.poison_time_reduce_p)
            .sum()
    }

    pub fn freeze_time_reduce_p(&self, now: u64) -> i32 {
        self.curses
            .iter()
            .filter(|c| now < c.until_tick)
            .map(|c| c.freeze_time_reduce_p)
            .sum()
    }

    pub fn stun_time_reduce_p(&self, now: u64) -> i32 {
        self.curses
            .iter()
            .filter(|c| now < c.until_tick)
            .map(|c| c.stun_time_reduce_p)
            .sum()
    }

    pub fn scale_poison_time(&self, base_frames: u64, now: u64) -> u64 {
        apply_poison_or_stun_time_reduce(base_frames, self.poison_time_reduce_p(now)).max(1)
    }

    pub fn scale_freeze_time(&self, base_frames: u64, now: u64) -> u64 {
        apply_freeze_time_reduce(base_frames, self.freeze_time_reduce_p(now)).max(1)
    }

    pub fn scale_stun_time(&self, base_frames: u64, now: u64) -> u64 {
        apply_poison_or_stun_time_reduce(base_frames, self.stun_time_reduce_p(now)).max(1)
    }

    pub fn curse_res_delta(&self, now: u64, elem: Option<jx_player::SkillElement>) -> i32 {
        self.curses
            .iter()
            .filter(|c| now < c.until_tick)
            .map(|c| {
                c.all_res_p
                    + match elem {
                        Some(jx_player::SkillElement::Fire) => c.fire_res_p,
                        Some(jx_player::SkillElement::Cold) => c.cold_res_p,
                        Some(jx_player::SkillElement::Light) => c.light_res_p,
                        Some(jx_player::SkillElement::Poison) => c.poison_res_p,
                        None => c.phys_res_p,
                    }
            })
            .sum()
    }

    pub fn active_curse_state_ids(&self, now: u64) -> Vec<u16> {
        let mut ids = Vec::new();
        for c in &self.curses {
            if now < c.until_tick && c.state_special_id > 0 && !ids.contains(&c.state_special_id) {
                ids.push(c.state_special_id);
            }
        }
        ids
    }

    /// Unified `KNpc::ReceiveDamage` (`0x080a1ff3..0x080a2010`) + `KNpc::AddPoisonState` (`0x08091c10`).
    /// `extra_reduce_pct` is the player's equipment `poison_reduce` (0 for NPCs).
    /// Applies poison time reduce ONLY to `t2` of the incoming hit before mixing into `(d1, t1, c1)`.
    pub fn apply_poison_mix(
        &mut self,
        now: u64,
        caster_acct: &str,
        dmg: i32,
        ticks: u16,
        interval: u64,
        extra_reduce_pct: i32,
    ) {
        if dmg <= 0 || ticks == 0 {
            return;
        }
        let iv = interval.max(1);
        let raw_t2 = (ticks as u64).saturating_mul(iv).max(iv);
        // `KNpc::ReceiveDamage` (`0x080a1dd0`): curse and equipment/buff reduction sum into ONE stat,
        // applied ONLY to the incoming hit's `t2` before `AddPoisonState` mixes it.
        let total_reduce = self.poison_time_reduce_p(now) + extra_reduce_pct;
        let t2 = apply_poison_or_stun_time_reduce(raw_t2, total_reduce).max(1);
        let (final_d, final_t, final_c) = if self.poison_ticks > 0 && self.poison_dmg > 0 {
            let d1 = self.poison_dmg as u64;
            let c1 = (if self.poison_interval > 0 { self.poison_interval } else { iv }).clamp(1, 120);
            let t1 = (self.poison_ticks as u64).saturating_mul(c1).max(c1);
            let d2 = dmg as u64;
            let c2 = iv;
            let mixed_d = (((c1 + c2) * d1 / c1) + ((c1 + c2) * d2 / c2)) / 2;
            let denom = (d1 * c2 + d2 * c1).max(1);
            let mixed_t = (t1 * d1 * c2 + t2 * d2 * c1) / denom;
            let mixed_c = ((c1 + c2) / 2).max(1);
            (mixed_d, mixed_t, mixed_c)
        } else {
            (dmg as u64, t2, iv)
        };
        self.poison_dmg = final_d.clamp(1, i32::MAX as u64) as i32;
        self.poison_ticks = final_t.div_ceil(final_c).clamp(1, 2000) as u16;
        self.poison_interval = final_c;
        self.next_poison_tick = if self.next_poison_tick > now {
            self.next_poison_tick.min(now + final_c)
        } else {
            now + final_c
        };
        self.poison_caster = Some(caster_acct.to_string());
    }

    /// Mirrors `KNpcAttribModify::PoisonDamageReduceV` (`0x080ae070`, attr `109`):
    /// directly subtracts `reduce_v` from `m_PoisonState.nValue[0]`; clears poison if `< 1`.
    pub fn apply_poison_damage_reduce(&mut self, reduce_v: i32) {
        if reduce_v <= 0 || self.poison_ticks == 0 {
            return;
        }
        let next = self.poison_dmg - reduce_v;
        self.poison_dmg = next;
        if next < 1 {
            self.poison_dmg = 0;
            self.poison_ticks = 0;
            self.poison_interval = 0;
            self.poison_caster = None;
        }
    }
}

/// Shared damage return (`magic_meleedamagereturn_v/_p`, `magic_rangedamagereturn_v/_p`)
/// used by both PvE (monster-vs-player) and PvP (`pk::strike`).
#[inline]
pub fn calc_damage_return(flat: i32, pct: i32, dmg: i32) -> i32 {
    flat.max(0) + dmg.max(0) * pct.max(0) / 100
}

/// Mirrors `KNpc::CalcDamage` (`0x0809e790`) for `damage_return`:
/// flat + percent return is computed once **per non-zero damage channel** before PK `rate`,
/// then each channel's return passes through `returnres_p` (capped at `MAX_RESIST_CAP` = 95%)
/// and PK `rate`.
pub fn calc_return_damage_mitigated(
    flat: i32,
    pct: i32,
    channels: &[i32],
    return_res_p: i32,
    pk_rate: i32,
) -> i32 {
    let res = return_res_p.min(MAX_RESIST_CAP);
    let mut sum = 0i64;
    for &ch in channels {
        if ch <= 0 {
            continue;
        }
        let raw = calc_damage_return(flat, pct, ch);
        if raw <= 0 {
            continue;
        }
        let after_res = (raw as i64 * (100 - res) as i64) / 100;
        let after_pk = (after_res * pk_rate as i64) / 100;
        sum += after_pk.max(0);
    }
    sum.min(i32::MAX as i64) as i32
}

/// Mirrors `KNpc::DoKnockBack` (`0x08099b80`) + `KNpc::TestMovePos` (`0x08099900`):
/// moves `(src_x, src_y)` away from `(atk_x, atk_y)` up to `dist` mps units (default `64` if `<= 0`),
/// stopping at the last walkable point before an obstacle.
pub fn knockback_pos(
    src_x: i32,
    src_y: i32,
    atk_x: i32,
    atk_y: i32,
    dist: i32,
    world: i32,
    obstacles: &impl Lookup<CellKey, grid2d::ObstacleGrid>,
) -> (i32, i32) {
    let dx = (src_x - atk_x) as f64;
    let dy = (src_y - atk_y) as f64;
    let len = dx.hypot(dy);
    if len < 1.0 {
        return (src_x, src_y);
    }
    let d = if dist > 0 { dist } else { 64 };
    let ux = dx / len;
    let uy = dy / len;
    if obstacles.is_empty() {
        return (
            src_x + (ux * d as f64) as i32,
            src_y + (uy * d as f64) as i32,
        );
    }
    let step = 8;
    let mut last_x = src_x;
    let mut last_y = src_y;
    let mut s = step;
    while s <= d {
        let nx = src_x + (ux * s as f64) as i32;
        let ny = src_y + (uy * s as f64) as i32;
        if !walkable(obstacles, world, nx, ny) {
            break;
        }
        last_x = nx;
        last_y = ny;
        s += step;
    }
    if s > d {
        let nx = src_x + (ux * d as f64) as i32;
        let ny = src_y + (uy * d as f64) as i32;
        if walkable(obstacles, world, nx, ny) {
            last_x = nx;
            last_y = ny;
        }
    }
    (last_x, last_y)
}

/// Shared resistance cap (`0x5f = 95`) verified in `KNpc::CalcDamage` (`0x0809e790`)
/// and `KNpc::CalcCurRes` (`0x08090320`). Shared by both PvE and PvP (`5ufx`).
pub const MAX_RESIST_CAP: i32 = 95;
/// Shared lower bound for resistance after curses and five-element counter reduction.
pub const MIN_RESIST_FLOOR: i32 = -150;

/// Shared per-channel resistance mitigation used by both PvE (`NpcInstance`) and PvP (`Role`).
///
/// Mirrors `KNpc::CalcDamage` (`0x0809e790`), `KNpc::CalcCurRes` (`0x08090320`), and
/// `KNpc::ModifyAllMaxRes` (`0x08091b90`, SHXT scope: lowers all 5 max resists by `series_delta / 7`).
#[inline]
pub fn mitigate_channel(
    raw_dmg: i32,
    base_res: i32,
    curse_delta: i32,
    series_delta: i32,
    min_res: i32,
    max_res: i32,
) -> i32 {
    let eff_max = (max_res + series_delta / 7).min(MAX_RESIST_CAP);
    let mut res = base_res + curse_delta + series_delta;
    if res > eff_max {
        res = ((res - eff_max) * (MAX_RESIST_CAP - eff_max)) / 400 + eff_max;
    }
    let res = res.clamp(min_res, MAX_RESIST_CAP);
    ((raw_dmg.max(1) as i64 * (100 - res) as i64) / 100).max(1) as i32
}

/// Shared element effect application (`slow`, `poison`, `stun`) used by both PvE and PvP.
///
/// Mirrors the status side-effects in `KNpc::ReceiveDamage` (`0x080a1dd0`).
#[allow(clippy::too_many_arguments)]
pub fn apply_hit_element_effects(
    status: &mut CombatStatus,
    now: u64,
    caster_acct: &str,
    eval: &jx_player::EvaluatedSkillDamage,
    elem: Option<jx_player::SkillElement>,
    skill_lv: i32,
    freeze_reduce_pct: i32,
    stun_reduce_pct: i32,
    poison_reduce_pct: i32,
    poison_dmg_reduce: i32,
    eq_poison_dmg: i32,
    default_poison_ticks: u16,
    default_poison_interval: u64,
    default_light_stun_frames: u64,
    seed: u64,
) {
    apply_hit_element_effects_with_series_delta(
        status,
        now,
        caster_acct,
        eval,
        elem,
        skill_lv,
        freeze_reduce_pct,
        stun_reduce_pct,
        poison_reduce_pct,
        poison_dmg_reduce,
        eq_poison_dmg,
        0,
        default_poison_ticks,
        default_poison_interval,
        default_light_stun_frames,
        seed,
    );
}

/// Same as `apply_hit_element_effects`, plus `series_delta` (`-seriesdamage_p` when countering)
/// scaled onto poison DoT before `AddPoisonState` (`KNpc::ReceiveDamage`, `0x080a2018`).
#[allow(clippy::too_many_arguments)]
pub fn apply_hit_element_effects_with_series_delta(
    status: &mut CombatStatus,
    now: u64,
    caster_acct: &str,
    eval: &jx_player::EvaluatedSkillDamage,
    elem: Option<jx_player::SkillElement>,
    skill_lv: i32,
    freeze_reduce_pct: i32,
    stun_reduce_pct: i32,
    poison_reduce_pct: i32,
    poison_dmg_reduce: i32,
    eq_poison_dmg: i32,
    series_delta: i32,
    default_poison_ticks: u16,
    default_poison_interval: u64,
    default_light_stun_frames: u64,
    seed: u64,
) {
    // Cold slow: do not refresh while already slowed (`7hc7`, `0x08092810` / `0x080ae930`).
    if eval.slow_frames > 0 && now >= status.slow_until {
        let total_freeze_reduce = status.freeze_time_reduce_p(now) + freeze_reduce_pct;
        let t = apply_freeze_time_reduce(eval.slow_frames, total_freeze_reduce);
        if t > 0 {
            status.slow_until = now + t;
        }
    }

    // Skill poison: only apply when the skill/hit actually carries `eval.poison_dmg > 0`.
    // Do not synthesize fallback poison damage from `skill_lv` when effect attributes are missing.
    let _ = (elem, skill_lv);
    let scale_series = |d: i32| -> i32 {
        if series_delta != 0 {
            ((d as i64) * (100 - series_delta as i64) / 100).max(1) as i32
        } else {
            d
        }
    };
    if eval.poison_dmg > 0 {
        let ticks = if eval.poison_ticks > 0 {
            eval.poison_ticks as u16
        } else {
            default_poison_ticks.max(1)
        };
        let interval = if eval.poison_interval > 0 {
            eval.poison_interval
        } else {
            default_poison_interval.max(1)
        };
        status.apply_poison_mix(
            now,
            caster_acct,
            scale_series(eval.poison_dmg),
            ticks,
            interval,
            poison_reduce_pct,
        );
    }
    if eq_poison_dmg > 0 {
        let c2 = (10u64 * (100 - eval.poison_enh.clamp(0, 99)) as u64 / 100).max(1);
        let ticks = 60u64.div_ceil(c2).clamp(1, 2000) as u16;
        status.apply_poison_mix(
            now,
            caster_acct,
            scale_series(eq_poison_dmg),
            ticks,
            c2,
            poison_reduce_pct,
        );
    }
    if poison_dmg_reduce > 0 {
        status.apply_poison_damage_reduce(poison_dmg_reduce);
    }

    // Stun (`KNpc::ReceiveDamage` `0x080a1dd0`): equipment adds to chance only; the duration
    // comes from the skill (`eval.stun_frames`), and an active stun is not extended.
    let _ = default_light_stun_frames;
    if now >= status.stun_until && eval.stun_frames > 0 {
        let stun_frames = roll_stun_frames(eval.stun_pct, eval.stun_frames, seed ^ 0x57A1);
        if stun_frames > 0 {
            let total_stun_reduce = status.stun_time_reduce_p(now) + stun_reduce_pct;
            let t = apply_poison_or_stun_time_reduce(stun_frames, total_stun_reduce);
            if t > 0 {
                status.stun_until = status.stun_until.max(now + t);
            }
        }
    }
}

pub use jx_player::{
    apply_freeze_time_reduce, apply_poison_or_stun_time_reduce, FREEZE_TIME_REDUCE_MAX,
    POISON_STUN_TIME_REDUCE_MAX,
};

/// `defMAX_CALC_EXP_NUM` in `KNpcDeathCalcExp.h:13` (`0x24 / 0xc = 3` in `jx_linux_y`).
pub const MAX_CALC_EXP_NUM: usize = 3;

/// `defMAX_CALC_EXP_TIME` in `KNpcDeathCalcExp.h:14` (`0x4b0 = 1200` frames in `jx_linux_y`).
pub const MAX_CALC_EXP_TIME: u32 = 1200;

/// One damage-tracking slot in `KNpcDeathCalcExp`.
/// When the attacker belongs to a party, `attack_acct` stores the party leader's account
/// (matching `g_Team[teamId].m_nCaptain` in `KNpcDeathCalcExp::AddDamage` / `0x080b2770`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalcExpSlot {
    pub attack_acct: String,
    pub total_damage: i64,
    pub time_left: u32,
}

/// Tracks up to 3 attacking parties (solo players or teams keyed by leader account)
/// with a 1200-frame decay timer (`KNpcDeathCalcExp`, `jx_linux_y` `0x080b2710..0x080b2b80`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NpcDeathCalcExp {
    pub slots: [CalcExpSlot; MAX_CALC_EXP_NUM],
}

impl NpcDeathCalcExp {
    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            slot.attack_acct.clear();
            slot.total_damage = 0;
            slot.time_left = 0;
        }
    }

    /// Mirrors `KNpcDeathCalcExp::Active()` (`0x080b2710`): decrements each occupied slot's
    /// timer and clears the slot once it reaches 0.
    pub fn active(&mut self) {
        for slot in &mut self.slots {
            if slot.attack_acct.is_empty() {
                continue;
            }
            slot.time_left = slot.time_left.saturating_sub(1);
            if slot.time_left == 0 {
                slot.attack_acct.clear();
                slot.total_damage = 0;
            }
        }
    }

    /// Mirrors `KNpcDeathCalcExp::AddDamage` (`0x080b2770`).
    /// `party_key_acct` must already be resolved to the team leader if the attacker is in a team.
    pub fn add_damage(&mut self, party_key_acct: &str, damage: i32) {
        if party_key_acct.is_empty() || damage <= 0 {
            return;
        }
        for slot in &mut self.slots {
            if slot.attack_acct == party_key_acct {
                slot.total_damage = slot.total_damage.saturating_add(damage as i64);
                slot.time_left = MAX_CALC_EXP_TIME;
                return;
            }
        }
        for slot in &mut self.slots {
            if slot.attack_acct.is_empty() {
                slot.attack_acct = party_key_acct.to_string();
                slot.total_damage = damage as i64;
                slot.time_left = MAX_CALC_EXP_TIME;
                return;
            }
        }
    }

    /// Returns all non-empty `(party_key_acct, total_damage)` slots and clears the tracker.
    pub fn take_entries(&mut self) -> Vec<(String, i64)> {
        let mut out = Vec::with_capacity(MAX_CALC_EXP_NUM);
        for slot in &mut self.slots {
            if !slot.attack_acct.is_empty() && slot.total_damage > 0 {
                out.push((std::mem::take(&mut slot.attack_acct), slot.total_damage));
            } else {
                slot.attack_acct.clear();
            }
            slot.total_damage = 0;
            slot.time_left = 0;
        }
        out
    }
}

#[derive(Clone, Debug)]
pub struct NpcInstance {
    pub id: u32,
    pub world: i32,
    pub template: i32,
    pub name: String,
    pub base_name: String,
    pub script: String,
    pub kind: i16,
    pub level: i16,
    /// `0` = normal, `1` = Quái Tinh Anh (xanh, `KNpcGold`), `2` = Boss Hoàng Kim / Thủ Lĩnh (vàng).
    pub elite: u8,
    /// Mirrors `KNpcGold::m_nIsGold` (set from `KSPNpc::bSpecialNpc`).
    pub can_be_gold: bool,
    /// Mirrors `KNpcGold::m_nIsGolding` + `m_nGoldType` (index into `NpcGoldTemplateTable`).
    pub gold_type: Option<usize>,
    pub cur_frame: i16,
    pub spawn_x: i32,
    pub spawn_y: i32,
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub hp_max: i32,
    pub exp: i32,
    pub ar: i32,
    pub def: i32,
    pub min_dmg: i32,
    pub max_dmg: i32,
    pub walk_speed: i32,
    pub run_speed: i32,
    /// `NpcS.txt` `AttackSpeed` (frames between attacks at 18 FPS).
    pub attack_frame: u64,
    /// `NpcS.txt` `CastSpeed` (frames between casts at 18 FPS).
    pub cast_frame: u64,
    /// Authentic `NpcS.txt` `AIMode`: `1..=3` = aggressive (auto-aggro in `vision_radius`), `4..=6` = passive.
    pub ai_mode: i32,
    /// `NpcS.txt` `AIParam1..AIParam9`.
    pub ai_params: [i32; 9],
    /// `NpcS.txt` `AIMaxTime`.
    pub ai_max_time: u8,
    pub vision_radius: i32,
    pub active_radius: i32,
    /// Mirrors `KNpc::m_CurrentActiveRadius` used by `KNpcAI::CommonAction` / `KeepActiveRange`.
    pub current_active_radius: i32,
    /// Resolved `Skill1/Level1 .. Skill4/Level4` for this NPC instance's level.
    pub skills: [(u16, i32); 4],
    pub aura_skill: (u16, i32),
    pub passive_skill: (u16, i32),
    /// 10 base elemental damage columns from `NpcS.txt`.
    pub base_elem_damage: NpcBaseElemDamage,
    pub phys_res: i32,
    pub fire_res: i32,
    pub cold_res: i32,
    pub light_res: i32,
    pub poison_res: i32,
    pub phys_res_max: i32,
    pub fire_res_max: i32,
    pub cold_res_max: i32,
    pub light_res_max: i32,
    pub poison_res_max: i32,
    /// `m_CurrentFatallyStrikeRes` (`fatallystrikeres_p`, attrib 173).
    pub fatally_strike_res: i32,
    pub life_replenish: i32,
    pub hit_recover: i32,
    pub hurt_frame: i32,
    pub base_hp_max: i32,
    pub base_exp: i32,
    pub base_ar: i32,
    pub base_def: i32,
    pub base_min_dmg: i32,
    pub base_max_dmg: i32,
    pub base_walk_speed: i32,
    pub base_has_drops: bool,
    pub base_treasure: i32,
    pub base_phys_res: i32,
    pub base_fire_res: i32,
    pub base_cold_res: i32,
    pub base_light_res: i32,
    pub base_poison_res: i32,
    pub base_phys_res_max: i32,
    pub base_fire_res_max: i32,
    pub base_cold_res_max: i32,
    pub base_light_res_max: i32,
    pub base_poison_res_max: i32,
    pub base_life_replenish: i32,
    pub series: u8,
    pub treasure: i32,
    pub revive_ticks: u64,
    pub has_drops: bool,
    pub drop_rate_file: String,
    pub state: NpcState,
    pub aggro: Option<String>,
    pub next_attack_tick: u64,
    pub patrol_target: Option<(i32, i32)>,
    pub next_patrol_tick: u64,
    /// `KNpc::m_NextAITime` (`KNpcAI::Activate` `0x080a92d0`, `CheckAttackTarget` `0x080a3640`).
    pub next_ai_tick: u64,
    /// True when the active `patrol_target` was committed by `FollowAttack::WalkTo`.
    pub patrol_is_chase: bool,
    /// Shared combat status (slow, stun, poison DoT, curses) used identically for PvE and PvP (`q32w`).
    pub status: CombatStatus,
    pub death_calc_exp: NpcDeathCalcExp,
    /// Per-instance camp override set by Lua `SetNpcCurCamp`.
    pub cur_camp: Option<i32>,
}

/// Active curse/debuff applied to an NPC (e.g. Vạn Độc Thực Tâm, Xuyên Tâm Độc Thích, Xích Diệm Thực Thiên).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcCurseState {
    pub skill_id: u16,
    pub level: i32,
    pub state_special_id: u16,
    pub until_tick: u64,
    pub poison_time_reduce_p: i32,
    pub freeze_time_reduce_p: i32,
    pub stun_time_reduce_p: i32,
    pub poison_res_p: i32,
    pub fire_res_p: i32,
    pub cold_res_p: i32,
    pub light_res_p: i32,
    pub phys_res_p: i32,
    pub all_res_p: i32,
    pub def_add: i32,
    pub walk_speed_p: i32,
    pub melee_return_p: i32,
    pub ar_pct: i32,
    pub phys_dmg_p: i32,
    pub hit_recover_v: i32,
    pub life_replenish_v: i32,
    pub deadly_strike_p: i32,
    pub cast_speed_v: i32,
    pub range_return_p: i32,
    pub mana_replenish_v: i32,
}

impl NpcInstance {
    /// Adds `NpcS.txt` `Physical/Poison/Cold/Fire/Lighting` `*DamageBase` (outer/physical)
    /// or `*MagicBase` (inner/magic) onto an evaluated NPC skill hit.
    pub fn apply_base_elem_damage(&self, eval: &mut jx_player::EvaluatedSkillDamage, seed: u64) {
        let arr = if eval.is_outer {
            &self.base_elem_damage.damage_base
        } else {
            &self.base_elem_damage.magic_base
        };
        let roll_ch = |i: usize| {
            let (lo, hi) = arr[i];
            if hi > 0 {
                damage_roll(lo.max(0), hi, seed ^ (0xE1E0_0000u64 + i as u64 * 0x101))
            } else {
                0
            }
        };
        let phys = roll_ch(0);
        let poison = roll_ch(1);
        let cold = roll_ch(2);
        let fire = roll_ch(3);
        let light = roll_ch(4);
        if phys > 0 {
            eval.phys_dmg += phys;
        }
        if poison > 0 {
            eval.eq_poison += poison;
        }
        if cold > 0 {
            eval.eq_cold += cold;
        }
        if fire > 0 {
            eval.eq_fire += fire;
        }
        if light > 0 {
            eval.eq_light += light;
        }
    }

    /// Mirrors `KNpc::LoadDataFromTemplate` / `KNpc::CalcDamage` resistance math.
    /// Records player/team damage against this NPC (`KNpc.cpp:2340` + `KNpcDeathCalcExp::AddDamage`),
    /// clamped to remaining HP. Call this **before** subtracting `raw_dmg` from `self.hp`.
    pub fn record_damage(&mut self, party_key_acct: &str, raw_dmg: i32) {
        if self.kind != 0 {
            return;
        }
        let clamped = raw_dmg.max(0).min(self.hp.max(0));
        self.death_calc_exp.add_damage(party_key_acct, clamped);
    }

    /// Mirrors `KNpcAI::ProcessAIType01..03` (`AIMode 1..=3` actively scan for enemies within `VisionRadius`).
    #[inline]
    pub fn can_attack(&self) -> bool {
        self.max_dmg > 0 || self.skills.iter().any(|(id, _)| *id > 0)
    }

    pub fn is_aggressive(&self) -> bool {
        matches!(self.ai_mode, 1..=3)
            && self.kind == 0
            && self.can_attack()
            && self.walk_speed > 0
            && self.vision_radius > 0
            && self.active_radius > 0
    }

    /// Mirrors `KNpcAI::CommonAction` (`jx_linux_y` `0x080a6210`).
    /// Returns `None` for `do_stand` (`kind == 3`, dialog NPC), or `Some((tx, ty))` for `do_walk`.
    pub fn common_action(&self, rng: &mut impl FnMut(u32) -> u32) -> Option<(i32, i32)> {
        if self.kind == 3 {
            return None;
        }
        let mut off_x = 0i32;
        let mut off_y = 0i32;
        if rng(100) > 79 {
            let half = (self.current_active_radius / 2).max(1) as u32;
            let mut rx = rng(half) as i32;
            let mut ry = rng(half) as i32;
            if (rx & 1) != 0 {
                rx = -rx;
            }
            if (ry & 1) != 0 {
                ry = -ry;
            }
            off_x = rx;
            off_y = ry;
        }
        Some((self.spawn_x + off_x, self.spawn_y + off_y))
    }

    /// Mirrors `KNpcAI::KeepActiveRange` (`jx_linux_y` `0x080a64a0`).
    /// Returns `Some((spawn_x, spawn_y))` when the NPC must walk back to origin (`TRUE`),
    /// or `None` when inside active range (`FALSE`, resetting `current_active_radius = active_radius`).
    pub fn keep_active_range(&mut self) -> Option<(i32, i32)> {
        let dx = (self.spawn_x - self.x) as i64;
        let dy = (self.spawn_y - self.y) as i64;
        let dist_sq = dx * dx + dy * dy;
        let act = self.active_radius as i64;
        if dist_sq > act * act {
            self.current_active_radius = self.active_radius >> 1;
        }
        let cur_act = self.current_active_radius as i64;
        if dist_sq > cur_act * cur_act {
            return Some((self.spawn_x, self.spawn_y));
        }
        self.current_active_radius = self.active_radius;
        None
    }

    /// Mirrors `KNpcAI::Flee` (`jx_linux_y` `0x080a6330`).
    /// Computes the exact flee walk destination `(tx, ty)` away from `(threat_x, threat_y)`.
    pub fn flee_target(&self, threat_x: i32, threat_y: i32) -> (i32, i32) {
        let x1 = self.x as i64;
        let y1 = self.y as i64;
        let denom = x1 + 1 + y1;
        let ratio = if denom != 0 { (x1 << 10) / denom } else { 512 };
        let x_heft = ((ratio * 100) >> 10) as i32;
        let y_heft = (((0x400 - ratio) * 100) >> 10) as i32;
        let tx = if threat_x < self.x {
            self.x + x_heft
        } else {
            self.x - x_heft
        };
        let ty = if threat_y < self.y {
            self.y + y_heft
        } else {
            self.y - y_heft
        };
        (tx, ty)
    }

    /// Decision emitted by `KNpcAI::ProcessAIType01..06` (`re/dump/jx_linux_y`).
    pub fn process_ai_type(
        &mut self,
        has_target: bool,
        enemy_dist_sq: i64,
        attack_range_sq: i64,
        threat_x: i32,
        threat_y: i32,
        ai_add_life_time: &mut i32,
        rng: &mut impl FnMut(u32) -> u32,
    ) -> AiDecision {
        // Types 1..=3 scan for enemies in `KeepActiveRange`; 4..=6 and out-of-range modes (0, 9, 700) stay idle until aggroed.
        if !has_target {
            if !matches!(self.ai_mode, 1..=3) {
                let p0 = self.ai_params[0];
                if p0 > 0 && (rng(100) as i32) < p0 {
                    return AiDecision::CommonAction;
                }
                return AiDecision::Idle;
            }
            if self.keep_active_range().is_some() {
                return AiDecision::ReturnToOrigin;
            }
            let p0 = self.ai_params[0];
            if p0 > 0 && (rng(100) as i32) < p0 {
                return AiDecision::CommonAction;
            }
            return AiDecision::Idle;
        }

        if self.keep_active_range().is_some() {
            return AiDecision::ReturnToOrigin;
        }

        if !matches!(self.ai_mode, 1..=6) {
            return AiDecision::FollowAttack { skill_slot: 0 };
        }

        let hp_max = self.hp_max.max(1) as i64;
        let hp_pct = (self.hp as i64 * 100) / hp_max;
        let p = &self.ai_params;

        // Low-HP branch for Types 2/5 (self-heal or flee) and Types 3/6 (skill 1 or flee).
        match self.ai_mode {
            2 | 5 => {
                if hp_pct < p[1] as i64 && (rng(100) as i32) < p[2] {
                    // Note: `p[9]` is `AIParam10` in original C++ (default 0 when absent in 9-param npcs.txt).
                    let max_heals = 0;
                    if *ai_add_life_time < max_heals && (rng(100) as i32) < p[3] {
                        *ai_add_life_time += 1;
                        return AiDecision::SelfHealSkill(1);
                    }
                    let (fx, fy) = self.flee_target(threat_x, threat_y);
                    return AiDecision::Flee(fx, fy);
                }
            }
            3 | 6 => {
                if hp_pct < p[1] as i64 && (rng(100) as i32) < p[2] {
                    if (rng(100) as i32) < p[3] {
                        return AiDecision::FollowAttack { skill_slot: 1 };
                    }
                    let (fx, fy) = self.flee_target(threat_x, threat_y);
                    return AiDecision::Flee(fx, fy);
                }
            }
            _ => {}
        }

        // Distance vs attack range (`m_AiParam[10]` in C++, passed as `attack_range_sq`).
        let is_type_1_or_4 = matches!(self.ai_mode, 1 | 4);
        if enemy_dist_sq > attack_range_sq {
            let r = rng(100) as i32;
            let (stand_p, roam_p) = if is_type_1_or_4 {
                (p[5], p[6])
            } else {
                (p[7], p[8])
            };
            if r < stand_p {
                return AiDecision::Idle;
            }
            if r < stand_p + roam_p {
                return AiDecision::CommonAction;
            }
            return AiDecision::FollowAttack { skill_slot: 0 };
        }

        // In range: pick skill slot weighted by `AIParam`.
        let r = rng(100) as i32;
        let slot = if is_type_1_or_4 {
            if r < p[1] {
                1
            } else if r < p[1] + p[2] {
                2
            } else if r < p[1] + p[2] + p[3] {
                3
            } else if r < p[1] + p[2] + p[3] + p[4] {
                4
            } else {
                return AiDecision::Idle;
            }
        } else if r < p[4] {
            2
        } else if r < p[4] + p[5] {
            3
        } else if r < p[4] + p[5] + p[6] {
            4
        } else {
            return AiDecision::Idle;
        };

        if self.skills[slot - 1].0 == 0 {
            AiDecision::CommonAction
        } else {
            AiDecision::FollowAttack { skill_slot: slot }
        }
    }

    /// Mirrors `KNpcAI::CheckAttackTarget` (`jx_linux_y` `0x080a3640`).
    /// Switches aggro to `last_damage_acct` for fighting monsters (`kind == 0`), and clears
    /// aggro if the target is dead or a peaceful player (`fight_mode == 0`).
    pub fn check_attack_target(
        &mut self,
        last_damage_acct: Option<&str>,
        target_dead: bool,
        target_is_player_peaceful: bool,
    ) {
        if self.kind == 0 {
            if let Some(attacker) = last_damage_acct {
                if self.aggro.as_deref() != Some(attacker) {
                    self.aggro = Some(attacker.to_string());
                }
            }
        }
        if target_dead || target_is_player_peaceful {
            self.aggro = None;
        }
    }

    /// Mirrors `KNpcAI::KeepAttackRange` (`jx_linux_y` `0x080a7020`).
    /// Returns a walk coordinate around `(enemy_x, enemy_y)` at distance `range`.
    pub fn keep_attack_range(
        &self,
        enemy_x: i32,
        enemy_y: i32,
        range: i32,
        quadrant: u32,
    ) -> (i32, i32) {
        let dx = (enemy_x - self.x) as f64;
        let dy = (enemy_y - self.y) as f64;
        let dist = dx.hypot(dy);
        let (mut ox, mut oy) = if dist > 0.0 {
            (
                (dx / dist * range as f64).round() as i32,
                (dy / dist * range as f64).round() as i32,
            )
        } else {
            (range, 0)
        };
        match quadrant % 4 {
            1 => ox = -ox,
            2 => oy = -oy,
            3 => {
                ox = -ox;
                oy = -oy;
            }
            _ => {}
        }
        (enemy_x + ox, enemy_y + oy)
    }

    /// Mirrors `KNpcAI::FollowAttack` (`jx_linux_y` `0x080a72c0`).
    /// Selects `skill_slot` (1..=4, or first non-zero skill when 0) and casts from range when
    /// within both `attack_radius` and `vision_radius`, otherwise steps closer or repositions.
    #[allow(clippy::too_many_arguments)]
    pub fn follow_attack(
        &self,
        enemy_x: i32,
        enemy_y: i32,
        skill_slot: usize,
        attack_radius: i32,
        enemy_dead: bool,
        enemy_hidden: bool,
        quadrant: u32,
    ) -> FollowAttackAction {
        if enemy_dead {
            return FollowAttackAction::None;
        }
        let dx = (enemy_x - self.x) as i64;
        let dy = (enemy_y - self.y) as i64;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= 0x400 {
            let (wx, wy) =
                self.keep_attack_range(enemy_x, enemy_y, self.walk_speed + 0x20, quadrant);
            return FollowAttackAction::WalkTo { x: wx, y: wy };
        }
        let atk_r = attack_radius.max(32) as i64;
        let vis_r = self.vision_radius.max(32) as i64;
        if dist_sq < atk_r * atk_r && dist_sq < vis_r * vis_r && !enemy_hidden {
            let chosen = if (1..=4).contains(&skill_slot) && self.skills[skill_slot - 1].0 > 0 {
                self.skills[skill_slot - 1]
            } else {
                self.skills
                    .iter()
                    .copied()
                    .find(|(id, _)| *id > 0)
                    .unwrap_or((0, 0))
            };
            if chosen.0 > 0 {
                return FollowAttackAction::CastSkill {
                    skill_id: chosen.0,
                    skill_lv: chosen.1.max(1),
                };
            }
        }
        let dist = (dist_sq as f64).sqrt().max(1.0);
        let half_r = atk_r.min(vis_r) as f64 / 2.0;
        let wx = enemy_x - ((dx as f64 / dist) * half_r).round() as i32;
        let wy = enemy_y - ((dy as f64 / dist) * half_r).round() as i32;
        FollowAttackAction::WalkTo { x: wx, y: wy }
    }

    pub fn visible_at(&self, now: u64) -> bool {
        match self.state {
            NpcState::Dead { death_tick, revive_at } => {
                let linger = if revive_at.saturating_sub(death_tick) <= 36 { 10 } else { 45 };
                now.saturating_sub(death_tick) <= linger
            }
            _ => true,
        }
    }

    /// Apply or refresh a curse/debuff on this NPC (delegates to shared `CombatStatus`).
    pub fn apply_curse(&mut self, now: u64, curse: &jx_player::EvaluatedCurse) {
        self.status.apply_curse(now, curse);
    }

    pub fn prune_curses(&mut self, now: u64) {
        self.status.prune_curses(now);
    }

    pub fn scale_poison_time(&self, base_frames: u64, now: u64) -> u64 {
        self.status.scale_poison_time(base_frames, now)
    }

    pub fn scale_freeze_time(&self, base_frames: u64, now: u64) -> u64 {
        self.status.scale_freeze_time(base_frames, now)
    }

    pub fn active_curse_state_ids(&self, now: u64) -> Vec<u16> {
        self.status.active_curse_state_ids(now)
    }

    /// Apply elemental or physical resistance (`NpcGoldTemplate.txt`: 50% all-res, 100% single-element capped at 90% so mono-element skills still deal ≥1),
    /// plus any active curse resistance modifiers (e.g. Xuyên Tâm Độc Thích, Xích Diệm Thực Thiên, Đoạn Cân Hủ Cốt).
    pub fn apply_resist(&self, raw_dmg: i32, elem: Option<jx_player::SkillElement>) -> i32 {
        self.apply_resist_with_delta(raw_dmg, elem, 0)
    }

    /// Applies resistance with an extra delta (e.g. `seriesdamage_p` five-element counter reduction).
    pub fn apply_resist_with_delta(
        &self,
        raw_dmg: i32,
        elem: Option<jx_player::SkillElement>,
        extra_res_delta: i32,
    ) -> i32 {
        let curse_delta: i32 = self
            .status
            .curses
            .iter()
            .map(|c| {
                c.all_res_p
                    + match elem {
                        Some(jx_player::SkillElement::Fire) => c.fire_res_p,
                        Some(jx_player::SkillElement::Cold) => c.cold_res_p,
                        Some(jx_player::SkillElement::Light) => c.light_res_p,
                        Some(jx_player::SkillElement::Poison) => c.poison_res_p,
                        None => c.phys_res_p,
                    }
            })
            .sum();
        let (base_res, res_max) = match elem {
            Some(jx_player::SkillElement::Fire) => (self.fire_res, self.fire_res_max),
            Some(jx_player::SkillElement::Cold) => (self.cold_res, self.cold_res_max),
            Some(jx_player::SkillElement::Light) => (self.light_res, self.light_res_max),
            Some(jx_player::SkillElement::Poison) => (self.poison_res, self.poison_res_max),
            None => (self.phys_res, self.phys_res_max),
        };
        let cap = if res_max > 0 { res_max.min(MAX_RESIST_CAP) } else { MAX_RESIST_CAP };
        mitigate_channel(raw_dmg, base_res, curse_delta, extra_res_delta, MIN_RESIST_FLOOR, cap)
    }

    /// Mirrors `KNpc::ReceiveDamage` + `KNpc::CalcDamage` per channel with five-element counter
    /// resistance reduction (`seriesdamage_p`). When `elem_channels` is non-zero, each element
    /// `[phys, cold, fire, light, poison]` is mitigated against its own resistance independently.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_split_resist_eval(
        &self,
        phys_dmg: i32,
        elem_dmg: i32,
        elem: Option<jx_player::SkillElement>,
        elem_channels: [i32; 5],
        atk_series: i32,
        series_damage_p: i32,
    ) -> (i32, i32) {
        let series_delta = if series_damage_p > 0
            && jx_player::series_counters(atk_series, self.series as i32)
        {
            -series_damage_p
        } else {
            0
        };
        let m_phys = if phys_dmg > 0 {
            self.apply_resist_with_delta(phys_dmg, None, series_delta)
        } else {
            0
        };
        let m_elem = if elem_channels.iter().any(|&v| v > 0) {
            use jx_player::SkillElement;
            let specs = [
                (elem_channels[0], None),
                (elem_channels[1], Some(SkillElement::Cold)),
                (elem_channels[2], Some(SkillElement::Fire)),
                (elem_channels[3], Some(SkillElement::Light)),
                (elem_channels[4], Some(SkillElement::Poison)),
            ];
            let mut sum = 0i32;
            for (raw, ch_elem) in specs {
                if raw > 0 {
                    sum += self.apply_resist_with_delta(raw, ch_elem, series_delta);
                }
            }
            sum
        } else if elem_dmg > 0 {
            self.apply_resist_with_delta(elem_dmg, elem, series_delta)
        } else {
            0
        };
        (m_phys, m_elem)
    }

    /// Mirrors `KNpc::DoHurt` (`jx_linux_y` `0x08099270`) with the `nDoHurt` pre-gate from
    /// `KNpc::ReceiveDamage` (`0x080a1dd0`) / `KNpc::CalcDamage` (`0x0809e790`).
    /// Step 1: `g_Random(100) < do_hurt` (`do_hurt == 0` never staggers).
    /// Step 2: `hit_recover < 100` and 50% stagger chance (`g_Random(100) > 49`).
    pub fn try_do_hurt_with_chance(&mut self, now: u64, do_hurt: i32, seed: u64) -> bool {
        if do_hurt <= 0 {
            return false;
        }
        if do_hurt < 100 && rng_percent(seed ^ 0xD048_5552) >= do_hurt {
            return false;
        }
        self.try_do_hurt(now, seed)
    }

    /// Mirrors `KNpc::ReceiveDamage` + `KNpc::CalcDamage` per channel with five-element counter
    /// resistance reduction (`seriesdamage_p`). Returns `(mitigated_phys, mitigated_elem)`.
    pub fn apply_split_resist_channels(
        &self,
        phys_dmg: i32,
        elem_dmg: i32,
        elem: Option<jx_player::SkillElement>,
        atk_series: i32,
        series_damage_p: i32,
    ) -> (i32, i32) {
        self.apply_split_resist_eval(phys_dmg, elem_dmg, elem, [0; 5], atk_series, series_damage_p)
    }

    /// Mirrors `KNpc::DoHurt` (`jx_linux_y` `0x08099270`, SHXT scope: strips post-SHXT
    /// `m_cAntiHitRecover` and `m_CurrentIgnoreNegativeStatePercent`):
    /// - ignored if already `Hurt` or `Dead`, or if `hit_recover >= 100`
    /// - triggers with 50% chance (`g_Random(100) > 49`)
    /// - duration is `(hurt_frame * (100 - hit_recover) / 100).max(1)` frames
    pub fn try_do_hurt(&mut self, now: u64, seed: u64) -> bool {
        if matches!(self.state, NpcState::Hurt { .. } | NpcState::Dead { .. }) {
            return false;
        }
        let eff_recover = self.hit_recover + self.status.curse_hit_recover_v(now);
        if eff_recover >= 100 {
            return false;
        }
        if rng_percent(seed) < 50 {
            return false;
        }
        let frames = (self.hurt_frame * (100 - eff_recover) / 100).max(1) as u64;
        self.state = NpcState::Hurt { until: now + frames };
        true
    }

    /// Mirrors `KNpc::ReceiveDamage` + `KNpc::CalcDamage` per channel: evaluates physical
    /// damage against `phys_res` and elemental damage against the skill's element resistance.
    pub fn apply_split_resist(
        &self,
        phys_dmg: i32,
        elem_dmg: i32,
        elem: Option<jx_player::SkillElement>,
    ) -> i32 {
        let (mp, me) = self.apply_split_resist_channels(phys_dmg, elem_dmg, elem, -1, 0);
        (mp + me).max(1)
    }

    /// Mirrors `KNpcGold::RecoverBackData()` (`KNpc.cpp:1076`): revert elite/gold monster back to base stats on death.
    pub fn recover_gold_data(&mut self) {
        if !self.can_be_gold || self.gold_type.is_none() {
            return;
        }
        self.gold_type = None;
        self.elite = 0;
        self.name = self.base_name.clone();
        self.hp_max = self.base_hp_max;
        self.exp = self.base_exp;
        self.ar = self.base_ar;
        self.def = self.base_def;
        self.min_dmg = self.base_min_dmg;
        self.max_dmg = self.base_max_dmg;
        self.walk_speed = self.base_walk_speed;
        self.has_drops = self.base_has_drops;
        self.treasure = self.base_treasure;
        self.phys_res = self.base_phys_res;
        self.fire_res = self.base_fire_res;
        self.cold_res = self.base_cold_res;
        self.light_res = self.base_light_res;
        self.poison_res = self.base_poison_res;
        self.phys_res_max = self.base_phys_res_max;
        self.fire_res_max = self.base_fire_res_max;
        self.cold_res_max = self.base_cold_res_max;
        self.light_res_max = self.base_light_res_max;
        self.poison_res_max = self.base_poison_res_max;
        self.life_replenish = self.base_life_replenish;
    }

    /// Apply a specific `NpcGoldTemplate` row to this NPC (`KNpcGold::RandChangeGold`).
    pub fn apply_gold_template(&mut self, tpl_idx: usize, tpl: &NpcGoldTemplate) {
        self.gold_type = Some(tpl_idx);
        self.elite = 1;
        self.name = format!("[Tinh Anh] {}", self.base_name);
        self.exp = self.base_exp.saturating_mul(tpl.exp_mul).max(1);
        self.hp_max = self.base_hp_max.saturating_mul(tpl.life_mul).max(1);
        self.hp = self.hp_max;
        self.ar = self.base_ar.saturating_mul(tpl.ar_mul).max(1);
        self.def = self.base_def.saturating_mul(tpl.def_mul).max(1);
        self.min_dmg = self.base_min_dmg.saturating_mul(tpl.min_dmg_mul);
        self.max_dmg = self.base_max_dmg.saturating_mul(tpl.max_dmg_mul);
        self.walk_speed = (self.base_walk_speed + tpl.walk_speed_add).max(1);
        self.fire_res = tpl.fire_res;
        self.cold_res = tpl.cold_res;
        self.light_res = tpl.light_res;
        self.poison_res = tpl.poison_res;
        self.phys_res = tpl.phys_res;
        self.treasure = self.base_treasure.saturating_add(tpl.treasure);
        self.has_drops = self.treasure > 0;
    }

    /// Mirrors `KNpcGold::RandChangeGold()` (`KNpc.cpp:5059`): 20% chance on revive for `bSpecialNpc` spawns.
    pub fn rand_change_gold(&mut self, seed: u64, gold_templates: &NpcGoldTemplateTable) -> bool {
        if !self.can_be_gold || self.gold_type.is_some() || gold_templates.is_empty() {
            return false;
        }
        if rng_percent(seed) >= NPC_GOLD_RATE {
            return false;
        }
        let mut z = seed ^ 0x474F_4C44_5450_4C01;
        z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let tpl_idx = (z as usize) % gold_templates.len();
        self.apply_gold_template(tpl_idx, &gold_templates.rows[tpl_idx]);
        true
    }
}

/// Evaluates `makeboss.lua`'s `Linear(level, param1, param2) = floor(param1 * level + param2)`
/// for `Level1..4` expressions (`"slope|base"`, e.g. `"0|20"` -> `20`, `"0|35"` -> `35`).
pub fn eval_linear_skill_level(raw: &str, npc_level: i32, default: i32) -> i32 {
    let s = raw.trim();
    if s.is_empty() {
        return default;
    }
    let mut parts = s.split('|');
    let slope = parts
        .next()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(0.0);
    let base = parts
        .next()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(default as f64);
    (slope * npc_level.max(0) as f64 + base).floor() as i32
}

pub fn build_npc_from_template<S: ScriptSource + ?Sized>(
    root: &S,
    templates: &NpcTemplateTable,
    id: u32,
    world: i32,
    template_id: i32,
    level: i16,
    x: i32,
    y: i32,
    name: String,
    elite: u8,
) -> Option<NpcInstance> {
    let t = templates.get(template_id)?;
    let lv = level.max(1);
    let mut eval = NpcLevelScriptEvaluator::new(root);
    let stats = eval.eval_with_series_and_level_data(
        &t.level_script,
        t.series,
        lv as i32,
        &t.params,
        &t.level_data,
    );
    let is_boss_script = t.level_script.to_ascii_lowercase().contains("makeboss.lua");
    let mut skills = t.skills;
    for (idx, (sid, base_lv)) in skills.iter_mut().enumerate() {
        if *sid > 0 {
            *base_lv = if is_boss_script {
                eval_linear_skill_level(&t.skill_level_exprs[idx], lv as i32, *base_lv).max(1)
            } else {
                eval_pipe_level_expr(&t.skill_level_exprs[idx], lv as i32, *base_lv).max(1)
            };
        }
    }
    let series = t.series.clamp(0, 4) as u8;
    Some(NpcInstance {
        id,
        world,
        template: template_id,
        name: name.clone(),
        base_name: name,
        script: String::new(),
        kind: t.kind,
        level: lv,
        elite,
        can_be_gold: false,
        gold_type: None,
        cur_frame: 0,
        spawn_x: x,
        spawn_y: y,
        x,
        y,
        hp: stats.hp_max,
        hp_max: stats.hp_max,
        exp: stats.exp,
        ar: stats.ar,
        def: stats.def,
        min_dmg: stats.min_dmg,
        max_dmg: stats.max_dmg,
        walk_speed: t.walk_speed,
        run_speed: t.run_speed,
        attack_frame: t.attack_frame,
        cast_frame: t.cast_frame,
        ai_mode: t.ai_mode,
        ai_params: t.ai_params,
        ai_max_time: t.ai_max_time,
        vision_radius: t.vision_radius,
        active_radius: t.active_radius,
        current_active_radius: t.active_radius,
        skills,
        aura_skill: t.aura_skill,
        passive_skill: t.passive_skill,
        base_elem_damage: t.base_elem_damage,
        phys_res: stats.phys_res,
        fire_res: stats.fire_res,
        cold_res: stats.cold_res,
        light_res: stats.light_res,
        poison_res: stats.poison_res,
        phys_res_max: t.phys_res_max,
        fire_res_max: t.fire_res_max,
        cold_res_max: t.cold_res_max,
        light_res_max: t.light_res_max,
        poison_res_max: t.poison_res_max,
        fatally_strike_res: 0,
        life_replenish: stats.life_replenish,
        hit_recover: t.hit_recover,
        hurt_frame: t.hurt_frame,
        base_hp_max: stats.hp_max,
        base_exp: stats.exp,
        base_ar: stats.ar,
        base_def: stats.def,
        base_min_dmg: stats.min_dmg,
        base_max_dmg: stats.max_dmg,
        base_walk_speed: t.walk_speed,
        base_has_drops: t.has_drops,
        base_treasure: t.treasure,
        base_phys_res: stats.phys_res,
        base_fire_res: stats.fire_res,
        base_cold_res: stats.cold_res,
        base_light_res: stats.light_res,
        base_poison_res: stats.poison_res,
        base_phys_res_max: t.phys_res_max,
        base_fire_res_max: t.fire_res_max,
        base_cold_res_max: t.cold_res_max,
        base_light_res_max: t.light_res_max,
        base_poison_res_max: t.poison_res_max,
        base_life_replenish: stats.life_replenish,
        series,
        treasure: t.treasure,
        revive_ticks: t.revive_ticks,
        has_drops: t.has_drops,
        drop_rate_file: t.drop_rate_file.clone(),
        state: NpcState::Stand,
        aggro: None,
        next_attack_tick: 0,
        patrol_target: None,
        next_patrol_tick: 18 + ((id as u64 * 17) % 108),
        next_ai_tick: 0,
        patrol_is_chase: false,
        status: crate::CombatStatus::default(),
        death_calc_exp: NpcDeathCalcExp::default(),
        cur_camp: None,
    })
}



pub fn rng_percent(seed: u64) -> i32 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % 100) as i32
}

/// Mirrors `KNpc::CheckHitTarget`: `nPercent = AR * 100 / (AR + Def * (100 - ignore) / 100)`,
/// clamped to `MIN_HIT_PERCENT` (5) .. `MAX_HIT_PERCENT` (95); 50% when `AR + Def == 0`.
/// Mirrors `KNpc::CheckHitTarget` (`0x080951b0`):
/// - `ar < 0`: always miss (`false`).
/// - `def < 0`: hit chance is `95%`.
/// - otherwise `pct = ar * 100 / (ar + defense)` (50 if denominator is 0), clamped to `[5, 95]`.
pub fn check_hit_target(ar: i32, def: i32, ignore_def_pct: i32, seed: u64) -> bool {
    if ar < 0 {
        return false;
    }
    let pct = if def < 0 {
        95
    } else {
        let defense = i64::from(def) * i64::from(100 - ignore_def_pct.clamp(0, 100)) / 100;
        let denom = i64::from(ar) + defense;
        if denom == 0 {
            50
        } else {
            (i64::from(ar) * 100 / denom).clamp(5, 95) as i32
        }
    };
    rng_percent(seed) < pct
}

pub fn attack_connects(uses_ar: bool, rating: i32, defense: i32, ignore_def: i32, seed: u64) -> bool {
    !uses_ar || check_hit_target(rating, defense, ignore_def, seed)
}

/// Deadly strike doubles the hit. The Minh Phụng dump stores `m_CurrentDeadlyStrike` and skill
/// `deadlystrike_p`, but never rolls them; VLTK combat treats a successful roll as double damage.
pub fn apply_deadly_strike(dmg: i32, pct: i32, seed: u64) -> i32 {
    if dmg > 0 && pct > 0 && rng_percent(seed) < pct.min(100) {
        dmg.saturating_mul(2)
    } else {
        dmg
    }
}

/// Mirrors `KNpc::CalcDamage` (`0x0809e790`, `m_CurrentManaShield`):
/// `nManaDamage = pct * dmg / 100`. If current mana covers it, deduct from both mana and HP dmg.
/// Otherwise mana becomes `0` and HP damage is **not** reduced.
pub fn apply_mana_shield(dmg: i32, mana: i32, mana_shield_pct: i32) -> (i32, i32) {
    if dmg <= 0 || mana_shield_pct <= 0 {
        return (dmg, mana);
    }
    let mana_dmg = (mana_shield_pct as i64 * dmg as i64 / 100) as i32;
    let new_mana = mana - mana_dmg;
    if new_mana < 0 {
        (dmg, 0)
    } else {
        ((dmg - mana_dmg).max(0), new_mana)
    }
}

/// Mirrors `KNpc::CalcDamage` (`0x0809e790`, `m_CurrentDynamicMagicShield`):
/// reduces each non-poison damage channel before resistance by
/// `shield * dmg / total_non_poison_dmg`, clamped to at least `1` when `dmg > 0`.
/// Never consumes the shield pool.
pub fn apply_dynamic_magic_shield(dmg: i32, shield: i32, total_dmg: i32) -> i32 {
    if dmg <= 0 || shield <= 0 || total_dmg <= 0 {
        return dmg;
    }
    let reduce = (i64::from(shield) * i64::from(dmg) / i64::from(total_dmg)) as i32;
    (dmg - reduce).max(1)
}

/// Consolidates evaluated hit damage into `[phys, cold, fire, light, poison]`,
/// folding `elem_channels` (or `(elem_dmg, elem)` fallback) and `eq_*` lines.
pub fn damage_channels(eval: &jx_player::EvaluatedSkillDamage) -> [i32; 5] {
    let mut ch = [
        eval.phys_dmg.max(0),
        eval.eq_cold.max(0),
        eval.eq_fire.max(0),
        eval.eq_light.max(0),
        eval.eq_poison.max(0),
    ];
    if eval.elem_channels.iter().any(|&v| v > 0) {
        ch[0] = ch[0].saturating_add(eval.elem_channels[0].max(0));
        ch[1] = ch[1].saturating_add(eval.elem_channels[1].max(0));
        ch[2] = ch[2].saturating_add(eval.elem_channels[2].max(0));
        ch[3] = ch[3].saturating_add(eval.elem_channels[3].max(0));
        ch[4] = ch[4].saturating_add(eval.elem_channels[4].max(0));
    } else if eval.elem_dmg > 0 {
        let idx = match eval.elem {
            None => 0,
            Some(jx_player::SkillElement::Cold) => 1,
            Some(jx_player::SkillElement::Fire) => 2,
            Some(jx_player::SkillElement::Light) => 3,
            Some(jx_player::SkillElement::Poison) => 4,
        };
        ch[idx] = ch[idx].saturating_add(eval.elem_dmg);
    }
    ch
}

/// Shared pure input for the 5-channel damage mitigation pipeline used across
/// PvE (Player→NPC), PvP (Player→Player), and NPC→Player.
#[derive(Clone, Copy, Debug)]
pub struct FiveChannelHitInput<'a> {
    pub eval: &'a jx_player::EvaluatedSkillDamage,
    /// Attacker's physical damage curse delta (`curse_phys_dmg_p`), applied to `ch[0]`.
    pub attacker_phys_dmg_p: i32,
    /// Attacker's series (`0..=4`), or `< 0` if neutral.
    pub attacker_series: i32,
    /// Defender's series (`0..=4`).
    pub defender_series: i32,
    /// Defender's current HP before this hit (used for `fatally_strike_p`).
    pub defender_hp: i32,
    /// Defender's `(base_res, max_res)` per channel `[phys, cold, light, fire, poison]`.
    pub res_pairs: [(i32, i32); 5],
    /// Defender's curse resistance delta per channel `[phys, cold, fire, light, poison]`.
    pub res_deltas: [i32; 5],
    /// Defender's elemental armor pools `[phys, cold, fire, light, poison]`.
    pub armors: [i32; 5],
    /// Minimum resistance floor (typically `MIN_RESIST_FLOOR`).
    pub min_res_floor: i32,
    /// Defender's `dynamic_magic_shield` pool (reduces non-poison channels proportionally).
    pub dynamic_magic_shield: i32,
    /// Effective deadly strike chance (%) for the physical channel (already includes curses).
    pub deadly_pct: i32,
    /// Effective fatally strike chance (%).
    pub fatally_strike_pct: i32,
    /// Defender's fatally strike resistance (%).
    pub fatally_strike_res: i32,
    /// RNG seed for deadly strike roll.
    pub crit_seed: u64,
    /// RNG seed for fatally strike roll.
    pub fatal_seed: u64,
}

/// Output of `resolve_five_channel_hit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FiveChannelHitOutput {
    /// Post-mitigation channels `[phys_after_crit, cold, fire, light, poison]`.
    pub channels: [i32; 5],
    pub crit: bool,
    pub fatal: bool,
    pub fatal_extra: i32,
    /// Sum of the 5 channels plus `fatal_extra` (not clamped to 1).
    pub total: i32,
    /// `-series_damage_p` when attacker counters defender, otherwise `0`.
    pub series_delta: i32,
    /// True when any raw channel was `> 0`.
    pub has_raw_dmg: bool,
}

/// Single pure 5-channel damage mitigation pipeline shared by PvE, PvP, and NPC→Player.
pub fn resolve_five_channel_hit(input: FiveChannelHitInput<'_>) -> FiveChannelHitOutput {
    use jx_player::SkillElement;
    let series_delta = if input.eval.series_damage_p > 0
        && jx_player::series_counters(input.attacker_series, input.defender_series)
    {
        -input.eval.series_damage_p
    } else {
        0
    };
    let mut ch = damage_channels(input.eval);
    let has_raw_dmg = ch.iter().any(|&v| v > 0);
    if input.attacker_phys_dmg_p != 0 && ch[0] > 0 && input.eval.phys_base_in > 0 {
        ch[0] = jx_player::apply_weapon_enhance_curse(
            ch[0],
            input.eval.phys_base_in,
            input.eval.weapon_enh_pct,
            input.attacker_phys_dmg_p,
        );
    }
    // `KNpc::ReceiveDamage` (`0x080a1dd0`, `KNpc_combat.c:1798-1812`): roll deadly strike
    // BEFORE `CalcDamage(damage_physics)` (before dynamic shield, resist, and armor).
    let raw_phys = ch[0];
    let crit_raw_phys = apply_deadly_strike(raw_phys, input.deadly_pct, input.crit_seed);
    let crit = crit_raw_phys > raw_phys;
    ch[0] = crit_raw_phys;
    let total_non_poison = ch[0].saturating_add(ch[1]).saturating_add(ch[2]).saturating_add(ch[3]);
    let mitigate = |amount: i32, idx: usize, elem: Option<SkillElement>| -> i32 {
        if amount <= 0 {
            return 0;
        }
        let amount = if elem == Some(SkillElement::Poison) {
            amount
        } else {
            apply_dynamic_magic_shield(amount, input.dynamic_magic_shield, total_non_poison)
        };
        let res_idx = match idx {
            0 => 0, // phys
            1 => 1, // cold
            2 => 3, // fire (`res_pairs` order is [phys, cold, light, fire, poison])
            3 => 2, // light
            _ => 4, // poison
        };
        let (base_res, max_res) = input.res_pairs[res_idx];
        let after_res = mitigate_channel(
            amount,
            base_res,
            input.res_deltas[idx],
            series_delta,
            input.min_res_floor,
            max_res,
        );
        apply_elemental_armor(after_res, input.armors[idx]).0
    };
    let crit_phys = mitigate(ch[0], 0, None);
    let m_cold = mitigate(ch[1], 1, Some(SkillElement::Cold));
    let m_fire = mitigate(ch[2], 2, Some(SkillElement::Fire));
    let m_light = mitigate(ch[3], 3, Some(SkillElement::Light));
    let m_poison = mitigate(ch[4], 4, Some(SkillElement::Poison));
    let fatal_extra = apply_fatally_strike(
        input.defender_hp,
        input.fatally_strike_pct,
        input.fatally_strike_res,
        input.fatal_seed,
    );
    let channels = [crit_phys, m_cold, m_fire, m_light, m_poison];
    let total = crit_phys
        .saturating_add(m_cold)
        .saturating_add(m_fire)
        .saturating_add(m_light)
        .saturating_add(m_poison)
        .saturating_add(fatal_extra);
    FiveChannelHitOutput {
        channels,
        crit,
        fatal: fatal_extra > 0,
        fatal_extra,
        total,
        series_delta,
        has_raw_dmg,
    }
}

/// Mirrors elemental armor absorption (`KNpc.cpp:2156-2225`, attrs `129..=133`):
/// returns `(remaining_damage, remaining_armor)`.
pub fn apply_elemental_armor(dmg: i32, armor_pool: i32) -> (i32, i32) {
    if dmg <= 0 || armor_pool <= 0 {
        return (dmg, armor_pool.max(0));
    }
    let next = armor_pool - dmg;
    if next < 0 {
        (-next, 0)
    } else {
        (0, next)
    }
}

/// Element & crit/fatal metadata emitted alongside `hit` packets for floating damage styling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitResult {
    pub dmg: i32,
    pub elem: &'static str,
    pub crit: bool,
    pub fatal: bool,
    /// Post-mitigation breakdown `[phys, cold, fire, light, poison]`.
    pub channels: [i32; 5],
}

impl HitResult {
    pub fn elem_token(elem: Option<jx_player::SkillElement>) -> &'static str {
        match elem {
            Some(jx_player::SkillElement::Fire) => "fire",
            Some(jx_player::SkillElement::Cold) => "cold",
            Some(jx_player::SkillElement::Light) => "light",
            Some(jx_player::SkillElement::Poison) => "poison",
            None => "phys",
        }
    }

    /// Picks the primary `elem=` label: prefers `eval_elem` when its channel dealt > 0,
    /// otherwise selects the highest non-zero channel (falling back to `"phys"`).
    pub fn dominant_elem(eval_elem: Option<jx_player::SkillElement>, channels: [i32; 5]) -> &'static str {
        if let Some(e) = eval_elem {
            let idx = match e {
                jx_player::SkillElement::Cold => 1,
                jx_player::SkillElement::Fire => 2,
                jx_player::SkillElement::Light => 3,
                jx_player::SkillElement::Poison => 4,
            };
            if channels[idx] > 0 {
                return Self::elem_token(Some(e));
            }
        }
        const NAMES: [&str; 5] = ["phys", "cold", "fire", "light", "poison"];
        let mut best_idx = 0usize;
        let mut best_val = channels[0];
        for i in 1..5 {
            if channels[i] > best_val {
                best_val = channels[i];
                best_idx = i;
            }
        }
        NAMES[best_idx]
    }

    /// Scales raw post-resist channel values `[phys, cold, fire, light, poison]` to match
    /// an overall scaled `total` (e.g. after PK `rate` and mana shield), preserving non-zero
    /// channels cleanly and assigning any integer rounding remainder to the largest active channel.
    pub fn scale_channels_for_display(raw: [i32; 5], total: i32) -> [i32; 5] {
        let sum: i64 = raw.iter().map(|&v| i64::from(v.max(0))).sum();
        if sum <= 0 || total <= 0 {
            return [0; 5];
        }
        if sum == i64::from(total) {
            return raw.map(|v| v.max(0));
        }
        let mut out = [0i32; 5];
        let mut best_idx = 0usize;
        let mut best_raw = 0i32;
        let mut assigned = 0i32;
        for i in 0..5 {
            let v = raw[i].max(0);
            if v > 0 {
                if v > best_raw {
                    best_raw = v;
                    best_idx = i;
                }
                let scaled = ((i64::from(v) * i64::from(total)) / sum) as i32;
                out[i] = scaled;
                assigned += scaled;
            }
        }
        let rem = total - assigned;
        if rem != 0 && best_raw > 0 {
            out[best_idx] = (out[best_idx] + rem).max(0);
        }
        out
    }

    pub fn tokens(&self) -> String {
        let mut out = format!("elem={}", self.elem);
        if self.channels.iter().filter(|&&v| v > 0).count() >= 2 {
            const NAMES: [&str; 5] = ["phys", "cold", "fire", "light", "poison"];
            for (&val, name) in self.channels.iter().zip(NAMES) {
                if val > 0 {
                    out.push(' ');
                    out.push_str(name);
                    out.push('=');
                    out.push_str(&val.to_string());
                }
            }
        }
        if self.crit {
            out.push_str(" crit");
        }
        if self.fatal {
            out.push_str(" fatal");
        }
        out
    }
}

/// Mirrors `KNpc::ReceiveDamage` (`0x080a1dd0`, `FatallyStrike` at `0xe4`):
/// returns extra HP damage equal to `(max(0, 100 - res_pct) * (target_life / 4)) / 100` on hit.
pub fn apply_fatally_strike(target_life: i32, pct: i32, res_pct: i32, seed: u64) -> i32 {
    if target_life > 0 && pct > 0 && rng_percent(seed) < pct.min(100) {
        let eff = (100 - res_pct).max(0) as i64;
        (eff * (target_life / 4) as i64 / 100) as i32
    } else {
        0
    }
}

/// Mirrors `KNpc::ReceiveDamage` (`0x080a1dd0`, `KnockBack` at `0xc4`).
pub fn roll_knockback(pct: i32, seed: u64) -> bool {
    pct > 0 && rng_percent(seed) < pct.min(100)
}

/// Mirrors `KNpc::ReceiveDamage` (`0x080a1dd0`, `Stun` at `0xf4`).
pub fn roll_stun_frames(pct: i32, base_frames: u64, seed: u64) -> u64 {
    if pct > 0 && base_frames > 0 && rng_percent(seed) < pct.min(100) {
        base_frames
    } else {
        0
    }
}

pub use jx_player::damage_roll;

/// 2D JX cell-grid collision and range helpers.
pub mod grid2d {
    pub const SKILL_CELL_SIZE: i32 = 32;
    pub const REGION_W: i32 = 512;
    pub const REGION_H: i32 = 1024;
    const GRID_H: usize = 32;

    /// Packed 16x32 region obstacle grid (identical layout to `jx_data::Obstacles`).
    pub type ObstacleGrid = Box<[u8; 16 * 32]>;

    pub fn locate_with_offset(x: i32, y: i32) -> ((i32, i32), usize, i32, i32) {
        let (rx, ry) = (x.div_euclid(REGION_W), y.div_euclid(REGION_H));
        let lx = x.rem_euclid(REGION_W);
        let ly = y.rem_euclid(REGION_H);
        let cx = (lx / SKILL_CELL_SIZE) as usize;
        let cy = (ly / SKILL_CELL_SIZE) as usize;
        ((rx, ry), cx * GRID_H + cy, lx % SKILL_CELL_SIZE, ly % SKILL_CELL_SIZE)
    }

    pub fn is_blocked_at(grid: &ObstacleGrid, cell: usize, dx: i32, dy: i32) -> bool {
        let raw = grid.get(cell).copied().unwrap_or(1);
        let mut kind = raw & 0x0f;
        if kind == 0 {
            return false;
        }
        match (raw >> 4) & 0x0f {
            2 if dx + dy > SKILL_CELL_SIZE => kind = 0,
            3 if dx < dy => kind = 0,
            4 if dx > dy => kind = 0,
            5 if dx + dy < SKILL_CELL_SIZE => kind = 0,
            _ => {}
        }
        kind != 0
    }

    pub fn in_skill_cells(center: (i32, i32), target: (i32, i32), range: i32) -> bool {
        let cell = |x: i32| x.div_euclid(SKILL_CELL_SIZE);
        let range = range.max(0) as u32;
        cell(center.0).abs_diff(cell(target.0)) < range
            && cell(center.1).abs_diff(cell(target.1)) < range
    }

    /// KMissle::ProcessCollision uses GetNextNpcRound, except a direct hit
    /// with DmgRange=1 searches only the struck NPC's cell.
    pub fn in_missile_damage_cells(center: (i32, i32), target: (i32, i32), range: i32, direct: bool) -> bool {
        if range < 1 {
            return false;
        }
        if direct && range == 1 {
            return in_skill_cells(center, target, 1);
        }
        let cell = |v: i32| i64::from(v.div_euclid(SKILL_CELL_SIZE));
        let dx = cell(center.0) - cell(target.0);
        let dy = cell(center.1) - cell(target.1);
        dx * dx + dy * dy <= i64::from(range).pow(2)
    }

    /// Intersect the flight segment with the target cell and its surrounding cells.
    pub fn skill_cell_contact(start: (f64, f64), end: (f64, f64), target: (i32, i32), range: i32) -> Option<(f64, f64)> {
        let size = f64::from(SKILL_CELL_SIZE);
        let range = f64::from(range.saturating_sub(1).max(0));
        let mut enter: f64 = 0.0;
        let mut exit: f64 = 1.0;
        for (from, to, coord) in [(start.0, end.0, target.0), (start.1, end.1, target.1)] {
            let cell = f64::from(coord.div_euclid(SKILL_CELL_SIZE));
            let low = (cell - range) * size;
            let high = (cell + range + 1.0) * size;
            let delta = to - from;
            if delta == 0.0 {
                if from < low || from >= high {
                    return None;
                }
            } else {
                let a = (low - from) / delta;
                let b = (high - from) / delta;
                enter = enter.max(a.min(b));
                exit = exit.min(a.max(b));
            }
        }
        if enter > exit {
            return None;
        }
        let point = (start.0 + (end.0 - start.0) * enter, start.1 + (end.1 - start.1) * enter);
        (enter < exit || in_skill_cells(target, (point.0.floor() as i32, point.1.floor() as i32), range as i32 + 1))
            .then_some(point)
    }

}

pub use grid2d::{in_missile_damage_cells, in_skill_cells, skill_cell_contact, SKILL_CELL_SIZE};

pub fn scene_dist(ax: i32, ay: i32, bx: i32, by: i32) -> f64 {
    let dx = (ax - bx) as f64;
    let dy = (ay - by) as f64;
    (dx * dx + dy * dy).sqrt()
}

#[cfg(test)]
mod skill_cell_tests {
    use super::*;

    #[test]
    fn cell_range_85l6_counts_the_full_square() {
        let center = (-1, 31);
        for range in 1..=4 {
            let mut hits = 0;
            for dx in -5..=5 {
                for dy in -5..=5 {
                    let target = (center.0 + dx * SKILL_CELL_SIZE, center.1 + dy * SKILL_CELL_SIZE);
                    hits += i32::from(in_skill_cells(center, target, range));
                }
            }
            assert_eq!(hits, (2 * range - 1).pow(2));
        }
        assert!(in_skill_cells((-32, 0), (-1, 31), 1));
        assert!(!in_skill_cells((-1, 31), (0, 31), 1));
        assert!(in_skill_cells((0, 0), (63, 63), 2));
        assert!(!in_skill_cells((0, 0), (64, 63), 2));
    }

    #[test]
    fn cell_range_85l6_explosion_is_round_and_direct_range_one_uses_hit_cell() {
        let center = (-1, 0);
        assert!(!in_missile_damage_cells(center, center, 0, true));
        assert!(in_missile_damage_cells(center, (63, 0), 2, false));
        assert!(!in_missile_damage_cells(center, (63, 32), 2, false));
        assert!(in_missile_damage_cells(center, (31, 32), 2, true));
        assert!(in_missile_damage_cells(center, (-32, 31), 1, true));
        assert!(!in_missile_damage_cells(center, (0, 0), 1, true));
        assert!(in_missile_damage_cells(center, (0, 0), 1, false));
    }

    #[test]
    fn cell_range_85l6_swept_projectile_respects_cell_edges() {
        let target = (0, 0);
        assert!(skill_cell_contact((-100.0, 15.0), (100.0, 15.0), target, 0).is_some());
        assert!(skill_cell_contact((100.0, 15.0), (-100.0, 15.0), target, 0).is_some());
        assert!(!skill_cell_contact((-100.0, 32.0), (100.0, 32.0), target, 0).is_some());
        assert!(skill_cell_contact((-100.0, 32.0), (100.0, 32.0), target, 2).is_some());
        assert!(skill_cell_contact((-10.0, -10.0), (0.0, 0.0), target, 0).is_some());
        assert!(!skill_cell_contact((40.0, 40.0), (32.0, 32.0), target, 0).is_some());
        assert!(skill_cell_contact((4.0, 4.0), (4.0, 4.0), target, 0).is_some());
        assert!(!skill_cell_contact((-4.0, 4.0), (-4.0, 4.0), target, 0).is_some());
    }
}

pub fn walkable(obstacles: &impl Lookup<CellKey, grid2d::ObstacleGrid>, world: i32, x: i32, y: i32) -> bool {
    let ((rx, ry), cell, dx, dy) = grid2d::locate_with_offset(x, y);
    obstacles
        .get(&(world, rx, ry))
        .is_some_and(|g| !grid2d::is_blocked_at(g, cell, dx, dy))
}

pub fn step_toward(
    x: i32,
    y: i32,
    gx: i32,
    gy: i32,
    speed: i32,
    world: i32,
    obstacles: &impl Lookup<CellKey, grid2d::ObstacleGrid>,
    allow_unblock: bool,
) -> Option<(i32, i32)> {
    let dx = (gx - x) as f64;
    let dy = (gy - y) as f64;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 1.0 {
        return None;
    }
    let step = (speed.max(1) as f64).min(dist);
    let nx = x + (dx / dist * step).round() as i32;
    let ny = y + (dy / dist * step).round() as i32;
    if walkable(obstacles, world, nx, ny) {
        Some((nx, ny))
    } else if nx != x && walkable(obstacles, world, nx, y) {
        Some((nx, y))
    } else if ny != y && walkable(obstacles, world, x, ny) {
        Some((x, ny))
    } else if allow_unblock && walkable(obstacles, world, gx, gy) {
        Some((nx, ny))
    } else {
        None
    }
}

/// Snapshot of an NPC killed by a player (direct hit, AOE splash, or Poison DoT),
/// used by `listen::process_npc_death` so every death path runs `OnDeath`, EXP/level-up,
/// drops, Dã Tẩu progress, and F12 quest sync uniformly (mirrors `KNpc::DeathPunish` / `KNpc.cpp:1070`).
#[derive(Debug, Clone)]
pub struct NpcDeathEvent {
    pub acct: String,
    pub npc_id: u32,
    pub exp: i32,
    pub hp_max: i32,
    pub npc_level: i16,
    #[allow(dead_code)]
    pub npc_elite: u8,
    pub npc_name: String,
    pub npc_world: i32,
    pub npc_x: i32,
    pub npc_y: i32,
    pub has_drops: bool,
    pub drop_rate_file: String,
    pub treasure: i32,
    pub series: u8,
    pub script: String,
    pub prev_temps: [i32; 3],
    /// Accumulated per-party damage records from `KNpcDeathCalcExp::CalcExp`
    /// (`(leader_or_solo_acct, total_damage)`).
    pub damage_records: Vec<(String, i64)>,
}

/// Mirrors `KTeam::GetAroundTeammateNum` (`0x080e4ee0`):
/// counts other members of the same party on the same map with `dx^2 + dy^2 <= 0xfffff` (`1_048_575`).
pub fn around_teammate_count(
    team_leaders: &HashMap<String, String>,
    players_in_world: &[(String, i32, i32)],
    acct: &str,
    x: i32,
    y: i32,
) -> i32 {
    let Some(my_leader) = team_leaders.get(acct) else {
        return 0;
    };
    let mut count = 0;
    for (other, ox, oy) in players_in_world {
        if other == acct || team_leaders.get(other) != Some(my_leader) {
            continue;
        }
        let dx = (*ox - x) as i64;
        let dy = (*oy - y) as i64;
        if dx * dx + dy * dy <= jx_player::AROUND_TEAMMATE_DIST_SQ {
            count += 1;
        }
    }
    count
}

pub fn around_teammate_count_for_hit(
    team_leaders: &HashMap<String, String>,
    players_in_world: &[(String, i32, i32, i32)],
    acct: &str,
    x: i32,
    y: i32,
) -> i32 {
    let Some(my_leader) = team_leaders.get(acct) else {
        return 0;
    };
    let mut count = 0;
    for (other, ox, oy, _camp) in players_in_world {
        if other == acct || team_leaders.get(other) != Some(my_leader) {
            continue;
        }
        let dx = (*ox - x) as i64;
        let dy = (*oy - y) as i64;
        if dx * dx + dy * dy <= jx_player::AROUND_TEAMMATE_DIST_SQ {
            count += 1;
        }
    }
    count
}

/// Resolves `acct` to its `KNpcDeathCalcExp` slot key using a precomputed `team_leaders` map.
#[inline]
pub fn party_key_from<'a>(team_leaders: &'a HashMap<String, String>, acct: &'a str) -> &'a str {
    team_leaders.get(acct).map(String::as_str).unwrap_or(acct)
}

/// Advances all NPC state machines at 18 FPS. Lock order caller MUST keep: `accounts` -> `npcs` -> `ground_items`.
/// In-flight projectile launched by an NPC toward a player (`#343`).
#[derive(Clone, Debug)]
pub struct PendingNpcProjectile {
    pub npc_id: u32,
    pub npc_world: i32,
    pub npc_series: i32,
    pub npc_ar: i32,
    pub target_acct: String,
    pub skill_id: u16,
    pub skill_lv: i32,
    pub start_x: i32,
    pub start_y: i32,
    pub aim_x: i32,
    pub aim_y: i32,
    pub hit_radius: f64,
    pub arrive_tick: u64,
    pub is_melee: bool,
    pub uses_ar: bool,
    pub eval: jx_player::EvaluatedSkillDamage,
    pub seed: u64,
}

/// Active `SkillStyle == 0` cast queued by an NPC/Boss so `listen::combat_tick` can spawn
/// real server missiles (`ActiveMissile` + `mnew`/`mend`/`mhit`) at the NPC's skill level.
#[derive(Clone, Debug)]
pub struct PendingNpcSkillCast {
    pub npc_id: u32,
    pub npc_world: i32,
    pub npc_series: i32,
    pub npc_min_dmg: i32,
    pub npc_max_dmg: i32,
    pub npc_ar: i32,
    pub target_acct: String,
    pub skill_id: u16,
    pub skill_lv: i32,
    pub resolved: jx_player::SkillDef,
    pub start_x: i32,
    pub start_y: i32,
    pub aim_x: i32,
    pub aim_y: i32,
    pub uses_ar: bool,
    pub eval: jx_player::EvaluatedSkillDamage,
    pub seed: u64,
}

/// Applies `m_CurrentManaShield` (`manashield_p`) channel-by-channel (`KNpc::CalcDamage`
/// `0x0809e790`, `KNpc_combat.c:1213-1224`): when mana is low, earlier channels still absorb
/// until mana runs dry instead of failing all 5 channels at once.
/// Returns `(absorbed_channels, total_dmg, new_mana)`.
pub fn apply_mana_shield_channels(
    channels: [i32; 5],
    mana: i32,
    shield_pct: i32,
) -> ([i32; 5], i32, i32) {
    let mut out = [0i32; 5];
    let mut cur_mana = mana;
    let mut total = 0i32;
    for i in 0..5 {
        if channels[i] > 0 {
            let (rem, next_mana) = apply_mana_shield(channels[i], cur_mana, shield_pct);
            out[i] = rem;
            cur_mana = next_mana;
            total = total.saturating_add(rem);
        }
    }
    (out, total, cur_mana)
}

#[cfg(test)]
mod mana_shield_channel_tests {
    use super::apply_mana_shield_channels;

    #[test]
    fn mana_shield_absorbs_per_channel_when_mana_is_low() {
        // 50% shield on [100, 100, 0, 0, 0] with mana = 60:
        // ch[0] absorbs 50 (mana -> 10), ch[1] fails (50 > 10, mana -> 0).
        let (out, total, mana) = apply_mana_shield_channels([100, 100, 0, 0, 0], 60, 50);
        assert_eq!(out, [50, 100, 0, 0, 0]);
        assert_eq!(total, 150);
        assert_eq!(mana, 0);
    }
}

#[cfg(test)]
mod five_channel_tests {
    use super::*;

    #[test]
    fn resolve_five_channel_hit_handles_order_shield_curse_and_crit() {
        let eval = jx_player::EvaluatedSkillDamage {
            phys_dmg: 100,
            phys_base_in: 100,
            elem_channels: [0, 100, 100, 100, 100],
            series_damage_p: 0,
            ..Default::default()
        };
        // `res_pairs` order is [phys, cold, light, fire, poison].
        // Give light 50% res and fire 10% res to verify indices are NOT swapped.
        let out = resolve_five_channel_hit(FiveChannelHitInput {
            eval: &eval,
            attacker_phys_dmg_p: -20, // 100 -> 80 phys
            attacker_series: 0,
            defender_series: 1,
            defender_hp: 1000,
            res_pairs: [(0, 75), (0, 75), (50, 75), (10, 75), (0, 75)],
            res_deltas: [0; 5],
            armors: [0; 5],
            min_res_floor: MIN_RESIST_FLOOR,
            dynamic_magic_shield: 0,
            deadly_pct: 100, // doubles phys: 80 -> 160
            fatally_strike_pct: 0,
            fatally_strike_res: 0,
            crit_seed: 1,
            fatal_seed: 2,
        });
        assert!(out.crit);
        assert!(!out.fatal);
        assert_eq!(out.channels, [160, 100, 90, 50, 100]);
        assert_eq!(out.total, 500);
        assert!(out.has_raw_dmg);

        // `dynamic_magic_shield` reduces non-poison channels only; poison stays 100.
        let shielded = resolve_five_channel_hit(FiveChannelHitInput {
            eval: &eval,
            attacker_phys_dmg_p: 0,
            attacker_series: 0,
            defender_series: 0,
            defender_hp: 1000,
            res_pairs: [(0, 75); 5],
            res_deltas: [0; 5],
            armors: [0; 5],
            min_res_floor: MIN_RESIST_FLOOR,
            dynamic_magic_shield: 80, // 20 per non-poison channel (80 * 100 / 400)
            deadly_pct: 0,
            fatally_strike_pct: 0,
            fatally_strike_res: 0,
            crit_seed: 1,
            fatal_seed: 2,
        });
        assert_eq!(shielded.channels, [80, 80, 80, 80, 100]);
        assert_eq!(shielded.total, 420);

        // CRIT-03: negative `addphysicsdamage_p` curse (143 / 391) adds linearly into
        // `GetWeaponEnhance()` instead of multiplying final physical damage down to 0.
        // Example: base = 100, skill +300% -> 400, synergy +100% -> 800, weapon_enh +150% -> +150 = 950.
        // With curse -215%: weapon_enh becomes -65% -> -65, so total = 800 - 65 = 735 (NOT 0).
        let outer_eval = jx_player::EvaluatedSkillDamage {
            phys_dmg: 950,
            phys_base_in: 100,
            weapon_enh_pct: 150,
            is_outer: true,
            ..Default::default()
        };
        let cursed = resolve_five_channel_hit(FiveChannelHitInput {
            eval: &outer_eval,
            attacker_phys_dmg_p: -215,
            attacker_series: 0,
            defender_series: 0,
            defender_hp: 1000,
            res_pairs: [(0, 75); 5],
            res_deltas: [0; 5],
            armors: [0; 5],
            min_res_floor: MIN_RESIST_FLOOR,
            dynamic_magic_shield: 0,
            deadly_pct: 0,
            fatally_strike_pct: 0,
            fatally_strike_res: 0,
            crit_seed: 1,
            fatal_seed: 2,
        });
        assert_eq!(cursed.channels[0], 735);

        // MED-08: deadly strike doubles raw physical damage BEFORE armor/dynamic shield.
        // With raw phys = 100 and physics_armor_v = 30: (100 * 2) - 30 = 170 (NOT (100 - 30) * 2 = 140).
        let phys_only = jx_player::EvaluatedSkillDamage {
            phys_dmg: 100,
            is_outer: true,
            ..Default::default()
        };
        let crit_armored = resolve_five_channel_hit(FiveChannelHitInput {
            eval: &phys_only,
            attacker_phys_dmg_p: 0,
            attacker_series: 0,
            defender_series: 0,
            defender_hp: 1000,
            res_pairs: [(0, 75); 5],
            res_deltas: [0; 5],
            armors: [30, 0, 0, 0, 0],
            min_res_floor: MIN_RESIST_FLOOR,
            dynamic_magic_shield: 0,
            deadly_pct: 100,
            fatally_strike_pct: 0,
            fatally_strike_res: 0,
            crit_seed: 1,
            fatal_seed: 2,
        });
        assert!(crit_armored.crit);
        assert_eq!(crit_armored.channels[0], 170);
        // With raw phys = 100, dynamic_magic_shield = 40, no armor:
        // doubled raw = 200 -> shield absorbs 40 -> 160 (NOT (100 - 40) * 2 = 120).
        let crit_shielded = resolve_five_channel_hit(FiveChannelHitInput {
            eval: &phys_only,
            attacker_phys_dmg_p: 0,
            attacker_series: 0,
            defender_series: 0,
            defender_hp: 1000,
            res_pairs: [(0, 75); 5],
            res_deltas: [0; 5],
            armors: [0; 5],
            min_res_floor: MIN_RESIST_FLOOR,
            dynamic_magic_shield: 40,
            deadly_pct: 100,
            fatally_strike_pct: 0,
            fatally_strike_res: 0,
            crit_seed: 1,
            fatal_seed: 2,
        });
        assert!(crit_shielded.crit);
        assert_eq!(crit_shielded.channels[0], 160);
    }
}


