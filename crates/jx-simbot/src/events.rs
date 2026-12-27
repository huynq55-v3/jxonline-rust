//! Exact log of what the bots do: `events.jsonl`, one JSON object per line (#658).
//!
//! A thread writes the file. When its queue is full, a line is dropped and counted: a tick never waits.

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
use std::thread::JoinHandle;

use serde::{Deserialize, Serialize};

const QUEUE_LINES: usize = 4096;
/// Lines of each bot that `simbot quest log` can show.
const RECENT_LINES: usize = 20;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    QuestStart,
    Step,
    QuestDone,
    QuestCancel,
    Stuck,
    LevelUp,
    SkillNew,
    RareDrop,
    Death,
    Offline,
}

/// Why something ended. The list is fixed, so the log can be searched.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    PathNotFound,
    NoRoute,
    NoProgress,
    ScriptError,
    UnknownDialog,
    NpcNotFound,
    ShopNotFound,
    NoSilver,
    BagFull,
    TimeLimit,
    TypeOff,
    ScriptRefused,
    DailyLimit,
    Killed,
    Gm,
    Schedule,
    Overload,
    StuckAgain,
}

/// One line of the log.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub ts: u64,
    pub tick: u64,
    pub bot: u32,
    pub name: String,
    pub level: u16,
    pub event: EventKind,
    pub quest: Option<String>,
    pub step: Option<String>,
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub reason: Option<Reason>,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EventLogConfig {
    pub enabled: bool,
    /// The file is rotated before it gets larger than this.
    pub max_bytes: u64,
    /// Old files that stay: `events.1.jsonl` is the newest.
    pub keep_files: u32,
}

impl Default for EventLogConfig {
    fn default() -> Self {
        Self { enabled: true, max_bytes: 50 * 1024 * 1024, keep_files: 5 }
    }
}

pub struct EventLog {
    tx: Option<SyncSender<Event>>,
    writer: Option<JoinHandle<()>>,
    dropped: Arc<AtomicU64>,
    recent: HashMap<u32, VecDeque<Event>>,
}

impl EventLog {
    /// Nothing is created on disk before the first event.
    pub fn start(dir: &Path, cfg: &EventLogConfig) -> Self {
        let mut log = Self { tx: None, writer: None, dropped: Arc::default(), recent: HashMap::new() };
        if cfg.enabled {
            let (tx, rx) = sync_channel(QUEUE_LINES);
            let (dir, cfg) = (dir.to_path_buf(), cfg.clone());
            log.writer = std::thread::Builder::new()
                .name("simbot-events".into())
                .spawn(move || write_all(&rx, &dir, &cfg))
                .ok();
            log.tx = Some(tx);
        }
        log
    }

