//! Camp relations and PK config (`PKRate.ini`, `PKPunish.txt`).

pub const CAMP_BEGIN: i32 = 0;
pub const CAMP_FREE: i32 = 4;
pub const CAMP_EVENT: i32 = 6;

/// `NPC_RELATION` in `KCore.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    None,
    Enemy,
    Ally,
}

/// `g_Relation` (`0x082a5440` in `jx_linux_y`): row = attacker, col = defender.
pub fn camp_relation(a: i32, b: i32) -> Relation {
    if a == CAMP_EVENT || b == CAMP_EVENT {
        Relation::None
    } else if a == CAMP_BEGIN || b == CAMP_BEGIN {
        Relation::Ally
    } else if a == CAMP_FREE || b == CAMP_FREE || a != b {
        Relation::Enemy
    } else {
        Relation::Ally
    }
}

/// Maximum PK value in `PKPunish.txt`.
pub const MAX_PK_VALUE: i32 = 10;

/// One row of `PKPunish.txt`. Rates are in parts per thousand (`0..=1000`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Punish {
    pub exp: i32,
    pub money: i32,
    pub item: i32,
    pub equip: i32,
    /// `死亡掉落经验上限`: cap on the EXP lost on death (`0` = no cap).
    pub max_exp_loss: i32,
}

/// `PKRate.ini` and `PKPunish.txt`.
#[derive(Clone, Debug)]
pub struct PkConfig {
    /// `rate`: damage between players, in percent.
    pub rate: i32,
    pub faction_add: i32,
    pub killer_add: i32,
    pub enmity_add: i32,
    pub be_killed_add: i32,
    pub butcher_pk_exercise: i32,
    pub not_sub_pk_exp_pct: i32,
    pub not_enmity_exp_pct: i32,
    pub not_fight_exp_pct: i32,
    pub punish: [Punish; MAX_PK_VALUE as usize + 1],
}

impl Default for PkConfig {
    fn default() -> Self {
        Self {
            rate: 20,
            faction_add: 1,
            killer_add: 1,
            enmity_add: 2,
            be_killed_add: -1,
            butcher_pk_exercise: 1,
            not_sub_pk_exp_pct: -50,
            not_enmity_exp_pct: -50,
            not_fight_exp_pct: -80,
            punish: [Punish::default(); MAX_PK_VALUE as usize + 1],
        }
    }
}

impl PkConfig {
    /// `KNpc::CalcDamage`: damage between players times `rate`. Zero or negative stays `0`;
    /// positive damage takes at least `1`.
    pub fn scale(&self, dmg: i32) -> i32 {
        if dmg <= 0 {
            return 0;
        }
        ((dmg as i64 * self.rate as i64 / 100) as i32).max(1)
    }
}
