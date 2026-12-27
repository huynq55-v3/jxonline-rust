//! Lightweight SHXT simbot addon crate.
//!
//! Holds pure configuration, separate JSON/JSONL persistence (`SimbotStore`),
//! and bot data models isolated from `gameserver` and `goddess`.

pub mod chat;
pub mod chatter;
pub mod config;
pub mod economy;
pub mod events;
pub mod lod;
pub mod model;
pub mod schedule;
pub mod store;

pub use chat::{ChatContext, ChatVars, TemplateChatEngine};
pub use chatter::{ChatEventsConfig, EventChat, News};
pub use config::{
    ActivitiesConfig, ArchetypeConfig, BlockedOptionRule, ConfigError, DaTauConfig, EconomyConfig,
    GoldenBossConfig, PldConfig, QuestsConfig, SimbotConfig, StallAnchor, StallCatalogItem, StallsConfig,
    TongKimConfig, TrainMapBand,
};
pub use economy::{
    pick_greeting, pick_stall_position, price_with_variance, EconomyPolicy, OptionFilter,
    TradeDecision,
};
pub use events::{Event, EventKind, EventLog, EventLogConfig, Reason};
pub use lod::{classify_lod, LodCounts};
pub use model::{
    ActiveQuest, ActivityKind, BotProfile, BotQuests, BotSnapshot, BotStallConfig, GrudgeEntry, LedgerEntry,
    LedgerKind, LodTier, BOTS_SCHEMA_VERSION,
};
pub use schedule::{circadian_target, select_train_map};
pub use store::{utc_day_index, FileSimbotStore, SimbotStore, StoreError};
