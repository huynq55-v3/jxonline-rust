pub mod pk_config;
pub mod replenish;
pub mod skill_eval;

use std::collections::HashMap;

use jx_lua::ScriptSource;
use jx_role::QuickPotionRef;

use crate::skill_eval::{eval_skill_script_attribs, eval_skill_script_attribs_ordered};
use jx_item::{
    accrues, equip_slots_for_detail, grid_can_place, grid_ensure_all_placed, grid_find_first_fit, plan_exchange,
    grid_free_cells, ItemCatalog, ItemInstance, PotionTemplate, ACTIVATED_BY, BAG_GRID_H,
    BAG_GRID_W, BAG_TABS, EQUIP_SLOT_COUNT, ITEM_GENRE_EQUIP, ITEM_GENRE_MAGIC,
    ITEM_GENRE_MEDICINE, ITEM_GENRE_TOWNPORTAL,
    STORE_BOX_GRID_H, STORE_BOX_GRID_W, STORE_BOX_TABS,
};

pub const POISON_STUN_TIME_REDUCE_MAX: i32 = 75;
pub const FREEZE_TIME_REDUCE_MAX: i32 = 77;

#[inline]
pub fn apply_poison_or_stun_time_reduce(frames: u64, reduce_pct: i32) -> u64 {
    if reduce_pct >= POISON_STUN_TIME_REDUCE_MAX {
        frames / 4
    } else {
        let clamped = reduce_pct.max(-300);
        ((frames as i128 * (100 - clamped as i128)) / 100).max(0) as u64
    }
}

#[inline]
pub fn apply_freeze_time_reduce(frames: u64, reduce_pct: i32) -> u64 {
    let clamped = reduce_pct.clamp(-300, FREEZE_TIME_REDUCE_MAX);
    ((frames as i128 * (100 - clamped as i128)) / 100).max(0) as u64
}

pub fn extract_timed_bonus_from_attrs(
    attrs: &HashMap<String, (i32, i32, i32)>,
) -> (AuraStateBonus, i32) {
    let mut max_f = 0i32;
    let get = |k: &str, mf: &mut i32| -> i32 {
        if let Some(&(v, f, _)) = attrs.get(k) {
            if v != 0 && f > 0 {
                *mf = (*mf).max(f);
            }
            v
        } else {
            0
        }
    };
    let (add_physics_dmg_p, add_physics_dmg_weapon) =
        if let Some(&(v, f, w)) = attrs.get("addphysicsdamage_p") {
            if v != 0 && f > 0 {
                max_f = max_f.max(f);
            }
            (v, w)
        } else {
            (0, 0)
        };
    let bonus = AuraStateBonus {
        speed_pct: get("fastwalkrun_p", &mut max_f),
        life_max_pct: get("lifemax_p", &mut max_f),
        all_res_p: get("allres_p", &mut max_f),
        rphy: get("physicsres_p", &mut max_f),
        rcold: get("coldres_p", &mut max_f),
        rfire: get("fireres_p", &mut max_f),
        rlight: get("lightingres_p", &mut max_f),
        rpois: get("poisonres_p", &mut max_f),
        hit_recover: get("fasthitrecover_v", &mut max_f),
        freeze_reduce: get("freezetimereduce_p", &mut max_f),
        poison_reduce: get("poisontimereduce_p", &mut max_f),
        stun_reduce: get("stuntimereduce_p", &mut max_f),
        add_def: get("adddefense_v", &mut max_f),
        ar_pct: get("attackratingenhance_p", &mut max_f),
        attack_speed: get("attackspeed_v", &mut max_f),
        cast_speed: get("castspeed_v", &mut max_f),
        add_fire_dmg: get("addfiredamage_v", &mut max_f),
        add_fire_magic: get("addfiremagic_v", &mut max_f),
        fire_enhance_p: get("fireenhance_p", &mut max_f),
        melee_ret_pct: get("meleedamagereturn_p", &mut max_f),
        range_ret_pct: get("rangedamagereturn_p", &mut max_f),
        mana_shield_pct: get("manashield_p", &mut max_f),
        dynamic_magic_shield: get("dynamicmagicshield_v", &mut max_f) + get("magicshield", &mut max_f),
        mana_max_pct: get("manamax_p", &mut max_f),
        // An aura gives mana on its own beat (`heal_mana`).
        mana_regen: 0,
        return_res_p: get("returnres_p", &mut max_f),
        fatally_strike_res: get("fatallystrikeres_p", &mut max_f),
        add_physics_dmg_p,
        add_physics_dmg_weapon,
        add_cold_dmg_v: get("addcolddamage_v", &mut max_f),
        deadly_strike_p: get("deadlystrikeenhance_p", &mut max_f),
    };
    (bonus, max_f)
}

/// Ordered variant of [`extract_timed_bonus_from_attrs`] matching `KSkill::CastInitiativeSkill`
/// (`0x08107a10`, `KSkill.c:3795`): takes duration from `m_sStateAttribs[0].nValue[1]` (the first
/// state attribute with positive duration), NOT `max` across all attributes.
pub fn extract_timed_bonus_from_ordered_attrs(
    attrs: &[(String, (i32, i32, i32))],
) -> (AuraStateBonus, i32) {
    let map: HashMap<String, (i32, i32, i32)> = attrs.iter().cloned().collect();
    let (bonus, max_f) = extract_timed_bonus_from_attrs(&map);
    let first_f = attrs
        .iter()
        .find(|(_, (v, f, _))| *v != 0 && *f > 0)
        .map(|(_, (_, f, _))| *f)
        .unwrap_or(max_f);
    (bonus, first_f)
}

pub fn damage_roll(min_dmg: i32, max_dmg: i32, seed: u64) -> i32 {
    let lo = min_dmg.max(1);
    let hi = max_dmg.max(lo);
    if hi == lo {
        return lo;
    }
    let span = (hi - lo + 1) as u64;
    let mut z = seed.wrapping_add(0xD6E8_FEB8_6659_FD93);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z ^= z >> 27;
    lo + (z % span) as i32
}

#[derive(Clone, Debug)]
pub struct SeriesGrowth {
    pub life_per_level: i32,
    pub stamina_male_per_level: i32,
    pub stamina_female_per_level: i32,
    pub mana_per_level: i32,
    pub life_per_vitality: i32,
    pub stamina_per_vitality: i32,
    pub mana_per_energy: i32,
    pub fire_res: i32,
    pub cold_res: i32,
    pub poison_res: i32,
    pub light_res: i32,
    pub physics_res: i32,
}

impl Default for SeriesGrowth {
    fn default() -> Self {
        // Wood (木系) defaults from SHXT 2006 level_add.txt
        Self {
            life_per_level: 3,
            stamina_male_per_level: 9,
            stamina_female_per_level: 8,
            mana_per_level: 2,
            life_per_vitality: 5,
            stamina_per_vitality: 0,
            mana_per_energy: 3,
            fire_res: 0,
            cold_res: 0,
            poison_res: 0,
            light_res: 25,
            physics_res: -15,
        }
    }
}

impl SeriesGrowth {
    /// Base resistance `[phys, cold, light, fire, poison]` at `level` (`KPlayer::SetBaseResistData` `0x080c5210`).
    pub fn base_resistances(&self, level: i32) -> [i32; 5] {
        [self.physics_res, self.cold_res, self.light_res, self.fire_res, self.poison_res]
            .map(|per_100_levels| resist_at_level(per_100_levels, level))
    }
}

/// `KLevelAdd::GetFireResist` (`0x080db5a0`) and its four siblings: `table * level / 100`, rounded toward zero.
/// A negative value stops falling at level 120, and a level outside `1..=200` gives 0.
pub fn resist_at_level(per_100_levels: i32, level: i32) -> i32 {
    if !(1..=MAX_LEVEL).contains(&level) {
        return 0;
    }
    let level = if per_100_levels < 0 { level.min(120) } else { level };
    per_100_levels * level / 100
}

#[derive(Clone, Copy, Debug)]
pub struct AttackRatingSnapshot {
    pub base: i64,
    pub percent: i64,
}

impl AttackRatingSnapshot {
    pub fn with_skill(self, skill_pct: i32) -> i32 {
        let multiplier = (100 + self.percent + i64::from(skill_pct)).max(0);
        (i128::from(self.base.max(0)) * i128::from(multiplier) / 100)
            .min(i128::from(i32::MAX)) as i32
    }
}

#[cfg(test)]
#[test]
fn issue282_attack_rating_rounds_down_and_clamps() {
    let rating = AttackRatingSnapshot { base: 103, percent: 10 };
    assert_eq!(rating.with_skill(3), 116);
    assert_eq!(rating.with_skill(-120), 0);
    assert_eq!(AttackRatingSnapshot { base: i64::from(i32::MAX), percent: 10 }.with_skill(i32::MAX), i32::MAX);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SkillElement {
    Cold,
    Poison,
    Light,
    Fire,
}

/// `KNpc::ReceiveDamage` (`0x080a2308`) rolls `g_Random(100) < 0x3c` (60%)
/// before calling `KSkillList::AddSkillExp` (`0x080fdd60`).
pub fn roll_skill_exp_gain(seed: u64) -> bool {
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    (x % 100) < 60
}

/// Typed horse-state failure returned by [`SkillDef::check_horse`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorseCheckError {
    /// Skill cannot be cast while mounted (`horse_limit == 1`).
    CannotUseMounted,
    /// Skill requires being mounted (`horse_limit == 2`).
    RequiresMount,
    /// Unknown/unsupported `horse_limit` value.
    InvalidState,
}

/// Typed target validation failure returned by [`SkillDef::check_target`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetCheckError {
    TargetOnly,
    TargetNoNpc,
    InvalidTarget,
}

impl TargetCheckError {
    pub fn code(self) -> &'static str {
        match self {
            Self::TargetOnly => "target_only",
            Self::TargetNoNpc => "target_no_npc",
            Self::InvalidTarget => "invalid_target",
        }
    }
}

/// One faction/sect definition loaded from game data into [`FactionTable`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactionDef {
    pub id: u8,
    pub aliases: Vec<String>,
    pub series: u8,
    pub camp: i32,
    pub skills: Vec<u16>,
}

/// Data-driven faction catalog (replaces hardcoded sect IDs, camps, and skill lists).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactionTable {
    pub factions: Vec<FactionDef>,
    pub default_skills: Vec<u16>,
}

impl FactionTable {
    pub fn find(&self, faction: &str) -> Option<&FactionDef> {
        let key = faction.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        self.factions
            .iter()
            .find(|f| f.aliases.iter().any(|a| a.to_ascii_lowercase() == key))
    }

    pub fn faction_id(&self, faction: &str) -> i32 {
        self.find(faction).map(|f| i32::from(f.id)).unwrap_or(-1)
    }

    pub fn faction_id_u8(&self, faction: &str) -> Option<u8> {
        self.find(faction).map(|f| f.id)
    }

    pub fn faction_camp(&self, faction: &str) -> i32 {
        self.find(faction).map(|f| f.camp).unwrap_or(0)
    }

