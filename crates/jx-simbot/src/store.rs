//! Separate bot persistence layer behind `SimbotStore`.
//! Default backend stores an atomic JSON snapshot (`bots.json`) and an
//! append-only audit log (`ledger.jsonl`) under `data/simbot/`.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use crate::model::{BotSnapshot, LedgerEntry};

/// Error returned by `SimbotStore` operations.
#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io(e) => write!(f, "simbot store I/O error: {e}"),
            StoreError::Json(e) => write!(f, "simbot store JSON error: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(e: serde_json::Error) -> Self {
        StoreError::Json(e)
    }
}

/// Pluggable persistence backend for simbots (JSON/JSONL in V1, swappable in V2).
pub trait SimbotStore {
    fn load_snapshot(&self) -> Result<BotSnapshot, StoreError>;
    fn save_snapshot(&self, snapshot: &BotSnapshot) -> Result<(), StoreError>;
    fn append_ledger(&self, entry: &LedgerEntry) -> Result<(), StoreError>;
    fn read_ledger(&self) -> Result<Vec<LedgerEntry>, StoreError>;
}

/// File-backed `SimbotStore` using atomic rename for `bots.json` and append-only `ledger.jsonl`.
#[derive(Clone, Debug)]
pub struct FileSimbotStore {
    dir: PathBuf,
}

impl FileSimbotStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn bots_path(&self) -> PathBuf {
        self.dir.join("bots.json")
    }

    pub fn ledger_path(&self) -> PathBuf {
        self.dir.join("ledger.jsonl")
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn ensure_dir(&self) -> Result<(), StoreError> {
        fs::create_dir_all(&self.dir)?;
        Ok(())
    }
}

impl SimbotStore for FileSimbotStore {
    fn load_snapshot(&self) -> Result<BotSnapshot, StoreError> {
        let path = self.bots_path();
        if !path.exists() {
            return Ok(BotSnapshot::default());
        }
        let raw = fs::read_to_string(path)?;
        let snapshot = serde_json::from_str(&raw)?;
        Ok(snapshot)
    }

    fn save_snapshot(&self, snapshot: &BotSnapshot) -> Result<(), StoreError> {
        self.ensure_dir()?;
        let path = self.bots_path();
        let tmp_path = self.dir.join("bots.json.tmp");
        let json = serde_json::to_string_pretty(snapshot)?;
        {
            let mut f = fs::File::create(&tmp_path)?;
            f.write_all(json.as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&tmp_path, &path)?;
        Ok(())
    }

    fn append_ledger(&self, entry: &LedgerEntry) -> Result<(), StoreError> {
        self.ensure_dir()?;
        let path = self.ledger_path();
        let mut line = serde_json::to_string(entry)?;
        line.push('\n');
        let mut f = OpenOptions::new().create(true).append(true).open(path)?;
        f.write_all(line.as_bytes())?;
        f.flush()?;
        Ok(())
    }

    fn read_ledger(&self) -> Result<Vec<LedgerEntry>, StoreError> {
        let path = self.ledger_path();
        if !path.exists() {
            return Ok(Vec::new());
        }
        let file = fs::File::open(path)?;
        let reader = BufReader::new(file);
        let mut out = Vec::new();
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            out.push(serde_json::from_str(&line)?);
        }
        Ok(out)
    }
}

/// Convert a Unix timestamp (seconds) into a monotonic UTC day index for daily cap resets.
pub fn utc_day_index(unix_secs: u64) -> u32 {
    (unix_secs / 86_400) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ActivityKind, BotProfile, BotStallConfig, LedgerKind};
    use jx_role::SkillData;

    fn temp_store_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "jx-simbot-store-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        dir
    }

    #[test]
    fn snapshot_round_trip_atomic_save() {
        let dir = temp_store_dir("roundtrip");
        let store = FileSimbotStore::new(&dir);

        // Missing file returns empty default snapshot without creating directory.
        let empty = store.load_snapshot().unwrap();
        assert!(empty.bots.is_empty());
        assert!(!dir.exists());

        let mut bot = BotProfile::new(7, "TieuLong".into(), "nga_mi_buff".into(), "emei".into());
        bot.level = 85;
        bot.exp = 123_456;
        bot.cash = 999_000;
        bot.state = ActivityKind::Stall;
        bot.skills.push(SkillData {
            id: 80,
            level: 20,
            exp: 0,
        });
        bot.home_stall = Some(BotStallConfig {
            world: 53,
            x: 1620,
            y: 3220,
            greeting: "Ban do ngon gia mem!".into(),
        });
        bot.add_grudge("Acc1".into(), 9999);

        let snap = BotSnapshot {
            schema_version: 1,
            daily_reset_day: 20_000,
            global_daily_silver_out: 500_000,
            bots: vec![bot],
        };
        store.save_snapshot(&snap).unwrap();
        assert!(!dir.join("bots.json.tmp").exists());
        assert!(store.bots_path().exists());

        let loaded = store.load_snapshot().unwrap();
        assert_eq!(loaded, snap);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ledger_appends_one_json_line_per_entry() {
        let dir = temp_store_dir("ledger");
        let store = FileSimbotStore::new(&dir);

        let e1 = LedgerEntry {
            ts: 100,
            bot: "TieuLong".into(),
            player: "Acc1".into(),
            kind: LedgerKind::TradeScam,
            silver_delta: -500_000,
            items: vec!["Kiem Go".into()],
        };
        let e2 = LedgerEntry {
            ts: 101,
            bot: "TieuLong".into(),
            player: "Acc2".into(),
            kind: LedgerKind::StallSale,
            silver_delta: 80_000,
            items: vec!["Binh Mau".into()],
        };
        store.append_ledger(&e1).unwrap();
        store.append_ledger(&e2).unwrap();

        let raw = fs::read_to_string(store.ledger_path()).unwrap();
        assert_eq!(raw.lines().count(), 2);

        let parsed = store.read_ledger().unwrap();
        assert_eq!(parsed, vec![e1, e2]);

        let _ = fs::remove_dir_all(&dir);
    }
}
