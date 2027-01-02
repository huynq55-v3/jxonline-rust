//! Core PK rules: camp relations, revenge state, blow descriptors, and death penalty math.

use jx_item::EQUIP_SLOT_COUNT;
use jx_player::{CharacterStats, EvaluatedSkillDamage, FactionTable};

pub use jx_player::pk_config::{
    camp_relation, PkConfig, Punish, Relation, CAMP_BEGIN, CAMP_EVENT, CAMP_FREE, MAX_PK_VALUE,
};

/// `KPlayerPK::EnmityPKOpen` (`re/dump/src/KPlayerPK.c:667,671`): `m_nEnmityPKTime = 200` frames
/// (~11.1 seconds at 18 ticks per second).
pub const REVENGE_COUNTDOWN: u64 = 200;

/// `g_nEquipPower` in the slot order of this server (`EQUIP_SLOT_NAMES`); the horse never falls.
pub const EQUIP_DROP_WEIGHT: [u64; EQUIP_SLOT_COUNT] = [2, 1, 4, 4, 2, 1, 1, 1, 1, 1, 0];

/// `KPlayerPK` revenge state of one person. The aim has a matching one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revenge {
    /// Account of the other person.
    pub aim: String,
    /// This person declared it.
    pub launcher: bool,
    pub start_tick: u64,
    /// `enumPK_ENMITY_STATE_PKING`. The original has no working time limit after this.
    pub active: bool,
}

/// Camp without the PK mode: the current camp, then the own camp, then the camp of the sect.
pub fn base_camp(s: &CharacterStats, factions: &FactionTable) -> i32 {
    if s.cur_camp != 0 {
        s.cur_camp
    } else if s.camp != 0 {
        s.camp
    } else {
        factions.faction_camp(&s.faction)
    }
}

/// One attack of a player on players, evaluated once and used on each person that it hits.
pub struct Blow<'a> {
    pub eval: &'a EvaluatedSkillDamage,
    pub attack_rating: i32,
    pub is_melee: bool,
    pub uses_ar: bool,
    pub now: u64,
    pub seed: u64,
}

/// Deterministic splitmix64 roll in `0..n.max(1)`.
pub fn roll(seed: u64, n: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) % n.max(1)
}

/// `KPlayer::GetExpPercent` (`0x080bf7f0`): percent in `-100..=100`.
pub fn exp_percent(exp: i32, next_exp: i32) -> i32 {
    if next_exp <= 0 {
        return 0;
    }
    ((exp as i64 * 100) / next_exp as i64).clamp(-100, 100) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camp_relations_match_game_rules() {
        assert_eq!(camp_relation(CAMP_EVENT, 1), Relation::None);
        assert_eq!(camp_relation(CAMP_BEGIN, 2), Relation::Ally);
        assert_eq!(camp_relation(CAMP_FREE, 1), Relation::Enemy);
        assert_eq!(camp_relation(1, 2), Relation::Enemy);
        assert_eq!(camp_relation(1, 1), Relation::Ally);
    }

    #[test]
    fn exp_percent_clamps_and_handles_zero() {
        assert_eq!(exp_percent(50, 0), 0);
        assert_eq!(exp_percent(25, 100), 25);
        assert_eq!(exp_percent(200, 100), 100);
        assert_eq!(exp_percent(-200, 100), -100);
    }

    #[test]
    fn roll_is_deterministic_and_bounded() {
        assert_eq!(roll(42, 0), 0);
        assert_eq!(roll(42, 100), roll(42, 100));
        assert!(roll(42, 100) < 100);
    }
}