    pub fn sect_skills(&self, faction: &str) -> &[u16] {
        self.find(faction)
            .map(|f| f.skills.as_slice())
            .unwrap_or(&self.default_skills)
    }
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct SkillDef {
    pub id: u16,
    pub req_level: i32,
    pub max_level: i32,
    pub attack_radius: i32,
    pub eqt_limit: i32,
    pub horse_limit: i32,
    pub skill_style: i32,
    pub missles_form: i32,
    pub child_skill_id: i32,
    /// `BaseSkill != 0` (`KSkill::CastZone` `0x08107340`) and `ChildSkillId` exists in `Missles.txt`.
    pub has_missile: bool,
    pub child_skill_level: i32,
    pub child_skill_num: i32,
    pub missle_dmg_range: i32,
    pub missle_collid_range: i32,
    pub missle_dmg_interval: u32,
    pub missle_is_range_dmg: bool,
    pub missle_col_vanish: bool,
    pub missle_col_follow_target: bool,
    pub missle_auto_explode: bool,
    pub missle_move_kind: i32,
    pub missle_relative_pos_type: i32,
    pub missle_speed: i32,
    pub missle_life_time: i32,
    /// `MissleHeight` in `Missles.txt` (`KMissle` keeps it as `<< 10`).
    pub missle_height: i32,
    /// `Zspeed` in `Missles.txt` (1/1024 px per frame).
    pub missle_z_speed: i32,
    pub missle_z_acc: i32,
    pub msls_generate: i32,
    pub msls_generate_data: i32,
    pub wait_time: i32,
    pub client_send: bool,
    pub max_times: i32,
    pub stop_when_move: i32,
    pub by_missle: bool,
    pub event_skill_level: i32,
    pub start_event: bool,
    pub start_skill_id: u16,
    pub fly_event: bool,
    pub fly_skill_id: u16,
    pub fly_event_time: i32,
    pub collide_event: bool,
    pub collide_skill_id: u16,
    pub vanished_event: bool,
    pub vanished_skill_id: u16,
    pub param1: i32,
    pub param2: i32,
    pub is_physical: bool,
    pub is_melee: bool,
    pub is_use_ar: bool,
    pub time_per_cast: i32,
    pub time_per_cast_on_horse: i32,
    pub state_special_id: u16,
    pub is_aura: bool,
    pub is_exp_skill: bool,
    /// `Skills.txt` `WeaponSkill` (`KSkill::IsWeaponSkill`, `vptr[0x14]` `0x08107ee0`).
    /// Skipped alongside `is_exp_skill` in `KSkillList::ClearSkillLevel` (`0x080fdbc0`).
    pub weapon_skill: bool,
    /// `Skills.txt` `PeaceCanUse` (col 63): whether this skill may be cast while `m_FightMode == 0`.
    pub peace_can_use: bool,
    /// `Skills.txt` `SkillCostType`: `0` = Mana, `1` = Stamina, `2` = Life (`KNpc::Cost` `0x080903f0`).
    pub skill_cost_type: u8,
    /// `Skills.txt` `CostValue` (`KSkill::GetSkillCost` `0x08107e70`).
    pub cost_value: i32,
    pub target_self: bool,
    pub target_ally: bool,
    pub target_enemy: bool,
    /// `Skills.txt` `TargetOther`: allows neutral (`relation_none`) targets when `TargetAlly` is set.
    pub target_other: bool,
    /// `Skills.txt` `TargetOnly`: forbids coordinate casts unless `TargetSelf` rewrites target to self.
    pub target_only: bool,
    /// `Skills.txt` `TargetNoNpc`: forbids targeting non-player NPCs (`m_Kind != 1`).
    pub target_no_npc: bool,
    /// `Skills.txt` `Series`: `-1` = no element, `0..=4` = Kim/Mộc/Thủy/Hỏa/Thổ.
    pub series: i32,
    /// `Skills.txt` `DoHurt` (default 100 when empty; overridden by Lua `skill_dohurt`).
    pub do_hurt: i32,
    pub lvl_set_script: String,
    pub level_up_script: String,
    pub lvl_settings: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillRelation {
    Self_,
    Ally,
    Enemy,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillTarget {
    Coord,
    Entity {
        is_player: bool,
        is_dialoger: bool,
        relation: SkillRelation,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissleEventKind {
    Start,
    Fly,
    Collide,
    Vanish,
}

/// Evaluated target curse/debuff (`MisslesForm == 6`, `TargetEnemy == 1`, `StateSpecialId > 0`),
/// e.g. Vạn Độc Thực Tâm (73), Xuyên Tâm Độc Thích (72), Xích Diệm Thực Thiên (70), Đoạn Cân Hủ Cốt (390).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvaluatedCurse {
    pub skill_id: u16,
    pub level: i32,
    pub state_special_id: u16,
    pub duration_frames: u64,
    pub poison_time_reduce_p: i32,
    pub freeze_time_reduce_p: i32,
    pub stun_time_reduce_p: i32,
    pub poison_res_p: i32,
    pub fire_res_p: i32,
    pub cold_res_p: i32,
    pub light_res_p: i32,
    pub phys_res_p: i32,
    pub all_res_p: i32,
    pub def_add: i32,
    pub walk_speed_p: i32,
    pub melee_return_p: i32,
    pub ar_pct: i32,
    pub phys_dmg_p: i32,
    pub hit_recover_v: i32,
    pub life_replenish_v: i32,
    pub deadly_strike_p: i32,
    pub cast_speed_v: i32,
    pub range_return_p: i32,
    pub mana_replenish_v: i32,
}

/// Adjusts an already-evaluated player physical damage value for a hit-time `addphysicsdamage_p`
/// curse delta (e.g. 143 Lệ Ma Đoạt Hồn, 391 Nhiếp Hồn Loạn Tâm).
///
/// Mirrors `KNpc::CalcPhysicsAttribDamage` (`0x080925f0`, `0x0809274b..0x0809277d`): negative
/// `addphysicsdamage_p` adds into `KPlayer::GetWeaponEnhance()` (`0x080c3bb0`) and reduces
/// `base * enh / 100` linearly AFTER `physicsenhance_p` and `synergy_pct`, instead of multiplying
/// final physical damage down to `0`. Matches `KNpc::CalcDamage` (`0x0809e790`) clamping `< 1` to `1`.
#[inline]
pub fn apply_weapon_enhance_curse(
    phys: i32,
    phys_base_in: i32,
    weapon_enh_pct: i32,
    curse_phys_dmg_p: i32,
) -> i32 {
    if curse_phys_dmg_p == 0 || phys_base_in <= 0 || phys <= 0 {
        return phys;
    }
    let old_enh = (i64::from(phys_base_in) * i64::from(weapon_enh_pct)) / 100;
    let new_enh = (i64::from(phys_base_in)
        * (i64::from(weapon_enh_pct) + i64::from(curse_phys_dmg_p)))
        / 100;
    let base_without_enh = i64::from(phys) - old_enh;
    (base_without_enh + new_enh)
        .max(1)
        .min(i64::from(i32::MAX)) as i32
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvaluatedSkillDamage {
    pub phys_dmg: i32,
    pub elem_dmg: i32,
    pub elem: Option<SkillElement>,
    pub poison_dmg: i32,
    pub poison_ticks: u8,
    pub poison_interval: u64,
    pub slow_frames: u64,
    pub stun_frames: u64,
    pub is_outer: bool,
    /// True when the active skill itself has `colddamage_v` with `nValue[0] > 0` (`KNpc::CalcColdAttribDamage` `0x08092810`).
    pub has_skill_cold: bool,
    /// Passive `coldenhance_p` already folded into `slow_frames` (`KNpcAttribModify::ColdEnhanceP` `0x080adbc0`).
    pub cold_enh: i32,
    /// Max slow duration computed from passive `addcolddamage_v` (`KNpcAttribModify::AddColdDamageV` `0x080ae930`).
    pub add_cold_time: u64,
    /// `magic_ignoredefense_p` from the skill data (`KSkills.cpp` damage attrib slot 1); not an equipment attribute in Minh Phụng.
    pub ignore_def: i32,
    /// Equipment elemental damage (attrs 122..125) snapshotted at cast time (`KNpc::AppendSkillEffect`, physical skills only).
    pub eq_fire: i32,
    pub fire_enh: i32,
    /// Skill's own `firedamage_v` min/max (after `synergy_pct`), rolled value, and RNG seed,
    /// used by `KNpc::CalcFireAttribDamage` (`0x08092c10`) so `fireenhance_p` widens ONLY `max`
    /// before rolling `[min, max)` instead of adding 100% of `fire_max * enh / 100` to every hit.
    pub fire_min: i32,
    pub fire_max: i32,
    pub fire_rolled: i32,
    pub fire_seed: u64,
    pub eq_cold: i32,
    pub eq_light: i32,
    pub eq_poison: i32,
    /// `magic_poisonenhance_p`: shortens the poison tick interval by this percent (`KNpc::AppendSkillEffect`).
    pub poison_enh: i32,
    /// Skill `deadlystrike_p` + passive `deadlystrikeenhance_p`. Equipment `146` is added at hit time.
    pub deadly_pct: i32,
    /// Skill `steallife_p`. Equipment `136` is added at hit time.
    pub steal_life: i32,
    /// Skill `stealmana_p`. Equipment `137` is added at hit time.
    pub steal_mana: i32,
    /// `Skills.txt` `Series` (`0..=4` = Kim/Mộc/Thủy/Hỏa/Thổ, `-1` = none).
    pub series: i32,
    /// `seriesdamage_p` from skill Lua script (five-element counter resistance reduction).
    pub series_damage_p: i32,
    /// Stun chance: skill `stun_p` plus equipment `72`/`147`. `stun_frames` is the time.
    pub stun_pct: i32,
    /// Skill `attackrating_p`: percent of the base attack rating, for this skill only.
    pub ar_pct: i32,
    /// `lightingenhance_p` of the passive skills. Equipment `163` is added at cast time.
    pub light_enh: i32,
    /// Distance from the rolled lightning damage of the skill to its maximum.
    pub light_gap: i32,
    /// Equipment `69`/`145` (`magic_knockback*_p`) snapshotted at cast time.
    pub knockback_pct: i32,
    /// Skill `fatallystrike_p` plus equipment `152` (`magic_fatallystrikeenhance_p`) snapshotted at cast time.
    pub fatally_strike_pct: i32,
    /// Stagger gate chance `nDoHurt` (`0..=100`): `Skills.txt` `DoHurt` or Lua `skill_dohurt`.
    pub do_hurt: i32,
    /// Base physical damage (`m_PhysicsDamage + m_CurrentAddPhysicsDamage`) before `physicsenhance_p`,
    /// `synergy_pct`, and `GetWeaponEnhance()`, used to apply negative `addphysicsdamage_p` curses
    /// (143, 391) linearly per `KNpc::CalcPhysicsAttribDamage` (`0x080925f0`). `0` for inner skills.
    pub phys_base_in: i32,
    /// `KPlayer::GetWeaponEnhance()` (`addphysicsdamage_p` from passives, equipment attr 126, and
    /// active buffs/auras) already folded into `phys_dmg` before hit-time curses.
    pub weapon_enh_pct: i32,
    /// Per-element split of `elem_dmg`: `[phys, cold, fire, light, poison]`.
    /// When all zeros, callers fall back to `(elem_dmg, elem)`.
    pub elem_channels: [i32; 5],
    /// Base skill `poisondamage_v` `(dmg, total_frames, interval)` after `synergy_pct`,
    /// before `poisonenhance_p` and `MixPoisonDamage` (`KNpc::CalcPoisonAttribDamage`, `0x08092a90`).
    pub poison_base: (i32, u64, u64),
    /// Passive/buff `addpoisonmagic_v` (inner) or `addpoisondamage_v` (outer) before the single mix.
    pub poison_passive_add: i32,
    /// Caster energy (`KPlayer::GetEngergyDamage`, `0x080bf2a0`) for inner poison skills.
    pub poison_energy: i32,
}

impl EvaluatedSkillDamage {
    /// Recomputes `poison_dmg`, `poison_interval`, `poison_ticks`, and `elem_channels[4]`
    /// in the exact order of `KNpc::CalcPoisonAttribDamage` (`0x08092a90`):
    /// 1. Shorten base `poisondamage_v` interval by `total_poison_enh` (`poisonenhance_p`).
    /// 2. `poison_base.0` already has `synergy_pct` (`addskilldamage`) applied before mixing.
    /// 3. Combine auxiliary poison (`passive + equip` for outer; `passive + equip + energy` for inner
    ///    when `poison_base.0 > 0`) with `t2 = 60, c2 = 10` and call `mix_poison` ONCE.
    /// 4. Sync `elem_channels[4] = poison_dmg` (and for inner skills update `elem_dmg`).
    pub fn recompute_poison(&mut self, equip_poison_add: i32, total_poison_enh: i32) {
        let enh = total_poison_enh.clamp(0, 99);
        self.poison_enh = enh;
        let (base_d, base_t, base_c) = self.poison_base;
        let (d1, t1, c1) = if base_d > 0 && base_c > 0 {
            let c = (base_c * (100 - enh) as u64 / 100).max(1);
            (base_d as u64, base_t.max(c), c)
        } else {
            (0, 0, 0)
        };
        let aux_d = if self.is_outer {
            (self.poison_passive_add.max(0) + equip_poison_add.max(0)) as u64
        } else if base_d > 0 {
            (self.poison_passive_add.max(0) + equip_poison_add.max(0) + self.poison_energy.max(0)) as u64
        } else {
            0
        };
        let (fd, ft, fc) = if aux_d > 0 {
            if d1 > 0 {
                mix_poison(d1, t1, c1, aux_d, 60, 10)
            } else {
                (aux_d, 60, 10)
            }
        } else {
            (d1, t1, c1)
        };
        let old_ch4 = self.elem_channels[4];
        if fd > 0 && fc > 0 {
            let pd = fd.clamp(1, i32::MAX as u64) as i32;
            let iv = fc.max(1);
            let ticks = ft.div_ceil(iv).clamp(1, 255) as u8;
            self.poison_dmg = pd;
            self.poison_interval = iv;
            self.poison_ticks = ticks;
            self.elem_channels[4] = pd;
            if !self.is_outer {
                self.elem_dmg = (self.elem_dmg - old_ch4).max(0) + pd;
            }
        } else {
            self.poison_dmg = 0;
            self.poison_interval = 0;
            self.poison_ticks = 0;
            self.elem_channels[4] = 0;
            if !self.is_outer && old_ch4 > 0 {
                self.elem_dmg = (self.elem_dmg - old_ch4).max(0);
            }
        }
    }
}

/// Authentic JX1 five-element counter check (`0x0808b420`):
/// 0=Kim, 1=Mộc, 2=Thủy, 3=Hỏa, 4=Thổ (Kim→Mộc→Thổ→Thủy→Hỏa→Kim).
pub fn series_counters(attacker: i32, defender: i32) -> bool {
    matches!((attacker, defender), (0, 1) | (1, 4) | (4, 2) | (2, 3) | (3, 0))
}

/// `KNpcAttribModify::MixPoisonDamage`: returns mixed `(damage, total_time, interval)`.
pub fn mix_poison(d1: u64, t1: u64, c1: u64, d2: u64, t2: u64, c2: u64) -> (u64, u64, u64) {
    if c1 == 0 || d1 == 0 {
        return (d2, t2, c2);
    }
    if c2 == 0 || d2 == 0 {
        return (d1, t1, c1);
    }
    let d = ((c1 + c2) * d1 / c1 + (c1 + c2) * d2 / c2) / 2;
    let t = (t1 * d1 * c2 + t2 * d2 * c1) / (d1 * c2 + d2 * c1);
    (d, t, ((c1 + c2) / 2).max(1))
}

/// `KNpcAttribModify::AddColdDamageV` (`0x080ae930`):
/// `nColdTime = min((v / 10) * 4 + 10, 54)` when `v >= 1`, else `0`.
pub fn cold_time_from_add_cold_damage_v(v: i32) -> u64 {
    if v < 1 {
        0
    } else {
        ((v / 10) * 4 + 10).min(54) as u64
    }
}

/// Mirrors `KSkill::AddMagicAttribute` (`re/dump/src/KSkill.c:776-783`) for the shared
/// `m_DamageAttribs[2]` slot: within a single skill/passive source, `physicsdamage_v` (`0x3b`)
/// and `physicsenhance_p` (`0x41`) overwrite each other in `LvlSetting1..N` order (last-write-wins).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PhysicalSlot {
    #[default]
    None,
    Flat((i32, i32, i32)),
    Percent(i32),
}

/// Separated physical damage sources accumulated from the active skill and each passive (`#274`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PhysicalSkillDamage {
    flat: Option<(i32, i32, i32)>,
    percent: i32,
    weapon_percent: i32,
}

impl PhysicalSkillDamage {
    fn add_source(&mut self, ordered: &[(String, (i32, i32, i32))], weapon_code: Option<i32>) {
        let mut slot = PhysicalSlot::None;
        for (key, (v1, v2, v3)) in ordered {
            match key.as_str() {
                "physicsdamage_v" => slot = PhysicalSlot::Flat((*v1, *v2, *v3)),
                "physicsenhance_p" => slot = PhysicalSlot::Percent(*v1),
                "addphysicsdamage_p" => {
                    if weapon_code.is_none_or(|wc| weapon_matches_add_physics_damage_p(*v3, wc)) {
                        self.weapon_percent += *v1;
                    }
                }
                _ => {}
            }
        }
        match slot {
            PhysicalSlot::None => {}
            PhysicalSlot::Flat((v1, v2, v3)) => {
                let entry = self.flat.get_or_insert((0, 0, 0));
                entry.0 += v1;
                if v2 > 0 && entry.1 == 0 {
                    entry.1 = v2;
                }
                if v3 > 0 && entry.2 == 0 {
                    entry.2 = v3;
                }
            }
            PhysicalSlot::Percent(pct) => {
                self.percent += pct;
            }
        }
    }
}

/// `KMissle::GetNpcSearcher` (`0x0808bb00`) + `KRegionSearcher::GetNextNpcRound` (`0x0810a4c0`):
/// Matches `KNpcAttribModify::AddPhysicsDamageP` (`0x080b18a0`):
/// checks `abs(param3)` against the equipped weapon code (`-1` unarmed, `detail * 100 + particular`).
pub fn weapon_matches_add_physics_damage_p(param3: i32, equipped_weapon_code: i32) -> bool {
    let v = param3.unsigned_abs() as i32;
    match v {
        0..=5 | 10 => equipped_weapon_code == v,
        6 => true,
        7 => equipped_weapon_code >= 100,
        8 => (0..=99).contains(&equipped_weapon_code),
        9 => equipped_weapon_code == -1 || equipped_weapon_code == 10,
        _ => true,
    }
}

/// 2D JX cell-grid distance helpers.
pub mod grid2d {
    /// Circle radius is `nRange` cells (`dx*dx + dy*dy <= nRange*nRange`), where 1 cell = 32 scene px.
    pub fn cell_range_to_scene_px(range_cells: i32) -> f64 {
        range_cells.max(0) as f64 * 32.0
    }
}

pub use grid2d::cell_range_to_scene_px;

impl SkillDef {
    /// Stationary ground trap/mine skill derived from `Skills.txt` + `Missles.txt` metadata
    /// (`MisslesForm == 7`, stationary `MoveKind == 0`, `Speed == 0`, vanishes on trigger,
    /// does not auto-explode, lifetime >= 300 frames).
    pub fn is_trap(&self) -> bool {
        self.has_missile
            && self.missles_form == 7
            && self.missle_move_kind == 0
            && self.missle_speed == 0
            && self.missle_col_vanish
            && !self.missle_auto_explode
            && self.missle_life_time >= 300
    }

    pub fn check_weapon(&self, equipped_weapon_code: i32) -> Result<(), i32> {
        if self.eqt_limit == -2 || self.eqt_limit == equipped_weapon_code {
            Ok(())
        } else {
            Err(self.eqt_limit)
        }
    }

    pub fn check_horse(&self, on_horse: bool) -> Result<(), HorseCheckError> {
        match self.horse_limit {
            0 => Ok(()),
            1 if !on_horse => Ok(()),
            1 => Err(HorseCheckError::CannotUseMounted),
            2 if on_horse => Ok(()),
            2 => Err(HorseCheckError::RequiresMount),
            _ => Err(HorseCheckError::InvalidState),
        }
    }

    /// Mirrors `KSkill::CanCastSkill` (`0x08101010`) target/coordinate/relation matrix.
    /// Returns the effective target (rewriting `Coord` to `Self_` when `target_self` is set).
    pub fn check_target(&self, target: SkillTarget) -> Result<SkillTarget, TargetCheckError> {
        match target {
            SkillTarget::Coord => {
                if self.target_self {
                    Ok(SkillTarget::Entity {
                        is_player: true,
                        is_dialoger: false,
                        relation: SkillRelation::Self_,
                    })
                } else if self.target_only {
                    Err(TargetCheckError::TargetOnly)
                } else {
                    Ok(SkillTarget::Coord)
                }
            }
            SkillTarget::Entity { is_player, is_dialoger, relation } => {
                if self.target_self && relation == SkillRelation::Self_ {
                    return Ok(target);
                }
                if self.target_no_npc && !is_player {
                    return Err(TargetCheckError::TargetNoNpc);
                }
                if self.target_enemy && relation == SkillRelation::Enemy {
                    return Ok(target);
                }
                if self.target_ally && !is_dialoger {
                    if relation == SkillRelation::Ally
                        || (self.target_self && relation == SkillRelation::Self_)
                        || (self.target_other && relation == SkillRelation::None)
                    {
                        return Ok(target);
                    }
                }
                Err(TargetCheckError::InvalidTarget)
            }
        }
    }

    /// Mirrors `KSkill::CanCastSkill` (`0x08101010`) range-check bitmask.
    pub fn checks_cast_range(&self, target_is_entity: bool) -> bool {
        match self.skill_style {
            0 => match self.missles_form {
                0 | 5 | 6 => true,
                1 | 2 => self.target_only && target_is_entity,
                3 => self.param1 == 1,
                _ => false,
            },
            2 | 4 => true,
            _ => false,
        }
    }

    pub fn is_passive(&self) -> bool {
        self.skill_style == 3
    }

    pub fn is_buff_or_heal(&self) -> bool {
        self.skill_style == 2 || self.is_aura || ((self.target_self || self.target_ally) && !self.target_enemy)
    }

    /// Target curse/debuff skill (bùa chú Ngũ Độc / Thiên Nhẫn / Côn Lôn):
    /// `SkillStyle == 0`, `MisslesForm == 6`, `TargetEnemy == 1`, `StateSpecialId > 0`.
    pub fn is_curse(&self) -> bool {
        self.skill_style == 0 && self.missles_form == 6 && self.target_enemy && self.state_special_id > 0
    }

    /// Evaluates curse duration (in 18 FPS frames) and stat modifiers from `LvlSetScript`.
    pub fn evaluate_curse<S: ScriptSource + ?Sized>(&self, root: &S, skill_id: u16, skill_lv: i32) -> EvaluatedCurse {
        let lv = skill_lv.max(1);
        let attrs = eval_skill_script_attribs(root, &self.lvl_set_script, &self.lvl_settings, lv);
        let mut out = EvaluatedCurse {
            skill_id,
            level: lv,
            state_special_id: self.state_special_id,
            duration_frames: 0,
            ..Default::default()
        };
        for (k, (v1, v2, _v3)) in &attrs {
            if *v2 > 0 {
                out.duration_frames = out.duration_frames.max(*v2 as u64);
            }
            match k.as_str() {
                "poisontimereduce_p" => out.poison_time_reduce_p += *v1,
                "freezetimereduce_p" => out.freeze_time_reduce_p += *v1,
                "stuntimereduce_p" => out.stun_time_reduce_p += *v1,
                "poisonres_p" => out.poison_res_p += *v1,
                "fireres_p" => out.fire_res_p += *v1,
                "coldres_p" => out.cold_res_p += *v1,
                "lightingres_p" => out.light_res_p += *v1,
                "physicsres_p" => out.phys_res_p += *v1,
                "allres_p" => out.all_res_p += *v1,
                "adddefense_v" => out.def_add += *v1,
                "fastwalkrun_p" => out.walk_speed_p += *v1,
                "meleedamagereturn_p" => out.melee_return_p += *v1,
                "attackratingenhance_p" => out.ar_pct += *v1,
                "addphysicsdamage_p" => out.phys_dmg_p += *v1,
                "fasthitrecover_v" => out.hit_recover_v += *v1,
                "lifereplenish_v" => out.life_replenish_v += *v1,
                "deadlystrikeenhance_p" => out.deadly_strike_p += *v1,
                "castspeed_v" => out.cast_speed_v += *v1,
                "rangedamagereturn_p" => out.range_return_p += *v1,
                "manareplenish_v" => out.mana_replenish_v += *v1,
                _ => {}
            }
        }
        if out.duration_frames == 0 {
            out.duration_frames = 18 * 30;
        }
        out
    }

    /// Extra run speed (`skill_param1_v`) for `MisslesForm == 11` (`KNpc::DoRunAttack` `0x0809b9c0`).
    /// For skill 40 (Đoạn Hồn Thích): 4 at lv 1, 12 at lv 5, 24 at lv 20.
    pub fn run_attack_speed_bonus<S: ScriptSource + ?Sized>(&self, root: &S, skill_lv: i32) -> i32 {
        let lv = skill_lv.max(1);
        eval_skill_script_attribs(root, &self.lvl_set_script, &self.lvl_settings, lv)
            .get("skill_param1_v")
            .map(|(v1, _, _)| (*v1).max(0))
            .unwrap_or(0)
    }

    /// Area damage range in grid cells. Zero disables direct splash.
    pub fn aoe_cells(&self) -> i32 {
        if self.is_passive() || self.is_buff_or_heal() {
            return 0;
        }
        if self.missle_dmg_range > 1 || self.missle_is_range_dmg {
            self.missle_dmg_range.max(1)
        } else {
            0
        }
    }

    pub fn is_stationary_area_missile(&self) -> bool {
        self.missle_move_kind == 0
            && self.missle_life_time > 0
            && matches!(self.missles_form, 0 | 5 | 6)
            && (self.missle_is_range_dmg || self.missle_auto_explode)
    }

    /// Total waiting ticks between consecutive steps of `DoManyAttack` (`0x0809bb10`):
    /// `GetMissleGenerateTime(step).max(1)`.
    pub fn melee_step_frames(&self, step: usize, seed: u64) -> u32 {
        self.missle_generate_time(step, seed).max(1)
    }

    /// Total 18 FPS frames for `KNpc::DoManyAttack` (`0x0809bb10`, `SkillStyle == 1 && MisslesForm == 12`):
    /// loops `step in 0..child_skill_num.max(1)`, each step waiting `melee_step_frames(step, 0)`
    /// (`max(GetMissleGenerateTime(step), 1)`), then immediately calling `DoStand` + `SetProcessAI`
    /// without waiting `m_AttackFrame`.
    pub fn many_attack_total_frames(&self) -> u32 {
        let count = self.child_skill_num.max(1) as usize;
        (0..count)
            .map(|step| self.melee_step_frames(step, 0))
            .sum::<u32>()
            .max(1)
    }

    /// For `SkillStyle == 1` melee skills (`KNpc::CastMeleeSkill` `0x0809bfa0`),
    /// `ChildSkillId` is a child skill in `Skills.txt`, never a row in `Missles.txt`.
    pub fn melee_child_skill<'a>(&self, tables: &'a PlayerTables) -> Option<&'a SkillDef> {
        if self.skill_style != 1 || self.child_skill_id <= 0 {
            return None;
        }
        let child = tables.skill_def(self.child_skill_id as u16)?;
        (child.skill_style == 0).then_some(child)
    }

    /// Returns `true` when this skill spawns authoritative server missiles:
    /// `KSkill::Cast` (`0x08105b70`) requires `m_eSkillStyle == SKILL_SS_Missles` (`0`),
    /// `KSkill::CastZone` (`0x08107340`) requires `m_bBaseSkill != 0` and a valid missile row.
    /// Buffs, heals, passives, and curses keep their own dispatch paths.
    pub fn uses_server_missiles(&self) -> bool {
        self.skill_style == 0
            && self.has_missile
            && !self.client_send
            && !self.is_buff_or_heal()
            && !self.is_curse()
    }

    /// Flight time in 18 FPS ticks for ranged/thrown projectiles, matching client
    /// `spawn_skill_visuals` (`(dist / (speed.max(12) * 18)).clamp(min_dur, 0.85)`).
    /// Returns `0` for melee or stationary/instant skills.
    pub fn projectile_flight_frames(&self, skill_id: u16, dist: f64) -> u64 {
        if self.missle_move_kind == 0 || self.missle_speed <= 0 {
            return 0;
        }
        if self.is_melee && skill_id != 2 && self.attack_radius <= 120 {
            return 0;
        }
        let speed_per_sec = (self.missle_speed.max(12) as f64) * 18.0;
        let min_dur = if self.missle_move_kind == 7 { 0.34 } else { 0.14 };
        let secs = (dist.max(1.0) / speed_per_sec).clamp(min_dur, 0.85);
        (secs * 18.0).round().max(1.0) as u64
    }

    /// Mirrors `KSkill::GetMissleGenerateTime(int nNo)` (`KSkills.cpp:2178-2218`).
    /// Returns the delay in 18 FPS ticks before missile `idx` starts moving/colliding.
    pub fn missle_generate_time(&self, idx: usize, seed: u64) -> u32 {
        let wait = self.wait_time.max(0) as u32;
        let gen_data = self.msls_generate_data.max(0) as u32;
        let rand_val = |salt: u64, limit: u32| -> u32 {
            if limit == 0 {
                0
            } else {
                let mut x = seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                x ^= x >> 30;
                x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                x ^= x >> 27;
                (x as u32) % limit
            }
        };
        match self.msls_generate {
            // SKILL_MGS_SAMETIME
            1 => wait + gen_data,
            // SKILL_MGS_ORDER
            2 => wait + (idx as u32) * gen_data,
            // SKILL_MGS_RANDONORDER
            3 => {
                let base = wait + (idx as u32) * gen_data;
                if gen_data == 0 {
                    base
                } else if rand_val(idx as u64 ^ 1, 2) == 1 {
                    base + rand_val(idx as u64 ^ 2, gen_data)
                } else {
                    base.saturating_sub(rand_val(idx as u64 ^ 3, (gen_data / 2).max(1)))
                }
            }
            // SKILL_MGS_RANDONSAME
            4 => wait + rand_val(idx as u64 ^ 4, gen_data),
            // SKILL_MGS_CENTEREXTENDLINE
            5 => {
                if self.child_skill_num <= 1 {
                    wait
                } else {
                    let center = (self.child_skill_num / 2) as isize;
                    let dist = (idx as isize - center).unsigned_abs() as u32;
                    wait + dist * gen_data
                }
            }
            // SKILL_MGS_NULL (0) and any unknown style
            _ => wait,
        }
    }

    /// Mirrors `KSkill::OnMissleEvent` (`0x081057e0` in `jx_linux_y`, 6.0 Bạch Kim).
    /// - When `EventSkillLevel == -1`, inherits `parent_lv` (`this->m_ulLevel`).
    /// - `StartEvent` (`usEvent == 1`) returns `None` in `jx_linux_y::OnMissleEvent`.
    pub fn event_skill_for(&self, kind: MissleEventKind, parent_lv: i32) -> Option<(u16, i32)> {
        let lv = if self.event_skill_level == -1 {
            parent_lv
        } else {
            self.event_skill_level
        };
        if !(1..64).contains(&lv) {
            return None;
        }
        let sid = match kind {
            MissleEventKind::Start => return None,
            MissleEventKind::Fly if self.fly_event && self.fly_skill_id > 0 => self.fly_skill_id,
            MissleEventKind::Collide if self.collide_event && self.collide_skill_id > 0 => self.collide_skill_id,
            MissleEventKind::Vanish if self.vanished_event && self.vanished_skill_id > 0 => self.vanished_skill_id,
            _ => return None,
        };
        Some((sid, lv))
    }

    /// Mirrors `KSkill::OnStartEvent` (`0x08107780` in `jx_linux_y`, 6.0 Bạch Kim).
    /// Called at the end of `CastMissles` (`0x081039e0`) — separate from `OnMissleEvent`
    /// (`0x081057e0`) — with the parent's launcher and target parameters.
    /// When `EventSkillLevel == -1`, inherits `parent_lv` (`this->m_ulLevel`).
    pub fn start_event_skill_for(&self, parent_lv: i32) -> Option<(u16, i32)> {
        if !self.start_event || self.start_skill_id == 0 || usize::from(self.start_skill_id) >= 2000 {
            return None;
        }
        let lv = if self.event_skill_level == -1 {
            parent_lv
        } else {
            self.event_skill_level
        };
        if !(1..64).contains(&lv) {
            return None;
        }
        Some((self.start_skill_id, lv))
    }

    pub fn mana_cost(&self, level: i32) -> i32 {
        let lv = level.max(1);
        if self.req_level >= 150 {
            28 + lv
        } else if self.req_level >= 120 {
            22 + lv
        } else if self.req_level >= 80 {
            16 + lv / 2
        } else if self.req_level >= 50 {
            10 + lv / 2
        } else if self.req_level >= 20 {
            6 + lv / 3
        } else {
            4
        }
    }

    /// Returns a cloned `SkillDef` with per-level Lua overrides applied
    /// (`LoadSkillLevelData` `0x08102b70` / `AddMagicAttribute` `0x081023e0`).
    pub fn resolved_at_level<S: ScriptSource + ?Sized>(&self, root: &S, level: i32) -> SkillDef {
        let mut out = self.clone();
        if self.lvl_set_script.is_empty() || self.lvl_settings.is_empty() {
            return out;
        }
        let attrs = eval_skill_script_attribs(root, &self.lvl_set_script, &self.lvl_settings, level.max(1));
        if let Some(&(v1, _, _)) = attrs.get("skill_misslenum_v") {
            if v1 > 0 {
                out.child_skill_num = v1;
            }
        }
        if let Some(&(v1, _, _)) = attrs.get("skill_misslesform_v") {
            out.missles_form = v1;
        }
        if let Some(&(v1, _, _)) = attrs.get("missle_speed_v") {
            if v1 > 0 {
                out.missle_speed = v1;
            }
        }
        if let Some(&(v1, _, _)) = attrs.get("missle_lifetime_v") {
            if v1 > 0 {
                out.missle_life_time = v1;
            }
        }
        if let Some(&(v1, _, _)) = attrs.get("skill_param1_v") {
            out.param1 = v1;
        }
        if let Some(&(v1, _, _)) = attrs.get("skill_param2_v") {
            out.param2 = v1;
        }
        if let Some(&(v1, _, v3)) = attrs.get("skill_startevent") {
            out.start_event = v1 > 0;
            out.start_skill_id = v3.max(0) as u16;
        }
        if let Some(&(v1, _, _)) = attrs.get("skill_attackradius") {
            if v1 > 0 {
                out.attack_radius = v1;
            }
        }
        if let Some(&(v1, _, _)) = attrs.get("skill_eventskilllevel") {
            out.event_skill_level = v1;
        }
        if let Some(&(v1, _, v3)) = attrs.get("skill_collideevent") {
            out.collide_event = v1 > 0;
            out.collide_skill_id = v3.max(0) as u16;
        }
        if let Some(&(v1, v2, v3)) = attrs.get("skill_flyevent") {
            out.fly_event = v1 > 0;
            if v2 > 0 {
                out.fly_event_time = v2;
            }
            out.fly_skill_id = v3.max(0) as u16;
        }
        if let Some(&(v1, _, v3)) = attrs.get("skill_vanishedevent") {
            out.vanished_event = v1 > 0;
            out.vanished_skill_id = v3.max(0) as u16;
        }
        out
    }

    /// `(cost_type, cost)` from Lua `skill_costtype_v` / `skill_cost_v` when declared,
    /// falling back to `Skills.txt` `SkillCostType` / `CostValue` (`KSkill::GetSkillCost` `0x08107e70`,
    /// `KSkill::GetSkillCostType` `0x08107e80`, `KSkill::AddMagicAttribute` `0x081023e0`).
    /// Duplicate `LvlSetting` entries apply in order (last declaration wins).
    pub fn skill_cost_at_level<S: ScriptSource + ?Sized>(&self, root: &S, level: i32) -> (u8, i32) {
        let lv = level.max(1);
        let has_cost = self
            .lvl_settings
            .iter()
            .any(|(name, _)| name.trim().eq_ignore_ascii_case("skill_cost_v"));
        let has_type = self
            .lvl_settings
            .iter()
            .any(|(name, _)| name.trim().eq_ignore_ascii_case("skill_costtype_v"));
        if !has_cost && !has_type {
            return (self.skill_cost_type, self.cost_value);
        }
        let attrs = eval_skill_script_attribs(root, &self.lvl_set_script, &self.lvl_settings, lv);
        let cost_type = if has_type {
            attrs
                .get("skill_costtype_v")
                .map(|&(v1, _, _)| v1.clamp(0, u8::MAX as i32) as u8)
                .unwrap_or(self.skill_cost_type)
        } else {
            self.skill_cost_type
        };
        let cost = if has_cost {
            attrs
                .get("skill_cost_v")
                .map(|&(v1, _, _)| v1)
                .unwrap_or(self.cost_value)
        } else {
            self.cost_value
        };
        (cost_type, cost)
    }

    /// Skill cost value at `level` (delegates to `skill_cost_at_level`).
    pub fn mana_cost_at_level<S: ScriptSource + ?Sized>(&self, root: &S, level: i32) -> i32 {
        self.skill_cost_at_level(root, level).1
    }

    /// Target skill ID and practice EXP gain per hit from Lua `addskillexp1` (`v1`, `v2`),
    /// matching `KSkill::AddMagicAttribute` (`0x081023e0`, case `0x49`):
    /// `nValue[0] = (v1 == 0) ? m_dwId : v1`, `nValue[1] = v2`.
    /// Defaults to `(self.id, 1)` when `addskillexp1` is absent or `v2 <= 0`.
    pub fn skill_exp_award_at_level<S: ScriptSource + ?Sized>(&self, root: &S, level: i32) -> (u16, i64) {
        let lv = level.max(1);
        if self
            .lvl_settings
            .iter()
            .any(|(name, _)| name.trim().eq_ignore_ascii_case("addskillexp1"))
        {
            let attrs = eval_skill_script_attribs(root, &self.lvl_set_script, &self.lvl_settings, lv);
            if let Some(&(v1, v2, _v3)) = attrs.get("addskillexp1") {
                let target_id = if v1 > 0 && v1 <= u16::MAX as i32 {
                    v1 as u16
                } else {
                    self.id
                };
                let gain = if v2 > 0 { v2 as i64 } else { 1 };
                return (target_id, gain);
            }
        }
        (self.id, 1)
    }

    /// Practice EXP gain per hit from Lua `addskillexp1` (`v2`), defaulting to `1` per Bạch Kim 6.0.
    pub fn skill_exp_gain_at_level<S: ScriptSource + ?Sized>(&self, root: &S, level: i32) -> i64 {
        self.skill_exp_award_at_level(root, level).1
    }

    /// Required practice EXP for `level -> level + 1` from Lua `skill_skillexp_v`,
    /// falling back to `skill_exp_to_next(level)`.
    pub fn skill_exp_to_next_at_level<S: ScriptSource + ?Sized>(&self, root: &S, level: i32) -> i64 {
        if level <= 0 || level >= 20 {
            return 0;
        }
        if self
            .lvl_settings
            .iter()
            .any(|(name, _)| name.trim().eq_ignore_ascii_case("skill_skillexp_v"))
        {
            let attrs = eval_skill_script_attribs(root, &self.lvl_set_script, &self.lvl_settings, level);
            if let Some(&(v1, _, _)) = attrs.get("skill_skillexp_v") {
                if v1 > 0 {
                    return v1 as i64;
                }
            }
        }
        skill_exp_to_next(level)
    }

    pub fn is_outer_attack(&self) -> bool {
        self.is_physical
    }

    pub fn has_physics_enhance_attr(&self, attrs: &HashMap<String, (i32, i32, i32)>) -> bool {
        self.is_physical
            || attrs
                .get("physicsenhance_p")
                .is_some_and(|(v1, _, _)| *v1 != 0)
    }

    fn roll_triple(triple: (i32, i32, i32), seed: u64) -> i32 {
        let (v1, _v2, v3) = triple;
        if v3 > v1 {
            damage_roll(v1, v3, seed)
        } else {
            v1
        }
    }

    pub fn detect_element_from_attrs(
        attrs: &HashMap<String, (i32, i32, i32)>,
        _skill_id: u16,
    ) -> Option<SkillElement> {
        let has_nonzero = |key: &str| {
            attrs
                .get(key)
                .is_some_and(|(v1, _, v3)| *v1 != 0 || *v3 != 0)
        };
        if has_nonzero("poisondamage_v") || has_nonzero("addpoisondamage_v") || has_nonzero("addpoisonmagic_v") {
            return Some(SkillElement::Poison);
        }
        if has_nonzero("colddamage_v") || has_nonzero("addcolddamage_v") || has_nonzero("addcoldmagic_v") {
            return Some(SkillElement::Cold);
        }
        if has_nonzero("firedamage_v") || has_nonzero("addfiredamage_v") || has_nonzero("addfiremagic_v") {
            return Some(SkillElement::Fire);
        }
        if has_nonzero("lightingdamage_v") || has_nonzero("addlightingdamage_v") || has_nonzero("addlightingmagic_v") {
            return Some(SkillElement::Light);
        }
        None
    }

    pub fn evaluate_skill_damage<S: ScriptSource + ?Sized>(
        root: &S,
        sdef: Option<&SkillDef>,
        skill_id: u16,
        base_dmg: i32,
        skill_lv: i32,
        seed: u64,
    ) -> EvaluatedSkillDamage {
        Self::evaluate_skill_damage_with_passives_and_energy(
            root, None, &[], sdef, skill_id, base_dmg, skill_lv, 0, seed,
        )
    }

    /// Evaluates Bạch Kim 6.0-aligned outer vs inner skill damage from `Skills.txt` + `GetSkillLevelData`,
    /// combining any learned passive/support skills (`skill_style == 3` and `id != skill_id`)
    /// generically across all sects and elements (`Poison`, `Cold`, `Fire`, `Light`, `Physics`).
    pub fn evaluate_skill_damage_with_passives<S: ScriptSource + ?Sized>(
        root: &S,
        tables: Option<&PlayerTables>,
        learned_skills: &[PlayerSkill],
        sdef: Option<&SkillDef>,
        skill_id: u16,
        base_dmg: i32,
        skill_lv: i32,
        seed: u64,
    ) -> EvaluatedSkillDamage {
        Self::evaluate_skill_damage_with_passives_and_energy(
            root,
            tables,
            learned_skills,
            sdef,
            skill_id,
            base_dmg,
            skill_lv,
            0,
            seed,
        )
    }

    /// Evaluates skill damage with the caster's current Energy (`KPlayer::GetEngergyDamage`, `0x080bf2a0`).
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_skill_damage_with_passives_and_energy<S: ScriptSource + ?Sized>(
        root: &S,
        tables: Option<&PlayerTables>,
        learned_skills: &[PlayerSkill],
        sdef: Option<&SkillDef>,
        skill_id: u16,
        base_dmg: i32,
        skill_lv: i32,
        energy: i32,
        seed: u64,
    ) -> EvaluatedSkillDamage {
        Self::evaluate_skill_damage_with_passives_and_weapon(
            root,
            tables,
            learned_skills,
            sdef,
            skill_id,
            base_dmg,
            skill_lv,
            energy,
            None,
            seed,
        )
    }

    /// Evaluates skill damage with Energy and the caster's equipped weapon code (`-1` unarmed),
    /// filtering passive `addphysicsdamage_p` lines by param 3 per `AddPhysicsDamageP` (`0x080b18a0`)
    /// while keeping weapon-independent passive attributes (e.g. `attackratingenhance_p`,
    /// `deadlystrikeenhance_p`) active for all weapons per `CastPassivitySkill` (`0x08100ab0`).
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_skill_damage_with_passives_and_weapon<S: ScriptSource + ?Sized>(
        root: &S,
        tables: Option<&PlayerTables>,
        learned_skills: &[PlayerSkill],
        sdef: Option<&SkillDef>,
        skill_id: u16,
        base_dmg: i32,
        skill_lv: i32,
        energy: i32,
        weapon_code: Option<i32>,
        seed: u64,
    ) -> EvaluatedSkillDamage {
        Self::evaluate_skill_damage_with_passives_weapon_and_enhance(
            root,
            tables,
            learned_skills,
            sdef,
            skill_id,
            base_dmg,
            skill_lv,
            energy,
            weapon_code,
            0,
            seed,
        )
    }

    /// Like [`Self::evaluate_skill_damage_with_passives_and_weapon`], also folding
    /// `extra_weapon_pct` (`addphysicsdamage_p` from equipment attr 126 and active buffs/auras)
    /// into `KPlayer::GetWeaponEnhance()` (`0x080c3bb0`) so it is added linearly AFTER
    /// `physicsenhance_p` and `synergy_pct` in `KNpc::CalcPhysicsAttribDamage` (`0x080925f0`).
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_skill_damage_with_passives_weapon_and_enhance<S: ScriptSource + ?Sized>(
        root: &S,
        tables: Option<&PlayerTables>,
        learned_skills: &[PlayerSkill],
        sdef: Option<&SkillDef>,
        skill_id: u16,
        base_dmg: i32,
        skill_lv: i32,
        energy: i32,
        weapon_code: Option<i32>,
        extra_weapon_pct: i32,
        seed: u64,
    ) -> EvaluatedSkillDamage {
        let lv = skill_lv.max(1);
        let is_basic = CharacterStats::is_basic_attack(skill_id);
        // Basic attacks (1, 2, 53) still receive all learned `SkillStyle == 3` passive attributes
        // per `KSkill::CastPassivitySkill` (`0x08100ab0`).
        let d_opt = if is_basic {
            None
        } else {
            let Some(d) = sdef else {
                let total = (base_dmg + lv * 8).max(1);
                return EvaluatedSkillDamage {
                    phys_dmg: total,
                    elem_dmg: 0,
                    elem: None,
                    is_outer: true,
                    phys_base_in: base_dmg.max(1),
                    ..Default::default()
                };
            };
            // Pure curse/debuff skills (e.g. 72 Xuyên Tâm Độc Thích, 73 Vạn Độc Thực Tâm, 390 Đoạn Cân Hủ Cốt,
            // 64 Băng Lam Huyền Tinh) deal NO direct or DoT damage — they must never inherit passive poison/damage lines.
            if d.is_curse() {
                return EvaluatedSkillDamage::default();
            }
            Some(d)
        };

        let ordered_attrs = if let Some(d) = d_opt {
            eval_skill_script_attribs_ordered(root, &d.lvl_set_script, &d.lvl_settings, lv)
        } else {
            Vec::new()
        };
        let mut physical = PhysicalSkillDamage {
            weapon_percent: extra_weapon_pct,
            ..Default::default()
        };
        physical.add_source(&ordered_attrs, weapon_code);
        let mut attrs: HashMap<String, (i32, i32, i32)> = ordered_attrs.into_iter().collect();
        let ar_pct = attrs.get("attackrating_p").map(|(v1, _, _)| *v1).unwrap_or(0);
        let has_skill_cold = attrs.get("colddamage_v").is_some_and(|(v1, _, _)| *v1 > 0);
        let mut passive_add_cold_time = 0u64;

        let mut synergy_pct = 0i32;
        // Generic passive/support skill aggregation across all sects & elements:
        // 1) any learned passive (`skill_style == 3`) contributes its attributes to the active skill;
        // 2) any learned skill with `addskilldamage1..6` targeting `skill_id` adds its `%` synergy.
        if let Some(tbl) = tables {
            for sk in learned_skills {
                if sk.id == skill_id || sk.level <= 0 {
                    continue;
                }
                let Some(pdef) = tbl.skill_def(sk.id) else {
                    continue;
                };
                if pdef.skill_style == 3 {
                    let pordered = eval_skill_script_attribs_ordered(root, &pdef.lvl_set_script, &pdef.lvl_settings, sk.level);
                    physical.add_source(&pordered, weapon_code);
                    let pattrs: HashMap<String, (i32, i32, i32)> = pordered.into_iter().collect();
                    if let Some(&(cv, _, _)) = pattrs.get("addcolddamage_v") {
                        passive_add_cold_time = passive_add_cold_time.max(cold_time_from_add_cold_damage_v(cv));
                    }
                    for (k, (pv1, pv2, pv3)) in pattrs {
                        if matches!(k.as_str(), "addphysicsdamage_p" | "physicsdamage_v" | "physicsenhance_p") {
                            continue;
                        }
                        let entry = attrs.entry(k).or_insert((0, 0, 0));
                        entry.0 += pv1;
                        if pv2 > 0 && entry.1 == 0 {
                            entry.1 = pv2;
                        }
                        if pv3 > 0 && entry.2 == 0 {
                            entry.2 = pv3;
                        }
                    }
                } else if pdef
                    .lvl_settings
                    .iter()
                    .any(|(name, _)| name.trim().to_ascii_lowercase().starts_with("addskilldamage"))
                {
                    let sattrs = eval_skill_script_attribs(root, &pdef.lvl_set_script, &pdef.lvl_settings, sk.level);
                    for (k, (target_id, _, pct)) in sattrs {
                        if k.starts_with("addskilldamage") && target_id == skill_id as i32 && pct > 0 {
                            synergy_pct += pct;
                        }
                    }
                }
            }
        }

        let is_outer = is_basic
            || d_opt.is_some_and(|d| d.has_physics_enhance_attr(&attrs))
            || physical.percent != 0;
        let elem = Self::detect_element_from_attrs(&attrs, skill_id);

        let mut phys_dmg = 0i32;
        let mut phys_base_in = 0i32;
        let mut weapon_enh_pct = 0i32;
        let mut weapon_enh_phys = 0i32;
        let mut elem_dmg = 0i32;
        let mut passive_elem_dmg = 0i32;
        let mut elem_channels = [0i32; 5]; // [phys, cold, fire, light, poison]
        let mut passive_channels = [0i32; 5];
        let mut weapon_fire = 0i32;
        let mut weapon_light = 0i32;
        let mut light_gap = 0i32;
        let mut fire_min = 0i32;
        let mut fire_max = 0i32;
        let mut fire_rolled = 0i32;
        let mut fire_seed = 0u64;

        if is_outer {
            let enh_pct = physical.percent;
            let add_phys_v = attrs
                .get("addphysicsdamage_v")
                .map(|&t| Self::roll_triple(t, seed ^ 0x1102))
                .unwrap_or(0);
            phys_base_in = base_dmg.max(1) + add_phys_v;
            weapon_enh_pct = physical.weapon_percent;
            let mut outer_phys = (phys_base_in * (100 + enh_pct).max(0)) / 100;
            if let Some(t) = physical.flat {
                outer_phys += Self::roll_triple(t, seed ^ 0x1101);
            }
            // Mirrors `KNpc::CalcPhysicsAttribDamage` (`0x080925f0`): `GetWeaponEnhance()`
            // (`addphysicsdamage_p`, e.g. Bổng pháp) is added AFTER `synergy_pct`.
            weapon_enh_phys = (phys_base_in * weapon_enh_pct) / 100;
            phys_dmg = outer_phys.max(1);
        } else {
            if let Some(t) = physical.flat {
                let rolled = Self::roll_triple(t, seed ^ 0x2201);
                elem_dmg += rolled;
                elem_channels[0] += rolled;
            }
            // `KNpc::CalcPhysicsAttribDamage` (`0x080925f0`): only for a skill with physical damage.
            let has_phys = physical.flat.is_some_and(|(v1, _, _)| v1 > 0);
            if let Some(&t) = attrs.get("addphysicsmagic_v").filter(|_| has_phys) {
                let rolled = Self::roll_triple(t, seed ^ 0x2202);
                passive_elem_dmg += rolled;
                passive_channels[0] += rolled;
            }
            if let Some(&(pct, _, _)) = attrs.get("magicdamage_p") {
                let rolled = (lv * 10 * (100 + pct).max(0)) / 100;
                elem_dmg += rolled;
                elem_channels[0] += rolled;
            }
        }

        for (key, salt, ch_idx) in [
            ("colddamage_v", 0x3301u64, 1usize),
            ("firedamage_v", 0x3304, 2usize),
            ("lightingdamage_v", 0x3307, 3usize),
            ("magicdamage_v", 0x330A, 0usize),
        ] {
            if let Some(&t) = attrs.get(key) {
                let rolled = Self::roll_triple(t, seed ^ salt);
                elem_dmg += rolled;
                elem_channels[ch_idx] += rolled;
                if key == "lightingdamage_v" {
                    light_gap = (t.2 - rolled).max(0);
                }
                if key == "firedamage_v" && t.0 > 0 {
                    fire_min = t.0;
                    fire_max = t.2.max(t.0);
                    fire_rolled = rolled;
                    fire_seed = seed ^ salt;
                }
            }
        }
        if is_outer {
            if let Some(&t) = attrs.get("addcolddamage_v") {
                let rolled = Self::roll_triple(t, seed ^ 0x3302);
                passive_elem_dmg += rolled;
                passive_channels[1] += rolled;
            }
            weapon_fire = attrs.get("addfiredamage_v").map_or(0, |&t| Self::roll_triple(t, seed ^ 0x3305));
            weapon_light = attrs.get("addlightingdamage_v").map_or(0, |&t| Self::roll_triple(t, seed ^ 0x3308));
        } else {
            // `KNpc::CalcColdAttribDamage` (`0x08092810`, `0x0809283d..0x08092842`):
            // `addcoldmagic_v` only applies when the skill itself has `colddamage_v` with `nValue[0] > 0`.
            if has_skill_cold {
                if let Some(&t) = attrs.get("addcoldmagic_v") {
                    let rolled = Self::roll_triple(t, seed ^ 0x3303u64);
                    passive_elem_dmg += rolled;
                    passive_channels[1] += rolled;
                }
            }
            // `KNpc::CalcLightAttribDamage` (`0x08092960`): `addlightingmagic_v` only applies when
            // the skill itself has `lightingdamage_v` with `nValue[0] > 0`.
            if attrs.get("lightingdamage_v").is_some_and(|(v1, _, _)| *v1 > 0) {
                if let Some(&t) = attrs.get("addlightingmagic_v") {
                    let rolled = Self::roll_triple(t, seed ^ 0x3309);
                    passive_elem_dmg += rolled;
                    passive_channels[3] += rolled;
                }
            }
            // `CalcColdAttribDamage` (`0x08092810`), `CalcFireAttribDamage` (`0x08092c10`),
            // and `CalcLightAttribDamage` (`0x08092960`) all add Energy for inner skills.
            for (key, ch_idx) in [
                ("colddamage_v", 1usize),
                ("firedamage_v", 2usize),
                ("lightingdamage_v", 3usize),
            ] {
                if attrs.get(key).is_some_and(|(v1, _, _)| *v1 > 0) {
                    let e = energy.max(0);
                    passive_elem_dmg += e;
                    passive_channels[ch_idx] += e;
                }
            }
            if attrs.get("firedamage_v").is_some_and(|(v1, _, _)| *v1 > 0) {
                let f = attrs
                    .get("addfiremagic_v")
                    .map_or(0, |&t| Self::roll_triple(t, seed ^ 0x3306));
                passive_elem_dmg += f;
                passive_channels[2] += f;
            }
        }

        // `KNpc::CalcPoisonAttribDamage` (`0x08092a90`):
        // 1. Capture raw `poisondamage_v` (v1, total_frames, interval).
        // 2. Apply `synergy_pct` ONLY to base `poisondamage_v` before mixing.
        // 3. Mix ONCE with `addpoison*` (+ `energy` for inner skills when `poisondamage_v > 0`)
        //    using `t2 = 60, c2 = 10` and `c1` shortened by `poisonenhance_p`.
        let mut poison_base = (0i32, 0u64, 0u64);
        if let Some(&(v1, v2, v3)) = attrs.get("poisondamage_v") {
            if v1 > 0 {
                let c = if v3 > 0 { v3 as u64 } else { 10 };
                let t = if v2 > 0 { v2 as u64 } else { 60 };
                poison_base = (v1, t.max(c), c);
            }
        }
        // Keep outer (`addpoisondamage_v`) and inner (`addpoisonmagic_v`) strictly separated.
        let add_poison_key = if is_outer {
            "addpoisondamage_v"
        } else {
            "addpoisonmagic_v"
        };
        let poison_passive_add = attrs
            .get(add_poison_key)
            .map(|&(v1, _, _)| v1.max(0))
            .unwrap_or(0);
        let poison_energy = if !is_outer && poison_base.0 > 0 {
            energy.max(0)
        } else {
            0
        };
        let passive_poison_enh = attrs
            .get("poisonenhance_p")
            .map(|(v1, _, _)| (*v1).max(0))
            .unwrap_or(0);

        let cold_enh = attrs
            .get("coldenhance_p")
            .map(|(v1, _, _)| (*v1).max(0))
            .unwrap_or(0);
        let mut slow_frames = attrs
            .get("colddamage_v")
            .and_then(|(_, v2, _)| (*v2 > 0).then_some(*v2 as u64))
            .unwrap_or(0);
        // `KNpc::CalcColdAttribDamage` (`0x08092810`):
        // - Skill part: `nValue[1] = skill.nValue[1] + m_CurrentColdEnhance` (even when `skill.nValue[1] == 0`).
        // - Outer part: `max(nValue[1], addcolddamage_time + m_CurrentColdEnhance)`.
        if has_skill_cold && cold_enh > 0 {
            slow_frames = slow_frames.saturating_add(cold_enh as u64);
        }
        if is_outer && passive_add_cold_time > 0 {
            let outer_t = passive_add_cold_time.saturating_add(cold_enh as u64);
            slow_frames = slow_frames.max(outer_t);
        }
        let stun_frames = attrs
            .get("stun_p")
            .or_else(|| attrs.get("stun_v"))
            .and_then(|(_, v2, _)| (*v2 > 0).then_some(*v2 as u64))
            .unwrap_or(0);

        let has_stun_only = stun_frames > 0
            || attrs.get("stun_p").is_some_and(|(v1, _, _)| *v1 > 0)
            || attrs.get("stun_v").is_some_and(|(v1, _, _)| *v1 > 0);
        let has_poison = poison_base.0 > 0 || (is_outer && poison_passive_add > 0);
        if phys_dmg == 0 && elem_dmg == 0 && passive_elem_dmg == 0 && !has_stun_only && !has_poison {
            if elem.is_some() {
                elem_dmg = (lv * 10).max(1);
            } else {
                phys_dmg = base_dmg.max(1);
            }
        }
        if synergy_pct > 0 {
            let mult = 100 + synergy_pct;
            if phys_dmg > 0 {
                phys_dmg = (phys_dmg * mult / 100).max(1);
            }
            if elem_dmg > 0 {
                elem_dmg = (elem_dmg * mult / 100).max(1);
            }
            for ch in &mut elem_channels {
                if *ch > 0 {
                    *ch = (*ch * mult / 100).max(1);
                }
            }
            light_gap = light_gap * mult / 100;
            if fire_min > 0 {
                fire_min = (fire_min * mult / 100).max(1);
            }
            if fire_max > 0 {
                fire_max = (fire_max * mult / 100).max(1);
            }
            if fire_rolled > 0 {
                fire_rolled = (fire_rolled * mult / 100).max(1);
            }
            // `KNpc::CalcPoisonAttribDamage` (`0x08092bba`): synergy scales ONLY base `poisondamage_v` before mixing.
            if poison_base.0 > 0 {
                poison_base.0 = (poison_base.0 * mult / 100).max(1);
            }
        }
        if weapon_enh_phys != 0 {
            phys_dmg = (phys_dmg + weapon_enh_phys).max(1);
        }
        if passive_elem_dmg != 0 {
            elem_dmg = (elem_dmg + passive_elem_dmg).max(0);
        }
        for i in 0..5 {
            if passive_channels[i] != 0 {
                elem_channels[i] = (elem_channels[i] + passive_channels[i]).max(0);
            }
        }

        let mut eval = EvaluatedSkillDamage {
            phys_dmg,
            elem_dmg,
            elem,
            slow_frames,
            stun_frames,
            stun_pct: attrs.get("stun_p").map(|(v1, _, _)| *v1).unwrap_or(0),
            ar_pct,
            light_enh: attrs.get("lightingenhance_p").map(|(v1, _, _)| *v1).unwrap_or(0),
            light_gap,
            is_outer,
            has_skill_cold,
            cold_enh,
            add_cold_time: passive_add_cold_time,
            eq_fire: weapon_fire,
            eq_light: weapon_light,
            fire_enh: attrs.get("fireenhance_p").map_or(0, |&(value, _, _)| value),
            fire_min,
            fire_max,
            fire_rolled,
            fire_seed,
            ignore_def: attrs.get("ignoredefense_p").map(|(v1, _, _)| (*v1).clamp(0, 100)).unwrap_or(0),
            // Mirrors `jx_linux_y`: deadly strike only applies to physical/outer attacks.
            deadly_pct: if is_outer {
                attrs.get("deadlystrike_p").map(|(v1, _, _)| *v1).unwrap_or(0)
                    + attrs.get("deadlystrikeenhance_p").map(|(v1, _, _)| *v1).unwrap_or(0)
            } else {
                0
            },
            fatally_strike_pct: attrs.get("fatallystrike_p").map(|(v1, _, _)| (*v1).max(0)).unwrap_or(0),
            steal_life: attrs.get("steallife_p").map(|(v1, _, _)| *v1).unwrap_or(0),
            steal_mana: attrs.get("stealmana_p").map(|(v1, _, _)| *v1).unwrap_or(0),
            poison_enh: passive_poison_enh,
            series: d_opt.map_or(0, |d| d.series),
            do_hurt: attrs
                .get("skill_dohurt")
                .map(|(v1, _, _)| (*v1).clamp(0, 100))
                .unwrap_or_else(|| d_opt.map_or(0, |d| d.do_hurt)),
            series_damage_p: attrs.get("seriesdamage_p").map(|(v1, _, _)| *v1).unwrap_or(0),
            elem_channels,
            poison_base,
            poison_passive_add,
            poison_energy,
            phys_base_in,
            weapon_enh_pct,
            ..Default::default()
        };
        if has_poison {
            eval.recompute_poison(0, passive_poison_enh);
        }
        eval
    }
}

#[derive(Clone)]
pub struct PlayerTables {
    pub walk_speed: i32,
    pub run_speed: i32,
    pub attack_frame: i32,
    pub cast_frame: i32,
    /// `BaseValue.ini` `HurtFrame`: base stagger length of a player (`KNpc::Load` `0x080a0d40`).
    pub hurt_frame: i32,
    pub level_exp: Vec<i32>,
    pub series: [SeriesGrowth; 5],
    pub skills: HashMap<u16, SkillDef>,
    pub skill_by_name: HashMap<String, u16>,
    /// `level_lead_exp.txt` rows: (lead EXP threshold to leave the level, party member count).
    pub lead_levels: Vec<(i64, i32)>,
    /// `level_add.txt` `LeadExpShare` per series (KLevelAdd::GetLeadExpShare).
    pub lead_exp_share: [i32; 5],
    /// `PKRate.ini` and `PKPunish.txt`.
    pub pk: crate::pk_config::PkConfig,
    /// Data-driven faction definitions (IDs, aliases, elements, camps, skill lists).
    pub factions: std::sync::Arc<FactionTable>,
    /// Memoized Lua `skill_attackradius` lookups keyed by `(skill_id, level)`.
    pub skill_range_cache: std::sync::Arc<std::sync::Mutex<HashMap<(u16, i32), i32>>>,
}

impl Default for PlayerTables {
    fn default() -> Self {
        Self {
            walk_speed: 5,
            run_speed: 10,
            attack_frame: 18,
            cast_frame: 18,
            hurt_frame: 12,
            level_exp: vec![100],
            series: std::array::from_fn(|_| SeriesGrowth::default()),
            skills: HashMap::new(),
            skill_by_name: HashMap::new(),
            lead_levels: Vec::new(),
            lead_exp_share: [25; 5],
            pk: crate::pk_config::PkConfig::default(),
            factions: std::sync::Arc::new(FactionTable::default()),
            skill_range_cache: std::sync::Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }
}

/// `TASKVALUE_REPUTE` in `KTaskFuns.h`: the saved task value that holds the reputation.
pub const TASK_REPUTE: i32 = 100;
/// `KPlayer::GetDisabledFuncFlag` (`0x080c05e0`) / `SetDisabledFuncFlag` (`0x080c0720`) task slot (`0x87`).
pub const TASK_DISABLED_FUNC_FLAG: i32 = 135;
pub const DISABLED_FUNC_TEAM: i32 = 0x0000_0400;
pub const DISABLED_FUNC_STALL: i32 = 0x0000_0800;
pub const DISABLED_FUNC_TOWN_P: i32 = 0x0010_0000;
pub const DISABLED_FUNC_HEART: i32 = 0x0020_0000;
pub const MAX_LEVEL: i32 = 200;
/// `PLAYER_LEVEL_ADD_ATTRIBUTE`
const ATTR_POINTS_PER_LEVEL: i32 = 5;
/// Strength, dexterity, vitality and energy of a new character of each element
/// (`DoClearPropCore` in `路人_叛僧.lua`).
const BASE_STATS: [[i32; 4]; 5] = [[35, 25, 25, 15], [20, 35, 20, 25], [25, 25, 25, 25], [30, 20, 30, 20], [20, 15, 25, 40]];
/// Task value whose four bytes are the stats that a stat reset keeps.
pub const TASK_BONUS_STATS: i32 = 88;

/// `MAX_LEAD_LEVEL` in `KPlayerSet.h`.
pub const MAX_LEAD_LEVEL: i32 = 100;

/// Authentic JX1 `KNpc::DoSkill` / `KNpc::DoAttack` frame duration formula:
/// `nTotalFrame = base_frame * 100 / (100 + speed)` at 18 FPS.
pub fn action_total_frames(base_frame: i32, speed: i32) -> i32 {
    let base = i64::from(base_frame.max(1));
    let denom = (100 + i64::from(speed)).max(10);
    (base * 100 / denom).clamp(1, i64::from(i32::MAX)) as i32
}

impl PlayerTables {
    /// Party members (leader excluded) a leader of `level` can lead (KTeamLeadExp::GetMemNumFromLevel).
    pub fn lead_member_count(&self, level: i32) -> i32 {
        if level < 1 {
            return 1;
        }
        self.lead_levels.get(level as usize - 1).map(|r| r.1).unwrap_or(1)
    }

