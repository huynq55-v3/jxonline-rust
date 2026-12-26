//! Simbot trading, bargaining, 5% scam confirmation, grudge memory, and ledger (M3b).
//!
//! Always evaluates `GrudgeEntry` -> `OptionFilter` -> daily outflow caps -> `scam_roll`.
//! Every completed transfer (normal or scammed) writes one line to `ledger.jsonl`.

use jx_role::ItemData;
use jx_simbot::{
    BotProfile, BotSnapshot, ChatContext, ChatVars, EconomyConfig, EconomyPolicy, LedgerEntry,
    LedgerKind, OptionFilter, SimbotStore, TemplateChatEngine, TradeDecision,
};

/// Outcome returned after evaluating a real player's trade confirmation with a bot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BotTradeOutcome {
    pub decision: TradeDecision,
    pub chat_line: Option<String>,
}

/// Evaluate a final trade between `profile` (bot) and `player_name`.
/// Reuses `checked_add_cash` compatibility and guarantees `OptionFilter` and daily
/// caps cannot be bypassed by `scam_confirm_chance`.
pub fn evaluate_and_record_trade(
    profile: &mut BotProfile,
    snapshot_global_daily_out: &mut i64,
    player_name: &str,
    agreed_price: i32,
    offered_cash: i32,
    bot_offered_items: &[ItemData],
    cfg: &EconomyConfig,
    filter: &OptionFilter,
    scam_roll: f64,
    now_unix: u64,
    store: &dyn SimbotStore,
) -> BotTradeOutcome {
    let policy = EconomyPolicy::from(cfg);
    let has_grudge = profile.has_active_grudge(player_name, now_unix);
    let blocked = bot_offered_items
        .iter()
        .any(|it| crate::simbot::bot_card::is_bot_bound_data(it) || filter.is_item_blocked(it));
    let decision = policy.evaluate_trade(
        agreed_price,
        offered_cash,
        blocked,
        has_grudge,
        profile.daily_silver_out,
        *snapshot_global_daily_out,
        scam_roll,
    );

    let item_names: Vec<String> = bot_offered_items.iter().map(|i| i.name.clone()).collect();
    let chat = TemplateChatEngine::default();
    let vars = ChatVars {
        player: player_name,
        ..Default::default()
    };

    match decision {
        TradeDecision::Accept => {
            let entry = LedgerEntry {
                ts: now_unix,
                bot: profile.name.clone(),
                player: player_name.to_string(),
                kind: LedgerKind::TradeOk,
                silver_delta: offered_cash as i64,
                items: item_names,
            };
            let _ = store.append_ledger(&entry);
            BotTradeOutcome {
                decision,
                chat_line: None,
            }
        }
        TradeDecision::AcceptScammed => {
            let loss = (agreed_price - offered_cash).max(0) as i64;
            profile.daily_silver_out = profile.daily_silver_out.saturating_add(loss);
            *snapshot_global_daily_out = snapshot_global_daily_out.saturating_add(loss);
            profile.add_grudge(player_name.to_string(), now_unix + cfg.grudge_cooldown_secs);

            let entry = LedgerEntry {
                ts: now_unix,
                bot: profile.name.clone(),
                player: player_name.to_string(),
                kind: LedgerKind::TradeScam,
                silver_delta: -loss,
                items: item_names,
            };
            let _ = store.append_ledger(&entry);
            let line = chat.render(ChatContext::Scammed, &vars, profile.bot_id);
            BotTradeOutcome {
                decision,
                chat_line: Some(line),
            }
        }
        _ => BotTradeOutcome {
            decision,
            chat_line: None,
        },
    }
}

/// Convenience helper checking a snapshot-level daily counter directly.
pub fn reset_and_check_caps(snapshot: &mut BotSnapshot, today_day: u32) -> bool {
    snapshot.reset_daily_if_needed(today_day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use jx_role::MagicLineData;
    use jx_simbot::{BlockedOptionRule, FileSimbotStore};

    fn make_item(name: &str, attr_id: u16, val: i32) -> ItemData {
        ItemData {
            uid: 1,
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
    fn scam_hit_logs_grudge_and_blocks_followup_while_option_filter_overrides_scam() {
        let mut dir = PathBuf::from(std::env::temp_dir());
        dir.push(format!(
            "jx-simbot-trade-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = FileSimbotStore::new(&dir);
        let cfg = EconomyConfig {
            scam_confirm_chance: 0.05,
            grudge_cooldown_secs: 3600,
            daily_global_silver_outflow_cap: 1_000_000,
            daily_bot_silver_outflow_cap: 500_000,
            ..Default::default()
        };
        let filter = OptionFilter::new(vec![BlockedOptionRule {
            magic_id: 114,
            name: "all_resists".into(),
            min_value: 20,
        }]);
        let mut bot = BotProfile::new(1, "BotTrade".into(), "dps".into(), "wudang".into());
        let mut global_out = 0i64;

        // 1. Blocked item cannot leak even with scam_confirm_chance = 1.0 and roll = 0.0.
        let mut always_scam = cfg.clone();
        always_scam.scam_confirm_chance = 1.0;
        let god_item = vec![make_item("Nhan Khang 25", 114, 25)];
        let blocked_out = evaluate_and_record_trade(
            &mut bot,
            &mut global_out,
            "PlayerX",
            200_000,
            1_000,
            &god_item,
            &always_scam,
            &filter,
            0.0,
            1000,
            &store,
        );
        assert_eq!(blocked_out.decision, TradeDecision::RejectBlockedOption);
        assert_eq!(global_out, 0);

        // 2. Normal item scammed at roll 0.01 -> logs trade_scam, grudge, and complaint chat.
        let normal_item = vec![make_item("Nhan Thuong", 114, 5)];
        let scam_out = evaluate_and_record_trade(
            &mut bot,
            &mut global_out,
            "Scammer",
            200_000,
            20_000,
            &normal_item,
            &cfg,
            &filter,
            0.01,
            1000,
            &store,
        );
        assert_eq!(scam_out.decision, TradeDecision::AcceptScammed);
        assert!(scam_out.chat_line.is_some());
        assert_eq!(bot.daily_silver_out, 180_000);
        assert_eq!(global_out, 180_000);

        // 3. Follow-up trade from Scammer before cooldown expires is rejected.
        let follow_up = evaluate_and_record_trade(
            &mut bot,
            &mut global_out,
            "Scammer",
            200_000,
            200_000,
            &normal_item,
            &cfg,
            &filter,
            0.99,
            1500,
            &store,
        );
        assert_eq!(follow_up.decision, TradeDecision::RejectGrudge);

        let ledger = store.read_ledger().unwrap();
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger[0].kind, LedgerKind::TradeScam);
        assert_eq!(ledger[0].silver_delta, -180_000);

        let _ = fs::remove_dir_all(&dir);
    }
}
