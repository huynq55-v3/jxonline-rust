//! Lightweight SHXT simbot addon crate.
//!
//! Holds pure configuration, separate JSON/JSONL persistence (`SimbotStore`),
//! and bot data models isolated from `gameserver` and `goddess`.

pub mod brain;
pub mod chat;
pub mod config;
pub mod economy;
pub mod events;
pub mod lod;
pub mod model;
pub mod schedule;
pub mod store;

pub use brain::{pick_skill, plan_active_tick, plan_background_tick, BotAction, SHXT_MAX_SKILL_TIER};
pub use chat::{ChatContext, ChatVars, TemplateChatEngine};
pub use config::{
    ActivitiesConfig, ArchetypeConfig, BlockedOptionRule, ConfigError, EconomyConfig,
    GoldenBossConfig, PldConfig, SimbotConfig, StallAnchor, StallCatalogItem, StallsConfig,
    TongKimConfig, TrainMapBand,
};
pub use economy::{
    pick_greeting, pick_stall_position, price_with_variance, EconomyPolicy, OptionFilter,
    TradeDecision,
};
pub use events::{Event, EventKind, EventLog, EventLogConfig, Reason};
pub use lod::{classify_lod, should_run_active_slot, should_run_background_tick, LodCounts};
pub use model::{
    ActiveQuest, ActivityKind, BotProfile, BotQuests, BotRuntime, BotSnapshot, BotStallConfig, GrudgeEntry, LedgerEntry,
    LedgerKind, LodTier, BOTS_SCHEMA_VERSION,
};
pub use schedule::{circadian_target, needs_train_trip, select_train_map};
pub use store::{utc_day_index, FileSimbotStore, SimbotStore, StoreError};
