//! What bots tell on the world channel after something really happened (#668).
//!
//! Only a few lines get through: one line of each bot in 2 minutes and one of all bots in 10
//! seconds. A line that waits too long is dropped; the event log has all events.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::events::{EventKind, Reason};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ChatEventsConfig {
    pub enabled: bool,
    /// Seconds between two lines of one bot.
    pub bot_secs: u64,
    /// Seconds between two lines of all bots.
    pub server_secs: u64,
    /// A line that waits longer is dropped.
    pub expire_secs: u64,
}

impl Default for ChatEventsConfig {
    fn default() -> Self {
        Self { enabled: true, bot_secs: 120, server_secs: 10, expire_secs: 60 }
    }
}

/// Real values for a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News {
    pub level: u16,
    pub cash: i32,
    /// Name of the quest, item or skill.
    pub what: String,
    pub reason: Option<Reason>,
}

const TICKS: u64 = 18;

const QUEST_START: &[&str] = &[
    "Lên {level} rồi, dư {cash} lượng, đi làm {what} đây!",
    "Nhận {what} rồi, ai làm chung không anh em?",
    "Hôm nay cày {what}, chúc mọi người may mắn nha!",
    "Vừa nhận {what} xong, đi làm luôn cho nóng!",
    "Cấp {level} làm {what} chắc cũng ổn nhỉ?",
];
const QUEST_DONE: &[&str] = &[
    "Xong {what} rồi, nhẹ cả người!",
    "Trả {what} xong, đi luyện tiếp thôi anh em!",
    "Hoàn thành {what}, giờ còn {cash} lượng trong túi!",
    "{what} xong cái rẹt, dễ hơn mình tưởng!",
    "Cuối cùng cũng xong {what}, mệt ghê!",
];
const STUCK: &[&str] = &[
    "Kẹt {what} rồi, {reason}, ai chỉ mình với!",
    "Có ai làm được {what} không? Mình {reason} hoài!",
    "Chán ghê, đang làm {what} thì {reason}, thôi đi luyện cấp vậy!",
    "Làm {what} mà {reason}, bó tay luôn anh em ơi!",
    "Bỏ {what} cái đã, {reason}, lát nữa làm lại sau!",
];
const LEVEL_UP: &[&str] = &[
    "Lên cấp {level} rồi anh em ơi!",
    "Cày mãi cũng được cấp {level}, vui quá!",
    "Cấp {level} rồi, ai tổ đội luyện chung không?",
    "Vừa lên {level}, cố thêm vài cấp nữa rồi nghỉ!",
    "Lên {level} rồi, còn {cash} lượng đi sắm đồ thôi!",
];
const SKILL_NEW: &[&str] = &[
    "Học được {what} rồi, đánh sướng tay hẳn!",
    "Vừa có {what}, ai muốn xem thử không?",
    "Cuối cùng cũng học được {what}!",
    "{what} đây rồi, cấp {level} đáng đồng tiền bát gạo!",
    "Mới học {what}, luyện thử xem mạnh cỡ nào!",
];
const RARE_DROP: &[&str] = &[
    "Trời ơi, vừa nhặt được {what}!",
    "Hên quá anh em, rơi {what} nè!",
    "Nhặt được {what}, hôm nay đỏ thật!",
    "Có {what} rồi, cày cả ngày cũng đáng!",
    "Ai cần {what} không? Mình vừa nhặt được!",
];
const DEATH: &[&str] = &[
    "Nằm đất rồi, về thành dưỡng sức cái đã!",
    "Lại chết, quên uống máu mất tiêu!",
    "Bị hạ đau quá, để mình mua thêm máu rồi quay lại!",
    "Ở đây nguy hiểm thật, vừa nằm xong!",
    "Chết rồi, ai đi ngang kéo mình với!",
];

fn templates(kind: EventKind) -> &'static [&'static str] {
    match kind {
        EventKind::QuestStart => QUEST_START,
        EventKind::QuestDone => QUEST_DONE,
        EventKind::Stuck => STUCK,
        EventKind::LevelUp => LEVEL_UP,
        EventKind::SkillNew => SKILL_NEW,
        EventKind::RareDrop => RARE_DROP,
        EventKind::Death => DEATH,
        // Only for the log.
        EventKind::Step | EventKind::QuestCancel | EventKind::Offline => &[],
    }
}

/// The reason in the words of a player.
fn in_words(reason: Option<Reason>) -> &'static str {
    match reason {
        Some(Reason::PathNotFound | Reason::NoRoute) => "tìm hoài không ra đường",
        Some(Reason::NpcNotFound) => "tìm không thấy người giao việc",
        Some(Reason::ShopNotFound) => "không biết mua đồ ở đâu",
        Some(Reason::NoSilver) => "hết sạch bạc",
        Some(Reason::BagFull) => "hành trang đầy nhóc",
        Some(Reason::ScriptRefused | Reason::ScriptError | Reason::UnknownDialog) => "hỏi mà người ta không chịu",
        Some(Reason::Killed) => "bị đánh chết",
        _ => "làm mãi không xong",
    }
}

fn is_first(kind: EventKind) -> bool {
    matches!(kind, EventKind::Stuck | EventKind::RareDrop)
}

struct Waiting {
    bot: u32,
    kind: EventKind,
    news: News,
    since: u64,
}

