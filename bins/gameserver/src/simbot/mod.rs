//! Thin gameserver adapter hosting the `jx-simbot` addon (M1b).
//!
//! Keeps bot roles strictly isolated from `goddess` and `bishop` via
//! `Role.is_simbot == true` and the `simbot:` account prefix.

pub mod adapter;
pub mod birth;
pub mod bot_card;
pub mod client;
mod da_tau;
pub mod gear;
pub mod life;
pub mod observe;
mod quest;
mod shop;
pub mod social;
pub mod stall;
pub mod trade_ai;
pub mod travel;
pub mod walk;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jx_simbot::{
    circadian_target, classify_lod, utc_day_index, ActivityKind, BotProfile, BotSnapshot,
    ChatContext, ChatVars, Event, EventChat, EventKind, EventLog, FileSimbotStore, LodCounts, LodTier, News, Reason,
    SimbotConfig, SimbotStore, TemplateChatEngine,
};

use crate::listen::{Account, World};
use client::{BotClient, Reply};
use life::{Act, Life, Me, Scene};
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

/// Runtime host stored inside `World::simbot`.
pub struct SimbotHost {
    config_path: PathBuf,
    pub config: SimbotConfig,
    store: FileSimbotStore,
    pub snapshot: BotSnapshot,
    pub spawned_accounts: HashSet<String>,
    pub last_lod: LodCounts,
    life: Life,
    last_save_tick: u64,
    /// Bots changed since the last save.
    dirty: bool,
    /// `bots.json` was read (or is absent). Before that nothing may be saved over it.
    loaded: bool,
    /// The save that runs now.
    saving: Option<std::thread::JoinHandle<()>>,
    /// Mean milliseconds of a tick, and the number of bots that the server can carry.
    load_ms: f64,
    load_limit: Option<usize>,
    #[cfg(test)]
    last_tick_ms: f64,
    /// Command or refusal -> how often.
    #[cfg(test)]
    tally: std::collections::BTreeMap<String, u32>,
    /// Commands at a shop, and how they changed the silver of the bot.
    #[cfg(test)]
    trades: Vec<(String, i32)>,
    events: EventLog,
    chatter: EventChat,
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

const FACTIONS: [&str; 10] =
    ["shaolin", "tianwang", "tangmen", "wudu", "emei", "cuiyan", "gaibang", "tianren", "wudang", "kunlun"];

/// Highest level of a new bot: SHXT ends with the skills of level 90.
const MAX_START_LEVEL: u16 = 95;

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

/// A free place near `(cx, cy)`: each `index` gets its own one.
fn free_place(world: &World, map: i32, (cx, cy): (i32, i32), index: usize) -> (i32, i32) {
    let tries = (0..24).map(|n| spread_spawn_pos(cx, cy, index + n * 7));
    tries.into_iter().find(|&(x, y)| travel::is_open(world, map, x, y)).unwrap_or((cx, cy))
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
            last_lod: LodCounts::default(),
            life: Life::default(),
            last_save_tick: 0,
            dirty: false,
            loaded: false,
            saving: None,
            load_ms: 0.0,
            load_limit: None,
            #[cfg(test)]
            last_tick_ms: 0.0,
            #[cfg(test)]
            tally: Default::default(),
            #[cfg(test)]
            trades: Vec::new(),
            events,
            chatter: EventChat::default(),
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
        if self.snapshot.bots.len() >= target {
            return;
        }
        self.life.travel.prepare(world, &self.config.train_maps);
        let bands = self.life.travel.bands().to_vec();
        // The archetypes of the config, and each faction that has none.
        let mut kinds: Vec<(String, String)> =
            self.config.archetypes.iter().map(|a| (a.id.clone(), a.faction.clone())).collect();
        for faction in FACTIONS {
            let fid = jx_role::faction_id_from_str(faction);
            if kinds.iter().all(|(_, f)| jx_role::faction_id_from_str(f) != fid) {
                kinds.push(("default".into(), faction.into()));
            }
        }
        while self.snapshot.bots.len() < target {
            let idx = self.snapshot.bots.len();
            let bot_id = (idx + 1) as u32;
            let name = if idx < BOT_NAMES.len() {
                BOT_NAMES[idx].to_string()
            } else {
                format!("{}{bot_id}", BOT_NAMES[idx % BOT_NAMES.len()])
            };
            let (archetype, faction) = kinds[idx % kinds.len()].clone();
            let mut profile = BotProfile::new(bot_id, name, archetype, faction);
            // Vendors live in the first town. The others are spread over all levels and maps, like
            // the players of a server that runs for some time.
            let is_vendor = self.config.stalls.enabled && idx % 3 == 0;
            let band = (!is_vendor && !bands.is_empty()).then(|| &bands[idx % bands.len()]);
            if let Some(band) = band {
                let top = band.max_level.min(MAX_START_LEVEL).max(band.min_level);
                let step = (idx as u32).wrapping_mul(2_654_435_761) >> 16;
                profile.level = band.min_level + (step % u32::from(top - band.min_level + 1)) as u16;
                profile.cash = i32::from(profile.level) * 200;
                let (map, x, y) = travel::band_place(band);
                profile.world = map;
                (profile.x, profile.y) = free_place(world, map, (x, y), bot_id as usize);
            } else {
                profile.world = world.spawn_world;
                (profile.x, profile.y) = spread_spawn_pos(world.spawn_x, world.spawn_y, idx);
            }
            self.snapshot.bots.push(profile);
            self.dirty = true;
        }
    }

