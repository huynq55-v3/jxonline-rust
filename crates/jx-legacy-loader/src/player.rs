//! Legacy JX `.txt`/`.ini` loaders for `jx-player` (`BaseValue.ini`, `level_exp.txt`,
//! `level_add.txt`, `level_lead_exp.txt`, `Missles.txt`, `Skills.txt`, `PKRate.ini`,
//! `PKPunish.txt`) and the canonical SHXT 10-sect faction table.

use std::collections::HashMap;

use jx_data::{DataRoot, IniFile, TabFile};
use jx_player::pk_config::{PkConfig, Punish, MAX_PK_VALUE};
use jx_player::{
    FactionDef, FactionTable, PlayerTables, SeriesGrowth, SkillDef, MAX_LEAD_LEVEL,
};

/// Canonical SHXT 10-sect faction table (IDs, aliases, elements, camps, and F5 skill lists).
pub fn shxt_faction_table() -> FactionTable {
    let mk = |id: u8, aliases: &[&str], series: u8, camp: i32, skills: &[u16]| FactionDef {
        id,
        aliases: aliases.iter().map(|s| (*s).to_string()).collect(),
        series,
        camp,
        skills: skills.to_vec(),
    };
    FactionTable {
        factions: vec![
            mk(0, &["少林派", "shaolin", "thieulam"], 0, 1, &[
                14, 10, 8, 4, 6, 15, 16, 20, 271, 11, 19, 273, 21, 318, 319, 321, 210,
            ]),
            mk(1, &["天王帮", "tianwang", "thienvuong"], 0, 3, &[
                34, 30, 29, 26, 23, 24, 33, 37, 35, 31, 40, 42, 32, 36, 41, 324, 322, 323, 325, 210,
            ]),
            mk(2, &["唐门", "tangmen", "duongmon"], 1, 3, &[
                45, 43, 347, 303, 50,
                47, 54, 343, 345, 349,
                249, 341, 58, 48, 351,
                339, 342, 302, 210,
            ]),
            mk(3, &["五毒教", "wudu", "ngudoc"], 1, 2, &[
                63, 65, 62, 60, 67, 70, 66, 68, 384, 64, 69, 356, 73, 72, 71, 75, 74, 353, 355, 390, 210,
            ]),
            mk(4, &["峨嵋派", "emei", "ngami"], 2, 1, &[
                85, 80, 77, 79, 93, 385, 82, 89, 86, 92, 88, 252, 91, 282, 328, 380, 332, 210,
            ]),
            mk(5, &["翠烟门", "cuiyan", "thuyyen"], 2, 3, &[
                99, 102, 95, 97, 269, 105, 113, 100, 109, 108, 114, 111, 336, 337, 210,
            ]),
            mk(6, &["丐帮", "gaibang", "caibang"], 3, 1, &[
                122, 119, 116, 115, 129, 274, 124, 277, 128, 125, 130, 360, 357, 359, 210,
            ]),
            mk(7, &["天忍教", "tianren", "thiennhan"], 3, 2, &[
                135, 145, 132, 131, 136, 137, 141, 138, 140, 364, 143, 142, 150, 148, 361, 362, 391, 210,
            ]),
            mk(8, &["武当派", "wudang", "vodang"], 4, 1, &[
                153, 155, 152, 151, 159, 164, 158, 160, 157, 165, 166, 267, 365, 368, 210,
            ]),
            mk(9, &["昆仑派", "kunlun", "conlon"], 4, 3, &[
                169, 179, 167, 168, 392, 171, 174, 178, 172, 393, 173, 175, 181, 176, 90, 275, 182, 630, 372, 375, 394, 210,
            ]),
        ],
        default_skills: vec![210],
    }
}

pub fn load_pk_config(root: &DataRoot) -> PkConfig {
    let ini = IniFile::parse(&root.read_text(r"\settings\npc\PKRate.ini").unwrap_or_default());
    let mut punish = [Punish::default(); MAX_PK_VALUE as usize + 1];
    match root.read_text(r"\settings\npc\player\PKPunish.txt") {
        Ok(txt) => {
            let tab = TabFile::parse(&txt);
            for (i, p) in punish.iter_mut().enumerate() {
                let col = |name| tab.get_int(i + 2, name, 0).clamp(0, 1000);
                *p = Punish {
                    exp: col("升级经验"),
                    money: col("携带金钱"),
                    item: col("道具物品"),
                    equip: col("身上装备"),
                    max_exp_loss: tab.get_int(i + 2, "死亡掉落经验上限", 0).max(0),
                };
            }
        }
        Err(err) => eprintln!("PKPunish.txt: {err}"),
    }
    PkConfig {
        rate: ini.get_int("PK", "rate", 20).max(0),
        faction_add: ini.get_int("PK", "FactionPKFaction", 1),
        killer_add: ini.get_int("PK", "KillerPKFaction", 1),
        enmity_add: ini.get_int("PK", "EnmityPK", 2),
        be_killed_add: ini.get_int("PK", "BeKilled", -1),
        butcher_pk_exercise: ini.get_int("PK", "ButcherPKExercise", 1),
        not_sub_pk_exp_pct: ini.get_int("PK", "NotSubPKExpPercent", -50),
        not_enmity_exp_pct: ini.get_int("PK", "NotEnmityExpPercent", -50),
        not_fight_exp_pct: ini.get_int("PK", "NotFightExpPercent", -80),
        punish,
    }
}

pub fn load_player_tables(root: &DataRoot) -> PlayerTables {
        let (walk_speed, run_speed, attack_frame, cast_frame, hurt_frame) =
            match root.read_text(r"\settings\npc\player\BaseValue.ini") {
                Ok(txt) => {
                    let ini = IniFile::parse(&txt);
                    (
                        ini.get_int("Common", "WalkSpeed", 5).max(1),
                        ini.get_int("Common", "RunSpeed", 10).max(1),
                        ini.get_int("Common", "AttackFrame", 18).max(1),
                        ini.get_int("Common", "CastFrame", 18).max(1),
                        ini.get_int("Common", "HurtFrame", 12).max(1),
                    )
                }
                Err(_) => (5, 10, 18, 18, 12),
            };

        let mut level_exp = Vec::new();
        if let Ok(txt) = root.read_text(r"\settings\npc\player\level_exp.txt") {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let need = tab.get_int(row, "升级需要经验", 0);
                if need > 0 {
                    level_exp.push(need);
                }
            }
        }
        if level_exp.is_empty() {
            level_exp.push(100);
        }

        let mut series: [SeriesGrowth; 5] = std::array::from_fn(|_| SeriesGrowth::default());
        let mut lead_exp_share = [25; 5];
        if let Ok(txt) = root.read_text(r"\settings\npc\player\level_add.txt") {
            let tab = TabFile::parse(&txt);
            for (idx, row) in (2..=tab.height()).take(5).enumerate() {
                lead_exp_share[idx] = tab.get_int(row, "LeadExpShare", 25);
                let fallback_stamina_per_level = tab.get_int(row, "StaminaPerLevel", 9);
                series[idx] = SeriesGrowth {
                    life_per_level: tab.get_int(row, "LifePerLevel", 3),
                    stamina_male_per_level: tab.get_int(
                        row,
                        "StaminaMalePerLevel",
                        fallback_stamina_per_level,
                    ),
                    stamina_female_per_level: tab.get_int(
                        row,
                        "StaminaFemalePerLevel",
                        tab.get_int(row, "StaminaPerLevel", 8),
                    ),
                    mana_per_level: tab.get_int(row, "ManaPerLevel", 2),
                    life_per_vitality: tab.get_int(row, "LifePerVitality", 5),
                    stamina_per_vitality: tab.get_int(row, "StaminaPerVitality", 0),
                    mana_per_energy: tab.get_int(row, "ManaPerEnergy", 3),
                    fire_res: tab.get_int(row, "fireres", 0),
                    cold_res: tab.get_int(row, "coldres", 0),
                    poison_res: tab.get_int(row, "poisonres", 0),
                    light_res: tab.get_int(row, "lightingres", 0),
                    physics_res: tab.get_int(row, "physicres", 0),
                };
            }
        }

        // KTeamLeadExp::Init: column 2 = EXP, column 3 = member count. Thresholds exceed i32.
        let mut lead_levels = Vec::new();
        if let Ok(txt) = root.read_text(r"\settings\npc\player\level_lead_exp.txt") {
            let tab = TabFile::parse(&txt);
            for row in (2..=tab.height()).take(MAX_LEAD_LEVEL as usize) {
                let exp = tab
                    .get(row, "经验")
                    .and_then(|v| v.trim().parse::<i64>().ok())
                    .unwrap_or(0);
                lead_levels.push((exp, tab.get_int(row, "组队人数", 1)));
            }
        }

        let mut skills = HashMap::new();
        let mut skill_by_name = HashMap::new();
        let mut missle_meta: HashMap<i32, (i32, i32, u32, bool, bool, bool, bool, i32, i32, i32, i32, i32, i32, i32)> =
            HashMap::new();
        if let Ok(txt) = root.read_text(r"\settings\Missles.txt") {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let mid = tab.get_int(row, "MissleId", 0);
                if mid <= 0 {
                    continue;
                }
                let dmg_range = tab.get_int(row, "DmgRange", 1).max(0);
                let collid_range = tab.get_int(row, "CollidRange", 1).max(1);
                let dmg_interval = tab.get_int(row, "DmgInterval", 0).max(0) as u32;
                let is_range_dmg = tab.get_int(row, "IsRangeDmg", 0) != 0;
                let col_vanish = tab.get_int(row, "ColVanish", 1) != 0;
                let col_follow_target = tab.get_int(row, "ColFollowTarget", 0) != 0;
                let auto_explode = tab.get_int(row, "AutoExplode", 0) != 0;
                let move_kind = tab.get_int(row, "MoveKind", 0);
                let speed = tab.get_int(row, "Speed", 0).max(0);
                let life_time = tab.get_int(row, "LifeTime", 0).max(0);
                let height = tab.get_int(row, "MissleHeight", 0);
                let z_speed = tab.get_int(row, "Zspeed", 0);
                let z_acc = tab.get_int(row, "Zacc", 0);
                let relative_pos_type = tab.get_int(row, "RelativePosType", 0);
                missle_meta.insert(
                    mid,
                    (
                        dmg_range,
                        collid_range,
                        dmg_interval,
                        is_range_dmg,
                        col_vanish,
                        col_follow_target,
                        auto_explode,
                        move_kind,
                        speed,
                        life_time,
                        height,
                        z_speed,
                        z_acc,
                        relative_pos_type,
                    ),
                );
            }
        }
        if let Ok(txt) = root.read_text(r"\settings\Skills.txt") {
            let tab = TabFile::parse(&txt);
            for row in 2..=tab.height() {
                let id = tab.get_int(row, "SkillId", 0);
                if id <= 0 || id > u16::MAX as i32 {
                    continue;
                }
                let sid = id as u16;
                let req_level = tab.get_int(row, "ReqLevel", 0).max(0);
                let raw_max = tab.get_int(row, "MaxLevel", 0);
                let max_level = if raw_max <= 0 { 20 } else { raw_max };
                let attack_radius = tab.get_int(row, "AttackRadius", 75).max(50);
                let eqt_limit = tab.get_int(row, "EqtLimit", -2);
                let horse_limit = tab.get_int(row, "HorseLimit", 0);
                let skill_style = tab.get_int(row, "SkillStyle", 0);
                let missles_form = tab.get_int(row, "MisslesForm", 0);
                let child_skill_id = tab.get_int(row, "ChildSkillId", 0);
                let child_skill_level = tab.get_int(row, "ChildSkillLevel", 0);
                let child_skill_num = tab.get_int(row, "ChildSkillNum", 1);
                let msls_generate = tab.get_int(row, "MslsGenerate", 0);
                let msls_generate_data = tab.get_int(row, "MslsGenerateData", 0).max(0);
                let wait_time = tab.get_int(row, "WaitTime", 0).max(0);
                let client_send = tab.get_int(row, "ClientSend", 0) != 0;
                let max_times = tab.get_int(row, "MaxTimes", 0).max(0);
                let stop_when_move = tab.get_int(row, "StopWhenMove", 0);
                let by_missle = tab.get_int(row, "ByMissle", 0) != 0;
                let event_skill_level = tab.get_int(row, "EventSkillLevel", 0);
                let start_event = tab.get_int(row, "StartEvent", 0) != 0;
                let start_skill_id = tab.get_int(row, "StartSkillId", 0).max(0) as u16;
                let fly_event = tab.get_int(row, "FlyEvent", 0) != 0;
                let fly_skill_id = tab.get_int(row, "FlySkillId", 0).max(0) as u16;
                let fly_event_time = tab.get_int(row, "FlyEventTime", 0).max(0);
                let collide_event = tab.get_int(row, "CollideEvent", 0) != 0;
                let collide_skill_id = tab.get_int(row, "CollidSkillId", 0).max(0) as u16;
                let vanished_event = tab.get_int(row, "VanishedEvent", 0) != 0;
                let vanished_skill_id = tab.get_int(row, "VanishedSkillId", 0).max(0) as u16;
                let param1 = tab.get_int(row, "Param1", 0);
                let param2 = tab.get_int(row, "Param2", 0);
                let (
                    missle_dmg_range,
                    missle_collid_range,
                    missle_dmg_interval,
                    missle_is_range_dmg,
                    missle_col_vanish,
                    missle_col_follow_target,
                    missle_auto_explode,
                    missle_move_kind,
                    missle_speed,
                    missle_life_time,
                    missle_height,
                    missle_z_speed,
                    missle_z_acc,
                    missle_relative_pos_type,
                ) = if skill_style == 1 {
                    // `KNpc::CastMeleeSkill` (`0x0809bfa0`): for `SkillStyle == 1`, `ChildSkillId`
                    // references a child skill in `Skills.txt`; missile data is resolved in pass 2.
                    (1, 1, 0, false, true, false, false, 0, 0, 0, 0, 0, 0, 0)
                } else {
                    missle_meta
                        .get(&child_skill_id)
                        .copied()
                        .unwrap_or((1, 1, 0, false, true, false, false, 0, 0, 0, 0, 0, 0, 0))
                };
                let is_physical = tab.get_int(row, "IsPhysical", 0) != 0;
                let is_melee = tab.get_int(row, "IsMelee", 0) != 0;
                let is_use_ar = tab.get_int(row, "IsUseAR", 0) != 0;
                let time_per_cast = tab.get_int(row, "TimePerCast", 0);
                // `TimePerCastOnHorse` is absent in SHXT 2006 `skills.txt`; fall back to
                // `TimePerCast` so mounting never silently zeroes out a skill's cooldown.
                let time_per_cast_on_horse = match tab.get(row, "TimePerCastOnHorse").map(str::trim) {
                    Some(s) if !s.is_empty() => s.parse::<i32>().unwrap_or(time_per_cast),
                    _ => time_per_cast,
                };
                let state_special_id = tab.get_int(row, "StateSpecialId", 0).max(0) as u16;
                let is_aura = tab.get_int(row, "IsAura", 0) != 0;
                let is_exp_skill = tab.get_int(row, "IsExpSkill", 0) != 0;
                let weapon_skill = tab.get_int(row, "WeaponSkill", 0) != 0;
                let peace_can_use = tab.get_int(row, "PeaceCanUse", 0) != 0;
                let skill_cost_type = tab.get_int(row, "SkillCostType", 0).clamp(0, u8::MAX as i32) as u8;
                let cost_value = tab.get_int(row, "CostValue", 0);
                let series = tab.get_int(row, "Series", -1);
                let do_hurt = tab.get_int(row, "DoHurt", 100).clamp(0, 100);
                let target_self = tab.get_int(row, "TargetSelf", 0) != 0;
                let target_ally = tab.get_int(row, "TargetAlly", 0) != 0;
                let target_enemy = tab.get_int(row, "TargetEnemy", 1) != 0;
                let target_other = tab.get_int(row, "TargetOther", 0) != 0;
                let target_only = tab.get_int(row, "TargetOnly", 0) != 0;
                let target_no_npc = tab.get_int(row, "TargetNoNpc", 0) != 0;
                let lvl_set_script = tab.get(row, "LvlSetScript").unwrap_or("").trim().to_string();
                let level_up_script = tab.get(row, "LevelUpScript").unwrap_or("").trim().to_string();
                let mut lvl_settings = Vec::new();
                for idx in 1..=20 {
                    let s_col = format!("LvlSetting{idx}");
                    let d_col = format!("LvlData{idx}");
                    let setting = tab.get(row, &s_col).unwrap_or("").trim().to_string();
                    if !setting.is_empty() {
                        let data = tab.get(row, &d_col).unwrap_or("").trim().to_string();
                        lvl_settings.push((setting, data));
                    }
                }
                let name = tab.get(row, "SkillName").unwrap_or("").trim().to_string();
                if !name.is_empty() {
                    skill_by_name.insert(name, sid);
                }
                skills.insert(
                    sid,
                    SkillDef {
                        id: sid,
                        req_level,
                        max_level,
                        attack_radius,
                        eqt_limit,
                        horse_limit,
                        skill_style,
                        missles_form,
                        child_skill_id,
                        has_missile: skill_style == 0
                            && tab.get_int(row, "BaseSkill", 1) != 0
                            && missle_meta.contains_key(&child_skill_id),
                        child_skill_level,
                        child_skill_num,
                        missle_dmg_range,
                        missle_collid_range,
                        missle_dmg_interval,
                        missle_is_range_dmg,
                        missle_col_vanish,
                        missle_col_follow_target,
                        missle_auto_explode,
                        missle_move_kind,
                        missle_relative_pos_type,
                        missle_speed,
                        missle_life_time,
                        missle_height,
                        missle_z_speed,
                        missle_z_acc,
                        msls_generate,
                        msls_generate_data,
                        wait_time,
                        client_send,
                        max_times,
                        stop_when_move,
                        by_missle,
                        event_skill_level,
                        start_event,
                        start_skill_id,
                        fly_event,
                        fly_skill_id,
                        fly_event_time,
                        collide_event,
                        collide_skill_id,
                        vanished_event,
                        vanished_skill_id,
                        param1,
                        param2,
                        is_physical,
                        is_melee,
                        is_use_ar,
                        time_per_cast,
                        time_per_cast_on_horse,
                        state_special_id,
                        is_aura,
                        is_exp_skill,
                        weapon_skill,
                        peace_can_use,
                        do_hurt,
                        skill_cost_type,
                        cost_value,
                        target_self,
                        target_ally,
                        target_enemy,
                        target_other,
                        target_only,
                        target_no_npc,
                        series,
                        lvl_set_script,
                        level_up_script,
                        lvl_settings,
                    },
                );
            }
        }

        // Pass 2: for `SkillStyle == 1` melee skills, populate missile preview metadata from
        // the referenced child skill in `Skills.txt` while keeping `child_skill_id` as the child
        // skill ID (`has_missile` remains `false` so melee skills use `CastMeleeSkill` dispatch).
        let melee_updates: Vec<(u16, SkillDef)> = skills
            .iter()
            .filter_map(|(&sid, s)| {
                if s.skill_style != 1 || s.child_skill_id <= 0 {
                    return None;
                }
                let child = skills.get(&(s.child_skill_id as u16))?;
                if child.skill_style != 0 {
                    return None;
                }
                Some((sid, child.clone()))
            })
            .collect();
        for (sid, child) in melee_updates {
            if let Some(parent) = skills.get_mut(&sid) {
                parent.missle_dmg_range = child.missle_dmg_range;
                parent.missle_collid_range = child.missle_collid_range;
                parent.missle_dmg_interval = child.missle_dmg_interval;
                parent.missle_is_range_dmg = child.missle_is_range_dmg;
                parent.missle_col_vanish = child.missle_col_vanish;
                parent.missle_col_follow_target = child.missle_col_follow_target;
                parent.missle_auto_explode = child.missle_auto_explode;
                parent.missle_move_kind = child.missle_move_kind;
                parent.missle_relative_pos_type = child.missle_relative_pos_type;
                parent.missle_speed = child.missle_speed;
                parent.missle_life_time = child.missle_life_time;
                parent.missle_height = child.missle_height;
                parent.missle_z_speed = child.missle_z_speed;
                parent.missle_z_acc = child.missle_z_acc;
            }
        }

        PlayerTables {
            walk_speed,
            run_speed,
            attack_frame,
            cast_frame,
            hurt_frame,
            level_exp,
            series,
            skills,
            skill_by_name,
            lead_levels,
            lead_exp_share,
            pk: load_pk_config(root),
            factions: std::sync::Arc::new(shxt_faction_table()),
            skill_range_cache: std::sync::Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }

    /// Party members (leader excluded) a leader of `level` can lead (KTeamLeadExp::GetMemNumFromLevel).

