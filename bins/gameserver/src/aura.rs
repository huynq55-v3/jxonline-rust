//! World-tick aura glue connecting `jx_aura` with server `Account`.

use std::collections::HashMap;

use crate::combat::{in_missile_damage_cells, NpcDeathEvent, NpcInstance, NpcState};
use crate::late_maps::{Lookup, SafeCells};
use crate::listen::Account;
use crate::player::{PlayerTables, SkillElement};

pub use jx_aura::*;

/// Advances active auras for all online roles each tick:
/// - Deactivates auras when dead or pauses offensive auras inside a safe zone (`KNpc::CastAura` `0x0809f4a0`).
/// - Pulses strictly on `now % AURA_PULSE_INTERVAL_TICKS == 0` (`KNpc::ProcessState` `0x0809f6f0`
///   checks `m_LoopFrames % 10 == 0`), with no extra out-of-schedule pulse for newly entered NPCs.
/// - Applies enemy aura effects within `AttackRadius`.
/// - Applies self/ally support aura effects within `AttackRadius`.
/// `pk_kills` gets `(victim, caster)` for each player that an aura kills.
pub fn tick_auras(
    now: u64,
    root: &jx_data::DataRoot,
    tables: &PlayerTables,
    safe_zones: &impl Lookup<i32, SafeCells>,
    accounts: &mut HashMap<String, Account>,
    npcs: &mut [NpcInstance],
    pk_kills: &mut Vec<(String, String)>,
    team_leaders: &HashMap<String, String>,
) -> Vec<NpcDeathEvent> {
    struct PulseJob {
        caster_acct: String,
        world: i32,
        x: i32,
        y: i32,
        camp: i32,
        pk_mode: u8,
        team_id: u32,
        spec: AuraEffectSpec,
    }

    let mut jobs: Vec<PulseJob> = Vec::new();
    let mut ally_positions: Vec<(String, i32, i32, i32)> = Vec::new();

    for (acct, acc) in accounts.iter_mut() {
        let Some(role) = acc.role.as_mut() else {
            continue;
        };
        if role.stats.is_dead() {
            role.active_aura = None;
            continue;
        }
        ally_positions.push((acct.clone(), role.world, role.x, role.y));
        let Some((aura_sid, aura_lv)) = role.active_aura else {
            continue;
        };
        let in_safe = safe_zones
            .get(&role.world)
            .is_some_and(|s| s.contains(&(role.x.div_euclid(32), role.y.div_euclid(32))));
        let Some(spec) = resolve_aura_spec(tables, root, &role.stats, aura_sid, aura_lv) else {
            continue;
        };
        // Offensive enemy auras (e.g. Vô Hình Độc) pause in safe zones; support/ally auras work everywhere.
        if spec.target_enemy && (role.stats.fight_state == 0 || in_safe) {
            continue;
        }
        // Strict 10-frame cadence matching `KNpc::ProcessState` (`0x0809f6f0`: `m_LoopFrames % 10 == 0`).
        if now % AURA_PULSE_INTERVAL_TICKS != 0 {
            continue;
        }

        jobs.push(PulseJob {
            caster_acct: acct.clone(),
            world: role.world,
            x: role.x,
            y: role.y,
            camp: role.stats.cur_camp,
            pk_mode: role.stats.pk_mode,
            team_id: role.team_id,
            spec,
        });
    }

    let mut deaths: Vec<NpcDeathEvent> = Vec::new();
    for job in &jobs {
        if job.spec.target_enemy && job.spec.poison_dmg > 0 {
            for npc in npcs.iter_mut() {
                if npc.world != job.world || npc.kind != 0 || npc.state.is_dead() {
                    continue;
                }
                if in_missile_damage_cells((job.x, job.y), (npc.x, npc.y), job.spec.cells, false) {
                    // Immediate poison hit matching KNpc::ReceiveDamage (`KNpc.cpp:2412`)
                    let imm_dmg = npc.apply_resist(job.spec.poison_dmg, Some(SkillElement::Poison));
                    let key = crate::combat::party_key_from(team_leaders, &job.caster_acct);
                    npc.record_damage(key, imm_dmg);
                    npc.hp = (npc.hp - imm_dmg).max(0);
                    if npc.aggro.is_none() {
                        npc.aggro = Some(job.caster_acct.clone());
                    }
                    if let Some(role) = accounts.get_mut(&job.caster_acct).and_then(|a| a.role.as_mut()) {
                        role.pending_events
                            .push(format!("hit {} {} {} {} elem=poison", npc.id, imm_dmg, npc.hp, npc.hp_max));
                    }
                    if npc.hp <= 0 {
                        npc.state = NpcState::Dead {
                            death_tick: now,
                            revive_at: now + npc.revive_ticks,
                        };
                        npc.aggro = None;
                        npc.status.poison_ticks = 0;
                        npc.status.poison_dmg = 0;
                        npc.status.poison_interval = 0;
                        let damage_records = npc.death_calc_exp.take_entries();
                        let prev_temps = accounts
                            .get(&job.caster_acct)
                            .and_then(|a| a.role.as_ref())
                            .map(|r| {
                                [
                                    r.stats.task_temps.get(&28).copied().unwrap_or(0),
                                    r.stats.task_temps.get(&29).copied().unwrap_or(0),
                                    r.stats.task_temps.get(&30).copied().unwrap_or(0),
                                ]
                            })
                            .unwrap_or([0, 0, 0]);
                        deaths.push(NpcDeathEvent {
                            acct: job.caster_acct.clone(),
                            npc_id: npc.id,
                            exp: npc.exp,
                            hp_max: npc.hp_max,
                            npc_level: npc.level,
                            npc_elite: npc.elite,
                            npc_name: npc.name.clone(),
                            npc_world: npc.world,
                            npc_x: npc.x,
                            npc_y: npc.y,
                            has_drops: npc.has_drops,
                            drop_rate_file: npc.drop_rate_file.clone(),
                            treasure: npc.treasure,
                            series: npc.series,
                            script: npc.script.clone(),
                            prev_temps,
                            damage_records,
                        });
                        npc.recover_gold_data();
                        continue;
                    }
                    apply_aura_poison(
                        npc,
                        now,
                        &job.caster_acct,
                        job.spec.poison_dmg,
                        job.spec.poison_ticks,
                        job.spec.poison_interval,
                    );
                }
            }
        }

        if job.spec.target_enemy && job.spec.poison_dmg > 0 {
            // Mirror hostile aura effects (e.g. Vô Hình Độc 69) onto PK-eligible players as well as NPCs.
            let targets: Vec<String> = match accounts.get(&job.caster_acct).and_then(|a| a.role.as_ref()) {
                Some(caster) => accounts
                    .iter()
                    .filter(|(acct, _)| **acct != job.caster_acct)
                    .filter_map(|(acct, a)| Some((acct, a.role.as_ref()?)))
                    .filter(|(acct, r)| {
                        let t_safe = safe_zones
                            .get(&r.world)
                            .is_some_and(|s| s.contains(&(r.x.div_euclid(32), r.y.div_euclid(32))));
                        r.world == job.world
                            && !r.stats.is_dead()
                            && r.stats.fight_state != 0
                            && !t_safe
                            && in_missile_damage_cells((job.x, job.y), (r.x, r.y), job.spec.cells, false)
                            && crate::pk::can_attack(caster, r, acct).is_ok()
                    })
                    .map(|(acct, _)| acct.clone())
                    .collect(),
                None => Vec::new(),
            };
            let caster_hash = crate::team::fnv1a(&job.caster_acct);
            let mut caster_hits: Vec<String> = Vec::new();
            for target_acct in targets {
                let Some(trole) = accounts.get_mut(&target_acct).and_then(|a| a.role.as_mut()) else {
                    continue;
                };
                let (base_rpois, max_rpois) =
                    trole.stats.resistances_raw_and_max(tables)[4];
                let rpois_delta = trole.status.curse_res_delta(now, Some(SkillElement::Poison));
                if trole.dev_flags.god {
                    trole.stats.life = trole.stats.life_max;
                    trole.stat_dirty = true;
                    continue;
                }
                let mitigated = crate::combat::mitigate_channel(
                    job.spec.poison_dmg,
                    base_rpois,
                    rpois_delta,
                    0,
                    crate::combat::MIN_RESIST_FLOOR,
                    max_rpois,
                );
                let eb = trole.stats.compute_equip_bonuses();
                let (imm_dmg, new_mana) = crate::combat::apply_mana_shield(
                    tables.pk.scale(mitigated),
                    trole.stats.mana,
                    eb.mana_shield_pct,
                );
                trole.stats.mana = new_mana;
                if eb.dmg_to_mana > 0 && imm_dmg > 0 {
                    trole.stats.mana = (trole.stats.mana + eb.dmg_to_mana * imm_dmg / 100)
                        .min(trole.stats.mana_max);
                }
                trole.stats.life = (trole.stats.life - imm_dmg).max(0);
                trole.last_combat_tick = now;
                trole.stat_dirty = true;
                caster_hits.push(format!(
                    "hit {} {imm_dmg} {} {} elem=poison",
                    crate::team::fnv1a(&target_acct),
                    trole.stats.life,
                    trole.stats.life_max
                ));
                trole.pending_events
                    .push(format!("phit {caster_hash} {imm_dmg} elem=poison"));
                if trole.stats.life > 0 {
                    let poison_reduce = trole.stats.compute_equip_bonuses().poison_reduce;
                    trole.status.apply_poison_mix(
                        now,
                        &job.caster_acct,
                        job.spec.poison_dmg,
                        job.spec.poison_ticks as u16,
                        job.spec.poison_interval,
                        poison_reduce,
                    );
                } else {
                    pk_kills.push((target_acct, job.caster_acct.clone()));
                }
            }
            if !caster_hits.is_empty() {
                if let Some(crole) = accounts.get_mut(&job.caster_acct).and_then(|a| a.role.as_mut()) {
                    crole.pending_events.extend(caster_hits);
                }
            }
        }

        if job.spec.target_self || job.spec.target_ally {
            for (target_acct, tw, tx, ty) in &ally_positions {
                if *tw != job.world {
                    continue;
                }
                let is_self = target_acct == &job.caster_acct;
                if is_self && !job.spec.target_self {
                    continue;
                }
                if !is_self && !job.spec.target_ally {
                    continue;
                }
                if !in_missile_damage_cells((job.x, job.y), (*tx, *ty), job.spec.cells, false) {
                    continue;
                }
                if let Some(trole) = accounts.get_mut(target_acct).and_then(|a| a.role.as_mut()) {
                    if !is_self && !is_aura_ally(job.camp, job.pk_mode, job.team_id, trole) {
                        continue;
                    }
                    apply_aura_self_spec(&job.spec, trole, tables, true);
                }
            }
        }
    }

    // Tick NPC auras (`AuraSkillId` / `AuraSkillLevel`) on the same 10-frame cadence.
    if now % AURA_PULSE_INTERVAL_TICKS == 0 {
        let mut npc_jobs: Vec<(usize, i32, i32, i32, AuraEffectSpec)> = Vec::new();
        for (idx, npc) in npcs.iter().enumerate() {
            if npc.kind != 0 || npc.state.is_dead() || npc.aura_skill.0 == 0 || npc.aura_skill.1 <= 0 {
                continue;
            }
            if let Some(spec) = resolve_npc_aura_spec(tables, root, npc.aura_skill.0, npc.aura_skill.1) {
                npc_jobs.push((idx, npc.world, npc.x, npc.y, spec));
            }
        }
        for (src_idx, world, sx, sy, spec) in npc_jobs {
            if spec.target_enemy && spec.poison_dmg > 0 {
                for (acct, acc) in accounts.iter_mut() {
                    let Some(role) = acc.role.as_mut() else { continue };
                    if role.world != world || role.stats.is_dead() || role.stats.fight_state == 0 {
                        continue;
                    }
                    let in_safe = safe_zones
                        .get(&role.world)
                        .is_some_and(|s| s.contains(&(role.x.div_euclid(32), role.y.div_euclid(32))));
                    if in_safe || !in_missile_damage_cells((sx, sy), (role.x, role.y), spec.cells, false) {
                        continue;
                    }
                    // Store raw poison damage; resist / mana_shield / dmg_to_mana apply once per tick.
                    let _ = acct;
                    role.status.apply_poison_mix(
                        now,
                        "npc_aura",
                        spec.poison_dmg,
                        spec.poison_ticks.max(1) as u16,
                        spec.poison_interval.max(1),
                        0,
                    );
                }
            }
            if spec.target_self || spec.target_ally {
                let heal = spec.heal_life.max(0);
                if heal > 0 {
                    for (t_idx, other) in npcs.iter_mut().enumerate() {
                        if other.world != world || other.kind != 0 || other.state.is_dead() {
                            continue;
                        }
                        let is_self = t_idx == src_idx;
                        if (is_self && spec.target_self)
                            || (!is_self && spec.target_ally && in_missile_damage_cells((sx, sy), (other.x, other.y), spec.cells, false))
                        {
                            other.hp = (other.hp + heal).min(other.hp_max);
                        }
                    }
                }
            }
        }
    }
    deaths
}

