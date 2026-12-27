//! Small bridge between the simbot host and the world of the server.

use std::collections::HashSet;

use crate::listen::World;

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

/// Execute a real gameserver command as `bot_acct` (100% identical pipeline to a real player).
/// Must NOT be called while holding `world.accounts`, `world.npcs`, or other world locks.
pub fn exec_as_bot(world: &World, bot_acct: &str, cmd: &str) -> String {
    let mut acct = Some(bot_acct.to_string());
    crate::listen::commands::command(cmd, &mut acct, 0, world)
}
