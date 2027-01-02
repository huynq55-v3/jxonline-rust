//! Data-driven aura/light-ring support modeled after Minh Phụng `KNpc::SetAuraSkill`
//! & `m_ActiveAuraID -> GetChildSkillId() -> Cast()`, reading skill/script parameters
//! from `Skills.txt` + Lua level scripts rather than hardcoding per-skill IDs.

use std::collections::HashMap;

use jx_combat::{NpcInstance, SKILL_CELL_SIZE};
use jx_lua::ScriptSource;
use jx_player::{PlayerTables, SkillDef};

/// Interval (in 18-FPS server ticks) between aura pulses, matching Minh Phụng `GAME_UPDATE_TIME` (`KNpc.cpp:63,618`).
pub const AURA_PULSE_INTERVAL_TICKS: u64 = 10;

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct AuraEffectSpec {
    pub skill_id: u16,
    pub skill_level: i32,
    pub cells: i32,
    pub target_enemy: bool,
    pub target_ally: bool,
    pub target_self: bool,
    pub poison_dmg: i32,
    pub poison_ticks: u8,
    pub poison_interval: u64,
    pub heal_life: i32,
    pub heal_mana: i32,
    pub replenish_frames: i32,
    pub speed_pct: i32,
    pub speed_frames: i32,
    pub life_max_pct: i32,
    pub life_max_frames: i32,
    pub allres_p: i32,
    pub allres_frames: i32,
    pub hit_recover: i32,
    pub freeze_reduce: i32,
    pub poison_reduce: i32,
    pub stun_reduce: i32,
    pub def_buff_frames: i32,
    pub timed_bonus: jx_player::AuraStateBonus,
    pub timed_frames: i32,
}

/// Resolves an NPC's `AuraSkillId` / `AuraSkillLevel` without player equipment bonuses.
pub fn resolve_npc_aura_spec<S: ScriptSource + ?Sized>(
    tables: &PlayerTables,
    root: &S,
    aura_id: u16,
    level: i32,
) -> Option<AuraEffectSpec> {
    if aura_id == 0 || level <= 0 {
        return None;
    }
    let mut dummy_stats = jx_player::CharacterStats::new_wood(tables);
    dummy_stats.energy = 0; // `KNpc::GetEngergyDamage()` (`0x080927e0`) returns 0 for non-players.
    resolve_aura_spec(tables, root, &dummy_stats, aura_id, level)
}