    pub fn push(&mut self, event: Event) {
        let recent = self.recent.entry(event.bot).or_default();
        if recent.len() == RECENT_LINES {
            recent.pop_front();
        }
        recent.push_back(event.clone());
        if let Some(tx) = &self.tx {
            if let Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) = tx.try_send(event) {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// The last events of a bot, oldest first.
    pub fn recent(&self, bot: u32) -> impl Iterator<Item = &Event> {
        self.recent.get(&bot).into_iter().flatten()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl Drop for EventLog {
    /// Write the lines that still wait.
    fn drop(&mut self) {
        self.tx = None;
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

fn old_file(dir: &Path, n: u32) -> PathBuf {
    dir.join(format!("events.{n}.jsonl"))
}

struct RotatingFile<'a> {
    dir: &'a Path,
    cfg: &'a EventLogConfig,
    file: File,
    bytes: u64,
}

impl<'a> RotatingFile<'a> {
    fn open(dir: &'a Path, cfg: &'a EventLogConfig) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        let file = OpenOptions::new().create(true).append(true).open(dir.join("events.jsonl"))?;
        let bytes = file.metadata()?.len();
        Ok(Self { dir, cfg, file, bytes })
    }

    fn write(&mut self, line: &str) -> std::io::Result<()> {
        let len = line.len() as u64;
        if self.bytes > 0 && self.bytes + len > self.cfg.max_bytes {
            self.rotate()?;
        }
        self.file.write_all(line.as_bytes())?;
        self.bytes += len;
        Ok(())
    }

    fn rotate(&mut self) -> std::io::Result<()> {
        let current = self.dir.join("events.jsonl");
        if self.cfg.keep_files == 0 {
            fs::remove_file(&current)?;
        } else {
            for n in (1..self.cfg.keep_files).rev() {
                let from = old_file(self.dir, n);
                if from.exists() {
                    fs::rename(from, old_file(self.dir, n + 1))?;
                }
            }
            fs::rename(&current, old_file(self.dir, 1))?;
        }
        *self = Self::open(self.dir, self.cfg)?;
        Ok(())
    }
}

fn write_all(rx: &Receiver<Event>, dir: &Path, cfg: &EventLogConfig) {
    let mut out: Option<RotatingFile> = None;
    let mut warned = false;
    for event in rx {
        let Ok(mut line) = serde_json::to_string(&event) else { continue };
        line.push('\n');
        let result = match &mut out {
            Some(file) => file.write(&line),
            None => RotatingFile::open(dir, cfg).and_then(|mut file| {
                let done = file.write(&line);
                out = Some(file);
                done
            }),
        };
        if let Err(err) = result {
            out = None;
            if !warned {
                eprintln!("simbot: cannot write events.jsonl: {err}");
                warned = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jx-simbot-events-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn event(tick: u64) -> Event {
        Event {
            ts: 1,
            tick,
            bot: 3,
            name: "Tiểu \"Phong\"".into(),
            level: 20,
            event: EventKind::Stuck,
            quest: Some("da_tau".into()),
            step: None,
            world: 53,
            x: 1,
            y: 2,
            reason: Some(Reason::PathNotFound),
            detail: "dòng 1\ndòng 2".into(),
        }
    }

    #[test]
    fn every_line_is_json_with_all_fields() {
        let dir = dir("json");
        let mut log = EventLog::start(&dir, &EventLogConfig::default());
        assert!(!dir.exists());
        (0..30).for_each(|t| log.push(event(t)));
        assert_eq!(log.recent(3).map(|e| e.tick).collect::<Vec<_>>(), (10..30).collect::<Vec<_>>());
        drop(log);
        let text = fs::read_to_string(dir.join("events.jsonl")).unwrap();
        assert_eq!(text.lines().count(), 30);
        for line in text.lines() {
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            for key in ["ts", "tick", "bot", "name", "level", "event", "quest", "step", "world", "x", "y", "reason", "detail"] {
                assert!(v.get(key).is_some(), "{key}: {line}");
            }
            assert_eq!((v["event"].as_str(), v["reason"].as_str()), (Some("stuck"), Some("path_not_found")));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_rotates_and_old_files_are_limited() {
        let dir = dir("rotate");
        let line = serde_json::to_string(&event(100)).unwrap().len() as u64 + 1;
        let cfg = EventLogConfig { max_bytes: line * 3, keep_files: 2, ..Default::default() };
        let mut log = EventLog::start(&dir, &cfg);
        (100..120).for_each(|t| log.push(event(t)));
        drop(log);
        let first = |name: &str| {
            let text = fs::read_to_string(dir.join(name)).unwrap();
            assert!(text.len() as u64 <= cfg.max_bytes);
            serde_json::from_str::<Event>(text.lines().next().unwrap()).unwrap().tick
        };
        assert_eq!((first("events.jsonl"), first("events.1.jsonl"), first("events.2.jsonl")), (118, 115, 112));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_full_queue_drops_lines_and_never_waits() {
        // A queue that nobody reads.
        let (tx, _rx) = sync_channel(5);
        let mut log = EventLog { tx: Some(tx), writer: None, dropped: Arc::default(), recent: HashMap::new() };
        let start = std::time::Instant::now();
        (0..1000).for_each(|t| log.push(event(t)));
        assert!(start.elapsed().as_millis() < 500);
        assert_eq!(log.dropped(), 995);
    }
}
