//! The character of a simbot: created like a player's, saved and loaded in the player's format (#656).

use std::sync::atomic::Ordering;

use jx_role::{faction_id_from_str, starter_role_data};
use jx_simbot::{ArchetypeConfig, BotProfile};

use crate::item::{equip_slots_for_detail, ITEM_GENRE_EQUIP};
use crate::listen::{Role, World};
use crate::player::StatKind;

use super::{bot_card, life, spread_spawn_pos, travel, BOT_ACCOUNT_PREFIX};

/// A player joins a faction at level 10.
const FACTION_LEVEL: i32 = 10;

pub fn account_of(profile: &BotProfile) -> String {
    format!("{BOT_ACCOUNT_PREFIX}{}", profile.bot_id)
}

/// The live character of a bot: loaded from its save, or created on its first day.
pub fn build_role(world: &World, profile: &BotProfile, arch: Option<&ArchetypeConfig>) -> Role {
    let (vx, vy) = spread_spawn_pos(world.spawn_x, world.spawn_y, profile.bot_id.saturating_sub(1) as usize);
    let village = (world.spawn_world, vx, vy);
    let load = |data: &jx_role::RoleData| {
        let mut role = Role::from_role_data(data, &world.player_tables, &world.item_catalog, &world.obstacles, village);
        world.map_rules.apply(data.world, &mut role.stats);
        role
    };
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
            spend_points(&mut role, world, arch);
            dress(&mut role, world, arch, profile.bot_id);
            // Medicine of its level.
            for (detail, count) in [(0, 30), (1, 15)] {
                let level = (role.stats.level / 20 + 1).min(5);
                let _ = role.stats.add_potion(&world.item_catalog, detail, level, count, &mut || world.next_uid.fetch_add(1, Ordering::Relaxed));
            }
            if travel::is_open(world, profile.world, profile.x, profile.y) {
                (role.world, role.x, role.y) = (profile.world, profile.x, profile.y);
            }
            // Outside a town a player is ready to fight.
            let in_town = role.world == world.spawn_world || world.safe_zones.contains_key(&role.world);
            role.stats.set_fight_state(i32::from(!in_town));
            role
        }
    };
    if !role.stats.bag.iter().any(bot_card::is_bot_bound_instance) {
        role.stats.bag.extend(bot_card::make_bot_talismans(world));
        role.stats.ensure_grids_placed();
    }
    let _ = crate::listen::sync_zone_fight_state(&world.safe_zones, &mut role);
    role.is_simbot = true;
    role
}

/// Spend the points of a character that starts at a high level, as a player did on the way up.
fn spend_points(role: &mut Role, world: &World, arch: Option<&ArchetypeConfig>) {
    let tables = &world.player_tables;
    while let Some(id) = life::skill_to_raise(&role.stats, tables, arch) {
        if role.stats.add_skill(id, tables).is_err() {
            break;
        }
    }
    let skill = life::main_skill(&role.stats, tables, arch, |_| true).unwrap_or(0);
    while role.stats.attr_points > 0 {
        let kind = StatKind::parse(life::stat_to_raise(&role.stats, tables, skill)).expect("name of an attribute");
        let n = role.stats.attr_points.min(5);
        if role.stats.add_stat(kind, n, tables).is_err() {
            break;
        }
    }
    role.stats.life = role.stats.life_max;
    role.stats.mana = role.stats.mana_max;
}

/// Starting clothes and weapon of the level: common blue items, never gold or purple ones.
fn dress(role: &mut Role, world: &World, arch: Option<&ArchetypeConfig>, seed: u32) {
    let tables = &world.player_tables;
    // Kiếm for a character without attack skills.
    let limit = life::main_skill(&role.stats, tables, arch, |_| true)
        .and_then(|id| tables.skill_def(id))
        .map_or(0, |d| d.eqt_limit);
    let weapon = match limit {
        // The skill works with bare hands only.
        -1 => None,
        code if code >= 0 => Some((code as u16 / 100, Some(code as u16 % 100))),
        _ => Some((0, None)),
    };
    let clothes = [2, 3, 3, 4, 5, 6, 7, 8, 9].map(|detail| (detail, None));
    for (n, (detail, kind)) in weapon.into_iter().chain(clothes).enumerate() {
        let mut fits: Vec<_> = world
            .item_catalog
            .templates
            .iter()
            .filter(|t| u16::from(t.detail) == detail && kind.is_none_or(|k| u16::from(t.particular) == k))
            .filter(|t| t.req_level <= role.stats.level && t.req_faction.is_none())
            .collect();
        // The best level first. Bots of one level wear different models.
        fits.sort_by_key(|t| {
            let mix = (u32::from(t.particular) + seed * 7 + n as u32).wrapping_mul(2_654_435_761);
            (std::cmp::Reverse(t.level), mix)
        });
        let free = equip_slots_for_detail(detail).iter().copied().find(|&s| role.stats.equipped[s].is_none());
        let Some(slot) = free else { continue };
        for t in fits.into_iter().take(12) {
            let uid = world.next_uid.fetch_add(1, Ordering::Relaxed);
            let tier = (role.stats.level / 15 + 1).min(6);
            let magic = [tier, tier, (tier - 1).max(0), 0, 0, 0];
            let series = role.stats.series;
            let made = world.item_catalog.make_lua_item_with_levels(
                ITEM_GENRE_EQUIP, detail, t.particular.into(), t.level, series, 0, Some(magic), uid,
            );
            let Some(item) = made else { continue };
            role.stats.bag.push(item);
            // The same checks as for a player: sex, series and attributes.
            if role.stats.equip_from_bag_slot(uid, Some(slot), tables).is_ok() {
                break;
            }
            role.stats.bag.retain(|i| i.uid != uid);
        }
    }
    role.stats.recalc_equip_bonuses(tables);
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