pub(crate) fn is_aura_ally(caster_camp: i32, caster_pk: u8, caster_team: u32, target: &crate::listen::Role) -> bool {
    let t_camp = target.stats.cur_camp;
    if caster_pk == 2 || target.stats.pk_mode == 2 {
        return false;
    }
    if caster_team != 0 && caster_team == target.team_id {
        return true;
    }
    if caster_camp == 0 || t_camp == 0 {
        return true;
    }
    caster_camp == t_camp
}

fn apply_aura_self_spec(
    spec: &AuraEffectSpec,
    role: &mut crate::listen::Role,
    tables: &PlayerTables,
    do_heal: bool,
) {
    let mut changed = false;
    let mut recalc = false;
    let bonus = spec.timed_bonus;
    let max_frames = [
        if spec.heal_life > 0 || spec.heal_mana > 0 { spec.replenish_frames } else { 0 },
        if spec.speed_pct > 0 { spec.speed_frames } else { 0 },
        if spec.life_max_pct > 0 { spec.life_max_frames } else { 0 },
        if spec.allres_p > 0 { spec.allres_frames } else { 0 },
        spec.def_buff_frames,
        spec.timed_frames,
    ]
    .into_iter()
    .max()
    .unwrap_or(0);
    if max_frames > 0 {
        if role.stats.apply_skill_state(spec.skill_id, spec.skill_level, max_frames.max(18)) {
            changed = true;
        }
        if bonus != crate::player::AuraStateBonus::default() {
            role.stats.set_aura_bonus(spec.skill_id, bonus);
            recalc = true;
            changed = true;
        }
    }
    if do_heal {
        if spec.heal_life > 0 && role.stats.life < role.stats.life_max {
            role.stats.life = (role.stats.life + spec.heal_life).min(role.stats.life_max);
            changed = true;
        }
        if spec.heal_mana > 0 && role.stats.mana < role.stats.mana_max {
            role.stats.mana = (role.stats.mana + spec.heal_mana).min(role.stats.mana_max);
            changed = true;
        }
    }
    if recalc {
        role.stats.recalc_equip_bonuses(tables);
    }
    if changed {
        role.stat_dirty = true;
    }
}