    /// Lead EXP needed to leave `level` (KTeamLeadExp::GetLevelExp).
    pub fn lead_threshold(&self, level: i32) -> i64 {
        if level < 1 {
            return 0;
        }
        self.lead_levels.get(level as usize - 1).map(|r| r.0).unwrap_or(0)
    }

    /// First level whose threshold is above `exp` (KTeamLeadExp::GetLevel).
    pub fn lead_level_for(&self, exp: i64) -> i32 {
        if exp <= 0 {
            return 1;
        }
        self.lead_levels
            .iter()
            .position(|r| exp < r.0)
            .map(|i| i as i32 + 1)
            .unwrap_or(MAX_LEAD_LEVEL)
            .min(MAX_LEAD_LEVEL)
    }

    pub fn next_exp(&self, level: i32) -> i32 {
        let idx = level.saturating_sub(1) as usize;
        self.level_exp
            .get(idx)
            .copied()
            .filter(|&v| v > 0)
            .unwrap_or_else(|| self.level_exp.last().copied().unwrap_or(100))
    }

    pub fn skill_limits(&self, id: u16) -> (i32, i32) {
        self.skills
            .get(&id)
            .map(|d| (d.req_level, d.max_level))
            .unwrap_or((0, 1))
    }

    pub fn skill_id_by_name(&self, name: &str) -> Option<u16> {
        self.skill_by_name.get(name.trim()).copied()
    }

    pub fn skill_range(&self, id: u16) -> i32 {
        self.skills.get(&id).map(|d| d.attack_radius).unwrap_or(75)
    }

    /// Evaluates `skill_attackradius` from the skill's Lua level script when declared,
    /// falling back to the static `AttackRadius` column in `Skills.txt`.
    pub fn skill_range_at_level<S: ScriptSource + ?Sized>(&self, root: &S, id: u16, level: i32) -> i32 {
        let lv = level.max(1);
        if let Ok(cache) = self.skill_range_cache.lock() {
            if let Some(&cached) = cache.get(&(id, lv)) {
                return cached;
            }
        }
        let base = self.skill_range(id);
        let computed = match self.skills.get(&id) {
            Some(def)
                if def
                    .lvl_settings
                    .iter()
                    .any(|(name, _)| name.trim().eq_ignore_ascii_case("skill_attackradius")) =>
            {
                let attrs = eval_skill_script_attribs(root, &def.lvl_set_script, &def.lvl_settings, lv);
                attrs
                    .get("skill_attackradius")
                    .map(|&(v1, _, _)| if v1 > 0 { v1 } else { base })
                    .unwrap_or(base)
            }
            _ => base,
        };
        if let Ok(mut cache) = self.skill_range_cache.lock() {
            cache.insert((id, lv), computed);
        }
        computed
    }

    pub fn skill_def(&self, id: u16) -> Option<&SkillDef> {
        self.skills.get(&id)
    }

