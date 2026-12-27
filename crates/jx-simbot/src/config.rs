//! Configuration schema, defaults, validation, and hot-reload for the simbot addon.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::chatter::ChatEventsConfig;
use crate::events::EventLogConfig;

/// Validation or I/O error returned when loading or validating simbot configuration.
#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "config I/O error: {e}"),
            ConfigError::Json(e) => write!(f, "config JSON error: {e}"),
            ConfigError::Invalid(msg) => write!(f, "invalid config: {msg}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(e: std::io::Error) -> Self {
        ConfigError::Io(e)
    }
}

impl From<serde_json::Error> for ConfigError {
    fn from(e: serde_json::Error) -> Self {
        ConfigError::Json(e)
    }
}

/// Top-level `data/simbot/config.json` schema.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SimbotConfig {
    pub enabled: bool,
    pub data_dir: PathBuf,
    pub target_online: usize,
    pub online_min: usize,
    pub online_max: usize,
    pub circadian_waves: bool,
    /// Ticks between two decisions of a bot on a map with a player.
    pub active_decision_ticks: u64,
    /// The same on a map without players.
    pub background_decision_ticks: u64,
    pub save_interval_ticks: u64,
    /// When the bots need more milliseconds per tick than this, some go offline. 0 = no limit.
    pub overload_ms: f64,
    /// A bot in a PK mode may attack a monster that fights another player.
    pub allow_ks_in_pk: bool,
    pub event_log: EventLogConfig,
    pub chat_events: ChatEventsConfig,
    pub quests: QuestsConfig,
    pub economy: EconomyConfig,
    pub train_maps: Vec<TrainMapBand>,
    pub stalls: StallsConfig,
    pub activities: ActivitiesConfig,
    pub archetypes: Vec<ArchetypeConfig>,
}

impl Default for SimbotConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            data_dir: PathBuf::from("data/simbot"),
            target_online: 150,
            online_min: 40,
            online_max: 300,
            circadian_waves: true,
            active_decision_ticks: 2,
            background_decision_ticks: 9,
            save_interval_ticks: 5400,
            overload_ms: 25.0,
            allow_ks_in_pk: false,
            event_log: EventLogConfig::default(),
            chat_events: ChatEventsConfig::default(),
            quests: QuestsConfig::default(),
            economy: EconomyConfig::default(),
            train_maps: Vec::new(),
            stalls: StallsConfig::default(),
            activities: ActivitiesConfig::default(),
            archetypes: Vec::new(),
        }
    }
}

impl SimbotConfig {
    /// Load config from disk and validate invariants.
    /// Missing fields inherit defaults via `#[serde(default)]`.
    pub fn load_from_path(path: &Path) -> Result<Self, ConfigError> {
        let raw = fs::read_to_string(path)?;
        Self::from_json_str(&raw)
    }

    /// Parse config from a JSON string and validate invariants.
    pub fn from_json_str(raw: &str) -> Result<Self, ConfigError> {
        let cfg: Self = serde_json::from_str(raw)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Load config if the file exists; return disabled default config when absent.
    pub fn load_or_default_disabled(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        Self::load_from_path(path)
    }

    /// Hot-reload from `path`, keeping the previous config untouched on error.
    pub fn reload_from_path(&mut self, path: &Path) -> Result<(), ConfigError> {
        let next = Self::load_from_path(path)?;
        *self = next;
        Ok(())
    }

    /// Validate bounds and safety invariants.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.online_min > self.online_max {
            return Err(ConfigError::Invalid(format!(
                "online_min ({}) cannot exceed online_max ({})",
                self.online_min, self.online_max
            )));
        }
        if self.target_online < self.online_min || self.target_online > self.online_max {
            return Err(ConfigError::Invalid(format!(
                "target_online ({}) must be within [online_min={}, online_max={}]",
                self.target_online, self.online_min, self.online_max
            )));
        }
        if self.active_decision_ticks == 0 || self.background_decision_ticks == 0 {
            return Err(ConfigError::Invalid(
                "active_decision_ticks and background_decision_ticks must be > 0".to_string(),
            ));
        }
        if self.save_interval_ticks == 0 {
            return Err(ConfigError::Invalid(
                "save_interval_ticks must be > 0".to_string(),
            ));
        }
        if !self.overload_ms.is_finite() || self.overload_ms < 0.0 {
            return Err(ConfigError::Invalid(format!(
                "overload_ms ({}) must be finite and >= 0",
                self.overload_ms
            )));
        }
        if self.quests.stuck_minutes == 0 || self.quests.da_tau.types.iter().any(|t| !(1..=6).contains(t)) {
            return Err(ConfigError::Invalid("quests.stuck_minutes must be > 0 and quests.da_tau.types within 1..=6".to_string()));
        }
        self.economy.validate()?;
        for band in &self.train_maps {
            band.validate()?;
        }
        self.stalls.validate()?;
        Ok(())
    }
}

