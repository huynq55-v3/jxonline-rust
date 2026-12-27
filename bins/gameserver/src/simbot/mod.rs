//! Thin gameserver adapter hosting the `jx-simbot` addon (M1b).
//!
//! Keeps bot roles strictly isolated from `goddess` and `bishop` via
//! `Role.is_simbot == true` and the `simbot:` account prefix.

pub mod adapter;
pub mod birth;
pub mod bot_card;
pub mod client;
pub mod gear;
pub mod observe;
pub mod social;
pub mod stall;
pub mod trade_ai;
pub mod travel;
pub mod walk;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jx_simbot::{
    circadian_target, classify_lod, plan_active_tick, plan_background_tick, should_run_active_slot,
    should_run_background_tick, utc_day_index, ActivityKind, BotProfile, BotRuntime, BotSnapshot,
    ChatContext, ChatVars, FileSimbotStore, LodCounts, LodTier, SimbotConfig, SimbotStore,
    Event, EventKind, EventLog, Reason, TemplateChatEngine,
};

use crate::listen::{Account, Role, World};
use client::{BotClient, Reply};
use travel::{band_place, Travel, TravelStep};
use walk::{WalkStep, Walker};
use birth::{account_of, build_role, save_roles};
use crate::player::MoveState;

pub const BOT_ACCOUNT_PREFIX: &str = "simbot:";

/// One player command that a bot sends in this tick.
struct PlannedCommand {
    /// Index of the bot in `BotSnapshot::bots`.
    rank: usize,
    /// Account of the bot.
    key: String,
    cmd: String,
}

/// Something on the map that a bot walks to.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Npc(u32),
    Drop(u32),
}

/// A bot leaves a target without a path alone for 30 seconds.
const NO_WAY_TICKS: u64 = 18 * 30;

/// How far the bot runs in the 2 ticks until its next decision, at its real speed.
fn run_reach(role: &Role, now: u64) -> i32 {
    let slow = role.status.curse_walk_speed_p(now);
    (role.stats.run_speed * (100 + slow).clamp(10, 300) / 100).max(1) * 2
}

/// Runtime host stored inside `World::simbot`.
pub struct SimbotHost {
    config_path: PathBuf,
    pub config: SimbotConfig,
    store: FileSimbotStore,
    pub snapshot: BotSnapshot,
    pub spawned_accounts: HashSet<String>,
    pub runtimes: HashMap<u32, BotRuntime>,
    pub last_lod: LodCounts,
    walker: Walker,
    travel: Travel,
    /// `gear_key` of the last look in the bag, for each bot.
    gear_seen: HashMap<u32, u64>,
    /// Targets that a bot (`bot_id`) could not walk to, and the tick until which it leaves them.
    no_way: HashMap<(u32, Target), u64>,
    last_save_tick: u64,
    /// Bots changed since the last save.
    dirty: bool,
    /// `bots.json` was read (or is absent). Before that nothing may be saved over it.
    loaded: bool,
    /// The save that runs now.
    saving: Option<std::thread::JoinHandle<()>>,
    events: EventLog,
    seen: HashMap<u32, observe::Seen>,
    /// Commands that a test adds to the next tick, as `(rank, command)`.
    #[cfg(test)]
    test_cmds: Vec<(usize, String)>,
}

const BOT_NAMES: &[&str] = &[
    "TieuPhong",
    "DocCoCauBai",
    "NgaMiKiem",
    "LaHan9x",
    "VoDanh",
    "KiemThanh",
    "BangTam",
    "ThietChuy",
    "DuongMon9x",
    "CaiBangSay",
    "VoDangKiem",
    "ThienNhanDao",
    "ConLonTu",
    "NguDocSau",
    "ThuyYenHoa",
    "ThienVuong",
    "ThieuLamQuyen",
    "MinhGiao",
    "HanBang",
    "PhongVan",
];

/// Compute a spread-out scene coordinate around `(cx, cy)` so bots don't stack on one pixel.
fn spread_spawn_pos(cx: i32, cy: i32, index: usize) -> (i32, i32) {
    let golden_angle = 2.399_963_229_728_653_f64;
    let r = 80.0 + ((index % 24) as f64 / 24.0).sqrt() * 200.0;
    let theta = (index as f64) * golden_angle;
    (
        cx + (r * theta.cos()).round() as i32,
        cy + (r * theta.sin()).round() as i32,
    )
}

