//! Pure FSM decision logic for simbot training, warping, and SHXT skill selection.

use jx_role::SkillData;

use crate::config::{ArchetypeConfig, TrainMapBand};
use crate::model::ActivityKind;
use crate::schedule::needs_train_warp;

/// Maximum skill tier allowed under SHXT scope (9x skills).
pub const SHXT_MAX_SKILL_TIER: u16 = 90;

/// Intent emitted by the pure bot brain for `gameserver` to execute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BotAction {
    None,
    SetActivity(ActivityKind),
    Warp {
        world: i32,
        x: i32,
        y: i32,
    },
    CastSkill {
        skill_id: u16,
    },
    SimulateBackgroundGain {
        raw_exp: i32,
        target_level: i32,
        silver: i32,
    },
}

/// Choose the highest-priority learned skill available to the bot (level > 0).
/// Prioritizes `archetype.skill_priority` in order, falling back to any learned skill.
pub fn pick_skill(
    archetype: Option<&ArchetypeConfig>,
    learned_skills: &[SkillData],
) -> Option<u16> {
    if let Some(arch) = archetype {
        for &sid in &arch.skill_priority {
            if learned_skills.iter().any(|s| s.id == sid && s.level > 0) {
                return Some(sid);
            }
        }
    }
    learned_skills
        .iter()
        .find(|s| s.level > 0)
        .map(|s| s.id)
}

/// Plan one `Active` LOD tick for a bot.
pub fn plan_active_tick(
    level: u16,
    current_world: i32,
    current_state: ActivityKind,
    bands: &[TrainMapBand],
    archetype: Option<&ArchetypeConfig>,
    learned_skills: &[SkillData],
) -> BotAction {
    if matches!(current_state, ActivityKind::Stall | ActivityKind::Trading) {
        return BotAction::None;
    }
    if let Some(band) = needs_train_warp(level, current_world, bands) {
        return BotAction::Warp {
            world: band.world,
            x: band.x,
            y: band.y,
        };
    }
    if current_state == ActivityKind::IdleTown && !bands.is_empty() {
        return BotAction::SetActivity(ActivityKind::Training);
    }
    if current_state == ActivityKind::Training {
        if let Some(skill_id) = pick_skill(archetype, learned_skills) {
            return BotAction::CastSkill { skill_id };
        }
    }
    BotAction::None
}

/// Plan one coarse `Background` LOD update (no real players on the bot's map).
pub fn plan_background_tick(
    level: u16,
    current_world: i32,
    current_state: ActivityKind,
    bands: &[TrainMapBand],
) -> BotAction {
    if matches!(current_state, ActivityKind::Stall | ActivityKind::Trading) {
        return BotAction::None;
    }
    if let Some(band) = needs_train_warp(level, current_world, bands) {
        return BotAction::Warp {
            world: band.world,
            x: band.x,
            y: band.y,
        };
    }
    // Lightweight coarse kill estimate proportional to level (actual EXP% is
    // still calculated by `CharacterStats::add_combat_exp_boosted`).
    let lv = level.max(1) as i32;
    let raw_exp = 35 + lv * 12;
    let silver = 10 + lv * 3;
    BotAction::SimulateBackgroundGain {
        raw_exp,
        target_level: lv,
        silver,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bands() -> Vec<TrainMapBand> {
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
        ]
    }

    #[test]
    fn picks_priority_skill_and_warps_on_level_band_change() {
        let arch = ArchetypeConfig {
            id: "nga_mi_buff".into(),
            faction: "emei".into(),
            skill_priority: vec![380, 93, 80],
            role: "support".into(),
        };
        let skills = vec![
            SkillData {
                id: 80,
                level: 10,
                exp: 0,
            },
            SkillData {
                id: 93,
                level: 5,
                exp: 0,
            },
        ];
        assert_eq!(pick_skill(Some(&arch), &skills), Some(93));

        // Wrong map -> Warp first.
        let act = plan_active_tick(25, 53, ActivityKind::Training, &bands(), Some(&arch), &skills);
        assert_eq!(
            act,
            BotAction::Warp {
                world: 78,
                x: 1580,
                y: 3240,
            }
        );

        // Right map -> CastSkill.
        let act2 = plan_active_tick(25, 78, ActivityKind::Training, &bands(), Some(&arch), &skills);
        assert_eq!(act2, BotAction::CastSkill { skill_id: 93 });
    }

    #[test]
    fn background_tick_skips_stalls_and_simulates_training() {
        let stall = plan_background_tick(25, 78, ActivityKind::Stall, &bands());
        assert_eq!(stall, BotAction::None);

        let train = plan_background_tick(25, 78, ActivityKind::Training, &bands());
        assert!(matches!(train, BotAction::SimulateBackgroundGain { .. }));
    }
}