/// Real quests that bots do by themselves. The Lua scripts still decide who may take a quest.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct QuestsConfig {
    pub enabled: bool,
    /// Bots with a quest at the same time.
    pub max_concurrent: usize,
    /// A bot without progress for this time is stuck.
    pub stuck_minutes: u64,
    /// A stuck bot leaves the quest alone for this time.
    pub wait_hours: u64,
    /// A bot that is stuck again while it trains is offline for this time.
    pub offline_minutes: u64,
    pub da_tau: DaTauConfig,
}

impl Default for QuestsConfig {
    fn default() -> Self {
        Self { enabled: true, max_concurrent: 30, stuck_minutes: 10, wait_hours: 6, offline_minutes: 60, da_tau: DaTauConfig::default() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DaTauConfig {
    pub enabled: bool,
    pub min_level: u16,
    /// Silver that a bot needs to start.
    pub min_cash: i32,
    /// Tasks of one bot on one day, with those that it gave back.
    pub daily_max: u32,
    /// A bot gives a task back after this time.
    pub limit_minutes: u64,
    /// 1 buy, 2 find, 3 show an item, 4 maps, 5 EXP, 6 fragments. Other types are given back.
    pub types: Vec<u8>,
}

impl Default for DaTauConfig {
    fn default() -> Self {
        Self { enabled: true, min_level: 20, min_cash: 5000, daily_max: 20, limit_minutes: 45, types: vec![1, 2, 3, 4, 5, 6] }
    }
}

/// Economy, bargaining, scam confirmation, grudge, and option-blocking rules.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EconomyConfig {
    pub scam_confirm_chance: f64,
    pub scam_max_discount_ratio: f64,
    pub grudge_cooldown_secs: u64,
    pub daily_global_silver_outflow_cap: i64,
    pub daily_bot_silver_outflow_cap: i64,
    pub bargain_min_ratio: f64,
    pub bargain_max_rounds: u8,
    pub blocked_options: Vec<BlockedOptionRule>,
}

impl Default for EconomyConfig {
    fn default() -> Self {
        Self {
            scam_confirm_chance: 0.05,
            scam_max_discount_ratio: 0.90,
            grudge_cooldown_secs: 3600,
            daily_global_silver_outflow_cap: 50_000_000,
            daily_bot_silver_outflow_cap: 2_000_000,
            bargain_min_ratio: 0.80,
            bargain_max_rounds: 3,
            blocked_options: Vec::new(),
        }
    }
}

impl EconomyConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !(0.0..=1.0).contains(&self.scam_confirm_chance) || !self.scam_confirm_chance.is_finite()
        {
            return Err(ConfigError::Invalid(format!(
                "economy.scam_confirm_chance ({}) must be within 0.0..=1.0",
                self.scam_confirm_chance
            )));
        }
        if !(0.0..=1.0).contains(&self.scam_max_discount_ratio)
            || !self.scam_max_discount_ratio.is_finite()
        {
            return Err(ConfigError::Invalid(format!(
                "economy.scam_max_discount_ratio ({}) must be within 0.0..=1.0",
                self.scam_max_discount_ratio
            )));
        }
        if !(0.0..=1.0).contains(&self.bargain_min_ratio) || !self.bargain_min_ratio.is_finite() {
            return Err(ConfigError::Invalid(format!(
                "economy.bargain_min_ratio ({}) must be within 0.0..=1.0",
                self.bargain_min_ratio
            )));
        }
        if self.daily_global_silver_outflow_cap < 0 {
            return Err(ConfigError::Invalid(
                "economy.daily_global_silver_outflow_cap must be >= 0".to_string(),
            ));
        }
        if self.daily_bot_silver_outflow_cap < 0 {
            return Err(ConfigError::Invalid(
                "economy.daily_bot_silver_outflow_cap must be >= 0".to_string(),
            ));
        }
        if self.daily_bot_silver_outflow_cap > self.daily_global_silver_outflow_cap {
            return Err(ConfigError::Invalid(
                "economy.daily_bot_silver_outflow_cap cannot exceed daily_global_silver_outflow_cap"
                    .to_string(),
            ));
        }
        Ok(())
    }
}

