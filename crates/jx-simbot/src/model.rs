//! Core persistent and runtime data models for simbots.
//! Reuses `ItemData` and `SkillData` directly from `jx-role`.

use std::collections::BTreeMap;

use jx_role::{RoleData, SkillData};
use serde::{Deserialize, Serialize};

/// Simulation fidelity tier assigned per bot based on real-player presence.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LodTier {
    /// Shares a map with at least one real player.
    Active,
    /// Online in a map with no real players; uses coarse periodic ticks.
    Background,
    /// Offline in `bots.json`; consumes no `World` memory.
    #[default]
    Parked,
}

/// High-level FSM state / activity for a bot.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    #[default]
    IdleTown,
    Training,
    Stall,
    Party,
    TongKim,
    Pld,
    GoldenBoss,
    Trading,
}

/// Per-bot grudge recorded when a player scams the bot.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GrudgeEntry {
    pub player_name: String,
    pub expires_unix: u64,
}

impl GrudgeEntry {
    pub fn is_active(&self, now_unix: u64) -> bool {
        now_unix < self.expires_unix
    }
}

/// Optional stall configuration pinned to a specific bot.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotStallConfig {
    pub world: i32,
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub greeting: String,
}

fn first_level() -> u16 {
    1
}

/// The quest that a bot does now.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveQuest {
    pub id: String,
    #[serde(default)]
    pub step: String,
    pub started_unix: u64,
}

/// Quest plans of a bot. The quest variables themselves are in `RoleData::tasks`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct BotQuests {
    pub active: Option<ActiveQuest>,
    /// Quest ID -> Unix time until which the bot leaves it alone.
    pub wait_until: BTreeMap<String, u64>,
    /// Counters of today, for example `da_tau.done`.
    pub today: BTreeMap<String, u32>,
}

/// Persistent bot record stored inside `data/simbot/bots.json`.
/// Completely isolated from `goddess`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotProfile {
    pub bot_id: u32,
    pub name: String,
    pub archetype: String,
    /// Faction that the bot gets when its character is created.
    pub faction: String,
    /// The whole character, in the save format of a player. `None` until it is created.
    #[serde(default)]
    pub role: Option<Box<RoleData>>,
    #[serde(default)]
    pub quests: BotQuests,
    // Copies of the live character for decisions and GM commands. Files of version 1 have only
    // these; version 2 does not write them.
    #[serde(default = "first_level", skip_serializing)]
    pub level: u16,
    #[serde(default, skip_serializing)]
    pub exp: u64,
    #[serde(default, skip_serializing)]
    pub cash: i32,
    #[serde(default, skip_serializing)]
    pub world: i32,
    #[serde(default, skip_serializing)]
    pub x: i32,
    #[serde(default, skip_serializing)]
    pub y: i32,
    #[serde(default, skip_serializing)]
    pub skills: Vec<SkillData>,
    #[serde(default)]
    pub home_stall: Option<BotStallConfig>,
    #[serde(default)]
    pub state: ActivityKind,
    #[serde(default)]
    pub grudges: Vec<GrudgeEntry>,
    #[serde(default)]
    pub daily_silver_out: i64,
    #[serde(default)]
    pub daily_reset_day: u32,
}

impl BotProfile {
    /// Create a fresh bot profile starting at level 1.
    pub fn new(bot_id: u32, name: String, archetype: String, faction: String) -> Self {
        Self {
            bot_id,
            name,
            archetype,
            faction,
            role: None,
            quests: BotQuests::default(),
            level: 1,
            exp: 0,
            cash: 0,
            world: 53,
            x: 1600,
            y: 3200,
            skills: Vec::new(),
            home_stall: None,
            state: ActivityKind::IdleTown,
            grudges: Vec::new(),
            daily_silver_out: 0,
            daily_reset_day: 0,
        }
    }

    /// Save the character and refresh the copies.
    pub fn set_role(&mut self, role: RoleData) {
        self.role = Some(Box::new(role));
        self.read_role();
    }

    /// Fill the copies from the saved character.
    pub fn read_role(&mut self) {
        let Some(r) = &self.role else { return };
        self.level = r.level.max(1) as u16;
        self.exp = r.exp.max(0) as u64;
        self.cash = r.cash;
        (self.world, self.x, self.y) = (r.world, r.x, r.y);
        self.skills = r.skills.clone();
    }

