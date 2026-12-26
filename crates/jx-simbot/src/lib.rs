//! Lightweight SHXT simbot addon crate.
//!
//! Holds pure configuration, separate JSON/JSONL persistence (`SimbotStore`),
//! and bot data models isolated from `gameserver` and `goddess`.

pub mod config;
pub mod model;
pub mod store;

pub use config::{
    ActivitiesConfig, ArchetypeConfig, BlockedOptionRule, ConfigError, EconomyConfig,
    GoldenBossConfig, PldConfig, SimbotConfig, StallAnchor, StallCatalogItem, StallsConfig,
    TongKimConfig, TrainMapBand,
};
pub use model::{
    ActivityKind, BotProfile, BotRuntime, BotSnapshot, BotStallConfig, GrudgeEntry, LedgerEntry,
    LedgerKind, LodTier,
};
pub use store::{utc_day_index, FileSimbotStore, SimbotStore, StoreError};