    /// Spawn or despawn bot roles in `world.accounts` to match `desired_online`.
    pub fn reconcile_online(&mut self, world: &World, desired_online: usize) {
        if desired_online > 0 {
            self.ensure_profiles(world, desired_online);
        }

        let now_unix = unix_now();
        let is_ready = |b: &&BotProfile| b.quests.wait_until.get(quest::OFFLINE).is_none_or(|t| now_unix >= *t);
        let desired_keys: HashSet<String> = self
            .snapshot
            .bots
            .iter()
            .take(desired_online)
            .filter(is_ready)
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
            .filter(is_ready)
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
        let tick = world.frames.load(std::sync::atomic::Ordering::Relaxed);
        let reason = match (self.config.enabled, self.load_limit) {
            (false, _) => Reason::Gm,
            (true, Some(_)) => Reason::Overload,
            (true, None) => Reason::Schedule,
        };
        for bot in self.snapshot.bots.iter().filter(|b| to_remove.contains(&account_of(b))) {
            let reason = if is_ready(&bot) { reason } else { Reason::StuckAgain };
            self.seen.remove(&bot.bot_id);
            self.life.forget(bot.bot_id);
            self.events.push(event_of(bot, tick, EventKind::Offline, Some(reason), String::new()));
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
            let arch = self.config.archetypes.iter().find(|a| a.id == profile.archetype);
            let role = build_role(world, &profile, arch);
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
            "ok simbot enabled={} online={} target={} active={} bg={} parked={} db_bots={} daily_out={} cap={} log_dropped={} tick_ms={:.2}",
            self.config.enabled,
            self.spawned_accounts.len(),
            self.config.target_online,
            self.last_lod.active,
            self.last_lod.background,
            self.last_lod.parked,
            self.snapshot.bots.len(),
            self.snapshot.global_daily_silver_out,
            self.config.economy.daily_global_silver_outflow_cap,
            self.events.dropped(),
            self.load_ms
        )
    }

    /// With too much work, send some bots offline. Results are never made up to save time.
    fn watch_load(&mut self, spent: std::time::Duration, now: u64) {
        let ms = spent.as_secs_f64() * 1000.0;
        #[cfg(test)]
        {
            self.last_tick_ms = ms;
        }
        self.load_ms += (ms - self.load_ms) / 90.0;
        let max = self.config.overload_ms;
        if max <= 0.0 || now % 180 != 0 {
            return;
        }
        let online = self.spawned_accounts.len();
        if self.load_ms > max {
            self.load_limit = Some((online * 9 / 10).max(self.config.online_min));
        } else if self.load_ms < max / 2.0 {
            self.load_limit = self.load_limit.map(|n| n + n / 20 + 1).filter(|n| *n < self.config.target_online);
        }
    }

    /// Compare each online bot with its last look, and log the news.
    fn observe(&mut self, world: &World, now: u64) {
        let accounts = world.accounts.lock().expect("accounts");
        for bot in &mut self.snapshot.bots {
            let Some(role) = accounts.get(&account_of(bot)).and_then(|a| a.role.as_ref()) else { continue };
            bot.level = role.stats.level.max(1) as u16;
            (bot.world, bot.x, bot.y) = (role.world, role.x, role.y);
            for (kind, detail) in self.seen.entry(bot.bot_id).or_default().look(role) {
                let news = News { level: bot.level, cash: role.stats.cash, what: detail.clone(), reason: None };
                self.events.push(event_of(bot, now, kind, None, detail));
                self.chatter.push(bot.bot_id, kind, news, now);
            }
        }
    }