    pub fn is_trap_skill(&self, skill_id: u16) -> bool {
        self.skills.get(&skill_id).is_some_and(SkillDef::is_trap)
    }
}

/// Checks `KPlayerFaction::AddFaction(series, faction_id)` (`0x080d9a10`):
/// `series` in `0..=4` and `series * 2 <= faction_id < series * 2 + 2`.
pub fn faction_matches_series(series: u8, fid: i32) -> bool {
    series <= 4 && (series as i32 * 2..series as i32 * 2 + 2).contains(&fid)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoveState {
    Stand,
    Walk,
    Run,
    Sit,
}

impl MoveState {
    pub fn parse(s: &str) -> Self {
        if s.eq_ignore_ascii_case("run") {
            Self::Run
        } else if s.eq_ignore_ascii_case("walk") {
            Self::Walk
        } else if s.eq_ignore_ascii_case("sit") {
            Self::Sit
        } else {
            Self::Stand
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatKind {
    Strength,
    Dexterity,
    Vitality,
    Energy,
}

impl StatKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "str" | "strength" => Some(Self::Strength),
            "dex" | "dexterity" => Some(Self::Dexterity),
            "vit" | "vitality" => Some(Self::Vitality),
            "eng" | "energy" | "engergy" => Some(Self::Energy),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlayerSkill {
    pub id: u16,
    pub level: i32,
    pub exp: i64,
}

pub fn skill_exp_to_next(level: i32) -> i64 {
    if level <= 0 || level >= 20 {
        0
    } else {
        (level as i64) * 100
    }
}

pub const GAME_UPDATE_TIME: i32 = 10;

/// Active potion HoT state matching `KState` (`m_LifeState` / `m_ManaState` in `KNpc.cpp` & `KNpcAttribModify.cpp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PotionState {
    /// Amount restored every `GAME_UPDATE_TIME` (10) frames (`nValue[0]`).
    pub rate: i32,
    /// Remaining frames at 18 FPS (`nTime`).
    pub remaining_frames: i32,
}

impl PotionState {
    /// Exact `KNpcAttribModify::LifePotionV` / `ManaPotionV` stacking formula:
    /// `nTime = max(nY1, nY2); nValue[0] = (nX1 * nY1 + nX2 * nY2) / nTime;`
    pub fn apply(&mut self, add_rate: i32, add_frames: i32) {
        if add_rate <= 0 || add_frames <= 0 {
            return;
        }
        let x1 = self.rate as i64;
        let y1 = self.remaining_frames.max(0) as i64;
        let x2 = add_rate as i64;
        let y2 = add_frames as i64;
        let new_time = y1.max(y2);
        let new_rate = (x1 * y1 + x2 * y2) / new_time;
        self.remaining_frames = new_time as i32;
        self.rate = new_rate as i32;
    }

    /// Tick 1 server frame (18 FPS), matching `KNpc::ProcessState`:
    /// decrements `remaining_frames`; whenever `remaining_frames % 10 == 0`, returns `rate`.
    pub fn tick_frame(&mut self) -> (i32, bool) {
        if self.remaining_frames <= 0 {
            return (0, false);
        }
        self.remaining_frames -= 1;
        let heal = if self.remaining_frames % GAME_UPDATE_TIME == 0 {
            self.rate
        } else {
            0
        };
        let ended = if self.remaining_frames == 0 {
            self.rate = 0;
            true
        } else {
            false
        };
        (heal, ended)
    }

    pub fn clear(&mut self) {
        self.rate = 0;
        self.remaining_frames = 0;
    }
}

#[allow(dead_code)]
pub const STORE_BOX_CAPACITY: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillStateEntry {
    pub skill_id: u16,
    pub level: i32,
    pub remaining_frames: i32,
    pub state_type: i32,
    pub keep_on_death: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuraStateBonus {
    pub speed_pct: i32,
    pub life_max_pct: i32,
    pub all_res_p: i32,
    pub rphy: i32,
    pub rcold: i32,
    pub rfire: i32,
    pub rlight: i32,
    pub rpois: i32,
    pub hit_recover: i32,
    pub freeze_reduce: i32,
    pub poison_reduce: i32,
    pub stun_reduce: i32,
    pub add_def: i32,
    pub ar_pct: i32,
    pub attack_speed: i32,
    pub cast_speed: i32,
    pub add_fire_dmg: i32,
    pub add_fire_magic: i32,
    pub fire_enhance_p: i32,
    /// `meleedamagereturn_p` / `rangedamagereturn_p` (e.g. 100 Hộ Thể Hàn Băng).
    pub melee_ret_pct: i32,
    pub range_ret_pct: i32,
    /// `manashield_p` (e.g. 157 Tọa Vọng Vô Ngã).
    pub mana_shield_pct: i32,
    /// `dynamicmagicshield_v` / `magicshield` (e.g. 630 Huyền Thiên Vô Cực).
    pub dynamic_magic_shield: i32,
    /// `manamax_p` (e.g. 166 Thái Cực Thần Công).
    pub mana_max_pct: i32,
    /// `manareplenish_v` (from passive skills only; auras tick `heal_mana` on their own).
    pub mana_regen: i32,
    /// `returnres_p` (`KNpcAttribModify::ReturnresP`, `0xcd` = 205).
    pub return_res_p: i32,
    /// `fatallystrikeres_p` (`KNpcAttribModify::FatallyStrikeResP`, `0xad` = 173).
    pub fatally_strike_res: i32,
    /// `addphysicsdamage_p` (val, param3 weapon code) for timed buffs/auras (16, 124, 178, 273).
    pub add_physics_dmg_p: i32,
    pub add_physics_dmg_weapon: i32,
    /// `addcolddamage_v` for timed buffs/auras (273).
    pub add_cold_dmg_v: i32,
    /// `deadlystrikeenhance_p` for timed buffs/auras (130, 178, 273).
    pub deadly_strike_p: i32,
}

/// `KPlayer::m_sPortalPos` lifetime in frames (`0x708` = 1800 frames = 100s @ 18 FPS in `jx_linux_y`).
pub const TOWN_PORTAL_TIME_FRAMES: i32 = 0x708;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortalPos {
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub remaining_frames: i32,
}

/// Session-only death/temporary revival point (`KPlayer::m_sDeathRevivalPos`).
/// Initialized from `rev_pos` on login; NOT persisted in `RoleData`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeathRevPos {
    pub world: i32,
    pub rev_id: i32,
    /// Resolved MPS `(x, y)` coordinates when set via `SetTempRevPos` or lookup.
    pub mps: Option<(i32, i32)>,
}

/// Max byte length of `KPlayer::m_szMateName` (`strncpy(..., 32)` + NUL at `+0xaf`).
pub const MAX_MATE_NAME_BYTES: usize = 31;

#[derive(Clone, Debug)]
pub struct CharacterStats {
    pub series: u8,
    pub level: i32,
    pub exp: i32,
    pub next_exp: i32,
    pub life: i32,
    pub life_max: i32,
    pub mana: i32,
    pub mana_max: i32,
    pub stamina: i32,
    pub stamina_max: i32,
    pub strength: i32,
    pub dexterity: i32,
    pub vitality: i32,
    pub energy: i32,
    pub attr_points: i32,
    pub skill_points: i32,
    pub walk_speed: i32,
    pub run_speed: i32,
    pub move_state: MoveState,
    pub skills: Vec<PlayerSkill>,
    pub faction: String,
    /// Last joined faction id (`KPlayerFaction::m_nLastAddFaction` / `nLastSect`), `-1` if never joined.
    pub last_faction: i32,
    pub camp: i32,
    pub cur_camp: i32,
    pub rank: i32,
    /// Place in the world level ranking (`m_nWorldStat`), 0 when not ranked.
    pub world_stat: i32,
    pub sex: i32,
    pub cash: i32,
    pub rev_pos: (i32, i32),
    /// Session-only death revival point (`KPlayer::m_sDeathRevivalPos`); `None` uses `rev_pos`.
    pub death_rev_pos: Option<DeathRevPos>,
    pub fight_state: i32,
    /// PK mode (`m_nNormalPKFlag` / `camp_free`): `0` = Luyện công, `1` = Chiến đấu, `2` = Đồ sát.
    pub pk_mode: u8,
    /// PK value (`KPlayerPK::m_nPKValue`), 0 to 10.
    pub pk_value: i32,
    /// `KNpc::SetFightMode` ran since the last tick; it closes the revenge (`pk::tick`). Not saved.
    pub fight_mode_set: bool,
    pub tasks: HashMap<i32, i32>,
    pub task_temps: HashMap<i32, i32>,
    pub event_items: HashMap<String, i32>,
    pub notes: Vec<String>,
    pub equipped: [Option<ItemInstance>; EQUIP_SLOT_COUNT],
    pub bag: Vec<ItemInstance>,
    pub store_box: Vec<ItemInstance>,
    pub store_cash: i32,
    /// Visited coach stations (`AddStation` / `GetStation`).
    pub stations: Vec<i32>,
    /// Visited cave waypoints (`AddTermini` / `GetWayPoint`).
    pub waypoints: Vec<i32>,
    /// Saved return point from Town Portal (`KPlayer::m_sPortalPos`).
    pub portal_pos: Option<PortalPos>,
    /// Leadership level (统率等级); see `PlayerTables::lead_member_count`.
    pub lead_level: i32,
    /// Cumulative leadership EXP.
    pub lead_exp: i64,
    pub equip_hp_bonus: i32,
    pub equip_mp_bonus: i32,
    pub equip_sp_bonus: i32,
    pub equip_ws_bonus: i32,
    pub equip_speed_bonus: i32,
    pub horse: bool,
    pub quick_potions: jx_role::QuickPotions,
    pub life_potion: PotionState,
    pub mana_potion: PotionState,
    pub stamina_potion: PotionState,
    /// Persistent timed skill states (`AddSkillState`, e.g. 440 Tiên Thảo Lộ, 441 Thiên Sơn Bảo Lộ, 442 Bách Quả Lộ).
    pub skill_states: Vec<SkillStateEntry>,
    /// Runtime stat bonuses evaluated from skill Lua scripts (e.g. `emei.lua`), keyed by `skill_id`.
    pub aura_bonuses: Vec<(u16, AuraStateBonus)>,
    /// Permanent states of the learned passive skills: (skill, level, bonus).
    /// Not saved: see [`Self::refresh_passives`].
    pub passive_bonuses: Vec<(u16, i32, AuraStateBonus)>,
    /// Timed life recovery from healing missiles (269 Băng Tâm Trái Ảnh).
    pub life_replenish: crate::replenish::LifeReplenish,
    /// True while Town Portal (`Thổ Địa Phù`) is disabled (e.g. inside Đảo Tẩy Tủy `242..=248`).
    /// `KPlayer::GetDisabledFuncFlag` (`0x080c05e0`, Task 135) bit `0x0010_0000`.
    pub disabled_use_town_p: bool,
    /// `KPlayer::GetDisabledFuncFlag` (`0x080c05e0`, Task 135) bit `0x0020_0000`: blocks `Tâm Tâm Tương Ánh Phù`.
    pub disabled_use_heart: bool,
    /// `KPlayer::GetDisabledFuncFlag` (`0x080c05e0`, Task 135) bit `0x0000_0800`: blocks player stall (bày sạp).
    pub disabled_stall: bool,
    /// `KPlayer::GetDisabledFuncFlag` (`0x080c05e0`, Task 135) bit `0x0000_0400`: blocks `CreateTeam` / `InviteAdd`.
    pub disabled_team: bool,
    /// Active player `KTimerTaskFun` id (0 = none).
    pub timer_task_id: u32,
    /// Remaining frames (18 FPS) for the active player timer task.
    pub timer_rest_frames: u64,
    /// `SetLogoutRV(flag)`: whether disconnecting should send player back to revive point.
    pub logout_rv: bool,
    /// Spouse character name (`KPlayer::m_szMateName`, max 31 bytes).
    pub mate_name: String,
    /// Persistent social relations (`KPlayerChat`, `CChatFriendTeam`, `PR_Brother`, `PR_Enemy`, blacklist).
    pub social: jx_role::SocialData,
    /// Guild name the character belongs to (empty when not in a guild).
    pub tong_name: String,
    /// Guild rank if in a guild.
    pub tong_figure: Option<jx_role::TongFigure>,
    /// Shared faction catalog for data-driven `req_faction` checks without hardcoded sect names.
    pub factions: std::sync::Arc<FactionTable>,
    /// Unix timestamp when the character joined the guild.
    pub tong_joined_at_unix: u64,
    /// `SetDeathScript(path)`: script executed on player death (e.g. inside a mission).
    pub death_script: String,
    /// `SetPunish(flag)` (`0x081228f0`): whether death applies EXP/money/item penalties (`KNpc::DeathPunish`).
    pub death_punish: bool,
    /// `ForbidChangePK(flag)` (`0x08122a20`): blocks client-initiated PK mode changes (`KPlayerPK::SetNormalPKState`).
    pub forbid_change_pk: bool,
    /// `ForbidEnmity(flag)` (`0x0811fd20`): blocks enmity/revenge declarations (`KPlayerPK::EnmityPKOpen`).
    pub forbid_enmity: bool,
    /// `SetCreateTeam(flag)` (`0x0812e710`): whether the player may create/invite into a team.
    pub allow_create_team: bool,
    /// `SetChatFlag(flag)` (`0x0813a3f0`, `KPlayer + 0x20394` bit `0x1`): blocks chat in `KServerCore::PayForSpeech` (`0x0804e920`).
    pub chat_forbidden: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AbradeKind {
    Attack,
    Defend,
    Move,
}

fn abrade_hash(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Default, Clone, Debug)]
pub struct EquipBonuses {
    pub base_min_dmg: i32,
    pub base_max_dmg: i32,
    pub base_defense: i32,
    pub hp: i32,
    /// `86` (`magic_lifemax_p`): max life `+%`.
    pub hp_pct: i32,
    pub mp: i32,
    /// `90` (`magic_manamax_p`): max mana `+%`.
    pub mp_pct: i32,
    pub sp: i32,
    /// `94` (`magic_staminamax_p`): max stamina `+%`.
    pub sp_pct: i32,
    pub hp_regen: i32,
    pub mp_regen: i32,
    pub sp_regen: i32,
    pub str_b: i32,
    pub dex_b: i32,
    pub vit_b: i32,
    pub eng_b: i32,
    pub ar: i32,
    /// `167`: base weapon accuracy % modifier (`magic_attackratingenhance_p`).
    pub ar_pct: i32,
    pub speed_pct: i32,
    pub attack_speed: i32,
    pub cast_speed: i32,
    pub dmg_pct: i32,
    pub flat_dmg: i32,
    pub fire_dmg: i32,
    pub cold_dmg: i32,
    pub light_dmg: i32,
    pub poison_dmg: i32,
    pub in_phys_dmg: i32,
    pub in_cold_dmg: i32,
    pub in_fire_dmg: i32,
    pub in_light_dmg: i32,
    pub in_poison_dmg: i32,
    pub def_flat: i32,
    /// `151` (`magic_adddefense_p`): defense `+%`.
    pub def_pct: i32,
    pub rphy: i32,
    pub rcold: i32,
    pub rlight: i32,
    pub rfire: i32,
    pub rpois: i32,
    /// `155..=160` (`magic_*resmax_p` / `magic_allresmax_p`): raise resist caps above 75%.
    pub rphy_max: i32,
    pub rcold_max: i32,
    pub rlight_max: i32,
    pub rfire_max: i32,
    pub rpois_max: i32,
    pub steal_life_pct: i32,
    pub steal_mana_pct: i32,
    /// `68` / `138` (`magic_stealstamina*_p`): steal stamina `+%`.
    pub steal_stamina_pct: i32,
    pub freeze_reduce: i32,
    /// `107` (`magic_burntimereduce_p`): burn duration reduction `+%`.
    pub burn_reduce: i32,
    pub poison_reduce: i32,
    /// `109` (`magic_poisondamagereduce_v`): flat poison tick damage reduction.
    pub poison_dmg_reduce: i32,
    pub stun_reduce: i32,
    /// `148` (`magic_badstatustimereduce_v`): general bad status time reduction.
    pub bad_status_reduce: i32,
    pub hit_recover: i32,
    pub dmg_to_mana: i32,
    /// `149` (`magic_manashield_p`): mana shield `%`.
    pub mana_shield_pct: i32,
    /// `181` (`magic_dynamicmagicshield_v` / `magicshield`): flat damage reduction per hit (not consumed).
    pub dynamic_magic_shield: i32,
    /// `129..=133` (`magic_*armor_v`): flat elemental damage absorption shields.
    pub physics_armor_v: i32,
    pub cold_armor_v: i32,
    pub fire_armor_v: i32,
    pub poison_armor_v: i32,
    pub light_armor_v: i32,
    pub melee_ret: i32,
    pub melee_ret_pct: i32,
    pub range_ret_pct: i32,
    /// `161..=163`: cold/fire/light enhance `+%`.
    pub cold_enhance: i32,
    pub fire_enhance: i32,
    pub light_enhance: i32,
    pub poison_enhance: i32,
    pub exp_pct: i32,
    pub range_ret: i32,
    /// `69` / `145` (`magic_knockback*_p`): knockback chance `+%`.
    pub knockback_pct: i32,
    pub deadly_strike: i32,
    /// `152` (`magic_fatallystrikeenhance_p`): fatal strike chance `+%`.
    pub fatally_strike: i32,
    /// `173` (`magic_fatallystrikeres_p`): fatal strike resistance `+%`.
    pub fatally_strike_res: i32,
    /// `205` (`magic_returnres_p`): damage return resistance `+%` (capped at 95%).
    pub return_res_p: i32,
    /// `72` / `147` (`magic_stun*_p`): stun chance `+%`.
    pub stun_pct: i32,
    /// `58` (`magic_ignoredefense_p`): ignore target defense `+%`.
    pub ignore_def: i32,
    /// `135` (`magic_lucky_v`): flat lucky points (`m_CurrentLucky`, capped at 100).
    pub lucky: i32,
    pub all_skill: i32,
    /// `140..=144`: Kim, Mộc, Thủy, Hỏa, Thổ.
    pub series_skill: [i32; 5],
    /// `139` with `param3 > 0`: per-skill level bonus (`(skill_id, bonus)`).
    pub specific_skills: Vec<(u16, i32)>,
}

impl EquipBonuses {
    pub fn specific_skill_bonus(&self, skill_id: u16) -> i32 {
        self.specific_skills
            .iter()
            .filter(|&&(sid, _)| sid == skill_id)
            .map(|&(_, v)| v)
            .sum()
    }
}

/// Maximum squared distance for `KTeam::GetAroundTeammateNum` (`0x080e4ee0`): `0xfffff` = 1,048,575.
pub const AROUND_TEAMMATE_DIST_SQ: i64 = 0xfffff;

impl CharacterStats {
    /// Wood-element (`木系`, `series = 1`) Lv 1 starter matching `NewPlayerIni02.ini`.
    pub fn new_wood(tables: &PlayerTables) -> Self {
        Self {
            series: 1,
            level: 1,
            exp: 0,
            next_exp: tables.next_exp(1),
            life: 41,
            life_max: 41,
            mana: 38,
            mana_max: 38,
            stamina: 100,
            stamina_max: 100,
            strength: 20,
            dexterity: 35,
            vitality: 20,
            energy: 25,
            attr_points: 0,
            skill_points: 0,
            walk_speed: tables.walk_speed,
            run_speed: tables.run_speed,
            move_state: MoveState::Stand,
            pk_mode: 0,
            pk_value: 0,
            fight_mode_set: false,
            skills: vec![
                PlayerSkill { id: 53, level: 1, exp: 0 }, // 短兵物理攻击
                PlayerSkill { id: 1, level: 1, exp: 0 },  // 长兵物理攻击
                PlayerSkill { id: 2, level: 1, exp: 0 },  // 远程物理攻击
            ],
            faction: String::new(),
            last_faction: -1,
            camp: 0,
            cur_camp: 0,
            rank: 0,
            world_stat: 0,
            sex: 0,
            cash: 0,
            rev_pos: (53, 0),
            death_rev_pos: None,
            fight_state: 0,
            tasks: HashMap::new(),
            task_temps: HashMap::new(),
            event_items: HashMap::new(),
            notes: Vec::new(),
            equipped: [const { None }; EQUIP_SLOT_COUNT],
            bag: Vec::new(),
            store_box: Vec::new(),
            store_cash: 0,
            stations: Vec::new(),
            waypoints: Vec::new(),
            portal_pos: None,
            lead_level: 1,
            lead_exp: 0,
            equip_hp_bonus: 0,
            equip_mp_bonus: 0,
            equip_sp_bonus: 0,
            equip_ws_bonus: 0,
            equip_speed_bonus: 0,
            horse: false,
            quick_potions: jx_role::starter_quick_potions(),
            life_potion: PotionState::default(),
            mana_potion: PotionState::default(),
            stamina_potion: PotionState::default(),
            skill_states: Vec::new(),
            aura_bonuses: Vec::new(),
            passive_bonuses: Vec::new(),
            life_replenish: Default::default(),
            disabled_use_town_p: false,
            disabled_use_heart: false,
            disabled_stall: false,
            disabled_team: false,
            timer_task_id: 0,
            timer_rest_frames: 0,
            logout_rv: false,
            mate_name: String::new(),
            social: jx_role::SocialData::default(),
            tong_name: String::new(),
            tong_figure: None,
            factions: std::sync::Arc::clone(&tables.factions),
            tong_joined_at_unix: 0,
            death_script: String::new(),
            death_punish: true,
            forbid_change_pk: false,
            forbid_enmity: false,
            allow_create_team: true,
            chat_forbidden: false,
        }
    }

    /// Lv 1 starter for any Five-Elements series (`0..=4`) using `BASE_STATS[series]`.
    pub fn new_for_series(series: u8, sex: i32, tables: &PlayerTables) -> Self {
        let s = (series as usize).min(4);
        let [str_, dex, vit, eng] = BASE_STATS[s];
        let mut st = Self::new_wood(tables);
        st.series = s as u8;
        st.sex = sex;
        st.strength = str_;
        st.dexterity = dex;
        st.vitality = vit;
        st.energy = eng;
        st
    }

    /// Mirrors `KPlayer::SetDisabledFuncFlag` (`0x080c0720`, Task 135 bitfield).
    pub fn set_disabled_func_bit(&mut self, bit: i32, disabled: bool) {
        match bit {
            DISABLED_FUNC_TEAM => self.disabled_team = disabled,
            DISABLED_FUNC_STALL => self.disabled_stall = disabled,
            DISABLED_FUNC_TOWN_P => self.disabled_use_town_p = disabled,
            DISABLED_FUNC_HEART => self.disabled_use_heart = disabled,
            _ => {}
        }
        let mut mask = self.tasks.get(&TASK_DISABLED_FUNC_FLAG).copied().unwrap_or(0);
        if disabled {
            mask |= bit;
        } else {
            mask &= !bit;
        }
        if mask == 0 {
            self.tasks.remove(&TASK_DISABLED_FUNC_FLAG);
        } else {
            self.tasks.insert(TASK_DISABLED_FUNC_FLAG, mask);
        }
    }

    /// Synchronizes `disabled_*` booleans from saved `RoleData` flags and Task 135 bits.
    pub fn restore_disabled_func_flags(
        &mut self,
        town_p: bool,
        heart: bool,
        stall: bool,
    ) {
        let mask = self.tasks.get(&TASK_DISABLED_FUNC_FLAG).copied().unwrap_or(0);
        self.disabled_use_town_p = town_p || (mask & DISABLED_FUNC_TOWN_P) != 0;
        self.disabled_use_heart = heart || (mask & DISABLED_FUNC_HEART) != 0;
        self.disabled_stall = stall || (mask & DISABLED_FUNC_STALL) != 0;
        self.disabled_team = self.disabled_team || (mask & DISABLED_FUNC_TEAM) != 0;
        let mut synced = mask;
        if self.disabled_use_town_p { synced |= DISABLED_FUNC_TOWN_P; }
        if self.disabled_use_heart { synced |= DISABLED_FUNC_HEART; }
        if self.disabled_stall { synced |= DISABLED_FUNC_STALL; }
        if self.disabled_team { synced |= DISABLED_FUNC_TEAM; }
        if synced != 0 {
            self.tasks.insert(TASK_DISABLED_FUNC_FLAG, synced);
        }
    }

    pub fn is_basic_attack(skill_id: u16) -> bool {
        matches!(skill_id, 1 | 2 | 53)
    }

    /// Authentic Kingsoft weapon code (`-1` unarmed or inactive weapon, `detail * 100 + particular` when equipped & active).
    pub fn equipped_weapon_code(&self) -> i32 {
        if !self.is_equip_slot_active(2) {
            return -1;
        }
        match &self.equipped[2] {
            None => -1,
            Some(w) => (w.detail as i32) * 100 + (w.particular as i32),
        }
    }

    pub fn set_mate_name(&mut self, name: &str) {
        let mut end = name.len().min(MAX_MATE_NAME_BYTES);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        self.mate_name.clear();
        self.mate_name.push_str(&name[..end]);
    }

    pub fn is_dead(&self) -> bool {
        self.life <= 0
    }

    /// KPlayer::AddLeadExp: no gain at max level or while dead. Returns true when lead EXP changed.
    pub fn add_lead_exp(&mut self, amount: i64, tables: &PlayerTables) -> bool {
        if amount <= 0 || self.lead_level >= MAX_LEAD_LEVEL || self.is_dead() {
            return false;
        }
        self.lead_exp = self.lead_exp.saturating_add(amount);
        if self.lead_exp >= tables.lead_threshold(self.lead_level) {
            self.lead_level = tables.lead_level_for(self.lead_exp).max(self.lead_level);
        }
        true
    }

    /// Protocol line `lead <level> <exp> <next_threshold>`.
    pub fn lead_line(&self, tables: &PlayerTables) -> String {
        format!(
            "lead {} {} {}\n",
            self.lead_level,
            self.lead_exp,
            tables.lead_threshold(self.lead_level)
        )
    }

    /// Record a quest journal entry (`AddNote`), keeping the latest 30 distinct entries.
    pub fn add_note(&mut self, raw: &str) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.notes.last().is_some_and(|last| last == trimmed) {
            return;
        }
        self.notes.push(trimmed.to_string());
        if self.notes.len() > 30 {
            let drop_n = self.notes.len() - 30;
            self.notes.drain(0..drop_n);
        }
    }

    /// `KNpc::SetFightMode`: also closes the revenge, even when the value stays the same.
    pub fn set_fight_state(&mut self, state: i32) {
        self.fight_state = state;
        self.fight_mode_set = true;
    }

    /// `KPlayerPK::SetPKValue`.
    pub fn set_pk_value(&mut self, value: i32) {
        self.pk_value = value.clamp(0, crate::pk_config::MAX_PK_VALUE);
    }

    /// Original `KNpc::DeathPunish(enumDEATH_MODE_NPC_KILL)`:
    /// - EXP loss: 2% of current level's `next_exp` if `level <= 10`, else 4% (clamped to `self.exp`, never de-levels).
    /// - Money loss: loses `cash / 2`; half of the lost amount (`lost_money / 2`) drops on the ground.
    /// Returns `(lost_exp, lost_money, dropped_money)`.
    pub fn apply_npc_death_punish(&mut self) -> (i32, i32, i32) {
        self.apply_npc_death_punish_with_team(0)
    }

    /// Mirrors `KNpc::DeathPunish` (`0x08098140`) for death caused by an NPC:
    /// - Level `<= 10`: loses `2%` of `next_exp`; level `>= 11`: loses `3%`.
    /// - Capped at `130_000` (`0x1fbd0`).
    /// - With `n` nearby teammates (`KTeam::GetAroundTeammateNum`, `0x080e4ee0`, excluding self),
    ///   multiplies loss by `(7 - n) / 7`.
    /// - Clamped to current `exp` (never de-levels).
    /// - Money loss: loses `cash / 2`; drops `lost_money / 2`.
    pub fn apply_npc_death_punish_with_team(&mut self, around_teammates: i32) -> (i32, i32, i32) {
        let lost_exp = if self.exp > 0 {
            let pct: i64 = if self.level <= 10 { 2 } else { 3 };
            let next = self.next_exp.max(0) as i64;
            let raw = if next > 99_999 {
                (next / 100) * pct
            } else {
                (next * pct) / 100
            };
            let mut sub = raw.min(130_000);
            let n = around_teammates.clamp(0, 7) as i64;
            if n > 0 {
                sub = sub * (7 - n) / 7;
            }
            let actual = self.exp.min(sub as i32);
            self.exp -= actual;
            actual
        } else {
            0
        };
        let lost_money = self.cash / 2;
        let dropped_money = if lost_money > 0 {
            self.cash -= lost_money;
            lost_money / 2
        } else {
            0
        };
        (lost_exp, lost_money, dropped_money)
    }

    pub fn learn_magic(&mut self, skill_id: u16, level: i32) {
        let lv = level.max(0);
        if let Some(entry) = self.skills.iter_mut().find(|s| s.id == skill_id) {
            entry.level = entry.level.max(lv);
        } else {
            self.skills.push(PlayerSkill { id: skill_id, level: lv, exp: 0 });
        }
    }

    pub fn del_magic(&mut self, skill_id: u16) {
        self.skills.retain(|s| s.id != skill_id);
    }

    pub fn have_magic(&self, skill_id: u16) -> i32 {
        self.skills
            .iter()
            .find(|s| s.id == skill_id)
            .map(|s| s.level)
            .unwrap_or(-1)
    }

    /// Learned level plus equipment `139` (all skills / specific skill) and `140..=144` (matching series).
    /// Per `KSkillList::AddTemporary` (`0x080fd940`), attr `139` with `param3 != 0` grants a temporary
    /// slot even when the skill is unlearned (`learned <= 0`). Basic attacks stay at the learned level.
    /// Capped at `MAX_SKILLLEVEL - 1` (63).
    pub fn effective_skill_level(&self, skill_id: u16, tables: &PlayerTables) -> i32 {
        let learned = self.have_magic(skill_id);
        if Self::is_basic_attack(skill_id) {
            return learned;
        }
        let eb = self.compute_equip_bonuses();
        let specific = eb.specific_skill_bonus(skill_id).max(0);
        if learned < 1 {
            return if specific > 0 {
                specific.clamp(1, 63)
            } else {
                learned
            };
        }
        let mut bonus = eb.all_skill.max(0) + specific;
        if let Some(def) = tables.skill_def(skill_id) {
            if (0..=4).contains(&def.series) {
                bonus += eb.series_skill[def.series as usize].max(0);
            }
        }
        (learned + bonus).clamp(1, 63)
    }

    /// Mirrors `KSkillList::CanCast` (`re/dump/src/KSkillList.c:218-235`): a skill can only be
    /// cast (or activate as a passive) when `ReqLevel <= character.level`.
    pub fn check_skill_req_level(&self, skill_id: u16, tables: &PlayerTables) -> bool {
        if Self::is_basic_attack(skill_id) {
            return true;
        }
        tables
            .skill_def(skill_id)
            .is_none_or(|d| d.req_level <= self.level)
    }

    /// Skills contributing to damage and auras with the current equipment.
    /// Weapon changes must not modify the character's learned skills.
    /// Respects `ReqLevel` for passives (`KSkillList::IncreaseLevel`) and includes unlearned
    /// skills temporarily granted by attr `139` with `param3 != 0` (`KSkillList::AddTemporary`).
    pub fn skills_with_equip_bonus(&self, tables: &PlayerTables) -> Vec<PlayerSkill> {
        let eb = self.compute_equip_bonuses();
        let mut out: Vec<PlayerSkill> = self
            .skills
            .iter()
            .filter_map(|s| {
                let is_high_passive = tables
                    .skill_def(s.id)
                    .is_some_and(|d| d.is_passive() && d.req_level > self.level);
                if is_high_passive {
                    return None;
                }
                let eff = self.effective_skill_level(s.id, tables);
                Some(PlayerSkill {
                    id: s.id,
                    level: if eff > 0 { eff } else { s.level },
                    exp: s.exp,
                })
            })
            .collect();
        for &(sid, _) in &eb.specific_skills {
            if out.iter().any(|s| s.id == sid) {
                continue;
            }
            let is_high_passive = tables
                .skill_def(sid)
                .is_some_and(|d| d.is_passive() && d.req_level > self.level);
            if is_high_passive {
                continue;
            }
            let eff = eb.specific_skill_bonus(sid).max(0).clamp(0, 63);
            if eff > 0 {
                out.push(PlayerSkill { id: sid, level: eff, exp: 0 });
            }
        }
        out
    }

    /// Failure code for `KNpc::Cost` (`0x080903f0`) resource types.
    pub fn skill_cost_fail_code(cost_type: u8) -> &'static str {
        match cost_type {
            0 => "no_mana",
            1 => "no_stamina",
            2 => "no_hp",
            _ => "invalid_cost_type",
        }
    }

    /// Check-only `KNpc::Cost(type, cost, 1)` (`0x080903f0`).
    /// `0` = Mana (`+0x118c`), `1` = Stamina (`+0x1194`), `2` = Life (`+0x117c`).
    pub fn can_pay_skill_cost(&self, cost_type: u8, cost: i32) -> bool {
        match cost_type {
            0 => self.mana >= cost,
            1 => self.stamina >= cost,
            2 => self.life >= cost,
            _ => false,
        }
    }

    /// Check-and-deduct `KNpc::Cost(type, cost, 0)` (`0x080903f0`).
    /// Returns `true` and deducts only when `current >= cost`.
    pub fn try_pay_skill_cost(&mut self, cost_type: u8, cost: i32) -> bool {
        match cost_type {
            0 if self.mana >= cost => {
                self.mana -= cost;
                true
            }
            1 if self.stamina >= cost => {
                self.stamina -= cost;
                true
            }
            2 if self.life >= cost => {
                self.life -= cost;
                true
            }
            _ => false,
        }
    }

    /// Equipment steal (`136`/`137`/`138` and aliases `66`/`67`/`68`) plus any skill steal on this hit.
    /// `KNpc::ReceiveDamage` (`0x080a1dd0`): steal is computed strictly from the **physical** HP loss
    /// (clamped to the target's remaining HP before the hit), rounded down (may be `0`).
    pub fn apply_steal(&mut self, phys_hp_lost: i32, skill_life_pct: i32, skill_mana_pct: i32) {
        if phys_hp_lost <= 0 {
            return;
        }
        let eb = self.compute_equip_bonuses();
        let life_pct = eb.steal_life_pct + skill_life_pct.max(0);
        let mana_pct = eb.steal_mana_pct + skill_mana_pct.max(0);
        let stamina_pct = eb.steal_stamina_pct;
        if life_pct > 0 && self.life > 0 {
            let leech = phys_hp_lost * life_pct / 100;
            if leech > 0 {
                self.life = (self.life + leech).min(self.life_max);
            }
        }
        if mana_pct > 0 {
            let leech = phys_hp_lost * mana_pct / 100;
            if leech > 0 {
                self.mana = (self.mana + leech).min(self.mana_max);
            }
        }
        if stamina_pct > 0 {
            let leech = phys_hp_lost * stamina_pct / 100;
            if leech > 0 {
                self.stamina = (self.stamina + leech).min(self.stamina_max);
            }
        }
    }

    fn item_meets_static_requirements(&self, item: &ItemInstance) -> bool {
        if self.level < item.req_level {
            return false;
        }
        if let Some(req_series) = item.req_series {
            if self.series != req_series {
                return false;
            }
        }
        if let Some(req_sex) = item.req_sex {
            if self.sex != req_sex as i32 {
                return false;
            }
        }
        if let Some(req_fac) = item.req_faction {
            if self.factions.faction_id_u8(&self.faction) != Some(req_fac) {
                return false;
            }
        }
        true
    }

    fn has_full_gold_set_with_mask(&self, mask: &[bool; 11]) -> bool {
        let mut counts: Vec<(u16, u8, Vec<u16>)> = Vec::new();
        for (slot, item_opt) in self.equipped.iter().enumerate() {
            if !mask[slot] {
                continue;
            }
            let Some(item) = item_opt else { continue };
            if item.is_broken() || item.gold_set_id == 0 || item.gold_set_total == 0 || item.gold_id == 0 {
                continue;
            }
            if let Some((_, total, ids)) = counts.iter_mut().find(|(sid, _, _)| *sid == item.gold_set_id) {
                if !ids.contains(&item.gold_id) {
                    ids.push(item.gold_id);
                }
                if ids.len() >= *total as usize {
                    return true;
                }
            } else {
                let total = item.gold_set_total;
                if total <= 1 {
                    return true;
                }
                counts.push((item.gold_set_id, total, vec![item.gold_id]));
            }
        }
        false
    }

    fn equip_active_count_with_mask(&self, slot: usize, mask: &[bool; 11]) -> u8 {
        let Some(item) = self.equipped.get(slot).and_then(Option::as_ref) else {
            return 0;
        };
        if item.is_broken() {
            return 0;
        }
        // `KItemList::GetEquipEnhance` (`0x08078f20`, `0x08078f42..0x08078f4a` / `0x08078f69..0x08078f6f`):
        // horse slot (`itempart_horse == 10`) always returns 3 before reading `ms_ActivedEquip`,
        // even while unmounted (`compute_equip_bonuses` skips slot 10 when `!self.horse`).
        if slot == 10 {
            return if self.item_meets_static_requirements(item) { 3 } else { 0 };
        }
        if slot >= mask.len() || !mask[slot] {
            return 0;
        }
        if self.has_full_gold_set_with_mask(mask) {
            return 3;
        }
        let mut count = u8::from(accrues(self.series, item.series));
        for &act_slot in &ACTIVATED_BY[slot] {
            if !mask[act_slot] {
                continue;
            }
            if let Some(other) = self.equipped.get(act_slot).and_then(Option::as_ref) {
                if !other.is_broken() && accrues(other.series, item.series) {
                    count += 1;
                }
            }
        }
        count
    }

    /// Least fixed-point mask of equipped slots whose `EnoughAttrib` (`0x080775d0`) requirements
    /// are satisfied by current base stats + bonuses from already-active equipment.
    /// Prevents circular self-bootstrapping while allowing stat-granting gear chains, and
    /// automatically deactivates worn gear whose `req_str/dex/vit/eng` become unmet after respec.
    pub fn active_equip_mask(&self) -> [bool; 11] {
        let mut eligible = [false; 11];
        for (slot, item_opt) in self.equipped.iter().enumerate() {
            if slot == 10 && !self.horse {
                continue;
            }
            let Some(item) = item_opt else { continue };
            if item.is_broken() {
                continue;
            }
            if self.item_meets_static_requirements(item) {
                eligible[slot] = true;
            }
        }
        let mut active = [false; 11];
        loop {
            let (mut str_b, mut dex_b, mut vit_b, mut eng_b) = (0i32, 0i32, 0i32, 0i32);
            for (slot, item_opt) in self.equipped.iter().enumerate() {
                if !active[slot] {
                    continue;
                }
                let Some(item) = item_opt else { continue };
                let hidden = self.equip_active_count_with_mask(slot, &active) as usize;
                for (idx, line) in item.magic.iter().enumerate() {
                    if item.detail != 10 && (idx & 1) == 1 && (idx >> 1) >= hidden {
                        continue;
                    }
                    match line.attr_id {
                        97 => str_b += line.val,
                        98 => dex_b += line.val,
                        99 => vit_b += line.val,
                        100 => eng_b += line.val,
                        _ => {}
                    }
                }
            }
            let mut changed = false;
            for (slot, item_opt) in self.equipped.iter().enumerate() {
                if !eligible[slot] || active[slot] {
                    continue;
                }
                let Some(item) = item_opt else { continue };
                if (item.req_str <= 0 || self.strength + str_b >= item.req_str)
                    && (item.req_dex <= 0 || self.dexterity + dex_b >= item.req_dex)
                    && (item.req_vit <= 0 || self.vitality + vit_b >= item.req_vit)
                    && (item.req_eng <= 0 || self.energy + eng_b >= item.req_eng)
                {
                    active[slot] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        active
    }

    pub fn is_equip_slot_active(&self, slot: usize) -> bool {
        slot < 11 && self.active_equip_mask()[slot]
    }

    /// True when the player wears every distinct active unbroken piece of any Hoàng Kim set
    /// (`m_nActiveAllEquip != -1` in `KItemList::GetEquipEnhance` `0x08078f20`).
    pub fn has_full_gold_set(&self) -> bool {
        self.has_full_gold_set_with_mask(&self.active_equip_mask())
    }

    /// Count how many hidden attributes (`0..=3`) on worn `slot` are unlocked via Five Elements,
    /// or all 3 for EVERY worn active unbroken slot when wearing a complete Hoàng Kim set
    /// (`KItemList::GetEquipEnhance` `0x08078f20`).
    pub fn equip_active_count(&self, slot: usize) -> u8 {
        self.equip_active_count_with_mask(slot, &self.active_equip_mask())
    }

    pub fn compute_equip_bonuses(&self) -> EquipBonuses {
        let mut b = EquipBonuses::default();
        let mask = self.active_equip_mask();
        let weapon_code = if mask[2] {
            self.equipped[2]
                .as_ref()
                .map_or(-1, |w| (w.detail as i32) * 100 + (w.particular as i32))
        } else {
            -1
        };
        for (slot, item_opt) in self.equipped.iter().enumerate() {
            if !mask[slot] {
                continue;
            }
            let Some(item) = item_opt else { continue };
            let active = self.equip_active_count_with_mask(slot, &mask) as usize;
            let mut item_min_dmg = item.min_dmg;
            let mut item_max_dmg = item.max_dmg.max(item.min_dmg);
            let mut item_weapon_enh_p = 0i32;
            b.base_defense += item.defense;
            b.ar_pct += item.attack_rating_pct;
            for (idx, line) in item.magic.iter().enumerate() {
                // Even indices (0,2,4) = dòng hiện; odd indices (1,3,5) = dòng ẩn unlocked by Five Elements.
                // Horses (`detail == 10`) store their always-active SHXT base attributes in `magic`.
                if item.detail != 10 && (idx & 1) == 1 && (idx >> 1) >= active {
                    continue;
                }
                match line.attr_id {
                    // `KItemList::GetWeaponDamage` (`0x08077d70`): weapon base min/max + attr 28/29 scaled by attr 40.
                    28 if slot == 2 => item_min_dmg += line.val,
                    29 if slot == 2 => item_max_dmg += line.val,
                    40 if slot == 2 => item_weapon_enh_p += line.val,
                    56 | 166 => b.ar += line.val,
                    57 | 167 => b.ar_pct += line.val,
                    58 => b.ignore_def += line.val,
                    66 | 136 => b.steal_life_pct += line.val,
                    67 | 137 => b.steal_mana_pct += line.val,
                    68 | 138 => b.steal_stamina_pct += line.val,
                    69 | 145 => b.knockback_pct += line.val,
                    70 | 146 => b.deadly_strike += line.val,
                    72 | 147 => b.stun_pct += line.val,
                    85 => b.hp += line.val,
                    86 => b.hp_pct += line.val,
                    88 => b.hp_regen += line.val,
                    89 => b.mp += line.val,
                    90 => b.mp_pct += line.val,
                    92 => b.mp_regen += line.val,
                    93 => b.sp += line.val,
                    94 => b.sp_pct += line.val,
                    96 => b.sp_regen += line.val,
                    97 => b.str_b += line.val,
                    98 => b.dex_b += line.val,
                    99 => b.vit_b += line.val,
                    100 => b.eng_b += line.val,
                    101 => b.rpois += line.val,
                    102 => b.rfire += line.val,
                    103 => b.rlight += line.val,
                    104 => b.rphy += line.val,
                    105 => b.rcold += line.val,
                    106 => b.freeze_reduce += line.val,
                    107 => b.burn_reduce += line.val,
                    108 => b.poison_reduce += line.val,
                    109 => b.poison_dmg_reduce += line.val,
                    110 => b.stun_reduce += line.val,
                    111 => b.speed_pct += line.val,
                    113 => b.hit_recover += line.val,
                    114 => {
                        b.rphy += line.val;
                        b.rcold += line.val;
                        b.rfire += line.val;
                        b.rlight += line.val;
                        b.rpois += line.val;
                    }
                    115 => b.attack_speed += line.val,
                    116 => b.cast_speed += line.val,
                    117 => b.melee_ret += line.val,
                    118 => b.melee_ret_pct += line.val,
                    119 => b.range_ret += line.val,
                    120 => b.range_ret_pct += line.val,
                    121 => b.flat_dmg += line.val,
                    122 => b.fire_dmg += line.val,
                    123 => b.cold_dmg += line.val,
                    124 => b.light_dmg += line.val,
                    125 => b.poison_dmg += line.val,
                    126 => {
                        // Mirrors `KNpcAttribModify::AddPhysicsDamageP` (`jx_linux_y` `0x080b18a0` / `minhphung:153`):
                        // `param3.abs()`: 6=all, 7=range, 8=melee, 9=unarmed, 0..=5=specific melee particular.
                        if weapon_matches_add_physics_damage_p(line.param3, weapon_code) {
                            b.dmg_pct += line.val;
                        }
                    }
                    129 => b.physics_armor_v += line.val,
                    130 => b.cold_armor_v += line.val,
                    131 => b.fire_armor_v += line.val,
                    132 => b.poison_armor_v += line.val,
                    133 => b.light_armor_v += line.val,
                    134 => b.dmg_to_mana += line.val,
                    135 => b.lucky += line.val,
                    139 => {
                        if line.param3 != 0 {
                            b.specific_skills
                                .push((line.param3.unsigned_abs() as u16, line.val));
                        } else {
                            b.all_skill += line.val;
                        }
                    }
                    140 => b.series_skill[0] += line.val,
                    141 => b.series_skill[1] += line.val,
                    142 => b.series_skill[2] += line.val,
                    143 => b.series_skill[3] += line.val,
                    144 => b.series_skill[4] += line.val,
                    148 => b.bad_status_reduce += line.val,
                    149 => b.mana_shield_pct += line.val,
                    150 => b.def_flat += line.val,
                    151 => b.def_pct += line.val,
                    152 => b.fatally_strike += line.val,
                    155 => b.rphy_max += line.val,
                    156 => b.rcold_max += line.val,
                    157 => b.rfire_max += line.val,
                    158 => b.rlight_max += line.val,
                    159 => b.rpois_max += line.val,
                    160 => {
                        b.rphy_max += line.val;
                        b.rcold_max += line.val;
                        b.rfire_max += line.val;
                        b.rlight_max += line.val;
                        b.rpois_max += line.val;
                    }
                    161 => b.cold_enhance += line.val,
                    162 => b.fire_enhance += line.val,
                    163 => b.light_enhance += line.val,
                    164 => b.poison_enhance += line.val,
                    168 => b.in_phys_dmg += line.val,
                    169 => b.in_cold_dmg += line.val,
                    170 => b.in_fire_dmg += line.val,
                    171 => b.in_light_dmg += line.val,
                    172 => b.in_poison_dmg += line.val,
                    173 => b.fatally_strike_res += line.val,
                    176 => b.exp_pct += line.val,
                    181 => b.dynamic_magic_shield += line.val,
                    205 => b.return_res_p += line.val,
                    _ => {}
                }
            }
            if slot == 2 && item_weapon_enh_p != 0 {
                b.base_min_dmg += (item_min_dmg * (100 + item_weapon_enh_p)) / 100;
                b.base_max_dmg += (item_max_dmg * (100 + item_weapon_enh_p)) / 100;
            } else {
                b.base_min_dmg += item_min_dmg;
                b.base_max_dmg += item_max_dmg;
            }
        }
        for ab in self.state_bonuses() {
            b.hit_recover += ab.hit_recover;
            b.freeze_reduce += ab.freeze_reduce;
            b.poison_reduce += ab.poison_reduce;
            b.stun_reduce += ab.stun_reduce;
            b.rphy += ab.all_res_p + ab.rphy;
            b.rcold += ab.all_res_p + ab.rcold;
            b.rfire += ab.all_res_p + ab.rfire;
            b.rlight += ab.all_res_p + ab.rlight;
            b.rpois += ab.all_res_p + ab.rpois;
            b.def_flat += ab.add_def;
            b.ar_pct += ab.ar_pct;
            b.attack_speed += ab.attack_speed;
            b.cast_speed += ab.cast_speed;
            b.melee_ret_pct += ab.melee_ret_pct;
            b.range_ret_pct += ab.range_ret_pct;
            b.mana_shield_pct += ab.mana_shield_pct;
            b.dynamic_magic_shield += ab.dynamic_magic_shield;
            b.mp_pct += ab.mana_max_pct;
            b.mp_regen += ab.mana_regen;
            b.return_res_p += ab.return_res_p;
            b.fatally_strike_res += ab.fatally_strike_res;
        }
        // Damage lines from `passive_bonuses` (`SkillStyle == 3`) are aggregated directly inside
        // `evaluate_skill_damage_with_passives_weapon_and_enhance` to avoid double-counting.
        for (_, ab) in &self.aura_bonuses {
            b.fire_dmg += ab.add_fire_dmg;
            b.in_fire_dmg += ab.add_fire_magic;
            if ab.add_physics_dmg_p != 0
                && weapon_matches_add_physics_damage_p(ab.add_physics_dmg_weapon, weapon_code)
            {
                b.dmg_pct += ab.add_physics_dmg_p;
            }
            b.cold_dmg += ab.add_cold_dmg_v;
            b.deadly_strike += ab.deadly_strike_p;
        }
        b
    }

    /// Passive `addphysicsdamage_p` (e.g. 151 Võ Đang Kiếm Pháp) matching the equipped weapon,
    /// included on the F3 character sheet without double-counting inside `eval_skill_hit`.
    pub fn passive_weapon_dmg_pct(&self) -> i32 {
        let weapon_code = self.equipped_weapon_code();
        self.passive_bonuses
            .iter()
            .filter(|(_, _, ab)| {
                ab.add_physics_dmg_p != 0
                    && weapon_matches_add_physics_damage_p(ab.add_physics_dmg_weapon, weapon_code)
            })
            .map(|(_, _, ab)| ab.add_physics_dmg_p)
            .sum()
    }

    /// Passive `deadlystrikeenhance_p` (e.g. 151 Võ Đang Kiếm Pháp, 166 Thái Cực Thần Công),
    /// kept separate from `eb.deadly_strike` so `hit_deadly_pct` does not double-count passives.
    pub fn passive_deadly_strike_p(&self) -> i32 {
        self.passive_bonuses
            .iter()
            .map(|(_, _, ab)| ab.deadly_strike_p)
            .sum()
    }

    /// True when wielding an active, non-broken ranged weapon (`detail == 1`: phi tiêu, phi đao, tụ tiễn).
    pub fn has_ranged_weapon(&self) -> bool {
        self.is_equip_slot_active(2)
            && self.equipped[2]
                .as_ref()
                .is_some_and(|w| !w.is_broken() && w.detail == 1)
    }

    /// Base physical damage (`KPlayer::SetNpcPhysicsDamage` `0x080c38a0` +
    /// `KItemList::GetWeaponDamage` `0x08077d70` + `m_CurrentAddPhysicsDamage`):
    /// `scaling_stat / 5 + weapon_dmg + flat_dmg` (ranged uses `Dex / 5`, melee/unarmed `Str / 5`).
    /// Does NOT multiply by `eb.dmg_pct` (`addphysicsdamage_p` / attr 126), which is added linearly
    /// AFTER `physicsenhance_p` and `synergy_pct` via `KPlayer::GetWeaponEnhance` (`0x080c3bb0`)
    /// inside `KNpc::CalcPhysicsAttribDamage` (`0x080925f0`).
    pub fn damage_min(&self) -> i32 {
        let eb = self.compute_equip_bonuses();
        let scaling_stat = if self.has_ranged_weapon() {
            self.dexterity + eb.dex_b
        } else {
            self.strength + eb.str_b
        };
        scaling_stat / 5 + eb.base_min_dmg + eb.flat_dmg
    }

    pub fn damage_max(&self) -> i32 {
        let eb = self.compute_equip_bonuses();
        let scaling_stat = if self.has_ranged_weapon() {
            self.dexterity + eb.dex_b
        } else {
            self.strength + eb.str_b
        };
        scaling_stat / 5 + eb.base_max_dmg + eb.flat_dmg
    }

    /// Character-sheet (F3) basic-attack damage min/max, applying `eb.dmg_pct` plus learned
    /// weapon-matching passive `addphysicsdamage_p` linearly to the full base physical damage
    /// (`scaling_stat / 5 + weapon + flat_dmg`) per `KNpc::CalcPhysicsAttribDamage` (`0x080925f0`).
    pub fn display_damage_min(&self) -> i32 {
        let eb = self.compute_equip_bonuses();
        let total_pct = eb.dmg_pct + self.passive_weapon_dmg_pct();
        let base = self.damage_min();
        if total_pct == 0 {
            base
        } else {
            (base + (base * total_pct) / 100).max(1)
        }
    }

    pub fn display_damage_max(&self) -> i32 {
        let eb = self.compute_equip_bonuses();
        let total_pct = eb.dmg_pct + self.passive_weapon_dmg_pct();
        let base = self.damage_max();
        if total_pct == 0 {
            base
        } else {
            (base + (base * total_pct) / 100).max(1)
        }
    }

    /// Mirrors `KPlayer::GetEngergyDamage` (`0x080bf2a0`): returns `m_nCurEngergy`
    /// (base energy plus equipment `+Nội công` / `eng_b`).
    pub fn eval_energy(&self) -> i32 {
        let eb = self.compute_equip_bonuses();
        (self.energy + eb.eng_b).max(0)
    }

    /// Single entry point for evaluating a player's skill hit damage before resistance mitigation:
    /// combines `eval_energy()` (base + `eb.eng_b`), `equipped_weapon_code()`,
    /// `skills_with_equip_bonus()`, passive/synergy aggregation, `eb.dmg_pct`
    /// (`KPlayer::GetWeaponEnhance` `0x080c3bb0`), and `snapshot_equip_elem_damage()`.
    #[allow(clippy::too_many_arguments)]
    pub fn eval_skill_hit<S: ScriptSource + ?Sized>(
        &self,
        root: &S,
        tables: &PlayerTables,
        sdef: Option<&SkillDef>,
        skill_id: u16,
        base_dmg: i32,
        skill_lv: i32,
        seed: u64,
    ) -> EvaluatedSkillDamage {
        let boosted = self.skills_with_equip_bonus(tables);
        let eb = self.compute_equip_bonuses();
        let mut ev = SkillDef::evaluate_skill_damage_with_passives_weapon_and_enhance(
            root,
            Some(tables),
            &boosted,
            sdef,
            skill_id,
            base_dmg,
            skill_lv,
            self.eval_energy(),
            Some(self.equipped_weapon_code()),
            eb.dmg_pct,
            seed,
        );
        self.snapshot_equip_elem_damage_with_bonuses(&eb, &mut ev);
        ev
    }

    /// Mirrors `KNpc::AppendSkillEffect(bIsPhysical, ..)`: equipment elemental damage (attrs 122..125)
    /// is snapshotted into the missile at cast time, and only for physical (outer) skills.
    pub fn snapshot_equip_elem_damage(&self, eval: &mut EvaluatedSkillDamage) {
        let eb = self.compute_equip_bonuses();
        self.snapshot_equip_elem_damage_with_bonuses(&eb, eval);
    }

    fn snapshot_equip_elem_damage_with_bonuses(&self, eb: &EquipBonuses, eval: &mut EvaluatedSkillDamage) {
        // `magic_ignoredefense_p` (58): equipment stacks with skill ignore-defense %, clamped 0..=100.
        eval.ignore_def = (eval.ignore_def + eb.ignore_def).clamp(0, 100);
        // `magic_poisonenhance_p` (164 + passive Ngũ Độc Kỳ Kinh): shorten the base poison interval
        // BEFORE the single `MixPoisonDamage` call (`KNpc::CalcPoisonAttribDamage`, `0x08092a90`).
        let enh = (eval.poison_enh + eb.poison_enhance).clamp(0, 99);
        eval.poison_enh = enh;
        if eval.poison_base.0 == 0 && eval.poison_dmg > 0 {
            let c = eval.poison_interval.max(1);
            let t = (eval.poison_ticks.max(1) as u64) * c;
            eval.poison_base = (eval.poison_dmg, t, c);
        }
        eval.stun_pct += eb.stun_pct.max(0);
        eval.knockback_pct += eb.knockback_pct.max(0);
        eval.fatally_strike_pct += eb.fatally_strike.max(0);
        // `KNpc::CalcFireAttribDamage` (`0x08092c10`): `m_CurrentFireEnhance` widens ONLY the
        // skill's own `firedamage_v` `max` (`nValue[2]`) before rolling `[min, max)` in
        // `KNpc::CalcDamage` (`0x0809e790`), NOT adding flat `fire_max * enh / 100` to every hit.
        // Does NOT boost `addfiremagic_v`, Energy, `addfiredamage_v`, or equipment fire damage.
        let fire_enh = i64::from(eval.fire_enh)
            + i64::from(eb.fire_enhance)
            + self.aura_bonuses.iter().map(|(_, ab)| i64::from(ab.fire_enhance_p)).sum::<i64>();
        if fire_enh > 0 && eval.fire_max > 0 {
            let boosted_max = i64::from(eval.fire_max)
                .saturating_add(i64::from(eval.fire_max).saturating_mul(fire_enh) / 100)
                .min(i64::from(i32::MAX)) as i32;
            let min = if eval.fire_min > 0 {
                eval.fire_min.min(boosted_max)
            } else {
                eval.fire_rolled.min(boosted_max)
            };
            let new_roll = if boosted_max > min {
                damage_roll(min, boosted_max, eval.fire_seed)
            } else {
                min
            };
            let delta = i64::from(new_roll) - i64::from(eval.fire_rolled);
            eval.elem_dmg = i64::from(eval.elem_dmg)
                .saturating_add(delta)
                .clamp(0, i64::from(i32::MAX)) as i32;
            if eval.elem_channels.iter().any(|&v| v > 0) {
                eval.elem_channels[2] = i64::from(eval.elem_channels[2])
                    .saturating_add(delta)
                    .clamp(0, i64::from(i32::MAX)) as i32;
            }
            eval.fire_rolled = new_roll;
            eval.fire_max = boosted_max;
        }
        let eq_cold_enh: i32 = eb.cold_enhance.max(0);
        let total_cold_enh: i32 = (eq_cold_enh + eval.cold_enh).max(0);
        // `KNpc::CalcLightAttribDamage` (`0x08092960`): `min += (max - min) * enhance / 100`.
        // Applies whenever the skill has a lightning damage roll gap (including multi-element
        // skills like 351/352 Loạn Hoàn Kích where `eval.elem` is `Poison`).
        let light_enh = eval.light_enh + eb.light_enhance;
        let has_light_ch = if eval.elem_channels.iter().any(|&v| v > 0) {
            eval.elem_channels[3] > 0
        } else {
            eval.elem == Some(SkillElement::Light)
        };
        if light_enh > 0 && eval.light_gap > 0 && has_light_ch {
            let add = (eval.light_gap as i64 * light_enh as i64 / 100) as i32;
            eval.elem_dmg += add;
            if eval.elem_channels.iter().any(|&v| v > 0) {
                eval.elem_channels[3] += add;
            }
        }
        if !eval.is_outer {
            // Inner (nội công) skills: apply each matching inner equipment line (attrs 168..172)
            // per active channel so multi-element skills like 351/352 Loạn Hoàn Kích receive every
            // matching channel bonus (not only `eval.elem`).
            if eval.elem_channels.iter().any(|&v| v > 0) {
                let mut total_add = 0i32;
                let additions = [
                    (0usize, eval.elem_channels[0] > 0, eb.in_phys_dmg),
                    (1usize, eval.elem_channels[1] > 0, eb.in_cold_dmg),
                    (2usize, eval.elem_channels[2] > 0 && eval.fire_max > 0, eb.in_fire_dmg),
                    (3usize, eval.elem_channels[3] > 0, eb.in_light_dmg),
                ];
                for (ch_idx, active, val) in additions {
                    let add = if active { val.max(0) } else { 0 };
                    if add > 0 {
                        eval.elem_channels[ch_idx] += add;
                        total_add += add;
                    }
                }
                eval.elem_dmg += total_add;
            } else if eval.elem_dmg > 0 {
                let add = match eval.elem {
                    None => eb.in_phys_dmg,
                    Some(SkillElement::Cold) => eb.in_cold_dmg,
                    Some(SkillElement::Fire) if eval.fire_max > 0 => eb.in_fire_dmg,
                    Some(SkillElement::Fire) => 0,
                    Some(SkillElement::Light) => eb.in_light_dmg,
                    // Inner poison (`in_poison_dmg`) is mixed once via `recompute_poison` below.
                    Some(SkillElement::Poison) => 0,
                }
                .max(0);
                eval.elem_dmg += add;
            }
            if eq_cold_enh > 0 && eval.has_skill_cold {
                eval.slow_frames = eval.slow_frames.saturating_add(eq_cold_enh as u64);
            }
            if eval.poison_base.0 > 0 {
                eval.recompute_poison(eb.in_poison_dmg.max(0), enh);
            }
            return;
        }
        eval.eq_fire = eval.eq_fire.saturating_add(eb.fire_dmg.max(0));
        eval.eq_cold = eb.cold_dmg.max(0);
        // `CalcColdAttribDamage` (`0x08092810`):
        // - Skill part: `nValue[1] = skill.nValue[1] + m_CurrentColdEnhance`.
        // - Outer part: `max(nValue[1], m_CurrentColdDamage.nValue[1] + m_CurrentColdEnhance)`.
        if eq_cold_enh > 0 && eval.has_skill_cold {
            eval.slow_frames = eval.slow_frames.saturating_add(eq_cold_enh as u64);
        }
        let eq_add_cold_time = cold_time_from_add_cold_damage_v(eval.eq_cold);
        let outer_cold_time = eval.add_cold_time.max(eq_add_cold_time);
        if outer_cold_time > 0 && (eval.has_skill_cold || eval.eq_cold > 0 || eval.add_cold_time > 0) {
            eval.slow_frames = eval
                .slow_frames
                .max(outer_cold_time.saturating_add(total_cold_enh as u64));
        }
        eval.eq_light = eval.eq_light.saturating_add(eb.light_dmg.max(0));
        let eq_poison = eb.poison_dmg.max(0);
        // `KNpc::CalcPoisonAttribDamage` (`0x08092a90`): for outer skills, combine passive
        // `addpoisondamage_v` + equipment `poison_dmg` into a single `MixPoisonDamage` call.
        if eval.poison_base.0 > 0 || eval.poison_passive_add > 0 || eq_poison > 0 {
            eval.recompute_poison(eq_poison, enh);
            eval.eq_poison = 0;
        }
    }

    /// `KNpc::SetImmediatelySkillEffect` / `ReceiveDamage`: capped by `FreezeTimeReduceMax = 77`.
    pub fn freeze_frames_after_reduce(&self, frames: u64) -> u64 {
        crate::apply_freeze_time_reduce(frames, self.compute_equip_bonuses().freeze_reduce)
    }

    /// `KNpc::ReceiveDamage` (`0x080a1dd0`): capped at 75% (`frames / 4` at `>= 75%`).
    pub fn poison_frames_after_reduce(&self, frames: u64) -> u64 {
        crate::apply_poison_or_stun_time_reduce(frames, self.compute_equip_bonuses().poison_reduce)
    }

    /// `KNpc::ReceiveDamage` (`0x080a1dd0`): capped at 75% (`frames / 4` at `>= 75%`).
    pub fn stun_frames_after_reduce(&self, frames: u64) -> u64 {
        crate::apply_poison_or_stun_time_reduce(frames, self.compute_equip_bonuses().stun_reduce)
    }

    pub fn attack_rating(&self) -> i32 {
        self.attack_rating_with(0)
    }

    /// Attack rating of one skill: `KNpc::AppendSkillEffect` (`0x08092d30`) adds its `attackrating_p`.
    pub fn attack_rating_with(&self, skill_pct: i32) -> i32 {
        self.attack_rating_snapshot().with_skill(skill_pct)
    }

    pub fn attack_rating_snapshot(&self) -> AttackRatingSnapshot {
        let eb = self.compute_equip_bonuses();
        let dex = i64::from(self.dexterity) + i64::from(eb.dex_b);
        AttackRatingSnapshot {
            base: (dex * 4 - 28).max(0) + i64::from(eb.ar),
            percent: i64::from(eb.ar_pct),
        }
    }

    pub fn defense(&self) -> i32 {
        let eb = self.compute_equip_bonuses();
        let eff_dex = self.dexterity + eb.dex_b;
        let eq_def = eb.base_defense + eb.def_flat;
        let baiguolu = if self.has_skill_state(442) { 15 } else { 0 };
        let base = eff_dex / 4 + eq_def + baiguolu;
        if eb.def_pct != 0 {
            (base * (100 + eb.def_pct).max(0) / 100).max(0)
        } else {
            base
        }
    }

    /// Authentic `KNpc::SetStateSkillEffect` (`0x080a11b0`) semantics:
    /// - New `skill_id`: inserts when `frames > 0`.
    /// - Same `skill_id` & `frames == 0`: removes state.
    /// - Same `skill_id` & `state_type != 0`: replaces level and refreshes `remaining_frames`.
    /// - Same `skill_id` & `force == true` (`state_type == 0`): replaces level, keeps `remaining_frames`.
    /// - Same `skill_id` & same `level`: refreshes `remaining_frames`.
    /// - Same `skill_id` & higher `level`: replaces level, KEEPS existing `remaining_frames`.
    /// - Same `skill_id` & lower `level`: rejects (keeps existing level and `remaining_frames`).
    pub fn apply_skill_state(&mut self, skill_id: u16, level: i32, frames: i32) -> bool {
        self.apply_skill_state_ex(skill_id, level, frames, 0, false)
    }

    pub fn apply_skill_state_ex(
        &mut self,
        skill_id: u16,
        level: i32,
        frames: i32,
        state_type: i32,
        force: bool,
    ) -> bool {
        self.apply_skill_state_full(skill_id, level, frames, state_type, force, false)
    }

    pub fn apply_skill_state_full(
        &mut self,
        skill_id: u16,
        level: i32,
        frames: i32,
        state_type: i32,
        force: bool,
        keep_on_death: bool,
    ) -> bool {
        if skill_id == 0 || level <= 0 || frames < 0 {
            return false;
        }
        if let Some(idx) = self.skill_states.iter().position(|s| s.skill_id == skill_id) {
            if frames == 0 {
                self.skill_states.remove(idx);
                return true;
            }
            let existing = &mut self.skill_states[idx];
            if force || state_type != 0 {
                existing.level = level;
                existing.state_type = state_type;
                existing.keep_on_death = keep_on_death;
                if state_type != 0 {
                    existing.remaining_frames = frames;
                }
                return true;
            }
            if existing.level == level {
                existing.remaining_frames = frames;
                existing.state_type = state_type;
                existing.keep_on_death = keep_on_death;
                return true;
            }
            if existing.level < level {
                existing.level = level;
                existing.state_type = state_type;
                existing.keep_on_death = keep_on_death;
                return true;
            }
            return false;
        }
        if frames == 0 {
            return false;
        }
        self.skill_states.push(SkillStateEntry {
            skill_id,
            level,
            remaining_frames: frames,
            state_type,
            keep_on_death,
        });
        true
    }

    /// Bonuses of the timed states and of the passive skills.
    fn state_bonuses(&self) -> impl Iterator<Item = &AuraStateBonus> {
        self.aura_bonuses.iter().map(|(_, b)| b).chain(self.passive_bonuses.iter().map(|(_, _, b)| b))
    }

    /// `KSkill::CastPassivitySkill` (`0x08100ab0`): a learned passive skill is a state without an end.
    /// Reads the scripts only when a passive skill or its level changed. Returns `true` for a change.
    pub fn refresh_passives<S, R>(&mut self, tables: &PlayerTables, root: impl FnOnce() -> R) -> bool
    where
        S: ScriptSource + ?Sized,
        R: std::ops::Deref<Target = S>,
    {
        let eb = self.compute_equip_bonuses();
        let mut now: Vec<(u16, i32)> = self
            .skills
            .iter()
            .filter(|s| {
                tables
                    .skill_def(s.id)
                    .is_some_and(|d| d.is_passive() && d.req_level <= self.level)
            })
            .filter_map(|s| {
                let eff = self.effective_skill_level(s.id, tables);
                (eff > 0).then_some((s.id, eff))
            })
            .collect();
        for &(sid, _) in &eb.specific_skills {
            if now.iter().any(|&(id, _)| id == sid) {
                continue;
            }
            if tables
                .skill_def(sid)
                .is_some_and(|d| d.is_passive() && d.req_level <= self.level)
            {
                let eff = eb.specific_skill_bonus(sid).max(0).clamp(0, 63);
                if eff > 0 {
                    now.push((sid, eff));
                }
            }
        }
        if now.iter().copied().eq(self.passive_bonuses.iter().map(|&(id, lv, _)| (id, lv))) {
            return false;
        }
        let root = root();
        self.passive_bonuses = now
            .into_iter()
            .map(|(id, lv)| {
                let attrs = tables
                    .skill_def(id)
                    .map(|d| eval_skill_script_attribs(&*root, &d.lvl_set_script, &d.lvl_settings, lv))
                    .unwrap_or_default();
                let (bonus, _) = crate::extract_timed_bonus_from_attrs(&attrs);
                // Keep all passive state lines (matching `KSkill::CastPassivitySkill` `0x08100ab0`);
                // `compute_equip_bonuses()` restricts damage/crit lines to `aura_bonuses` so
                // `eval_skill_hit` does not double-count passives, while F3 uses `passive_weapon_dmg_pct()`.
                let bonus = AuraStateBonus {
                    mana_regen: attrs.get("manareplenish_v").map_or(0, |v| v.0),
                    ..bonus
                };
                (id, lv, bonus)
            })
            .collect();
        drop(root);
        self.recalc_equip_bonuses(tables);
        true
    }

    pub fn set_aura_bonus(&mut self, skill_id: u16, bonus: AuraStateBonus) {
        if let Some((_, existing)) = self.aura_bonuses.iter_mut().find(|(id, _)| *id == skill_id) {
            *existing = bonus;
        } else {
            self.aura_bonuses.push((skill_id, bonus));
        }
    }

    /// Tick all active timed skill states by 1 server frame (18 FPS).
    /// Returns `true` if any state expired on this tick.
    pub fn tick_skill_states(&mut self) -> bool {
        if let Some(ref mut p) = self.portal_pos {
            p.remaining_frames -= 1;
            if p.remaining_frames <= 0 {
                self.portal_pos = None;
            }
        }
        if self.skill_states.is_empty() {
            if !self.aura_bonuses.is_empty() {
                self.aura_bonuses.clear();
                return true;
            }
            return false;
        }
        let before = self.skill_states.len();
        for s in &mut self.skill_states {
            s.remaining_frames -= 1;
        }
        self.skill_states.retain(|s| s.remaining_frames > 0);
        let expired = self.skill_states.len() != before;
        if expired {
            let active: Vec<u16> = self.skill_states.iter().map(|s| s.skill_id).collect();
            self.aura_bonuses.retain(|(id, _)| active.contains(id));
        }
        expired
    }

    pub fn has_skill_state(&self, skill_id: u16) -> bool {
        self.skill_states
            .iter()
            .any(|s| s.skill_id == skill_id && s.remaining_frames > 0)
    }

    /// Total character Lucky (`m_CurrentLucky`, capped at 100):
    /// base task lucky + equipment `magic_lucky_v` (135) + 10 when skill 441 (Thiên Sơn Bảo Lộ) is active.
    pub fn lucky(&self) -> i32 {
        let base = self.tasks.get(&9991).copied().unwrap_or(0);
        let equip_bonus = self.compute_equip_bonuses().lucky;
        let state_bonus = if self.has_skill_state(441) { 10 } else { 0 };
        (base + equip_bonus + state_bonus).clamp(0, 100)
    }

    /// EXP multiplier from active skill states (2x when skill 440 Tiên Thảo Lộ is active).
    pub fn exp_multiplier(&self) -> i32 {
        if self.has_skill_state(440) { 2 } else { 1 }
    }

    /// SHXT extension attr `176` (G only): `+%` experience from kills. No Minh Phụng counterpart.
    pub fn exp_bonus_pct(&self) -> i32 {
        self.compute_equip_bonuses().exp_pct.max(0)
    }

    /// Uncapped `(base_res, max_res)` per channel `[phys, cold, light, fire, poison]`
    /// so `mitigate_channel` can apply `seriesdamage_p` BEFORE capping (matching `KNpc::ReceiveDamage`).
    pub fn resistances_raw_and_max(&self, tables: &PlayerTables) -> [(i32, i32); 5] {
        let [phys, cold, light, fire, poison] =
            tables.series[(self.series as usize).min(4)].base_resistances(self.level);
        let eb = self.compute_equip_bonuses();
        [
            (phys + eb.rphy, (75 + eb.rphy_max).clamp(0, 95)),
            (cold + eb.rcold, (75 + eb.rcold_max).clamp(0, 95)),
            (light + eb.rlight, (75 + eb.rlight_max).clamp(0, 95)),
            (fire + eb.rfire, (75 + eb.rfire_max).clamp(0, 95)),
            (poison + eb.rpois, (75 + eb.rpois_max).clamp(0, 95)),
        ]
    }

    pub fn resistances(&self, tables: &PlayerTables) -> (i32, i32, i32, i32, i32) {
        let [phys, cold, light, fire, poison] =
            tables.series[(self.series as usize).min(4)].base_resistances(self.level);
        let eb = self.compute_equip_bonuses();
        (
            (phys + eb.rphy).clamp(-100, (75 + eb.rphy_max).clamp(0, 100)),
            (cold + eb.rcold).clamp(-100, (75 + eb.rcold_max).clamp(0, 100)),
            (light + eb.rlight).clamp(-100, (75 + eb.rlight_max).clamp(0, 100)),
            (fire + eb.rfire).clamp(-100, (75 + eb.rfire_max).clamp(0, 100)),
            (poison + eb.rpois).clamp(-100, (75 + eb.rpois_max).clamp(0, 100)),
        )
    }

    pub fn recalc_equip_bonuses(&mut self, tables: &PlayerTables) {
        self.factions = std::sync::Arc::clone(&tables.factions);
        let g = &tables.series[(self.series as usize).min(4)];
        let eb = self.compute_equip_bonuses();
        let mut aura_life_max_pct = 0i32;
        let mut aura_speed_pct = 0i32;
        for ab in self.state_bonuses() {
            aura_speed_pct += ab.speed_pct;
            aura_life_max_pct += ab.life_max_pct;
        }
        // Khớp `jx_linux_y` 6.0 Bạch Kim: nhân % trên chỉ số gốc `m_LifeMax`/`m_ManaMax`/`m_StaminaMax`
        // (LifeMaxP `0x080ae440`, ManaMaxP `0x080ae2a0`, StaminaMaxP `0x080adeb0`).
        let base_life_no_eq = (self.life_max - self.equip_hp_bonus).max(1);
        let eq_hp = eb.hp + eb.vit_b * g.life_per_vitality;
        let new_hp = eq_hp + base_life_no_eq * (eb.hp_pct + aura_life_max_pct) / 100;
        let base_mana_no_eq = (self.mana_max - self.equip_mp_bonus).max(1);
        let eq_mp = eb.mp + eb.eng_b * g.mana_per_energy;
        let new_mp = eq_mp + base_mana_no_eq * eb.mp_pct / 100;
        let base_sp_no_eq = (self.stamina_max - self.equip_sp_bonus).max(1);
        let eq_sp = eb.sp + eb.vit_b * g.stamina_per_vitality;
        let new_sp = eq_sp + base_sp_no_eq * eb.sp_pct / 100;
        let total_speed_pct = eb.speed_pct + aura_speed_pct;
        let new_ws = if total_speed_pct > 0 {
            (tables.walk_speed * total_speed_pct / 100).max(1)
        } else {
            0
        };
        let new_rs = if total_speed_pct > 0 {
            (tables.run_speed * total_speed_pct / 100).max(1)
        } else {
            0
        };

        self.life_max = (self.life_max - self.equip_hp_bonus + new_hp).max(1);
        self.mana_max = (self.mana_max - self.equip_mp_bonus + new_mp).max(1);
        self.stamina_max = (self.stamina_max - self.equip_sp_bonus + new_sp).max(1);
        self.walk_speed = (self.walk_speed - self.equip_ws_bonus + new_ws).max(1);
        self.run_speed = (self.run_speed - self.equip_speed_bonus + new_rs).max(1);
        self.life = self.life.min(self.life_max);
        self.mana = self.mana.min(self.mana_max);
        self.stamina = self.stamina.min(self.stamina_max);

        self.equip_hp_bonus = new_hp;
        self.equip_mp_bonus = new_mp;
        self.equip_sp_bonus = new_sp;
        self.equip_ws_bonus = new_ws;
        self.equip_speed_bonus = new_rs;
    }

    /// Abrade worn equipment matching `data/client/settings/item/abraderate.ini`,
    /// `KItem::Abrade` (`0x08070380`) and `KItemSet::GetAbradeRange` (`0x08081de0`):
    /// - `[Attack]`: Weapon=256 (all others 0)
    /// - `[Defend]`: Head/Body/Belt/Cuff=320, Foot=0
    /// - `[Move]`: Foot=2560, Horse=5120 (only when mounted)
    /// - `[Repair]`: WarningBaseline=5
    /// Returns `(changed, notices)`.
    pub fn abrade_equipped(&mut self, kind: AbradeKind, seed: u64) -> (bool, Vec<String>) {
        let slots: &[(usize, u64)] = match kind {
            AbradeKind::Attack => &[(2, 256)],
            AbradeKind::Defend => &[(0, 320), (3, 320), (4, 320), (5, 320)],
            AbradeKind::Move => &[(9, 2560), (10, 5120)],
        };
        let is_mounted = self.horse;
        let mut changed = false;
        let mut notices = Vec::new();
        for &(slot, range) in slots {
            if range == 0 || (kind == AbradeKind::Move && slot == 10 && !is_mounted) {
                continue;
            }
            let Some(item) = self.equipped.get_mut(slot).and_then(Option::as_mut) else {
                continue;
            };
            if item.max_durability <= 0 || item.durability <= 0 || item.is_indestructible() {
                continue;
            }
            let roll = abrade_hash(seed ^ ((slot as u64).wrapping_add(1).wrapping_mul(0x517C_C1B7)));
            if roll % range == 0 {
                item.durability = (item.durability - 1).max(0);
                changed = true;
                if item.durability == 0 {
                    notices.push(format!(
                        "Trang bị [{}] đã hỏng (độ bền 0/{})!",
                        item.name, item.max_durability
                    ));
                } else if item.durability <= 5 {
                    notices.push(format!(
                        "Trang bị [{}] sắp hỏng (độ bền {}/{})!",
                        item.name, item.durability, item.max_durability
                    ));
                }
            }
        }
        (changed, notices)
    }

    pub fn ensure_grids_placed(&mut self) {
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        grid_ensure_all_placed(&mut self.store_box, STORE_BOX_TABS, STORE_BOX_GRID_W, STORE_BOX_GRID_H);
    }

    fn find_stack_target(items: &[ItemInstance], tab: u8, gx: u8, gy: u8, exclude_uid: Option<u32>, src: &ItemInstance) -> Option<usize> {
        if !src.is_stackable() {
            return None;
        }
        items.iter().position(|dst| {
            exclude_uid != Some(dst.uid)
                && dst.grid_tab == tab
                && dst.grid_x != u8::MAX
                && dst.grid_y != u8::MAX
                && gx >= dst.grid_x
                && gx < dst.grid_x.saturating_add(dst.width.max(1))
                && gy >= dst.grid_y
                && gy < dst.grid_y.saturating_add(dst.height.max(1))
                && dst.can_stack_with(src)
                && dst.count < dst.max_stack()
        })
    }

    fn set_place(items: &mut [ItemInstance], uid: u32, (tab, gx, gy): (u8, u8, u8)) {
        if let Some(it) = items.iter_mut().find(|i| i.uid == uid) {
            (it.grid_tab, it.grid_x, it.grid_y) = (tab, gx, gy);
        }
    }

    /// Moves item `uid` from one room to a place in the other, and the item that was there back.
    fn exchange_between(
        source: &mut Vec<ItemInstance>,
        target: &mut Vec<ItemInstance>,
        uid: u32,
        to: (u8, u8, u8),
        (other, back): (u32, (u8, u8, u8)),
    ) {
        let (Some(i), Some(j)) =
            (source.iter().position(|it| it.uid == uid), target.iter().position(|it| it.uid == other))
        else {
            return;
        };
        std::mem::swap(&mut source[i], &mut target[j]);
        Self::set_place(source, other, back);
        Self::set_place(target, uid, to);
    }

    /// Total count of quest items (`genre == 4`, `detail`) in the player's bag (`KItemList::GetTaskItemNum`).
    pub fn quest_item_count(&self, detail: u16) -> i32 {
        self.bag
            .iter()
            .filter(|it| it.genre == jx_item::ITEM_GENRE_QUEST && it.detail == detail)
            .map(|it| (it.count as i32).max(1))
            .sum()
    }

    /// Whether at least one quest item (`genre == 4`, `detail`) exists in the bag (`KItemList::IsTaskItemExist`).
    pub fn has_quest_item(&self, detail: u16) -> bool {
        self.bag
            .iter()
            .any(|it| it.genre == jx_item::ITEM_GENRE_QUEST && it.detail == detail)
    }

    /// Removes one quest item (`genre == 4`, `detail`) from the bag (`KItemList::RemoveTaskItem`).
    pub fn remove_quest_item(&mut self, detail: u16) -> bool {
        let Some(pos) = self
            .bag
            .iter()
            .position(|it| it.genre == jx_item::ITEM_GENRE_QUEST && it.detail == detail)
        else {
            return false;
        };
        if self.bag[pos].count > 1 {
            self.bag[pos].count -= 1;
        } else {
            self.bag.remove(pos);
        }
        true
    }

    pub fn add_test_quest_item(&mut self, detail: u16, count: i32) {
        self.remove_test_quest_item(detail);
        let mut next_uid = self
            .bag
            .iter()
            .map(|it| it.uid)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        for _ in 0..count.max(0) {
            let uid = next_uid;
            next_uid = next_uid.saturating_add(1);
            self.bag.push(ItemInstance {
                uid,
                name: format!("QuestItem#{detail}"),
                genre: jx_item::ITEM_GENRE_QUEST,
                count: 1,
                detail,
                particular: 0,
                series: 0,
                level: 1,
                req_level: 1,
                req_sex: None,
                req_str: 0,
                req_dex: 0,
                req_vit: 0,
                req_eng: 0,
                req_series: None,
                req_faction: None,
                quality: 0,
                price: 0,
                base_price: 0,
                icon: String::new(),
                obj_idx: 41,
                min_dmg: 0,
                max_dmg: 0,
                defense: 0,
                attack_rating_pct: 0,
                durability: -1,
                max_durability: 0,
                width: 1,
                height: 1,
                grid_x: u8::MAX,
                grid_y: u8::MAX,
                grid_tab: 0,
                gold_id: 0,
                ma_levels: [0; 6],
                gold_set_id: 0,
                gold_set_total: 0,
                magic_level_sum: 0,
                magic: Vec::new(),
                magic_times: Vec::new(),
                forbit_sell: false,
                stack: jx_item::StackRule::NONE,
            });
        }
    }

    pub fn remove_test_quest_item(&mut self, detail: u16) {
        self.bag
            .retain(|it| !(it.genre == jx_item::ITEM_GENRE_QUEST && it.detail == detail));
    }

    pub fn add_to_bag(&mut self, mut item: ItemInstance) -> Result<(u8, u8, u8), ItemInstance> {
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        if item.is_stackable() && item.count > 0 {
            let mut last_pos = None;
            for existing in &mut self.bag {
                if item.count == 0 {
                    break;
                }
                if existing.can_stack_with(&item) && existing.count < existing.max_stack() {
                    let add = (existing.max_stack() - existing.count).min(item.count);
                    existing.count += add;
                    item.count -= add;
                    last_pos = Some((existing.grid_tab, existing.grid_x, existing.grid_y));
                }
            }
            if item.count == 0 {
                return Ok(last_pos.unwrap_or((0, 0, 0)));
            }
        }
        let (w, h) = item.dims();
        let pref_tab = (item.grid_tab < BAG_TABS).then_some(item.grid_tab);
        let Some((tab, gx, gy)) = grid_find_first_fit(&self.bag, BAG_TABS, pref_tab, BAG_GRID_W, BAG_GRID_H, w, h, None)
        else {
            return Err(item);
        };
        item.grid_tab = tab;
        item.grid_x = gx;
        item.grid_y = gy;
        self.bag.push(item);
        Ok((tab, gx, gy))
    }

    /// Returns the item that made room, if there was one.
    pub fn move_in_bag(&mut self, uid: u32, tab: u8, gx: u8, gy: u8) -> Result<Option<u32>, &'static str> {
        if tab >= BAG_TABS {
            return Err("invalid_tab");
        }
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        let idx = self.bag.iter().position(|i| i.uid == uid).ok_or("no_item")?;
        if let Some(dst_idx) = Self::find_stack_target(&self.bag, tab, gx, gy, Some(uid), &self.bag[idx]) {
            let space = self.bag[dst_idx].max_stack().saturating_sub(self.bag[dst_idx].count);
            let transfer = space.min(self.bag[idx].count);
            self.bag[dst_idx].count += transfer;
            self.bag[idx].count -= transfer;
            if self.bag[idx].count == 0 {
                self.bag.remove(idx);
            }
            return Ok(None);
        }
        let (w, h) = self.bag[idx].dims();
        if !grid_can_place(&self.bag, tab, BAG_GRID_W, BAG_GRID_H, gx as usize, gy as usize, w, h, Some(uid)) {
            let (other, back) =
                plan_exchange(&self.bag, BAG_TABS, None, uid, (tab, gx, gy), BAG_GRID_W, BAG_GRID_H).ok_or("no_space")?;
            Self::set_place(&mut self.bag, uid, (tab, gx, gy));
            Self::set_place(&mut self.bag, other, back);
            return Ok(Some(other));
        }
        self.bag[idx].grid_tab = tab;
        self.bag[idx].grid_x = gx;
        self.bag[idx].grid_y = gy;
        Ok(None)
    }

    pub fn split_in_bag(
        &mut self,
        uid: u32,
        split_qty: u16,
        next_uid: &mut impl FnMut() -> u32,
    ) -> Result<u32, &'static str> {
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        let idx = self.bag.iter().position(|i| i.uid == uid).ok_or("no_item")?;
        if !self.bag[idx].is_stackable() {
            return Err("not_stackable");
        }
        let cur = self.bag[idx].count;
        if cur <= 1 || split_qty == 0 || split_qty >= cur {
            return Err("bad_qty");
        }
        let (w, h) = self.bag[idx].dims();
        let pref_tab = Some(self.bag[idx].grid_tab);
        let Some((tab, gx, gy)) = grid_find_first_fit(&self.bag, BAG_TABS, pref_tab, BAG_GRID_W, BAG_GRID_H, w, h, None)
        else {
            return Err("bag_full");
        };
        self.bag[idx].count -= split_qty;
        let mut split_item = self.bag[idx].clone();
        let new_uid = next_uid();
        split_item.uid = new_uid;
        split_item.count = split_qty;
        split_item.grid_tab = tab;
        split_item.grid_x = gx;
        split_item.grid_y = gy;
        self.bag.push(split_item);
        Ok(new_uid)
    }

    /// Returns the name of the item, and the item that came back in exchange.
    pub fn put_in_store_box(
        &mut self,
        uid: u32,
        target: Option<(u8, u8, u8)>,
    ) -> Result<(String, Option<u32>), &'static str> {
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        grid_ensure_all_placed(&mut self.store_box, STORE_BOX_TABS, STORE_BOX_GRID_W, STORE_BOX_GRID_H);
        let pos = self.bag.iter().position(|i| i.uid == uid).ok_or("no_item")?;
        let name = self.bag[pos].name.clone();
        if let Some((ttab, tx, ty)) = target {
            if ttab >= STORE_BOX_TABS {
                return Err("invalid_tab");
            }
            if let Some(dst_idx) = Self::find_stack_target(&self.store_box, ttab, tx, ty, None, &self.bag[pos]) {
                let space = self.store_box[dst_idx].max_stack().saturating_sub(self.store_box[dst_idx].count);
                let transfer = space.min(self.bag[pos].count);
                self.store_box[dst_idx].count += transfer;
                self.bag[pos].count -= transfer;
                if self.bag[pos].count == 0 {
                    self.bag.remove(pos);
                }
                return Ok((name, None));
            }
        } else if self.bag[pos].is_stackable() {
            for dst in &mut self.store_box {
                if self.bag[pos].count == 0 {
                    break;
                }
                if dst.can_stack_with(&self.bag[pos]) && dst.count < dst.max_stack() {
                    let add = (dst.max_stack() - dst.count).min(self.bag[pos].count);
                    dst.count += add;
                    self.bag[pos].count -= add;
                }
            }
            if self.bag[pos].count == 0 {
                self.bag.remove(pos);
                return Ok((name, None));
            }
        }
        let (w, h) = self.bag[pos].dims();
        let (tab, gx, gy) = match target {
            Some((ttab, tx, ty)) => {
                if !grid_can_place(
                    &self.store_box,
                    ttab,
                    STORE_BOX_GRID_W,
                    STORE_BOX_GRID_H,
                    tx as usize,
                    ty as usize,
                    w,
                    h,
                    None,
                ) {
                    let exchange =
                        plan_exchange(&self.bag, BAG_TABS, Some(&self.store_box), uid, (ttab, tx, ty), BAG_GRID_W, BAG_GRID_H)
                            .ok_or("box_no_space")?;
                    Self::exchange_between(&mut self.bag, &mut self.store_box, uid, (ttab, tx, ty), exchange);
                    return Ok((name, Some(exchange.0)));
                }
                (ttab, tx, ty)
            }
            None => grid_find_first_fit(
                &self.store_box,
                STORE_BOX_TABS,
                None,
                STORE_BOX_GRID_W,
                STORE_BOX_GRID_H,
                w,
                h,
                None,
            )
            .ok_or("box_full")?,
        };
        let mut item = self.bag.remove(pos);
        item.grid_tab = tab;
        item.grid_x = gx;
        item.grid_y = gy;
        self.store_box.push(item);
        Ok((name, None))
    }

    /// Returns the name of the item, and the item that came back in exchange.
    pub fn take_from_store_box(
        &mut self,
        uid: u32,
        target: Option<(u8, u8, u8)>,
    ) -> Result<(String, Option<u32>), &'static str> {
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        grid_ensure_all_placed(&mut self.store_box, STORE_BOX_TABS, STORE_BOX_GRID_W, STORE_BOX_GRID_H);
        let pos = self.store_box.iter().position(|i| i.uid == uid).ok_or("no_item")?;
        let name = self.store_box[pos].name.clone();
        if let Some((ttab, tx, ty)) = target {
            if ttab >= BAG_TABS {
                return Err("invalid_tab");
            }
            if let Some(dst_idx) = Self::find_stack_target(&self.bag, ttab, tx, ty, None, &self.store_box[pos]) {
                let space = self.bag[dst_idx].max_stack().saturating_sub(self.bag[dst_idx].count);
                let transfer = space.min(self.store_box[pos].count);
                self.bag[dst_idx].count += transfer;
                self.store_box[pos].count -= transfer;
                if self.store_box[pos].count == 0 {
                    self.store_box.remove(pos);
                }
                return Ok((name, None));
            }
        } else if self.store_box[pos].is_stackable() {
            for dst in &mut self.bag {
                if self.store_box[pos].count == 0 {
                    break;
                }
                if dst.can_stack_with(&self.store_box[pos]) && dst.count < dst.max_stack() {
                    let add = (dst.max_stack() - dst.count).min(self.store_box[pos].count);
                    dst.count += add;
                    self.store_box[pos].count -= add;
                }
            }
            if self.store_box[pos].count == 0 {
                self.store_box.remove(pos);
                return Ok((name, None));
            }
        }
        let (w, h) = self.store_box[pos].dims();
        let (tab, gx, gy) = match target {
            Some((ttab, tx, ty)) => {
                if !grid_can_place(
                    &self.bag,
                    ttab,
                    BAG_GRID_W,
                    BAG_GRID_H,
                    tx as usize,
                    ty as usize,
                    w,
                    h,
                    None,
                ) {
                    let exchange =
                        plan_exchange(&self.store_box, STORE_BOX_TABS, Some(&self.bag), uid, (ttab, tx, ty), STORE_BOX_GRID_W, STORE_BOX_GRID_H)
                            .ok_or("bag_no_space")?;
                    Self::exchange_between(&mut self.store_box, &mut self.bag, uid, (ttab, tx, ty), exchange);
                    return Ok((name, Some(exchange.0)));
                }
                (ttab, tx, ty)
            }
            None => grid_find_first_fit(
                &self.bag,
                BAG_TABS,
                None,
                BAG_GRID_W,
                BAG_GRID_H,
                w,
                h,
                None,
            )
            .ok_or("bag_full")?,
        };
        let mut item = self.store_box.remove(pos);
        item.grid_tab = tab;
        item.grid_x = gx;
        item.grid_y = gy;
        self.bag.push(item);
        Ok((name, None))
    }

    /// Returns the item that made room, if there was one.
    pub fn move_in_store_box(&mut self, uid: u32, tab: u8, gx: u8, gy: u8) -> Result<Option<u32>, &'static str> {
        if tab >= STORE_BOX_TABS {
            return Err("invalid_tab");
        }
        grid_ensure_all_placed(&mut self.store_box, STORE_BOX_TABS, STORE_BOX_GRID_W, STORE_BOX_GRID_H);
        let idx = self.store_box.iter().position(|i| i.uid == uid).ok_or("no_item")?;
        if let Some(dst_idx) = Self::find_stack_target(&self.store_box, tab, gx, gy, Some(uid), &self.store_box[idx]) {
            let space = self.store_box[dst_idx].max_stack().saturating_sub(self.store_box[dst_idx].count);
            let transfer = space.min(self.store_box[idx].count);
            self.store_box[dst_idx].count += transfer;
            self.store_box[idx].count -= transfer;
            if self.store_box[idx].count == 0 {
                self.store_box.remove(idx);
            }
            return Ok(None);
        }
        let (w, h) = self.store_box[idx].dims();
        if !grid_can_place(
            &self.store_box,
            tab,
            STORE_BOX_GRID_W,
            STORE_BOX_GRID_H,
            gx as usize,
            gy as usize,
            w,
            h,
            Some(uid),
        ) {
            let (other, back) =
                plan_exchange(&self.store_box, STORE_BOX_TABS, None, uid, (tab, gx, gy), STORE_BOX_GRID_W, STORE_BOX_GRID_H).ok_or("box_no_space")?;
            Self::set_place(&mut self.store_box, uid, (tab, gx, gy));
            Self::set_place(&mut self.store_box, other, back);
            return Ok(Some(other));
        }
        self.store_box[idx].grid_tab = tab;
        self.store_box[idx].grid_x = gx;
        self.store_box[idx].grid_y = gy;
        Ok(None)
    }

