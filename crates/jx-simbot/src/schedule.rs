//! Circadian online wave scheduling and level-band training map selection.

use crate::config::TrainMapBand;

/// Compute the desired online bot count for the current UTC hour.
/// Peaks during Vietnam prime time (19:00-23:00 UTC+7 = 12:00-16:00 UTC).
/// When `circadian_enabled` is false, returns `base_target` clamped to `[online_min, online_max]`.
pub fn circadian_target(
    utc_hour: u8,
    online_min: usize,
    online_max: usize,
    base_target: usize,
    circadian_enabled: bool,
) -> usize {
    let clamped_base = base_target.clamp(online_min, online_max);
    if !circadian_enabled || online_min >= online_max {
        return clamped_base;
    }
    // Shift UTC hour to UTC+7 (Vietnam local time).
    let local_hour = (utc_hour as usize + 7) % 24;
    let load_factor = match local_hour {
        0..=5 => 0.25,
        6..=8 => 0.50,
        9..=11 => 0.70,
        12..=13 => 0.85,
        14..=17 => 0.75,
        18..=22 => 1.00,
        _ => 0.55,
    };
    let span = (clamped_base.saturating_sub(online_min)) as f64;
    let desired = online_min as f64 + span * load_factor;
    (desired.round() as usize).clamp(online_min, online_max)
}

/// Find the first configured training map whose `[min_level, max_level]` covers `level`.
pub fn select_train_map(level: u16, bands: &[TrainMapBand]) -> Option<&TrainMapBand> {
    bands
        .iter()
        .find(|b| level >= b.min_level && level <= b.max_level)
}

/// Return a target training map if `current_world` does not match the bot's level band.
pub fn needs_train_warp(
    level: u16,
    current_world: i32,
    bands: &[TrainMapBand],
) -> Option<&TrainMapBand> {
    let target = select_train_map(level, bands)?;
    if target.world != current_world {
        Some(target)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bands() -> Vec<TrainMapBand> {
        vec![
            TrainMapBand {
                min_level: 1,
                max_level: 19,
                world: 53,
                x: 1600,
                y: 3200,
            },
            TrainMapBand {
                min_level: 20,
                max_level: 49,
                world: 78,
                x: 1580,
                y: 3240,
            },
            TrainMapBand {
                min_level: 50,
                max_level: 79,
                world: 37,
                x: 1700,
                y: 3100,
            },
        ]
    }

    #[test]
    fn circadian_peaks_in_vn_evening_and_dips_at_night() {
        // 13:00 UTC = 20:00 UTC+7 (peak)
        let peak = circadian_target(13, 40, 300, 200, true);
        // 20:00 UTC = 03:00 UTC+7 (night)
        let night = circadian_target(20, 40, 300, 200, true);
        assert_eq!(peak, 200);
        assert!(night < peak);
        assert!(night >= 40);

        // Disabled returns clamped base_target directly.
        assert_eq!(circadian_target(20, 40, 300, 150, false), 150);
    }

    #[test]
    fn selects_train_map_and_detects_warp_needed() {
        let bands = sample_bands();
        assert_eq!(select_train_map(1, &bands).unwrap().world, 53);
        assert_eq!(select_train_map(19, &bands).unwrap().world, 53);
        assert_eq!(select_train_map(20, &bands).unwrap().world, 78);
        assert_eq!(select_train_map(99, &bands), None);

        assert!(needs_train_warp(20, 53, &bands).is_some());
        assert_eq!(needs_train_warp(20, 53, &bands).unwrap().world, 78);
        assert!(needs_train_warp(20, 78, &bands).is_none());
    }
}