    /// Log the news about quests. Some of it goes to the world channel.
    fn tell_quests(&mut self, now: u64) {
        for event in std::mem::take(&mut self.life.quests.news) {
            let cash = self.snapshot.bots.iter().find(|b| b.bot_id == event.bot).map_or(0, |b| b.cash);
            let what = event.quest.as_deref().map_or("luyện cấp", quest::title).to_string();
            let news = News { level: event.level, cash, what, reason: event.reason };
            self.chatter.push(event.bot, event.event, news, now);
            self.events.push(event);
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
        let desired_online = self.load_limit.map_or(desired_online, |limit| desired_online.min(limit));
        self.reconcile_online(world, desired_online);

        let real_worlds = adapter::collect_real_player_worlds(world);
        self.life.prepare(world, &self.config.train_maps);
        let bands = self.life.travel.bands().to_vec();
        let mut counts = LodCounts::default();
        let mut bot_cmds: Vec<PlannedCommand> = Vec::new();
        {
            let mut accounts = world.accounts.lock().expect("accounts");
            let npcs = world.npcs.lock().expect("npcs");
            let ground = world.ground_items.lock().expect("ground_items");
            let teams = accounts.iter().filter_map(|(k, a)| Some((k.clone(), a.role.as_ref()?.team_id))).filter(|t| t.1 != 0).collect();
            let scene = Scene { world, now, cfg: &self.config, bands: &bands, teams: &teams, npcs: &npcs, ground: &ground };
            self.life.start_tick(&scene);
            self.life.quests.start_tick(self.snapshot.bots.iter().filter(|b| b.quests.active.is_some()).count());
            for (rank, bot) in self.snapshot.bots.iter_mut().enumerate() {
                let tier = classify_lod(bot.world, rank, desired_online, &real_worlds);
                counts.record(tier);
                // A player on the map sees each step. Without one, the bot decides less often.
                let pace = match tier {
                    LodTier::Parked => continue,
                    LodTier::Active => self.config.active_decision_ticks,
                    LodTier::Background => self.config.background_decision_ticks,
                };
                if (now + u64::from(bot.bot_id)) % pace != 0 {
                    continue;
                }
                let key = account_of(bot);
                let Some(role) = accounts.get_mut(&key).and_then(|a| a.role.as_mut()).filter(|r| r.is_simbot) else {
                    continue;
                };
                let lines = client::read_pending(role, &world.player_tables);
                self.life.heard(bot.bot_id, &lines);
                let mut me = Me { rank, key: &key, bot, role, pace };
                if let Act::Cmd(cmd) = self.life.decide(&scene, &mut me) {
                    bot_cmds.push(PlannedCommand { rank, key, cmd });
                }
            }
        }
        self.last_lod = counts;
        self.tell_quests(now);
        if let Some((id, line)) = self.chatter.next(&self.config.chat_events, now) {
            let who = self.snapshot.bots.iter().enumerate().find(|(_, b)| b.bot_id == id);
            if let Some((rank, key)) = who.map(|(rank, b)| (rank, account_of(b))).filter(|w| self.spawned_accounts.contains(&w.1)) {
                bot_cmds.push(PlannedCommand { rank, key, cmd: format!("say all {line}") });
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
                #[cfg(test)]
                {
                    let mut line = cmd.split_whitespace().next().unwrap_or("").to_string();
                    if let Some(failure) = reply.failure() {
                        line += &format!(": {}", failure.split_whitespace().next().unwrap_or(""));
                    }
                    *self.tally.entry(line).or_default() += 1;
                    if ["buy ", "sell ", "repair "].iter().any(|v| cmd.starts_with(v)) {
                        self.trades.push((cmd.clone(), role.stats.cash - profile.cash));
                    }
                    // `JX_TRACE=<bot id>`: print each command of one bot.
                    if std::env::var("JX_TRACE").is_ok_and(|id| id == profile.bot_id.to_string()) {
                        let r = &role.stats;
                        println!("trace {now} {cmd} -> {:?} life {}/{} mana {} at {} {} {}", reply.failure(), r.life, r.life_max, r.mana, role.world, role.x, role.y);
                    }
                }
                if let Some(failure) = reply.failure() {
                    self.life.refused(profile.bot_id, cmd, failure, now);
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

        self.observe(world, now);
        self.autosave(world, now);
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A log line about `bot`, at the place where it is now.
fn event_of(bot: &BotProfile, tick: u64, event: EventKind, reason: Option<Reason>, detail: String) -> Event {
    let quest = bot.quests.active.as_ref();
    Event {
        ts: unix_now(),
        tick,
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
    let start = std::time::Instant::now();
    let cmds = match world.simbot.lock().expect("simbot").as_mut() {
        Some(host) => host.plan_tick(world, now),
        None => return,
    };
    let done: Vec<(PlannedCommand, Reply)> = cmds
        .into_iter()
        .map(|c| {
            let reply = BotClient::new(world, &c.key).act(&c.cmd);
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
        host.watch_load(start.elapsed(), now);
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

/// `simbot quest ...`: show, start and stop quests. A started quest skips the rules of the config
/// and the waiting time, never those of the script.
fn quest_command(host: &mut SimbotHost, words: &[&str]) -> String {
    const USAGE: &str = "fail usage: simbot quest status | log <bot> | <bot> <quest> | <bot> stop";
    let now = unix_now();
    let find = |bots: &[BotProfile], name: &str| {
        bots.iter().position(|b| b.name.eq_ignore_ascii_case(name) || b.bot_id.to_string() == name)
    };
    match *words {
        [] | ["status"] => {
            let mut out = String::new();
            let mut active = 0;
            for bot in &host.snapshot.bots {
                if let Some(q) = &bot.quests.active {
                    active += 1;
                    let minutes = now.saturating_sub(q.started_unix) / 60;
                    out += &format!("\nmsg {} {} bước {} {minutes} phút", bot.name, q.id, q.step);
                }
            }
            let waiting = host.snapshot.bots.iter().filter(|b| b.quests.wait_until.values().any(|t| *t > now)).count();
            let done: u32 = host.snapshot.bots.iter().flat_map(|b| b.quests.today.values()).sum();
            format!("ok simbot quest active={active} max={} waiting={waiting} today={done}{out}", host.config.quests.max_concurrent)
        }
        ["log", name] => {
            let Some(i) = find(&host.snapshot.bots, name) else { return format!("fail bot_not_found {name}") };
            let bot = &host.snapshot.bots[i];
            let lines: Vec<_> = host.events.recent(bot.bot_id).filter_map(|e| serde_json::to_string(e).ok()).map(|l| format!("\nmsg {l}")).collect();
            format!("ok simbot quest log {} lines={}{}", bot.name, lines.len(), lines.concat())
        }
        [name, action] => {
            let Some(i) = find(&host.snapshot.bots, name) else { return format!("fail bot_not_found {name}") };
            let bot = &mut host.snapshot.bots[i];
            if !host.spawned_accounts.contains(&account_of(bot)) {
                return format!("fail bot_offline {}", bot.name);
            }
            if action == "stop" {
                let Some(quest) = bot.quests.active.as_ref().map(|q| q.id.clone()) else { return format!("fail no_quest {}", bot.name) };
                let event = Event { reason: Some(Reason::Gm), ..event_of(bot, 0, EventKind::QuestCancel, None, String::new()) };
                host.events.push(event);
                host.life.force_quest(bot, None);
                bot.quests.wait_until.insert(quest.clone(), now + host.config.quests.wait_hours * 3600);
                host.dirty = true;
                return format!("ok simbot quest stop {} {quest}", bot.name);
            }
            if !host.life.quests.exists(action) {
                return format!("fail unknown_quest {action}");
            }
            host.life.force_quest(bot, Some(action));
            host.dirty = true;
            format!("ok simbot quest start {} {action}", bot.name)
        }
        _ => USAGE.to_string(),
    }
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
            let lod = if host.spawned_accounts.contains(&key) { "Online" } else { "Parked" };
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
        "quest" => quest_command(host, &parts.collect::<Vec<_>>()),
        "reset-db" => {
            host.despawn_all(world);
            host.snapshot = BotSnapshot::default();
            host.life = Life::default();
            host.dirty = true;
            if host.config.enabled {
                host.reconcile_online(world, host.config.target_online);
            }
            let _ = host.flush();
            format!("ok simbot reset-db {}", host.status_line())
        }
        "help" => {
            "ok simbot cmds: status reload count <N> on off say [ctx] gather [N] scatter where inspect <name> ledger scam-test <player> reset-db quest [status | log <bot> | <bot> <quest> | <bot> stop] help".to_string()
        }
        other => format!("fail unknown_simbot_cmd {other}"),
    }
}

#[cfg(test)]
mod tests {
    mod motion;
    mod quests;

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
                build_role(&world, &BotProfile::new(999, "RealPlayer".into(), "d".into(), "wudang".into()), None);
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

    /// One game tick, as if 1/18 second passed since the last one.
    fn play(world: &World, fx: &mut crate::listen::NpcFx) {
        for role in world.accounts.lock().unwrap().values_mut().filter_map(|a| a.role.as_mut()) {
            role.last_move_at = None;
        }
        world.simbot.lock().unwrap().as_mut().unwrap().life.walker.settle();
        crate::listen::game_tick(world, fx);
    }

    /// A world with real maps and `count` bots, which stand at the training places
    /// `(min level, max level, map, x, y)`.
    fn training_world(tag: &str, count: usize, bands: &[(u16, u16, i32, i32, i32)], maps: &[i32]) -> (World, PathBuf) {
        let dir = temp_dir(tag);
        fs::create_dir_all(&dir).unwrap();
        let mut train_maps: Vec<jx_simbot::TrainMapBand> = Vec::new();
        for &(min_level, max_level, world, x, y) in bands {
            let band = jx_simbot::TrainMapBand { min_level, max_level, world, x, y };
            if !train_maps.contains(&band) {
                train_maps.push(band);
            }
        }
        let cfg = SimbotConfig {
            enabled: true,
            data_dir: dir.clone(),
            online_min: 1,
            online_max: count,
            target_online: count,
            circadian_waves: false,
            overload_ms: 0.0,
            train_maps,
            stalls: jx_simbot::StallsConfig { enabled: false, ..Default::default() },
            quests: jx_simbot::QuestsConfig { enabled: false, ..Default::default() },
            ..Default::default()
        };
        let path = dir.join("config.json");
        fs::write(&path, serde_json::to_string(&cfg).unwrap()).unwrap();
        let mut host = SimbotHost::from_config_path(path);
        let factions = ["tianwang", "tangmen", "emei", "gaibang", "wudang", "shaolin", "wudu", "cuiyan", "tianren", "kunlun"];
        for i in 0..count {
            let (min, max, world, x, y) = bands[i % bands.len()];
            let mut bot = BotProfile::new(i as u32 + 1, format!("Bot{i}"), "none".into(), factions[i % 10].into());
            bot.level = min + (i / bands.len()) as u16 % (max - min + 1).min(10);
            (bot.world, bot.x, bot.y, bot.cash) = (world, x * 32, y * 32, 10_000);
            host.snapshot.bots.push(bot);
        }
        let world = crate::listen::new_real_test_world(host, maps);
        for (i, bot) in world.simbot.lock().unwrap().as_mut().unwrap().snapshot.bots.iter_mut().enumerate() {
            (bot.x, bot.y) = free_place(&world, bot.world, (bot.x, bot.y), i + 1);
        }
        (world, dir)
    }

    /// No player is on the map. The bot fights real monsters, and has EXP only from them.
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_bot_without_an_audience_trains_for_real() {
        let (world, dir) = training_world("alone", 1, &[(20, 49, 78, 1580, 3240)], &[78]);
        let stats = |world: &World| {
            let accounts = world.accounts.lock().unwrap();
            let s = &accounts["simbot:1"].role.as_ref().unwrap().stats;
            (s.level, s.exp, s.cash)
        };
        let monsters = std::mem::take(&mut *world.npcs.lock().unwrap());
        let mut fx = crate::listen::NpcFx::default();
        play(&world, &mut fx);
        let start = stats(&world);
        for _ in 0..18 * 60 {
            play(&world, &mut fx);
        }
        assert_eq!(stats(&world), start, "nothing to fight, nothing to earn");

        *world.npcs.lock().unwrap() = monsters;
        let mut dead = HashSet::new();
        let mut seconds = 0;
        while dead.len() < 3 {
            for _ in 0..18 {
                play(&world, &mut fx);
            }
            let npcs = world.npcs.lock().unwrap();
            dead.extend(npcs.iter().filter(|n| n.kind == 0 && n.state.is_dead()).map(|n| n.id));
            seconds += 1;
            assert!(seconds < 600, "only {} dead monsters, bot {:?}", dead.len(), stats(&world));
        }
        println!("3 monsters in {seconds} s: {start:?} -> {:?}", stats(&world));
        println!("{:?}", world.simbot.lock().unwrap().as_ref().unwrap().tally);
        assert!((stats(&world).0, stats(&world).1) > (start.0, start.1));
        let _ = fs::remove_dir_all(&dir);
    }

    /// 300 bots train for real: 50 on the map of a player, 250 on other maps. The limits are for
    /// opt-level 2, so a debug build only prints its numbers (`JX_PERF=1` checks them).
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn perf_300_bots_train_for_real() {
        let (low, mid, high) = ((20, 29, 78, 1580, 3240), (50, 59, 37, 1700, 3100), (90, 99, 224, 1622, 3118));
        // Every sixth bot is on map 37, where the player is.
        let bands = [low, high, low, high, low, mid];
        let (world, dir) = training_world("perf300", 300, &bands, &[53, 78, 37, 224]);
        tick(&world, 0);
        {
            let place = {
                let accounts = world.accounts.lock().unwrap();
                let r = accounts["simbot:6"].role.as_ref().unwrap();
                (r.world, r.x, r.y)
            };
            let mut role = build_role(&world, &BotProfile::new(9999, "RealPlayer".into(), "d".into(), "wudang".into()), None);
            (role.world, role.x, role.y) = place;
            let mut accounts = world.accounts.lock().unwrap();
            role.is_simbot = false;
            role.stats.set_fight_state(0);
            accounts.insert("real_acc".into(), Account { password: "x".into(), role: Some(role), active_session: Some(1) });
        }
        let check = std::env::var_os("JX_PERF").is_some();
        let seconds = if check { 60 } else { 3 };
        let mut fx = crate::listen::NpcFx::default();
        for _ in 0..18 * 5 {
            play(&world, &mut fx);
        }
        let mut times: Vec<f64> = Vec::new();
        for _ in 0..18 * seconds {
            play(&world, &mut fx);
            times.push(world.simbot.lock().unwrap().as_ref().unwrap().last_tick_ms);
        }
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        times.sort_by(f64::total_cmp);
        let p99 = times[times.len() * 99 / 100];
        let guard = world.simbot.lock().unwrap();
        let host = guard.as_ref().unwrap();
        let earned = host.snapshot.bots.iter().filter(|b| b.exp > 0).count();
        println!(
            "simbot perf: {seconds} s mean={mean:.3} ms p99={p99:.3} ms max={:.3} ms {:?} with_exp={earned}",
            times[times.len() - 1],
            host.last_lod
        );
        println!("simbot perf: {:?}", host.tally);
        println!("simbot perf: {}", host.life.describe());
        assert_eq!(host.last_lod.active + host.last_lod.background, 300);
        assert!(host.last_lod.active >= 40, "{:?}", host.last_lod);
        if check {
            assert!(mean < 5.0 && p99 < 20.0, "mean {mean:.3} ms, p99 {p99:.3} ms");
        }
        drop(guard);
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
                None,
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
            assert_eq!((r.stats.attr_points, r.stats.skill_points), (0, 0));
            assert!(r.stats.life_max > 500 && r.stats.skills.iter().any(|k| k.level > 5), "{}", r.stats.life_max);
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

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn new_bots_are_spread_over_levels_and_maps_with_their_own_gear() {
        let bands = [(1, 19, 53, 1600, 3200), (20, 49, 78, 1580, 3240), (50, 79, 37, 1700, 3100), (80, 150, 224, 1622, 3118)];
        let (world, dir) = training_world("spread", 1, &bands, &[53, 78, 37, 224]);
        {
            let mut guard = world.simbot.lock().unwrap();
            let host = guard.as_mut().unwrap();
            host.snapshot.bots.clear();
            (host.config.online_max, host.config.target_online) = (100, 100);
        }
        tick(&world, 1);
        let accounts = world.accounts.lock().unwrap();
        let mut on_map: HashMap<i32, usize> = HashMap::new();
        let mut looks = HashSet::new();
        for role in accounts.values().filter_map(|a| a.role.as_ref()) {
            let s = &role.stats;
            let band = bands.iter().find(|b| b.2 == role.world).expect("a map of the config");
            assert!((i32::from(band.0)..=i32::from(band.1)).contains(&s.level) && s.level <= 95, "{} on {}", s.level, role.world);
            *on_map.entry(role.world).or_default() += 1;
            assert_eq!((s.attr_points, s.is_dead()), (0, false));
            // The points of the first levels wait for the first skills.
            if s.level >= 15 {
                assert!(s.skills.iter().any(|k| k.level > 1), "{} {}", s.faction, s.level);
                let worn: Vec<_> = s.equipped.iter().flatten().collect();
                assert!(worn.len() >= 7, "{} level {} wears {}", s.faction, s.level, worn.len());
                assert!(worn.iter().all(|i| i.quality <= 1 && i.req_level <= s.level));
                looks.insert((worn[0].particular, worn[1].particular, s.level));
            }
        }
        println!("bots on maps: {on_map:?}, {} looks", looks.len());
        assert!(on_map.len() == 4 && on_map.values().all(|n| *n == 25), "{on_map:?}");
        assert!(looks.len() > 30);
        drop(accounts);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn every_training_map_of_the_example_config_works() {
        let example = include_str!("../../../../data/simbot/config.example.json");
        let config: SimbotConfig = serde_json::from_str(example).unwrap();
        let maps: Vec<i32> = config.train_maps.iter().map(|b| b.world).collect();
        let (world, dir) = training_world("example", 1, &[(1, 9, 53, 1600, 3200)], &maps);
        {
            let mut guard = world.simbot.lock().unwrap();
            let host = guard.as_mut().unwrap();
            host.life.travel.prepare(&world, &config.train_maps);
            assert_eq!(host.life.travel.bands(), config.train_maps);
        }
        let npcs = world.npcs.lock().unwrap();
        for band in &config.train_maps {
            let (low, high) = (i32::from(band.min_level) - 10, i32::from(band.max_level) + 10);
            let fit = npcs.iter().filter(|n| n.world == band.world && n.kind == 0 && (low..=high).contains(&i32::from(n.level)));
            assert!(fit.count() >= 50, "map {} has few monsters for level {}", band.world, band.min_level);
        }
        drop(npcs);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Bots leave the monsters that fight other people (#629).
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_bot_alone_leaves_the_monster_of_another_player() {
        let (world, dir) = training_world("ks", 1, &[(20, 49, 78, 1580, 3240)], &[78]);
        tick(&world, 0);
        let mut fx = crate::listen::NpcFx::default();
        // Three equal monsters at 100, 150 and 200 units, and the choice of the bot between them.
        let setup = |owner: &str, team: u32, pk: u8, allow: bool| -> Option<u32> {
            let mut other = build_role(&world, &BotProfile::new(9999, "RealPlayer".into(), "d".into(), "wudang".into()), None);
            (other.is_simbot, other.team_id, other.world) = (false, 7, 78);
            let at = {
                let mut accounts = world.accounts.lock().unwrap();
                accounts.insert("real_acc".into(), Account { password: "x".into(), role: Some(other), active_session: Some(1) });
                let r = accounts.get_mut("simbot:1").unwrap().role.as_mut().unwrap();
                (r.team_id, r.stats.pk_mode) = (team, pk);
                (r.x, r.y)
            };
            {
                let mut npcs = world.npcs.lock().unwrap();
                let model = npcs.iter().find(|n| n.kind == 0 && n.world == 78).unwrap().clone();
                npcs.retain(|n| n.kind != 0);
                for (id, dx) in [(501, 100), (502, 150), (503, 200)] {
                    let mut n = model.clone();
                    (n.id, n.x, n.y, n.world, n.aggro, n.elite, n.level) = (id, at.0 + dx, at.1, 78, None, 0, 20);
                    if id == 501 {
                        n.aggro = (!owner.is_empty()).then(|| owner.to_string());
                    }
                    npcs.push(n);
                }
            }
            let mut guard = world.simbot.lock().unwrap();
            let host = guard.as_mut().unwrap();
            host.config.allow_ks_in_pk = allow;
            host.life = Life::default();
            drop(guard);
            let now = world.frames.fetch_add(2, std::sync::atomic::Ordering::Relaxed) + 2;
            tick(&world, now - now % 2 + 1);
            let guard = world.simbot.lock().unwrap();
            guard.as_ref().unwrap().life.prey_of(1)
        };
        assert_eq!(setup("", 0, 0, false), Some(501), "free: the nearest one");
        assert_eq!(setup("simbot:1", 0, 0, false), Some(501), "its own monster");
        assert_eq!(setup("real_acc", 0, 0, false), Some(502), "the next one");
        assert_eq!(setup("real_acc", 8, 0, false), Some(502), "another team");
        assert_eq!(setup("real_acc", 7, 0, false), Some(501), "the same team");
        assert_eq!(setup("real_acc", 0, 1, false), Some(502));
        assert_eq!(setup("real_acc", 0, 0, true), Some(502), "only in a PK mode");
        assert_eq!(setup("real_acc", 0, 1, true), Some(501));
        play(&world, &mut fx);
        let _ = fs::remove_dir_all(&dir);
    }

    fn with_bot<T>(world: &World, id: u32, f: impl FnOnce(&mut crate::listen::Role) -> T) -> T {
        let mut accounts = world.accounts.lock().unwrap();
        f(accounts.get_mut(&format!("simbot:{id}")).unwrap().role.as_mut().unwrap())
    }

    /// Play until `done`, at most `seconds` of game time. The result is the time.
    fn play_until(world: &World, seconds: u64, mut done: impl FnMut() -> bool) -> Option<u64> {
        let mut fx = crate::listen::NpcFx::default();
        (0..seconds * 18).find(|_| {
            play(world, &mut fx);
            done()
        })
    }

    fn is_medicine(i: &crate::item::ItemInstance) -> bool {
        i.genre == crate::item::ITEM_GENRE_MEDICINE
    }

    /// Goods bought and items sold at the counter, with the price that the server took and gave.
    fn trades(world: &World) -> Vec<(String, i32)> {
        world.simbot.lock().unwrap().as_ref().unwrap().trades.clone()
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_bot_without_medicine_walks_to_the_shop_and_pays_the_price() {
        let (world, dir) = training_world("medicine", 1, &[(20, 49, 78, 1580, 3240)], &[78]);
        tick(&world, 0);
        with_bot(&world, 1, |r| r.stats.bag.retain(|i| !is_medicine(i)));
        let cash = with_bot(&world, 1, |r| r.stats.cash);
        let have = |world: &World| with_bot(world, 1, |r| shop::stock(r, 0));
        let time = play_until(&world, 300, || have(&world) >= 40 && with_bot(&world, 1, |r| r.open_shop_at.is_none()));
        assert!(time.is_some(), "medicine {}", have(&world));
        let deals = trades(&world);
        println!("bought after {} s: {deals:?}", time.unwrap() / 18);
        // The price list of the server.
        let mut spent = 0;
        for (cmd, change) in &deals {
            let words: Vec<&str> = cmd.split_whitespace().collect();
            if words[0] == "buy" {
                let good: usize = words[1].strip_prefix("good_").unwrap().parse().unwrap();
                let spec = world.item_catalog.good_spec(good).unwrap();
                let base = world.item_catalog.potion(spec.detail as u8, spec.level).unwrap().price;
                let price = crate::item::ItemCatalog::resolve_good_price(spec, base) * words[2].parse::<i32>().unwrap();
                assert_eq!(*change, -price, "{cmd}");
            }
            spent -= change;
        }
        assert!(spent > 0);
        assert_eq!(with_bot(&world, 1, |r| r.stats.cash), cash - spent);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_bot_with_a_full_bag_sells_and_keeps_what_it_needs() {
        let (world, dir) = training_world("fullbag", 1, &[(20, 49, 78, 1580, 3240)], &[78]);
        tick(&world, 0);
        let mut keep: Vec<u32> = Vec::new();
        let mut price = 0;
        with_bot(&world, 1, |r| {
            r.stats.bag.push(bot_card::make_bot_card(&world));
            let uid = || world.next_uid.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let quest = (0..2000).find_map(|p| world.item_catalog.make_lua_item(crate::item::ITEM_GENRE_QUEST, p, 0, 1, 0, uid()));
            r.stats.add_to_bag(quest.expect("a quest item")).ok().unwrap();
            keep.extend(r.stats.bag.iter().filter(|i| !is_medicine(i)).map(|i| i.uid));
            keep.extend(r.stats.equipped.iter().flatten().map(|i| i.uid));
            // White rings are worse than what the bot wears.
            while shop::free_cells(r) > 50 {
                let ring = world.item_catalog.make_lua_item(0, 3, 0, 1, 0, uid()).unwrap();
                price += ring.sell_price();
                assert!(r.stats.add_to_bag(ring).is_ok());
            }
        });
        let junk = |world: &World| with_bot(world, 1, |r| r.stats.bag.iter().filter(|i| shop::is_junk(i)).count());
        let before = junk(&world);
        let time = play_until(&world, 400, || junk(&world) == 0);
        println!("sold {before} rings after {:?} ticks", time);
        assert!(time.is_some(), "{} left", junk(&world));
        let gain: i32 = trades(&world).iter().filter(|(c, _)| c.starts_with("sell")).map(|t| t.1).sum();
        assert_eq!(gain, price);
        with_bot(&world, 1, |r| {
            for uid in &keep {
                assert!(r.stats.bag.iter().chain(r.stats.equipped.iter().flatten()).any(|i| i.uid == *uid), "item {uid} is gone");
            }
        });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_dead_bot_goes_to_town_buys_medicine_and_comes_back() {
        // Training on map 224, far from each town.
        let (world, dir) = training_world("death", 1, &[(80, 89, 224, 1622, 3118)], &[224, 53, 78, 1, 11, 37]);
        tick(&world, 0);
        let mut fx = crate::listen::NpcFx::default();
        with_bot(&world, 1, |r| {
            r.stats.bag.retain(|i| !is_medicine(i));
            r.stats.life = 0;
            assert!(r.stats.is_dead());
        });
        let cash = with_bot(&world, 1, |r| r.stats.cash);
        let sent = |world: &World| world.simbot.lock().unwrap().as_ref().unwrap().tally.clone();
        // It may talk.
        let quiet = |world: &World| sent(world).into_iter().filter(|(cmd, _)| cmd != "say").collect::<Vec<_>>();
        let before = quiet(&world);
        for _ in 0..18 * 7 {
            play(&world, &mut fx);
        }
        assert_eq!(quiet(&world), before, "a dead bot sends nothing");
        let alive = play_until(&world, 10, || with_bot(&world, 1, |r| !r.stats.is_dead()));
        assert!(alive.is_some());
        assert_ne!(with_bot(&world, 1, |r| r.world), 224);
        let back = play_until(&world, 900, || with_bot(&world, 1, |r| r.world == 224 && shop::stock(r, 0) >= 40));
        println!("back after {back:?} ticks, {:?}", sent(&world));
        assert!(back.is_some(), "{:?}", with_bot(&world, 1, |r| (r.world, r.x, r.y, shop::stock(r, 0))));
        let spent: i32 = trades(&world).iter().map(|t| t.1).sum();
        assert!(spent < 0);
        with_bot(&world, 1, |r| {
            assert!(r.stats.cash >= cash + spent);
            assert_eq!(r.stats.bag.iter().filter(|i| bot_card::is_bot_bound_instance(i)).count(), 2, "both talismans");
        });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn low_life_without_medicine_uses_the_town_talisman() {
        let (world, dir) = training_world("portal", 1, &[(80, 89, 224, 1622, 3118)], &[224, 53, 78, 1, 11, 37]);
        tick(&world, 0);
        with_bot(&world, 1, |r| {
            r.stats.bag.retain(|i| !is_medicine(i));
            r.stats.life = r.stats.life_max / 3;
            r.stats.set_fight_state(1);
        });
        let home = play_until(&world, 10, || with_bot(&world, 1, |r| r.world != 224));
        assert!(home.is_some());
        let back = play_until(&world, 900, || with_bot(&world, 1, |r| r.world == 224 && shop::stock(r, 0) >= 20));
        assert!(back.is_some(), "{:?}", with_bot(&world, 1, |r| (r.world, r.stats.life, shop::stock(r, 0))));
        with_bot(&world, 1, |r| {
            assert_eq!(r.stats.bag.iter().filter(|i| bot_card::is_bot_bound_instance(i)).count(), 2, "both talismans");
        });
        let _ = fs::remove_dir_all(&dir);
    }

    /// A bot is a player: only commands change its character. Creation and GM commands are apart.
    #[test]
    fn the_code_of_the_bots_does_not_change_a_character() {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/simbot");
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            if name == "birth.rs" || path.is_dir() {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            let mut code = text.split("#[cfg(test)]\nmod tests").next().unwrap().to_string();
            if name == "mod.rs" {
                let gm = code.find("pub fn handle_gm_command_from").unwrap();
                code.truncate(gm);
            }
            for (n, line) in code.lines().enumerate() {
                let line = line.trim();
                let changes = ["cash", "exp", "tasks", "world", "x", "y"].iter().any(|field| {
                    let owners = ["role.", "stats.", "r.", "s."];
                    owners.iter().any(|o| {
                        [" = ", " += ", " -= ", ".insert(", ".remove("].iter().any(|op| line.contains(&format!("{o}{field}{op}")))
                    })
                });
                // Profiles have a copy for the status.
                let copy = line.starts_with("profile.");
                assert!(!changes || copy, "{name}:{}: {line}", n + 1);
            }
        }
    }
}