    pub fn split_in_store_box(
        &mut self,
        uid: u32,
        split_qty: u16,
        next_uid: &mut impl FnMut() -> u32,
    ) -> Result<u32, &'static str> {
        grid_ensure_all_placed(&mut self.store_box, STORE_BOX_TABS, STORE_BOX_GRID_W, STORE_BOX_GRID_H);
        let idx = self.store_box.iter().position(|i| i.uid == uid).ok_or("no_item")?;
        if !self.store_box[idx].is_stackable() {
            return Err("not_stackable");
        }
        let cur = self.store_box[idx].count;
        if cur <= 1 || split_qty == 0 || split_qty >= cur {
            return Err("bad_qty");
        }
        let (w, h) = self.store_box[idx].dims();
        let pref_tab = Some(self.store_box[idx].grid_tab);
        let Some((tab, gx, gy)) = grid_find_first_fit(
            &self.store_box,
            STORE_BOX_TABS,
            pref_tab,
            STORE_BOX_GRID_W,
            STORE_BOX_GRID_H,
            w,
            h,
            None,
        ) else {
            return Err("box_full");
        };
        self.store_box[idx].count -= split_qty;
        let mut split_item = self.store_box[idx].clone();
        let new_uid = next_uid();
        split_item.uid = new_uid;
        split_item.count = split_qty;
        split_item.grid_tab = tab;
        split_item.grid_x = gx;
        split_item.grid_y = gy;
        self.store_box.push(split_item);
        Ok(new_uid)
    }

