//! Thin stall (bay sap) bridge for simbots (M2b).
//!
//! Enforces `OptionFilter` before listing or selling any item, places stalls
//! with `min_spacing` anti-overlap inside configured anchors, and appends every
//! completed sale to `data/simbot/ledger.jsonl`.

use std::collections::HashMap;

use jx_role::ItemData;
use jx_simbot::{
    pick_greeting, pick_stall_position, LedgerEntry, LedgerKind, OptionFilter, SimbotStore,
    StallAnchor,
};

/// One active item listed on a bot's stall.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StallListing {
    pub item: ItemData,
    pub price: i32,
}

/// Active stall state owned by one bot.
#[derive(Clone, Debug)]
pub struct BotStall {
    pub bot_name: String,
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub greeting: String,
    pub listings: Vec<StallListing>,
}

/// Narrow interface binding simbot stalls to `gameserver`'s core stall protocol
/// (implemented by `VirtualStallManager` until core player stalls are wired).
pub trait StallBridge {
    fn open_stall(
        &mut self,
        bot_name: &str,
        anchor: &StallAnchor,
        greetings: &[String],
        seed: u32,
    ) -> Option<(i32, i32, i32)>;
    fn list_item(
        &mut self,
        bot_name: &str,
        item: ItemData,
        price: i32,
        filter: &OptionFilter,
    ) -> Result<(), &'static str>;
    fn close_stall(&mut self, bot_name: &str);
    fn browse(&self, bot_name: &str) -> Option<&BotStall>;
    fn buy_item(
        &mut self,
        bot_name: &str,
        buyer_name: &str,
        item_uid: u32,
        ts: u64,
        filter: &OptionFilter,
        store: &dyn SimbotStore,
    ) -> Result<(ItemData, i32), &'static str>;
}

/// Default in-memory stall registry enforcing `OptionFilter` and ledger logging.
#[derive(Default)]
pub struct VirtualStallManager {
    pub stalls: HashMap<String, BotStall>,
}

impl VirtualStallManager {
    pub fn occupied_coords(&self) -> Vec<(i32, i32, i32)> {
        self.stalls.values().map(|s| (s.world, s.x, s.y)).collect()
    }
}

impl StallBridge for VirtualStallManager {
    fn open_stall(
        &mut self,
        bot_name: &str,
        anchor: &StallAnchor,
        greetings: &[String],
        seed: u32,
    ) -> Option<(i32, i32, i32)> {
        let occupied = self.occupied_coords();
        let (world, x, y) = pick_stall_position(anchor, &occupied, seed)?;
        let greeting = pick_greeting(greetings, seed);
        self.stalls.insert(
            bot_name.to_string(),
            BotStall {
                bot_name: bot_name.to_string(),
                world,
                x,
                y,
                greeting,
                listings: Vec::new(),
            },
        );
        Some((world, x, y))
    }

    fn list_item(
        &mut self,
        bot_name: &str,
        item: ItemData,
        price: i32,
        filter: &OptionFilter,
    ) -> Result<(), &'static str> {
        if price < 0 {
            return Err("invalid_price");
        }
        if crate::simbot::bot_card::is_bot_bound_data(&item) {
            return Err("bound_item");
        }
        if filter.is_item_blocked(&item) {
            return Err("blocked_option");
        }
        let stall = self.stalls.get_mut(bot_name).ok_or("stall_not_open")?;
        stall.listings.push(StallListing { item, price });
        Ok(())
    }

    fn close_stall(&mut self, bot_name: &str) {
        self.stalls.remove(bot_name);
    }

    fn browse(&self, bot_name: &str) -> Option<&BotStall> {
        self.stalls.get(bot_name)
    }

    fn buy_item(
        &mut self,
        bot_name: &str,
        buyer_name: &str,
        item_uid: u32,
        ts: u64,
        filter: &OptionFilter,
        store: &dyn SimbotStore,
    ) -> Result<(ItemData, i32), &'static str> {
        let stall = self.stalls.get_mut(bot_name).ok_or("stall_not_open")?;
        let idx = stall
            .listings
            .iter()
            .position(|l| l.item.uid == item_uid)
            .ok_or("item_not_found")?;
        if filter.is_item_blocked(&stall.listings[idx].item) {
            return Err("blocked_option");
        }
        let listing = stall.listings.remove(idx);
        let entry = LedgerEntry {
            ts,
            bot: bot_name.to_string(),
            player: buyer_name.to_string(),
            kind: LedgerKind::StallSale,
            silver_delta: listing.price as i64,
            items: vec![listing.item.name.clone()],
        };
        let _ = store.append_ledger(&entry);
        Ok((listing.item, listing.price))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use jx_role::MagicLineData;
    use jx_simbot::{BlockedOptionRule, FileSimbotStore};

    fn sample_item(uid: u32, name: &str, attr_id: u16, val: i32) -> ItemData {
        ItemData {
            uid,
            name: name.into(),
            genre: 0,
            count: 1,
            detail: 0,
            particular: 1,
            series: 0,
            level: 5,
            req_level: 10,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 0,
            price: 1000,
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
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 1000,
            magic: vec![MagicLineData {
                attr_id,
                val,
                param3: 0,
            }],
        }
    }

    #[test]
    fn stall_blocks_god_option_and_logs_sales_to_ledger() {
        let mut dir = PathBuf::from(std::env::temp_dir());
        dir.push(format!(
            "jx-simbot-stall-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = FileSimbotStore::new(&dir);
        let filter = OptionFilter::new(vec![BlockedOptionRule {
            magic_id: 114,
            name: "all_resists".into(),
            min_value: 20,
        }]);
        let anchor = StallAnchor {
            world: 53,
            x: 1620,
            y: 3220,
            radius: 180,
            min_spacing: 48,
        };
        let greetings = vec!["Ban do ngon gia mem!".to_string()];

        let mut mgr = VirtualStallManager::default();
        let p1 = mgr.open_stall("Bot1", &anchor, &greetings, 1).unwrap();
        let p2 = mgr.open_stall("Bot2", &anchor, &greetings, 2).unwrap();
        assert_eq!(p1.0, 53);
        assert_eq!(p2.0, 53);
        let dist = ((p1.1 - p2.1) as f64).hypot((p1.2 - p2.2) as f64);
        assert!(dist + 1e-6 >= anchor.min_spacing as f64);

        let good_item = sample_item(1, "Nhan Khang 25", 114, 25);
        assert_eq!(
            mgr.list_item("Bot1", good_item, 100_000, &filter),
            Err("blocked_option")
        );

        let ok_item = sample_item(2, "Nhan Thuong", 114, 10);
        mgr.list_item("Bot1", ok_item, 50_000, &filter).unwrap();

        let (bought, price) = mgr
            .buy_item("Bot1", "PlayerA", 2, 1234, &filter, &store)
            .unwrap();
        assert_eq!(bought.uid, 2);
        assert_eq!(price, 50_000);

        let ledger = store.read_ledger().unwrap();
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger[0].kind, LedgerKind::StallSale);
        assert_eq!(ledger[0].silver_delta, 50_000);
        assert_eq!(ledger[0].player, "PlayerA");

        let _ = fs::remove_dir_all(&dir);
    }
}
