//! NPC shops for simbots (#662): which goods are sold where, and one trip to a shop, with the
//! same commands and prices as a player: walk, `talk`, `sell`, `repair`, `buy`, `shop_close`.

use std::collections::{HashMap, HashSet};

use crate::item::{grid_free_cells, ItemInstance, BAG_GRID_H, BAG_GRID_W, BAG_TABS, ITEM_GENRE_EQUIP, ITEM_GENRE_MEDICINE, ITEM_GENRE_TOWNPORTAL};
use crate::listen::{ActiveDialog, Role, World};

use super::bot_card::is_bot_bound_instance;
use super::observe::is_rare;
use super::travel::{code_of, Place};

/// Medicines that a bot has after shopping: life, then mana.
const MEDICINE_STOCK: [i32; 2] = [40, 20];
/// Free cells of the bag (of 300) below which the bot sells.
const FEW_CELLS: usize = 60;
const MAX_MENU_STEPS: usize = 8;
const MAX_COUNTER_STEPS: usize = 400;

/// A shop that an NPC opens.
pub struct Store {
    pub npc: u32,
    pub place: Place,
    shop: i32,
    /// Lua functions of the NPC that lead to this shop.
    lead: HashSet<String>,
}

#[derive(Default)]
pub struct Shops {
    pub stores: Vec<Store>,
    /// Cheapest medicine for life and for mana.
    cheapest: [i32; 2],
}

/// Name and text of each function of a script.
fn functions(code: &str) -> Vec<(&str, &str)> {
    let is_name = |c: char| c.is_alphanumeric() || c == '_';
    let parts = code.split("function ").skip(1);
    parts
        .filter_map(|p| {
            let name = p.trim_start();
            let end = name.find(|c| !is_name(c))?;
            Some((&name[..end], &name[end..]))
        })
        .collect()
}

/// The numbers `n` of all `Sale(n)`.
fn sales(body: &str) -> HashSet<i32> {
    let calls = body.split("Sale(").skip(1);
    calls.filter_map(|c| c.split([')', ',']).next()?.trim().parse().ok()).collect()
}

/// Shop -> the functions from which the player gets there.
fn shop_menus(code: &str) -> HashMap<i32, HashSet<String>> {
    let all = functions(code);
    let mut menus: HashMap<i32, HashSet<String>> = HashMap::new();
    for (name, body) in &all {
        for shop in sales(body) {
            menus.entry(shop).or_default().insert(name.to_string());
        }
    }
    for lead in menus.values_mut() {
        // Menus of menus.
        for _ in 0..4 {
            for (name, body) in &all {
                let words = body.split(|c: char| !c.is_alphanumeric() && c != '_');
                if !lead.contains(*name) && words.into_iter().any(|w| w != "main" && lead.contains(w)) {
                    lead.insert(name.to_string());
                }
            }
        }
    }
    menus
}

impl Shops {
    pub fn build(world: &World) -> Self {
        let sellers: Vec<(u32, Place, String)> = {
            let npcs = world.npcs.lock().expect("npcs");
            let with_script = npcs.iter().filter(|n| n.kind == 3 && !n.script.is_empty());
            with_script.map(|n| (n.id, (n.world, n.x, n.y), n.script.clone())).collect()
        };
        let root = world.root.lock().expect("root");
        let mut scripts: HashMap<String, HashMap<i32, HashSet<String>>> = HashMap::new();
        let mut shops = Self::default();
        for (npc, place, script) in sellers {
            let menus = scripts.entry(script).or_insert_with_key(|s| {
                root.read_text(s).map(|t| shop_menus(&code_of(&t))).unwrap_or_default()
            });
            for (&shop, lead) in menus.iter() {
                if world.item_catalog.shops.contains_key(&shop) {
                    shops.stores.push(Store { npc, place, shop, lead: lead.clone() });
                }
            }
        }
        // The order of a map is not fixed.
        shops.stores.sort_by_key(|s| (s.npc, s.shop));
        for detail in [0, 1] {
            let prices = shops.stores.iter().flat_map(|s| medicines(world, s.shop, detail)).map(|(_, price)| price);
            shops.cheapest[usize::from(detail)] = prices.min().unwrap_or(i32::MAX);
        }
        shops
    }