    /// Drop expired grudges and return whether `player_name` is currently blocked.
    pub fn has_active_grudge(&mut self, player_name: &str, now_unix: u64) -> bool {
        self.grudges.retain(|g| g.is_active(now_unix));
        self.grudges.iter().any(|g| g.player_name == player_name)
    }

    /// Record or extend a grudge against `player_name`.
    pub fn add_grudge(&mut self, player_name: String, expires_unix: u64) {
        if let Some(existing) = self
            .grudges
            .iter_mut()
            .find(|g| g.player_name == player_name)
        {
            existing.expires_unix = existing.expires_unix.max(expires_unix);
        } else {
            self.grudges.push(GrudgeEntry {
                player_name,
                expires_unix,
            });
        }
    }

    /// Reset per-bot daily silver outflow counter when `today_day` advances.
    pub fn reset_daily_if_needed(&mut self, today_day: u32) -> bool {
        if self.daily_reset_day != today_day {
            self.daily_silver_out = 0;
            self.quests.today.clear();
            self.daily_reset_day = today_day;
            return true;
        }
        false
    }
}

/// Ephemeral runtime state for a spawned bot (not persisted to `bots.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotRuntime {
    pub bot_id: u32,
    pub lod: LodTier,
    pub last_tick: u64,
    pub last_background_tick: u64,
    pub last_chat_tick: u64,
}

/// Append-only economy audit record written to `data/simbot/ledger.jsonl`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LedgerEntry {
    pub ts: u64,
    pub bot: String,
    pub player: String,
    pub kind: LedgerKind,
    pub silver_delta: i64,
    #[serde(default)]
    pub items: Vec<String>,
}

/// Category of bot-to-player economy transfer.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LedgerKind {
    TradeOk,
    TradeScam,
    StallSale,
}

/// Root snapshot stored in `data/simbot/bots.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotSnapshot {
    #[serde(default = "first_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub daily_reset_day: u32,
    #[serde(default)]
    pub global_daily_silver_out: i64,
    #[serde(default)]
    pub bots: Vec<BotProfile>,
}

/// Version of `bots.json`. Version 2 saves a whole character for each bot.
pub const BOTS_SCHEMA_VERSION: u32 = 2;

fn first_schema_version() -> u32 {
    1
}

impl Default for BotSnapshot {
    fn default() -> Self {
        Self {
            schema_version: BOTS_SCHEMA_VERSION,
            daily_reset_day: 0,
            global_daily_silver_out: 0,
            bots: Vec::new(),
        }
    }
}

impl BotSnapshot {
    /// Reset global and per-bot daily counters when `today_day` advances.
    pub fn reset_daily_if_needed(&mut self, today_day: u32) -> bool {
        let mut changed = false;
        if self.daily_reset_day != today_day {
            self.global_daily_silver_out = 0;
            self.daily_reset_day = today_day;
            changed = true;
        }
        for bot in &mut self.bots {
            if bot.reset_daily_if_needed(today_day) {
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grudge_expiry_and_dedup() {
        let mut bot = BotProfile::new(1, "BotA".into(), "nga_mi_buff".into(), "emei".into());
        bot.add_grudge("Scammer".into(), 1000);
        bot.add_grudge("Scammer".into(), 1200);
        assert_eq!(bot.grudges.len(), 1);
        assert!(bot.has_active_grudge("Scammer", 1199));
        assert!(!bot.has_active_grudge("Scammer", 1200));
        assert!(bot.grudges.is_empty());
    }

    #[test]
    fn snapshot_daily_reset_rolls_global_and_bots() {
        let mut bot = BotProfile::new(1, "BotA".into(), "dps".into(), "wudang".into());
        bot.daily_silver_out = 500_000;
        bot.daily_reset_day = 10;
        let mut snap = BotSnapshot {
            schema_version: 1,
            daily_reset_day: 10,
            global_daily_silver_out: 1_500_000,
            bots: vec![bot],
        };

        assert!(!snap.reset_daily_if_needed(10));
        assert_eq!(snap.global_daily_silver_out, 1_500_000);

        assert!(snap.reset_daily_if_needed(11));
        assert_eq!(snap.global_daily_silver_out, 0);
        assert_eq!(snap.daily_reset_day, 11);
        assert_eq!(snap.bots[0].daily_silver_out, 0);
        assert_eq!(snap.bots[0].daily_reset_day, 11);
    }
}
