//! Thin gameserver adapter hosting the `jx-simbot` addon (M1b).
//!
//! Keeps bot roles strictly isolated from `goddess` and `bishop` via
//! `Role.is_simbot == true` and the `simbot:` account prefix.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use jx_simbot::{
    utc_day_index, ActivityKind, BotProfile, BotSnapshot, FileSimbotStore, SimbotConfig,
    SimbotStore,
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
    last_save_tick: u64,
    dirty: bool,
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
        let config = match SimbotConfig::load_or_default_disabled(&config_path) {
            Ok(cfg) => cfg,
            Err(err) => {
                eprintln!(
                    "simbot: invalid config {}: {err} (starting disabled)",
                    config_path.display()
                );
                SimbotConfig::default()
            }
        };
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
            last_save_tick: 0,
            dirty: false,
        }
    }

    /// Ensure `snapshot.bots` has at least `target` profiles (created deterministically).
    fn ensure_profiles(&mut self, target: usize) {
        while self.snapshot.bots.len() < target {
            let bot_id = (self.snapshot.bots.len() + 1) as u32;
            let name = format!("SimBot{bot_id:03}");
            let (archetype, faction) = if let Some(a) = self
                .config
                .archetypes
                .get(self.snapshot.bots.len() % self.config.archetypes.len().max(1))
            {
                (a.id.clone(), a.faction.clone())
            } else {
                ("default".to_string(), "wudang".to_string())
            };
            self.snapshot
                .bots
                .push(BotProfile::new(bot_id, name, archetype, faction));
            self.dirty = true;
        }
    }

    fn build_role(world: &World, profile: &BotProfile) -> Role {
        let mut stats = CharacterStats::new_wood(&world.player_tables);
        stats.level = profile.level.max(1) as i32;
        stats.exp = profile.exp.min(i32::MAX as u64) as i32;
        stats.cash = profile.cash;
        stats.faction = profile.faction.clone();
        stats.move_state = MoveState::Stand;
        stats.recalc_equip_bonuses(&world.player_tables);

        Role {
            name: profile.name.clone(),
            world: if profile.world != 0 {
                profile.world
            } else {
                world.spawn_world
            },
            x: if profile.x != 0 {
                profile.x
            } else {
                world.spawn_x
            },
            y: if profile.y != 0 {
                profile.y
            } else {
                world.spawn_y
            },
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
            self.ensure_profiles(desired_online);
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

        let mut accounts = world.accounts.lock().expect("accounts");
        for key in to_remove {
            // Safety guard: never remove a non-simbot account.
            let is_bot = accounts
                .get(&key)
                .and_then(|a| a.role.as_ref())
                .is_some_and(|r| r.is_simbot);
            if is_bot {
                accounts.remove(&key);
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
            "ok simbot enabled={} online={} target={} db_bots={} daily_out={} cap={}",
            self.config.enabled,
            self.spawned_accounts.len(),
            self.config.target_online,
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
        self.reconcile_online(world, self.config.target_online);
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
}