    /// The stores where `errand` can be done.
    pub fn for_want(&self, world: &World, want: &Want) -> Vec<usize> {
        let sells = |shop: i32| match want {
            Want::Supplies => !medicines(world, shop, 0).is_empty(),
            Want::Goods { goods, .. } => world.item_catalog.shop_contains(shop, *goods),
        };
        (0..self.stores.len()).filter(|&i| sells(self.stores[i].shop)).collect()
    }
}

/// The medicines of a shop with this `detail`: goods and price.
fn medicines(world: &World, shop: i32, detail: u16) -> Vec<(usize, i32)> {
    let goods = world.item_catalog.shops.get(&shop).into_iter().flatten().copied();
    goods
        .filter_map(|g| {
            let spec = world.item_catalog.good_spec(g)?;
            let fits = spec.genre == ITEM_GENRE_MEDICINE && spec.detail == detail && spec.coin_price <= 0;
            let base = world.item_catalog.potion(spec.detail as u8, spec.level)?.price;
            fits.then(|| (g, crate::item::ItemCatalog::resolve_good_price(spec, base)))
        })
        .collect()
}

/// What the bot goes shopping for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    /// Sell, repair, and buy medicine.
    Supplies,
    /// `count` pieces of one item for a quest.
    Goods { goods: usize, count: i32 },
}

/// One trip to a shop.
#[derive(Clone, Debug)]
pub struct Errand {
    pub want: Want,
    pub store: Option<usize>,
    /// Use Thổ Địa Phù first.
    pub portal: bool,
    menu_steps: usize,
    counter_steps: usize,
    /// Items that were tried at the counter, and medicines bought (`detail`).
    tried: HashSet<u32>,
    bought: HashMap<u16, u32>,
    /// Pieces of a quest item that the bot had before.
    had: Option<i32>,
}

/// What to do at the shop.
#[derive(Debug, PartialEq, Eq)]
pub enum Counter {
    Cmd(String),
    Done,
    /// This NPC does not open the shop for the bot.
    Refused,
}

impl Errand {
    pub fn new(want: Want) -> Self {
        Self { want, store: None, portal: false, menu_steps: 0, counter_steps: 0, tried: HashSet::new(), bought: HashMap::new(), had: None }
    }

    pub fn next_store(&mut self, store: Option<usize>) {
        (self.store, self.menu_steps, self.counter_steps) = (store, 0, 0);
    }

    /// The next command near the NPC.
    pub fn at_counter(&mut self, world: &World, store: &Store, role: &Role, uses_mana: bool) -> Counter {
        if role.open_shop_id == store.shop && role.is_near_open_shop() {
            self.counter_steps += 1;
            let next = if self.counter_steps > MAX_COUNTER_STEPS { None } else { self.deal(world, store.shop, role, uses_mana) };
            return next.map_or(Counter::Done, Counter::Cmd);
        }
        self.menu_steps += 1;
        if self.menu_steps > MAX_MENU_STEPS {
            return Counter::Refused;
        }
        match &role.dialog {
            None => Counter::Cmd(format!("talk {}", store.npc)),
            Some(ActiveDialog::Talk { .. }) => Counter::Cmd("choose 0".into()),
            Some(ActiveDialog::Select { options, .. }) => {
                let leads = |callback: &str| {
                    let name = callback.trim_start_matches('#').split('(').next().unwrap_or("").trim();
                    store.lead.contains(name)
                };
                // `DailogClass` (the blacksmiths of the cities) hides the name of the function.
                let hidden = |label: &str| label.trim() == "Giao dịch" && store.lead.contains("yes");
                let by_name = options.iter().position(|(_, callback)| leads(callback));
                match by_name.or_else(|| options.iter().position(|(label, _)| hidden(label))) {
                    Some(i) => Counter::Cmd(format!("choose {i}")),
                    None => Counter::Refused,
                }
            }
            Some(_) => Counter::Refused,
        }
    }