impl SimbotHost {
    /// Load from `JX_SIMBOT_CONFIG` or `data/simbot/config.json`.
    /// When the config file is absent or `enabled: false`, zero files are created.
    pub fn load_default() -> Self {
        let config_path = std::env::var("JX_SIMBOT_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/simbot/config.json"));
        Self::from_config_path(config_path)
    }

    pub fn from_config_path(config_path: PathBuf) -> Self {
        let mut config = match SimbotConfig::load_or_default_disabled(&config_path) {
            Ok(cfg) => cfg,
            Err(err) => {
                eprintln!(
                    "simbot: invalid config {}: {err} (starting disabled)",
                    config_path.display()
                );
                SimbotConfig::default()
            }
        };
        if let Ok(raw) = std::env::var("JX_SIMBOT_ENABLED") {
            match raw.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "on" | "yes" => config.enabled = true,
                "0" | "false" | "off" | "no" => config.enabled = false,
                _ => {}
            }
        }
        let events = EventLog::start(&config.data_dir, &config.event_log);
        let store = FileSimbotStore::new(config.data_dir.clone());
        let mut host = Self {
            config_path,
            config,
            store,
            snapshot: BotSnapshot::default(),
            spawned_accounts: HashSet::new(),
            runtimes: HashMap::new(),
            last_lod: LodCounts::default(),
            walker: Walker::default(),
            travel: Travel::default(),
            gear_seen: HashMap::new(),
            no_way: HashMap::new(),
            last_save_tick: 0,
            dirty: false,
            loaded: false,
            saving: None,
            events,
            seen: HashMap::new(),
            #[cfg(test)]
            test_cmds: Vec::new(),
        };
        if host.config.enabled {
            if let Err(err) = host.load_bots() {
                eprintln!("simbot: {err} (starting disabled)");
                host.config.enabled = false;
            } else {
                println!(
                    "simbot: enabled (target_online={}, loaded_bots={}, dir={})",
                    host.config.target_online,
                    host.snapshot.bots.len(),
                    host.config.data_dir.display()
                );
            }
        }
        host
    }

    /// Read `bots.json` once. An unreadable file stays as it is, and no bot starts.
    fn load_bots(&mut self) -> Result<(), String> {
        if !self.loaded {
            self.snapshot = self.store.load_snapshot().map_err(|err| format!("cannot read bots.json: {err}"))?;
            self.loaded = true;
        }
        Ok(())
    }

    /// Ensure `snapshot.bots` has at least `target` profiles (created deterministically).
    fn ensure_profiles(&mut self, world: &World, target: usize) {
        while self.snapshot.bots.len() < target {
            let idx = self.snapshot.bots.len();
            let bot_id = (idx + 1) as u32;
            let name = if idx < BOT_NAMES.len() {
                BOT_NAMES[idx].to_string()
            } else {
                format!("{}{bot_id}", BOT_NAMES[idx % BOT_NAMES.len()])
            };
            let (archetype, faction) = if let Some(a) = self
                .config
                .archetypes
                .get(idx % self.config.archetypes.len().max(1))
            {
                (a.id.clone(), a.faction.clone())
            } else {
                ("default".to_string(), "wudang".to_string())
            };
            let mut profile = BotProfile::new(bot_id, name, archetype, faction);
            let (sx, sy) = spread_spawn_pos(world.spawn_x, world.spawn_y, idx);
            profile.world = world.spawn_world;
            profile.x = sx;
            profile.y = sy;
            self.snapshot.bots.push(profile);
            self.dirty = true;
        }
    }

    /// Spawn or despawn bot roles in `world.accounts` to match `desired_online`.
    pub fn reconcile_online(&mut self, world: &World, desired_online: usize) {
        if desired_online > 0 {
            self.ensure_profiles(world, desired_online);
        }

        let desired_keys: HashSet<String> = self
            .snapshot
            .bots
            .iter()
            .take(desired_online)
            .map(|b| format!("{BOT_ACCOUNT_PREFIX}{}", b.bot_id))
            .collect();

        let to_remove: Vec<String> = self
            .spawned_accounts
            .iter()
            .filter(|k| !desired_keys.contains(*k))
            .cloned()
            .collect();
        let to_add: Vec<BotProfile> = self
            .snapshot
            .bots
            .iter()
            .take(desired_online)
            .filter(|b| {
                let k = format!("{BOT_ACCOUNT_PREFIX}{}", b.bot_id);
                !self.spawned_accounts.contains(&k)
            })
            .cloned()
            .collect();

        if to_remove.is_empty() && to_add.is_empty() {
            return;
        }

        save_roles(
            world,
            self.snapshot.bots.iter_mut().filter(|b| to_remove.contains(&account_of(b))),
        );
        self.dirty = true;
        let reason = if self.config.enabled { Reason::Schedule } else { Reason::Gm };
        for bot in self.snapshot.bots.iter().filter(|b| to_remove.contains(&account_of(b))) {
            self.seen.remove(&bot.bot_id);
            self.events.push(event_of(bot, world, EventKind::Offline, Some(reason), String::new()));
        }
        let mut removed_broadcasts = Vec::new();
        let mut accounts = world.accounts.lock().expect("accounts");
        for key in to_remove {
            // Safety guard: never remove a non-simbot account.
            let removed_world = accounts
                .get(&key)
                .and_then(|a| a.role.as_ref())
                .filter(|r| r.is_simbot)
                .map(|r| r.world);
            if let Some(w) = removed_world {
                accounts.remove(&key);
                removed_broadcasts.push((key.clone(), w));
            }
            self.spawned_accounts.remove(&key);
        }
        for profile in to_add {
            let key = account_of(&profile);
            if accounts.contains_key(&key) {
                continue;
            }
            let role = build_role(world, &profile);
            accounts.insert(
                key.clone(),
                Account {
                    password: String::new(),
                    role: Some(role),
                    active_session: None,
                },
            );
            self.spawned_accounts.insert(key);
        }
        drop(accounts);
        for (key, w) in removed_broadcasts {
            let hash = crate::team::fnv1a(&key);
            crate::listen::push_to_world_others(world, &key, w, &format!("pleave {hash}\n"));
        }
    }

    /// Remove every spawned bot role from `world.accounts` without touching real players.
    pub fn despawn_all(&mut self, world: &World) {
        self.reconcile_online(world, 0);
        for bot in &mut self.snapshot.bots {
            bot.state = ActivityKind::IdleTown;
        }
    }

    /// Write `snapshot` to `data/simbot/bots.json` and wait for it.
    pub fn flush(&mut self) -> Result<(), String> {
        if !self.loaded {
            return Ok(());
        }
        if let Some(running) = self.saving.take() {
            let _ = running.join();
        }
        self.store
            .save_snapshot(&self.snapshot)
            .map_err(|e| e.to_string())?;
        self.dirty = false;
        Ok(())
    }

    /// Save on another thread, so the tick does not wait for the disk.
    fn autosave(&mut self, world: &World, now: u64) {
        let due = now.saturating_sub(self.last_save_tick) >= self.config.save_interval_ticks;
        if !self.loaded || !due || self.saving.as_ref().is_some_and(|t| !t.is_finished()) {
            return;
        }
        self.last_save_tick = now;
        if self.spawned_accounts.is_empty() && !self.dirty {
            return;
        }
        save_roles(world, self.snapshot.bots.iter_mut());
        self.dirty = false;
        let (store, snapshot) = (self.store.clone(), self.snapshot.clone());
        self.saving = Some(std::thread::spawn(move || {
            if let Err(err) = store.save_snapshot(&snapshot) {
                eprintln!("simbot: autosave failed: {err}");
            }
        }));
    }

    pub fn status_line(&self) -> String {
        format!(
            "ok simbot enabled={} online={} target={} active={} bg={} parked={} db_bots={} daily_out={} cap={} log_dropped={}",
            self.config.enabled,
            self.spawned_accounts.len(),
            self.config.target_online,
            self.last_lod.active,
            self.last_lod.background,
            self.last_lod.parked,
            self.snapshot.bots.len(),
            self.snapshot.global_daily_silver_out,
            self.config.economy.daily_global_silver_outflow_cap,
            self.events.dropped()
        )
    }

    /// Compare each online bot with its last look, and log the news.
    fn observe(&mut self, world: &World) {
        let accounts = world.accounts.lock().expect("accounts");
        for bot in &mut self.snapshot.bots {
            let Some(role) = accounts.get(&account_of(bot)).and_then(|a| a.role.as_ref()) else { continue };
            bot.level = role.stats.level.max(1) as u16;
            (bot.world, bot.x, bot.y) = (role.world, role.x, role.y);
            for (kind, detail) in self.seen.entry(bot.bot_id).or_default().look(role) {
                self.events.push(event_of(bot, world, kind, None, detail));
            }
        }
    }

    /// First step of a tick: decide what each bot does. The caller holds the `simbot` lock.
    fn plan_tick(&mut self, world: &World, now: u64) -> Vec<PlannedCommand> {
        if !self.config.enabled {
            if !self.spawned_accounts.is_empty() {
                self.despawn_all(world);
            }
            self.last_lod = LodCounts::default();
            return Vec::new();
        }
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if self
            .snapshot
            .reset_daily_if_needed(utc_day_index(now_unix))
        {
            self.dirty = true;
        }
        let utc_hour = ((now_unix / 3600) % 24) as u8;
        let desired_online = circadian_target(
            utc_hour,
            self.config.online_min,
            self.config.online_max,
            self.config.target_online,
            self.config.circadian_waves,
        );
        self.reconcile_online(world, desired_online);

        let real_worlds = adapter::collect_real_player_worlds(world);
        let mut counts = LodCounts::default();
        let bg_interval = self.config.lod_background_interval_ticks;
        let exp_mult = self.config.exp_rate_multiplier;
        self.travel.prepare(world, &self.config.train_maps);
        let bands = self.travel.bands().to_vec();
        let archetypes = &self.config.archetypes;

        // Collect pending actions without holding `accounts` across brain evaluation.
        let mut actions = Vec::new();
        for (rank, bot) in self.snapshot.bots.iter().enumerate() {
            let tier = classify_lod(bot.world, rank, desired_online, &real_worlds);
            counts.record(tier);
            let rt = self.runtimes.entry(bot.bot_id).or_insert_with(|| BotRuntime {
                bot_id: bot.bot_id,
                lod: tier,
                last_tick: 0,
                last_background_tick: 0,
                last_chat_tick: 0,
            });
            rt.lod = tier;
            match tier {
                LodTier::Parked => continue,
                LodTier::Active => {
                    if !should_run_active_slot(bot.bot_id, now, 3) {
                        continue;
                    }
                    rt.last_tick = now;
                    let arch = archetypes.iter().find(|a| a.id == bot.archetype);
                    let action = plan_active_tick(
                        bot.level,
                        bot.world,
                        bot.state,
                        &bands,
                        arch,
                        &bot.skills,
                    );
                    if action != jx_simbot::BotAction::None {
                        actions.push((rank, action));
                    }
                }
                LodTier::Background => {
                    if !should_run_background_tick(now, rt.last_background_tick, bg_interval) {
                        continue;
                    }
                    rt.last_background_tick = now;
                    let action = plan_background_tick(bot.level, bot.world, bot.state, &bands);
                    if action != jx_simbot::BotAction::None {
                        actions.push((rank, action));
                    }
                }
            }
        }
        self.last_lod = counts;

        for (rank, action) in actions {
            if let Some(profile) = self.snapshot.bots.get_mut(rank) {
                let key = format!("{BOT_ACCOUNT_PREFIX}{}", profile.bot_id);
                adapter::apply_bot_action(world, &key, profile, action, exp_mult);
                self.dirty = true;
            }
        }

        // Active bots act strictly through the REAL player command pipeline (`move` / `attack` /
        // `pickup` / `equip` / `addskill`) so damage, AR, defense, resists, MP cost, cooldowns,
        // drops, EXP%, and VFX match real players 100% with zero custom combat formulas.
        let mut bot_cmds: Vec<PlannedCommand> = Vec::new();
        self.no_way.retain(|_, until| *until > now);
        // Pre-index living combat monsters ONCE per tick for active maps only.
        // Avoids scanning all 74k global NPCs per bot (250x+ speedup on large servers).
        let mut active_npcs_by_world: HashMap<i32, Vec<(u32, i32, i32)>> = HashMap::new();
        {
            let mut accounts = world.accounts.lock().expect("accounts");
            let npcs = world.npcs.lock().expect("npcs");
            for n in npcs.iter() {
                if n.kind == 0
                    && n.hp > 0
                    && real_worlds.contains(&n.world)
                    && !matches!(n.state, crate::combat::NpcState::Dead { .. })
                {
                    active_npcs_by_world
                        .entry(n.world)
                        .or_default()
                        .push((n.id, n.x, n.y));
                }
            }
            let ground_items = world.ground_items.lock().expect("ground_items");
            for (rank, bot) in self.snapshot.bots.iter_mut().enumerate() {
                if rank >= desired_online || (now + bot.bot_id as u64) % 2 != 0 {
                    continue;
                }
                let key = format!("{BOT_ACCOUNT_PREFIX}{}", bot.bot_id);
                let Some(role) = accounts.get_mut(&key).and_then(|a| a.role.as_mut()) else {
                    continue;
                };
                // Every bot reads its queue, also on a map without players: chat goes to all maps.
                client::read_pending(role, &world.player_tables);
                if !role.is_simbot || matches!(bot.state, ActivityKind::Trading) {
                    continue;
                }
                // Where the bot has to train. It also travels when no player sees it.
                let trip = jx_simbot::select_train_map(bot.level, &bands)
                    .filter(|b| b.world != role.world || self.travel.is_travelling(bot.bot_id))
                    .map(|b| {
                        // Each bot has its own place in the area.
                        let (map, x, y) = band_place(b);
                        let (x, y) = spread_spawn_pos(x, y, bot.bot_id as usize);
                        (map, x, y)
                    });
                if !real_worlds.contains(&bot.world) {
                    if let (Some(target), false) = (trip, matches!(bot.state, ActivityKind::Stall)) {
                        let reach = run_reach(role, now);
                        if let TravelStep::Cmd(cmd) =
                            self.travel.step(world, &mut self.walker, bot.bot_id, role, reach, target, now)
                        {
                            bot_cmds.push(PlannedCommand { rank, key, cmd });
                        }
                    }
                    continue;
                }
                // Keep 1/3 of bots sitting neatly as Ba Lang Huyen stall vendors.
                if rank % 3 == 0 && role.world == world.spawn_world {
                    if bot.state != ActivityKind::Stall {
                        bot.state = ActivityKind::Stall;
                        let (sx, sy) = spread_spawn_pos(world.spawn_x, world.spawn_y, rank);
                        bot_cmds.push(PlannedCommand { rank, key, cmd: format!("move {sx} {sy} sit") });
                    }
                    continue;
                }
                if matches!(bot.state, ActivityKind::Stall) {
                    continue;
                }

                // 1. Spend skill points on configured archetype skills (SHXT <= 9x) or learned skills.
                if role.stats.skill_points > 0 && (now + bot.bot_id as u64) % 18 == 0 {
                    let arch = archetypes.iter().find(|a| a.id == bot.archetype);
                    let skill_to_up = arch
                        .and_then(|a| {
                            a.skill_priority.iter().copied().find(|&sid| {
                                role.stats
                                    .skills
                                    .iter()
                                    .find(|s| s.id == sid)
                                    .is_none_or(|s| s.level < 20)
                            })
                        })
                        .or_else(|| {
                            role.stats
                                .skills
                                .iter()
                                .find(|s| s.level < 20)
                                .map(|s| s.id)
                        });
                    if let Some(sid) = skill_to_up {
                        bot_cmds.push(PlannedCommand { rank, key: key.clone(), cmd: format!("addskill {sid}") });
                        continue;
                    }
                }

                // 2. Wear an item of the bag when it is better. Try again only after a change.
                if (now + bot.bot_id as u64) % 18 == 0 && !role.stats.is_dead() {
                    let arch = archetypes.iter().find(|a| a.id == bot.archetype);
                    let skill = jx_simbot::pick_skill(arch, &bot.skills).unwrap_or(53);
                    let gear = gear::gear_key(&role.stats, skill);
                    if self.gear_seen.insert(bot.bot_id, gear) != Some(gear) {
                        if let Some((uid, slot)) = gear::better_item(&role.stats, skill, &world.player_tables) {
                            bot_cmds.push(PlannedCommand { rank, key, cmd: format!("equip {uid} {slot}") });
                            continue;
                        }
                    }
                }

                // 2b. Buy HP/MP potions with real cash when out of stock (every ~10s).
                if (now + bot.bot_id as u64) % 180 == 0 {
                    let has_hp_pot = role.stats.bag.iter().any(|i| {
                        i.genre == crate::item::ITEM_GENRE_MEDICINE && matches!(i.detail, 0 | 2)
                    });
                    if !has_hp_pot && role.stats.cash >= 100 {
                        if let Some(tpl) = world.item_catalog.potion(0, 1) {
                            let cost = tpl.price.max(50) * 5;
                            if let Some(next_cash) =
                                crate::trade::checked_add_cash(role.stats.cash, -cost)
                            {
                                let uid = world
                                    .next_uid
                                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                if let Some(pot) = world.item_catalog.make_potion(uid, 0, 1, 5) {
                                    role.stats.cash = next_cash;
                                    role.stats.bag.push(pot);
                                    bot.cash = next_cash;
                                }
                            }
                        }
                    }
                    let has_mp_pot = role.stats.bag.iter().any(|i| {
                        i.genre == crate::item::ITEM_GENRE_MEDICINE && matches!(i.detail, 1 | 2)
                    });
                    if !has_mp_pot && role.stats.cash >= 100 {
                        if let Some(tpl) = world.item_catalog.potion(1, 1) {
                            let cost = tpl.price.max(50) * 5;
                            if let Some(next_cash) =
                                crate::trade::checked_add_cash(role.stats.cash, -cost)
                            {
                                let uid = world
                                    .next_uid
                                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                if let Some(pot) = world.item_catalog.make_potion(uid, 1, 1, 5) {
                                    role.stats.cash = next_cash;
                                    role.stats.bag.push(pot);
                                    bot.cash = next_cash;
                                }
                            }
                        }
                    }
                }

                // 2c. Drink real HP/MP potions via `useitem <uid>` before fleeing.
                let hp_need_pot = role.stats.life_max > 0
                    && (role.stats.life as i64) * 100 < (role.stats.life_max as i64) * 55;
                if hp_need_pot {
                    if let Some(pot_uid) = role.stats.bag.iter().find_map(|i| {
                        (i.genre == crate::item::ITEM_GENRE_MEDICINE && matches!(i.detail, 0 | 2))
                            .then_some(i.uid)
                    }) {
                        bot_cmds.push(PlannedCommand { rank, key: key.clone(), cmd: format!("useitem {pot_uid}") });
                        continue;
                    }
                }
                let mp_need_pot = role.stats.mana_max > 0
                    && (role.stats.mana as i64) * 100 < (role.stats.mana_max as i64) * 25;
                if mp_need_pot {
                    if let Some(pot_uid) = role.stats.bag.iter().find_map(|i| {
                        (i.genre == crate::item::ITEM_GENRE_MEDICINE && matches!(i.detail, 1 | 2))
                            .then_some(i.uid)
                    }) {
                        bot_cmds.push(PlannedCommand { rank, key: key.clone(), cmd: format!("useitem {pot_uid}") });
                        continue;
                    }
                }

                let rw = role.world;
                let rx = role.x;
                let ry = role.y;

                // 2d. Go to the training map, like a player.
                if let Some(target) = trip {
                    let reach = run_reach(role, now);
                    match self.travel.step(world, &mut self.walker, bot.bot_id, role, reach, target, now) {
                        TravelStep::Cmd(cmd) => {
                            bot_cmds.push(PlannedCommand { rank, key, cmd });
                            continue;
                        }
                        TravelStep::Wait => continue,
                        TravelStep::Arrived | TravelStep::NoRoute => {}
                    }
                }

                // 3. Pick up nearby money/items owned by this bot or unowned (within 260 px).
                let nearest_drop = ground_items
                    .iter()
                    .filter(|g| {
                        g.world == rw
                            && !self.no_way.contains_key(&(bot.bot_id, Target::Drop(g.id)))
                            && (g.owner.is_none()
                                || g.owner.as_deref() == Some(key.as_str())
                                || now >= g.belong_until)
                    })
                    .filter_map(|g| {
                        let dx = (g.x - rx) as i64;
                        let dy = (g.y - ry) as i64;
                        let d2 = dx * dx + dy * dy;
                        (d2 <= 260_i64 * 260_i64).then_some((g.id, g.x, g.y, d2))
                    })
                    .min_by_key(|&(_, _, _, d2)| d2);

                if let Some((drop_id, gx, gy, _)) = nearest_drop {
                    let dx = (gx - rx) as f64;
                    let dy = (gy - ry) as f64;
                    let dist = dx.hypot(dy);
                    if dist <= 140.0 {
                        bot_cmds.push(PlannedCommand { rank, key, cmd: format!("pickup {drop_id}") });
                    } else {
                        let at = (rw, rx, ry);
                        match self.walker.step(world, bot.bot_id, at, (gx, gy), run_reach(role, now)) {
                            WalkStep::Move { x, y } => {
                                bot_cmds.push(PlannedCommand { rank, key, cmd: format!("move {x} {y} run") });
                            }
                            WalkStep::Searching => {}
                            WalkStep::Arrived | WalkStep::PathNotFound => {
                                self.no_way.insert((bot.bot_id, Target::Drop(drop_id)), now + NO_WAY_TICKS);
                            }
                        }
                    }
                    continue;
                }

                // 4. Hunt nearest living combat monster on the same map (pre-indexed once per tick).
                let nearest = active_npcs_by_world
                    .get(&rw)
                    .and_then(|list| {
                        list.iter()
                            .copied()
                            .filter(|&(id, _, _)| !self.no_way.contains_key(&(bot.bot_id, Target::Npc(id))))
                            .min_by_key(|&(_, nx, ny)| {
                                let dx = (nx - rx) as i64;
                                let dy = (ny - ry) as i64;
                                dx * dx + dy * dy
                            })
                    });

                if let Some((npc_id, tx, ty)) = nearest {
                    let dx = (tx - rx) as f64;
                    let dy = (ty - ry) as f64;
                    let dist = dx.hypot(dy);
                    let hp_low = role.stats.life_max > 0
                        && (role.stats.life as i64) * 100 < (role.stats.life_max as i64) * 35;
                    let mp_low = role.stats.mana_max > 0
                        && (role.stats.mana as i64) * 100 < (role.stats.mana_max as i64) * 15;
                    if hp_low || mp_low {
                        if dist < 360.0 && dist > 1.0 {
                            // Flee straight away from the monster using real `move ... run`.
                            let rs = role.stats.run_speed.max(10);
                            let step = (rs * 2) as f64;
                            let fx = rx - (dx / dist * step).round() as i32;
                            let fy = ry - (dy / dist * step).round() as i32;
                            bot_cmds.push(PlannedCommand { rank, key, cmd: format!("move {fx} {fy} run") });
                        } else if role.stats.move_state != MoveState::Sit {
                            bot_cmds.push(PlannedCommand { rank, key, cmd: format!("move {rx} {ry} sit") });
                        }
                        continue;
                    }
                    if dist > 105.0 {
                        let at = (rw, rx, ry);
                        match self.walker.step(world, bot.bot_id, at, (tx, ty), run_reach(role, now)) {
                            WalkStep::Move { x, y } => {
                                bot_cmds.push(PlannedCommand { rank, key, cmd: format!("move {x} {y} run") });
                            }
                            WalkStep::Searching => {}
                            // Hunt another monster for some time.
                            WalkStep::Arrived | WalkStep::PathNotFound => {
                                self.no_way.insert((bot.bot_id, Target::Npc(npc_id)), now + NO_WAY_TICKS);
                            }
                        }
                    } else if now.saturating_sub(role.last_combat_tick) >= 18 {
                        role.last_combat_tick = now;
                        let arch = archetypes.iter().find(|a| a.id == bot.archetype);
                        let skill_id = jx_simbot::pick_skill(arch, &bot.skills).unwrap_or(53);
                        bot_cmds.push(PlannedCommand { rank, key, cmd: format!("attack {npc_id} {skill_id}") });
                    }
                } else if (now + bot.bot_id as u64) % 54 == 0 && role.world == world.spawn_world {
                    let phase = ((now / 54) as u64).wrapping_add(bot.bot_id as u64);
                    let dir = (phase % 8) as u8;
                    let step_x: i32 = match dir {
                        1 | 2 | 3 => 20,
                        5 | 6 | 7 => -20,
                        _ => 0,
                    };
                    let step_y: i32 = match dir {
                        0 | 1 | 7 => -14,
                        3 | 4 | 5 => 14,
                        _ => 0,
                    };
                    let (anchor_x, anchor_y) = spread_spawn_pos(
                        world.spawn_x,
                        world.spawn_y,
                        bot.bot_id.saturating_sub(1) as usize,
                    );
                    let nx = (rx + step_x).clamp(anchor_x - 96, anchor_x + 96);
                    let ny = (ry + step_y).clamp(anchor_y - 96, anchor_y + 96);
                    bot_cmds.push(PlannedCommand { rank, key, cmd: format!("move {nx} {ny} walk") });
                }
            }
        }
        #[cfg(test)]
        for (rank, cmd) in self.test_cmds.drain(..) {
            let key = format!("{BOT_ACCOUNT_PREFIX}{}", self.snapshot.bots[rank].bot_id);
            bot_cmds.push(PlannedCommand { rank, key, cmd });
        }

        // Lively market chatter: vendor/trade spam every ~8s when a real player is online.
        if !real_worlds.is_empty() && now > 0 && now % (18 * 8) == 0 {
            let ctx = match (now / (18 * 8)) % 4 {
                0 => Some("sell"),
                1 => Some("stall"),
                2 => Some("buy"),
                _ => None,
            };
            let _ = emit_random_global_chat(world, self, ctx, now);
        }
        bot_cmds
    }

    /// Last step of a tick: copy the roles that acted back to their profiles, then autosave.
    fn store_results(&mut self, world: &World, done: &[(PlannedCommand, Reply)], now: u64) {
        {
            let accounts = world.accounts.lock().expect("accounts");
            for (PlannedCommand { rank, key, cmd }, reply) in done {
                let Some(profile) = self.snapshot.bots.get_mut(*rank) else {
                    continue;
                };
                let Some(role) = accounts.get(key).and_then(|a| a.role.as_ref()) else {
                    continue;
                };
                if let Some(failure) = reply.failure() {
                    self.walker.refused(profile.bot_id, cmd, failure);
                }
                self.dirty = true;
                profile.world = role.world;
                profile.x = role.x;
                profile.y = role.y;
                profile.level = role.stats.level.max(1) as u16;
                profile.exp = role.stats.exp.max(0) as u64;
                profile.cash = role.stats.cash;
                profile.skills = role
                    .stats
                    .skills
                    .iter()
                    .map(|s| jx_role::SkillData {
                        id: s.id,
                        level: s.level,
                        exp: s.exp,
                    })
                    .collect();
            }
        }

        self.observe(world);
        self.autosave(world, now);
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A log line about `bot`, at the place where it is now.
fn event_of(bot: &BotProfile, world: &World, event: EventKind, reason: Option<Reason>, detail: String) -> Event {
    let quest = bot.quests.active.as_ref();
    Event {
        ts: unix_now(),
        tick: world.frames.load(std::sync::atomic::Ordering::Relaxed),
        bot: bot.bot_id,
        name: bot.name.clone(),
        level: bot.level,
        event,
        quest: quest.map(|q| q.id.clone()),
        step: quest.map(|q| q.step.clone()).filter(|s| !s.is_empty()),
        world: bot.world,
        x: bot.x,
        y: bot.y,
        reason,
        detail,
    }
}

/// Called once per 18 Hz tick inside `listen::serve`.
///
/// Commands run without the `simbot` lock, because a command can need it (near chat, Bot Card).
pub fn tick(world: &World, now: u64) {
    let cmds = match world.simbot.lock().expect("simbot").as_mut() {
        Some(host) => host.plan_tick(world, now),
        None => return,
    };
    let done: Vec<(PlannedCommand, Reply)> = cmds
        .into_iter()
        .map(|c| {
            let reply = BotClient::new(world, &c.key).send(&c.cmd);
            (c, reply)
        })
        .collect();
    // Auto-accept any pending party invites sent to bots.
    if now % 6 == 0 {
        let pending = world.teams.lock().expect("teams").pending_simbot_invites();
        for (bot_key, inviter) in pending {
            let reply = format!("team_reply {} 1", crate::team::fnv1a(&inviter));
            let _ = BotClient::new(world, &bot_key).send(&reply);
        }
    }
    if let Some(host) = world.simbot.lock().expect("simbot").as_mut() {
        host.store_results(world, &done, now);
    }
}

/// `config.enabled`. Do not call it with the `accounts` lock held: the order is `simbot` -> `accounts`.
pub fn is_enabled(world: &World) -> bool {
    world.simbot.lock().expect("simbot").as_ref().is_some_and(|h| h.config.enabled)
}

/// Check whether `acct` holds GM/admin permission (`admin_card_accounts`).
pub fn is_gm_account(world: &World, acct: &str) -> bool {
    world.admin_card_accounts.contains(acct)
}

/// Pick an online bot and broadcast a Vietnamese template message on the global chat channel.
pub fn emit_random_global_chat(
    world: &World,
    host: &SimbotHost,
    ctx_arg: Option<&str>,
    seed: u64,
) -> String {
    let Some(bot) = host
        .snapshot
        .bots
        .get((seed as usize) % host.snapshot.bots.len().max(1))
    else {
        return "fail no_bots_online".to_string();
    };
    let ctx = match ctx_arg.map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("sell") => ChatContext::Sell,
        Some("buy") => ChatContext::Buy,
        Some("bargain") => ChatContext::Bargain,
        Some("stall") => ChatContext::StallGreeting,
        Some("scam") => ChatContext::Scammed,
        Some("team") => ChatContext::TeamInvite,
        Some("boss") => ChatContext::BossCall,
        Some("tongkim") => ChatContext::TongKim,
        _ => match seed % 7 {
            0 => ChatContext::Sell,
            1 => ChatContext::Buy,
            2 => ChatContext::StallGreeting,
            3 => ChatContext::TeamInvite,
            4 => ChatContext::BossCall,
            5 => ChatContext::TongKim,
            _ => ChatContext::Bargain,
        },
    };
    let items = ["Nhẫn Kháng", "Áo Kim Phong", "Kiếm Bạch Ngọc", "Tiềm Năng", "Lệnh Bài"];
    let prices = ["50000", "120000", "300000", "800000"];
    let maps = ["Ba Lăng Huyện", "Biện Kinh", "Lâm An", "Thành Đô"];
    let vars = ChatVars {
        item: items[(seed as usize) % items.len()],
        price: prices[(seed as usize) % prices.len()],
        player: "Đại Hiệp",
        map: maps[(seed as usize) % maps.len()],
    };
    let engine = TemplateChatEngine::default();
    let text = engine.render(ctx, &vars, (seed as u32).wrapping_add(bot.bot_id));
    let line = format!("chat world {} {text}", bot.name);
    let mut accounts = world.accounts.lock().expect("accounts");
    let mut delivered = 0usize;
    for acc in accounts.values_mut() {
        if let Some(role) = acc.role.as_mut() {
            if !role.is_simbot {
                role.pending_events.push(line.clone());
                delivered += 1;
            }
        }
    }
    format!("ok simbot say delivered={delivered} line=\"{line}\"")
}

