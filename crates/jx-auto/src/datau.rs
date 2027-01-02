//! Framework-independent Dã Tẩu (`VTautoQuest`) planner shared between Client Auto (`#684`)
//! and Simbot (`#665`).

use serde::{Deserialize, Serialize};

pub const DATAU_DAILY_LIMIT: u16 = 40;
pub const DATAU_REQUIRED_FREE_CELLS: i32 = 5;

/// The 6 Dã Tẩu reward categories in priority configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DaTauRewardKind {
    Exp,
    Item,
    Ore,
    Money,
    ReputeOrLuck,
    Random,
}

impl DaTauRewardKind {
    pub const ALL: [Self; 6] = [
        Self::Exp,
        Self::Item,
        Self::Ore,
        Self::Money,
        Self::ReputeOrLuck,
        Self::Random,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Exp => "Kinh nghiệm",
            Self::Item => "Vật phẩm",
            Self::Ore => "Khoáng thạch",
            Self::Money => "Ngân lượng",
            Self::ReputeOrLuck => "Danh vọng / Phúc duyên",
            Self::Random => "Ngẫu nhiên",
        }
    }
}

/// Map a `Prise` option `(label, icon_id)` from `seasonnpc.lua` (`3=Money`, `4=Exp`,
/// `5=Item/Ore`, `6=Random`, `7=ReputeOrLuck/Cancel`) to [`DaTauRewardKind`].
pub fn classify_prise_option(label: &str, icon_id: u8) -> DaTauRewardKind {
    match icon_id {
        3 => DaTauRewardKind::Money,
        4 => DaTauRewardKind::Exp,
        5 => {
            let lower = label.to_lowercase();
            if lower.contains("khoáng")
                || lower.contains("khoang")
                || lower.contains("huyền tinh")
                || lower.contains("huyen tinh")
                || lower.contains("thủy tinh")
                || lower.contains("thuy tinh")
                || lower.contains("nguyên thạch")
                || lower.contains("nguyen thach")
            {
                DaTauRewardKind::Ore
            } else {
                DaTauRewardKind::Item
            }
        }
        6 => DaTauRewardKind::Random,
        7 => DaTauRewardKind::ReputeOrLuck,
        _ => DaTauRewardKind::Random,
    }
}

/// Choose the index into `options` (from `prise_open`) matching the highest-priority reward.
pub fn choose_prise_option(
    priority: &[DaTauRewardKind; 6],
    options: &[(String, u8)],
) -> Option<usize> {
    if options.is_empty() {
        return None;
    }
    let kinds: Vec<DaTauRewardKind> = options
        .iter()
        .map(|(lbl, ic)| classify_prise_option(lbl, *ic))
        .collect();
    for pref in priority {
        if let Some(idx) = kinds.iter().position(|k| k == pref) {
            return Some(idx);
        }
    }
    Some(0)
}

/// Dã Tẩu quest categories exposed to the planner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DaTauTaskKind {
    BuyItem { price_silver: i32 },
    FindItem {
        has_in_bag: bool,
        is_protected: bool,
        shop_price: Option<i32>,
    },
    ViewItem {
        has_in_bag: bool,
        is_protected: bool,
        shop_price: Option<i32>,
    },
    MapShard { map_id: i32 },
    GainExp,
    ShxtPiece,
    /// Objectives that Auto does not execute directly (repute, luck, PK, TongKim).
    ManualObjective,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DaTauAutoConfig {
    pub enabled: bool,
    /// Per-quest silver budget in vạn (`1` vạn = `10_000` lượng).
    pub budget_van: i32,
    /// Defaults to `false` so canceling never unexpectedly wipes a streak.
    pub auto_cancel: bool,
    /// Defaults to `false`: never turn in Hoàng Kim or filter-protected items.
    pub allow_turnin_protected: bool,
    /// When a quest cannot be completed, fall back to the saved training spot.
    pub fallback_train: bool,
    pub fallback_spot: Option<(i32, i32, i32)>,
    /// Dedicated training spot (`BaiMap`, `BaiX`, `BaiY`) for EXP / SHXT-piece quests.
    pub bai_spot: Option<(i32, i32, i32)>,
    pub reward_priority: [DaTauRewardKind; 6],
}