    /// `KItemList::EnoughAttrib` (`0x080775d0`) + `KItemList::CanEquip` (`0x080777d0`).
    /// Checks all 8 SHXT requirement types (`32..=39`): current `str/dex/vit/eng >= req`,
    /// `level >= req_level`, `series == req_series`, `sex == req_sex`, `faction == req_faction`.
    /// Enum value `0` is valid for series (Kim), sex (Male), and faction (Thiếu Lâm).
    pub fn check_equip_requirements(
        &self,
        item: &ItemInstance,
        factions: &FactionTable,
    ) -> Result<(), &'static str> {
        if self.level < item.req_level {
            return Err("req_level");
        }
        if let Some(req_series) = item.req_series {
            if self.series != req_series {
                return Err("req_series");
            }
        }
        if let Some(req_sex) = item.req_sex {
            if self.sex != req_sex as i32 {
                return Err("req_sex");
            }
        }
        if let Some(req_fac) = item.req_faction {
            if factions.faction_id_u8(&self.faction) != Some(req_fac) {
                return Err("req_faction");
            }
        }
        if item.req_str > 0 || item.req_dex > 0 || item.req_vit > 0 || item.req_eng > 0 {
            let eb = self.compute_equip_bonuses();
            if item.req_str > 0 && self.strength + eb.str_b < item.req_str {
                return Err("req_str");
            }
            if item.req_dex > 0 && self.dexterity + eb.dex_b < item.req_dex {
                return Err("req_dex");
            }
            if item.req_vit > 0 && self.vitality + eb.vit_b < item.req_vit {
                return Err("req_vit");
            }
            if item.req_eng > 0 && self.energy + eb.eng_b < item.req_eng {
                return Err("req_eng");
            }
        }
        Ok(())
    }

    pub fn equip_from_bag(&mut self, uid: u32, tables: &PlayerTables) -> Result<String, &'static str> {
        self.equip_from_bag_slot(uid, None, tables)
    }

    pub fn equip_from_bag_slot(
        &mut self,
        uid: u32,
        target_slot: Option<usize>,
        tables: &PlayerTables,
    ) -> Result<String, &'static str> {
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        let idx = self
            .bag
            .iter()
            .position(|i| i.uid == uid)
            .ok_or("no_item")?;
        let item = &self.bag[idx];
        if item.genre == ITEM_GENRE_MEDICINE {
            return Err("is_medicine");
        }
        if item.genre != ITEM_GENRE_EQUIP {
            return Err("not_equip");
        }
        self.check_equip_requirements(item, &tables.factions)?;
        let slots = equip_slots_for_detail(item.detail);
        let slot = if let Some(req_slot) = target_slot {
            if !slots.contains(&req_slot) {
                return Err("wrong_slot");
            }
            req_slot
        } else {
            *slots
                .iter()
                .find(|&&s| self.equipped[s].is_none())
                .or_else(|| slots.first())
                .ok_or("invalid_slot")?
        };

        // Check if swapping out an existing worn item will fit in the bag after removing `uid`.
        let swap_pos = if let Some(old_item) = &self.equipped[slot] {
            let (ow, oh) = old_item.dims();
            let pref = (item.grid_tab, item.grid_x, item.grid_y);
            if pref.1 != u8::MAX
                && pref.2 != u8::MAX
                && grid_can_place(
                    &self.bag,
                    pref.0,
                    BAG_GRID_W,
                    BAG_GRID_H,
                    pref.1 as usize,
                    pref.2 as usize,
                    ow,
                    oh,
                    Some(uid),
                )
            {
                Some(pref)
            } else {
                Some(
                    grid_find_first_fit(
                        &self.bag,
                        BAG_TABS,
                        Some(item.grid_tab),
                        BAG_GRID_W,
                        BAG_GRID_H,
                        ow,
                        oh,
                        Some(uid),
                    )
                    .ok_or("bag_full")?,
                )
            }
        } else {
            None
        };

        let mut new_item = self.bag.remove(idx);
        new_item.grid_x = u8::MAX;
        new_item.grid_y = u8::MAX;
        new_item.grid_tab = 0;
        let name = new_item.name.clone();
        if let Some(mut old_item) = self.equipped[slot].replace(new_item) {
            let (tab, gx, gy) = swap_pos.unwrap_or((0, 0, 0));
            old_item.grid_tab = tab;
            old_item.grid_x = gx;
            old_item.grid_y = gy;
            self.bag.insert(idx, old_item);
        }
        self.recalc_equip_bonuses(tables);
        Ok(name)
    }

    pub fn equip_from_store_box(
        &mut self,
        uid: u32,
        target_slot: Option<usize>,
        tables: &PlayerTables,
    ) -> Result<String, &'static str> {
        grid_ensure_all_placed(&mut self.store_box, STORE_BOX_TABS, STORE_BOX_GRID_W, STORE_BOX_GRID_H);
        let idx = self
            .store_box
            .iter()
            .position(|i| i.uid == uid)
            .ok_or("no_item")?;
        let item = &self.store_box[idx];
        if item.genre == ITEM_GENRE_MEDICINE {
            return Err("is_medicine");
        }
        if item.genre != ITEM_GENRE_EQUIP {
            return Err("not_equip");
        }
        self.check_equip_requirements(item, &tables.factions)?;
        let slots = equip_slots_for_detail(item.detail);
        let slot = if let Some(req_slot) = target_slot {
            if !slots.contains(&req_slot) {
                return Err("wrong_slot");
            }
            req_slot
        } else {
            *slots
                .iter()
                .find(|&&s| self.equipped[s].is_none())
                .or_else(|| slots.first())
                .ok_or("invalid_slot")?
        };

        let swap_pos = if let Some(old_item) = &self.equipped[slot] {
            let (ow, oh) = old_item.dims();
            let pref = (item.grid_tab, item.grid_x, item.grid_y);
            if pref.1 != u8::MAX
                && pref.2 != u8::MAX
                && grid_can_place(
                    &self.store_box,
                    pref.0,
                    STORE_BOX_GRID_W,
                    STORE_BOX_GRID_H,
                    pref.1 as usize,
                    pref.2 as usize,
                    ow,
                    oh,
                    Some(uid),
                )
            {
                Some(pref)
            } else {
                Some(
                    grid_find_first_fit(
                        &self.store_box,
                        STORE_BOX_TABS,
                        Some(item.grid_tab),
                        STORE_BOX_GRID_W,
                        STORE_BOX_GRID_H,
                        ow,
                        oh,
                        Some(uid),
                    )
                    .ok_or("box_full")?,
                )
            }
        } else {
            None
        };

        let mut new_item = self.store_box.remove(idx);
        new_item.grid_x = u8::MAX;
        new_item.grid_y = u8::MAX;
        new_item.grid_tab = 0;
        let name = new_item.name.clone();
        if let Some(mut old_item) = self.equipped[slot].replace(new_item) {
            let (tab, gx, gy) = swap_pos.unwrap_or((0, 0, 0));
            old_item.grid_tab = tab;
            old_item.grid_x = gx;
            old_item.grid_y = gy;
            self.store_box.insert(idx, old_item);
        }
        self.recalc_equip_bonuses(tables);
        Ok(name)
    }

    pub fn unequip_slot(&mut self, slot: usize, tables: &PlayerTables) -> Result<String, &'static str> {
        self.unequip_slot_to(slot, None, tables)
    }

    /// `target` is the page and the cell of the bag; without it the item goes to the first free place.
    pub fn unequip_slot_to(
        &mut self,
        slot: usize,
        target: Option<(u8, u8, u8)>,
        tables: &PlayerTables,
    ) -> Result<String, &'static str> {
        if slot >= EQUIP_SLOT_COUNT {
            return Err("invalid_slot");
        }
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        let Some(ref worn) = self.equipped[slot] else {
            return Err("empty_slot");
        };
        let (w, h) = worn.dims();
        let (tab, gx, gy) = match target {
            Some((tab, ..)) if tab >= BAG_TABS => return Err("invalid_tab"),
            Some((tab, gx, gy)) => {
                if !grid_can_place(&self.bag, tab, BAG_GRID_W, BAG_GRID_H, gx as usize, gy as usize, w, h, None) {
                    return Err("bag_no_space");
                }
                (tab, gx, gy)
            }
            None => grid_find_first_fit(&self.bag, BAG_TABS, None, BAG_GRID_W, BAG_GRID_H, w, h, None)
                .ok_or("bag_full")?,
        };
        let mut item = self.equipped[slot].take().unwrap();
        if slot == 10 {
            self.horse = false;
        }
        let name = item.name.clone();
        item.grid_tab = tab;
        item.grid_x = gx;
        item.grid_y = gy;
        self.bag.push(item);
        self.recalc_equip_bonuses(tables);
        Ok(name)
    }

    pub fn remove_from_bag(&mut self, uid: u32) -> Option<ItemInstance> {
        let idx = self.bag.iter().position(|i| i.uid == uid)?;
        Some(self.bag.remove(idx))
    }

    pub fn clear_potion_states(&mut self) {
        self.life_potion.clear();
        self.mana_potion.clear();
        self.stamina_potion.clear();
    }

    /// Runs every server frame (18 FPS), applying `m_LifeState`/`m_ManaState` ticks every `GAME_UPDATE_TIME` (10) frames.
    pub fn tick_potions(&mut self) -> bool {
        if self.is_dead() {
            let had = self.life_potion.remaining_frames > 0
                || self.mana_potion.remaining_frames > 0
                || self.stamina_potion.remaining_frames > 0;
            self.clear_potion_states();
            return had;
        }
        let mut changed = false;
        let (hp_heal, hp_end) = self.life_potion.tick_frame();
        if hp_heal > 0 && self.life < self.life_max {
            self.life = (self.life + hp_heal).min(self.life_max);
            changed = true;
        } else if hp_end {
            changed = true;
        }
        let (mp_heal, mp_end) = self.mana_potion.tick_frame();
        if mp_heal > 0 && self.mana < self.mana_max {
            self.mana = (self.mana + mp_heal).min(self.mana_max);
            changed = true;
        } else if mp_end {
            changed = true;
        }
        let (sp_heal, sp_end) = self.stamina_potion.tick_frame();
        if sp_heal > 0 && self.stamina < self.stamina_max {
            self.stamina = (self.stamina + sp_heal).min(self.stamina_max);
            changed = true;
        } else if sp_end {
            changed = true;
        }
        changed
    }

    pub fn potion_count(&self, detail: u8, level: i32) -> i32 {
        self.bag
            .iter()
            .filter(|i| i.genre == ITEM_GENRE_MEDICINE && i.detail == detail as u16 && i.level == level)
            .map(|i| i.count as i32)
            .sum()
    }

    pub fn bag_genre_count(&self, genre: u8) -> i32 {
        self.bag
            .iter()
            .filter(|i| i.genre == genre)
            .map(|i| i.count as i32)
            .sum()
    }

    pub fn consume_bag_genre(&mut self, genre: u8) -> bool {
        let Some((idx, _)) = self
            .bag
            .iter()
            .enumerate()
            .filter(|(_, i)| i.genre == genre && i.count > 0)
            .min_by_key(|(_, i)| i.count)
        else {
            return false;
        };
        if self.bag[idx].count <= 1 {
            self.bag.remove(idx);
        } else {
            self.bag[idx].count -= 1;
        }
        true
    }

    pub fn bag_gdp_count(&self, genre: u8, detail: u16, particular: u16) -> i32 {
        self.bag
            .iter()
            .filter(|i| i.genre == genre && i.detail == detail && i.particular == particular)
            .map(|i| i.count as i32)
            .sum()
    }

    pub fn has_duplicate_quick_gdp(
        &self,
        exclude_slot_idx: usize,
        genre: u8,
        detail: u16,
        particular: u16,
    ) -> bool {
        self.quick_potions.iter().enumerate().any(|(idx, slot)| {
            idx != exclude_slot_idx
                && slot.is_some_and(|q| {
                    q.genre == genre && q.detail == detail && q.particular == particular
                })
        })
    }

    pub fn quick_potion_count(&self, slot_idx: usize) -> i32 {
        self.quick_potions
            .get(slot_idx)
            .and_then(|o| *o)
            .map(|q| match q.genre {
                ITEM_GENRE_MEDICINE => self.potion_count(q.detail as u8, q.level),
                ITEM_GENRE_TOWNPORTAL => self.bag_genre_count(ITEM_GENRE_TOWNPORTAL),
                ITEM_GENRE_MAGIC => self.bag_gdp_count(ITEM_GENRE_MAGIC, q.detail, q.particular),
                _ => 0,
            })
            .unwrap_or(0)
    }

    pub fn add_potion<'a>(
        &mut self,
        catalog: &'a ItemCatalog,
        detail: u8,
        level: i32,
        qty: u16,
        next_uid: &mut impl FnMut() -> u32,
    ) -> Result<&'a PotionTemplate, &'static str> {
        let tpl = catalog.potion(detail, level).ok_or("no_potion")?;
        if qty == 0 {
            return Err("bad_qty");
        }
        let max_stack: u16 = 1; // `potion.txt` has `是否叠放 = 0` (`bStack = 0`).
        let existing_space: usize = self
            .bag
            .iter()
            .filter(|i| i.genre == ITEM_GENRE_MEDICINE && i.detail == detail as u16 && i.level == level && i.is_stackable())
            .map(|i| i.max_stack().saturating_sub(i.count) as usize)
            .sum();
        grid_ensure_all_placed(&mut self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        let free_slots = grid_free_cells(&self.bag, BAG_TABS, BAG_GRID_W, BAG_GRID_H);
        if existing_space + free_slots * (max_stack as usize) < qty as usize {
            return Err("bag_full");
        }

        let mut rem = qty;
        for it in &mut self.bag {
            if rem == 0 {
                break;
            }
            if it.genre == ITEM_GENRE_MEDICINE
                && it.detail == detail as u16
                && it.level == level
                && it.is_stackable()
                && it.count < it.max_stack()
            {
                let add = (it.max_stack() - it.count).min(rem);
                it.count += add;
                rem -= add;
            }
        }
        while rem > 0 {
            let chunk = rem.min(max_stack);
            if let Some(stack) = catalog.make_potion(next_uid(), detail, level, chunk) {
                if self.add_to_bag(stack).is_err() {
                    return Err("bag_full");
                }
            }
            rem -= chunk;
        }
        if detail <= 2 {
            let slot_idx = detail as usize;
            if (self.quick_potions[slot_idx].is_none() || self.quick_potion_count(slot_idx) == 0)
                && !self.has_duplicate_quick_gdp(slot_idx, ITEM_GENRE_MEDICINE, detail as u16, 0)
            {
                self.quick_potions[slot_idx] = Some(QuickPotionRef {
                    genre: ITEM_GENRE_MEDICINE,
                    detail: detail as u16,
                    particular: 0,
                    level,
                });
            }
        }
        Ok(tpl)
    }

    pub fn consume_potion(&mut self, detail: u8, level: i32) -> bool {
        let Some((idx, _)) = self
            .bag
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                i.genre == ITEM_GENRE_MEDICINE
                    && i.detail == detail as u16
                    && i.level == level
                    && i.count > 0
            })
            .min_by_key(|(_, i)| i.count)
        else {
            return false;
        };
        self.bag[idx].count -= 1;
        if self.bag[idx].count == 0 {
            self.bag.remove(idx);
        }
        true
    }

    pub fn apply_potion_template(&mut self, tpl: &PotionTemplate) -> Result<(), &'static str> {
        if self.is_dead() {
            return Err("player_dead");
        }
        for eff in &tpl.effects {
            match eff.attr_id {
                153 => self.life_potion.apply(eff.rate, eff.frames),
                154 => self.mana_potion.apply(eff.rate, eff.frames),
                95 => self.stamina_potion.apply(eff.rate, eff.frames),
                109 => {}
                _ => {}
            }
        }
        if self.move_state == MoveState::Sit {
            self.move_state = MoveState::Stand;
        }
        Ok(())
    }

    pub fn inv_lines(&self) -> String {
        let mut out = String::new();
        for (slot, item_opt) in self.equipped.iter().enumerate() {
            if let Some(item) = item_opt {
                let act = self.equip_active_count(slot);
                out.push_str(&format!("eq {slot} {}\n", item.protocol_fields(act)));
            }
        }
        for (idx, item) in self.bag.iter().enumerate() {
            out.push_str(&format!("bag {idx} {}\n", item.protocol_fields(0)));
        }
        out.push_str(&self.skill_bonus_line());
        out.push_str("inv_end\n");
        out
    }

    /// Skill levels of the worn equipment, for the skill popup of the client:
    /// `skill_bonus <all> <Kim> <Mộc> <Thủy> <Hỏa> <Thổ> [<skill>:<levels>]...`
    pub fn skill_bonus_line(&self) -> String {
        let eb = self.compute_equip_bonuses();
        let [metal, wood, water, fire, earth] = eb.series_skill;
        let mut out = format!("skill_bonus {} {metal} {wood} {water} {fire} {earth}", eb.all_skill);
        for (id, levels) in &eb.specific_skills {
            out.push_str(&format!(" {id}:{levels}"));
        }
        out.push('\n');
        out
    }

    /// Runs every `GAME_UPDATE_TIME = 10` ticks (10/18s = 0.556s):
    /// Matches original `KNpc::DoRun()` where stamina loss is commented out (`PLAYER_STAMINA_LOSS` unused),
    /// so running does not drain stamina. Walking/running recover +1, standing/sitting recover +2.
    /// When sitting (`do_sit` in `KNpc::ProcessState`), recovers 0.3% max HP & MP (min 1) per tick.
    pub fn tick_update(&mut self) {
        if self.is_dead() {
            self.move_state = MoveState::Stand;
            return;
        }
        match self.move_state {
            MoveState::Run | MoveState::Walk => {
                self.stamina = (self.stamina + 1).min(self.stamina_max);
            }
            MoveState::Stand => {
                self.stamina = (self.stamina + 2).min(self.stamina_max);
            }
            MoveState::Sit => {
                self.stamina = (self.stamina + 2).min(self.stamina_max);
                if self.life > 0 && self.life < self.life_max {
                    let add = (self.life_max * 3 / 1000).max(1);
                    self.life = (self.life + add).min(self.life_max);
                }
                if self.mana < self.mana_max {
                    let add = (self.mana_max * 3 / 1000).max(1);
                    self.mana = (self.mana + add).min(self.mana_max);
                }
            }
        }
    }

    /// Runs every `GAME_UPDATE_TIME = 10` ticks (10/18s = 0.556s), matching `KNpc::ProcessState` (`0x0809f6f0`):
    /// - No base +1 HP/MP regen and no 54-frame combat gate in the original binary.
    /// - Only applies equipment `hp_regen` / `mp_regen` and equipment `sp_regen` (`sp_regen / 4` while running).
    /// - Never revives a dead player.
    pub fn tick_regen(&mut self, _in_combat: bool) -> bool {
        if self.is_dead() {
            return false;
        }
        let eb = self.compute_equip_bonuses();
        let mut changed = false;
        if eb.hp_regen != 0 && self.life > 0 {
            let next = (self.life + eb.hp_regen).clamp(0, self.life_max);
            if next != self.life {
                self.life = next;
                changed = true;
            }
        }
        if eb.mp_regen != 0 {
            let next = (self.mana + eb.mp_regen).clamp(0, self.mana_max);
            if next != self.mana {
                self.mana = next;
                changed = true;
            }
        }
        if eb.sp_regen > 0 && self.stamina < self.stamina_max {
            let gain = if self.move_state == MoveState::Run {
                eb.sp_regen / 4
            } else {
                eb.sp_regen
            };
            if gain > 0 {
                self.stamina = (self.stamina + gain).min(self.stamina_max);
                changed = true;
            }
        }
        changed
    }

    /// Exact match to `jx_linux_y::_CalcPlayerExpByLevel` (`0x080bf2b0`).
    pub fn calc_player_exp_by_level(raw_exp: i32, player_level: i32, target_level: i32) -> i32 {
        if raw_exp <= 0 {
            return 0;
        }
        if player_level >= 100 && target_level < 90 {
            return 1;
        }
        let d = player_level - target_level;
        let gained = if d <= -70 {
            raw_exp
        } else if d <= -55 {
            ((raw_exp as i64) * (-19 * d as i64 - 1030) / 300) as i32
        } else {
            let abs_d = d.abs();
            if abs_d <= 5 {
                raw_exp
            } else if abs_d <= 15 {
                ((raw_exp as i64) * (25 - abs_d as i64) / 20) as i32
            } else {
                raw_exp / 2
            }
        };
        gained.max(1)
    }

    pub fn add_combat_exp(&mut self, raw_exp: i32, target_level: i32, tables: &PlayerTables) -> (i32, i32) {
        if raw_exp <= 0 {
            return (0, 0);
        }
        let gained = Self::calc_player_exp_by_level(raw_exp, self.level, target_level);
        let levels = self.add_exp(gained, tables);
        (gained, levels)
    }

    /// Mirrors `KPlayer::AddSelfExp` (`0x080c9840`):
    /// - Grants no combat EXP when `fight_state == 0` or dead.
    /// - Applies `_CalcPlayerExpByLevel` FIRST, then `exp_mult` and `exp_bonus_pct`.
    pub fn add_combat_exp_boosted(
        &mut self,
        raw_exp: i32,
        target_level: i32,
        exp_mult: i32,
        exp_pct: i32,
        tables: &PlayerTables,
    ) -> (i32, i32) {
        if raw_exp <= 0 || self.fight_state == 0 || self.is_dead() {
            return (0, 0);
        }
        let by_lv = Self::calc_player_exp_by_level(raw_exp, self.level, target_level);
        let gained = ((by_lv.saturating_mul(exp_mult) as i64 * (100 + exp_pct) as i64) / 100)
            .max(1) as i32;
        let levels = self.add_exp(gained, tables);
        (gained, levels)
    }

    /// Mirrors `KPlayer::DirectAddExp` (`0x080c95e0`) + `KPlayer::LevelUp` (`0x080c8f30`):
    /// - Uses `i64` intermediates to avoid overflow on large grants.
    /// - Levels up at most ONCE per call and resets `exp` to `0` (overflow is dropped).
    /// - Clamps negative EXP debt at `-next_exp`; at `MAX_LEVEL`, positive EXP cannot push `exp > 0`.
    pub fn add_exp(&mut self, amount: i32, tables: &PlayerTables) -> i32 {
        if amount == 0 {
            return 0;
        }
        if amount > 0 && self.level >= MAX_LEVEL && self.exp >= 0 {
            return 0;
        }
        let next = self.next_exp.max(1) as i64;
        let max_exp = if self.level >= MAX_LEVEL { 0 } else { next };
        let new_exp = (self.exp as i64)
            .saturating_add(amount as i64)
            .clamp(-next, max_exp);
        if self.level < MAX_LEVEL && new_exp >= next {
            self.exp = 0;
            self.shift_level(1, tables);
            return 1;
        }
        self.exp = new_exp as i32;
        0
    }

    /// The level and what comes with it: points, maximums and the EXP of the next level.
    /// A gain fills life, mana and stamina.
    fn shift_level(&mut self, delta: i32, tables: &PlayerTables) {
        let growth = &tables.series[(self.series as usize).min(4)];
        let stamina = if self.sex == 1 { growth.stamina_female_per_level } else { growth.stamina_male_per_level };
        self.level += delta;
        self.attr_points = self.attr_points.saturating_add(ATTR_POINTS_PER_LEVEL * delta).max(0);
        self.skill_points = self.skill_points.saturating_add(delta).max(0);
        self.life_max = (self.life_max + growth.life_per_level * delta).max(1);
        self.stamina_max = (self.stamina_max + stamina * delta).max(1);
        self.mana_max = (self.mana_max + growth.mana_per_level * delta).max(1);
        if delta > 0 {
            self.life = self.life_max;
            self.mana = self.mana_max;
            self.stamina = self.stamina_max;
        } else {
            self.life = self.life.min(self.life_max);
            self.mana = self.mana.min(self.mana_max);
            self.stamina = self.stamina.min(self.stamina_max);
        }
        self.next_exp = tables.next_exp(self.level);
    }

    /// Moves the character to `level` (kept in `1..=MAX_LEVEL`) with no EXP in it. Returns false
    /// when it is there already.
    ///
    /// Going down takes back the points of the lost levels, so all skills go to level 0 and, when
    /// the free attribute points are too few, the attributes go back to their base. Skills do not
    /// tell if they were paid with points, so they give back at most what the new level is worth.
    pub fn set_level(&mut self, level: i32, tables: &PlayerTables) -> bool {
        let delta = level.clamp(1, MAX_LEVEL) - self.level;
        if delta == 0 {
            return false;
        }
        if delta < 0 {
            let free = self.skill_points;
            let refund = self.reset_skill_levels(tables);
            if self.attr_points < ATTR_POINTS_PER_LEVEL * -delta {
                self.reset_stats(tables);
            }
            self.shift_level(delta, tables);
            let most = free.saturating_add(self.level - 1);
            self.skill_points = free.saturating_add(refund).saturating_add(delta).clamp(0, most);
        } else {
            self.shift_level(delta, tables);
        }
        self.exp = 0;
        true
    }

    /// `KSkillList::ClearSkillLevel` (`0x080fdbc0`, called by `LuaRollBackSkills` `0x0812bff0`):
    /// resets learned skill levels to `0` EXCEPT `IsWeaponSkill()` (`vptr[0x14]`, `0x08107ee0`)
    /// and `IsExpSkill()` (`vptr[0x9]`, `0x08107eb0`, e.g. 9x proficiency skills).
    /// Preserves learned entries and 9x `exp`, purges buff/aura/passive state of reset skills,
    /// recalculates derived bonuses, and returns the sum of refunded levels.
    pub fn reset_skill_levels(&mut self, tables: &PlayerTables) -> i32 {
        let mut sum: i32 = 0;
        let mut reset_ids: Vec<u16> = Vec::new();
        for s in &mut self.skills {
            let skip = Self::is_basic_attack(s.id)
                || tables
                    .skill_def(s.id)
                    .is_some_and(|d| d.weapon_skill || d.is_exp_skill);
            if skip {
                continue;
            }
            if s.level > 0 {
                sum = sum.saturating_add(s.level);
                s.level = 0;
            }
            reset_ids.push(s.id);
        }
        if !reset_ids.is_empty() {
            self.skill_states.retain(|st| !reset_ids.contains(&st.skill_id));
            self.aura_bonuses.retain(|(id, _)| !reset_ids.contains(id));
            self.passive_bonuses.retain(|(id, _, _)| !reset_ids.contains(id));
            self.recalc_equip_bonuses(tables);
        }
        sum
    }

    /// `DoClearPropCore`: the attributes go back to their base and give their points back.
    pub fn reset_stats(&mut self, tables: &PlayerTables) {
        let bonus = self.tasks.get(&TASK_BONUS_STATS).copied().unwrap_or(0).to_le_bytes();
        let base = BASE_STATS[(self.series as usize).min(4)];
        let now = [
            (StatKind::Strength, self.strength),
            (StatKind::Dexterity, self.dexterity),
            (StatKind::Vitality, self.vitality),
            (StatKind::Energy, self.energy),
        ];
        for (i, (kind, value)) in now.into_iter().enumerate() {
            self.adjust_stat_delta(kind, (base[i] + i32::from(bonus[i]) - value).min(0), tables);
        }
    }

    pub fn repute(&self) -> i32 {
        self.tasks.get(&TASK_REPUTE).copied().unwrap_or(0)
    }

    /// `LuaModifyRepute`
    pub fn add_repute(&mut self, amount: i32) {
        self.tasks.insert(TASK_REPUTE, self.repute().saturating_add(amount));
    }

    pub fn add_stat(&mut self, kind: StatKind, amount: i32, tables: &PlayerTables) -> Result<(), &'static str> {
        if amount <= 0 || amount > self.attr_points {
            return Err("no_points");
        }
        let growth = &tables.series[(self.series as usize).min(4)];
        match kind {
            StatKind::Strength => self.strength += amount,
            StatKind::Dexterity => self.dexterity += amount,
            StatKind::Vitality => {
                self.vitality += amount;
                self.life_max += growth.life_per_vitality * amount;
                self.stamina_max += growth.stamina_per_vitality * amount;
            }
            StatKind::Energy => {
                self.energy += amount;
                self.mana_max += growth.mana_per_energy * amount;
            }
        }
        self.attr_points -= amount;
        self.recalc_equip_bonuses(tables);
        Ok(())
    }

    /// Lua `AddStrg`/`AddDex`/`AddVit`/`AddEng` signed stat adjustment (`KPlayer::AddBaseStrength`
    /// `0x080c3ae0` & siblings):
    /// - Rejects `delta > self.attr_points` without partial spend (`0x080c3afc`).
    /// - Negative `delta` refunds exact `actual` back into `attr_points` (used by `DoClearPropCore`).
    /// - Recalculates equipment activation & derived stats (`KPlayer::UpdataCurData` `0x080c3610`).
    pub fn adjust_stat_delta(&mut self, kind: StatKind, delta: i32, tables: &PlayerTables) -> i32 {
        if delta == 0 {
            return 0;
        }
        let actual = if delta > 0 {
            if delta > self.attr_points {
                return 0;
            }
            delta
        } else {
            let cur = match kind {
                StatKind::Strength => self.strength,
                StatKind::Dexterity => self.dexterity,
                StatKind::Vitality => self.vitality,
                StatKind::Energy => self.energy,
            };
            // Never drop a base stat below 1.
            delta.max(-(cur - 1).max(0))
        };
        if actual == 0 {
            return 0;
        }
        let growth = &tables.series[(self.series as usize).min(4)];
        match kind {
            StatKind::Strength => self.strength += actual,
            StatKind::Dexterity => self.dexterity += actual,
            StatKind::Vitality => {
                self.vitality += actual;
                let base_life =
                    (self.life_max - self.equip_hp_bonus + growth.life_per_vitality * actual).max(1);
                let base_sp =
                    (self.stamina_max - self.equip_sp_bonus + growth.stamina_per_vitality * actual)
                        .max(1);
                self.life_max = (base_life + self.equip_hp_bonus).max(1);
                self.stamina_max = (base_sp + self.equip_sp_bonus).max(1);
            }
            StatKind::Energy => {
                self.energy += actual;
                let base_mp =
                    (self.mana_max - self.equip_mp_bonus + growth.mana_per_energy * actual).max(1);
                self.mana_max = (base_mp + self.equip_mp_bonus).max(1);
            }
        }
        self.attr_points = (self.attr_points - actual).max(0);
        self.recalc_equip_bonuses(tables);
        actual
    }

    pub fn add_skill(&mut self, skill_id: u16, tables: &PlayerTables) -> Result<i32, &'static str> {
        if Self::is_basic_attack(skill_id) {
            return Err("cannot_upgrade_basic");
        }
        if tables.skill_def(skill_id).is_some_and(|d| d.is_exp_skill) {
            return Err("is_exp_skill");
        }
        let Some(entry) = self.skills.iter_mut().find(|s| s.id == skill_id) else {
            return Err("not_learned");
        };
        if self.skill_points < 1 {
            return Err("no_skill_point");
        }
        let (req_level, max_level) = tables.skill_limits(skill_id);
        let next_lv = entry.level + 1;
        if next_lv > max_level {
            return Err("max_level");
        }
        if self.level < req_level || next_lv > self.level - req_level + 1 {
            return Err("req_level");
        }
        self.skill_points -= 1;
        entry.level = next_lv;
        Ok(entry.level)
    }

    /// Gain practice EXP for `IsExpSkill == 1` skills (9x offensive skills).
    /// Returns `Some((new_level, leveled_up))` if EXP changed.
    pub fn add_skill_exp(
        &mut self,
        skill_id: u16,
        amount: i64,
        tables: &PlayerTables,
    ) -> Option<(i32, bool)> {
        self.add_skill_exp_inner::<()>(skill_id, amount, tables, None)
    }

    /// Gain practice EXP using `skill_skillexp_v` from the skill's Lua script when available.
    pub fn add_skill_exp_with_root<S: ScriptSource + ?Sized>(
        &mut self,
        skill_id: u16,
        amount: i64,
        tables: &PlayerTables,
        root: &S,
    ) -> Option<(i32, bool)> {
        self.add_skill_exp_inner(skill_id, amount, tables, Some(root))
    }

    fn add_skill_exp_inner<S: ScriptSource + ?Sized>(
        &mut self,
        skill_id: u16,
        amount: i64,
        tables: &PlayerTables,
        root: Option<&S>,
    ) -> Option<(i32, bool)> {
        let sdef = tables.skill_def(skill_id)?;
        if amount <= 0 || !sdef.is_exp_skill {
            return None;
        }
        let (_, max_level) = tables.skill_limits(skill_id);
        let cap = max_level.clamp(1, 20);
        let entry = self.skills.iter_mut().find(|s| s.id == skill_id)?;
        if entry.level <= 0 || entry.level >= cap {
            return None;
        }
        entry.exp = entry.exp.saturating_add(amount);
        let mut leveled = false;
        while entry.level < cap {
            let need = match root {
                Some(r) => sdef.skill_exp_to_next_at_level(r, entry.level),
                None => skill_exp_to_next(entry.level),
            };
            if need <= 0 || entry.exp < need {
                break;
            }
            entry.exp -= need;
            entry.level += 1;
            leveled = true;
        }
        if entry.level >= cap {
            entry.exp = 0;
        }
        Some((entry.level, leveled))
    }

    /// Authentic JX1 per-attack/cast cycle duration in 18 FPS frames:
    /// - `KNpc::DoOrdinSkill` (`0x0809c160`) dispatches `SkillStyle == 1` to `CastMeleeSkill`
    ///   (`0x0809bfa0`) without waiting `m_AttackFrame`. For `MisslesForm == 12` (`KNpc::DoManyAttack`
    ///   `0x0809bb10` / `OnManyAttack` `0x0809c680`), each step waits `max(GetMissleGenerateTime(step), 1)`
    ///   ticks and returns to `DoStand` + `SetProcessAI` immediately after `ChildSkillNum` steps
    ///   (e.g. `325` Truy Phong Quyết = 4 ticks, `322` Phá Thiên Trảm = 5 ticks, `323` Truy Tinh = 5×3 = 15 ticks).
    /// - Ordinary skills (`KNpc::DoOrdinSkill`) and `DoBlurAttack` (`0x0809bed0`):
    ///   `(base_frame * 100) / max(speed + 100, 1)`.
    pub fn action_frames(&self, tables: &PlayerTables, skill_id: u16) -> i32 {
        self.action_frames_with_curse(tables, skill_id, 0)
    }

    /// Like `action_frames`, folding active `castspeed_v` curses (`KNpcAttribModify::CastSpeedV`
    /// `0x080ae680` / `KNpc::DoMagic` `0x08096e80`, e.g. Côn Lôn 175 Khi Hàn Ngạo Tuyết) into
    /// inner/magic skill cast speed.
    pub fn action_frames_with_curse(
        &self,
        tables: &PlayerTables,
        skill_id: u16,
        curse_cast_speed_v: i32,
    ) -> i32 {
        if !Self::is_basic_attack(skill_id) {
            if let Some(d) = tables.skill_def(skill_id) {
                if d.skill_style == 1 && d.missles_form == 12 {
                    return d.many_attack_total_frames() as i32;
                }
            }
        }
        let is_phys = Self::is_basic_attack(skill_id)
            || tables.skill_def(skill_id).map(|d| d.is_physical).unwrap_or(true);
        let eb = self.compute_equip_bonuses();
        if is_phys {
            action_total_frames(tables.attack_frame, eb.attack_speed)
        } else {
            action_total_frames(tables.cast_frame, eb.cast_speed + curse_cast_speed_v)
        }
    }

    /// Authentic JX1 per-attack/cast cycle duration in milliseconds (`nTotalFrame * 1000 / 18`).
    pub fn attack_interval_ms(&self, tables: &PlayerTables, skill_id: u16) -> u128 {
        self.attack_interval_ms_with_curse(tables, skill_id, 0)
    }

    /// Like `attack_interval_ms`, folding active `castspeed_v` curses (`KNpc::DoMagic` `0x08096e80`).
    pub fn attack_interval_ms_with_curse(
        &self,
        tables: &PlayerTables,
        skill_id: u16,
        curse_cast_speed_v: i32,
    ) -> u128 {
        (self.action_frames_with_curse(tables, skill_id, curse_cast_speed_v) as u128 * 1000) / 18
    }

    /// Authentic JX1 per-skill cooldown in 18 FPS frames (`KSkill::GetDelayPerCast` `0x08107e90`).
    /// Returns `m_nMinTimePerCastOnHorse` when mounted, else `m_nMinTimePerCast`.
    /// Delay `0` (or negative) returns `0` — no artificial minimum cooldown.
    pub fn skill_delay_frames(&self, tables: &PlayerTables, skill_id: u16) -> i32 {
        if Self::is_basic_attack(skill_id) {
            return 0;
        }
        let Some(def) = tables.skill_def(skill_id) else {
            return 0;
        };
        let raw = if self.horse {
            def.time_per_cast_on_horse
        } else {
            def.time_per_cast
        };
        raw.max(0)
    }

    pub fn stat_line(&self, tables: &PlayerTables) -> String {
        self.stat_line_with_curse(tables, 0)
    }

    pub fn stat_line_with_curse(&self, tables: &PlayerTables, curse_walk_speed_p: i32) -> String {
        let eb = self.compute_equip_bonuses();
        let (rphy, rcold, rlight, rfire, rpois) = self.resistances(tables);
        let eff_str = self.strength + eb.str_b;
        let eff_dex = self.dexterity + eb.dex_b;
        let eff_vit = self.vitality + eb.vit_b;
        let eff_eng = self.energy + eb.eng_b;
        let run = if self.move_state == MoveState::Run && (self.fight_state == 0 || self.stamina > 0) { 1 } else { 0 };
        let sit = if self.move_state == MoveState::Sit { 1 } else { 0 };
        let faction = if self.faction.is_empty() {
            "none".to_string()
        } else {
            self.faction.replace(' ', "_")
        };
        let qpot = |opt: Option<QuickPotionRef>| -> String {
            match opt {
                Some(q) if q.genre == ITEM_GENRE_MEDICINE && q.particular == 0 => {
                    format!("{}:{}", q.detail, q.level)
                }
                Some(q) if q.genre == ITEM_GENRE_TOWNPORTAL && q.particular == 0 => {
                    format!("{}:{}:{}", q.genre, q.detail, q.level)
                }
                Some(q) => format!("{}:{}:{}:{}", q.genre, q.detail, q.particular, q.level),
                None => "none".to_string(),
            }
        };
        let sstates = if self.skill_states.is_empty() {
            "none".to_string()
        } else {
            self.skill_states
                .iter()
                .filter(|s| s.remaining_frames > 0)
                .map(|s| format!("{}:{}:{}", s.skill_id, s.level, s.remaining_frames))
                .collect::<Vec<_>>()
                .join(",")
        };
        let sstates = if sstates.is_empty() { "none".to_string() } else { sstates };
        let slots: String = self
            .quick_potions
            .iter()
            .enumerate()
            .map(|(i, q)| format!(" pot{n}={} qpot{n}={}", self.quick_potion_count(i), qpot(*q), n = i + 1))
            .collect();
        format!(
            "stat series={} level={} exp={} next={} hp={} hpmax={} mp={} mpmax={} sp={} spmax={} str={} dex={} vit={} eng={} attr={} spoint={} ws={} rs={} af={} cf={} as={} cs={} dmg={} dmgmax={} ar={} def={} rphy={} rcold={} rlight={} rfire={} rpois={} run={} sit={} fight={} pk={} pkv={} sex={} faction={} cash={} camp={} curcamp={} horse={}{} hpot={} mpot={} portals={} lucky={} repute={} wrank={} sstates={}\n",
            self.series,
            self.level,
            self.exp,
            self.next_exp,
            self.life,
            self.life_max,
            self.mana,
            self.mana_max,
            self.stamina,
            self.stamina_max,
            eff_str,
            eff_dex,
            eff_vit,
            eff_eng,
            self.attr_points,
            self.skill_points,
            {
                let aura_speed_pct: i32 = self.state_bonuses().map(|ab| ab.speed_pct).sum();
                let base_ws = (self.walk_speed - self.equip_ws_bonus).max(1);
                let eff_pct = (100 + eb.speed_pct + aura_speed_pct + curse_walk_speed_p).clamp(10, 300);
                (base_ws * eff_pct / 100).max(1)
            },
            {
                let aura_speed_pct: i32 = self.state_bonuses().map(|ab| ab.speed_pct).sum();
                let base_rs = (self.run_speed - self.equip_speed_bonus).max(1);
                let eff_pct = (100 + eb.speed_pct + aura_speed_pct + curse_walk_speed_p).clamp(10, 300);
                (base_rs * eff_pct / 100).max(1)
            },
            tables.attack_frame,
            tables.cast_frame,
            eb.attack_speed,
            eb.cast_speed,
            self.display_damage_min(),
            self.display_damage_max(),
            self.attack_rating(),
            self.defense(),
            rphy,
            rcold,
            rlight,
            rfire,
            rpois,
            run,
            sit,
            self.fight_state,
            self.pk_mode,
            self.pk_value,
            self.sex,
            faction,
            self.cash,
            self.camp,
            self.cur_camp,
            if self.horse { 1 } else { 0 },
            slots,
            self.life_potion.remaining_frames.max(0),
            self.mana_potion.remaining_frames.max(0),
            self.bag_genre_count(ITEM_GENRE_TOWNPORTAL),
            self.lucky(),
            self.repute(),
            self.world_stat,
            sstates,
        )
    }

    pub fn skill_lines(&self, tables: &PlayerTables) -> String {
        let mut out = String::new();
        for sk in &self.skills {
            let (req, max) = tables.skill_limits(sk.id);
            out.push_str(&format!("skill {} {} {} {}\n", sk.id, sk.level, max, req));
        }
        out
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn sample_skill(id: u16) -> SkillDef {
        SkillDef {
            id,
            req_level: 1,
            max_level: 20,
            attack_radius: 100,
            eqt_limit: -2,
            horse_limit: 0,
            skill_style: 0,
            missles_form: 0,
            child_skill_id: 0,
            has_missile: false,
            child_skill_level: 0,
            child_skill_num: 1,
            missle_dmg_range: 1,
            missle_collid_range: 1,
            missle_dmg_interval: 0,
            missle_is_range_dmg: false,
            missle_col_vanish: true,
            missle_col_follow_target: false,
            missle_auto_explode: false,
            missle_move_kind: 1,
            missle_speed: 16,
            missle_life_time: 60,
            missle_height: 0,
            missle_z_speed: 0,
            missle_z_acc: 0,
            missle_relative_pos_type: 0,
            msls_generate: 0,
            msls_generate_data: 0,
            wait_time: 0,
            client_send: false,
            max_times: 0,
            param1: 0,
            param2: 0,
            is_physical: true,
            is_aura: false,
            is_exp_skill: false,
            is_use_ar: true,
            skill_cost_type: 0,
            cost_value: 10,
            target_enemy: true,
            target_ally: false,
            target_other: false,
            target_self: false,
            target_only: false,
            target_no_npc: false,
            series: 0,
            do_hurt: 100,
            lvl_set_script: String::new(),
            lvl_settings: Vec::new(),
            ..Default::default()
        }
    }

    #[test]
    fn faction_table_resolves_aliases_camps_and_skills_from_memory() {
        let factions = FactionTable {
            factions: vec![FactionDef {
                id: 2,
                aliases: vec!["OrderA".into(), "order_a".into()],
                series: 1,
                camp: 3,
                skills: vec![101, 102],
            }],
            default_skills: vec![210],
        };
        assert_eq!(factions.faction_id("ordera"), 2);
        assert_eq!(factions.faction_id_u8("ORDER_A"), Some(2));
        assert_eq!(factions.faction_camp("OrderA"), 3);
        assert_eq!(factions.sect_skills("OrderA"), &[101, 102]);
        assert_eq!(factions.faction_id("unknown"), -1);
        assert_eq!(factions.sect_skills("unknown"), &[210]);
    }

    #[test]
    fn skill_checks_and_trap_detection_are_data_driven() {
        let mut s = sample_skill(500);
        s.eqt_limit = 3;
        assert_eq!(s.check_weapon(3), Ok(()));
        assert_eq!(s.check_weapon(1), Err(3));

        s.horse_limit = 1;
        assert_eq!(s.check_horse(false), Ok(()));
        assert_eq!(s.check_horse(true), Err(HorseCheckError::CannotUseMounted));
        s.horse_limit = 2;
        assert_eq!(s.check_horse(false), Err(HorseCheckError::RequiresMount));
        assert_eq!(s.check_horse(true), Ok(()));

        s.target_only = true;
        assert_eq!(s.check_target(SkillTarget::Coord), Err(TargetCheckError::TargetOnly));

        assert!(!s.is_trap());
        s.has_missile = true;
        s.missles_form = 7;
        s.missle_move_kind = 0;
        s.missle_speed = 0;
        s.missle_col_vanish = true;
        s.missle_auto_explode = false;
        s.missle_life_time = 540;
        assert!(s.is_trap());
    }

    #[test]
    fn in_memory_script_source_evaluates_skill_lua() {
        let mut scripts = HashMap::new();
        scripts.insert(
            "skills/custom.lua".to_string(),
            r#"
function GetSkillLevelData(setting, data, level)
    if setting == "firedamage_v" then
        return tostring(level * 10) .. ",0," .. tostring(level * 15)
    end
    return "0,0,0"
end
"#
            .to_string(),
        );
        let mut s = sample_skill(900);
        s.lvl_set_script = r"\skills\custom.lua".into();
        s.lvl_settings = vec![("firedamage_v".into(), "1".into())];
        let attrs = eval_skill_script_attribs(&scripts, &s.lvl_set_script, &s.lvl_settings, 5);
        assert_eq!(attrs.get("firedamage_v"), Some(&(50, 0, 75)));
    }

    #[test]
    fn eval_energy_includes_equipment_bonus_eng_b() {
        let tables = PlayerTables::default();
        let mut stats = CharacterStats::new_for_series(3, 0, &tables);
        stats.energy = 40;
        let mut ring = ItemInstance::default();
        ring.uid = 1;
        ring.genre = 0;
        ring.detail = 3; // ring
        ring.durability = 100;
        ring.max_durability = 100;
        ring.magic = vec![jx_item::MagicLine {
            attr_id: 100, // energy_v -> eb.eng_b
            val: 25,
            param3: 0,
        }];
        stats.equipped[6] = Some(ring);
        assert_eq!(stats.eval_energy(), 65);
    }

    #[test]
    fn skill_exp_award_uses_v1_target_or_self_id() {
        let mut scripts = HashMap::new();
        scripts.insert(
            "skills/exp.lua".to_string(),
            r#"
function GetSkillLevelData(setting, data, level)
    if setting == "addskillexp1" then
        if data == "child" then
            return "318,2,0"
        elseif data == "self" then
            return "0,3,0"
        elseif data == "zero_gain" then
            return "322,0,0"
        end
    end
    return "0,0,0"
end
"#
            .to_string(),
        );
        let mut child = sample_skill(317);
        child.lvl_set_script = r"\skills\exp.lua".into();
        child.lvl_settings = vec![("addskillexp1".into(), "child".into())];
        assert_eq!(child.skill_exp_award_at_level(&scripts, 1), (318, 2));
        assert_eq!(child.skill_exp_gain_at_level(&scripts, 1), 2);

        let mut self_skill = sample_skill(357);
        self_skill.lvl_set_script = r"\skills\exp.lua".into();
        self_skill.lvl_settings = vec![("addskillexp1".into(), "self".into())];
        assert_eq!(self_skill.skill_exp_award_at_level(&scripts, 1), (357, 3));

        let mut zero_gain = sample_skill(326);
        zero_gain.lvl_set_script = r"\skills\exp.lua".into();
        zero_gain.lvl_settings = vec![("addskillexp1".into(), "zero_gain".into())];
        assert_eq!(zero_gain.skill_exp_award_at_level(&scripts, 1), (322, 1));

        let plain = sample_skill(359);
        assert_eq!(plain.skill_exp_award_at_level(&scripts, 1), (359, 1));
    }

    #[test]
    fn addphysicsdamage_p_adds_linearly_after_synergy_and_applies_when_unarmed() {
        let mut scripts = HashMap::new();
        scripts.insert(
            "skills/phys.lua".to_string(),
            r#"
function GetSkillLevelData(setting, data, level)
    if data == "main" and setting == "physicsenhance_p" then
        return "200,0,0"
    elseif data == "syn" and setting == "addskilldamage1" then
        return "901,0,50"
    elseif data == "pas" and setting == "addphysicsdamage_p" then
        return "100,0,6"
    end
    return "0,0,0"
end
"#
            .to_string(),
        );
        let mut tables = PlayerTables::default();
        let mut s_main = sample_skill(901);
        s_main.is_physical = true;
        s_main.lvl_set_script = r"\skills\phys.lua".into();
        s_main.lvl_settings = vec![("physicsenhance_p".into(), "main".into())];
        tables.skills.insert(901, s_main.clone());

        let mut s_syn = sample_skill(902);
        s_syn.skill_style = 0;
        s_syn.lvl_set_script = r"\skills\phys.lua".into();
        s_syn.lvl_settings = vec![("addskilldamage1".into(), "syn".into())];
        tables.skills.insert(902, s_syn);

        let mut s_pas = sample_skill(903);
        s_pas.skill_style = 3;
        s_pas.lvl_set_script = r"\skills\phys.lua".into();
        s_pas.lvl_settings = vec![("addphysicsdamage_p".into(), "pas".into())];
        tables.skills.insert(903, s_pas);

        let mut stats = CharacterStats::new_for_series(0, 0, &tables);
        stats.strength = 100; // Str / 5 = 20
        stats.skills = vec![
            PlayerSkill { id: 901, level: 1, exp: 0 },
            PlayerSkill { id: 902, level: 1, exp: 0 },
            PlayerSkill { id: 903, level: 1, exp: 0 },
        ];

        // 1. Unarmed with active buff addphysicsdamage_p (+150%, param3=6):
        //    base = 20 (Str/5), NOT 0; damage_min stays unscaled base 20.
        //    outer = 20 * (100+200)/100 = 60; synergy +50% -> 90;
        //    GetWeaponEnhance = passive(100) + buff(150) = 250 -> +20*250/100 = +50 -> 140.
        stats.set_aura_bonus(
            273,
            AuraStateBonus {
                add_physics_dmg_p: 150,
                add_physics_dmg_weapon: 6,
                ..Default::default()
            },
        );
        assert_eq!(stats.damage_min(), 20);
        assert_eq!(stats.display_damage_min(), 20 + 20 * 150 / 100);
        let ev_unarmed = stats.eval_skill_hit(&scripts, &tables, Some(&s_main), 901, stats.damage_min(), 1, 0);
        assert_eq!(ev_unarmed.phys_dmg, 140);

        // 2. Armed weapon (min=max=80, attr 121 +20, attr 126 +100%):
        //    base = 20 + 80 + 20 = 120 (NOT multiplied by attr 126 or buff!)
        //    outer = 120 * 300/100 = 360; synergy +50% -> 540;
        //    GetWeaponEnhance = passive(100) + attr126(100) + buff(150) = 350 -> +120*350/100 = +420 -> 960.
        let mut weapon = ItemInstance::default();
        weapon.uid = 10;
        weapon.detail = 0;
        weapon.particular = 2;
        weapon.min_dmg = 80;
        weapon.max_dmg = 80;
        weapon.durability = 100;
        weapon.max_durability = 100;
        weapon.gold_id = 1;
        weapon.gold_set_id = 1;
        weapon.gold_set_total = 1;
        weapon.magic = vec![
            jx_item::MagicLine { attr_id: 121, val: 20, param3: 0 },
            jx_item::MagicLine { attr_id: 126, val: 100, param3: 6 },
        ];
        stats.equipped[2] = Some(weapon);
        assert_eq!(stats.damage_min(), 120);
        assert_eq!(stats.damage_max(), 120);
        let ev_armed = stats.eval_skill_hit(&scripts, &tables, Some(&s_main), 901, stats.damage_min(), 1, 0);
        assert_eq!(ev_armed.phys_dmg, 960);

        // 3. Weapon attr 40 (weapondamageenhance_p = +50%) scales weapon base (80 -> 120),
        //    NOT Str/5 or attr 121: base = 20 + 120 + 20 = 160.
        stats.equipped[2].as_mut().unwrap().magic.push(jx_item::MagicLine {
            attr_id: 40,
            val: 50,
            param3: 0,
        });
        assert_eq!(stats.damage_min(), 160);
    }

}