#[derive(Default)]
pub struct EventChat {
    waiting: Vec<Waiting>,
    /// Bot -> tick of its last line.
    said_at: HashMap<u32, u64>,
    server_at: Option<u64>,
    /// (bot, event) -> last template.
    last: HashMap<(u32, EventKind), usize>,
    seed: usize,
}

impl EventChat {
    pub fn push(&mut self, bot: u32, kind: EventKind, news: News, now: u64) {
        if !templates(kind).is_empty() {
            self.waiting.push(Waiting { bot, kind, news, since: now });
        }
    }

    /// The bot that speaks at this tick, and its line.
    pub fn next(&mut self, cfg: &ChatEventsConfig, now: u64) -> Option<(u32, String)> {
        self.waiting.retain(|w| cfg.enabled && now.saturating_sub(w.since) <= cfg.expire_secs * TICKS);
        if self.server_at.is_some_and(|t| now < t + cfg.server_secs * TICKS) {
            return None;
        }
        let quiet = |bot: u32| self.said_at.get(&bot).is_none_or(|t| now >= t + cfg.bot_secs * TICKS);
        let free = self.waiting.iter().enumerate().filter(|(_, w)| quiet(w.bot));
        let (i, _) = free.min_by_key(|(_, w)| (!is_first(w.kind), w.since))?;
        let w = self.waiting.remove(i);
        self.server_at = Some(now);
        self.said_at.insert(w.bot, now);
        Some((w.bot, self.render(w.bot, w.kind, &w.news)))
    }

    fn render(&mut self, bot: u32, kind: EventKind, news: &News) -> String {
        let pool = templates(kind);
        self.seed = self.seed.wrapping_add(7);
        let mut i = (self.seed + bot as usize) % pool.len();
        if self.last.get(&(bot, kind)) == Some(&i) {
            i = (i + 1) % pool.len();
        }
        self.last.insert((bot, kind), i);
        pool[i]
            .replace("{level}", &news.level.to_string())
            .replace("{cash}", &news.cash.to_string())
            .replace("{what}", &news.what)
            .replace("{reason}", in_words(news.reason))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [EventKind; 7] = [
        EventKind::QuestStart,
        EventKind::QuestDone,
        EventKind::Stuck,
        EventKind::LevelUp,
        EventKind::SkillNew,
        EventKind::RareDrop,
        EventKind::Death,
    ];

    fn news() -> News {
        News { level: 99, cash: 2_000_000_000, what: "Tên rất dài của một vật phẩm hiếm hoi nào đó".into(), reason: Some(Reason::NpcNotFound) }
    }

    #[test]
    fn each_event_has_enough_natural_lines() {
        for kind in KINDS {
            let pool = templates(kind);
            assert!(pool.len() >= 5, "{kind:?}");
            let mut chat = EventChat::default();
            for (i, text) in pool.iter().enumerate() {
                assert!(!text.is_ascii() && !text.contains('–'), "{text}");
                assert!(!text.bytes().any(|b| b.is_ascii_digit()), "a fixed number: {text}");
                let line = chat.render(i as u32, kind, &news());
                assert!(line.len() <= 255, "{} bytes: {line}", line.len());
                assert!(!line.contains(['{', '}', '_', '#']), "{line}");
            }
            let names = ["{level}", "{cash}", "{what}", "{reason}"];
            for text in pool {
                let rest = names.iter().fold(text.to_string(), |t, n| t.replace(n, ""));
                assert!(!rest.contains('{'), "unknown value in {text}");
            }
        }
    }

    #[test]
    fn a_bot_does_not_repeat_its_last_line() {
        let mut chat = EventChat::default();
        let mut before = String::new();
        for _ in 0..50 {
            let line = chat.render(3, EventKind::Death, &news());
            assert_ne!(line, before);
            before = line;
        }
    }

    #[test]
    fn limits_and_priority() {
        let cfg = ChatEventsConfig::default();
        let mut chat = EventChat::default();
        chat.push(1, EventKind::LevelUp, news(), 0);
        chat.push(2, EventKind::Death, news(), 1);
        chat.push(3, EventKind::Stuck, news(), 2);
        chat.push(4, EventKind::RareDrop, news(), 3);
        chat.push(5, EventKind::Step, news(), 3);
        let mut said = Vec::new();
        for now in 4..60 * 18 {
            said.extend(chat.next(&cfg, now).map(|(bot, _)| (now, bot)));
        }
        // Stuck and rare items first, then the oldest; 10 seconds between two lines.
        assert_eq!(said, [(4, 3), (184, 4), (364, 1), (544, 2)]);

        // The same bot has to wait 120 seconds, but its line is too old after 60.
        chat.push(3, EventKind::LevelUp, news(), 1080);
        assert!((1080..2163).all(|now| chat.next(&cfg, now).is_none()));
        assert!(chat.waiting.is_empty(), "too old");
        chat.push(3, EventKind::LevelUp, news(), 2163);
        assert_eq!(chat.next(&cfg, 2163), None, "not in its first 120 seconds");
        assert_eq!(chat.next(&cfg, 2164).map(|l| l.0), Some(3));

        chat.push(9, EventKind::Death, news(), 5000);
        assert_eq!(chat.next(&ChatEventsConfig { enabled: false, ..cfg }, 5000), None);
        assert!(chat.waiting.is_empty());
    }
}