/// Immediately applies self + nearby ally buff state when switching to a support aura (so Auto Buff works seamlessly for both self and allies).
pub(crate) fn apply_aura_buff_now(
    root: &jx_data::DataRoot,
    tables: &PlayerTables,
    accounts: &mut HashMap<String, Account>,
    caster_acct: &str,
    aura_id: u16,
    level: i32,
) {
    let Some((world, cx, cy, camp, pk_mode, team_id, spec)) = accounts
        .get(caster_acct)
        .and_then(|a| a.role.as_ref())
        .and_then(|r| {
            let spec = resolve_aura_spec(tables, root, &r.stats, aura_id, level)?;
            Some((r.world, r.x, r.y, r.stats.cur_camp, r.stats.pk_mode, r.team_id, spec))
        })
    else {
        return;
    };
    if !spec.target_self && !spec.target_ally {
        return;
    }
    for (target_acct, acc) in accounts.iter_mut() {
        let Some(trole) = acc.role.as_mut() else {
            continue;
        };
        if trole.world != world || trole.stats.is_dead() {
            continue;
        }
        let is_self = target_acct == caster_acct;
        if is_self && !spec.target_self {
            continue;
        }
        if !is_self && !spec.target_ally {
            continue;
        }
        if !is_self && !in_missile_damage_cells((cx, cy), (trole.x, trole.y), spec.cells, false) {
            continue;
        }
        if !is_self && !is_aura_ally(camp, pk_mode, team_id, trole) {
            continue;
        }
        apply_aura_self_spec(&spec, trole, tables, false);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashSet;
    use crate::combat::{in_skill_cells, NpcGoldTemplateTable, SKILL_CELL_SIZE};
    use crate::listen::Role;
    use crate::player::CharacterStats;
    use std::path::Path;
    use std::time::Instant;

    #[test]
    fn uk2n_aura_86_run_speed_comes_from_aura_state() {
        if std::env::var_os("JX_LUA_LIB").is_none() {
            return;
        }
        let root = jx_data::DataRoot::open(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/uk2n"),
        ).unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        let mut role = make_test_role("Nga My", &tables, 1, 0, 0);
        let base = role.stats.run_speed;
        role.stats.learn_magic(86, 20);
        role.stats.refresh_passives(&tables, || &root);
        assert_eq!(role.stats.run_speed, base);
        role.active_aura = Some((86, 20));
        let spec = resolve_aura_spec(&tables, &root, &role.stats, 86, 20).unwrap();
        assert_eq!(spec.speed_pct, 66);
        apply_aura_self_spec(&spec, &mut role, &tables, false);
        assert!(role.stats.run_speed > base);
        role.active_aura = None;
        for _ in 0..spec.speed_frames.max(spec.timed_frames).max(18) {
            role.stats.tick_skill_states();
        }
        role.stats.recalc_equip_bonuses(&tables);
        assert_eq!(role.stats.run_speed, base);
    }

    #[test]
    fn aura_and_other_sect_area_85l6_use_configured_cell_range() {
        let path = std::env::temp_dir().join(format!("jx-85l6-{}", std::process::id()));
        std::fs::create_dir_all(path.join("settings")).unwrap();
        let mut skills = String::from("SkillId\tIsAura\tChildSkillId\tAttackRadius\n");
        for (id, child) in [(86, 901), (89, 901), (92, 901), (282, 901), (332, 902)] {
            skills.push_str(&format!("{id}\t1\t{child}\t180\n"));
        }
        skills.push_str("901\t0\t101\t75\n902\t0\t102\t75\n302\t0\t103\t75\n");
        std::fs::write(path.join("settings/Skills.txt"), skills).unwrap();
        std::fs::write(path.join("settings/Missles.txt"), "MissleId\tDmgRange\n101\t10\n102\t14\n103\t4\n").unwrap();
        let root = jx_data::DataRoot::open(&path).unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        let stats = CharacterStats::new_wood(&tables);
        for (id, range) in [(86, 10), (89, 10), (92, 10), (282, 10), (332, 14)] {
            let spec = resolve_aura_spec(&tables, &root, &stats, id, 1).unwrap();
            assert_eq!(spec.cells, range, "aura {id}");
            let axis_edge = range * SKILL_CELL_SIZE;
            assert!(in_missile_damage_cells((0, 0), (axis_edge, 0), spec.cells, false), "aura {id} axis edge");
            assert!(!in_missile_damage_cells((0, 0), (axis_edge + SKILL_CELL_SIZE, 0), spec.cells, false), "aura {id} beyond axis");
            let corner = (range - 1) * SKILL_CELL_SIZE;
            assert!(!in_missile_damage_cells((0, 0), (corner, corner), spec.cells, false), "aura {id} square corner outside round radius");
        }
        let range = tables.skill_def(302).unwrap().aoe_cells();
        assert_eq!(range, 4);
        // CheckCollision uses square cells (`GetNextNpc`: 7x7 for R=4).
        assert!(in_skill_cells((0, 0), (96, 96), range));
        assert!(!in_skill_cells((0, 0), (128, 0), range));
        // ProcessCollision uses round cells (`GetNextNpcRound`: dx²+dy² <= R²).
        assert!(in_missile_damage_cells((0, 0), (128, 0), range, false));
        assert!(!in_missile_damage_cells((0, 0), (160, 0), range, false));
        assert!(!in_missile_damage_cells((0, 0), (96, 96), range, false));
        std::fs::remove_file(path.join("settings/Skills.txt")).unwrap();
        std::fs::remove_file(path.join("settings/Missles.txt")).unwrap();
        std::fs::remove_dir(path.join("settings")).unwrap();
        std::fs::remove_dir(path).unwrap();
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn aura_real_data_85l6_ranges_match_shxt() {
        let root = jx_data::DataRoot::open(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server"),
        )
        .expect("data/server");
        let tables = jx_legacy_loader::load_player_tables(&root);
        let stats = CharacterStats::new_wood(&tables);
        for (id, expected_cells) in [
            (86, 10),
            (89, 10),
            (92, 10),
            (282, 10),
            (332, 14),
            (69, 4),
            (16, 10),
        ] {
            let spec = resolve_aura_spec(&tables, &root, &stats, id, 1)
                .unwrap_or_else(|| panic!("missing aura spec for {id}"));
            assert_eq!(spec.cells, expected_cells, "aura {id}");
        }
    }

    pub(crate) fn make_test_npc(id: u32, world: i32, x: i32, y: i32, hp: i32) -> NpcInstance {
        NpcInstance {
            id,
            world,
            template: 1,
            name: "Quái Test".into(),
            base_name: "Quái Test".into(),
            script: String::new(),
            kind: 0,
            level: 30,
            elite: 0,
            can_be_gold: false,
            gold_type: None,
            cur_frame: 0,
            spawn_x: x,
            spawn_y: y,
            x,
            y,
            hp,
            hp_max: hp,
            exp: 100,
            ar: 50,
            def: 10,
            min_dmg: 5,
            max_dmg: 10,
            walk_speed: 4,
            run_speed: 10,
            attack_frame: 20,
            cast_frame: 20,
            ai_mode: 4,
            ai_params: [0; 9],
            ai_max_time: 25,
            vision_radius: 400,
            active_radius: 700,
            current_active_radius: 700,
            skills: [(0, 0); 4],
            aura_skill: (0, 0),
            passive_skill: (0, 0),
            base_elem_damage: crate::combat::NpcBaseElemDamage::default(),
            phys_res: 0,
            fire_res: 0,
            cold_res: 0,
            light_res: 0,
            poison_res: 0,
            phys_res_max: 0,
            fire_res_max: 0,
            cold_res_max: 0,
            light_res_max: 0,
            poison_res_max: 0,
            fatally_strike_res: 0,
            life_replenish: 0,
            hit_recover: 0,
            hurt_frame: 10,
            base_hp_max: hp,
            base_exp: 100,
            base_ar: 50,
            base_def: 10,
            base_min_dmg: 5,
            base_max_dmg: 10,
            base_walk_speed: 4,
            base_has_drops: false,
            base_treasure: 0,
            base_phys_res: 0,
            base_fire_res: 0,
            base_cold_res: 0,
            base_light_res: 0,
            base_poison_res: 0,
            base_phys_res_max: 0,
            base_fire_res_max: 0,
            base_cold_res_max: 0,
            base_light_res_max: 0,
            base_poison_res_max: 0,
            base_life_replenish: 0,
            series: 0,
            treasure: 0,
            revive_ticks: 360,
            has_drops: false,
            drop_rate_file: String::new(),
            state: NpcState::Stand,
            aggro: None,
            next_attack_tick: 0,
            patrol_target: None,
            next_patrol_tick: 100,
            next_ai_tick: 0,
            patrol_is_chase: false,
            status: crate::combat::CombatStatus::default(),
            death_calc_exp: Default::default(),
            cur_camp: None,
        }
    }

    fn make_test_role(name: &str, tables: &PlayerTables, world: i32, x: i32, y: i32) -> Role {
        let mut stats = CharacterStats::new_wood(tables);
        stats.fight_state = 1;
        stats.life = stats.life_max;
        stats.mana = stats.mana_max;
        Role {
            name: name.into(),
            world,
            x,
            y,
            stats,
            stat_dirty: false,
            inv_dirty: false,
            last_combat_tick: 0,
            last_trap_id: 0,
            dialog: None,
            pending_events: Vec::new(),
            pending_msgs: Vec::new(),
            pending_warp: None,
            open_box_at: None,
            open_shop_at: None,
            open_shop_id: 0,
            open_ktc: false,
            active_aura: None,
            status: crate::combat::CombatStatus::default(),
            last_move_at: None,
            action_ready_frame: 0,
            skill_next_cast_frame: std::collections::HashMap::new(),
            last_chat_tick: None,
        last_view_equip_frame: None,
        menu_state: 0,
        trade_banner: String::new(),
            muted_channels: 0,
            pk_switch_at: None,
            revenge: None,
            dir: 0,
            last_pushed_sflags: 0,
            last_quest_hash: 0,
            team_id: 0,
            is_simbot: false,
            dev_flags: crate::listen::DevFlags::default(),
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn aura_pauses_in_safe_zone_resumes_outside_and_clears_on_death() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = jx_data::DataRoot::open(path) else { return };
        let tables = jx_legacy_loader::load_player_tables(&root);
        if tables.skill_def(69).is_none() {
            return;
        }

        let mut role = make_test_role("wudu_test", &tables, 193, 37338, 93758);
        role.active_aura = Some((69, 10));

        let mut accounts = HashMap::new();
        accounts.insert(
            "wudu_test".into(),
            Account {
                password: String::new(),
                role: Some(role),
                active_session: Some(1),
            },
        );

        // `69` Vô Hình Độc -> `M94` has `DmgRange = 4` (`GetNextNpcRound`: dx²+dy² <= 16; cell 1166 -> 1169 has dx=3, dy=0).
        let near_npc = make_test_npc(10, 193, 37410, 93758, 500);
        let far_npc = make_test_npc(11, 193, 39000, 93758, 500);
        let mut npcs = vec![near_npc.clone(), far_npc.clone()];
        let safe_zones: HashMap<i32, HashSet<(i32, i32)>> = HashMap::new();

        // Off-schedule frame (`now % 10 != 0`) must NOT pulse even when near NPC has no poison yet (`#301`).
        tick_auras(
            AURA_PULSE_INTERVAL_TICKS - 1,
            &root,
            &tables,
            &safe_zones,
            &mut accounts,
            &mut npcs,
            &mut Vec::new(),
            &HashMap::new(),
        );
        assert_eq!(npcs[0].hp, 500, "off-schedule frame must not hit NPC");
        assert_eq!(npcs[0].status.poison_ticks, 0, "off-schedule frame must not poison newly entered NPC");

        tick_auras(
            AURA_PULSE_INTERVAL_TICKS,
            &root,
            &tables,
            &safe_zones,
            &mut accounts,
            &mut npcs,
            &mut Vec::new(),
            &HashMap::new(),
        );

        assert!(npcs[0].hp < 500, "near NPC should take immediate aura poison hit");
        assert!(npcs[0].status.poison_ticks > 0 && npcs[0].status.poison_dmg > 0, "near NPC should get poisoned");
        assert_eq!(npcs[0].aggro.as_deref(), Some("wudu_test"));
        assert_eq!(npcs[1].status.poison_ticks, 0, "far NPC outside aura radius must not get poisoned");

        // Moving into a safe zone pauses poison damage but preserves active_aura
        let cell = accounts
            .get("wudu_test")
            .and_then(|a| a.role.as_ref())
            .map(|r| (r.x.div_euclid(32), r.y.div_euclid(32)))
            .expect("role present");
        let _ = Instant::now();
        let _ = NpcGoldTemplateTable::default();
        npcs[0] = make_test_npc(10, 193, 37410, 93758, 500);
        let mut sz = HashMap::new();
        sz.insert(193, HashSet::from([cell]));
        tick_auras(
            AURA_PULSE_INTERVAL_TICKS * 2,
            &root,
            &tables,
            &sz,
            &mut accounts,
            &mut npcs,
            &mut Vec::new(),
            &HashMap::new(),
        );
        let aura_in_safe = accounts
            .get("wudu_test")
            .and_then(|a| a.role.as_ref())
            .and_then(|r| r.active_aura);
        assert_eq!(aura_in_safe, Some((69, 10)), "aura must stay armed while inside safe zone");
        assert_eq!(npcs[0].status.poison_ticks, 0, "aura must not poison NPCs while caster is in safe zone");

        // Stepping back out of safe zone resumes poison automatically without re-casting
        tick_auras(
            AURA_PULSE_INTERVAL_TICKS * 3,
            &root,
            &tables,
            &safe_zones,
            &mut accounts,
            &mut npcs,
            &mut Vec::new(),
            &HashMap::new(),
        );
        assert!(npcs[0].hp < 500 && npcs[0].status.poison_ticks > 0, "aura must automatically resume after leaving safe zone");

        // Dying clears the active aura
        accounts.get_mut("wudu_test").unwrap().role.as_mut().unwrap().stats.life = 0;
        tick_auras(
            AURA_PULSE_INTERVAL_TICKS * 4,
            &root,
            &tables,
            &safe_zones,
            &mut accounts,
            &mut npcs,
            &mut Vec::new(),
            &HashMap::new(),
        );
        let aura_after_death = accounts
            .get("wudu_test")
            .and_then(|a| a.role.as_ref())
            .and_then(|r| r.active_aura);
        assert_eq!(aura_after_death, None, "aura must clear on death");
    }

    #[test]
    fn poison_mix_uses_stored_interval_not_remaining_ticks() {
        let mut npc = make_test_npc(1, 193, 1000, 1000, 5000);
        // Apply initial poison: dmg=15, ticks=20, interval=25 at tick 100
        apply_aura_poison(&mut npc, 100, "wudu", 15, 20, 25);
        assert_eq!(npc.status.poison_dmg, 15);
        assert_eq!(npc.status.poison_interval, 25);
        assert_eq!(npc.status.next_poison_tick, 125);

        // Re-apply right before the next tick fires (remaining = 1 tick: now=124, next_poison_tick=125).
        // With stored c1=25 (matching KNpc::ReceivePoisonDamage), same-interval mix must be d1+d2 = 30,
        // NOT spiked by 13x as if c1 were 1.
        apply_aura_poison(&mut npc, 124, "wudu", 15, 20, 25);
        assert_eq!(npc.status.poison_dmg, 30);
        assert_eq!(npc.status.poison_interval, 25);
        assert_eq!(npc.status.next_poison_tick, 125);
    }

    #[test]
    fn van_doc_thuc_tam_stacks_poison_duration_after_mix_like_knpc_2435() {
        let mut npc = make_test_npc(2, 195, 1000, 1000, 5000);
        // Apply Vạn Độc Thực Tâm Lv.1 (-100% -> 2x nTime on every hit per KNpc.cpp:2435)
        npc.apply_curse(
            100,
            &crate::player::EvaluatedCurse {
                skill_id: 73,
                level: 1,
                state_special_id: 7,
                duration_frames: 18 * 45,
                poison_time_reduce_p: -100,
                ..Default::default()
            },
        );
        // Hit 1: 20 dmg, 6 ticks × 10f = 60f -> t2 = 60 * 2 = 120f (12 ticks)
        apply_aura_poison(&mut npc, 100, "wudu", 20, 6, 10);
        assert_eq!(npc.status.poison_dmg, 20);
        assert_eq!(npc.status.poison_ticks, 12);

        // Hit 2: t2 = 60 * 2 = 120f mixed into t1 = 120f -> 120f (12 ticks, NO exponential stacking)
        apply_aura_poison(&mut npc, 101, "wudu", 20, 6, 10);
        assert_eq!(npc.status.poison_dmg, 40);
        assert_eq!(npc.status.poison_ticks, 12);

        // Hit 3: t2 = 60 * 2 = 120f mixed into t1 = 120f -> 120f (12 ticks, NO exponential stacking)
        apply_aura_poison(&mut npc, 102, "wudu", 20, 6, 10);
        assert_eq!(npc.status.poison_dmg, 60);
        assert_eq!(npc.status.poison_ticks, 12);
    }
}
