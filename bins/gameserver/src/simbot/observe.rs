//! What happens to a bot, seen from its live character: level, skills, rare items, death (#658).
//!
//! The host compares the character with its last look. Nothing here changes a character.

use std::collections::HashSet;

use jx_simbot::EventKind;

use crate::listen::Role;

/// The last look at a bot.
#[derive(Default)]
pub struct Seen {
    /// The first look only learns what the bot has.
    started: bool,
    level: i32,
    dead: bool,
    skills: HashSet<u16>,
    /// Item IDs only grow, so a larger one is a new item.
    last_uid: u32,
}

/// Hoàng Kim, purple, or a blue item with all 6 attributes.
pub fn is_rare(item: &crate::item::ItemInstance) -> bool {
    item.quality >= 2 || item.gold_id > 0 || item.magic.len() >= 6
}

impl Seen {
    /// The news since the last look: the event and its text for the log.
    pub fn look(&mut self, role: &Role) -> Vec<(EventKind, String)> {
        let s = &role.stats;
        let mut news = Vec::new();
        if s.level > self.level {
            news.push((EventKind::LevelUp, format!("{} -> {}", self.level, s.level)));
        }
        self.level = s.level;
        for skill in s.skills.iter().filter(|k| k.level > 0) {
            if self.skills.insert(skill.id) {
                news.push((EventKind::SkillNew, jx_data::skill_vi_name(skill.id).unwrap_or_default().to_string()));
            }
        }
        let newest = s.bag.iter().map(|i| i.uid).max().unwrap_or(0);
        if newest > self.last_uid {
            let rare = s.bag.iter().filter(|i| i.uid > self.last_uid && is_rare(i));
            news.extend(rare.map(|i| (EventKind::RareDrop, i.name.clone())));
            self.last_uid = newest;
        }
        let dead = s.is_dead();
        if dead && !self.dead {
            news.push((EventKind::Death, String::new()));
        }
        self.dead = dead;
        if !std::mem::replace(&mut self.started, true) {
            news.clear();
        }
        news
    }
}
