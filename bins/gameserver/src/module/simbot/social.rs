//! Social helpers for simbots (M3a).
//!
//! Support bots prioritize healing/buffing real players in their party before other bots.

#[cfg(test)]
use crate::listen::World;

/// Select the lowest-HP-ratio party member to heal/buff.
/// Always prefers real players (`!role.is_simbot`) over simbots when both need healing.
#[cfg(test)]
pub fn pick_heal_target(world: &World, bot_acct: &str, team_id: u32) -> Option<String> {
    if team_id == 0 {
        return None;
    }
    let accounts = world.accounts.lock().expect("accounts");
    pick_heal_target_in(&accounts, bot_acct, team_id)
}

/// Lightweight snapshot of a living same-team ally used by support bots to cast heals and buffs.
#[derive(Clone, Debug)]
pub struct AllySnapshot {
    pub player_id: u32,
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub hp_pct: i32,
    pub is_real: bool,
    pub active_states: Vec<u16>,
}

/// Collect same-map, living allies for every simbot in a party (`team_id != 0`),
/// sorted so real players (`!is_simbot`) come first, then lowest HP percent.
pub fn collect_party_allies(
    accounts: &std::collections::HashMap<String, crate::listen::Account>,
) -> std::collections::HashMap<String, Vec<AllySnapshot>> {
    use std::collections::HashMap;
    let mut by_team: HashMap<u32, Vec<(String, AllySnapshot)>> = HashMap::new();
    for (acct, acc) in accounts {
        let Some(r) = acc.role.as_ref() else { continue };
        if r.team_id == 0 || r.stats.is_dead() {
            continue;
        }
        let max_hp = r.stats.life_max.max(1) as i64;
        let hp_pct = ((r.stats.life.max(0) as i64 * 100) / max_hp).clamp(0, 100) as i32;
        let active_states = r.stats.skill_states.iter().map(|s| s.skill_id).collect();
        by_team.entry(r.team_id).or_default().push((
            acct.clone(),
            AllySnapshot {
                player_id: crate::team::fnv1a(acct),
                world: r.world,
                x: r.x,
                y: r.y,
                hp_pct,
                is_real: !r.is_simbot,
                active_states,
            },
        ));
    }
    let mut out: HashMap<String, Vec<AllySnapshot>> = HashMap::new();
    for (_tid, members) in by_team {
        for (acct, me) in &members {
            let Some(role) = accounts.get(acct).and_then(|a| a.role.as_ref()) else {
                continue;
            };
            if !role.is_simbot {
                continue;
            }
            let mut allies: Vec<AllySnapshot> = members
                .iter()
                .filter(|(other, a)| other != acct && a.world == me.world)
                .map(|(_, a)| a.clone())
                .collect();
            allies.sort_by_key(|a| (!a.is_real, a.hp_pct));
            if !allies.is_empty() {
                out.insert(acct.clone(), allies);
            }
        }
    }
    out
}

/// Select from an already locked account snapshot.
pub fn pick_heal_target_in(accounts: &std::collections::HashMap<String, crate::listen::Account>, bot_acct: &str, team_id: u32) -> Option<String> {
    if team_id == 0 { return None; }
    let bot_world = accounts.get(bot_acct).and_then(|a| a.role.as_ref()).map(|r| r.world);
    let mut best_real: Option<(String, f64)> = None;
    let mut best_bot: Option<(String, f64)> = None;

    for (acct, acc) in accounts.iter() {
        let Some(role) = acc.role.as_ref() else {
            continue;
        };
        if acct == bot_acct || role.team_id != team_id || role.stats.is_dead() || bot_world.is_some_and(|w| w != role.world) {
            continue;
        }
        let max_hp = role.stats.life_max.max(1) as f64;
        let ratio = (role.stats.life as f64 / max_hp).clamp(0.0, 1.0);
        if ratio >= 0.99 {
            continue;
        }
        if !role.is_simbot {
            if best_real.as_ref().is_none_or(|(_, r)| ratio < *r) {
                best_real = Some((acct.clone(), ratio));
            }
        } else if acct != bot_acct && best_bot.as_ref().is_none_or(|(_, r)| ratio < *r) {
            best_bot = Some((acct.clone(), ratio));
        }
    }
    best_real.or(best_bot).map(|(acct, _)| acct)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::listen::{new_simbot_test_world, Account};
    use crate::module::simbot::{handle_gm_command, SimbotHost};

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn support_bot_prioritizes_real_player_in_party() {
        let mut dir = PathBuf::from(std::env::temp_dir());
        dir.push(format!(
            "jx-simbot-social-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let cfg_path = dir.join("config.json");
        fs::write(
            &cfg_path,
            format!(
                r#"{{"enabled": false, "data_dir": "{}", "online_min": 1, "online_max": 10, "target_online": 2}}"#,
                dir.display()
            ),
        )
        .unwrap();

        let host = SimbotHost::from_config_path(cfg_path);
        let world = new_simbot_test_world(host);
        let _ = handle_gm_command(&world, "on");

        // Add a real player and place all 3 in party 7.
        {
            let mut accounts = world.accounts.lock().unwrap();
            let mut real_role = accounts["simbot:1"].role.as_ref().unwrap().stats.clone();
            real_role.life_max = 1000;
            real_role.life = 700; // 70% HP (real player)
            let mut r = accounts["simbot:1"].role.as_ref().unwrap().stats.clone();
            let base_bot = accounts.get_mut("simbot:2").unwrap().role.as_mut().unwrap();
            base_bot.team_id = 7;
            base_bot.stats.life_max = 1000;
            base_bot.stats.life = 200; // 20% HP (lower, but a bot!)

            let healer = accounts.get_mut("simbot:1").unwrap().role.as_mut().unwrap();
            healer.team_id = 7;
            r.life = 1000;
            healer.stats = r;

            let mut real_clone = crate::listen::Role {
                name: "RealHero".into(),
                world: 53,
                x: 1600,
                y: 3200,
                stats: real_role,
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
                skill_next_cast_frame: Default::default(),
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
                team_id: 7,
                is_simbot: false,
                dev_flags: crate::listen::DevFlags::default(),
            };
            real_clone.stats.life = 700;
            accounts.insert(
                "real_hero".into(),
                Account {
                    password: "x".into(),
                    role: Some(real_clone),
                    active_session: Some(1),
                },
            );
        }

        // Must pick real_hero (70% HP) over simbot:2 (20% HP)!
        assert_eq!(
            pick_heal_target(&world, "simbot:1", 7).as_deref(),
            Some("real_hero")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
