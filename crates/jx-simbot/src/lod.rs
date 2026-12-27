//! Three-tier Level-of-Detail (LOD) classifier for simbots.
//!
//! - `Active`: shares a `world` with at least one real player.
//! - `Background`: online in a map with zero real players (coarse periodic tick).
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

/// Returns true when a `Background` bot is due for its coarse periodic update.
pub fn should_run_background_tick(now_tick: u64, last_bg_tick: u64, interval_ticks: u64) -> bool {
    if interval_ticks == 0 {
        return false;
    }
    now_tick.saturating_sub(last_bg_tick) >= interval_ticks
}

/// Stagger active bots evenly across `slot_stride` frames so ticks never spike.
pub fn should_run_active_slot(bot_id: u32, now_tick: u64, slot_stride: u64) -> bool {
    if slot_stride <= 1 {
        return true;
    }
    (now_tick + bot_id as u64) % slot_stride == 0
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
    fn background_interval_and_active_stagger() {
        assert!(!should_run_background_tick(89, 0, 90));
        assert!(should_run_background_tick(90, 0, 90));
        assert!(!should_run_background_tick(100, 0, 0));

        let stride = 6;
        let active_at_t0 = (0..60u32)
            .filter(|id| should_run_active_slot(*id, 0, stride))
            .count();
        assert_eq!(active_at_t0, 10);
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
