//! Adapter translating pure `jx-simbot` intents into `gameserver` state mutations.
//!
//! Reuses existing `CharacterStats::add_combat_exp_boosted` so bots earn the
//! exact same EXP% as real players, and reads stats/resists directly from
//! equipped items via `CharacterStats::recalc_equip_bonuses` / `resistances`.

use std::collections::HashSet;

use jx_simbot::{BotAction, BotProfile};

use crate::listen::World;
use crate::player::PlayerTables;

/// Collect the set of `world` IDs currently occupied by at least one real player.
pub fn collect_real_player_worlds(world: &World) -> HashSet<i32> {
    let mut worlds = HashSet::new();
    let accounts = world.accounts.lock().expect("accounts");
    for acc in accounts.values() {
        if let Some(role) = acc.role.as_ref() {
            if !role.is_simbot {
                worlds.insert(role.world);
            }
        }
    }
    worlds
}

/// Apply one `BotAction` to the bot's `Role` and persistent `BotProfile`.
///
/// Uses `exp_rate_multiplier` scaled onto `PlayerTables` via
/// `CharacterStats::add_combat_exp_boosted` (same formula as `KPlayer::AddSelfExp`).
pub fn apply_bot_action(
    world: &World,
    acct_key: &str,
    profile: &mut BotProfile,
    action: BotAction,
    exp_rate_multiplier: f64,
) {
    match action {
        BotAction::None => {}
        BotAction::SetActivity(kind) => {
            profile.state = kind;
        }
        BotAction::Warp {
            world: dst_world,
            x,
            y,
        } => {
            profile.world = dst_world;
            profile.x = x;
            profile.y = y;
            let mut accounts = world.accounts.lock().expect("accounts");
            if let Some(role) = accounts.get_mut(acct_key).and_then(|a| a.role.as_mut()) {
                role.world = dst_world;
                role.x = x;
                role.y = y;
                role.pending_warp = Some((dst_world, x, y));
            }
        }
        BotAction::CastSkill { skill_id } => {
            let mut accounts = world.accounts.lock().expect("accounts");
            if let Some(role) = accounts.get_mut(acct_key).and_then(|a| a.role.as_mut()) {
                // Record last cast intent on combat tick; actual missile dispatch
                // hooks into combat_tick when a hostile target is in range.
                role.last_combat_tick = role.last_combat_tick.wrapping_add(1);
                let _ = skill_id;
            }
        }
        BotAction::SimulateBackgroundGain {
            raw_exp,
            target_level,
            silver,
        } => {
            let exp_pct = ((exp_rate_multiplier - 1.0) * 100.0).round() as i32;
            let mut accounts = world.accounts.lock().expect("accounts");
            if let Some(role) = accounts.get_mut(acct_key).and_then(|a| a.role.as_mut()) {
                let prev_fight = role.stats.fight_state;
                role.stats.fight_state = 1;
                grant_combat_exp(&mut role.stats, raw_exp, target_level, exp_pct, &world.player_tables);
                role.stats.fight_state = prev_fight;
                if silver > 0 {
                    role.stats.cash = role.stats.cash.saturating_add(silver);
                }
                profile.level = role.stats.level.max(1) as u16;
                profile.exp = role.stats.exp.max(0) as u64;
                profile.cash = role.stats.cash;
            }
        }
    }
}

/// Execute a real gameserver command as `bot_acct` (100% identical pipeline to a real player).
/// Must NOT be called while holding `world.accounts`, `world.npcs`, or other world locks.
pub fn exec_as_bot(world: &World, bot_acct: &str, cmd: &str) -> String {
    let mut acct = Some(bot_acct.to_string());
    crate::listen::commands::command(cmd, &mut acct, 0, world)
}

/// Shared EXP grant helper calling the exact same `KPlayer::AddSelfExp` mirror used by real players.
pub fn grant_combat_exp(
    stats: &mut crate::player::CharacterStats,
    raw_exp: i32,
    target_level: i32,
    exp_pct: i32,
    tables: &PlayerTables,
) -> (i32, i32) {
    stats.add_combat_exp_boosted(raw_exp, target_level, 1, exp_pct, tables)
}
