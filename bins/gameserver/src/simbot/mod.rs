//! Thin gameserver adapter hosting the `jx-simbot` addon (M1b).
//!
//! Keeps bot roles strictly isolated from `goddess` and `bishop` via
//! `Role.is_simbot == true` and the `simbot:` account prefix.

pub mod adapter;
pub mod bot_card;
pub mod social;
pub mod stall;
pub mod trade_ai;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jx_simbot::{
    circadian_target, classify_lod, plan_active_tick, plan_background_tick, should_run_active_slot,
    should_run_background_tick, utc_day_index, ActivityKind, BotProfile, BotRuntime, BotSnapshot,
    ChatContext, ChatVars, FileSimbotStore, LodCounts, LodTier, SimbotConfig, SimbotStore,
    TemplateChatEngine,
};

use crate::listen::{Account, Role, World};
use crate::player::{CharacterStats, MoveState};

pub const BOT_ACCOUNT_PREFIX: &str = "simbot:";

/// Runtime host stored inside `World::simbot`.
pub struct SimbotHost {
    config_path: PathBuf,
    pub config: SimbotConfig,
    store: FileSimbotStore,
    pub snapshot: BotSnapshot,
    pub spawned_accounts: HashSet<String>,
    pub runtimes: HashMap<u32, BotRuntime>,
    pub last_lod: LodCounts,
    last_save_tick: u64,
    dirty: bool,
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

/// Match client `npcres::dir8_from_screen(vx, vy_screen)` exactly (where `vy_screen = dy / 2.0`).
fn dir8_from_delta(dx: f64, dy: f64) -> u8 {
    let angle = (-dx).atan2(dy * 0.5).rem_euclid(std::f64::consts::TAU);
    (((angle / std::f64::consts::TAU) * 8.0).round() as u8) % 8
}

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
        let store = FileSimbotStore::new(config.data_dir.clone());
        let snapshot = if config.enabled {
            store.load_snapshot().unwrap_or_else(|err| {
                eprintln!("simbot: failed to load bots.json: {err}");
                BotSnapshot::default()
            })
        } else {
            BotSnapshot::default()
        };
        if config.enabled {
            println!(
                "simbot: enabled (target_online={}, loaded_bots={}, dir={})",
                config.target_online,
                snapshot.bots.len(),
                config.data_dir.display()
            );
        }
        Self {
            config_path,
            config,
            store,
            snapshot,
            spawned_accounts: HashSet::new(),
            runtimes: HashMap::new(),
            last_lod: LodCounts::default(),
            last_save_tick: 0,
            dirty: false,
        }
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