/// Rule blocking an item from stalls or trades if any magic line reaches `min_value`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlockedOptionRule {
    #[serde(default)]
    pub magic_id: u16,
    #[serde(default)]
    pub name: String,
    pub min_value: i32,
}

/// Training area of a level band. `x` and `y` are the coordinates that the scripts give to
/// `NewWorld` (scene units / 32). The bot travels there like a player.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrainMapBand {
    pub min_level: u16,
    pub max_level: u16,
    pub world: i32,
    pub x: i32,
    pub y: i32,
}

impl TrainMapBand {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.min_level == 0 || self.min_level > self.max_level {
            return Err(ConfigError::Invalid(format!(
                "train_maps band [{}, {}] is invalid",
                self.min_level, self.max_level
            )));
        }
        Ok(())
    }
}

/// Stall (bay sap) placement, greetings, and catalog configuration.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StallsConfig {
    pub enabled: bool,
    pub anchors: Vec<StallAnchor>,
    pub default_greetings: Vec<String>,
    pub items: Vec<StallCatalogItem>,
}

impl Default for StallsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            anchors: Vec::new(),
            default_greetings: Vec::new(),
            items: Vec::new(),
        }
    }
}

impl StallsConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        for anchor in &self.anchors {
            if anchor.radius <= 0 || anchor.min_spacing <= 0 {
                return Err(ConfigError::Invalid(format!(
                    "stall anchor at world {} must have radius > 0 and min_spacing > 0",
                    anchor.world
                )));
            }
        }
        for item in &self.items {
            if item.base_price < 0 {
                return Err(ConfigError::Invalid(
                    "stall item base_price must be >= 0".to_string(),
                ));
            }
            if !item.price_variance.is_finite() || item.price_variance < 0.0 {
                return Err(ConfigError::Invalid(
                    "stall item price_variance must be finite and >= 0".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct StallAnchor {
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub min_spacing: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StallCatalogItem {
    pub genre: u8,
    pub detail: u16,
    pub particular: u16,
    pub base_price: i32,
    #[serde(default)]
    pub price_variance: f64,
}

/// SHXT activity toggles (Tong Kim, Phong Lang Do, Golden Boss).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct ActivitiesConfig {
    pub tong_kim: TongKimConfig,
    pub pld: PldConfig,
    pub golden_boss: GoldenBossConfig,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TongKimConfig {
    pub enabled: bool,
    pub tiers: Vec<String>,
    pub auto_balance_vs_players: bool,
    pub max_bots_per_side: usize,
}

impl Default for TongKimConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            tiers: vec!["so".to_string(), "trung".to_string(), "cao".to_string()],
            auto_balance_vs_players: true,
            max_bots_per_side: 30,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PldConfig {
    pub enabled: bool,
    pub max_bots: usize,
}

impl Default for PldConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_bots: 20,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct GoldenBossConfig {
    pub enabled: bool,
    pub minor: bool,
    pub major: bool,
    pub party_size: usize,
}

impl Default for GoldenBossConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            minor: true,
            major: true,
            party_size: 8,
        }
    }
}

/// Faction/build preset driving skill priority and bot role (SHXT <= 9x skills).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArchetypeConfig {
    pub id: String,
    pub faction: String,
    #[serde(default)]
    pub skill_priority: Vec<u16>,
    #[serde(default = "default_role_dps")]
    pub role: String,
}

fn default_role_dps() -> String {
    "dps".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_inherit_defaults() {
        let cfg = SimbotConfig::from_json_str(r#"{"enabled": true}"#).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.target_online, 150);
        assert_eq!(cfg.online_min, 40);
        assert_eq!(cfg.online_max, 300);
        assert_eq!(cfg.economy.scam_confirm_chance, 0.05);
        assert_eq!(cfg.economy.daily_global_silver_outflow_cap, 50_000_000);
        assert_eq!((cfg.active_decision_ticks, cfg.background_decision_ticks), (2, 9));
    }

    #[test]
    fn rejects_invalid_scam_chance_and_negative_caps() {
        let bad_chance = r#"{"economy": {"scam_confirm_chance": 1.2}}"#;
        assert!(SimbotConfig::from_json_str(bad_chance).is_err());

        let neg_chance = r#"{"economy": {"scam_confirm_chance": -0.01}}"#;
        assert!(SimbotConfig::from_json_str(neg_chance).is_err());

        let neg_global = r#"{"economy": {"daily_global_silver_outflow_cap": -100}}"#;
        assert!(SimbotConfig::from_json_str(neg_global).is_err());

        let neg_bot = r#"{"economy": {"daily_bot_silver_outflow_cap": -1}}"#;
        assert!(SimbotConfig::from_json_str(neg_bot).is_err());

        let bot_exceeds_global = r#"{
            "economy": {
                "daily_global_silver_outflow_cap": 1000,
                "daily_bot_silver_outflow_cap": 2000
            }
        }"#;
        assert!(SimbotConfig::from_json_str(bot_exceeds_global).is_err());
    }

    #[test]
    fn rejects_invalid_online_bounds_and_intervals() {
        let bad_bounds = r#"{"online_min": 100, "online_max": 50, "target_online": 75}"#;
        assert!(SimbotConfig::from_json_str(bad_bounds).is_err());

        let out_of_range = r#"{"online_min": 10, "online_max": 20, "target_online": 30}"#;
        assert!(SimbotConfig::from_json_str(out_of_range).is_err());

        let zero_lod = r#"{"background_decision_ticks": 0}"#;
        assert!(SimbotConfig::from_json_str(zero_lod).is_err());
    }

    #[test]
    fn load_or_default_disabled_when_file_missing() {
        let missing = Path::new("/tmp/jx-simbot-definitely-does-not-exist.json");
        let cfg = SimbotConfig::load_or_default_disabled(missing).unwrap();
        assert!(!cfg.enabled);
    }

    #[test]
    fn example_config_file_parses_and_validates() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/simbot/config.example.json");
        let cfg = SimbotConfig::load_from_path(&path).unwrap();
        assert!(!cfg.enabled);
        assert_eq!(cfg.economy.scam_confirm_chance, 0.05);
        assert_eq!(cfg.train_maps.len(), 9);
    }

    #[test]
    fn reload_preserves_previous_config_on_error() {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "jx-simbot-cfg-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        let mut cfg = SimbotConfig::default();
        cfg.enabled = true;
        cfg.target_online = 123;

        fs::write(&path, r#"{"economy": {"scam_confirm_chance": 2.0}}"#).unwrap();
        assert!(cfg.reload_from_path(&path).is_err());
        assert!(cfg.enabled);
        assert_eq!(cfg.target_online, 123);

        fs::write(&path, r#"{"enabled": true, "target_online": 88}"#).unwrap();
        cfg.reload_from_path(&path).unwrap();
        assert_eq!(cfg.target_online, 88);

        let _ = fs::remove_dir_all(&dir);
    }
}
