//! A simbot wears an item of its bag only when the item makes it better.
//!
//! The bot tries the item on a copy of its stats, with the same function as the `equip` command.
//! So level, sect, attribute points, set bonuses and the five elements count as for a player.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::item::{equip_slots_for_detail, ITEM_GENRE_EQUIP};
use crate::player::{CharacterStats, PlayerTables};

/// How good a whole outfit is, most important part first. A swap must make it strictly better, so
/// a bot never swaps two items back and forth.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct Outfit {
    /// The weapon lets the bot use its skill.
    skill_works: bool,
    /// Damage times toughness.
    power: f64,
    /// Level and attribute levels of the worn items, for items with equal power.
    levels: i32,
}

impl Outfit {
    fn of(stats: &CharacterStats, skill: u16, tables: &PlayerTables) -> Self {
        let skill_works =
            tables.skills.get(&skill).is_none_or(|s| s.check_weapon(stats.equipped_weapon_code()).is_ok());
        let b = stats.compute_equip_bonuses();
        let elements = b.fire_dmg + b.cold_dmg + b.light_dmg + b.poison_dmg;
        let inner = b.in_phys_dmg + b.in_fire_dmg + b.in_cold_dmg + b.in_light_dmg + b.in_poison_dmg;
        let hit = f64::from(stats.damage_min() + stats.damage_max()) / 2.0 + f64::from(elements + inner);
        let speed = 1.0 + f64::from((b.attack_speed + b.cast_speed).max(0)) / 100.0;
        let accuracy = 1.0 + f64::from(stats.attack_rating().max(0)) / 5000.0;

        let r = stats.resistances(tables);
        let taken = [r.0, r.1, r.2, r.3, r.4].iter().map(|v| 1.0 - f64::from((*v).min(95)) / 100.0).sum::<f64>() / 5.0;
        let life = f64::from(stats.life_max) + f64::from(stats.mana_max) / 4.0;
        let evade = 1.0 + f64::from(stats.defense().max(0)) / 2000.0;
        let walk = 1.0 + f64::from(b.speed_pct.max(0)) / 200.0;

        let worn = stats.equipped.iter().flatten().filter(|i| !i.is_broken());
        Self {
            skill_works,
            power: (hit.max(0.0) + 1.0) * speed * accuracy * life * evade * walk / taken,
            levels: worn.map(|i| i.level.max(1) + i.magic_level_sum.max(0)).sum(),
        }
    }
}

/// Changes when the result of [`better_item`] can change.
pub fn gear_key(stats: &CharacterStats, skill: u16) -> u64 {
    let mut h = DefaultHasher::new();
    for i in stats.bag.iter().filter(|i| i.genre == ITEM_GENRE_EQUIP).chain(stats.equipped.iter().flatten()) {
        (i.uid, i.is_broken()).hash(&mut h);
    }
    (stats.level, stats.strength, stats.dexterity, stats.vitality, stats.energy, &stats.faction, skill).hash(&mut h);
    h.finish()
}