    fn build_role(world: &World, profile: &BotProfile) -> Role {
        let mut stats = CharacterStats::new_wood(&world.player_tables);
        stats.series = ((profile.bot_id as usize) % 5) as u8;
        stats.sex = ((profile.bot_id as usize) % 2) as i32;
        stats.level = profile.level.max(1) as i32;
        stats.exp = profile.exp.min(i32::MAX as u64) as i32;
        stats.cash = profile.cash;
        stats.faction = profile.faction.clone();
        stats.move_state = MoveState::Stand;
        stats.recalc_equip_bonuses(&world.player_tables);
        // Equip non-sellable Tho Dia Phu & Than Hanh Phu so bots can warp to players.
        stats.bag.extend(bot_card::make_bot_talismans(world));

        // Migrate legacy tile-coord default `(1600, 3200)` to scene pixels around town spawn.
        let use_spread = (profile.x == 0 && profile.y == 0)
            || (profile.world == world.spawn_world && profile.x == 1600 && profile.y == 3200);
        let (rx, ry) = if use_spread {
            spread_spawn_pos(world.spawn_x, world.spawn_y, profile.bot_id.saturating_sub(1) as usize)
        } else {
            (profile.x, profile.y)
        };

        Role {
            name: profile.name.clone(),
            world: if profile.world != 0 {
                profile.world
            } else {
                world.spawn_world
            },
            x: rx,
            y: ry,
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
            last_attack_at: None,
            last_chat_tick: None,
            pk_switch_at: None,
            revenge: None,
            dir: 0,
            last_pushed_sflags: 0,
            team_id: 0,
            is_simbot: true,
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
            let key = format!("{BOT_ACCOUNT_PREFIX}{}", profile.bot_id);
            if accounts.contains_key(&key) {
                continue;
            }
            let role = Self::build_role(world, &profile);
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

    /// Persist `snapshot` to the separate `data/simbot/bots.json` store.
    pub fn flush(&mut self) -> Result<(), String> {
        self.store
            .save_snapshot(&self.snapshot)
            .map_err(|e| e.to_string())?;
        self.dirty = false;
        Ok(())
    }

    pub fn status_line(&self) -> String {
        format!(
            "ok simbot enabled={} online={} target={} active={} bg={} parked={} db_bots={} daily_out={} cap={}",
            self.config.enabled,
            self.spawned_accounts.len(),
            self.config.target_online,
            self.last_lod.active,
            self.last_lod.background,
            self.last_lod.parked,
            self.snapshot.bots.len(),
            self.snapshot.global_daily_silver_out,
            self.config.economy.daily_global_silver_outflow_cap
        )
    }

    pub fn tick_inner(&mut self, world: &World, now: u64) {
        if !self.config.enabled {
            if !self.spawned_accounts.is_empty() {
                self.despawn_all(world);
            }
            self.last_lod = LodCounts::default();
            return;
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
        let bands = &self.config.train_maps;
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
                        bands,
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
                    let action = plan_background_tick(bot.level, bot.world, bot.state, bands);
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

        // Active bots visibly hunt nearest living monsters (move + pcast + real EXP% on kill),
        // falling back to gentle town roaming if no monster is within range.
        let mut live_pushes = Vec::new();
        {
            let mut accounts = world.accounts.lock().expect("accounts");
            let mut npcs = world.npcs.lock().expect("npcs");
            let exp_pct = ((exp_mult - 1.0) * 100.0).round() as i32;
            for (rank, bot) in self.snapshot.bots.iter_mut().enumerate() {
                if rank >= desired_online || !real_worlds.contains(&bot.world) {
                    continue;
                }
                if (now + bot.bot_id as u64) % 2 != 0 {
                    continue;
                }
                let key = format!("{BOT_ACCOUNT_PREFIX}{}", bot.bot_id);
                let Some(role) = accounts.get_mut(&key).and_then(|a| a.role.as_mut()) else {
                    continue;
                };
                if !role.is_simbot || matches!(bot.state, ActivityKind::Trading) {
                    continue;
                }
                // Keep 1/3 of bots sitting neatly as Ba Lang Huyen stall vendors (non-overlapping).
                if rank % 3 == 0 && role.world == world.spawn_world {
                    if bot.state != ActivityKind::Stall {
                        bot.state = ActivityKind::Stall;
                        let (sx, sy) = spread_spawn_pos(world.spawn_x, world.spawn_y, rank);
                        role.x = sx;
                        role.y = sy;
                        role.stats.move_state = MoveState::Sit;
                        bot.x = sx;
                        bot.y = sy;
                        let hash = crate::team::fnv1a(&key);
                        live_pushes.push((
                            key,
                            world.spawn_world,
                            format!("pmove {hash} {sx} {sy} sit 6 0\n"),
                        ));
                    }
                    continue;
                }
                if matches!(bot.state, ActivityKind::Stall) {
                    continue;
                }
                let rw = role.world;
                let rx = role.x;
                let ry = role.y;
                let nearest_idx = npcs
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        n.world == rw
                            && n.kind == 0
                            && n.hp > 0
                            && !matches!(n.state, crate::combat::NpcState::Dead { .. })
                    })
                    .filter_map(|(i, n)| {
                        let dx = (n.x - rx) as i64;
                        let dy = (n.y - ry) as i64;
                        let d2 = dx * dx + dy * dy;
                        (d2 <= 3200_i64 * 3200_i64).then_some((i, d2))
                    })
                    .min_by_key(|&(_, d2)| d2)
                    .map(|(i, _)| i);

                let hash = crate::team::fnv1a(&key);
                if let Some(nidx) = nearest_idx {
                    let tx = npcs[nidx].x;
                    let ty = npcs[nidx].y;
                    let dx = (tx - rx) as f64;
                    let dy = (ty - ry) as f64;
                    let dist = dx.hypot(dy);
                    let dir = dir8_from_delta(dx, dy);
                    if dist > 105.0 {
                        // Exact match to client `hud_ui::scene_step` at 9 Hz (2 ticks per update):
                        // moves `rs * 2` scene pixels so client catchup stays 1.0 (zero rubber-banding).
                        let rs = role.stats.run_speed.max(10);
                        let step = ((rs * 2) as f64).min(dist - 80.0).max(1.0);
                        let nx = rx + (dx / dist * step).round() as i32;
                        let ny = ry + (dy / dist * step).round() as i32;
                        role.x = nx;
                        role.y = ny;
                        role.dir = dir;
                        role.stats.move_state = MoveState::Run;
                        bot.x = nx;
                        bot.y = ny;
                        live_pushes.push((
                            key,
                            rw,
                            format!("pmove {hash} {nx} {ny} run {rs} {dir}\n"),
                        ));
                    } else if now.saturating_sub(role.last_combat_tick) >= 18 {
                        // Stop cleanly before swinging, with a realistic 1s attack cadence.
                        let rs = role.stats.run_speed.max(8);
                        if role.stats.move_state != MoveState::Stand {
                            role.stats.move_state = MoveState::Stand;
                            live_pushes.push((
                                key.clone(),
                                rw,
                                format!("pmove {hash} {rx} {ry} stand {rs} {dir}\n"),
                            ));
                        }
                        role.last_combat_tick = now;
                        let dmg = (role.stats.level * 6 + 18).max(12);
                        let skill_id = bot.skills.first().map(|s| s.id).unwrap_or(53);
                        role.dir = dir;
                        live_pushes.push((
                            key.clone(),
                            rw,
                            format!("pcast {hash} attack {dir} {skill_id} 550 {rx} {ry} {tx} {ty} srv\n"),
                        ));
                        let npc = &mut npcs[nidx];
                        npc.hp = (npc.hp - dmg).max(0);
                        if npc.hp == 0 {
                            let raw_exp = npc.exp.max(15);
                            let nlv = npc.level.max(1) as i32;
                            npc.state = crate::combat::NpcState::Dead {
                                death_tick: now,
                                revive_at: now + npc.revive_ticks.max(180),
                            };
                            npc.aggro = None;
                            let prev_fight = role.stats.fight_state;
                            role.stats.fight_state = 1;
                            adapter::grant_combat_exp(
                                &mut role.stats,
                                raw_exp,
                                nlv,
                                exp_pct,
                                &world.player_tables,
                            );
                            role.stats.fight_state = prev_fight;
                            bot.level = role.stats.level.max(1) as u16;
                            bot.exp = role.stats.exp.max(0) as u64;
                        } else {
                            npc.state = crate::combat::NpcState::Hurt { until: now + 6 };
                            npc.aggro = Some(key);
                        }
                    }
                } else if (now + bot.bot_id as u64) % 54 == 0 && role.world == world.spawn_world {
                    let phase = ((now / 54) as u64).wrapping_add(bot.bot_id as u64);
                    let dir = (phase % 8) as u8;
                    let step_x: i32 = match dir {
                        1 | 2 | 3 => 28,
                        5 | 6 | 7 => -28,
                        _ => 0,
                    };
                    let step_y: i32 = match dir {
                        0 | 1 | 7 => -20,
                        3 | 4 | 5 => 20,
                        _ => 0,
                    };
                    let (anchor_x, anchor_y) = spread_spawn_pos(
                        world.spawn_x,
                        world.spawn_y,
                        bot.bot_id.saturating_sub(1) as usize,
                    );
                    let nx = (rx + step_x).clamp(anchor_x - 96, anchor_x + 96);
                    let ny = (ry + step_y).clamp(anchor_y - 96, anchor_y + 96);
                    role.x = nx;
                    role.y = ny;
                    role.dir = dir;
                    role.stats.move_state = MoveState::Walk;
                    bot.x = nx;
                    bot.y = ny;
                    let rs = role.stats.run_speed.max(6);
                    live_pushes.push((
                        key,
                        rw,
                        format!("pmove {hash} {nx} {ny} walk {rs} {dir}\n"),
                    ));
                }
            }
        }
        for (key, w, line) in live_pushes {
            crate::listen::push_to_world_others(world, &key, w, &line);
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

        if self.dirty
            && now.saturating_sub(self.last_save_tick) >= self.config.save_interval_ticks
        {
            if let Err(err) = self.flush() {
                eprintln!("simbot: autosave failed: {err}");
            }
            self.last_save_tick = now;
        }
    }
}

/// Called once per 18 Hz tick inside `listen::serve`.
pub fn tick(world: &World, now: u64) {
    let mut guard = world.simbot.lock().expect("simbot");
    if let Some(host) = guard.as_mut() {
        host.tick_inner(world, now);
    }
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
    let items = ["Nhan Khang", "Ao Kim Phong", "Kiem Bach Ngoc", "Tiem Nang", "Lenh Bai"];
    let prices = ["50000", "120000", "300000", "800000"];
    let maps = ["Ba Lang Huyen", "Bien Kinh", "Lam An", "Thanh Do"];
    let vars = ChatVars {
        item: items[(seed as usize) % items.len()],
        price: prices[(seed as usize) % prices.len()],
        player: "DaiHiep",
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
                accounts.values().find_map(|a| {
                    let r = a.role.as_ref()?;
                    (!r.is_simbot).then_some((r.world, r.x, r.y))
                })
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
                SimbotHost::build_role(&world, &BotProfile::new(999, "RealPlayer".into(), "d".into(), "wudang".into()));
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

        let mut real = CharacterStats::new_wood(&world.player_tables);
        real.level = 15;
        real.next_exp = world.player_tables.next_exp(15);
        real.fight_state = 1;

        let mut bot = CharacterStats::new_wood(&world.player_tables);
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
    fn auto_warps_when_crossing_train_map_band() {
        let dir = temp_dir("autowarp");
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
                    "target_online": 1,
                    "circadian_waves": false,
                    "train_maps": [
                        {{"min_level": 1, "max_level": 19, "world": 53, "x": 1600, "y": 3200}},
                        {{"min_level": 20, "max_level": 49, "world": 78, "x": 1580, "y": 3240}}
                    ]
                }}"#,
                dir.display()
            ),
        )
        .unwrap();

        let host = SimbotHost::from_config_path(cfg_path);
        let world = test_world(host);
        tick(&world, 1);

        // Promote bot to level 20 on world 53; next background tick must warp to 78.
        {
            let mut guard = world.simbot.lock().unwrap();
            let h = guard.as_mut().unwrap();
            h.snapshot.bots[0].level = 20;
            h.snapshot.bots[0].world = 53;
        }
        tick(&world, 100);

        let guard = world.simbot.lock().unwrap();
        let h = guard.as_ref().unwrap();
        assert_eq!(h.snapshot.bots[0].world, 78);
        assert_eq!(h.snapshot.bots[0].x, 1580);
        assert_eq!(h.snapshot.bots[0].y, 3240);
        drop(guard);

        let _ = fs::remove_dir_all(&dir);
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
            let mut real_role = SimbotHost::build_role(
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
}