pub fn resolve_aura_spec<S: ScriptSource + ?Sized>(
    tables: &PlayerTables,
    root: &S,
    stats: &jx_player::CharacterStats,
    aura_id: u16,
    level: i32,
) -> Option<AuraEffectSpec> {
    let aura_def = tables.skill_def(aura_id)?;
    if !aura_def.is_aura || level <= 0 {
        return None;
    }

    let child_def: Option<&SkillDef> = if aura_def.child_skill_id > 0 {
        tables.skill_def(aura_def.child_skill_id as u16)
    } else {
        None
    };

    let cells = child_def
        .filter(|skill| skill.missle_dmg_range > 0)
        .map_or_else(
            || (aura_def.attack_radius.max(1) - 1) / SKILL_CELL_SIZE + 1,
            |skill| skill.missle_dmg_range,
        );

    let target_enemy = aura_def.target_enemy || child_def.is_some_and(|c| c.target_enemy);
    let target_ally = aura_def.target_ally || child_def.is_some_and(|c| c.target_ally);
    let target_self = aura_def.target_self
        || child_def.is_some_and(|c| c.target_self)
        || (!target_enemy && !target_ally);

    let mut attrs: HashMap<String, (i32, i32, i32)> = HashMap::new();
    let mut ordered_attrs: Vec<(String, (i32, i32, i32))> = Vec::new();
    let boosted_skills = stats.skills_with_equip_bonus(tables);
    // Normalize script path separators so both `\script\skill\wudu\无形蛊.lua`
    // and `/script/skill/wudu/无形蛊.lua` resolve consistently across platforms.
    for def in std::iter::once(Some(aura_def)).chain(std::iter::once(child_def)).flatten() {
        let norm_script = def.lvl_set_script.replace('/', "\\");
        let mut eval = jx_player::SkillDef::evaluate_skill_damage_with_passives_and_energy(
            root,
            Some(tables),
            &boosted_skills,
            Some(&SkillDef {
                lvl_set_script: norm_script.clone(),
                ..def.clone()
            }),
            def.child_skill_id.max(0) as u16,
            10,
            level,
            stats.eval_energy(),
            (aura_id as u64) ^ ((level as u64) << 16),
        );
        stats.snapshot_equip_elem_damage(&mut eval);
        if eval.poison_dmg > 0 {
            let entry = attrs.entry("poison".to_string()).or_insert((0, 0, 0));
            entry.0 = entry.0.max(eval.poison_dmg);
            let t = if eval.poison_ticks > 0 { eval.poison_ticks } else { 3 };
            entry.1 = entry.1.max(t as i32);
            let iv = if eval.poison_interval > 0 { eval.poison_interval } else { 18 };
            entry.2 = iv as i32;
        }
        for (k, v) in jx_player::skill_eval::eval_skill_script_attribs_ordered(
            root,
            &norm_script,
            &def.lvl_settings,
            level,
        ) {
            if !attrs.contains_key(&k) {
                ordered_attrs.push((k.clone(), v));
                attrs.insert(k, v);
            }
        }
    }

    let mut poison_dmg = 0;
    let mut poison_ticks = 0u8;
    let mut poison_interval = 18u64;
    if let Some(&(pd, pt, pi)) = attrs.get("poison") {
        poison_dmg = pd;
        poison_ticks = pt.clamp(1, 255) as u8;
        poison_interval = (pi.max(1)) as u64;
    }
    if poison_dmg <= 0 {
        if let Some(&(v1, v2, v3)) = attrs.get("poisondamage_v") {
            poison_dmg = v1.max(1);
            poison_ticks = if v2 > 0 { v2.clamp(1, 255) as u8 } else { 3 };
            poison_interval = if v3 > 0 { v3 as u64 } else { 18 };
        }
    }

    let heal_life = attrs
        .get("lifereplenish_v")
        .or_else(|| attrs.get("addlife_v"))
        .map(|&(v, _, _)| v.max(0))
        .unwrap_or(0);
    let heal_mana = attrs
        .get("manareplenish_v")
        .or_else(|| attrs.get("addmana_v"))
        .map(|&(v, _, _)| v.max(0))
        .unwrap_or(0);
    let replenish_frames = attrs
        .get("lifereplenish_v")
        .or_else(|| attrs.get("manareplenish_v"))
        .map(|&(_, f, _)| f.max(18))
        .unwrap_or(18);
    let (speed_pct, speed_frames) = attrs
        .get("fastwalkrun_p")
        .map(|&(v, f, _)| (v.max(0), f.max(18)))
        .unwrap_or((0, 0));
    let (life_max_pct, life_max_frames) = attrs
        .get("lifemax_p")
        .map(|&(v, f, _)| (v.max(0), f.max(18)))
        .unwrap_or((0, 0));
    let (allres_p, allres_frames) = attrs
        .get("allres_p")
        .map(|&(v, f, _)| (v.max(0), f.max(18)))
        .unwrap_or((0, 0));
    let hit_recover = attrs.get("fasthitrecover_v").map(|&(v, _, _)| v.max(0)).unwrap_or(0);
    let freeze_reduce = attrs.get("freezetimereduce_p").map(|&(v, _, _)| v.max(0)).unwrap_or(0);
    let poison_reduce = attrs.get("poisontimereduce_p").map(|&(v, _, _)| v.max(0)).unwrap_or(0);
    let stun_reduce = attrs.get("stuntimereduce_p").map(|&(v, _, _)| v.max(0)).unwrap_or(0);
    let def_buff_frames = attrs
        .get("fasthitrecover_v")
        .or_else(|| attrs.get("poisontimereduce_p"))
        .or_else(|| attrs.get("freezetimereduce_p"))
        .or_else(|| attrs.get("stuntimereduce_p"))
        .map(|&(_, f, _)| f.max(18))
        .unwrap_or(0);

    let (timed_bonus, timed_frames) = if ordered_attrs.is_empty() {
        extract_timed_bonus_from_attrs(&attrs)
    } else {
        extract_timed_bonus_from_ordered_attrs(&ordered_attrs)
    };

    Some(AuraEffectSpec {
        skill_id: aura_id,
        skill_level: level,
        cells,
        target_enemy,
        target_ally,
        target_self,
        poison_dmg,
        poison_ticks,
        poison_interval,
        heal_life,
        heal_mana,
        replenish_frames,
        speed_pct,
        speed_frames,
        life_max_pct,
        life_max_frames,
        allres_p,
        allres_frames,
        hit_recover,
        freeze_reduce,
        poison_reduce,
        stun_reduce,
        def_buff_frames,
        timed_bonus,
        timed_frames,
    })
}

/// Extracts generic timed stat bonuses and max duration (frames) from any skill Lua script.
pub use jx_player::{extract_timed_bonus_from_attrs, extract_timed_bonus_from_ordered_attrs};

pub fn apply_aura_poison(
    npc: &mut NpcInstance,
    now: u64,
    caster_acct: &str,
    dmg: i32,
    ticks: u8,
    interval: u64,
) {
    if dmg <= 0 || ticks == 0 {
        return;
    }
    npc.status
        .apply_poison_mix(now, caster_acct, dmg, ticks as u16, interval, 0);
    if npc.aggro.is_none() {
        npc.aggro = Some(caster_acct.to_string());
    }
}