/// The (uid, slot) of the bag item that makes the bot best, if it is better than what the bot wears.
pub fn better_item(stats: &CharacterStats, skill: u16, tables: &PlayerTables) -> Option<(u32, usize)> {
    let mut now = stats.clone();
    // The bonuses of a horse count only for a rider. Compare horses as a rider.
    now.horse = true;
    now.recalc_equip_bonuses(tables);
    let mut best = Outfit::of(&now, skill, tables);
    let mut found = None;
    for item in stats.bag.iter().filter(|i| i.genre == ITEM_GENRE_EQUIP && !i.is_broken()) {
        for &slot in equip_slots_for_detail(item.detail) {
            let mut tried = now.clone();
            if tried.equip_from_bag_slot(item.uid, Some(slot), tables).is_err() {
                continue;
            }
            let outfit = Outfit::of(&tried, skill, tables);
            if outfit > best {
                (best, found) = (outfit, Some((item.uid, slot)));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{ItemCatalog, ItemInstance, MagicLine};
    use jx_data::DataRoot;

    fn tables() -> PlayerTables {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        PlayerTables::load(&DataRoot::open(path).expect("data/server"))
    }

    /// A plain item. `detail` 0 weapon, 2 armor, 3 ring.
    fn item(uid: u32, detail: u16, level: i32) -> ItemInstance {
        let mut i = ItemCatalog::make_sect_gold_weapons("天忍教", &mut || uid).remove(0);
        i.magic = Vec::new();
        (i.detail, i.particular, i.level, i.req_level) = (detail, 0, level, 1);
        (i.min_dmg, i.max_dmg, i.defense, i.attack_rating_pct) = (0, 0, 0, 0);
        (i.req_str, i.req_dex, i.req_vit, i.req_eng) = (0, 0, 0, 0);
        (i.req_sex, i.req_series, i.req_faction) = (None, None, None);
        (i.gold_id, i.gold_set_id, i.magic_level_sum) = (0, 0, 0);
        (i.durability, i.max_durability, i.width, i.height) = (-1, 0, 1, 1);
        (i.grid_x, i.grid_y, i.grid_tab) = (u8::MAX, u8::MAX, 0);
        i
    }

    fn bot(tables: &PlayerTables) -> CharacterStats {
        let mut s = CharacterStats::new_wood(tables);
        s.level = 20;
        s.bag.clear();
        s.equipped.iter_mut().for_each(|e| *e = None);
        s
    }

    /// Wear everything that is better, as the tick does. Returns the number of swaps.
    fn dress(s: &mut CharacterStats, skill: u16, t: &PlayerTables) -> usize {
        for n in 0..20 {
            let Some((uid, slot)) = better_item(s, skill, t) else { return n };
            s.equip_from_bag_slot(uid, Some(slot), t).unwrap();
        }
        panic!("the bot never stops to swap");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn better_items_are_worn_and_worse_items_stay_in_the_bag() {
        let t = tables();
        let mut s = bot(&t);
        let blade = |uid, dmg| ItemInstance { min_dmg: dmg, max_dmg: dmg * 2, ..item(uid, 0, 1) };
        let armor = |uid, defense| ItemInstance { defense, ..item(uid, 2, 1) };
        s.bag = vec![blade(1, 10), armor(2, 30)];
        assert_eq!(dress(&mut s, 0, &t), 2);
        s.bag = vec![blade(3, 5), armor(4, 60), blade(5, 40)];
        assert_eq!(dress(&mut s, 0, &t), 2);
        assert_eq!(s.equipped[2].as_ref().unwrap().uid, 5);
        assert_eq!(s.equipped[3].as_ref().unwrap().uid, 4);
        assert_eq!(better_item(&s, 0, &t), None);

        // Too high level, and broken.
        s.bag = vec![ItemInstance { req_level: 90, ..blade(6, 900) }];
        s.bag.push(ItemInstance { durability: 0, max_durability: 50, ..blade(7, 900) });
        assert_eq!(better_item(&s, 0, &t), None);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn the_weaker_ring_is_replaced() {
        let t = tables();
        let mut s = bot(&t);
        // 85: life.
        let ring = |uid, life| {
            let magic = vec![MagicLine { attr_id: 85, val: life, param3: 0 }];
            ItemInstance { magic, ..item(uid, 3, 1) }
        };
        s.bag = vec![ring(1, 100), ring(2, 20)];
        dress(&mut s, 0, &t);
        s.bag.push(ring(3, 60));
        assert_eq!(dress(&mut s, 0, &t), 1);
        let mut worn: Vec<u32> = [6, 7].iter().map(|&i| s.equipped[i].as_ref().unwrap().uid).collect();
        worn.sort_unstable();
        assert_eq!(worn, [1, 3]);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn a_strong_weapon_that_stops_the_skill_is_refused() {
        let t = tables();
        // A skill that needs one kind of melee weapon.
        let (&skill, def) = t.skills.iter().find(|(_, d)| (0..=5).contains(&d.eqt_limit)).expect("weapon skill");
        let right = def.eqt_limit as u16;
        let mut s = bot(&t);
        s.equipped[2] = Some(ItemInstance { particular: right, min_dmg: 5, max_dmg: 9, ..item(1, 0, 1) });
        s.bag = vec![ItemInstance { particular: (right + 1) % 6, min_dmg: 500, max_dmg: 900, ..item(2, 0, 9) }];
        assert_eq!(better_item(&s, skill, &t), None);
        s.bag.push(ItemInstance { particular: right, min_dmg: 6, max_dmg: 9, ..item(3, 0, 1) });
        assert_eq!(better_item(&s, skill, &t), Some((3, 2)));
    }
}