impl Default for DaTauAutoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            budget_van: 10,
            auto_cancel: false,
            allow_turnin_protected: false,
            fallback_train: true,
            fallback_spot: None,
            bai_spot: None,
            reward_priority: [
                DaTauRewardKind::Exp,
                DaTauRewardKind::Money,
                DaTauRewardKind::Item,
                DaTauRewardKind::Ore,
                DaTauRewardKind::ReputeOrLuck,
                DaTauRewardKind::Random,
            ],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DaTauState {
    pub daily_done: u16,
    pub streak: u32,
    pub free_bag_cells: i32,
    pub player_money: i32,
    pub has_active_quest: bool,
    pub quest_complete: bool,
    pub reward_ready: bool,
    pub quest_kind: Option<DaTauTaskKind>,
    pub cancel_left: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DaTauAction {
    Idle,
    StopDailyLimit,
    WaitBagSpace,
    AcceptQuest,
    BuyQuestItem { cost_silver: i32 },
    TurnInBagItem,
    FarmMapForShard { map_id: i32 },
    TrainForQuest(Option<(i32, i32, i32)>),
    TurnInQuest,
    PickReward(DaTauRewardKind),
    CancelQuest,
    FallbackToTrain(Option<(i32, i32, i32)>),
    PauseUnsupported,
}

/// Choose the highest-priority reward present in `available` (or `Random` if none match).
pub fn pick_reward(
    priority: &[DaTauRewardKind; 6],
    available: &[DaTauRewardKind],
) -> DaTauRewardKind {
    if available.is_empty() {
        return priority[0];
    }
    for pref in priority {
        if available.contains(pref) {
            return *pref;
        }
    }
    available[0]
}

/// Compute the next deterministic step for the Dã Tẩu automation loop.
pub fn plan_datau_step(
    cfg: &DaTauAutoConfig,
    st: &DaTauState,
    available_rewards: &[DaTauRewardKind],
) -> DaTauAction {
    if !cfg.enabled {
        return DaTauAction::Idle;
    }
    if st.daily_done >= DATAU_DAILY_LIMIT {
        return DaTauAction::StopDailyLimit;
    }
    if st.reward_ready {
        if st.free_bag_cells < DATAU_REQUIRED_FREE_CELLS {
            return DaTauAction::WaitBagSpace;
        }
        return DaTauAction::PickReward(pick_reward(&cfg.reward_priority, available_rewards));
    }
    if !st.has_active_quest {
        return DaTauAction::AcceptQuest;
    }
    if st.quest_complete {
        if st.free_bag_cells < DATAU_REQUIRED_FREE_CELLS {
            return DaTauAction::WaitBagSpace;
        }
        return DaTauAction::TurnInQuest;
    }

    let fallback = |cfg: &DaTauAutoConfig, st: &DaTauState| {
        if cfg.auto_cancel && st.cancel_left > 0 {
            DaTauAction::CancelQuest
        } else if cfg.fallback_train {
            DaTauAction::FallbackToTrain(cfg.fallback_spot)
        } else {
            DaTauAction::PauseUnsupported
        }
    };
    let budget = (cfg.budget_van.max(0) as i64).saturating_mul(10_000);

    match st.quest_kind {
        Some(DaTauTaskKind::BuyItem { price_silver }) => {
            if (price_silver as i64) <= budget && (st.player_money as i64) >= (price_silver as i64)
            {
                DaTauAction::BuyQuestItem {
                    cost_silver: price_silver,
                }
            } else {
                fallback(cfg, st)
            }
        }
        Some(DaTauTaskKind::FindItem {
            has_in_bag,
            is_protected,
            shop_price,
        })
        | Some(DaTauTaskKind::ViewItem {
            has_in_bag,
            is_protected,
            shop_price,
        }) => {
            if has_in_bag && (!is_protected || cfg.allow_turnin_protected) {
                DaTauAction::TurnInBagItem
            } else if let Some(price) = shop_price {
                if (price as i64) <= budget && (st.player_money as i64) >= (price as i64) {
                    DaTauAction::BuyQuestItem { cost_silver: price }
                } else {
                    fallback(cfg, st)
                }
            } else {
                fallback(cfg, st)
            }
        }
        Some(DaTauTaskKind::MapShard { map_id }) => DaTauAction::FarmMapForShard { map_id },
        Some(DaTauTaskKind::GainExp) | Some(DaTauTaskKind::ShxtPiece) => {
            DaTauAction::TrainForQuest(cfg.bai_spot.or(cfg.fallback_spot))
        }
        Some(DaTauTaskKind::ManualObjective) | Some(DaTauTaskKind::Other) | None => {
            fallback(cfg, st)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_daily_limit_and_free_bag_cells() {
        let mut cfg = DaTauAutoConfig::default();
        cfg.enabled = true;

        let st_limit = DaTauState {
            daily_done: 40,
            ..Default::default()
        };
        assert_eq!(plan_datau_step(&cfg, &st_limit, &[]), DaTauAction::StopDailyLimit);

        let st_turnin_full = DaTauState {
            daily_done: 5,
            has_active_quest: true,
            quest_complete: true,
            free_bag_cells: 4,
            ..Default::default()
        };
        assert_eq!(plan_datau_step(&cfg, &st_turnin_full, &[]), DaTauAction::WaitBagSpace);

        let st_turnin_ok = DaTauState {
            free_bag_cells: 5,
            ..st_turnin_full
        };
        assert_eq!(plan_datau_step(&cfg, &st_turnin_ok, &[]), DaTauAction::TurnInQuest);
    }

    #[test]
    fn picks_highest_priority_reward() {
        let mut cfg = DaTauAutoConfig::default();
        cfg.enabled = true;
        cfg.reward_priority = [
            DaTauRewardKind::Ore,
            DaTauRewardKind::Item,
            DaTauRewardKind::Exp,
            DaTauRewardKind::Money,
            DaTauRewardKind::ReputeOrLuck,
            DaTauRewardKind::Random,
        ];
        let st = DaTauState {
            reward_ready: true,
            free_bag_cells: 6,
            ..Default::default()
        };
        let avail = [DaTauRewardKind::Money, DaTauRewardKind::Item];
        assert_eq!(
            plan_datau_step(&cfg, &st, &avail),
            DaTauAction::PickReward(DaTauRewardKind::Item)
        );
    }

    #[test]
    fn buy_item_checks_budget_and_falls_back_without_canceling_by_default() {
        let mut cfg = DaTauAutoConfig::default();
        cfg.enabled = true;
        cfg.budget_van = 5; // 50_000 lượng
        cfg.fallback_spot = Some((53, 1200, 1400));

        // Affordable -> buys item
        let st_ok = DaTauState {
            has_active_quest: true,
            quest_kind: Some(DaTauTaskKind::BuyItem { price_silver: 40_000 }),
            player_money: 60_000,
            ..Default::default()
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_ok, &[]),
            DaTauAction::BuyQuestItem { cost_silver: 40_000 }
        );

        // Over budget & auto_cancel=false -> falls back to training spot, does NOT cancel!
        let st_exp = DaTauState {
            has_active_quest: true,
            quest_kind: Some(DaTauTaskKind::BuyItem { price_silver: 80_000 }),
            player_money: 100_000,
            cancel_left: 3,
            ..Default::default()
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_exp, &[]),
            DaTauAction::FallbackToTrain(Some((53, 1200, 1400)))
        );
    }

    #[test]
    fn handles_find_view_map_shard_exp_shxt_and_manual_objectives() {
        let mut cfg = DaTauAutoConfig::default();
        cfg.enabled = true;
        cfg.budget_van = 5;
        cfg.bai_spot = Some((78, 1500, 1600));
        cfg.fallback_spot = Some((53, 1000, 1000));

        // 1. FindItem protected in bag must NOT be turned in without permission
        let st_prot = DaTauState {
            has_active_quest: true,
            quest_kind: Some(DaTauTaskKind::FindItem {
                has_in_bag: true,
                is_protected: true,
                shop_price: None,
            }),
            ..Default::default()
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_prot, &[]),
            DaTauAction::FallbackToTrain(Some((53, 1000, 1000)))
        );

        // Unprotected in bag -> turn in immediately
        let st_ok = DaTauState {
            quest_kind: Some(DaTauTaskKind::ViewItem {
                has_in_bag: true,
                is_protected: false,
                shop_price: None,
            }),
            ..st_prot.clone()
        };
        assert_eq!(plan_datau_step(&cfg, &st_ok, &[]), DaTauAction::TurnInBagItem);

        // Not in bag but available in shop within budget -> buy it
        let st_shop = DaTauState {
            player_money: 30_000,
            quest_kind: Some(DaTauTaskKind::FindItem {
                has_in_bag: false,
                is_protected: false,
                shop_price: Some(25_000),
            }),
            ..st_prot.clone()
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_shop, &[]),
            DaTauAction::BuyQuestItem { cost_silver: 25_000 }
        );

        // 2. MapShard -> travel and farm target map
        let st_shard = DaTauState {
            quest_kind: Some(DaTauTaskKind::MapShard { map_id: 21 }),
            ..st_prot.clone()
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_shard, &[]),
            DaTauAction::FarmMapForShard { map_id: 21 }
        );

        // 3. GainExp & ShxtPiece -> use dedicated bai_spot when configured
        let st_exp = DaTauState {
            quest_kind: Some(DaTauTaskKind::GainExp),
            ..st_prot.clone()
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_exp, &[]),
            DaTauAction::TrainForQuest(Some((78, 1500, 1600)))
        );
        let st_shxt = DaTauState {
            quest_kind: Some(DaTauTaskKind::ShxtPiece),
            ..st_prot.clone()
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_shxt, &[]),
            DaTauAction::TrainForQuest(Some((78, 1500, 1600)))
        );

        // 4. ManualObjective (repute, luck, PK, TongKim) -> fall back to training spot
        let st_manual = DaTauState {
            quest_kind: Some(DaTauTaskKind::ManualObjective),
            ..st_prot
        };
        assert_eq!(
            plan_datau_step(&cfg, &st_manual, &[]),
            DaTauAction::FallbackToTrain(Some((53, 1000, 1000)))
        );
    }

    #[test]
    fn choose_prise_option_maps_seasonnpc_icons_and_respects_priority() {
        let opts = vec![
            ("Nhận được 10000 lượng".to_string(), 3),
            ("Nhận được 50000 kinh nghiệm".to_string(), 4),
            ("Nhận được Huyền Tinh khoáng thạch".to_string(), 5),
        ];
        assert_eq!(classify_prise_option(&opts[0].0, opts[0].1), DaTauRewardKind::Money);
        assert_eq!(classify_prise_option(&opts[1].0, opts[1].1), DaTauRewardKind::Exp);
        assert_eq!(classify_prise_option(&opts[2].0, opts[2].1), DaTauRewardKind::Ore);
        assert_eq!(classify_prise_option("Nhận được Trang bị", 5), DaTauRewardKind::Item);
        assert_eq!(classify_prise_option("Ngẫu nhiên", 6), DaTauRewardKind::Random);
        assert_eq!(classify_prise_option("Cơ hội hủy bỏ", 7), DaTauRewardKind::ReputeOrLuck);

        let prio_ore = [
            DaTauRewardKind::Ore,
            DaTauRewardKind::Exp,
            DaTauRewardKind::Money,
            DaTauRewardKind::Item,
            DaTauRewardKind::ReputeOrLuck,
            DaTauRewardKind::Random,
        ];
        assert_eq!(choose_prise_option(&prio_ore, &opts), Some(2));
        let prio_money = [
            DaTauRewardKind::Money,
            DaTauRewardKind::Item,
            DaTauRewardKind::Ore,
            DaTauRewardKind::Exp,
            DaTauRewardKind::ReputeOrLuck,
            DaTauRewardKind::Random,
        ];
        assert_eq!(choose_prise_option(&prio_money, &opts), Some(0));
        assert_eq!(choose_prise_option(&prio_money, &[]), None);
    }
}