#[cfg(test)]
mod tests {
    use super::*;
    use jx_item::*;
    use jx_player::*;
    use jx_item::ITEM_GENRE_EQUIP;
    use std::path::Path;

    fn load_tables() -> Option<PlayerTables> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        DataRoot::open(path).ok().map(|r| load_player_tables(&r))
    }

    #[test]
    fn emei_skill_list_stops_at_shxt_90_vuwa() {
        let expected = [
            85, 80, 77, 79, 93, 385, 82, 89, 86, 92, 88, 252, 91, 282, 328, 380, 332, 210,
        ];
        for faction in ["峨嵋派", "emei", "ngami"] {
            assert_eq!(shxt_faction_table().sect_skills(faction), expected, "{faction}");
        }
    }

    #[test]
    fn tianren_skill_list_stops_at_shxt_90_u33b() {
        let expected = [
            135, 145, 132, 131, 136, 137, 141, 138, 140, 364, 143, 142, 150, 148,
            361, 362, 391, 210,
        ];
        for faction in ["天忍教", "tianren", "thiennhan"] {
            assert_eq!(shxt_faction_table().sect_skills(faction), expected, "{faction}");
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn leadership_table_matches_level_lead_exp() {
        let Some(tables) = load_tables() else { return };
        assert_eq!(tables.lead_member_count(1), 3);
        assert_eq!(tables.lead_member_count(5), 3);
        assert_eq!(tables.lead_member_count(6), 4);
        assert_eq!(tables.lead_member_count(12), 5);
        assert_eq!(tables.lead_member_count(19), 6);
        assert_eq!(tables.lead_member_count(27), 7);
        assert_eq!(tables.lead_member_count(100), 7);
        // Out of range falls back to 1 (KTeamLeadExp::GetMemNumFromLevel).
        assert_eq!(tables.lead_member_count(0), 1);
        assert_eq!(tables.lead_threshold(1), 100);
        assert_eq!(tables.lead_threshold(100), 4_139_977_600);
        assert_eq!(tables.lead_exp_share, [25; 5]);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn add_lead_exp_levels_up_like_kplayer_add_lead_exp() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        assert_eq!((stats.lead_level, stats.lead_exp), (1, 0));
        assert!(stats.add_lead_exp(99, &tables));
        assert_eq!((stats.lead_level, stats.lead_exp), (1, 99));
        assert!(stats.add_lead_exp(1, &tables));
        assert_eq!(stats.lead_level, 2);
        // One big gain skips several levels: 18_000 is the level-6 threshold.
        stats.add_lead_exp(18_000 - 100, &tables);
        assert_eq!((stats.lead_level, stats.lead_exp), (7, 18_000));
        stats.add_lead_exp(10_000_000_000, &tables);
        assert_eq!(stats.lead_level, 100);
        // Max level: no more gain.
        let before = stats.lead_exp;
        assert!(!stats.add_lead_exp(5, &tables));
        assert_eq!(stats.lead_exp, before);
        // Dead role gains nothing.
        let mut dead = CharacterStats::new_wood(&tables);
        dead.life = 0;
        assert!(!dead.add_lead_exp(500, &tables));
        assert_eq!((dead.lead_level, dead.lead_exp), (1, 0));
        assert!(!dead.add_lead_exp(0, &tables));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wood_starter_stats_match_original_tables() {
        let Some(tables) = load_tables() else { return };
        assert_eq!(tables.walk_speed, 5);
        assert_eq!(tables.run_speed, 10);
        assert_eq!(tables.next_exp(1), 100);
        assert_eq!(tables.series[1].life_per_level, 3);
        assert_eq!(tables.series[1].life_per_vitality, 5);
        assert_eq!(tables.series[1].mana_per_energy, 3);
        assert_eq!(tables.series[1].light_res, 25);
        assert_eq!(tables.series[1].physics_res, -15);

        let stats = CharacterStats::new_wood(&tables);
        assert_eq!(stats.series, 1);
        assert_eq!(stats.level, 1);
        assert_eq!(stats.strength, 20);
        assert_eq!(stats.dexterity, 35);
        assert_eq!(stats.vitality, 20);
        assert_eq!(stats.energy, 25);
        assert_eq!(stats.life_max, 41);
        assert_eq!(stats.mana_max, 38);
        assert_eq!(stats.stamina_max, 100);
        assert_eq!(stats.damage_min(), 4);
        assert_eq!(stats.damage_max(), 4);
        assert_eq!(stats.attack_rating(), 112);
        assert_eq!(stats.defense(), 8);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn level_up_and_stat_allocation_follow_wood_formulas() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        assert_eq!(stats.skills.iter().map(|s| s.id).collect::<Vec<_>>(), vec![53, 1, 2]);
        stats.life = 10;
        stats.mana = 5;
        stats.stamina = 20;

        let gained = stats.add_exp(150, &tables);
        assert_eq!(gained, 1);
        assert_eq!(stats.level, 2);
        assert_eq!(stats.exp, 0, "KPlayer::LevelUp resets m_nExp to 0 and drops overflow");
        assert_eq!(stats.next_exp, 500);
        assert_eq!(stats.attr_points, 5);
        assert_eq!(stats.skill_points, 1);
        assert_eq!(stats.life_max, 44);
        assert_eq!(stats.mana_max, 40);
        assert_eq!(stats.stamina_max, 109);
        assert_eq!(stats.life, 44);
        assert_eq!(stats.mana, 40);
        assert_eq!(stats.stamina, 109);

        stats.add_stat(StatKind::Vitality, 2, &tables).unwrap();
        assert_eq!(stats.vitality, 22);
        assert_eq!(stats.life_max, 54);
        assert_eq!(stats.stamina_max, 109);
        stats.add_stat(StatKind::Energy, 2, &tables).unwrap();
        assert_eq!(stats.energy, 27);
        assert_eq!(stats.mana_max, 46);
        assert_eq!(stats.attr_points, 1);

        // Cannot upgrade basic attacks or unlearned faction skills
        assert_eq!(stats.add_skill(53, &tables), Err("cannot_upgrade_basic"));
        assert_eq!(stats.add_skill(45, &tables), Err("not_learned"));

        // At Lv 10 after Lua AddMagic(45), player can upgrade 45 from 0 -> 1,
        // and a second point at Lv 10 fails with req_level (needs Lv 11 for skill Lv 2).
        stats.level = 10;
        stats.skill_points = 2;
        stats.learn_magic(45, 0);
        assert_eq!(stats.add_skill(45, &tables), Ok(1));
        assert_eq!(stats.skill_points, 1);
        assert_eq!(stats.add_skill(45, &tables), Err("req_level"));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn set_level_up_gives_what_the_levels_give() {
        let Some(tables) = load_tables() else { return };
        let mut by_exp = CharacterStats::new_wood(&tables);
        while by_exp.level < MAX_LEVEL {
            by_exp.exp = 0;
            by_exp.add_exp(by_exp.next_exp, &tables);
        }
        let mut stats = CharacterStats::new_wood(&tables);
        stats.exp = 40;
        assert!(stats.set_level(MAX_LEVEL + 10, &tables));
        assert_eq!((stats.level, stats.exp, stats.next_exp), (200, 0, by_exp.next_exp));
        assert_eq!((stats.attr_points, stats.skill_points), (199 * 5, 199));
        assert_eq!((stats.life_max, stats.mana_max, stats.stamina_max), (by_exp.life_max, by_exp.mana_max, by_exp.stamina_max));
        assert_eq!((stats.life, stats.mana), (stats.life_max, stats.mana_max));

        stats.exp = 7;
        assert!(!stats.set_level(210, &tables), "there is no level above 200");
        assert_eq!((stats.level, stats.exp), (200, 7));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn set_level_down_and_up_again_leaves_no_extra_points() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        let fresh = (stats.life_max, stats.mana_max, stats.stamina_max);
        stats.set_level(100, &tables);
        let full = (stats.life_max, stats.mana_max, stats.stamina_max);
        stats.add_stat(StatKind::Vitality, 300, &tables).unwrap();
        stats.add_stat(StatKind::Energy, 190, &tables).unwrap();
        stats.learn_magic(63, 40);
        stats.skill_points -= 40;

        assert!(stats.set_level(60, &tables));
        assert_eq!((stats.attr_points, stats.skill_points), (59 * 5, 59));
        assert_eq!((stats.vitality, stats.energy), (20, 25));
        assert_eq!((stats.have_magic(63), stats.have_magic(53)), (0, 1));
        assert!(stats.life <= stats.life_max && stats.mana <= stats.mana_max);

        assert!(stats.set_level(100, &tables));
        assert_eq!((stats.attr_points, stats.skill_points), (99 * 5, 99));
        assert_eq!((stats.life_max, stats.mana_max, stats.stamina_max), full);
        assert!(stats.set_level(-5, &tables));
        assert_eq!((stats.level, stats.attr_points, stats.skill_points), (1, 0, 0));
        assert_eq!((stats.life_max, stats.mana_max, stats.stamina_max), fresh);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn set_level_down_keeps_spent_attributes_when_free_points_are_enough() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.set_level(100, &tables);
        stats.add_stat(StatKind::Strength, 50, &tables).unwrap();
        stats.set_level(90, &tables);
        assert_eq!((stats.strength, stats.attr_points), (70, 89 * 5 - 50));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn set_level_down_keeps_bonus_stats_and_limits_the_points_of_free_skills() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.set_level(100, &tables);
        stats.tasks.insert(TASK_BONUS_STATS, 5);
        stats.strength += 5;
        stats.add_stat(StatKind::Dexterity, 99 * 5, &tables).unwrap();
        stats.skill_points = 0;
        // More skill levels than a level 100 character can pay for.
        for id in [63, 64, 339, 342, 710] {
            stats.learn_magic(id, 60);
        }
        stats.set_level(60, &tables);
        assert_eq!(stats.skill_points, 59);
        assert_eq!((stats.strength, stats.dexterity, stats.attr_points), (25, 35, 59 * 5));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn stamina_drains_on_run_and_forces_walk_at_zero() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);

        // In town / safe zone (fight_state == 0): running never drains stamina, recovers +1.
        stats.fight_state = 0;
        stats.stamina = 98;
        stats.move_state = MoveState::Run;
        stats.tick_update();
        assert_eq!(stats.stamina, 99);
        assert_eq!(stats.move_state, MoveState::Run);
        stats.stamina = 0;
        stats.tick_update();
        assert_eq!(stats.stamina, 1);
        assert_eq!(stats.move_state, MoveState::Run);

        // Outside town / combat zone (fight_state == 1): matches KNpc::DoRun() — running does NOT drain stamina, recovers +1.
        stats.fight_state = 1;
        stats.stamina = 5;
        stats.move_state = MoveState::Run;
        stats.tick_update();
        assert_eq!(stats.stamina, 6);
        assert_eq!(stats.move_state, MoveState::Run);

        stats.move_state = MoveState::Walk;
        stats.tick_update();
        assert_eq!(stats.stamina, 7);

        stats.move_state = MoveState::Stand;
        stats.tick_update();
        assert_eq!(stats.stamina, 9);

        // Meditation (do_sit): recovers HP & MP by max(max*3/1000, 1) and stamina +2
        stats.life = 10;
        stats.mana = 5;
        stats.move_state = MoveState::Sit;
        stats.tick_update();
        assert_eq!(stats.life, 11);
        assert_eq!(stats.mana, 6);
        assert_eq!(stats.stamina, 11);

        stats.life_max = 1000;
        stats.mana_max = 1000;
        stats.life = 500;
        stats.mana = 500;
        stats.tick_update();
        assert_eq!(stats.life, 503);
        assert_eq!(stats.mana, 503);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn equip_and_unequip_applies_and_reverts_stats() {
        use jx_item::MagicLine;

        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        let base_hp = stats.life_max;
        let base_dmg = stats.damage_min();
        let base_def = stats.defense();
        let base_spd = stats.run_speed;

        stats.bag.push(ItemInstance {
            uid: 101,
            name: "铁匕首".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 0,
            particular: 0,
            series: 3, // Hỏa (được Mộc của nhân vật kích 1 dòng ẩn!)
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            icon: "\\spr\\item\\equip\\closeweapon\\obj-sword01.spr".into(),
            obj_idx: 9,
            min_dmg: 4,
            max_dmg: 7,
            defense: 0,
            attack_rating_pct: 0,
            durability: 20,
            max_durability: 20,
            width: 1,
            height: 2,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![MagicLine { attr_id: 85, val: 15, param3: 0 }],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        stats.bag.push(ItemInstance {
            uid: 102,
            name: "草鞋".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 5,
            particular: 0,
            series: 0,
            level: 2,
            req_level: 1,
            req_sex: Some(0),
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 200,
            icon: "\\spr\\item\\equip\\boots\\obj-shoes01.spr".into(),
            obj_idx: 28,
            min_dmg: 0,
            max_dmg: 0,
            defense: 12,
            attack_rating_pct: 0,
            durability: 20,
            max_durability: 20,
            width: 2,
            height: 2,
            grid_x: 1,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![MagicLine { attr_id: 111, val: 15, param3: 0 }], // +15% walk/run speed -> +1..+2
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });

        stats.equip_from_bag(101, &tables).expect("equip weapon");
        assert_eq!(stats.bag.len(), 1);
        assert_eq!(stats.damage_min(), base_dmg + 4);
        assert_eq!(stats.damage_max(), base_dmg + 7);
        assert_eq!(stats.life_max, base_hp + 15);
        assert_eq!(stats.defense(), base_def);

        stats.equip_from_bag(102, &tables).expect("equip boots");
        assert!(stats.bag.is_empty());
        assert_eq!(stats.defense(), base_def + 12);
        assert_eq!(stats.run_speed, base_spd + 1);

        stats.unequip_slot(2, &tables).expect("unequip weapon");
        stats.unequip_slot(9, &tables).expect("unequip boots");
        assert_eq!(stats.bag.len(), 2);
        assert_eq!(stats.damage_min(), base_dmg);
        assert_eq!(stats.life_max, base_hp);
        assert_eq!(stats.run_speed, base_spd);
        assert_eq!(stats.defense(), base_def);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn five_elements_hidden_lines_activate_and_deactivate_accurately() {
        use jx_item::MagicLine;

        let Some(tables) = load_tables() else { return };
        // Player is Wood (series = 1). Wood accrues Fire (3), NOT Earth (4).
        let mut stats = CharacterStats::new_wood(&tables);
        let (_, _, _, base_fire, base_poison) = stats.resistances(&tables);
        let base_hp = stats.life_max;

        // Armor (slot 3) of Metal (0), activated by: player's Earth? No -> active_count = 0 initially;
        // ACTIVATED_BY[3] = [7 (Nhẫn 2), 4 (Đai lưng)], needing Earth (4) to activate Metal (0).
        stats.bag.push(ItemInstance {
            uid: 201,
            name: "测试铁甲".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 2, // armor -> slot 3
            particular: 0,
            series: 0, // Metal
            level: 1,
            req_level: 1,
            req_sex: Some(0),
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            icon: String::new(),
            obj_idx: 22,
            min_dmg: 0,
            max_dmg: 0,
            defense: 40,
            attack_rating_pct: 0,
            durability: 15,
            max_durability: 15,
            width: 2,
            height: 3,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![
                MagicLine { attr_id: 85, val: 20, param3: 0 },  // idx 0: Dòng hiện -> Sinh +20 (always active)
                MagicLine { attr_id: 101, val: 15, param3: 0 }, // idx 1: Dòng ẩn 1 -> Kháng độc +15%
                MagicLine { attr_id: 89, val: 30, param3: 0 },  // idx 2: Dòng hiện -> Nội +30 (always active)
                MagicLine { attr_id: 102, val: 18, param3: 0 }, // idx 3: Dòng ẩn 2 -> Kháng hỏa +18%
            ],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        // Belt (slot 4) of Earth (4) activates Armor's 1st hidden line (Earth -> Metal).
        stats.bag.push(ItemInstance {
            uid: 202,
            name: "测试腰带".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 6, // belt -> slot 4
            particular: 0,
            series: 4, // Earth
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
            price: 50,
            icon: String::new(),
            obj_idx: 22,
            min_dmg: 0,
            max_dmg: 0,
            defense: 5,
            attack_rating_pct: 0,
            durability: 15,
            max_durability: 15,
            width: 2,
            height: 1,
            grid_x: 2,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        // Ring (detail 3 -> fills slot 6 Nhẫn 1 first; second ring goes into slot 7 Nhẫn 2!) of Earth (4).
        stats.bag.push(ItemInstance {
            uid: 203,
            name: "测试绿戒1".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 3,
            particular: 0,
            series: 2,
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
            price: 50,
            icon: String::new(),
            obj_idx: 22,
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: -1,
            max_durability: 0,
            width: 1,
            height: 1,
            grid_x: 4,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        stats.bag.push(ItemInstance {
            uid: 204,
            name: "测试土戒2".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 3,
            particular: 0,
            series: 4, // Earth in slot 7 activates Armor's 2nd hidden line!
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
            price: 50,
            icon: String::new(),
            obj_idx: 22,
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: -1,
            max_durability: 0,
            width: 1,
            height: 1,
            grid_x: 5,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });

        stats.equip_from_bag(201, &tables).unwrap();
        assert_eq!(stats.equip_active_count(3), 0);
        assert_eq!(stats.life_max, base_hp + 20); // visible active
        assert_eq!(stats.resistances(&tables).4, base_poison); // hidden 1 inactive
        assert_eq!(stats.resistances(&tables).3, base_fire);   // hidden 2 inactive

        stats.equip_from_bag(202, &tables).unwrap(); // equips Belt (slot 4, Earth)
        assert_eq!(stats.equip_active_count(3), 1);
        assert_eq!(stats.resistances(&tables).4, base_poison + 15); // hidden 1 unlocked!
        assert_eq!(stats.resistances(&tables).3, base_fire);        // hidden 2 still locked

        stats.equip_from_bag(203, &tables).unwrap(); // Nhẫn 1
        stats.equip_from_bag(204, &tables).unwrap(); // Nhẫn 2 (Earth)
        assert_eq!(stats.equip_active_count(3), 2);
        assert_eq!(stats.resistances(&tables).4, base_poison + 15);
        assert_eq!(stats.resistances(&tables).3, base_fire + 18); // hidden 2 unlocked!

        // Remove Belt -> active drops back to 1 (hidden 2 turns off cleanly)
        stats.unequip_slot(4, &tables).unwrap();
        assert_eq!(stats.equip_active_count(3), 1);
        assert_eq!(stats.resistances(&tables).4, base_poison + 15);
        assert_eq!(stats.resistances(&tables).3, base_fire);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn male_character_cannot_equip_female_only_item() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        assert_eq!(stats.sex, 0); // Male

        stats.bag.push(ItemInstance {
            uid: 301,
            name: "铜项链".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 4, // amulet -> slot 1
            particular: 0,
            series: 0,
            level: 1,
            req_level: 1,
            req_sex: Some(1), // Female only
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 0,
            price: 50,
            icon: String::new(),
            obj_idx: 22,
            min_dmg: 0,
            max_dmg: 0,
            defense: 5,
            attack_rating_pct: 0,
            durability: -1,
            max_durability: 0,
            width: 2,
            height: 1,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        stats.bag.push(ItemInstance {
            uid: 302,
            name: "沙弥服".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 2, // armor -> slot 3
            particular: 0,
            series: 0,
            level: 1,
            req_level: 1,
            req_sex: Some(0), // Male only
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 0,
            price: 50,
            icon: String::new(),
            obj_idx: 22,
            min_dmg: 0,
            max_dmg: 0,
            defense: 10,
            attack_rating_pct: 0,
            durability: 15,
            max_durability: 15,
            width: 2,
            height: 3,
            grid_x: 2,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });

        assert_eq!(stats.equip_from_bag(301, &tables), Err("req_sex"));
        assert!(stats.equipped[1].is_none());
        assert!(stats.bag.iter().any(|i| i.uid == 301));

        assert_eq!(stats.equip_from_bag(302, &tables), Ok("沙弥服".to_string()));
        assert!(stats.equipped[3].is_some());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn equipment_durability_abrades_and_broken_gear_loses_bonuses() {
        use jx_item::MagicLine;

        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        let base_dmg = stats.damage_min();
        let base_hp = stats.life_max;

        stats.bag.push(ItemInstance {
            uid: 401,
            name: "铁匕首".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 0,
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
            quality: 1,
            price: 100,
            icon: String::new(),
            obj_idx: 9,
            min_dmg: 10,
            max_dmg: 15,
            defense: 0,
            attack_rating_pct: 0,
            durability: 1,
            max_durability: 20,
            width: 1,
            height: 2,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![MagicLine { attr_id: 85, val: 50, param3: 0 }],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        stats.equip_from_bag(401, &tables).unwrap();
        assert_eq!(stats.damage_min(), base_dmg + 10);
        assert_eq!(stats.life_max, base_hp + 50);

        // Abrade until weapon durability hits 0 (1/256 per attack)
        let mut broke = false;
        for seed in 0..5000u64 {
            let (changed, notices) = stats.abrade_equipped(AbradeKind::Attack, seed);
            if changed {
                broke = notices.iter().any(|n| n.contains("đã hỏng"));
                break;
            }
        }
        assert!(broke, "expected weapon to abrade to 0 durability");
        assert_eq!(stats.equipped[2].as_ref().unwrap().durability, 0);
        assert!(stats.equipped[2].as_ref().unwrap().is_broken());
        stats.recalc_equip_bonuses(&tables);
        assert_eq!(stats.damage_min(), base_dmg);
        assert_eq!(stats.life_max, base_hp);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn npc_death_punish_matches_original_minhphung_formula() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        // Level <= 10: loses 2% of next_exp, loses 50% cash, drops half of lost cash
        stats.level = 5;
        stats.next_exp = 1000;
        stats.exp = 500;
        stats.cash = 400;
        let (lost_exp, lost_money, dropped_money) = stats.apply_npc_death_punish();
        assert_eq!((lost_exp, lost_money, dropped_money), (20, 200, 100));
        assert_eq!(stats.exp, 480);
        assert_eq!(stats.cash, 200);

        // Level > 10: loses 3% of next_exp (not 4%), clamped at 0 exp (never de-levels)
        stats.level = 15;
        stats.next_exp = 10000;
        stats.exp = 150;
        stats.cash = 3; // lost = 1, dropped = 0
        let (lost_exp, lost_money, dropped_money) = stats.apply_npc_death_punish();
        assert_eq!((lost_exp, lost_money, dropped_money), (150, 1, 0));
        assert_eq!(stats.exp, 0);
        assert_eq!(stats.cash, 2);
    }

    #[test]
    fn npc_death_punish_347_rates_cap_and_party_reduction() {
        let dir = std::env::temp_dir().join(format!("jx-dp-347-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let root = DataRoot::open(&dir).expect("temp root");
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);

        // Level 10: 2% of 100_000 = 2_000
        stats.level = 10;
        stats.next_exp = 100_000;
        stats.exp = 50_000;
        let (lost, _, _) = stats.apply_npc_death_punish_with_team(0);
        assert_eq!(lost, 2_000);

        // Level 11: 3% of 100_000 = 3_000 (not 4%)
        stats.level = 11;
        stats.next_exp = 100_000;
        stats.exp = 50_000;
        let (lost, _, _) = stats.apply_npc_death_punish_with_team(0);
        assert_eq!(lost, 3_000);

        // High level: 3% of 10_000_000 = 300_000 -> capped at 130_000
        stats.level = 90;
        stats.next_exp = 10_000_000;
        stats.exp = 5_000_000;
        let (lost, _, _) = stats.apply_npc_death_punish_with_team(0);
        assert_eq!(lost, 130_000);

        // Party with 2 nearby teammates: 130_000 * (7 - 2) / 7 = 92_857
        stats.exp = 5_000_000;
        let (lost, _, _) = stats.apply_npc_death_punish_with_team(2);
        assert_eq!(lost, 130_000 * 5 / 7);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn potion_hot_and_stacking_merge_match_original_minhphung_formula() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let tables = load_player_tables(&root);
        let catalog = crate::item::load_item_catalog(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        stats.life_max = 10_000;
        stats.mana_max = 10_000;
        stats.life = 100;
        stats.mana = 50;

        let mut next_uid = 1u32;
        stats
            .add_potion(&catalog, 0, 1, 5, &mut || {
                let id = next_uid;
                next_uid += 1;
                id
            })
            .unwrap();
        assert_eq!(stats.quick_potion_count(0), 5);
        assert!(stats.consume_potion(0, 1));
        assert_eq!(stats.quick_potion_count(0), 4);

        let hp1 = catalog.potion(0, 1).unwrap();
        stats.move_state = MoveState::Sit;
        stats.apply_potion_template(hp1).unwrap();
        // Sitting canceled on potion drink (KItemList.cpp:1077-1080)
        assert_eq!(stats.move_state, MoveState::Stand);
        // No instant heal on drink
        assert_eq!(stats.life, 100);

        // Tick 20 frames -> 2 ticks * 10 HP = +20 HP, 80 frames left
        for _ in 0..20 {
            stats.tick_potions();
        }
        assert_eq!(stats.life, 120);
        assert_eq!(stats.life_potion.remaining_frames, 80);

        // Drink 2nd Kim Sáng Tiểu at 80 frames left:
        // nTime = max(80, 100) = 100; nRate = (10*80 + 10*100) / 100 = 18
        stats.apply_potion_template(hp1).unwrap();
        assert_eq!(stats.life_potion.remaining_frames, 100);
        assert_eq!(stats.life_potion.rate, 18);
        for _ in 0..100 {
            stats.tick_potions();
        }
        assert_eq!(stats.life, 120 + 180);
        assert_eq!(stats.life_potion.remaining_frames, 0);

        // Ngũ Hoa Ngọc Lộ Hoàn heals both HP and MP over 100 frames (500 per 10 frames)
        let y5 = catalog.potion(2, 5).unwrap();
        stats.apply_potion_template(y5).unwrap();
        for _ in 0..100 {
            stats.tick_potions();
        }
        assert_eq!(stats.life, 300 + 5000);
        assert_eq!(stats.mana, 50 + 5000);

        // Dead player cannot drink and dying clears active HoT states
        stats.apply_potion_template(y5).unwrap();
        assert!(stats.life_potion.remaining_frames > 0);
        stats.life = 0;
        assert_eq!(stats.apply_potion_template(hp1), Err("player_dead"));
        stats.tick_potions();
        assert_eq!(stats.life_potion.remaining_frames, 0);
        assert_eq!(stats.mana_potion.remaining_frames, 0);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn ranged_weapon_scales_with_dexterity_and_energy_gear_scales_mana() {
        use jx_item::MagicLine;

        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        // Wood starter: str=20 (20/5=4), dex=35 (35/5=7), eng=25, mana_max=38, mana_per_energy=3
        assert_eq!(stats.damage_min(), 20 / 5);
        assert_eq!(stats.mana_max, 38);

        // Equip ranged weapon (detail = 1, phi tiêu) with min=10, max=14 and +10 Nội công (attr 100)
        stats.bag.push(ItemInstance {
            uid: 501,
            name: "飞镖".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 1, // ranged weapon -> slot 2
            particular: 0,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            icon: String::new(),
            obj_idx: 9,
            min_dmg: 10,
            max_dmg: 14,
            defense: 0,
            attack_rating_pct: 0,
            durability: 20,
            max_durability: 20,
            width: 1,
            height: 2,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![MagicLine { attr_id: 100, val: 10, param3: 0 }],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        stats.equip_from_bag(501, &tables).unwrap();

        assert!(stats.has_ranged_weapon());
        // Ranged weapon scales with dex / 5 (= 7), not str / 5 (= 4)
        assert_eq!(stats.damage_min(), 35 / 5 + 10);
        assert_eq!(stats.damage_max(), 35 / 5 + 14);
        // +10 Nội công -> +30 mana_max for Wood (mana_per_energy = 3) and eng=35 in stat_line
        assert_eq!(stats.mana_max, 38 + 30);
        assert!(stats.stat_line(&tables).contains("eng=35 "));

        // Adding 5 dex points increases ranged damage by +1 (5 / 5)
        stats.attr_points = 5;
        stats.add_stat(StatKind::Dexterity, 5, &tables).unwrap();
        assert_eq!(stats.damage_min(), 40 / 5 + 10);
        assert_eq!(stats.damage_max(), 40 / 5 + 14);

        // Unequip reverts to unarmed (str / 5) and base mana_max
        stats.unequip_slot(2, &tables).unwrap();
        assert!(!stats.has_ranged_weapon());
        assert_eq!(stats.damage_min(), 20 / 5);
        assert_eq!(stats.mana_max, 38);
        assert!(stats.stat_line(&tables).contains("eng=25 "));
    }

    /// `KNpc::CalcColdAttribDamage` (`0x08092810`): inner cold skills add Energy after the synergy percent.
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn inner_cold_skills_add_energy_after_synergy() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        if !path.exists() {
            return;
        }
        let root = DataRoot::open(path).expect("open server DataRoot");
        let tables = load_player_tables(&root);
        let gain = |id: u16, lv: i32, learned: &[PlayerSkill]| {
            let eval = |energy: i32| {
                SkillDef::evaluate_skill_damage_with_passives_and_energy(
                    &root,
                    Some(&tables),
                    learned,
                    tables.skill_def(id),
                    id,
                    100,
                    lv,
                    energy,
                    42,
                )
            };
            let (without, with) = (eval(0), eval(500));
            assert_eq!(with.phys_dmg, without.phys_dmg, "skill {id} lv {lv}: Energy is not physical damage");
            (without.elem_dmg, with.elem_dmg - without.elem_dmg)
        };
        for lv in [1, 10, 20] {
            // Nga My, then 113 Phù Vân Tán Tuyết of Thúy Yên.
            for id in [80, 82, 243, 91, 380, 331, 113] {
                assert_eq!(gain(id, lv, &[]).1, 500, "inner skill {id} lv {lv}");
            }
            for id in [85, 88, 328, 385] {
                assert_eq!(gain(id, lv, &[]).1, 0, "outer skill {id} lv {lv}");
            }
        }
        // 91 gives 380 a synergy percent. It multiplies the skill damage, not the Energy.
        let learned = [PlayerSkill { id: 91, level: 20, exp: 0 }];
        let (plain, _) = gain(380, 20, &[]);
        let (boosted, energy) = gain(380, 20, &learned);
        assert!(boosted > plain, "synergy of 91 applies to 380");
        assert_eq!(energy, 500);
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn missles_txt_aoe_matches_wudu_dusha_vs_u_minh_and_chu_cap() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let tables = load_player_tables(&root);

        let dusha = tables.skills.get(&63).expect("skill 63 Độc Sa Chưởng");
        assert_eq!(dusha.missle_dmg_range, 1);
        assert!(!dusha.missle_is_range_dmg);
        assert!(dusha.missle_col_vanish);
        assert_eq!(dusha.aoe_cells(), 0, "Độc Sa Chưởng is single-target");

        let u_minh = tables.skills.get(&68).expect("skill 68 U Minh Khô Lâu");
        assert_eq!(u_minh.missle_dmg_range, 1);
        assert!(!u_minh.missle_is_range_dmg);

        let chu_cap = tables.skills.get(&74).expect("skill 74 Chu Cáp Thanh Minh");
        assert_eq!(chu_cap.missle_dmg_range, 2);
        assert!(chu_cap.missle_is_range_dmg);
        assert_eq!(chu_cap.child_skill_num, 2);
        assert!(chu_cap.aoe_cells() > 0, "Chu Cáp Thanh Minh has DmgRange=2 & IsRangeDmg=true in SHXT 2006");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn non_equip_items_cannot_be_equipped_into_weapon_or_any_slot() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 50;

        let mk_item = |uid: u32, genre: u8, detail: u16, particular: u16| ItemInstance {
            uid,
            name: format!("Item {genre}:{detail}:{particular}"),
            genre,
            count: 1,
            detail,
            particular,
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
            base_price: 0,
            price: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: Vec::new(),
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        };

        // MagicScript (6,1,131) Túi thư của Long Ngũ has detail=1 which matches range weapon if genre is unchecked
        let bag_cases = [
            (101, jx_item::ITEM_GENRE_MAGIC, 1, 131, "not_equip"),
            (102, jx_item::ITEM_GENRE_QUEST, 1, 1, "not_equip"),
            (103, ITEM_GENRE_TOWNPORTAL, 0, 0, "not_equip"),
            (104, ITEM_GENRE_MEDICINE, 0, 1, "is_medicine"),
        ];
        for (uid, genre, detail, particular, expected_err) in bag_cases {
            stats.add_to_bag(mk_item(uid, genre, detail, particular)).unwrap();
            assert_eq!(
                stats.equip_from_bag_slot(uid, None, &tables),
                Err(expected_err),
                "bag equip should reject genre={genre} detail={detail}"
            );
            assert_eq!(
                stats.equip_from_bag_slot(uid, Some(2), &tables),
                Err(expected_err),
                "bag equip into weapon slot 2 should reject genre={genre}"
            );
            assert!(stats.equipped[2].is_none(), "weapon slot must remain empty");
        }

        // Same enforcement for store_box -> equip
        stats.store_box.push(mk_item(201, jx_item::ITEM_GENRE_MAGIC, 1, 131));
        assert_eq!(stats.equip_from_store_box(201, None, &tables), Err("not_equip"));
        assert_eq!(stats.equip_from_store_box(201, Some(2), &tables), Err("not_equip"));
        assert!(stats.equipped[2].is_none());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn attack_and_cast_speed_follow_base_value_and_equip_attrs() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);
        assert_eq!(tables.attack_frame, 18);
        assert_eq!(tables.cast_frame, 18);

        // Authentic JX1 formula: nTotalFrame = base * 100 / (100 + speed)
        assert_eq!(action_total_frames(18, 0), 18);
        assert_eq!(action_total_frames(18, 20), 15);
        assert_eq!(action_total_frames(18, 30), 13);
        assert_eq!(action_total_frames(18, 50), 12);
        assert_eq!(action_total_frames(18, 100), 9);

        let mut stats = CharacterStats::new_wood(&tables);
        // Basic attack (53) with 0% attack speed -> 18 frames = 1000 ms
        assert_eq!(stats.attack_interval_ms(&tables, 53), 1000);
        assert!(stats.stat_line(&tables).contains("af=18 cf=18 as=0 cs=0 "));

        // Equip weapon with +30% attack speed (attr 115, dòng hiện) and +20% cast speed (attr 116, dòng hiện at idx 2)
        stats.equipped[2] = Some(ItemInstance {
            uid: 9001,
            name: "Fast Blade".into(),
            genre: 0,
            detail: 0,
            particular: 1,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 5,
            max_dmg: 10,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 1,
            height: 3,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![
                jx_item::MagicLine { attr_id: 115, val: 30, param3: 0 },
                jx_item::MagicLine { attr_id: 115, val: 10, param3: 0 }, // hidden idx 1, inactive (same series Wood does not accrue Wood)
                jx_item::MagicLine { attr_id: 116, val: 20, param3: 0 },
            ],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        let eb = stats.compute_equip_bonuses();
        assert_eq!(eb.attack_speed, 30);
        assert_eq!(eb.cast_speed, 20);
        // 18 * 100 / 130 = 13 frames -> 13 * 1000 / 18 = 722 ms
        assert_eq!(stats.attack_interval_ms(&tables, 53), 722);
        assert!(stats.stat_line(&tables).contains("af=18 cf=18 as=30 cs=20 "));

        // `KNpc::DoManyAttack` (`0x0809bb10`, `SkillStyle == 1 && MisslesForm == 12`):
        // total frames come directly from `sum(max(GetMissleGenerateTime(step), 1))`,
        // bypassing `m_AttackFrame` (18) so Chùy 90 (`325`), Đao 90 (`322`), Thừa Long (`324`),
        // and Vô Tâm Trảm (`32`) strike continuously without a ~0.78s idle pause.
        assert_eq!(stats.action_frames(&tables, 325), 4);
        assert_eq!(stats.action_frames(&tables, 322), 5);
        assert_eq!(stats.action_frames(&tables, 324), 5);
        assert_eq!(stats.action_frames(&tables, 32), 5);
        assert_eq!(stats.action_frames(&tables, 323), 15);
        assert_eq!(stats.action_frames(&tables, 41), 16);
        assert_eq!(stats.action_frames(&tables, 35), 24);
        assert_eq!(stats.action_frames(&tables, 318), 10);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn projectile_flight_frames_delays_ranged_but_not_melee_or_stationary() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);

        // Melee basic attacks (53 short, 1 long) -> instant (0 frames)
        assert_eq!(tables.skill_def(53).unwrap().projectile_flight_frames(53, 60.0), 0);
        assert_eq!(tables.skill_def(1).unwrap().projectile_flight_frames(1, 90.0), 0);

        // Ranged basic throw / phi tiêu (2 -> Missle 65: MoveKind=1, Speed=16 -> 288 px/s)
        let s2 = tables.skill_def(2).unwrap();
        assert_eq!(s2.missle_move_kind, 1);
        assert_eq!(s2.missle_speed, 16);
        let f_near = s2.projectile_flight_frames(2, 100.0);
        let f_far = s2.projectile_flight_frames(2, 320.0);
        assert!(f_near >= 3 && f_near < f_far, "near={f_near}, far={f_far}");
        assert_eq!(f_far, 15, "320px at 288px/s clamps to 0.85s -> 15 frames");

        // Stationary / instant AoE (302 Bạo Vũ Lê Hoa: MoveKind=0, Speed=0) -> 0 frames
        let s302 = tables.skill_def(302).unwrap();
        assert_eq!(s302.projectile_flight_frames(302, 300.0), 0);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn skill_states_follow_knpc_set_state_skill_effect_no_stacking_and_bonuses() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);

        assert_eq!(stats.lucky(), 0);
        assert_eq!(stats.exp_multiplier(), 1);
        let base_def = stats.defense();
        assert!(stats.stat_line(&tables).contains("lucky=0 repute=0 wrank=0 sstates=none"));

        // Apply Thiên Sơn Bảo Lộ (441, lv 1, 64800 frames = 1 hour)
        assert!(stats.apply_skill_state(441, 1, 64800));
        assert_eq!(stats.lucky(), 10);
        assert!(stats.stat_line(&tables).contains("lucky=10 repute=0 wrank=0 sstates=441:1:64800"));

        // Tick 100 frames, then re-apply same skill/level -> resets to 64800, does NOT stack time or lucky
        for _ in 0..100 {
            assert!(!stats.tick_skill_states());
        }
        assert_eq!(stats.skill_states[0].remaining_frames, 64700);
        assert!(stats.apply_skill_state(441, 1, 64800));
        assert_eq!(stats.skill_states.len(), 1);
        assert_eq!(stats.skill_states[0].remaining_frames, 64800);
        assert_eq!(stats.lucky(), 10);

        // Higher level (normal) replaces level but KEEPS existing remaining_frames (`KNpc::SetStateSkillEffect` `0x080a11b0`).
        assert!(stats.apply_skill_state(441, 2, 1000));
        assert_eq!(stats.skill_states[0].level, 2);
        assert_eq!(stats.skill_states[0].remaining_frames, 64800);
        // Lower level is rejected and does NOT overwrite level or remaining_frames
        assert!(!stats.apply_skill_state(441, 1, 1000));
        assert_eq!(stats.skill_states[0].level, 2);
        assert_eq!(stats.skill_states[0].remaining_frames, 64800);
        // `force = true` with `state_type = 0` replaces level while keeping remaining_frames
        assert!(stats.apply_skill_state_ex(441, 1, 500, 0, true));
        assert_eq!(stats.skill_states[0].level, 1);
        assert_eq!(stats.skill_states[0].remaining_frames, 64800);
        // `state_type != 0` replaces level AND updates remaining_frames
        assert!(stats.apply_skill_state_ex(441, 3, 1000, 1, false));
        assert_eq!(stats.skill_states[0].level, 3);
        assert_eq!(stats.skill_states[0].remaining_frames, 1000);
        // Negative duration is rejected
        assert!(!stats.apply_skill_state(441, 3, -5));
        assert_eq!(stats.skill_states[0].remaining_frames, 1000);

        // Distinct skills 440 (Tiên Thảo Lộ) & 442 (Bách Quả Lộ) coexist
        assert!(stats.apply_skill_state(440, 1, 2));
        assert!(stats.apply_skill_state(442, 1, 2));
        assert_eq!(stats.exp_multiplier(), 2);
        assert_eq!(stats.defense(), base_def + 15);

        // Expire 440 & 442 after 2 ticks
        assert!(!stats.tick_skill_states());
        assert!(stats.tick_skill_states());
        assert_eq!(stats.exp_multiplier(), 1);
        assert_eq!(stats.defense(), base_def);

        // `keep_on_death` and `state_type` persist through `SkillStateData` (backward compatible with old JSON)
        assert!(stats.apply_skill_state_full(440, 2, 500, 1, false, true));
        let st = stats.skill_states.iter().find(|s| s.skill_id == 440).unwrap();
        assert_eq!((st.level, st.remaining_frames, st.state_type, st.keep_on_death), (2, 500, 1, true));
        let old_json = r#"{"skill_id":441,"level":1,"remaining_frames":120}"#;
        let old: jx_role::SkillStateData = serde_json::from_str(old_json).unwrap();
        assert_eq!((old.state_type, old.keep_on_death), (0, false));
        assert_eq!(stats.lucky(), 10);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn magic_150_adds_flat_defense_and_114_adds_all_five_resists() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        let base_def = stats.defense();
        stats.equipped[3] = Some(ItemInstance {
            uid: 9002,
            name: "Test Armor".into(),
            genre: 0,
            detail: 2,
            particular: 1,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 0,
            max_dmg: 0,
            defense: 100,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 2,
            height: 3,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![
                jx_item::MagicLine { attr_id: 114, val: 7, param3: 0 },
                jx_item::MagicLine { attr_id: 0, val: 0, param3: 0 },
                jx_item::MagicLine { attr_id: 150, val: 25, param3: 0 },
            ],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        let eb = stats.compute_equip_bonuses();
        assert_eq!(eb.def_flat, 25);
        assert_eq!((eb.rphy, eb.rcold, eb.rfire, eb.rlight, eb.rpois), (7, 7, 7, 7, 7));
        assert_eq!(stats.defense(), base_def + 125);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn magic_122_125_are_split_elemental_channels_snapshotted_only_for_outer_skills() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        let filler = jx_item::MagicLine { attr_id: 0, val: 0, param3: 0 };
        stats.equipped[2] = Some(ItemInstance {
            uid: 9003,
            name: "Elem Blade".into(),
            genre: 0,
            detail: 0,
            particular: 1,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 5,
            max_dmg: 10,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 1,
            height: 3,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![
                jx_item::MagicLine { attr_id: 122, val: 11, param3: 0 },
                filler.clone(),
                jx_item::MagicLine { attr_id: 123, val: 12, param3: 0 },
                filler.clone(),
                jx_item::MagicLine { attr_id: 124, val: 13, param3: 0 },
                filler,
                jx_item::MagicLine { attr_id: 125, val: 14, param3: 0 },
            ],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        let eb = stats.compute_equip_bonuses();
        assert_eq!((eb.fire_dmg, eb.cold_dmg, eb.light_dmg, eb.poison_dmg), (11, 12, 13, 14));
        assert_eq!(eb.flat_dmg, 0, "elemental lines must not merge into physical flat damage");

        let mut outer = EvaluatedSkillDamage { is_outer: true, ..Default::default() };
        stats.snapshot_equip_elem_damage(&mut outer);
        // `KNpc::CalcPoisonAttribDamage` (`0x08092a90`): outer `poison_dmg` (attr 125) is mixed
        // directly into `poison_dmg` / `elem_channels[4]`, leaving `eq_poison == 0`.
        assert_eq!((outer.eq_fire, outer.eq_cold, outer.eq_light, outer.eq_poison), (11, 12, 13, 0));
        assert_eq!((outer.poison_dmg, outer.elem_channels[4]), (14, 14));

        let mut inner = EvaluatedSkillDamage::default();
        stats.snapshot_equip_elem_damage(&mut inner);
        assert_eq!((inner.eq_fire, inner.eq_cold, inner.eq_light, inner.eq_poison), (0, 0, 0, 0));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn magic_168_172_add_only_to_matching_element_inner_skills() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        let f = || jx_item::MagicLine { attr_id: 0, val: 0, param3: 0 };
        let l = |attr_id, val| jx_item::MagicLine { attr_id, val, param3: 0 };
        stats.equipped[2] = Some(ItemInstance {
            uid: 9004,
            name: "Inner Blade".into(),
            genre: 0,
            detail: 0,
            particular: 1,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 5,
            max_dmg: 10,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 1,
            height: 3,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![l(168, 1), f(), l(169, 2), f(), l(170, 3), f(), l(171, 4), f(), l(172, 5)],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        let eb = stats.compute_equip_bonuses();
        assert_eq!((eb.in_phys_dmg, eb.in_cold_dmg, eb.in_fire_dmg, eb.in_light_dmg, eb.in_poison_dmg), (1, 2, 3, 4, 5));

        let run = |elem, outer| {
            let fire_max = if elem == Some(SkillElement::Fire) { 100 } else { 0 };
            let mut e = EvaluatedSkillDamage {
                elem_dmg: 100,
                fire_max,
                elem,
                is_outer: outer,
                ..Default::default()
            };
            stats.snapshot_equip_elem_damage(&mut e);
            e.elem_dmg
        };
        assert_eq!(run(None, false), 101);
        assert_eq!(run(Some(SkillElement::Cold), false), 102);
        assert_eq!(run(Some(SkillElement::Fire), false), 103);
        assert_eq!(run(Some(SkillElement::Light), false), 104);
        // `KNpc::CalcPoisonAttribDamage` (`0x08092a90`): inner poison bonus (attr 172) only mixes
        // when the skill itself has `poisondamage_v > 0` (`poison_base.0 > 0`).
        assert_eq!(run(Some(SkillElement::Poison), false), 100);
        let mut inner_poison = EvaluatedSkillDamage {
            elem_dmg: 100,
            elem: Some(SkillElement::Poison),
            poison_base: (100, 60, 10),
            poison_dmg: 100,
            poison_ticks: 6,
            poison_interval: 10,
            elem_channels: [0, 0, 0, 0, 100],
            ..Default::default()
        };
        stats.snapshot_equip_elem_damage(&mut inner_poison);
        assert_eq!((inner_poison.poison_dmg, inner_poison.elem_channels[4], inner_poison.elem_dmg), (105, 105, 105));
        assert_eq!(run(Some(SkillElement::Cold), true), 100, "outer skills never take inner lines");
    }

    #[test]
    fn resist_at_level_scales_and_rounds_toward_zero_297() {
        // KLevelAdd::GetFireResist 0x080db5a0: table * level / 100.
        for (per_100, level, want) in [
            (25, 1, 0), (25, 3, 0), (25, 4, 1), (25, 7, 1), (25, 8, 2), (25, 50, 12), (25, 99, 24), (25, 100, 25),
            (25, 120, 30), (25, 121, 30), (25, 124, 31), (25, 200, 50),
            (-25, 3, 0), (-25, 4, -1), (-25, 7, -1), (-25, 99, -24), (-25, 120, -30), (-25, 124, -30), (-25, 200, -30),
            (15, 6, 0), (15, 7, 1), (-15, 6, 0), (-15, 7, -1), (-15, 90, -13),
            (0, 100, 0), (25, 0, 0), (25, -1, 0), (25, 201, 0), (-25, 201, 0),
        ] {
            assert_eq!(resist_at_level(per_100, level), want, "{per_100} at level {level}");
        }
    }

    fn check_series_resistances(data: &str) {
        let tables = load_player_tables(&DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join(data)).unwrap());
        assert_eq!((tables.attack_frame, tables.cast_frame, tables.hurt_frame), (18, 18, 12));
        // [phys, cold, light, fire, poison] of Kim, Mộc, Thủy, Hỏa, Thổ.
        let want = [
            (1, [[0; 5]; 5]),
            (10, [[0, 0, 0, -2, 2], [-1, 0, 2, 0, 0], [0, 0, -2, 2, 0], [1, -2, 0, 0, 0], [0, 2, 0, 0, -2]]),
            (90, [[0, 0, 0, -22, 22], [-13, 0, 22, 0, 0], [0, 0, -22, 22, 0], [13, -22, 0, 0, 0], [0, 22, 0, 0, -22]]),
            (100, [[0, 0, 0, -25, 25], [-15, 0, 25, 0, 0], [0, 0, -25, 25, 0], [15, -25, 0, 0, 0], [0, 25, 0, 0, -25]]),
        ];
        let mut stats = CharacterStats::new_wood(&tables);
        for (level, rows) in want {
            for (series, row) in rows.into_iter().enumerate() {
                (stats.series, stats.level) = (series as u8, level);
                let r = stats.resistances(&tables);
                assert_eq!([r.0, r.1, r.2, r.3, r.4], row, "series {series} level {level}");
                assert_eq!(stats.resistances_raw_and_max(&tables), row.map(|v| (v, 75)), "series {series} level {level}");
            }
        }
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn base_resistances_follow_the_client_table_297() {
        check_series_resistances("../../data/client");
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn status_time_reduction_and_hit_recover_follow_knpc_formulas() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        assert_eq!(stats.freeze_frames_after_reduce(60), 60);
        let l = |attr_id, val| jx_item::MagicLine { attr_id, val, param3: 0 };
        let f = || l(0, 0);
        stats.equipped[2] = Some(ItemInstance {
            uid: 9005,
            name: "Calm Blade".into(),
            genre: 0,
            detail: 0,
            particular: 1,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 5,
            max_dmg: 10,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 1,
            height: 3,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![l(106, 25), f(), l(108, 50), f(), l(110, 10), f(), l(113, 40)],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        assert_eq!(stats.freeze_frames_after_reduce(60), 45);
        assert_eq!(stats.poison_frames_after_reduce(60), 30);
        assert_eq!(stats.stun_frames_after_reduce(60), 54);
        assert_eq!(stats.compute_equip_bonuses().hit_recover, 40);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn phase4_bonuses_parse_and_poison_enhance_shortens_interval() {
        let root = DataRoot::open("../../data/server").unwrap();
        let tables = load_player_tables(&root);
        let mut stats = CharacterStats::new_wood(&tables);
        let l = |attr_id, val| jx_item::MagicLine { attr_id, val, param3: 0 };
        let f = || l(0, 0);
        stats.equipped[2] = Some(ItemInstance {
            uid: 9006,
            name: "Phase4 Blade".into(),
            genre: 0,
            detail: 0,
            particular: 1,
            series: 1,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 5,
            max_dmg: 10,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 1,
            height: 3,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![
                l(117, 3), f(), l(118, 10), f(), l(120, 7), f(), l(134, 20), f(), l(164, 50), f(), l(176, 15),
            ],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        let eb = stats.compute_equip_bonuses();
        assert_eq!(
            (eb.melee_ret, eb.melee_ret_pct, eb.range_ret_pct, eb.dmg_to_mana, eb.poison_enhance, eb.exp_pct),
            (3, 10, 7, 20, 50, 15)
        );
        assert_eq!(stats.exp_bonus_pct(), 15);

        // Skill poison: 6 ticks x 10 frames = 60 frames; enhance 50% -> interval 5, 12 ticks.
        let mut ev = EvaluatedSkillDamage {
            poison_dmg: 10,
            poison_ticks: 6,
            poison_interval: 10,
            ..Default::default()
        };
        stats.snapshot_equip_elem_damage(&mut ev);
        assert_eq!((ev.poison_interval, ev.poison_ticks, ev.poison_enh), (5, 12, 50));
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn gold_equip_reqs_base_167_param3_skill_and_full_set_activation() {
        let root = DataRoot::open(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/server"),
        )
        .unwrap();
        let tables = load_player_tables(&root);
        let cat = crate::item::load_item_catalog(&root);

        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 100;
        stats.sex = 0;

        // 1. req_faction & req_str enforcement on gold_id 6 (Shaolin weapon, base_prop 167 = -10%)
        let staff = cat.make_gold_equip_by_id(6, 700, 1).expect("gold_id 6");
        let staff_skill_id = staff
            .magic
            .iter()
            .find(|m| m.attr_id == 139 && m.param3 > 0)
            .expect("139+param3")
            .param3 as u16;
        let staff_skill_bonus = staff
            .magic
            .iter()
            .find(|m| m.attr_id == 139 && m.param3 > 0)
            .unwrap()
            .val;
        let staff_ar_flat: i32 = staff
            .magic
            .iter()
            .enumerate()
            .filter(|&(idx, m)| (idx & 1) == 0 && m.attr_id == 166)
            .map(|(_, m)| m.val)
            .sum();
        stats.add_to_bag(staff).unwrap();

        // Wrong faction -> blocked
        stats.faction = "wudu".into();
        stats.strength = 500;
        assert_eq!(stats.equip_from_bag(700, &tables), Err("req_faction"));

        // Right faction, insufficient strength -> blocked
        stats.faction = "shaolin".into();
        stats.strength = 10;
        assert_eq!(stats.equip_from_bag(700, &tables), Err("req_str"));

        // Meets all reqs -> equips, applies base 167 (-10% AR) and param3 specific skill bonus
        stats.strength = 500;
        let ar_before = stats.attack_rating();
        assert!(stats.equip_from_bag(700, &tables).is_ok());
        assert_eq!(stats.attack_rating(), (ar_before + staff_ar_flat) * 90 / 100);

        // 2. Full set activation: equip all 4 pieces of Định Quốc (set 37: IDs 186..=189)
        let mut set_stats = CharacterStats::new_wood(&tables);
        set_stats.level = 100;
        set_stats.sex = 0;
        set_stats.strength = 500;
        set_stats.dexterity = 500;
        set_stats.series = 0; // Kim
        for (i, gid) in (186..=189).enumerate() {
            let mut piece = cat.make_gold_equip_by_id(gid, 800 + i as u32, 42).unwrap();
            // Force non-accruing series to prove full-set unlocks all 3 hidden lines regardless of Five Elements
            piece.series = 0;
            piece.req_sex = None;
            let uid = piece.uid;
            set_stats.add_to_bag(piece).unwrap();
            set_stats.equip_from_bag(uid, &tables).unwrap();
        }
        let worn_set_slots: Vec<usize> = set_stats
            .equipped
            .iter()
            .enumerate()
            .filter_map(|(s, o)| o.as_ref().filter(|it| it.gold_set_id == 37).map(|_| s))
            .collect();
        assert_eq!(worn_set_slots.len(), 4);
        for s in &worn_set_slots {
            assert_eq!(set_stats.equip_active_count(*s), 3, "slot {s} should be fully active");
        }

        // Remove 1 piece -> no longer full set -> drops back to normal Five Elements activation (0)
        set_stats.unequip_slot(worn_set_slots[0], &tables).unwrap();
        assert_eq!(set_stats.equip_active_count(worn_set_slots[1]), 0);

        // Verify param3 specific skill bonus applies only to matching skill_id when active
        stats.learn_magic(staff_skill_id, 5);
        stats.learn_magic(45, 5);
        // Activate weapon slot's hidden lines by setting full set on staff for this check
        if let Some(w) = stats.equipped[2].as_mut() {
            w.gold_set_id = 999;
            w.gold_set_total = 1;
        }
        assert_eq!(
            stats.effective_skill_level(staff_skill_id, &tables),
            5 + staff_skill_bonus
        );
        assert_eq!(stats.effective_skill_level(45, &tables), 5);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn skill_def_loads_kmissle_fields_and_generate_styles() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let tables = load_player_tables(&root);

        // Liệt Hỏa Tình Thiên (141) -> M56: radial ring, IsUseAR=0, AutoExplode=0, ColVanish=1
        let s141 = tables.skill_def(141).expect("skill 141");
        assert_eq!(s141.missles_form, 3);
        assert_eq!(s141.child_skill_num, 16);
        assert_eq!(s141.missle_speed, 18);
        assert_eq!(s141.missle_life_time, 16);
        assert!(s141.missle_col_vanish);
        assert!(!s141.missle_auto_explode);
        assert!(!s141.is_use_ar);

        // Verify KSkill::GetMissleGenerateTime styles
        let mut s = s141.clone();
        s.wait_time = 5;
        s.msls_generate_data = 4;
        s.child_skill_num = 5;

        s.msls_generate = 0; // NULL
        assert_eq!(s.missle_generate_time(3, 42), 5);

        s.msls_generate = 1; // SAMETIME
        assert_eq!(s.missle_generate_time(3, 42), 9);

        s.msls_generate = 2; // ORDER
        assert_eq!(s.missle_generate_time(0, 42), 5);
        assert_eq!(s.missle_generate_time(3, 42), 17);

        s.msls_generate = 5; // CENTEREXTENDLINE (center = 2)
        assert_eq!(s.missle_generate_time(2, 42), 5);
        assert_eq!(s.missle_generate_time(1, 42), 9);
        assert_eq!(s.missle_generate_time(4, 42), 13);

        // Verify event_skill_for (including EventSkillLevel == -1 inheriting parent level
        // and StartEvent returning None per `jx_linux_y::KSkill::OnMissleEvent` at 0x081057e0)
        s.event_skill_level = 10;
        s.start_event = true;
        s.start_skill_id = 145;
        s.collide_event = true;
        s.collide_skill_id = 145;
        assert_eq!(s.event_skill_for(MissleEventKind::Start, 18), None);
        assert_eq!(s.event_skill_for(MissleEventKind::Collide, 18), Some((145, 10)));
        assert_eq!(s.event_skill_for(MissleEventKind::Fly, 18), None);
        s.event_skill_level = -1;
        assert_eq!(s.event_skill_for(MissleEventKind::Collide, 18), Some((145, 18)));
        s.event_skill_level = 0;
        assert_eq!(s.event_skill_for(MissleEventKind::Collide, 18), None);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn active_skills_do_not_grant_hardcoded_bonuses_in_compute_equip_bonuses() {
        let Some(tables) = load_tables() else { return };
        let mut st = CharacterStats::new_wood(&tables);
        for id in [10u16, 20, 29, 172, 42, 86, 710] {
            st.skills.push(PlayerSkill { id, level: 20, exp: 0 });
        }
        let eb = st.compute_equip_bonuses();
        assert_eq!(eb.dmg_pct, 0);
        assert_eq!(eb.ar, 0);
        assert_eq!(eb.hp, 0);
        assert_eq!(eb.mp, 0);
        assert_eq!(eb.rphy, 0);
        assert_eq!(eb.speed_pct, 0);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn phien_vu_attributes_apply_only_while_mounted() {
        let Some(tables) = load_tables() else { return };
        let mut st = CharacterStats::new_wood(&tables);
        let mut horse = jx_item::ItemInstance {
            uid: 7,
            name: "Phiên Vũ".into(),
            detail: 10,
            particular: 7,
            level: 10,
            quality: 2,
            ..Default::default()
        };
        horse.magic = vec![
            jx_item::MagicLine { attr_id: 111, val: 100, param3: 0 },
            jx_item::MagicLine { attr_id: 93, val: 1000, param3: 0 },
            jx_item::MagicLine { attr_id: 85, val: 500, param3: 0 },
            jx_item::MagicLine { attr_id: 150, val: 500, param3: 0 },
            jx_item::MagicLine { attr_id: 114, val: 10, param3: 0 },
        ];
        st.equipped[10] = Some(horse);
        let dismounted = st.compute_equip_bonuses();
        st.horse = true;
        let mounted = st.compute_equip_bonuses();
        assert_eq!(dismounted.speed_pct, 0);
        assert_eq!(mounted.speed_pct, 100);
        assert_eq!(mounted.hp, dismounted.hp + 500);
        assert_eq!(mounted.sp, dismounted.sp + 1000);
        assert_eq!(mounted.rphy, dismounted.rphy + 10);
        assert_eq!(mounted.rpois, dismounted.rpois + 10);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn new_magic_attrib_codes_parse_and_apply() {
        let Some(tables) = load_tables() else { return };
        let mut st = CharacterStats::new_wood(&tables);
        let base_life = st.life_max;
        let base_mana = st.mana_max;
        let base_sp = st.stamina_max;
        let base_def = st.defense();
        let line = |attr_id: u16, val: i32| jx_item::MagicLine { attr_id, val, param3: 0 };
        let make_eq = |uid: u32, defense: i32, magic: Vec<jx_item::MagicLine>| ItemInstance {
            uid,
            name: "Test".into(),
            genre: ITEM_GENRE_EQUIP,
            detail: 7,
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
            quality: 2,
            price: 100,
            base_price: 100,
            magic_level_sum: 0,
            icon: String::new(),
            obj_idx: 0,
            width: 1,
            height: 1,
            count: 1,
            durability: 100,
            max_durability: 100,
            min_dmg: 0,
            max_dmg: 0,
            defense,
            attack_rating_pct: 0,
            magic,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: uid as u16,
            ma_levels: [0; 6],
            gold_set_id: 1,
            gold_set_total: 1,
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        };
        st.equipped[0] = Some(make_eq(999, 100, vec![
            line(86, 20),  // lifemax_p +20%
            line(90, 25),  // manamax_p +25%
            line(94, 50),  // staminamax_p +50%
            line(107, 30), // burntimereduce_p
            line(109, 12), // poisondamagereduce_v
            line(138, 10), // stealstaminaenhance_p
        ]));
        st.equipped[1] = Some(make_eq(1000, 0, vec![
            line(145, 15), // knockbackenhance_p
            line(147, 20), // stunenhance_p
            line(148, 8),  // badstatustimereduce_v
            line(149, 18), // manashield_p
            line(151, 50), // adddefense_p +50%
            line(152, 5),  // fatallystrikeenhance_p
        ]));
        st.equipped[3] = Some(make_eq(1001, 0, vec![
            line(160, 10),  // allresmax_p +10 -> cap 85%
            line(104, 100), // physicsres_p +100 -> clamped to 85%
            line(161, 11),  // coldenhance_p
            line(162, 12),  // fireenhance_p
            line(163, 13),  // lightingenhance_p
            line(56, 40),   // magic_attackrating_v alias
        ]));
        st.equipped[4] = Some(make_eq(1002, 0, vec![
            line(57, 10),   // magic_attackrating_p alias
        ]));
        let eb = st.compute_equip_bonuses();
        assert_eq!(eb.hp_pct, 20);
        assert_eq!(eb.mp_pct, 25);
        assert_eq!(eb.sp_pct, 50);
        assert_eq!(eb.burn_reduce, 30);
        assert_eq!(eb.poison_dmg_reduce, 12);
        assert_eq!(eb.steal_stamina_pct, 10);
        assert_eq!(eb.knockback_pct, 15);
        assert_eq!(eb.stun_pct, 20);
        assert_eq!(eb.bad_status_reduce, 8);
        assert_eq!(eb.mana_shield_pct, 18);
        assert_eq!(eb.def_pct, 50);
        assert_eq!(eb.fatally_strike, 5);
        assert_eq!(eb.rphy_max, 10);
        assert_eq!(eb.cold_enhance, 11);
        assert_eq!(eb.fire_enhance, 12);
        assert_eq!(eb.light_enhance, 13);
        assert_eq!(eb.ar, 40);
        assert_eq!(eb.ar_pct, 10);

        st.recalc_equip_bonuses(&tables);
        assert_eq!(st.life_max, base_life + base_life * 20 / 100);
        assert_eq!(st.mana_max, base_mana + base_mana * 25 / 100);
        assert_eq!(st.stamina_max, base_sp + base_sp * 50 / 100);
        assert_eq!(st.defense(), (base_def + 100) * 150 / 100);
        let (rphy, _, _, _, _) = st.resistances(&tables);
        assert_eq!(rphy, 85);

        st.stamina = 0;
        st.apply_steal(100, 0, 0);
        assert_eq!(st.stamina, 10);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn issue96_elemental_armor_and_enhance_snapshot() {
        let Some(tables) = load_tables() else { return };
        let mut st = CharacterStats::new_wood(&tables);
        let make_line = |attr_id, val| jx_item::MagicLine {
            attr_id,
            val,
            param3: 0,
        };
        let make_eq = |uid: u32, magic: Vec<jx_item::MagicLine>| {
            Some(jx_item::ItemInstance {
                uid,
                genre: 0,
                detail: 0,
                particular: 0,
                series: 0,
                level: 1,
                name: "Trang bị test".into(),
                icon: String::new(),
                width: 1,
                height: 1,
                grid_x: 0,
                grid_y: 0,
                grid_tab: 0,
                count: 1,
                price: 100,
                base_price: 100,
                durability: 10,
                max_durability: 10,
                quality: 1,
                req_level: 1,
                req_sex: None,
                req_str: 0,
                req_dex: 0,
                req_vit: 0,
                req_eng: 0,
                req_series: None,
                req_faction: None,
                min_dmg: 10,
                max_dmg: 20,
                defense: 0,
                attack_rating_pct: 0,
                gold_id: 0,
                ma_levels: [0; 6],
                gold_set_id: 0,
                gold_set_total: 0,
                magic_level_sum: 0,
                magic_times: Vec::new(),
                obj_idx: 0,
                magic,
                forbit_sell: false,
                stack: jx_item::StackRule::NONE,
            })
        };
        // Even indices (0, 2, 4) are always active without needing five-element activation.
        st.equipped[0] = make_eq(
            1,
            vec![
                make_line(123, 100), // cold_dmg (active)
                make_line(0, 0),
                make_line(124, 100), // light_dmg (active)
                make_line(0, 0),
                make_line(161, 20),  // cold_enhance +20% (active)
            ],
        );
        st.equipped[1] = make_eq(
            2,
            vec![
                make_line(163, 30),  // light_enhance +30% (active)
                make_line(0, 0),
                make_line(129, 50),  // physics_armor_v (active)
                make_line(0, 0),
                make_line(130, 60),  // cold_armor_v (active)
            ],
        );
        st.equipped[2] = make_eq(
            3,
            vec![
                make_line(131, 70),  // fire_armor_v (active)
                make_line(0, 0),
                make_line(132, 80),  // poison_armor_v (active)
                make_line(0, 0),
                make_line(133, 90),  // light_armor_v (active)
            ],
        );
        st.equipped[3] = make_eq(
            4,
            vec![
                make_line(72, 15),   // stun_pct (active)
                make_line(0, 0),
                make_line(69, 10),   // knockback_pct (active)
                make_line(0, 0),
                make_line(152, 8),   // fatally_strike (active)
            ],
        );
        let eb = st.compute_equip_bonuses();
        assert_eq!(
            (
                eb.physics_armor_v,
                eb.cold_armor_v,
                eb.fire_armor_v,
                eb.poison_armor_v,
                eb.light_armor_v,
            ),
            (50, 60, 70, 80, 90)
        );
        let mut eval = EvaluatedSkillDamage {
            is_outer: true,
            elem: Some(SkillElement::Cold),
            has_skill_cold: true,
            elem_dmg: 50,
            slow_frames: 15,
            ..Default::default()
        };
        st.snapshot_equip_elem_damage(&mut eval);
        // `CalcColdAttribDamage` (0x08092810) + `AddColdDamageV` (0x080ae930):
        // skill: 15 + 20 = 35; outer eq_cold=100 -> min((100/10)*4+10, 54) = 50 + 20 = 70; max(35, 70) = 70.
        assert_eq!(eval.eq_cold, 100);
        assert_eq!(eval.elem_dmg, 50);
        assert_eq!(eval.slow_frames, 70);
        // `CalcLightAttribDamage` (0x08092960): light_enhance pulls min toward max (not flat %).
        assert_eq!(eval.eq_light, 100);
        assert_eq!(eval.stun_pct, 15);
        assert_eq!(eval.knockback_pct, 10);
        assert_eq!(eval.fatally_strike_pct, 8);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn direct_add_exp_and_level_up_drop_overflow_like_original_292() {
        let Some(tables) = load_tables() else { return };
        let mut s = CharacterStats::new_wood(&tables);
        let next1 = s.next_exp;

        // 0 EXP: no change.
        assert_eq!(s.add_exp(0, &tables), 0);
        assert_eq!((s.level, s.exp), (1, 0));

        // Missing 1 EXP: no level up.
        assert_eq!(s.add_exp(next1 - 1, &tables), 0);
        assert_eq!((s.level, s.exp), (1, next1 - 1));

        // Exact threshold: +1 level, exp reset to 0.
        assert_eq!(s.add_exp(1, &tables), 1);
        assert_eq!((s.level, s.exp), (2, 0));
        assert_eq!(s.attr_points, 5);
        assert_eq!(s.skill_points, 1);

        // Huge grant spanning many levels (i32::MAX): levels up ONLY ONCE and drops overflow.
        s.life = 1;
        s.mana = 1;
        s.stamina = 1;
        assert_eq!(s.add_exp(i32::MAX, &tables), 1);
        assert_eq!((s.level, s.exp), (3, 0));
        assert_eq!(s.attr_points, 10);
        assert_eq!(s.skill_points, 2);
        assert_eq!(s.life, s.life_max);
        assert_eq!(s.mana, s.mana_max);
        assert_eq!(s.stamina, s.stamina_max);

        // Negative EXP clamps floor at -next_exp.
        let next3 = s.next_exp;
        assert_eq!(s.add_exp(-50, &tables), 0);
        assert_eq!(s.exp, -50);
        assert_eq!(s.add_exp(-100_000_000, &tables), 0);
        assert_eq!(s.exp, -next3);

        // At MAX_LEVEL: negative debt recovers up to 0, positive EXP cannot exceed 0.
        s.level = MAX_LEVEL;
        s.next_exp = tables.next_exp(MAX_LEVEL);
        s.exp = -50;
        assert_eq!(s.add_exp(200, &tables), 0);
        assert_eq!((s.level, s.exp), (MAX_LEVEL, 0));
        assert_eq!(s.add_exp(10_000, &tables), 0);
        assert_eq!((s.level, s.exp), (MAX_LEVEL, 0));
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn exp_by_level_and_add_self_exp_match_original_363() {
        let Some(tables) = load_tables() else { return };
        let f = CharacterStats::calc_player_exp_by_level;
        // Boundary checks for `d = player_level - target_level` with raw_exp = 1000.
        assert_eq!(f(1000, 10, 80), 1000); // d = -70
        assert_eq!(f(1000, 11, 80), (1000i64 * (-19 * -69 - 1030) / 300) as i32); // d = -69
        assert_eq!(f(1000, 25, 80), (1000i64 * (-19 * -55 - 1030) / 300) as i32); // d = -55
        assert_eq!(f(1000, 26, 80), 500); // d = -54
        assert_eq!(f(1000, 64, 80), 500); // d = -16
        assert_eq!(f(1000, 65, 80), 500); // d = -15 -> (25-15)/20 = 50%
        assert_eq!(f(1000, 74, 80), 950); // d = -6  -> (25-6)/20 = 95%
        assert_eq!(f(1000, 75, 80), 1000); // d = -5
        assert_eq!(f(1000, 85, 80), 1000); // d = 5
        assert_eq!(f(1000, 86, 80), 950); // d = 6
        assert_eq!(f(1000, 95, 80), 500); // d = 15
        assert_eq!(f(1000, 96, 80), 500); // d = 16

        // Level 99/100 vs monster level 89/90.
        assert_eq!(f(1000, 99, 89), 750); // d = 10 -> 15/20 = 75%
        assert_eq!(f(1000, 99, 90), 800); // d = 9  -> 16/20 = 80%
        assert_eq!(f(1000, 100, 89), 1);  // >=100 vs <90 -> 1
        assert_eq!(f(1000, 100, 90), 750); // d = 10 -> 75%

        // Non-combat state grants 0; combat state applies level diff FIRST then multiplier/bonus.
        let mut s = CharacterStats::new_wood(&tables);
        s.level = 10;
        s.next_exp = 100_000;
        s.fight_state = 0;
        assert_eq!(s.add_combat_exp_boosted(100, 10, 2, 50, &tables), (0, 0));
        s.fight_state = 1;
        // raw=101, d=16 (lv 26 vs 10): by_lv = 101 / 2 = 50 -> 50 * 2 * 150 / 100 = 150
        // (reversed order would have given 101 * 2 * 150 / 100 = 303 -> 303 / 2 = 151)
        s.level = 26;
        assert_eq!(s.add_combat_exp_boosted(101, 10, 2, 50, &tables), (150, 0));
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn lightning_enhance_and_add_light_sources_289() {
        let Some(tables) = load_tables() else { return };
        let mut st = CharacterStats::new_wood(&tables);
        st.equipped[0] = Some(jx_item::ItemInstance {
            uid: 1,
            name: "Simulated Light Blade".into(),
            genre: 0,
            count: 1,
            detail: 0,
            particular: 0,
            series: 4,
            level: 1,
            req_level: 1,
            req_sex: None,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            price: 100,
            base_price: 100,
            icon: String::new(),
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: 100,
            max_durability: 100,
            width: 1,
            height: 2,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            magic_times: Vec::new(),
            obj_idx: 0,
            magic: vec![
                jx_item::MagicLine { attr_id: 124, val: 40, param3: 0 }, // light_dmg (active)
                jx_item::MagicLine { attr_id: 0, val: 0, param3: 0 },
                jx_item::MagicLine { attr_id: 163, val: 25, param3: 0 }, // light_enhance +25% (active)
            ],
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });

        // 1) Skill WITH lightning damage & gap, WITH passive addlightingdamage_v (eq_light) and light_enh:
        //    - light_enh = 25 (equip) + 25 (skill) = 50%
        //    - closes 50% of light_gap (80 -> +40) ONLY on skill's elem_dmg
        //    - eq_light separates passive (30) + equip (40) = 70, unaffected by light_enh
        let mut light_with_enh = EvaluatedSkillDamage {
            phys_dmg: 10,
            elem_dmg: 100,
            elem: Some(SkillElement::Light),
            is_outer: true,
            light_enh: 25,
            light_gap: 80,
            eq_light: 30,
            ..Default::default()
        };
        st.snapshot_equip_elem_damage(&mut light_with_enh);
        assert_eq!(light_with_enh.elem_dmg, 140);
        assert_eq!(light_with_enh.eq_light, 70);

        // 2) Same skill WITHOUT light_enh from skill (only equip 25%):
        //    - closes 25% of light_gap (80 -> +20)
        //    - eq_light still 30 + 40 = 70
        let mut light_no_skill_enh = EvaluatedSkillDamage {
            phys_dmg: 10,
            elem_dmg: 100,
            elem: Some(SkillElement::Light),
            is_outer: true,
            light_enh: 0,
            light_gap: 80,
            eq_light: 30,
            ..Default::default()
        };
        st.snapshot_equip_elem_damage(&mut light_no_skill_enh);
        assert_eq!(light_no_skill_enh.elem_dmg, 120);
        assert_eq!(light_no_skill_enh.eq_light, 70);

        // 3) Non-lightning skill (Fire): light_enhance does NOT affect fire elem_dmg or eq_fire,
        //    and equipment/passive lightning remains separated in eq_light.
        let mut fire_skill = EvaluatedSkillDamage {
            phys_dmg: 10,
            elem_dmg: 100,
            elem: Some(SkillElement::Fire),
            is_outer: true,
            fire_max: 100,
            light_enh: 50,
            light_gap: 80,
            eq_fire: 20,
            eq_light: 30,
            ..Default::default()
        };
        st.snapshot_equip_elem_damage(&mut fire_skill);
        assert_eq!(fire_skill.elem_dmg, 100);
        assert_eq!(fire_skill.eq_fire, 20);
        assert_eq!(fire_skill.eq_light, 70);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn full_gold_set_activates_all_worn_slots_including_non_set_and_two_rings_352() {
        let Some(tables) = load_tables() else { return };
        let mut s = CharacterStats::new_wood(&tables);
        let mk = |uid: u32, gold_id: u16, set_id: u16, total: u8, series: u8| {
            jx_item::ItemInstance {
                uid,
                name: format!("g_{gold_id}"),
                genre: 0,
                count: 1,
                detail: 0,
                particular: 0,
                series,
                level: 1,
                req_level: 1,
                req_sex: None,
                req_str: 0,
                req_dex: 0,
                req_vit: 0,
                req_eng: 0,
                req_series: None,
                req_faction: None,
                quality: if set_id > 0 { 2 } else { 0 },
                price: 100,
                base_price: 100,
                icon: String::new(),
                min_dmg: 0,
                max_dmg: 0,
                defense: 0,
                attack_rating_pct: 0,
                durability: 100,
                max_durability: 100,
                width: 1,
                height: 1,
                grid_x: 0,
                grid_y: 0,
                grid_tab: 0,
                gold_id,
                ma_levels: [0; 6],
                gold_set_id: set_id,
                gold_set_total: total,
                magic_level_sum: 0,
                magic_times: Vec::new(),
                obj_idx: 0,
                magic: Vec::new(),
                forbit_sell: false,
                stack: jx_item::StackRule::NONE,
            }
        };

        // Suite 39 with two distinct rings (gold_id 201, 202) and one non-set item (slot 0).
        s.series = 0; // Metal
        s.equipped[0] = Some(mk(1, 0, 0, 0, 3)); // non-set Fire helm (Metal does NOT accrue Fire)
        s.equipped[6] = Some(mk(2, 201, 39, 2, 3)); // ring 1 of suite 39
        s.equipped[7] = Some(mk(3, 202, 39, 2, 3)); // ring 2 of suite 39
        assert!(s.has_full_gold_set());
        assert_eq!(s.equip_active_count(0), 3, "non-set slot gets 3 hidden lines when full set is worn");
        assert_eq!(s.equip_active_count(6), 3);
        assert_eq!(s.equip_active_count(7), 3);

        // Wearing two identical rings (same gold_id) must NOT count as completing a 2-piece set.
        s.equipped[7] = Some(mk(4, 201, 39, 2, 3));
        assert!(!s.has_full_gold_set());
        assert_eq!(s.equip_active_count(0), 0, "falls back to five-element activation");

        // Removing one piece also falls back to five-element activation.
        s.equipped[7] = None;
        assert!(!s.has_full_gold_set());
        assert_eq!(s.equip_active_count(0), 0);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn horse_activation_matches_get_equip_enhance_310() {
        let Some(tables) = load_tables() else { return };
        let mut stats = CharacterStats::new_wood(&tables);

        // Horse slot 10 always activates 3 lines regardless of player series, horse series, armor (3), or boots (9).
        let mut horse = jx_item::ItemInstance {
            uid: 9001,
            name: "Test Horse".into(),
            detail: 10,
            level: 50,
            quality: 2,
            ..Default::default()
        };
        horse.magic = vec![
            jx_item::MagicLine { attr_id: 111, val: 50, param3: 0 }, // speed_p (even, visible)
            jx_item::MagicLine { attr_id: 85, val: 200, param3: 0 }, // life_max_v (odd, hidden)
        ];
        for (p_series, h_series) in [(0u8, 1u8), (1, 0), (2, 3), (4, 4)] {
            stats.series = p_series;
            horse.series = h_series;
            stats.equipped[3] = None;
            stats.equipped[9] = None;
            stats.equipped[10] = Some(horse.clone());
            assert_eq!(stats.equip_active_count(10), 3, "p={p_series} h={h_series} without armor/boots");
        }

        // Unmounted horse grants no bonus even though equip_active_count(10) == 3.
        stats.horse = false;
        let unmounted = stats.compute_equip_bonuses();
        assert_eq!(unmounted.speed_pct, 0);
        assert_eq!(unmounted.hp, 0);

        // Mounted, unbroken horse grants both visible and hidden lines.
        stats.horse = true;
        let mounted = stats.compute_equip_bonuses();
        assert_eq!(mounted.speed_pct, 50);
        assert_eq!(mounted.hp, 200);

        // Broken horse returns 0 active lines and grants no bonus even while mounted.
        horse.durability = 0;
        horse.max_durability = 100;
        stats.equipped[10] = Some(horse);
        assert_eq!(stats.equip_active_count(10), 0);
        let broken = stats.compute_equip_bonuses();
        assert_eq!(broken.speed_pct, 0);
        assert_eq!(broken.hp, 0);
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn regen_and_tick_update_match_process_state_309() {
        let Some(tables) = load_tables() else { return };
        let mut s = CharacterStats::new_wood(&tables);
        s.life_max = 1000;
        s.mana_max = 1000;
        s.stamina_max = 100;

        // 1) No base +1 HP/MP regen when standing with no regen gear (even out of combat).
        s.life = 500;
        s.mana = 500;
        s.stamina = 50;
        s.move_state = MoveState::Stand;
        s.tick_update();
        assert!(!s.tick_regen(false));
        assert_eq!((s.life, s.mana, s.stamina), (500, 500, 52));

        // 2) Sitting recovers 0.3% max HP/MP (min 1) and +2 stamina, without extra base +1.
        s.move_state = MoveState::Sit;
        s.tick_update();
        assert!(!s.tick_regen(true));
        assert_eq!((s.life, s.mana, s.stamina), (503, 503, 54));

        // 3) Walk/Run stamina recovery +1.
        s.move_state = MoveState::Walk;
        s.tick_update();
        assert_eq!(s.stamina, 55);
        s.move_state = MoveState::Run;
        s.tick_update();
        assert_eq!(s.stamina, 56);

        // 4) Equipment hp_regen/mp_regen applies even when in_combat == true (no 54-frame gate).
        s.equipped[0] = Some(jx_item::ItemInstance {
            uid: 1,
            name: "Regen Ring".into(),
            genre: 0,
            count: 1,
            detail: 3,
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
            quality: 1,
            price: 100,
            base_price: 100,
            icon: String::new(),
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: 100,
            max_durability: 100,
            width: 1,
            height: 1,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            magic_times: Vec::new(),
            obj_idx: 0,
            magic: vec![
                jx_item::MagicLine { attr_id: 88, val: 7, param3: 0 }, // lifereplenish_v
                jx_item::MagicLine { attr_id: 0, val: 0, param3: 0 },
                jx_item::MagicLine { attr_id: 92, val: 5, param3: 0 }, // manareplenish_v
            ],
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        s.move_state = MoveState::Stand;
        s.life = 500;
        s.mana = 500;
        assert!(s.tick_regen(true));
        assert_eq!((s.life, s.mana), (507, 505));

        // 5) Dead player never regenerates or revives.
        s.life = 0;
        s.mana = 0;
        s.stamina = 0;
        s.tick_update();
        assert!(!s.tick_regen(false));
        assert_eq!((s.life, s.mana, s.stamina), (0, 0, 0));
    }



    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn steal_uses_physical_hp_loss_and_rounds_down_to_zero_345() {
        let Some(tables) = load_tables() else { return };
        let mut s = CharacterStats::new_wood(&tables);
        s.life_max = 1000;
        s.mana_max = 1000;
        s.stamina_max = 100;
        s.life = 100;
        s.mana = 100;
        s.stamina = 10;
        s.equipped[0] = Some(jx_item::ItemInstance {
            uid: 1,
            name: "Steal Ring".into(),
            genre: 0,
            count: 1,
            detail: 3,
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
            quality: 1,
            price: 100,
            base_price: 100,
            icon: String::new(),
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: 100,
            max_durability: 100,
            width: 1,
            height: 1,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            magic_times: Vec::new(),
            obj_idx: 0,
            magic: vec![
                jx_item::MagicLine { attr_id: 136, val: 5, param3: 0 }, // steal life 5%
                jx_item::MagicLine { attr_id: 0, val: 0, param3: 0 },
                jx_item::MagicLine { attr_id: 137, val: 5, param3: 0 }, // steal mana 5%
                jx_item::MagicLine { attr_id: 0, val: 0, param3: 0 },
                jx_item::MagicLine { attr_id: 138, val: 5, param3: 0 }, // steal stamina 5%
            ],
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });

        // 1) Elemental-only / 0 physical HP loss -> steals 0.
        s.apply_steal(0, 10, 10);
        assert_eq!((s.life, s.mana, s.stamina), (100, 100, 10));

        // 2) Small physical HP loss (10 * 5% = 0.5) -> rounds down to 0 (no forced min 1).
        s.apply_steal(10, 0, 0);
        assert_eq!((s.life, s.mana, s.stamina), (100, 100, 10));

        // 3) Sufficient physical HP loss (40 * 5% = 2).
        s.apply_steal(40, 0, 0);
        assert_eq!((s.life, s.mana, s.stamina), (102, 102, 12));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn skill_dohurt_loads_47_and_lua_override_249_327() {
        let Ok(root) = DataRoot::open("../../data/client") else { return };
        let tables = load_player_tables(&root);
        let s47 = tables.skill_def(47).expect("skill 47");
        assert_eq!(s47.do_hurt, 80, "skill 47 DoHurt in skills.txt");
        let e47 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &[], Some(s47), 47, 100, 1, 0, 1,
        );
        assert_eq!(e47.do_hurt, 80);

        let s249 = tables.skill_def(249).expect("skill 249");
        let e249_lv1 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &[], Some(s249), 249, 100, 1, 0, 1,
        );
        let e249_lv20 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &[], Some(s249), 249, 100, 20, 0, 1,
        );
        assert_eq!(e249_lv1.do_hurt, 10, "skill 249 skill_dohurt lv1");
        assert_eq!(e249_lv20.do_hurt, 60, "skill 249 skill_dohurt lv20");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn abrade_matches_client_abraderate_ini_296() {
        let Some(tables) = load_tables() else { return };
        let mut s = CharacterStats::new_wood(&tables);
        let mk = |uid: u32, dur: i32| jx_item::ItemInstance {
            uid,
            name: format!("eq_{uid}"),
            genre: 0,
            count: 1,
            detail: 2,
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
            price: 100,
            base_price: 100,
            icon: String::new(),
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: dur,
            max_durability: 100,
            width: 1,
            height: 1,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            magic_times: Vec::new(),
            obj_idx: 0,
            magic: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        };

        // Foot (slot 9) must NEVER abrade on Defend (Foot=0 in abraderate.ini).
        s.equipped[9] = Some(mk(9, 10));
        for seed in 0..2000u64 {
            assert!(!s.abrade_equipped(AbradeKind::Defend, seed).0, "Foot must not abrade on Defend");
        }
        assert_eq!(s.equipped[9].as_ref().unwrap().durability, 10);

        // Horse (slot 10) must NOT abrade on Move when unmounted.
        s.equipped[10] = Some(mk(10, 10));
        s.horse = false;
        s.equipped[9] = None;
        for seed in 0..6000u64 {
            assert!(!s.abrade_equipped(AbradeKind::Move, seed).0, "unmounted horse must not abrade");
        }

        // Foot (slot 9) MUST abrade on Move (range 2560).
        s.equipped[9] = Some(mk(9, 10));
        let mut foot_wore = false;
        for seed in 0..20_000u64 {
            if s.abrade_equipped(AbradeKind::Move, seed).0 {
                foot_wore = true;
                break;
            }
        }
        assert!(foot_wore, "Foot must abrade on Move with range 2560");
        assert!(s.equipped[9].as_ref().unwrap().durability < 10);

        // Horse (slot 10) MUST abrade on Move when mounted (range 5120).
        s.equipped[9] = None;
        s.equipped[10] = Some(mk(10, 10));
        s.horse = true;
        let mut horse_wore = false;
        for seed in 0..40_000u64 {
            if s.abrade_equipped(AbradeKind::Move, seed).0 {
                horse_wore = true;
                break;
            }
        }
        assert!(horse_wore, "mounted horse must abrade on Move with range 5120");
        assert!(s.equipped[10].as_ref().unwrap().durability < 10);

        // Defend abrading Head (slot 0) from 1 -> 0 emits broken notice and marks zero durability.
        s.equipped[0] = Some(mk(0, 1));
        let mut broke = false;
        for seed in 0..5000u64 {
            let (ch, notices) = s.abrade_equipped(AbradeKind::Defend, seed);
            if ch {
                assert!(notices.iter().any(|n| n.contains("đã hỏng")));
                broke = true;
                break;
            }
        }
        assert!(broke, "Head must abrade with range 320");
        assert_eq!(s.equipped[0].as_ref().unwrap().durability, 0);
        assert!(s.equipped[0].as_ref().unwrap().is_broken());

        // Indestructible (-1) never abrading.
        let mut ind = mk(2, -1);
        ind.max_durability = 100;
        s.equipped[2] = Some(ind);
        for seed in 0..2000u64 {
            assert!(!s.abrade_equipped(AbradeKind::Attack, seed).0);
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn cold_slow_duration_matches_jx_linux_y_7hc7() {
        assert_eq!(cold_time_from_add_cold_damage_v(0), 0);
        assert_eq!(cold_time_from_add_cold_damage_v(1), 10);
        assert_eq!(cold_time_from_add_cold_damage_v(10), 14);
        assert_eq!(cold_time_from_add_cold_damage_v(70), 38);
        assert_eq!(cold_time_from_add_cold_damage_v(100), 50);
        assert_eq!(cold_time_from_add_cold_damage_v(146), 54);
        assert_eq!(cold_time_from_add_cold_damage_v(315), 54);

        let Ok(root) = DataRoot::open("../../data/server") else {
            return;
        };
        let tables = load_player_tables(&root);
        let Some(s80) = tables.skill_def(80) else { return };
        let Some(s85) = tables.skill_def(85) else { return };

        // Without passive 252 or cold gear, Nga My inner (80) and outer (85) skills have 0 slow frames.
        let ev80_none = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &[], Some(s80), 80, 10, 10, 0, 1,
        );
        let ev85_none = SkillDef::evaluate_skill_damage_with_passives_and_energy(
            &root, Some(&tables), &[], Some(s85), 85, 10, 10, 0, 1,
        );
        assert_eq!(ev80_none.slow_frames, 0, "skill 80 must not slow without 252");
        assert_eq!(ev85_none.slow_frames, 0, "skill 85 must not slow without 252");

        // With passive 252 (Phật Pháp Vô Biên) at levels 1, 10, 20, 30:
        // coldenhance_p = 8, 17, 27, 37; addcolddamage_v time = 38, 54, 54, 54
        let mut expected_inner = Vec::new();
        let mut expected_outer = Vec::new();
        for lv in [1, 10, 20, 30] {
            let learned = [PlayerSkill { id: 252, level: lv, exp: 0 }];
            let ev80 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
                &root, Some(&tables), &learned, Some(s80), 80, 10, 10, 0, 1,
            );
            let ev85 = SkillDef::evaluate_skill_damage_with_passives_and_energy(
                &root, Some(&tables), &learned, Some(s85), 85, 10, 10, 0, 1,
            );
            expected_inner.push(ev80.slow_frames);
            expected_outer.push(ev85.slow_frames);
            assert!(ev80.slow_frames > 0, "skill 80 should slow with 252 lv {lv}");
            assert!(ev85.slow_frames > ev80.slow_frames, "skill 85 outer should include addcolddamage_v time at lv {lv}");
        }
        assert_eq!(expected_inner, vec![8, 17, 27, 37]);
        assert_eq!(expected_outer, vec![46, 71, 81, 91]);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn cell_range_to_scene_px_matches_get_next_npc_round_oqhc() {
        // KMissle::GetNpcSearcher (0x0808bb00) + KRegionSearcher::GetNextNpcRound (0x0810a4c0):
        // full `nRange` cells at 32 px/cell, no `/ 2`.
        assert_eq!(cell_range_to_scene_px(0), 0.0);
        assert_eq!(cell_range_to_scene_px(1), 32.0);
        assert_eq!(cell_range_to_scene_px(2), 64.0);
        assert_eq!(cell_range_to_scene_px(3), 96.0);
        assert_eq!(cell_range_to_scene_px(4), 128.0);

        let Ok(root) = DataRoot::open("../../data/server") else {
            return;
        };
        let tables = load_player_tables(&root);
        if let Some(s82) = tables.skill_def(82) {
            assert_eq!(s82.aoe_cells(), s82.missle_dmg_range);
        }
        if let Some(s91) = tables.skill_def(91) {
            assert_eq!(s91.aoe_cells(), s91.missle_dmg_range);
        }
        if let Some(s380) = tables.skill_def(380) {
            assert_eq!(s380.aoe_cells(), s380.missle_dmg_range);
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn missle_lifecycle_events_match_jx_linux_y_woee() {
        // KSkill::OnMissleEvent (0x081057e0): Start returns None; Fly/Collide/Vanish check flag + id + 1..64 level.
        let Ok(root) = DataRoot::open("../../data/server") else {
            return;
        };
        let tables = load_player_tables(&root);
        let Some(base) = tables.skill_def(141) else {
            return;
        };
        let mut s = base.clone();
        s.event_skill_level = -1;
        s.fly_event = true;
        s.fly_skill_id = 192;
        s.collide_event = true;
        s.collide_skill_id = 329;
        s.vanished_event = true;
        s.vanished_skill_id = 363;

        assert_eq!(s.event_skill_for(MissleEventKind::Start, 10), None);
        assert_eq!(s.event_skill_for(MissleEventKind::Fly, 10), Some((192, 10)));
        assert_eq!(s.event_skill_for(MissleEventKind::Collide, 15), Some((329, 15)));
        assert_eq!(s.event_skill_for(MissleEventKind::Vanish, 20), Some((363, 20)));

        // Out-of-range levels (< 1 or >= 64) are rejected.
        assert_eq!(s.event_skill_for(MissleEventKind::Vanish, 0), None);
        assert_eq!(s.event_skill_for(MissleEventKind::Vanish, 64), None);

        // Explicit EventSkillLevel overrides parent level.
        s.event_skill_level = 5;
        assert_eq!(s.event_skill_for(MissleEventKind::Fly, 20), Some((192, 5)));

        // Disabled event flags return None even when skill IDs are non-zero.
        s.fly_event = false;
        s.collide_event = false;
        s.vanished_event = false;
        assert_eq!(s.event_skill_for(MissleEventKind::Fly, 10), None);
        assert_eq!(s.event_skill_for(MissleEventKind::Collide, 10), None);
        assert_eq!(s.event_skill_for(MissleEventKind::Vanish, 10), None);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn addphysicsmagic_v_requires_physical_damage_and_z_speed_loads_m9vk() {
        let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"))
            .expect("open server DataRoot");
        let tables = load_player_tables(&root);

        // Thúy Yên 114 (Băng Cốt Tuyết Tâm) has cold damage only (no physicsdamage_v),
        // so `addphysicsmagic_v` must NOT be added (`KNpc::CalcPhysicsAttribDamage`, 0x080925f0).
        let mut s114 = tables.skill_def(114).expect("skill 114").clone();
        s114.lvl_settings.retain(|(k, _)| !k.eq_ignore_ascii_case("physicsdamage_v"));
        let base_ev = SkillDef::evaluate_skill_damage(&root, Some(&s114), 114, 100, 20, 42);
        s114.lvl_settings.push(("addphysicsmagic_v".to_string(), "".to_string()));
        let ev_no_phys = SkillDef::evaluate_skill_damage(&root, Some(&s114), 114, 100, 20, 42);
        assert_eq!(ev_no_phys.elem_dmg, base_ev.elem_dmg);

        // Sky-drop / arc missile skills must load exact Zspeed from Missles.txt.
        let s105 = tables.skill_def(105).expect("skill 105");
        let s362 = tables.skill_def(362).expect("skill 362");
        let s45 = tables.skill_def(45).expect("skill 45");
        assert_eq!((s105.missle_height, s105.missle_z_speed, s105.missle_z_acc), (450, 0, 1024));
        assert_eq!((s362.missle_height, s362.missle_z_speed, s362.missle_z_acc), (320, -40960, 1024));
        assert_eq!((s45.missle_height, s45.missle_z_speed, s45.missle_z_acc), (10, 10240, 5120));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn cuiyan_9x_req_level_is_80() {
        let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"))
            .expect("open server DataRoot");
        let tables = load_player_tables(&root);
        for sid in [336u16, 337, 338] {
            let sdef = tables.skill_def(sid).unwrap_or_else(|| panic!("skill {sid}"));
            assert_eq!(sdef.req_level, 80, "skill {sid} ReqLevel must be 80 (SHXT #131)");
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn uses_server_missiles_selects_real_skills_across_ten_sects_252() {
        let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"))
            .expect("open server DataRoot");
        let tables = load_player_tables(&root);

        // Representative SkillStyle=0 missile skills across all 10 SHXT sects (up to 9x):
        // Thiếu Lâm (321), Thiên Vương (none missile 9x — 322/323/325 are SkillStyle=1),
        // Đường Môn (302, 339, 342), Ngũ Độc (353, 355), Nga Mi (328, 380),
        // Thúy Yên (336, 337, 382), Cái Bang (357, 359), Thiên Nhẫn (361, 362),
        // Võ Đang (365, 368, 371), Côn Lôn (372, 375).
        for id in [
            321, // Thiếu Lâm: Vô Tướng Trảm
            302, 339, 342, // Đường Môn
            353, 355, // Ngũ Độc
            328, 380, // Nga Mi
            336, 337, 382, // Thúy Yên
            357, 359, // Cái Bang
            138, 148, 361, 362, // Thiên Nhẫn
            365, 368, 371, // Võ Đang
            372, 375, // Côn Lôn
        ] {
            let sdef = tables.skill_def(id).unwrap_or_else(|| panic!("missing skill {id}"));
            assert!(
                sdef.uses_server_missiles(),
                "skill {id} (style={}, form={}, child={}) should use shared server missiles",
                sdef.skill_style,
                sdef.missles_form,
                sdef.child_skill_id
            );
        }

        // Excluded by `KSkill::Cast` (`0x08105b70`): non-missile SkillStyle (1, 2, 3, 13) and curses.
        assert!(!tables.skill_def(400).unwrap().uses_server_missiles(), "skill 400 has SkillStyle=13");
        assert!(!tables.skill_def(318).unwrap().uses_server_missiles(), "skill 318 is SkillStyle=1 melee (#318)");
        assert!(!tables.skill_def(322).unwrap().uses_server_missiles(), "skill 322 is SkillStyle=1 melee (#318)");
        assert!(!tables.skill_def(160).unwrap().uses_server_missiles(), "passive must be excluded");
        // Curse/debuff keeps its dedicated curse dispatch path.
        let curse = tables.skill_def(67).unwrap();
        assert!(curse.is_curse() && !curse.uses_server_missiles());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn melee_skills_resolve_child_skills_and_missiles_318() {
        let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"))
            .expect("open server DataRoot");
        let tables = load_player_tables(&root);
        let txt = root.read_text(r"\settings\missles.txt").expect("missles.txt");
        let tab = TabFile::parse(&txt);
        let mut by_id: HashMap<i32, (i32, i32, i32)> = HashMap::new();
        for row in 2..=tab.height() {
            let mid = tab.get_int(row, "MissleId", -1);
            if mid >= 0 {
                by_id.insert(
                    mid,
                    (
                        tab.get_int(row, "MoveKind", 0),
                        tab.get_int(row, "Speed", 0),
                        tab.get_int(row, "LifeTime", 0),
                    ),
                );
            }
        }
        // (parent_id, strikes, child_skill_id, expected_missle_id, child_num, child_form)
        let cases: &[(u16, i32, u16, i32, i32, i32)] = &[
            (10, 1, 216, 63, 1, 1),
            (29, 1, 405, 63, 1, 1),
            (30, 2, 219, 63, 1, 1),
            (31, 1, 406, 63, 1, 1),
            (32, 1, 220, 63, 1, 1),
            (34, 1, 404, 63, 1, 1),
            (35, 3, 221, 63, 1, 1),
            (37, 1, 222, 63, 1, 1),
            (40, 1, 224, 63, 1, 1),
            (41, 4, 225, 63, 1, 1),
            (271, 2, 272, 113, 1, 1),
            (318, 2, 317, 134, 1, 1),
            (322, 1, 326, 138, 3, 0),
            (323, 5, 327, 139, 1, 1),
            (324, 1, 407, 140, 1, 1),
            (325, 1, 408, 141, 3, 2),
        ];
        for &(pid, strikes, cid, mid, cnum, cform) in cases {
            let parent = tables.skill_def(pid).unwrap_or_else(|| panic!("missing parent {pid}"));
            assert_eq!(parent.skill_style, 1, "skill {pid} must be SkillStyle=1");
            assert_eq!(parent.child_skill_num, strikes, "skill {pid} strike count");
            let child = parent
                .melee_child_skill(&tables)
                .unwrap_or_else(|| panic!("skill {pid} missing child {cid}"));
            assert_eq!(child.id, cid, "skill {pid} child id");
            assert_eq!(child.child_skill_num, cnum, "child {cid} missile count");
            assert_eq!(child.missles_form, cform, "child {cid} form");
            assert_eq!(child.child_skill_id, mid, "child {cid} missile id");
            let expected = by_id[&mid];
            assert_eq!(
                (parent.missle_move_kind, parent.missle_speed, parent.missle_life_time),
                expected,
                "parent {pid} preview missile must come from child {cid} (M{mid})"
            );
            assert!(!parent.uses_server_missiles(), "SkillStyle=1 {pid} must use melee dispatch");
        }
        // Child 326 must NOT inherit parent 322's `attackrating_p`.
        let s322 = tables.skill_def(322).unwrap();
        let s326 = tables.skill_def(326).unwrap();
        assert!(s322.lvl_settings.iter().any(|(k, _)| k.eq_ignore_ascii_case("attackrating_p")));
        assert!(!s326.lvl_settings.iter().any(|(k, _)| k.eq_ignore_ascii_case("attackrating_p")));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn can_cast_target_matrix_and_weapon_horse_gates_249() {
        let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"))
            .expect("open server DataRoot");
        let tables = load_player_tables(&root);
        let base = tables.skill_def(339).expect("skill 339").clone();

        // 1. TargetOnly + !TargetSelf rejects coordinate casts; TargetSelf rewrites Coord -> Self_.
        let mut s = base.clone();
        s.target_self = false;
        s.target_only = true;
        assert_eq!(s.check_target(SkillTarget::Coord), Err(TargetCheckError::TargetOnly));
        s.target_only = false;
        assert_eq!(s.check_target(SkillTarget::Coord), Ok(SkillTarget::Coord));
        s.target_self = true;
        assert_eq!(
            s.check_target(SkillTarget::Coord),
            Ok(SkillTarget::Entity {
                is_player: true,
                is_dialoger: false,
                relation: SkillRelation::Self_,
            })
        );

        // 2. TargetNoNpc blocks non-player NPCs but allows players.
        let mut s = base.clone();
        s.target_self = false;
        s.target_enemy = true;
        s.target_no_npc = true;
        assert_eq!(
            s.check_target(SkillTarget::Entity {
                is_player: false,
                is_dialoger: false,
                relation: SkillRelation::Enemy,
            }),
            Err(TargetCheckError::TargetNoNpc)
        );
        assert!(s
            .check_target(SkillTarget::Entity {
                is_player: true,
                is_dialoger: false,
                relation: SkillRelation::Enemy,
            })
            .is_ok());

        // 3. Ally / Dialoger / Neutral (`TargetOther`).
        let mut s = base.clone();
        s.target_self = false;
        s.target_enemy = false;
        s.target_ally = true;
        s.target_other = false;
        assert!(s
            .check_target(SkillTarget::Entity {
                is_player: true,
                is_dialoger: false,
                relation: SkillRelation::Ally,
            })
            .is_ok());
        assert_eq!(
            s.check_target(SkillTarget::Entity {
                is_player: false,
                is_dialoger: true,
                relation: SkillRelation::Ally,
            }),
            Err(TargetCheckError::InvalidTarget)
        );
        assert_eq!(
            s.check_target(SkillTarget::Entity {
                is_player: true,
                is_dialoger: false,
                relation: SkillRelation::None,
            }),
            Err(TargetCheckError::InvalidTarget)
        );
        s.target_other = true;
        assert!(s
            .check_target(SkillTarget::Entity {
                is_player: true,
                is_dialoger: false,
                relation: SkillRelation::None,
            })
            .is_ok());

        // 4. HorseLimit (0 any, 1 forbid mounted, 2 require mounted, other rejected).
        let mut s = base.clone();
        s.horse_limit = 0;
        assert!(s.check_horse(false).is_ok() && s.check_horse(true).is_ok());
        s.horse_limit = 1;
        assert!(s.check_horse(false).is_ok() && s.check_horse(true).is_err());
        s.horse_limit = 2;
        assert!(s.check_horse(false).is_err() && s.check_horse(true).is_ok());
        s.horse_limit = 9;
        assert!(s.check_horse(false).is_err() && s.check_horse(true).is_err());

        // 5. Range check bitmask (`KSkill::CanCastSkill` `0x08101010`).
        let mut s = base.clone();
        s.skill_style = 0;
        s.missles_form = 0;
        assert!(s.checks_cast_range(false));
        s.missles_form = 1;
        s.target_only = false;
        assert!(!s.checks_cast_range(true));
        s.target_only = true;
        assert!(s.checks_cast_range(true) && !s.checks_cast_range(false));
        s.missles_form = 3;
        s.param1 = 0;
        assert!(!s.checks_cast_range(false));
        s.param1 = 1;
        assert!(s.checks_cast_range(false));
        s.skill_style = 2;
        assert!(s.checks_cast_range(false));
        s.skill_style = 3;
        assert!(!s.checks_cast_range(true));

        // 6. Real Skills.txt loads `TargetOnly` / `TargetNoNpc` flags.
        let target_only_count = tables.skills.values().filter(|sk| sk.target_only).count();
        let target_no_npc_count = tables.skills.values().filter(|sk| sk.target_no_npc).count();
        assert!(target_only_count > 100, "expected >100 TargetOnly rows, got {target_only_count}");
        assert!(target_no_npc_count >= 1, "expected >=1 TargetNoNpc row, got {target_no_npc_count}");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn fire_inner_145_and_outer_361_levels_1_10_20_300() {
        let root = DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"))
            .expect("open server DataRoot");
        let tables = load_player_tables(&root);
        let s145 = tables.skill_def(145).expect("skill 145 (Đơn Chỉ Liệt Diệm)");
        let s361 = tables.skill_def(361).expect("skill 361 (Vân Long Kích)");
        assert!(!s145.is_physical, "145 must be inner (bIsPhysical == 0)");
        assert!(s361.is_physical, "361 must be outer (bIsPhysical != 0)");

        let mut prev_145 = 0;
        let mut prev_361 = 0;
        for lv in [1, 10, 20] {
            let ev145 = SkillDef::evaluate_skill_damage_with_passives_and_weapon(
                &root,
                Some(&tables),
                &[],
                Some(s145),
                145,
                100,
                lv,
                200, // energy -> GetEngergyDamage() > 0
                Some(-1),
                42,
            );
            assert_eq!(ev145.elem, Some(SkillElement::Fire), "145 Lv.{lv} must be Fire");
            assert!(!ev145.is_outer, "145 Lv.{lv} must be inner");
            assert!(ev145.fire_max > 0, "145 Lv.{lv} must have firedamage_v > 0");
            assert!(ev145.elem_dmg > prev_145, "145 fire dmg must scale up at Lv.{lv}");
            prev_145 = ev145.elem_dmg;

            // `fireenhance_p` boosts `fire_max` only (`KNpc::CalcFireAttribDamage` 0x08092c10).
            let mut enhanced = ev145.clone();
            let mut stats = CharacterStats::new_wood(&tables);
            stats.equipped[2] = Some(ItemInstance {
                uid: 9901,
                name: "Fire Enhance Staff".into(),
                genre: 0,
                detail: 0,
                particular: 3,
                series: 3,
                level: 1,
                req_level: 1,
                req_str: 0,
                req_dex: 0,
                req_vit: 0,
                req_eng: 0,
                req_series: None,
                req_sex: None,
                req_faction: None,
                quality: 1,
                price: 100,
                count: 1,
                min_dmg: 5,
                max_dmg: 10,
                defense: 0,
                attack_rating_pct: 0,
                durability: 30,
                max_durability: 30,
                width: 1,
                height: 3,
                grid_tab: 0,
                gold_id: 0,
                ma_levels: [0; 6],
                gold_set_id: 0,
                gold_set_total: 0,
                magic_level_sum: 0,
                base_price: 0,
                grid_x: 0,
                grid_y: 0,
                obj_idx: 0,
                icon: String::new(),
                magic: vec![jx_item::MagicLine { attr_id: 170, val: 50, param3: 0 }],
                magic_times: Vec::new(),
                forbit_sell: false,
                stack: jx_item::StackRule::NONE,
            });
            stats.snapshot_equip_elem_damage(&mut enhanced);
            assert_eq!(enhanced.elem_dmg, ev145.elem_dmg + 50, "145 Lv.{lv} adds in_fire_dmg when fire_max > 0");

            // Outer 361 (Vân Long Kích): must NOT receive `in_fire_dmg` (170).
            let ev361 = SkillDef::evaluate_skill_damage_with_passives_and_weapon(
                &root,
                Some(&tables),
                &[],
                Some(s361),
                361,
                100,
                lv,
                200,
                Some(3),
                42,
            );
            assert!(ev361.is_outer, "361 Lv.{lv} must be outer");
            assert!(ev361.phys_dmg + ev361.elem_dmg > prev_361, "361 total dmg must scale up at Lv.{lv}");
            prev_361 = ev361.phys_dmg + ev361.elem_dmg;
            let mut ev361_enh = ev361.clone();
            stats.snapshot_equip_elem_damage(&mut ev361_enh);
            assert_eq!(ev361_enh.elem_dmg, ev361.elem_dmg, "outer 361 Lv.{lv} must ignore inner fireenhance line 170");
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn skill_fatallystrike_p_loads_and_stacks_with_equipment() {
        let Some(root) = DataRoot::open("data/server").ok() else {
            return;
        };
        let tables = load_player_tables(&root);
        let s148 = tables.skill_def(148).expect("skill 148 Ma Diệm Thất Sát");
        let ev1 = SkillDef::evaluate_skill_damage_with_passives_and_weapon(
            &root,
            Some(&tables),
            &[],
            Some(s148),
            148,
            100,
            1,
            200,
            None,
            42,
        );
        let ev20 = SkillDef::evaluate_skill_damage_with_passives_and_weapon(
            &root,
            Some(&tables),
            &[],
            Some(s148),
            148,
            100,
            20,
            200,
            None,
            42,
        );
        assert_eq!(ev1.fatally_strike_pct, 12, "148 Lv.1 fatallystrike_p");
        assert_eq!(ev20.fatally_strike_pct, 50, "148 Lv.20 fatallystrike_p");

        // Stacks with equipment line `152` (`magic_fatallystrikeenhance_p`).
        let mut stats = CharacterStats::new_wood(&tables);
        stats.equipped[0] = Some(ItemInstance {
            uid: 9902,
            name: "Fatal Strike Hat".into(),
            genre: 0,
            detail: 7,
            particular: 0,
            series: 3,
            level: 1,
            req_level: 1,
            req_str: 0,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_sex: None,
            req_faction: None,
            quality: 1,
            price: 100,
            count: 1,
            min_dmg: 0,
            max_dmg: 0,
            defense: 0,
            attack_rating_pct: 0,
            durability: 30,
            max_durability: 30,
            width: 2,
            height: 2,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            grid_x: 0,
            grid_y: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![jx_item::MagicLine { attr_id: 152, val: 8, param3: 0 }],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        let mut stacked = ev20.clone();
        stats.snapshot_equip_elem_damage(&mut stacked);
        assert_eq!(stacked.fatally_strike_pct, 58, "skill 50% + equip 8% = 58%");
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn all_six_tangmen_traps_including_343_are_recognized_326() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);
        for (trap_id, child_id, expected_mid) in [
            (303u16, 304u16, 127i32),
            (343, 344, 153),
            (345, 346, 155),
            (347, 348, 157),
            (349, 350, 159),
            (351, 352, 161),
        ] {
            assert!(tables.is_trap_skill(trap_id), "trap {trap_id} must be recognized");
            let d = tables.skill_def(trap_id).expect("trap def");
            assert_eq!(d.missles_form, 7);
            assert_eq!(d.child_skill_id, expected_mid);
            assert_eq!(d.collide_skill_id, child_id);
            let cd = tables.skill_def(child_id).expect("trap child def");
            assert_eq!(cd.missles_form, 6);
            assert_eq!(cd.child_skill_num, 4);
        }
    }

    #[test]
    fn add_magic_attribute_event_overrides_match_jx_linux_y_783() {
        let dir = std::env::temp_dir().join(format!("jx-783-ev-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("script/skill")).unwrap();
        std::fs::write(
            dir.join("script/skill/ev783.lua"),
            r#"
function GetSkillLevelData(name, data, level)
    if name == "skill_eventskilllevel" then return "0,0,0" end
    if name == "skill_collideevent" then return "0,0,0" end
    if name == "skill_flyevent" then return "-1,5,0" end
    if name == "skill_vanishedevent" then return "1,0,389" end
    return "0,0,0"
end
"#,
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("settings")).unwrap();
        std::fs::write(
            dir.join("settings/skills.txt"),
            "SkillName\tProperty\tSkillId\tLvlSetScript\tLvlSetting1\tLvlSetting2\tLvlSetting3\tLvlSetting4\tEventSkillLevel\tCollideEvent\tCollidSkillId\tFlyEvent\tFlySkillId\tVanishedEvent\tVanishedSkillId\n\
             Test783\tTest\t999\t\\script\\skill\\ev783.lua\tskill_eventskilllevel\tskill_collideevent\tskill_flyevent\tskill_vanishedevent\t12\t1\t111\t1\t222\t0\t0\n",
        )
        .unwrap();
        let root = DataRoot::open(&dir).unwrap();
        let tables = load_player_tables(&root);
        let s = tables.skill_def(999).expect("skill 999");
        assert_eq!(s.event_skill_level, 12);
        assert!(s.collide_event && s.collide_skill_id == 111);
        assert!(s.fly_event && s.fly_skill_id == 222);
        assert!(!s.vanished_event && s.vanished_skill_id == 0);

        let r = s.resolved_at_level(&root, 10);
        assert_eq!(r.event_skill_level, 0, "v1=0 must overwrite stale event_skill_level");
        assert!(!r.collide_event, "v1=0 must disable collide_event");
        assert_eq!(r.collide_skill_id, 0, "v3=0 must clear stale collide_skill_id");
        assert!(!r.fly_event, "v1=-1 must disable fly_event (0 < v1)");
        assert_eq!(r.fly_event_time, 5);
        assert_eq!(r.fly_skill_id, 0, "v3=0 must clear stale fly_skill_id");
        assert!(r.vanished_event);
        assert_eq!(r.vanished_skill_id, 389);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn emei_child_skills_243_329_331_match_spec_107() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);

        // 82 -> 243 always at level 1
        let s82 = tables.skill_def(82).expect("skill 82").resolved_at_level(&root, 15);
        assert_eq!(s82.start_event_skill_for(15), Some((243, 1)));

        // 328 -> 329 off at level 10, on at level 11 and 20 (same level as parent)
        let s328_10 = tables.skill_def(328).expect("skill 328").resolved_at_level(&root, 10);
        let s328_11 = tables.skill_def(328).expect("skill 328").resolved_at_level(&root, 11);
        let s328_20 = tables.skill_def(328).expect("skill 328").resolved_at_level(&root, 20);
        assert_eq!(s328_10.start_event_skill_for(10), None);
        assert_eq!(s328_11.start_event_skill_for(11), Some((329, 11)));
        assert_eq!(s328_20.start_event_skill_for(20), Some((329, 20)));

        // 380 -> 331 off at level 10, on at level 11 and 20 (same level as parent)
        let s380_10 = tables.skill_def(380).expect("skill 380").resolved_at_level(&root, 10);
        let s380_11 = tables.skill_def(380).expect("skill 380").resolved_at_level(&root, 11);
        let s380_20 = tables.skill_def(380).expect("skill 380").resolved_at_level(&root, 20);
        assert_eq!(s380_10.start_event_skill_for(10), None);
        assert_eq!(s380_11.start_event_skill_for(11), Some((331, 11)));
        assert_eq!(s380_20.start_event_skill_for(20), Some((331, 20)));

        // 331 missile count: 1 at lv 11, 2 at lv 15, 3 at lv 20
        let s331 = tables.skill_def(331).expect("skill 331");
        assert_eq!(s331.resolved_at_level(&root, 11).child_skill_num, 1);
        assert_eq!(s331.resolved_at_level(&root, 15).child_skill_num, 2);
        assert_eq!(s331.resolved_at_level(&root, 20).child_skill_num, 3);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn kunlun_zone_skills_179_182_375_and_collide_387_340() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);

        for (sid, expect_side, expect_gen, expect_gen_data) in [
            (179u16, 1i32, 0i32, 0i32),
            (182, 4, 3, 5),
            (375, 4, 3, 5),
            (387, 1, 0, 0),
        ] {
            let d = tables.skill_def(sid).unwrap_or_else(|| panic!("missing skill {sid}"));
            assert!(d.uses_server_missiles(), "skill {sid} must use server missiles");
            assert_eq!(d.missles_form, 6, "skill {sid} must be MisslesForm=6 (CastZone)");
            assert_eq!(d.child_skill_num, expect_side, "skill {sid} grid side");
            assert_eq!(d.msls_generate, expect_gen, "skill {sid} MslsGenerate");
            assert_eq!(d.msls_generate_data, expect_gen_data, "skill {sid} MslsGenerateData");
        }

        // 375 -> 387 CollideEvent: off at lv 10, on at lv 11 and 20 with parent level
        let s375 = tables.skill_def(375).expect("skill 375");
        assert_eq!(
            s375.resolved_at_level(&root, 10).event_skill_for(MissleEventKind::Collide, 10),
            None
        );
        assert_eq!(
            s375.resolved_at_level(&root, 11).event_skill_for(MissleEventKind::Collide, 11),
            Some((387, 11))
        );
        assert_eq!(
            s375.resolved_at_level(&root, 20).event_skill_for(MissleEventKind::Collide, 20),
            Some((387, 20))
        );
    }


    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn shaolin_at_firer_skills_11_14_20_319_and_child_22_319() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);

        for (sid, expect_mid, expect_wait, expect_ar) in [
            (11u16, 86i32, 0i32, true),
            (14, 66, 5, false),
            (20, 77, 5, false),
            (319, 135, 5, true),
        ] {
            let d = tables.skill_def(sid).unwrap_or_else(|| panic!("missing skill {sid}"));
            assert!(d.uses_server_missiles(), "skill {sid} must use server missiles");
            assert_eq!(d.missles_form, 7, "skill {sid} must be MisslesForm=7 (AtFirer)");
            assert_eq!(d.child_skill_id, expect_mid, "skill {sid} ChildSkillId");
            assert_eq!(d.wait_time, expect_wait, "skill {sid} WaitTime");
            assert_eq!(d.is_use_ar, expect_ar, "skill {sid} IsUseAR");
        }

        // 20 -> 22 always at level 1 (32 visual ring missiles)
        let s20 = tables.skill_def(20).expect("skill 20").resolved_at_level(&root, 20);
        assert_eq!(s20.start_event_skill_for(20), Some((22, 1)));
        let s22 = tables.skill_def(22).expect("skill 22");
        assert_eq!(s22.missles_form, 3);
        assert_eq!(s22.child_skill_num, 32);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn wudu_zone_skills_71_353_vanished_354_and_orbit_384_331() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);

        for (sid, expect_form, expect_mid) in [
            (71u16, 6i32, 33i32),
            (353, 6, 163),
            (354, 0, 164),
            (384, 7, 190),
        ] {
            let d = tables.skill_def(sid).unwrap_or_else(|| panic!("missing skill {sid}"));
            assert!(d.uses_server_missiles(), "skill {sid} must use server missiles");
            assert_eq!(d.missles_form, expect_form, "skill {sid} MisslesForm");
            assert_eq!(d.child_skill_id, expect_mid, "skill {sid} ChildSkillId");
        }

        // 353 -> 354 VanishedEvent: off at lv 10, on at lv 11 and 20 with parent level
        let s353 = tables.skill_def(353).expect("skill 353");
        assert_eq!(
            s353.resolved_at_level(&root, 10).event_skill_for(MissleEventKind::Vanish, 10),
            None
        );
        assert_eq!(
            s353.resolved_at_level(&root, 11).event_skill_for(MissleEventKind::Vanish, 11),
            Some((354, 11))
        );
        assert_eq!(
            s353.resolved_at_level(&root, 20).event_skill_for(MissleEventKind::Vanish, 20),
            Some((354, 20))
        );
    }

    #[test]
    fn issue_302_detect_element_uses_attrs_not_skill_id() {
        // Skill ID 153 (traditionally lightning) with NO element attributes must return None.
        let empty = HashMap::new();
        assert_eq!(SkillDef::detect_element_from_attrs(&empty, 153), None);
        assert_eq!(SkillDef::detect_element_from_attrs(&empty, 63), None);
        assert_eq!(SkillDef::detect_element_from_attrs(&empty, 116), None);

        // Missing SkillDef must not guess element from skill ID either.
        let root = DataRoot::open(std::env::temp_dir()).expect("open temp DataRoot");
        let ev = SkillDef::evaluate_skill_damage(&root, None, 63, 40, 5, 1);
        assert_eq!(ev.elem, None);
        assert_eq!(ev.elem_dmg, 0);
        assert_eq!(ev.phys_dmg, 40 + 5 * 8);
        assert_eq!(ev.stun_pct, 0);
        assert_eq!(ev.stun_frames, 0);

        // Attribute-driven detection still works regardless of skill ID.
        let mut attrs = HashMap::new();
        attrs.insert("poisondamage_v".to_string(), (10, 50, 10));
        assert_eq!(SkillDef::detect_element_from_attrs(&attrs, 9999), Some(SkillElement::Poison));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn base_damage_and_attack_rating_match_jx_linux_y_268() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);
        let mut st = CharacterStats::new_wood(&tables);
        st.strength = 27; // 27 / 5 = 5 (no +1)
        st.dexterity = 20; // AR = 20*4 - 28 = 52
        assert_eq!(st.damage_min(), 5);
        assert_eq!(st.damage_max(), 5);
        assert_eq!(st.attack_rating(), 52);

        // Melee weapon with non-divisible % scaling: (11 + 2) * (100 + 15) / 100 = 1495 / 100 = 14 (trunc, NOT 15)
        st.equipped[2] = Some(jx_item::ItemInstance {
            uid: 9101,
            name: "test blade".into(),
            genre: 0,
            count: 1,
            detail: 0,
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
            quality: 1,
            price: 100,
            icon: String::new(),
            obj_idx: 0,
            min_dmg: 11,
            max_dmg: 17,
            defense: 0,
            attack_rating_pct: 0,
            durability: 10,
            max_durability: 10,
            width: 1,
            height: 2,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: vec![
                jx_item::MagicLine { attr_id: 121, val: 2, param3: 0 },
                jx_item::MagicLine { attr_id: 126, val: 15, param3: 6 },
                jx_item::MagicLine { attr_id: 166, val: 13, param3: 0 },
                jx_item::MagicLine { attr_id: 167, val: 25, param3: 0 },
            ],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        });
        // Full gold set (1/1) activates all 4 magic lines without needing extra armor pieces.
        if let Some(w) = st.equipped[2].as_mut() {
            w.gold_id = 1;
            w.gold_set_id = 1;
            w.gold_set_total = 1;
        }
        // `KItemList::GetWeaponDamage` (`0x08077d70`) + `KPlayer::SetNpcPhysicsDamage` (`0x080c38a0`):
        // `damage_min/max` hold `Str/5 + weapon_dmg + attr_121` WITHOUT multiplying by attr 126 (`addphysicsdamage_p`).
        assert_eq!(st.damage_min(), 5 + 11 + 2);
        assert_eq!(st.damage_max(), 5 + 17 + 2);
        // `addphysicsdamage_p` (attr 126, val=15) applies linearly to the full base (including Str/5),
        // truncating toward zero: 18 + (18 * 15) / 100 = 20, 24 + (24 * 15) / 100 = 27.
        assert_eq!(st.compute_equip_bonuses().dmg_pct, 15);
        assert_eq!(st.display_damage_min(), 18 + (18 * 15) / 100);
        assert_eq!(st.display_damage_max(), 24 + (24 * 15) / 100);
        let basic_ev = st.eval_skill_hit(&root, &tables, None, 53, st.damage_min(), 1, 0);
        assert_eq!(basic_ev.phys_dmg, 20);
        // AR = (52 + 13) * 125 / 100 = 8125 / 100 = 81
        assert_eq!(st.attack_rating(), 81);

        // Broken weapon does not contribute dmg or ranged scaling
        if let Some(w) = st.equipped[2].as_mut() {
            w.detail = 1;
            w.durability = 0;
        }
        assert!(!st.has_ranged_weapon());
        assert_eq!(st.damage_min(), 5);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn skill_cost_types_boundaries_and_lua_eval_248() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);

        // Skill 210 (Khinh công): SkillCostType = 1 (Stamina), CostValue = 50
        let s210 = tables.skill_def(210).expect("skill 210");
        assert_eq!(s210.skill_cost_type, 1);
        assert_eq!(s210.cost_value, 50);
        assert_eq!(s210.skill_cost_at_level(&root, 1), (1, 50));

        // Skill 32 (Vô Tâm Trảm, Thiên Vương): SkillCostType = 2 (Life)
        let s32 = tables.skill_def(32).expect("skill 32");
        assert_eq!(s32.skill_cost_type, 2);
        let (t1, c1) = s32.skill_cost_at_level(&root, 1);
        let (t10, c10) = s32.skill_cost_at_level(&root, 10);
        let (t20, c20) = s32.skill_cost_at_level(&root, 20);
        assert_eq!((t1, t10, t20), (2, 2, 2));
        assert!(c1 >= 0 && c10 >= c1 && c20 >= c10);

        // Skill 17 has duplicate `skill_cost_v` entries in skills.txt; evaluates cleanly (last wins)
        let s17 = tables.skill_def(17).expect("skill 17");
        let (t17, c17) = s17.skill_cost_at_level(&root, 1);
        assert_eq!(t17, 0);
        assert!(c17 >= 0);

        // KNpc::Cost boundary checks: `<` fails without deducting, `==` and `>` succeed, `0` succeeds
        let mut st = CharacterStats::new_wood(&tables);
        st.mana = 49;
        assert!(!st.try_pay_skill_cost(0, 50));
        assert_eq!(st.mana, 49);
        st.mana = 50;
        assert!(st.try_pay_skill_cost(0, 50));
        assert_eq!(st.mana, 0);
        assert!(st.try_pay_skill_cost(0, 0));
        assert_eq!(st.mana, 0);

        st.stamina = 49;
        assert!(!st.try_pay_skill_cost(1, 50));
        assert_eq!(st.stamina, 49);
        st.stamina = 50;
        assert!(st.try_pay_skill_cost(1, 50));
        assert_eq!(st.stamina, 0);

        st.life = 19;
        assert!(!st.try_pay_skill_cost(2, 20));
        assert_eq!(st.life, 19);
        st.life = 25;
        assert!(st.try_pay_skill_cost(2, 20));
        assert_eq!(st.life, 5);

        // Invalid cost type always fails without deducting
        assert!(!st.try_pay_skill_cost(9, 1));
        assert_eq!(st.life, 5);
        assert_eq!(CharacterStats::skill_cost_fail_code(0), "no_mana");
        assert_eq!(CharacterStats::skill_cost_fail_code(1), "no_stamina");
        assert_eq!(CharacterStats::skill_cost_fail_code(2), "no_hp");
        assert_eq!(CharacterStats::skill_cost_fail_code(9), "invalid_cost_type");
    }


    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn equip_requirements_all_eight_types_and_bag_store_287() {
        let root = DataRoot::open(std::path::Path::new("../../data/client")).expect("data/client");
        let tables = load_player_tables(&root);
        let catalog = crate::item::load_item_catalog(&root);

        // Client templates load req_str, req_series (type 37 = 4 Thổ in armor.txt), req_faction (type 39 = 6 in armor.txt) and req_sex (0 = Male)
        assert!(catalog.templates.iter().any(|t| t.req_str > 0), "expected req_str > 0");
        assert!(catalog.templates.iter().any(|t| t.req_series == Some(4)), "expected req_series = Some(4) Tho");
        assert!(catalog.templates.iter().any(|t| t.req_faction == Some(6)), "expected req_faction = Some(6)");
        assert!(catalog.templates.iter().any(|t| t.req_sex == Some(0)), "expected req_sex = Some(0) Male");

        let mut st = CharacterStats::new_wood(&tables);
        st.level = 50;
        st.series = 0; // Kim
        st.sex = 0; // Male
        st.faction = "shaolin".to_string(); // 0
        st.strength = 40;
        st.dexterity = 30;
        st.vitality = 25;
        st.energy = 20;

        let mut item = jx_item::ItemInstance {
            uid: 9001,
            name: "test".to_string(),
            genre: 0,
            count: 1,
            detail: 2,
            particular: 0,
            series: 0,
            level: 1,
            req_level: 50,
            req_sex: Some(0),
            req_str: 40,
            req_dex: 30,
            req_vit: 25,
            req_eng: 20,
            req_series: Some(0),
            req_faction: Some(0),
            quality: 0,
            price: 100,
            icon: String::new(),
            obj_idx: 0,
            min_dmg: 0,
            max_dmg: 0,
            defense: 10,
            attack_rating_pct: 0,
            durability: 10,
            max_durability: 10,
            width: 2,
            height: 2,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            magic: Vec::new(),
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        };
        assert_eq!(st.check_equip_requirements(&item, &shxt_faction_table()), Ok(()));

        // Vitality below threshold
        item.req_vit = 26;
        assert_eq!(st.check_equip_requirements(&item, &shxt_faction_table()), Err("req_vit"));
        item.req_vit = 25;

        // Energy below threshold
        item.req_eng = 21;
        assert_eq!(st.check_equip_requirements(&item, &shxt_faction_table()), Err("req_eng"));
        item.req_eng = 20;

        // Series mismatch (0 is Kim; 1 is Mộc)
        item.req_series = Some(1);
        assert_eq!(st.check_equip_requirements(&item, &shxt_faction_table()), Err("req_series"));
        item.req_series = Some(0);

        // Failed equip from bag leaves bag & equipped unchanged
        item.req_vit = 99;
        st.bag.push(item.clone());
        assert_eq!(st.equip_from_bag(9001, &tables), Err("req_vit"));
        assert_eq!(st.bag.len(), 1);
        assert!(st.equipped[2].is_none());

        // Failed equip from store_box leaves store_box & equipped unchanged
        st.bag.clear();
        st.store_box.push(item);
        assert_eq!(st.equip_from_store_box(9001, None, &tables), Err("req_vit"));
        assert_eq!(st.store_box.len(), 1);
        assert!(st.equipped[2].is_none());
    }

    #[test]
    fn set_mate_name_truncates_safely_to_31_bytes_362() {
        let root = DataRoot::open(std::env::temp_dir()).unwrap();
        let tables = load_player_tables(&root);
        let mut st = CharacterStats::new_wood(&tables);
        st.set_mate_name("abcdefghij1234567890ABCDEFGHIJ12345");
        assert_eq!(st.mate_name.len(), 31);
        assert_eq!(st.mate_name, "abcdefghij1234567890ABCDEFGHIJ1");

        // Multi-byte UTF-8 never splits mid-codepoint.
        let vn = "NguyễnThịThuýKiềuVũTrangHoà";
        assert!(vn.len() > MAX_MATE_NAME_BYTES);
        st.set_mate_name(vn);
        assert!(st.mate_name.len() <= MAX_MATE_NAME_BYTES);
        assert!(vn.starts_with(&st.mate_name));

        st.set_mate_name("");
        assert_eq!(st.mate_name, "");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn rollback_skill_preserves_weapon_and_exp_skills_and_clears_bonuses_845() {
        let Some(tables) = load_tables() else { return };
        let mut st = CharacterStats::new_for_series(0, 0, &tables);
        st.set_level(90, &tables);

        // Verify `Skills.txt` metadata for basic weapon attacks and 9x IsExpSkill.
        assert!(tables.skill_def(1).is_some_and(|d| d.weapon_skill));
        assert!(tables.skill_def(53).is_some_and(|d| d.weapon_skill));
        assert!(tables.skill_def(318).is_some_and(|d| d.is_exp_skill && !d.weapon_skill));
        assert!(tables.skill_def(14).is_some_and(|d| !d.is_exp_skill && !d.weapon_skill));

        st.learn_magic(14, 15);  // Hàng Long Bất Vũ (active non-exp)
        st.learn_magic(10, 12);  // Kim Cang Phục Ma (active non-exp)
        st.learn_magic(20, 10);  // Sư Tử Hống / passive/buff skill
        st.learn_magic(318, 18); // Đạt Ma Độ Giang (9x IsExpSkill)
        if let Some(sk) = st.skills.iter_mut().find(|s| s.id == 318) {
            sk.exp = 77_777;
        }
        // Attach skill-derived timed state + aura bonus + passive bonus + item buff (440 Tiên Thảo Lộ).
        st.apply_skill_state(20, 10, 1800);
        st.apply_skill_state(440, 1, 3600);
        st.set_aura_bonus(20, AuraStateBonus { add_def: 150, life_max_pct: 20, ..Default::default() });
        st.passive_bonuses.push((10, 12, AuraStateBonus { rphy: 15, ..Default::default() }));
        st.recalc_equip_bonuses(&tables);
        let hp_with_buff = st.life_max;

        let refunded = st.reset_skill_levels(&tables);
        // Only non-weapon, non-exp skills (14 + 10 + 20 = 15 + 12 + 10 = 37) are refunded.
        assert_eq!(refunded, 37);
        assert_eq!(st.have_magic(14), 0);
        assert_eq!(st.have_magic(10), 0);
        assert_eq!(st.have_magic(20), 0);
        // Basic weapon skills stay untouched.
        assert_eq!(st.have_magic(1), 1);
        assert_eq!(st.have_magic(53), 1);
        // 9x IsExpSkill preserves BOTH level and exp!
        let sk9x = st.skills.iter().find(|s| s.id == 318).expect("318 learned");
        assert_eq!(sk9x.level, 18);
        assert_eq!(sk9x.exp, 77_777);
        // Skill-derived states/auras/passives cleared; item buff 440 preserved.
        assert!(!st.has_skill_state(20));
        assert!(st.has_skill_state(440));
        assert!(st.aura_bonuses.is_empty());
        assert!(st.passive_bonuses.is_empty());
        assert!(st.life_max < hp_with_buff, "aura life_max_pct must be removed on reset");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn adjust_stat_delta_deactivates_unmet_gear_and_conserves_points_845() {
        let Some(tables) = load_tables() else { return };
        let mut st = CharacterStats::new_for_series(0, 0, &tables);
        st.set_level(80, &tables);
        let total_attr = |s: &CharacterStats| s.strength + s.dexterity + s.vitality + s.energy + s.attr_points;
        let expected_total = total_attr(&st);

        // Allocate Str to 120 so heavy weapon & armor meet req_str.
        st.add_stat(StatKind::Strength, 85, &tables).unwrap(); // 35 + 85 = 120
        assert_eq!(total_attr(&st), expected_total);

        let mut weapon = jx_item::ItemInstance {
            uid: 1001,
            name: "Đại Đao".into(),
            genre: ITEM_GENRE_EQUIP,
            count: 1,
            detail: 0,
            particular: 1,
            series: 0,
            level: 6,
            req_level: 50,
            req_sex: None,
            req_str: 100,
            req_dex: 0,
            req_vit: 0,
            req_eng: 0,
            req_series: None,
            req_faction: None,
            quality: 1,
            min_dmg: 40,
            max_dmg: 80,
            defense: 0,
            attack_rating_pct: 0,
            durability: 100,
            max_durability: 100,
            width: 1,
            height: 3,
            grid_x: 0,
            grid_y: 0,
            grid_tab: 0,
            gold_id: 0,
            ma_levels: [0; 6],
            gold_set_id: 0,
            gold_set_total: 0,
            magic_level_sum: 0,
            base_price: 0,
            price: 0,
            obj_idx: 0,
            icon: String::new(),
            magic: vec![jx_item::MagicLine { attr_id: 85, val: 200, param3: 0 }],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        };
        // Ring giving +20 Str with req_str = 0 (enables stat-chain testing).
        let mut ring = weapon.clone();
        ring.uid = 1002;
        ring.name = "Giới Chỉ Lực".into();
        ring.detail = 3;
        ring.particular = 0;
        ring.req_str = 0;
        ring.min_dmg = 0;
        ring.max_dmg = 0;
        ring.magic = vec![jx_item::MagicLine { attr_id: 97, val: 20, param3: 0 }];

        // Self-bootstrapping armor: req_str = 60 and grants +30 Str itself.
        let mut self_boot = weapon.clone();
        self_boot.uid = 1003;
        self_boot.name = "Giáp Tự Kích".into();
        self_boot.detail = 2;
        self_boot.particular = 0;
        self_boot.req_str = 60;
        self_boot.min_dmg = 0;
        self_boot.max_dmg = 0;
        self_boot.defense = 120;
        self_boot.magic = vec![jx_item::MagicLine { attr_id: 97, val: 30, param3: 0 }];

        st.equipped[2] = Some(weapon.clone());
        st.equipped[3] = Some(self_boot);
        st.equipped[5] = Some(ring);
        st.recalc_equip_bonuses(&tables);
        assert!(st.is_equip_slot_active(2));
        assert!(st.is_equip_slot_active(3));
        assert!(st.is_equip_slot_active(5));
        assert_eq!(st.equipped_weapon_code(), 1);
        let hp_active = st.life_max;
        let dmg_active = st.damage_min();
        let def_active = st.defense();

        // Respec Str back to base 35: base 35 + ring(+20) = 55 < 60 (self_boot must NOT self-bootstrap!) and < 100 (weapon).
        let actual = st.adjust_stat_delta(StatKind::Strength, 35 - st.strength, &tables);
        assert_eq!(actual, -85);
        assert_eq!(st.strength, 35);
        assert_eq!(total_attr(&st), expected_total);
        assert!(st.is_equip_slot_active(5), "ring with req_str=0 stays active");
        assert!(!st.is_equip_slot_active(3), "self-bootstrapping armor must deactivate at eff_str 55 < 60");
        assert!(!st.is_equip_slot_active(2), "weapon req_str=100 must deactivate");
        assert_eq!(st.equipped_weapon_code(), -1, "inactive weapon behaves as unarmed");
        assert_eq!(st.life_max, hp_active - 200);
        assert!(st.damage_min() < dmg_active);
        assert!(st.defense() < def_active);

        // Positive delta exceeding attr_points is rejected without partial spend (`0x080c3afc`).
        let over = st.attr_points + 10;
        assert_eq!(st.adjust_stat_delta(StatKind::Strength, over, &tables), 0);
        assert_eq!(total_attr(&st), expected_total);

        // Add +5 Str (base 40 + ring 20 = 60) -> armor activates (+30 Str -> eff 90, still < 100 weapon).
        st.add_stat(StatKind::Strength, 5, &tables).unwrap();
        assert!(st.is_equip_slot_active(3));
        assert!(!st.is_equip_slot_active(2));

        // Add +10 Str (base 50 + ring 20 + armor 30 = 100) -> weapon activates via chain!
        st.add_stat(StatKind::Strength, 10, &tables).unwrap();
        assert!(st.is_equip_slot_active(2));
        assert_eq!(st.equipped_weapon_code(), 1);
        assert_eq!(st.life_max, hp_active);
        assert_eq!(total_attr(&st), expected_total);
        let _ = &mut weapon;
    }
}