    /// Sell, repair, buy. `None`: all done.
    fn deal(&mut self, world: &World, shop: i32, role: &Role, uses_mana: bool) -> Option<String> {
        let s = &role.stats;
        if let Want::Goods { goods, count } = self.want {
            let spec = world.item_catalog.good_spec(goods)?;
            let have = s.bag_gdp_count(spec.genre, spec.detail, spec.particular);
            let missing = *self.had.get_or_insert(have) + count - have;
            // One command buys one piece of equipment, or many small items.
            let tries = self.bought.entry(u16::MAX).or_default();
            *tries += 1;
            return (missing > 0 && *tries <= count as u32 + 2).then(|| format!("buy good_{goods} {}", missing.min(20)));
        }
        if let Some(item) = s.bag.iter().find(|i| is_junk(i) && !self.tried.contains(&i.uid)) {
            self.tried.insert(item.uid);
            return Some(format!("sell {}", item.uid));
        }
        let worn = s.equipped.iter().flatten().filter(|i| i.can_be_repaired() && !self.tried.contains(&i.uid));
        if let Some(item) = worn.min_by_key(|i| i.durability).filter(|i| i.repair_price(world.repair_params) <= s.cash / 2) {
            self.tried.insert(item.uid);
            return Some(format!("repair {}", item.uid));
        }
        for detail in [0u16, 1] {
            let missing = MEDICINE_STOCK[usize::from(detail)] - stock(role, detail);
            let rounds = self.bought.entry(detail).or_default();
            if missing <= 0 || *rounds >= 3 || (detail == 1 && !uses_mana) {
                continue;
            }
            *rounds += 1;
            // Keep some silver for the way back and for repairs.
            let budget = s.cash * 7 / 10;
            let mut goods = medicines(world, shop, detail);
            goods.sort_by_key(|g| g.1);
            let best = goods.iter().rev().find(|g| g.1.saturating_mul(missing) <= budget).or(goods.first());
            let Some(&(good, price)) = best else { continue };
            let count = missing.min(budget / price.max(1)).min(20);
            if count > 0 {
                return Some(format!("buy good_{good} {count}"));
            }
        }
        None
    }
}

/// Medicines of the bag that give life (0) or mana (1).
pub fn stock(role: &Role, detail: u16) -> i32 {
    let bag = role.stats.bag.iter();
    bag.filter(|i| i.genre == ITEM_GENRE_MEDICINE && (i.detail == detail || i.detail == 2)).map(|i| i32::from(i.count.max(1))).sum()
}

/// Equipment that the bot found and does not need. It wears better items at once, so the
/// others are for sale. It keeps rare items.
pub fn is_junk(item: &ItemInstance) -> bool {
    item.genre == ITEM_GENRE_EQUIP && item.is_sellable() && !is_rare(item) && !is_bot_bound_instance(item)
}

pub fn town_portal(role: &Role) -> Option<u32> {
    role.stats.bag.iter().find(|i| i.genre == ITEM_GENRE_TOWNPORTAL).map(|i| i.uid)
}

pub fn free_cells(role: &Role) -> usize {
    grid_free_cells(&role.stats.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H)
}

/// Must the bot go to a shop now?
pub fn needs_shop(shops: &Shops, world: &World, role: &Role, uses_mana: bool) -> bool {
    let s = &role.stats;
    let can_buy = |detail: usize| s.cash / 10 >= shops.cheapest[detail];
    if (stock(role, 0) < 5 && can_buy(0)) || (uses_mana && stock(role, 1) < 3 && can_buy(1)) {
        return true;
    }
    if free_cells(role) < FEW_CELLS && s.bag.iter().any(is_junk) {
        return true;
    }
    let broken = |i: &&ItemInstance| i.can_be_repaired() && i.durability * 5 < i.max_durability;
    s.equipped.iter().flatten().filter(broken).any(|i| i.repair_price(world.repair_params) <= s.cash / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_that_lead_to_a_shop_are_found() {
        let code = "function main()\n Say(\"a\",2,\"Giao dich/yes\",\"Khac/more\")\nend;\n\
                    function more()\n Say(\"b\",1,\"x/#gift(1)\")\nend\nfunction gift(n) Sale(97) end\n\
                    function yes()\nSale(30);\nend;\nfunction no()\nend;";
        let menus = shop_menus(code);
        assert_eq!(menus.len(), 2);
        assert_eq!(menus[&30], HashSet::from(["yes".to_string(), "main".into()]));
        assert_eq!(menus[&97], HashSet::from(["gift".to_string(), "more".into(), "main".into()]));
    }
}
