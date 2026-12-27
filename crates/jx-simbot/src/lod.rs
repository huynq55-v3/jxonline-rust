//! Three-tier Level-of-Detail (LOD) classifier for simbots.
//!
//! - `Active`: shares a `world` with at least one real player.
//! - `Background`: online on a map without real players. It plays by the same rules, with fewer decisions.
//! - `Parked`: offline in `bots.json`, beyond `target_online`.

use std::collections::HashSet;

use crate::model::LodTier;

/// Summary counts for `simbot status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LodCounts {
    pub active: usize,
    pub background: usize,
    pub parked: usize,
}

impl LodCounts {
    pub fn record(&mut self, tier: LodTier) {
        match tier {
            LodTier::Active => self.active += 1,
            LodTier::Background => self.background += 1,
            LodTier::Parked => self.parked += 1,
        }
    }
}

/// Classify a bot's LOD tier from its online slot index and real-player map set.
pub fn classify_lod(
    bot_world: i32,
    rank_in_online: usize,
    target_online: usize,
    real_player_worlds: &HashSet<i32>,
) -> LodTier {
    if rank_in_online >= target_online {
        return LodTier::Parked;
    }
    if real_player_worlds.contains(&bot_world) {
        LodTier::Active
    } else {
        LodTier::Background
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_active_background_and_parked() {
        let mut real_worlds = HashSet::new();
        real_worlds.insert(53);

        assert_eq!(classify_lod(53, 0, 10, &real_worlds), LodTier::Active);
        assert_eq!(classify_lod(78, 5, 10, &real_worlds), LodTier::Background);
        assert_eq!(classify_lod(53, 10, 10, &real_worlds), LodTier::Parked);
        assert_eq!(classify_lod(78, 99, 10, &real_worlds), LodTier::Parked);
    }

    #[test]
    fn counts_accumulate_all_tiers() {
        let mut c = LodCounts::default();
        c.record(LodTier::Active);
        c.record(LodTier::Background);
        c.record(LodTier::Background);
        c.record(LodTier::Parked);
        assert_eq!(
            c,
            LodCounts {
                active: 1,
                background: 2,
                parked: 1,
            }
        );
    }
}