/// Handle a GM `simbot <subcmd>` command (also exposed via the Unix admin socket).
pub fn handle_gm_command(world: &World, subcmd: &str) -> String {
    handle_gm_command_from(world, None, subcmd)
}

/// Like [`handle_gm_command`], sent by the online GM `caller`: `gather` brings the bots to them.
/// The admin socket has no caller, so there `gather` uses any online player.
pub fn handle_gm_command_from(world: &World, caller: Option<&str>, subcmd: &str) -> String {
    let mut parts = subcmd.split_whitespace();
    let op = parts.next().unwrap_or("status");
    let mut guard = world.simbot.lock().expect("simbot");
    let Some(host) = guard.as_mut() else {
        return "fail simbot_not_initialized".to_string();
    };
    match op {
        "status" => host.status_line(),
        "reload" => match host.config.reload_from_path(&host.config_path) {
            Ok(()) => {
                host.store = FileSimbotStore::new(host.config.data_dir.clone());
                if host.config.enabled {
                    if let Err(err) = host.load_bots() {
                        host.config.enabled = false;
                        return format!("fail simbot {err}");
                    }
                }
                let target = if host.config.enabled {
                    host.config.target_online
                } else {
                    0
                };
                host.reconcile_online(world, target);
                format!("ok simbot reloaded {}", host.status_line())
            }
            Err(err) => format!("fail simbot reload: {err}"),
        },
        "count" => {
            let Some(raw) = parts.next() else {
                return "fail usage: simbot count <N>".to_string();
            };
            let Ok(n) = raw.parse::<usize>() else {
                return format!("fail invalid_count {raw}");
            };
            if n < host.config.online_min || n > host.config.online_max {
                return format!(
                    "fail count_out_of_range {n} (allowed {}..={})",
                    host.config.online_min, host.config.online_max
                );
            }
            host.config.target_online = n;
            if host.config.enabled {
                host.reconcile_online(world, n);
            }
            host.status_line()
        }
        "on" => {
            if let Err(err) = host.load_bots() {
                return format!("fail simbot {err}");
            }
            host.config.enabled = true;
            host.reconcile_online(world, host.config.target_online);
            host.status_line()
        }
        "off" => {
            host.config.enabled = false;
            host.despawn_all(world);
            if host.dirty {
                if let Err(err) = host.flush() {
                    return format!("fail simbot flush_on_off: {err}");
                }
            }
            host.status_line()
        }
        "say" | "chat" => {
            let ctx_arg = parts.next();
            emit_random_global_chat(world, host, ctx_arg, host.last_save_tick.wrapping_add(1))
        }
        "gather" => {
            let count = parts
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(10)
                .min(host.spawned_accounts.len());
            let target_pos = {
                let accounts = world.accounts.lock().expect("accounts");
                match caller {
                    Some(acct) => accounts.get(acct).and_then(|a| a.role.as_ref()),
                    None => accounts.values().filter_map(|a| a.role.as_ref()).find(|r| !r.is_simbot),
                }
                .map(|r| (r.world, r.x, r.y))
            };
            let (tw, tx, ty) = target_pos.unwrap_or((world.spawn_world, world.spawn_x, world.spawn_y));
            let mut moved = 0usize;
            let mut pushes = Vec::new();
            {
                let mut accounts = world.accounts.lock().expect("accounts");
                for (idx, bot) in host.snapshot.bots.iter_mut().take(count).enumerate() {
                    let key = format!("{BOT_ACCOUNT_PREFIX}{}", bot.bot_id);
                    let Some(role) = accounts.get_mut(&key).and_then(|a| a.role.as_mut()) else {
                        continue;
                    };
                    let (nx, ny) = spread_spawn_pos(tx, ty, idx);
                    role.world = tw;
                    role.x = nx;
                    role.y = ny;
                    role.stats.move_state = MoveState::Stand;
                    bot.world = tw;
                    bot.x = nx;
                    bot.y = ny;
                    let hash = crate::team::fnv1a(&key);
                    let rs = role.stats.run_speed.max(6);
                    pushes.push((key, tw, format!("pmove {hash} {nx} {ny} stand {rs} 0\n")));
                    moved += 1;
                }
            }
            for (key, w, line) in pushes {
                crate::listen::push_to_world_others(world, &key, w, &line);
            }
            host.dirty = true;
            format!("ok simbot gather moved={moved} to=world:{tw}({tx},{ty})")
        }
        "scatter" => {
            let mut moved = 0usize;
            let mut pushes = Vec::new();
            {
                let mut accounts = world.accounts.lock().expect("accounts");
                for (idx, bot) in host.snapshot.bots.iter_mut().enumerate() {
                    let key = format!("{BOT_ACCOUNT_PREFIX}{}", bot.bot_id);
                    let Some(role) = accounts.get_mut(&key).and_then(|a| a.role.as_mut()) else {
                        continue;
                    };
                    let (nx, ny) = spread_spawn_pos(world.spawn_x, world.spawn_y, idx);
                    role.world = world.spawn_world;
                    role.x = nx;
                    role.y = ny;
                    bot.world = world.spawn_world;
                    bot.x = nx;
                    bot.y = ny;
                    let hash = crate::team::fnv1a(&key);
                    let rs = role.stats.run_speed.max(6);
                    pushes.push((
                        key,
                        world.spawn_world,
                        format!("pmove {hash} {nx} {ny} stand {rs} 0\n"),
                    ));
                    moved += 1;
                }
            }
            for (key, w, line) in pushes {
                crate::listen::push_to_world_others(world, &key, w, &line);
            }
            host.dirty = true;
            format!(
                "ok simbot scatter moved={moved} spawn=world:{}({},{})",
                world.spawn_world, world.spawn_x, world.spawn_y
            )
        }
        "where" => {
            let accounts = world.accounts.lock().expect("accounts");
            let mut out = String::from("ok simbot where");
            for acc in accounts.values() {
                if let Some(r) = acc.role.as_ref() {
                    if !r.is_simbot {
                        out.push_str(&format!(" real={}@{}:({},{})", r.name, r.world, r.x, r.y));
                    }
                }
            }
            for bot in host.snapshot.bots.iter().take(10) {
                out.push_str(&format!(" {}@{}:({},{})", bot.name, bot.world, bot.x, bot.y));
            }
            out
        }
        "inspect" => {
            let Some(target) = parts.next() else {
                return "fail usage: simbot inspect <name>".to_string();
            };
            let Some(bot) = host
                .snapshot
                .bots
                .iter()
                .find(|b| b.name.eq_ignore_ascii_case(target))
            else {
                return format!("fail bot_not_found {target}");
            };
            let key = format!("{BOT_ACCOUNT_PREFIX}{}", bot.bot_id);
            let lod = host
                .runtimes
                .get(&bot.bot_id)
                .map(|r| format!("{:?}", r.lod))
                .unwrap_or_else(|| "Parked".to_string());
            let (hp, hp_max, resists) = {
                let accounts = world.accounts.lock().expect("accounts");
                accounts
                    .get(&key)
                    .and_then(|a| a.role.as_ref())
                    .map(|r| {
                        (
                            r.stats.life,
                            r.stats.life_max,
                            r.stats.resistances(&world.player_tables),
                        )
                    })
                    .unwrap_or((0, 0, (0, 0, 0, 0, 0)))
            };
            format!(
                "ok simbot inspect name={} id={} lv={} lod={lod} world={}({},{}) hp={hp}/{hp_max} cash={} skills={} grudges={} daily_out={} resists={:?}",
                bot.name,
                bot.bot_id,
                bot.level,
                bot.world,
                bot.x,
                bot.y,
                bot.cash,
                bot.skills.len(),
                bot.grudges.len(),
                bot.daily_silver_out,
                resists
            )
        }
        "ledger" => {
            let entries = host.store.read_ledger().unwrap_or_default();
            let (mut ok, mut scam, mut stall, mut net) = (0usize, 0usize, 0usize, 0i64);
            for e in &entries {
                match e.kind {
                    jx_simbot::LedgerKind::TradeOk => ok += 1,
                    jx_simbot::LedgerKind::TradeScam => scam += 1,
                    jx_simbot::LedgerKind::StallSale => stall += 1,
                }
                net = net.saturating_add(e.silver_delta);
            }
            format!(
                "ok simbot ledger total={} trade_ok={ok} trade_scam={scam} stall_sale={stall} net_silver={net}",
                entries.len()
            )
        }
        "scam-test" => {
            let player = parts.next().unwrap_or("TestPlayer");
            let Some(bot) = host.snapshot.bots.first_mut() else {
                return "fail no_bots_online".to_string();
            };
            let mut cfg = host.config.economy.clone();
            cfg.scam_confirm_chance = 1.0;
            let filter = jx_simbot::OptionFilter::new(cfg.blocked_options.clone());
            let now_unix = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let outcome = trade_ai::evaluate_and_record_trade(
                bot,
                &mut host.snapshot.global_daily_silver_out,
                player,
                100_000,
                10_000,
                &[],
                &cfg,
                &filter,
                0.0,
                now_unix,
                &host.store,
            );
            host.dirty = true;
            format!(
                "ok simbot scam-test bot={} decision={:?} chat={:?}",
                bot.name, outcome.decision, outcome.chat_line
            )
        }
        "reset-db" => {
            host.despawn_all(world);
            host.snapshot = BotSnapshot::default();
            host.runtimes.clear();
            host.dirty = true;
            if host.config.enabled {
                host.reconcile_online(world, host.config.target_online);
            }
            let _ = host.flush();
            format!("ok simbot reset-db {}", host.status_line())
        }
        "help" => {
            "ok simbot cmds: status reload count <N> on off say [ctx] gather [N] scatter where inspect <name> ledger scam-test <player> reset-db help".to_string()
        }
        other => format!("fail unknown_simbot_cmd {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use crate::listen::new_simbot_test_world as test_world;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "jx-gs-simbot-{tag}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        p
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn disabled_config_creates_no_bots_and_no_files() {
        let dir = temp_dir("disabled");
        let cfg_path = dir.join("config.json");
        let host = SimbotHost::from_config_path(cfg_path);
        assert!(!host.config.enabled);

        let world = test_world(host);
        tick(&world, 1);
        tick(&world, 10_000);
        assert!(world.accounts.lock().unwrap().is_empty());
        assert!(!dir.exists());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn gm_on_count_off_preserves_real_players() {
        let dir = temp_dir("gm");
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        fs::write(
            &cfg_path,
            format!(
                r#"{{"enabled": false, "data_dir": "{}", "online_min": 1, "online_max": 20, "target_online": 3}}"#,
                dir.display()
            ),
        )
        .unwrap();

        let host = SimbotHost::from_config_path(cfg_path);
        let world = test_world(host);
        assert!(is_gm_account(&world, "gm"));
        assert!(!is_gm_account(&world, "player1"));

        // Insert a real player role.
        {
            let mut accounts = world.accounts.lock().unwrap();
            let mut real_role =
                build_role(&world, &BotProfile::new(999, "RealPlayer".into(), "d".into(), "wudang".into()));
            real_role.is_simbot = false;
            accounts.insert(
                "real_acc".into(),
                Account {
                    password: "x".into(),
                    role: Some(real_role),
                    active_session: Some(1),
                },
            );
        }

        let on_resp = handle_gm_command(&world, "on");
        assert!(on_resp.contains("enabled=true online=3 target=3"), "{on_resp}");
        assert_eq!(world.accounts.lock().unwrap().len(), 4);

        let cnt_resp = handle_gm_command(&world, "count 5");
        assert!(cnt_resp.contains("online=5 target=5"), "{cnt_resp}");
        assert_eq!(world.accounts.lock().unwrap().len(), 6);

        let say_resp = handle_gm_command(&world, "say sell");
        assert!(say_resp.contains("delivered=1"), "{say_resp}");
        {
            let accounts = world.accounts.lock().unwrap();
            let evs = &accounts["real_acc"].role.as_ref().unwrap().pending_events;
            assert!(evs.iter().any(|e| e.starts_with("chat world ")));
        }

        let off_resp = handle_gm_command(&world, "off");
        assert!(off_resp.contains("enabled=false online=0"), "{off_resp}");
        let accounts = world.accounts.lock().unwrap();
        assert_eq!(accounts.len(), 1);
        assert!(accounts.contains_key("real_acc"));
        assert!(!accounts["real_acc"].role.as_ref().unwrap().is_simbot);
        drop(accounts);
        assert!(dir.join("bots.json").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn exp_parity_matches_real_player() {
        let dir = temp_dir("exp-parity");
        let host = SimbotHost::from_config_path(dir.join("config.json"));
        let world = test_world(host);

        let mut real = crate::player::CharacterStats::new_wood(&world.player_tables);
        real.level = 15;
        real.next_exp = world.player_tables.next_exp(15);
        real.fight_state = 1;

        let mut bot = crate::player::CharacterStats::new_wood(&world.player_tables);
        bot.level = 15;
        bot.next_exp = world.player_tables.next_exp(15);
        bot.fight_state = 1;

        let (real_gain, real_lv) =
            real.add_combat_exp_boosted(500, 15, 1, 0, &world.player_tables);
        let (bot_gain, bot_lv) =
            adapter::grant_combat_exp(&mut bot, 500, 15, 0, &world.player_tables);

        assert_eq!(bot_gain, real_gain);
        assert_eq!(bot_lv, real_lv);
        assert_eq!(bot.exp, real.exp);
        let real_pct = (real.exp as f64 / real.next_exp.max(1) as f64) * 100.0;
        let bot_pct = (bot.exp as f64 / bot.next_exp.max(1) as f64) * 100.0;
        assert!((bot_pct - real_pct).abs() <= 0.01);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn perf_300_bots_50_active_250_background_under_5ms() {
        let dir = temp_dir("perf300");
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        fs::write(
            &cfg_path,
            format!(
                r#"{{
                    "enabled": true,
                    "data_dir": "{}",
                    "online_min": 1,
                    "online_max": 300,
                    "target_online": 300,
                    "circadian_waves": false,
                    "lod_background_interval_ticks": 90,
                    "save_interval_ticks": 999999,
                    "train_maps": [
                        {{"min_level": 1, "max_level": 19, "world": 53, "x": 1600, "y": 3200}},
                        {{"min_level": 20, "max_level": 99, "world": 78, "x": 1580, "y": 3240}}
                    ]
                }}"#,
                dir.display()
            ),
        )
        .unwrap();

        let host = SimbotHost::from_config_path(cfg_path);
        let world = test_world(host);

        // One real player on world 53 -> bots on 53 are Active, bots on 78 are Background.
        {
            let mut accounts = world.accounts.lock().unwrap();
            let mut real_role = build_role(
                &world,
                &BotProfile::new(9999, "RealPlayer".into(), "d".into(), "wudang".into()),
            );
            real_role.is_simbot = false;
            real_role.world = 53;
            accounts.insert(
                "real_acc".into(),
                Account {
                    password: "x".into(),
                    role: Some(real_role),
                    active_session: Some(1),
                },
            );
        }

        // Initial spawn tick (excluded from steady-state frame timing).
        tick(&world, 1);
        {
            let mut guard = world.simbot.lock().unwrap();
            let h = guard.as_mut().unwrap();
            for (i, bot) in h.snapshot.bots.iter_mut().enumerate() {
                if i < 50 {
                    bot.world = 53;
                    bot.level = 10;
                    bot.state = ActivityKind::Training;
                } else {
                    bot.world = 78;
                    bot.level = 25;
                    bot.state = ActivityKind::Training;
                }
            }
            let mut accounts = world.accounts.lock().unwrap();
            for bot in &h.snapshot.bots {
                let role = accounts.get_mut(&account_of(bot)).unwrap().role.as_mut().unwrap();
                (role.world, role.stats.level) = (bot.world, i32::from(bot.level));
            }
        }

        let start = std::time::Instant::now();
        for t in 2..=91 {
            tick(&world, t);
        }
        let elapsed = start.elapsed();
        let avg_ms = elapsed.as_secs_f64() * 1000.0 / 90.0;
        let lod = world.simbot.lock().unwrap().as_ref().unwrap().last_lod;
        println!(
            "simbot 300-bot perf: 90 ticks total={:.2}ms avg={:.3}ms/tick active={} bg={} parked={}",
            elapsed.as_secs_f64() * 1000.0,
            avg_ms,
            lod.active,
            lod.background,
            lod.parked
        );
        assert_eq!(lod.active, 50);
        assert_eq!(lod.background, 250);
        assert!(avg_ms < 5.0, "expected avg tick < 5ms, got {avg_ms:.3}ms");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn active_bot_learns_skill_equips_pickups_and_moves_like_player() {
        let dir = temp_dir("realplayer");
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        fs::write(
            &cfg_path,
            format!(
                r#"{{
                    "enabled": true,
                    "data_dir": "{}",
                    "online_min": 1,
                    "online_max": 10,
                    "target_online": 2,
                    "circadian_waves": false,
                    "save_interval_ticks": 999999,
                    "archetypes": [
                        {{"id": "nga_mi_buff", "faction": "emei", "skill_priority": [80], "role": "support"}}
                    ]
                }}"#,
                dir.display()
            ),
        )
        .unwrap();

        let host = SimbotHost::from_config_path(cfg_path);
        let world = test_world(host);

        // Real player on map 53 makes bots Active.
        {
            let mut accounts = world.accounts.lock().unwrap();
            let mut real_role = build_role(
                &world,
                &BotProfile::new(9999, "RealPlayer".into(), "d".into(), "wudang".into()),
            );
            real_role.is_simbot = false;
            real_role.world = 53;
            accounts.insert(
                "real_acc".into(),
                Account {
                    password: "x".into(),
                    role: Some(real_role),
                    active_session: Some(1),
                },
            );
        }

        // Initial spawn (rank 0 sits as stall vendor; rank 1 = simbot:2 is a hunter).
        tick(&world, 1);

        // 1. Give simbot:2 level 20, a skill point + learned skill 80 -> upgrades via real `addskill`.
        {
            let mut accounts = world.accounts.lock().unwrap();
            let bot = accounts.get_mut("simbot:2").unwrap().role.as_mut().unwrap();
            bot.stats.level = 20;
            bot.stats.skill_points = 1;
            bot.stats.skills.push(crate::player::PlayerSkill {
                id: 80,
                level: 1,
                exp: 0,
            });
            bot.world = 53;
            bot.x = 50400;
            bot.y = 100800;
        }
        tick(&world, 16); // (16 + 2) % 18 == 0
        {
            let accounts = world.accounts.lock().unwrap();
            let bot = accounts["simbot:2"].role.as_ref().unwrap();
            assert_eq!(bot.stats.skill_points, 0, "bot should spend skill point via addskill");
            assert_eq!(bot.stats.skills.iter().find(|s| s.id == 80).unwrap().level, 2);
        }

        // 2. Drop money right near simbot:2 -> bot picks it up via real `pickup`.
        let before_cash = world.accounts.lock().unwrap()["simbot:2"]
            .role
            .as_ref()
            .unwrap()
            .stats
            .cash;
        world.ground_items.lock().unwrap().push(crate::item::GroundItem {
            id: 777,
            world: 53,
            x: 50420,
            y: 100810,
            spawned_tick: 1,
            owner: None,
            belong_until: 0,
            life_ticks: 10_000,
            kind: crate::item::GroundKind::Money(1234),
        });
        tick(&world, 20);
        let after_cash = world.accounts.lock().unwrap()["simbot:2"]
            .role
            .as_ref()
            .unwrap()
            .stats
            .cash;
        assert_eq!(after_cash, before_cash + 1234, "bot should pick up nearby money");
        assert!(world.ground_items.lock().unwrap().is_empty());

        // 3. Give simbot:2 an equippable ring in bag -> bot equips it (keeps bound Phù!).
        let ring = crate::item::ItemInstance {
            uid: 888,
            name: "Nhan Test".into(),
            genre: 0,
            count: 1,
            detail: 3, // ring
            particular: 0,
            series: 0,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 0,
            price: 100,
            icon: String::new(),
            obj_idx: 0,
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: -1,
            max_durability: 0,
            width: 1,
            height: 1,
            grid_x: u8::MAX,
            grid_y: u8::MAX,
            grid_tab: 0,
            gold_id: 0,
            gold_set_id: 0,
            gold_set_total: 0,
            ma_levels: [0; 6],
            magic_level_sum: 0,
            magic_times: Vec::new(),
            base_price: 100,
            magic: Vec::new(),
        };
        world
            .accounts
            .lock()
            .unwrap()
            .get_mut("simbot:2")
            .unwrap()
            .role
            .as_mut()
            .unwrap()
            .stats
            .bag
            .push(ring);
        tick(&world, 34); // (34 + 2) % 18 == 0
        {
            let accounts = world.accounts.lock().unwrap();
            let bot = accounts["simbot:2"].role.as_ref().unwrap();
            assert!(
                bot.stats.equipped.iter().flatten().any(|i| i.uid == 888),
                "bot should equip ring from bag"
            );
            assert!(
                bot.stats.bag.iter().any(bot_card::is_bot_bound_instance),
                "bot must keep its bound Phù"
            );
        }

        // 4. Rings with life: the bot fills the second slot, then replaces the plain ring. The worst one
        // stays in the bag, and the bot stops to swap.
        {
            let mut accounts = world.accounts.lock().unwrap();
            let bot = accounts.get_mut("simbot:2").unwrap().role.as_mut().unwrap();
            let plain = bot.stats.equipped.iter().flatten().find(|i| i.uid == 888).unwrap().clone();
            for (uid, life) in [(889, 50), (890, 90), (891, 10)] {
                let mut ring = plain.clone();
                (ring.uid, ring.grid_x, ring.grid_y) = (uid, u8::MAX, u8::MAX);
                ring.magic = vec![crate::item::MagicLine { attr_id: 85, val: life, param3: 0 }];
                bot.stats.bag.push(ring);
            }
        }
        for now in (52..52 + 18 * 8).step_by(18) {
            tick(&world, now);
        }
        {
            let accounts = world.accounts.lock().unwrap();
            let bot = accounts["simbot:2"].role.as_ref().unwrap();
            let mut worn: Vec<u32> = [6, 7].iter().filter_map(|&i| bot.stats.equipped[i].as_ref()).map(|i| i.uid).collect();
            worn.sort_unstable();
            assert_eq!(worn, [889, 890]);
            assert!([888, 891].iter().all(|u| bot.stats.bag.iter().any(|i| i.uid == *u)));
        }

        let _ = fs::remove_dir_all(&dir);
    }

    /// Everything that a quest needs survives a restart, and nothing goes to `goddess`.
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_restart_keeps_the_whole_character() {
        let dir = temp_dir("restart");
        fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("config.json");
        fs::write(&cfg, format!(
            r#"{{"enabled": true, "data_dir": "{}", "online_min": 1, "online_max": 5, "target_online": 1, "circadian_waves": false}}"#,
            dir.display()
        )).unwrap();
        let mut world = test_world(SimbotHost::from_config_path(cfg.clone()));
        let saves = world.watch_saves();
        tick(&world, 1);
        let before = {
            let mut accounts = world.accounts.lock().unwrap();
            let r = accounts.get_mut("simbot:1").unwrap().role.as_mut().unwrap();
            r.stats.set_level(30, &world.player_tables);
            r.stats.cash = 4321;
            r.stats.tasks.insert(1021, 77);
            r.stats.learn_magic(80, 4);
            r.stats.vitality += 3;
            r.to_role_data("simbot:1")
        };
        for cmd in ["dropitem 1", "addstat vit 1", "addstat vit 1"] {
            client::BotClient::new(&world, "simbot:1").send(cmd);
        }
        let changed = world.accounts.lock().unwrap()["simbot:1"].role.as_ref().unwrap().to_role_data("simbot:1");
        assert_eq!(changed.vitality, before.vitality + 2);
        let off = handle_gm_command(&world, "off");
        assert!(off.contains("online=0"), "{off}");
        assert_eq!(saves.names(), [""; 0], "a bot was sent to goddess");

        let world = test_world(SimbotHost::from_config_path(cfg));
        tick(&world, 1);
        let after = world.accounts.lock().unwrap()["simbot:1"].role.as_ref().unwrap().to_role_data("simbot:1");
        assert_eq!((after.level, after.cash, after.vitality), (30, 4321, changed.vitality));
        assert_eq!(after.tasks, changed.tasks);
        assert_eq!(after.skills, changed.skills);
        assert_eq!(after.bag, changed.bag);
        assert_eq!(after.life_max, changed.life_max);
        let _ = fs::remove_dir_all(&dir);
    }

    /// `simbot on` after a start with the config off must not lose the bots of the file.
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn an_existing_or_broken_file_is_never_overwritten() {
        let dir = temp_dir("keep");
        fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("config.json");
        fs::write(&cfg, format!(
            r#"{{"enabled": false, "data_dir": "{}", "online_min": 1, "online_max": 5, "target_online": 1}}"#,
            dir.display()
        )).unwrap();
        let bots = dir.join("bots.json");
        let old = r#"{"bots": [{"bot_id": 1, "name": "CuNhan", "archetype": "d", "level": 34, "exp": 5, "faction": "emei", "cash": 900, "world": 53, "x": 1, "y": 1}]}"#;
        fs::write(&bots, old).unwrap();
        let world = test_world(SimbotHost::from_config_path(cfg.clone()));
        handle_gm_command(&world, "on");
        {
            let accounts = world.accounts.lock().unwrap();
            let r = accounts["simbot:1"].role.as_ref().unwrap();
            assert_eq!((r.name.as_str(), r.stats.level, r.stats.cash), ("CuNhan", 34, 900));
            assert_eq!((r.stats.faction.as_str(), r.stats.series), ("emei", 2));
            // A level 34 character, not a level 1 character with another number.
            assert_eq!((r.stats.attr_points, r.stats.skill_points), (33 * 5, 33));
        }
        handle_gm_command(&world, "off");
        assert_eq!(fs::read_to_string(dir.join("bots.v1.bak.json")).unwrap(), old);

        fs::write(&bots, "{broken").unwrap();
        let world = test_world(SimbotHost::from_config_path(cfg));
        assert!(handle_gm_command(&world, "on").starts_with("fail simbot"));
        handle_gm_command(&world, "off");
        assert_eq!(fs::read_to_string(&bots).unwrap(), "{broken");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn real_events_reach_the_log() {
        let dir = temp_dir("events");
        fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("config.json");
        fs::write(&cfg, format!(
            r#"{{"enabled": true, "data_dir": "{}", "online_min": 1, "online_max": 5, "target_online": 1, "circadian_waves": false}}"#,
            dir.display()
        )).unwrap();
        let world = test_world(SimbotHost::from_config_path(cfg));
        tick(&world, 1);
        assert!(!dir.join("events.jsonl").exists(), "a normal start is no event");
        {
            let mut accounts = world.accounts.lock().unwrap();
            let r = accounts.get_mut("simbot:1").unwrap().role.as_mut().unwrap();
            let level = r.stats.level + 1;
            r.stats.set_level(level, &world.player_tables);
            r.stats.learn_magic(80, 1);
            r.stats.life = 0;
        }
        tick(&world, 2);
        tick(&world, 3);
        handle_gm_command(&world, "off");
        drop(world);
        let text = fs::read_to_string(dir.join("events.jsonl")).unwrap();
        let events: Vec<Event> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let kinds: Vec<EventKind> = events.iter().map(|e| e.event).collect();
        assert_eq!(kinds, [EventKind::LevelUp, EventKind::SkillNew, EventKind::Death, EventKind::Offline]);
        assert!(!events[1].detail.is_empty());
        assert_eq!(events[3].reason, Some(Reason::Gm));
        let _ = fs::remove_dir_all(&dir);
    }
}
