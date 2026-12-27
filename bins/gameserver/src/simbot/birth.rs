//! The character of a simbot: created like a player's, saved and loaded in the player's format (#656).

use std::sync::atomic::Ordering;

use jx_role::{faction_id_from_str, starter_role_data};
use jx_simbot::BotProfile;

use crate::listen::{Role, World};

use super::{bot_card, spread_spawn_pos, travel, BOT_ACCOUNT_PREFIX};

/// A player joins a faction at level 10.
const FACTION_LEVEL: i32 = 10;

pub fn account_of(profile: &BotProfile) -> String {
    format!("{BOT_ACCOUNT_PREFIX}{}", profile.bot_id)
}

/// The live character of a bot: loaded from its save, or created on its first day.
pub fn build_role(world: &World, profile: &BotProfile) -> Role {
    let (vx, vy) = spread_spawn_pos(world.spawn_x, world.spawn_y, profile.bot_id.saturating_sub(1) as usize);
    let village = (world.spawn_world, vx, vy);
    let load = |data| Role::from_role_data(data, &world.player_tables, &world.item_catalog, &world.obstacles, village);
    let mut role = match profile.role.as_deref() {
        Some(data) => {
            world.next_uid.fetch_max(data.max_item_uid().saturating_add(1), Ordering::Relaxed);
            load(data)
        }
        None => {
            let fid = faction_id_from_str(&profile.faction).map(usize::from);
            let series = fid.and_then(crate::admin_card::faction_series).unwrap_or((profile.bot_id % 5) as u8);
            let sex = (profile.bot_id / 5 % 2) as i32;
            let data = starter_role_data(&account_of(profile), &profile.name, series, sex, world.spawn_world);
            let mut role = load(&data);
            role.stats.set_level(i32::from(profile.level.max(1)), &world.player_tables);
            role.stats.exp = profile.exp.min(role.stats.next_exp.max(1) as u64 - 1) as i32;
            role.stats.cash = profile.cash.max(0);
            if let Some(fid) = fid.filter(|_| role.stats.level >= FACTION_LEVEL) {
                crate::admin_card::join_faction(&mut role, world, fid);
            }
            // Skills of a version 1 save. They were paid with points, so they do not come on top.
            for s in &profile.skills {
                let spent = (s.level - role.stats.have_magic(s.id).max(0)).clamp(0, role.stats.skill_points);
                if role.stats.have_magic(s.id) >= 0 && spent > 0 {
                    role.stats.learn_magic(s.id, role.stats.have_magic(s.id) + spent);
                    role.stats.skill_points -= spent;
                }
            }
            if travel::is_open(world, profile.world, profile.x, profile.y) {
                (role.world, role.x, role.y) = (profile.world, profile.x, profile.y);
            }
            role
        }
    };
    if !role.stats.bag.iter().any(bot_card::is_bot_bound_instance) {
        role.stats.bag.extend(bot_card::make_bot_talismans(world));
        role.stats.ensure_grids_placed();
    }
    role.is_simbot = true;
    role
}

/// Copy the live characters of `profiles` to their saves, with items that lie in an open trade.
pub fn save_roles<'a>(world: &World, profiles: impl Iterator<Item = &'a mut BotProfile>) {
    let mut saved = Vec::new();
    {
        let accounts = world.accounts.lock().expect("accounts");
        for p in profiles {
            let key = account_of(p);
            if let Some(role) = accounts.get(&key).and_then(|a| a.role.as_ref()).filter(|r| r.is_simbot) {
                let data = role.to_role_data(&key);
                saved.push((p, key, data));
            }
        }
    }
    for (p, key, mut data) in saved {
        data.bag.extend(crate::listen::escrowed_data(world, &key));
        p.set_role(data);
    }
}
