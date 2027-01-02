//! World-tick combat glue connecting `jx_combat` with server `Account`/`Role`/`LoadedMap`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use jx_data::DataRoot;
use jx_item::{GroundItem, GroundKind};
use jx_combat::lookup::{CellKey, Lookup, SafeCells};
use jx_combat::npc_eval::{NpcComputedStats, NpcLevelScriptEvaluator};

use crate::listen::Account;
use crate::region::LoadedMap;

pub use jx_combat::*;
pub use jx_legacy_loader::{
    load_npc_gold_templates, load_npc_names_vi, load_npc_templates, translate_npc_name_vi,
};

pub fn build_npcs(root: &DataRoot, maps: &[LoadedMap], templates: &NpcTemplateTable) -> Vec<NpcInstance> {
    let mut eval = NpcLevelScriptEvaluator::new(root);
    let vi_names = load_npc_names_vi(root);
    let mut cache: HashMap<(i32, i16), NpcComputedStats> = HashMap::new();
    let mut out = Vec::new();
    let mut next_id: u32 = 1;

    for map in maps {
        let _map_start = out.len();
        for s in &map.npcs {
            let tpl = templates.get(s.template);
            // Authentic `KNpcSet::Add` (`0x080b5ce0`): `m_Kind = pNpcInfo->shKind` unconditionally.
            // `0` is `kind_normal` (hostile monster), NOT "unset" — quest monsters like Đồ Nhân
            // (`twenemy06_2`, map 69) reuse a `Kind=3` template (`57`) with `shKind=0` in `Region_S.dat`.
            let kind = s.kind;
            let lv = s.level.max(1);
            let stats = if kind == 0 {
                *cache.entry((s.template, lv)).or_insert_with(|| {
                    if let Some(t) = tpl {
                        eval.eval_with_series_and_level_data(
                            &t.level_script,
                            t.series,
                            lv as i32,
                            &t.params,
                            &t.level_data,
                        )
                    } else {
                        NpcComputedStats {
                            hp_max: 50,
                            exp: 100,
                            ar: 20,
                            def: 10,
                            min_dmg: 2,
                            max_dmg: 3,
                            life_replenish: 0,
                            phys_res: 0,
                            fire_res: 0,
                            cold_res: 0,
                            light_res: 0,
                            poison_res: 0,
                        }
                    }
                })
            } else {
                NpcComputedStats {
                    hp_max: 100,
                    exp: 0,
                    ar: 0,
                    def: 0,
                    min_dmg: 0,
                    max_dmg: 0,
                    life_replenish: 0,
                    phys_res: 0,
                    fire_res: 0,
                    cold_res: 0,
                    light_res: 0,
                    poison_res: 0,
                }
            };
            let resolved_name = vi_names.get(&s.name).cloned().unwrap_or_else(|| s.name.clone());
            let walk_speed = tpl.map(|t| t.walk_speed).unwrap_or(4);
            let attack_frame = tpl.map(|t| t.attack_frame).unwrap_or(20);
            let hurt_frame = tpl.map(|t| t.hurt_frame).unwrap_or(10);
            let hit_recover = tpl.map(|t| t.hit_recover).unwrap_or(0);
            let phys_res_max = tpl.map(|t| t.phys_res_max).unwrap_or(0);
            let fire_res_max = tpl.map(|t| t.fire_res_max).unwrap_or(0);
            let cold_res_max = tpl.map(|t| t.cold_res_max).unwrap_or(0);
            let light_res_max = tpl.map(|t| t.light_res_max).unwrap_or(0);
            let poison_res_max = tpl.map(|t| t.poison_res_max).unwrap_or(0);
            let ai_mode = tpl.map(|t| t.ai_mode).unwrap_or(4);
            let run_speed = tpl.map(|t| t.run_speed).unwrap_or(10);
            let cast_frame = tpl.map(|t| t.cast_frame).unwrap_or(20);
            let ai_params = tpl.map(|t| t.ai_params).unwrap_or([0; 9]);
            let ai_max_time = tpl.map(|t| t.ai_max_time).unwrap_or(25);
            let vision_radius = tpl.map(|t| t.vision_radius).unwrap_or(400);
            let active_radius = tpl.map(|t| t.active_radius).unwrap_or(700);
            let skills = if let Some(t) = tpl {
                let mut resolved = t.skills;
                for (idx, (id, base_lv)) in resolved.iter_mut().enumerate() {
                    if *id > 0 {
                        *base_lv = eval_pipe_level_expr(&t.skill_level_exprs[idx], lv as i32, *base_lv).max(1);
                    }
                }
                resolved
            } else {
                [(0, 0); 4]
            };
            let aura_skill = tpl.map(|t| t.aura_skill).unwrap_or((0, 0));
            let passive_skill = tpl.map(|t| t.passive_skill).unwrap_or((0, 0));
            let base_elem_damage = tpl.map(|t| t.base_elem_damage).unwrap_or_default();
            let has_drops = tpl.is_some_and(|t| t.has_drops);
            let treasure = tpl.map(|t| t.treasure).unwrap_or(0);
            let series = tpl.map(|t| t.series.clamp(0, 4) as u8).unwrap_or(0);
            let drop_rate_file = tpl.map(|t| t.drop_rate_file.clone()).unwrap_or_default();
            // Mirrors KNpcSet::Add (`KNpcSet.cpp:324`): only `bSpecialNpc` spawns get `m_cGold.SetGoldTypeAndBackData()`
            let can_be_gold = s.special && kind == 0 && walk_speed > 0 && s.script.is_empty();
            out.push(NpcInstance {
                id: next_id,
                world: map.id,
                template: s.template,
                name: resolved_name.clone(),
                base_name: resolved_name,
                script: s.script.clone(),
                kind,
                level: lv,
                elite: 0,
                can_be_gold,
                gold_type: None,
                cur_frame: s.cur_frame,
                spawn_x: s.x,
                spawn_y: s.y,
                x: s.x,
                y: s.y,
                hp: stats.hp_max,
                hp_max: stats.hp_max,
                exp: stats.exp,
                ar: stats.ar,
                def: stats.def,
                min_dmg: stats.min_dmg,
                max_dmg: stats.max_dmg,
                walk_speed,
                run_speed,
                attack_frame,
                cast_frame,
                ai_mode,
                ai_params,
                ai_max_time,
                vision_radius,
                active_radius,
                current_active_radius: active_radius,
                skills,
                aura_skill,
                passive_skill,
                base_elem_damage,
                phys_res: stats.phys_res,
                fire_res: stats.fire_res,
                cold_res: stats.cold_res,
                light_res: stats.light_res,
                poison_res: stats.poison_res,
                phys_res_max,
                fire_res_max,
                cold_res_max,
                light_res_max,
                poison_res_max,
                fatally_strike_res: 0,
                life_replenish: stats.life_replenish,
                hit_recover,
                hurt_frame,
                base_hp_max: stats.hp_max,
                base_exp: stats.exp,
                base_ar: stats.ar,
                base_def: stats.def,
                base_min_dmg: stats.min_dmg,
                base_max_dmg: stats.max_dmg,
                base_walk_speed: walk_speed,
                base_has_drops: has_drops,
                base_treasure: treasure,
                base_phys_res: stats.phys_res,
                base_fire_res: stats.fire_res,
                base_cold_res: stats.cold_res,
                base_light_res: stats.light_res,
                base_poison_res: stats.poison_res,
                base_phys_res_max: phys_res_max,
                base_fire_res_max: fire_res_max,
                base_cold_res_max: cold_res_max,
                base_light_res_max: light_res_max,
                base_poison_res_max: poison_res_max,
                base_life_replenish: stats.life_replenish,
                series,
                treasure,
                revive_ticks: tpl.map(|t| t.revive_ticks).unwrap_or(960),
                has_drops,
                drop_rate_file,
                state: NpcState::Stand,
                aggro: None,
                next_attack_tick: 0,
                patrol_target: None,
                next_patrol_tick: 18 + ((next_id as u64 * 17) % 108),
                next_ai_tick: 0,
                patrol_is_chase: false,
                status: crate::combat::CombatStatus::default(),
                death_calc_exp: NpcDeathCalcExp::default(),
                cur_camp: None,
            });
            next_id += 1;
        }
    }
    out
}

/// Applies an NPC's evaluated skill hit to a player with per-element resistances,
/// five-element countering, status effects, stagger (`TryDoHurt`), and melee/ranged return.
/// Does NOT apply `pk::rate` (per #341 / #343).
#[allow(clippy::too_many_arguments)]
pub fn apply_npc_skill_hit_to_player(
    now: u64,
    npc_id: u32,
    npc_series: i32,
    npc_ar: i32,
    npc_opt: Option<&mut NpcInstance>,
    target_acct: &str,
    role: &mut crate::listen::Role,
    player_tables: &crate::player::PlayerTables,
    ground_items: &mut Vec<GroundItem>,
    next_uid: &AtomicU32,
    team_leaders: &HashMap<String, String>,
    eval: &crate::player::EvaluatedSkillDamage,
    is_melee: bool,
    uses_ar: bool,
    seed: u64,
) -> Option<NpcDeathEvent> {
    apply_npc_skill_hit_to_player_with_team(
        now,
        npc_id,
        npc_series,
        npc_ar,
        npc_opt,
        target_acct,
        role,
        player_tables,
        ground_items,
        next_uid,
        team_leaders,
        eval,
        is_melee,
        uses_ar,
        seed,
        0,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_npc_skill_hit_to_player_with_team(
    now: u64,
    npc_id: u32,
    npc_series: i32,
    npc_ar: i32,
    npc_opt: Option<&mut NpcInstance>,
    target_acct: &str,
    role: &mut crate::listen::Role,
    player_tables: &crate::player::PlayerTables,
    ground_items: &mut Vec<GroundItem>,
    next_uid: &AtomicU32,
    team_leaders: &HashMap<String, String>,
    eval: &crate::player::EvaluatedSkillDamage,
    is_melee: bool,
    uses_ar: bool,
    seed: u64,
    around_teammates: i32,
) -> Option<NpcDeathEvent> {
    role.last_combat_tick = now;
    let eff_def = (role.stats.defense() + role.status.curse_def_add(now)).max(0);
    if uses_ar && !check_hit_target(npc_ar, eff_def, eval.ignore_def, seed) {
        role.pending_events.push(format!("pmiss {npc_id}"));
        return None;
    }
    let eb = role.stats.compute_equip_bonuses();
    let (rphy, rcold, rlight, rfire, rpois) = role.stats.resistances(player_tables);
    let res_pairs = [
        (rphy, MAX_RESIST_CAP),
        (rcold, MAX_RESIST_CAP),
        (rlight, MAX_RESIST_CAP),
        (rfire, MAX_RESIST_CAP),
        (rpois, MAX_RESIST_CAP),
    ];
    let res_deltas = [
        role.status.curse_res_delta(now, None),
        role.status.curse_res_delta(now, Some(crate::player::SkillElement::Cold)),
        role.status.curse_res_delta(now, Some(crate::player::SkillElement::Fire)),
        role.status.curse_res_delta(now, Some(crate::player::SkillElement::Light)),
        role.status.curse_res_delta(now, Some(crate::player::SkillElement::Poison)),
    ];
    let armors = [
        eb.physics_armor_v,
        eb.cold_armor_v,
        eb.fire_armor_v,
        eb.light_armor_v,
        eb.poison_armor_v,
    ];
    let resolved = resolve_five_channel_hit(FiveChannelHitInput {
        eval,
        attacker_phys_dmg_p: 0,
        attacker_series: if eval.series >= 0 { eval.series } else { npc_series },
        defender_series: role.stats.series as i32,
        defender_hp: role.stats.life,
        res_pairs,
        res_deltas,
        armors,
        min_res_floor: MIN_RESIST_FLOOR,
        dynamic_magic_shield: eb.dynamic_magic_shield,
        deadly_pct: eval.deadly_pct,
        fatally_strike_pct: 0,
        fatally_strike_res: 0,
        crit_seed: seed ^ 0xC817,
        fatal_seed: seed ^ 0xFA7A,
    });
    let channels = resolved.channels;
    let [phys, m_cold, m_fire, m_light, m_poison] = channels;
    let series_delta = resolved.series_delta;
    let total = resolved.total.max(if resolved.has_raw_dmg { 1 } else { 0 });

    apply_hit_element_effects_with_series_delta(
        &mut role.status,
        now,
        target_acct,
        eval,
        eval.elem,
        1,
        eb.freeze_reduce,
        eb.stun_reduce,
        eb.poison_reduce,
        eb.poison_dmg_reduce,
        eval.eq_poison,
        series_delta,
        1,
        1,
        0,
        seed,
    );

    if role.dev_flags.god {
        role.stats.life = role.stats.life_max;
        if role.stats.move_state == crate::player::MoveState::Sit {
            role.stats.move_state = crate::player::MoveState::Stand;
        }
        role.pending_events.push(format!("phit {npc_id} 0"));
        return None;
    }
    let (dmg, new_mana) = apply_mana_shield(total, role.stats.mana, eb.mana_shield_pct);
    role.stats.mana = new_mana;
    role.stats.life = (role.stats.life - dmg).max(0);
    if role.stats.move_state == crate::player::MoveState::Sit {
        role.stats.move_state = crate::player::MoveState::Stand;
    }
    if role.stats.life > 0
        && dmg > 0
        && eval.do_hurt > 0
        && (eval.do_hurt >= 100 || rng_percent(seed ^ 0xD048_5552) < eval.do_hurt)
    {
        let eff_recover = eb.hit_recover + role.status.curse_hit_recover_v(now);
        role.status
            .try_do_hurt(now, player_tables.hurt_frame, eff_recover, false, seed ^ 0x4855_5254);
    }
    role.pending_events.push(format!("phit {npc_id} {dmg}"));

    let mut npc_death = None;
    if dmg > 0 {
        if eb.dmg_to_mana > 0 {
            role.stats.mana =
                (role.stats.mana + eb.dmg_to_mana * dmg / 100).min(role.stats.mana_max);
        }
        let (ret_flat, ret_pct) = if is_melee {
            (
                eb.melee_ret,
                (eb.melee_ret_pct + role.status.curse_melee_return_p(now)).max(0),
            )
        } else {
            (
                eb.range_ret,
                (eb.range_ret_pct + role.status.curse_range_return_p(now)).max(0),
            )
        };
        let reflect = calc_return_damage_mitigated(ret_flat, ret_pct, &channels, 0, 100);
        if reflect > 0 {
            if let Some(npc) = npc_opt {
                if npc.hp > 0 {
                    if let Some(ref acct) = npc.aggro.clone() {
                        let key = party_key_from(team_leaders, acct);
                        npc.record_damage(key, reflect);
                    }
                    npc.hp = (npc.hp - reflect).max(0);
                    role.pending_events
                        .push(format!("hit {} {} {} {}", npc.id, reflect, npc.hp, npc.hp_max));
                    if npc.hp <= 0 {
                        npc.state = NpcState::Dead {
                            death_tick: now,
                            revive_at: now + npc.revive_ticks,
                        };
                        let damage_records = npc.death_calc_exp.take_entries();
                        if let Some(acct) = npc.aggro.take() {
                            let prev_temps = [
                                role.stats.task_temps.get(&28).copied().unwrap_or(0),
                                role.stats.task_temps.get(&29).copied().unwrap_or(0),
                                role.stats.task_temps.get(&30).copied().unwrap_or(0),
                            ];
                            npc_death = Some(NpcDeathEvent {
                                acct,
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
                        }
                        npc.recover_gold_data();
                    }
                }
            }
        }
    }

    let (abraded, notices) =
        role.stats
            .abrade_equipped(crate::player::AbradeKind::Defend, seed ^ 0x4445_4641);
    if abraded {
        role.inv_dirty = true;
        role.pending_msgs.extend(notices);
    }
    role.stat_dirty = true;
    if role.stats.life <= 0 {
        role.stats.clear_potion_states();
        let (lost_exp, lost_money, dropped_money) = if role.stats.death_punish {
            role.stats.apply_npc_death_punish_with_team(around_teammates)
        } else {
            (0, 0, 0)
        };
        role.stats.move_state = crate::player::MoveState::Stand;
        role.dialog = None;
        if dropped_money > 0 {
            ground_items.push(GroundItem {
                id: next_uid.fetch_add(1, Ordering::Relaxed),
                world: role.world,
                x: role.x,
                y: role.y,
                spawned_tick: now,
                owner: None,
                belong_until: 0,
                life_ticks: crate::item::DEFAULT_GROUND_LIFE_TICKS,
                kind: GroundKind::Money(dropped_money),
            });
        }
        role.pending_events
            .push(format!("pdead {lost_exp} {lost_money} {dropped_money}"));
        let mut parts = Vec::new();
        if lost_exp > 0 {
            parts.push(format!("mất {lost_exp} điểm kinh nghiệm"));
        }
        if lost_money > 0 {
            if dropped_money > 0 {
                parts.push(format!("mất {lost_money} lượng (rơi {dropped_money} lượng)"));
            } else {
                parts.push(format!("mất {lost_money} lượng"));
            }
        }
        let detail = if parts.is_empty() {
            "Bạn đã trọng thương! Hãy bấm Về thành dưỡng sức.".to_string()
        } else {
            format!(
                "Bạn đã trọng thương ({})! Hãy bấm Về thành dưỡng sức.",
                parts.join(", ")
            )
        };
        role.pending_msgs.push(detail);
    }
    npc_death
}

/// Resolves in-flight NPC projectiles whose `arrive_tick <= now`.
/// If the player moved out of the projectile path/impact radius, the shot misses.
#[allow(clippy::too_many_arguments)]
pub fn tick_npc_projectiles(
    now: u64,
    projectiles: &mut Vec<PendingNpcProjectile>,
    accounts: &mut HashMap<String, Account>,
    npcs: &mut [NpcInstance],
    player_tables: &crate::player::PlayerTables,
    ground_items: &mut Vec<GroundItem>,
    next_uid: &AtomicU32,
    team_leaders: &HashMap<String, String>,
) -> Vec<NpcDeathEvent> {
    let mut deaths = Vec::new();
    let mut i = 0;
    while i < projectiles.len() {
        if projectiles[i].arrive_tick > now {
            i += 1;
            continue;
        }
        let proj = projectiles.swap_remove(i);
        let around = match accounts.get(&proj.target_acct).and_then(|a| a.role.as_ref()) {
            Some(r) => {
                let mut cnt = 0;
                if let Some(my_leader) = team_leaders.get(&proj.target_acct) {
                    for (other, oacc) in accounts.iter() {
                        if other == &proj.target_acct || team_leaders.get(other) != Some(my_leader) {
                            continue;
                        }
                        if let Some(orole) = oacc.role.as_ref() {
                            if orole.world == r.world && orole.stats.fight_state != 0 && !orole.stats.is_dead() {
                                let dx = (orole.x - r.x) as i64;
                                let dy = (orole.y - r.y) as i64;
                                if dx * dx + dy * dy <= crate::player::AROUND_TEAMMATE_DIST_SQ {
                                    cnt += 1;
                                }
                            }
                        }
                    }
                }
                cnt
            }
            None => 0,
        };
        let Some(role) = accounts.get_mut(&proj.target_acct).and_then(|a| a.role.as_mut()) else {
            continue;
        };
        if role.world != proj.npc_world || role.stats.fight_state == 0 || role.stats.is_dead() {
            continue;
        }
        // Check if the player is still within `hit_radius` of the aimed impact point.
        if scene_dist(role.x, role.y, proj.aim_x, proj.aim_y) > proj.hit_radius {
            role.pending_events.push(format!("pmiss {}", proj.npc_id));
            continue;
        }
        let npc_opt = npcs.iter_mut().find(|n| n.id == proj.npc_id);
        if let Some(ev) = apply_npc_skill_hit_to_player_with_team(
            now,
            proj.npc_id,
            proj.npc_series,
            proj.npc_ar,
            npc_opt,
            &proj.target_acct,
            role,
            player_tables,
            ground_items,
            next_uid,
            team_leaders,
            &proj.eval,
            proj.is_melee,
            proj.uses_ar,
            proj.seed,
            around,
        ) {
            deaths.push(ev);
        }
    }
    deaths
}

/// Returns any NPCs killed by Poison DoT this tick so the caller can run unified death handling (`OnDeath`, drops, EXP, F12).
#[allow(clippy::too_many_arguments)]
pub fn tick_npcs(
    now: u64,
    accounts: &mut HashMap<String, Account>,
    npcs: &mut [NpcInstance],
    gold_templates: &NpcGoldTemplateTable,
    player_tables: &crate::player::PlayerTables,
    ground_items: &mut Vec<GroundItem>,
    next_uid: &AtomicU32,
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    safe_zones: &impl Lookup<i32, SafeCells>,
    team_leaders: &HashMap<String, String>,
) -> Vec<NpcDeathEvent> {
    let mut local_projs = Vec::new();
    tick_npcs_with_skills(
        now,
        None,
        &mut local_projs,
        accounts,
        npcs,
        gold_templates,
        player_tables,
        ground_items,
        next_uid,
        obstacles,
        safe_zones,
        team_leaders,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn tick_npcs_with_skills(
    now: u64,
    root: Option<&DataRoot>,
    npc_projectiles: &mut Vec<PendingNpcProjectile>,
    accounts: &mut HashMap<String, Account>,
    npcs: &mut [NpcInstance],
    gold_templates: &NpcGoldTemplateTable,
    player_tables: &crate::player::PlayerTables,
    ground_items: &mut Vec<GroundItem>,
    next_uid: &AtomicU32,
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    safe_zones: &impl Lookup<i32, SafeCells>,
    team_leaders: &HashMap<String, String>,
) -> Vec<NpcDeathEvent> {
    tick_npcs_with_skill_casts(
        now,
        root,
        npc_projectiles,
        None,
        accounts,
        npcs,
        gold_templates,
        player_tables,
        ground_items,
        next_uid,
        obstacles,
        safe_zones,
        team_leaders,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn tick_npcs_with_skill_casts(
    now: u64,
    root: Option<&DataRoot>,
    npc_projectiles: &mut Vec<PendingNpcProjectile>,
    mut npc_skill_casts: Option<&mut Vec<PendingNpcSkillCast>>,
    accounts: &mut HashMap<String, Account>,
    npcs: &mut [NpcInstance],
    gold_templates: &NpcGoldTemplateTable,
    player_tables: &crate::player::PlayerTables,
    ground_items: &mut Vec<GroundItem>,
    next_uid: &AtomicU32,
    obstacles: &impl Lookup<CellKey, jx_data::Obstacles>,
    safe_zones: &impl Lookup<i32, SafeCells>,
    team_leaders: &HashMap<String, String>,
) -> Vec<NpcDeathEvent> {
    let mut poison_deaths = Vec::new();
    let mut world_ncasts: Vec<(i32, String)> = Vec::new();
    // Pre-index online combat-ready players per world so aggressive NPCs (`AIMode 1..=3`)
    // can scan nearby targets in O(players_on_map) without scanning accounts on empty maps.
    let mut combat_players: HashMap<i32, Vec<(String, i32, i32, i32)>> = HashMap::new();
    for (acct, acc) in accounts.iter() {
        let Some(role) = acc.role.as_ref() else {
            continue;
        };
        if role.stats.fight_state == 0 || role.stats.is_dead() {
            continue;
        }
        let in_safe = safe_zones
            .get(&role.world)
            .is_some_and(|s| s.contains(&(role.x.div_euclid(32), role.y.div_euclid(32))));
        if in_safe {
            continue;
        }
        combat_players
            .entry(role.world)
            .or_default()
            .push((acct.clone(), role.x, role.y, role.stats.cur_camp));
    }
    for npc in npcs.iter_mut() {
        let action_busy = match npc.state {
            NpcState::Dead { revive_at, .. } => {
                if now >= revive_at {
                    // Ensure gold/elite data is reverted before rolling fresh KNpcGold::RandChangeGold()
                    npc.recover_gold_data();
                    npc.hp = npc.hp_max;
                    npc.x = npc.spawn_x;
                    npc.y = npc.spawn_y;
                    npc.aggro = None;
                    npc.patrol_target = None;
                    npc.next_patrol_tick = now + 54;
                    npc.next_ai_tick = 0;
                    npc.patrol_is_chase = false;
                    npc.status.slow_until = 0;
                    npc.status.stun_until = 0;
                    npc.status.poison_ticks = 0;
                    npc.status.poison_dmg = 0;
                    npc.status.poison_interval = 0;
                    npc.status.poison_caster = None;
                    npc.status.curses.clear();
                    npc.death_calc_exp.clear();
                    npc.state = NpcState::Stand;
                    let seed = now ^ ((npc.id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    npc.rand_change_gold(seed, gold_templates);
                }
                continue;
            }
            NpcState::Hurt { until } | NpcState::Attack { until } => {
                if now >= until {
                    npc.state = NpcState::Stand;
                    false
                } else {
                    true
                }
            }
            NpcState::Stand | NpcState::Walk => false,
        };

        if npc.kind != 0 {
            continue;
        }

        npc.prune_curses(now);
        npc.death_calc_exp.active();

        // Mirrors `KNpc::ProcessState` (`jx_linux_y` `0x0809f6f0`): natural life replenish + curse_life_replenish_v every 10 frames.
        if now % 10 == 0 && npc.hp > 0 {
            let eff = npc.life_replenish + npc.status.curse_life_replenish_v(now);
            if eff != 0 {
                npc.hp = (npc.hp + eff).clamp(1, npc.hp_max);
            }
        }

        // Five-Elements Poison DoT (Độc sát) — runs every tick regardless of Hurt/Attack animation
        // so continuous hits or mob swings never pause poison damage.
        if npc.status.poison_ticks > 0 && now >= npc.status.next_poison_tick {
            let pdmg = npc.apply_resist(npc.status.poison_dmg, Some(crate::player::SkillElement::Poison));
            npc.status.poison_ticks -= 1;
            let iv = if npc.status.poison_interval > 0 { npc.status.poison_interval } else { 18 };
            npc.status.next_poison_tick = now + iv;
            let credit_acct = npc.aggro.clone().or_else(|| npc.status.poison_caster.clone());
            if npc.status.poison_ticks == 0 {
                npc.status.poison_dmg = 0;
                npc.status.poison_interval = 0;
                npc.status.poison_caster = None;
            }
            if let Some(ref acct) = credit_acct {
                let key = party_key_from(team_leaders, acct);
                npc.record_damage(key, pdmg);
            }
            npc.hp = (npc.hp - pdmg).max(0);
            if let Some(ref acct) = credit_acct {
                if let Some(role) = accounts.get_mut(acct).and_then(|a| a.role.as_mut()) {
                    role.pending_events
                        .push(format!("hit {} {} {} {} elem=poison", npc.id, pdmg, npc.hp, npc.hp_max));
                }
            }
            if npc.hp <= 0 {
                npc.state = NpcState::Dead {
                    death_tick: now,
                    revive_at: now + npc.revive_ticks,
                };
                npc.aggro = None;
                npc.status.poison_caster = None;
                let damage_records = npc.death_calc_exp.take_entries();
                if let Some(acct) = credit_acct {
                    let prev_temps = accounts
                        .get(&acct)
                        .and_then(|a| a.role.as_ref())
                        .map(|r| {
                            [
                                r.stats.task_temps.get(&28).copied().unwrap_or(0),
                                r.stats.task_temps.get(&29).copied().unwrap_or(0),
                                r.stats.task_temps.get(&30).copied().unwrap_or(0),
                            ]
                        })
                        .unwrap_or([0, 0, 0]);
                    poison_deaths.push(NpcDeathEvent {
                        acct,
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
                }
                npc.recover_gold_data();
                continue;
            }
        }
        if action_busy {
            continue;
        }
        // Five-Elements Lightning Stun (Lôi sát choáng)
        if now < npc.status.stun_until {
            npc.state = NpcState::Stand;
            continue;
        }

        let leash = if npc.active_radius > 0 {
            npc.active_radius as f64
        } else {
            550.0
        };

        // Proactive aggro for aggressive monsters (`AIMode 1..=3`, mirrors `KNpcAI::ProcessAIType01..03`).
        if npc.aggro.is_none() && npc.is_aggressive() {
            if let Some(players) = combat_players.get(&npc.world) {
                let vision = npc.vision_radius as f64;
                let mut best: Option<(f64, &str)> = None;
                for (acct, px, py, pcamp) in players {
                    if !is_hostile_camp(None, *pcamp) {
                        continue;
                    }
                    let dist = scene_dist(npc.x, npc.y, *px, *py);
                    if dist > vision {
                        continue;
                    }
                    if scene_dist(*px, *py, npc.spawn_x, npc.spawn_y) > leash {
                        continue;
                    }
                    if best.is_none_or(|(bd, _)| dist < bd) {
                        best = Some((dist, acct.as_str()));
                    }
                }
                if let Some((_, best_acct)) = best {
                    npc.aggro = Some(best_acct.to_string());
                    npc.patrol_target = None;
                    npc.next_attack_tick = now + 8;
                }
            }
        }

        let mut ai_rng_state = now
            ^ ((npc.id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ (npc.ai_max_time as u64);
        let mut ai_rng = |n: u32| -> u32 {
            if n <= 1 {
                return 0;
            }
            ai_rng_state = ai_rng_state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((ai_rng_state >> 32) % n as u64) as u32
        };
        let mut ai_add_life_time = 0i32;

        if let Some(ref acct) = npc.aggro.clone() {
            if !npc.can_attack() {
                npc.patrol_target = None;
                npc.patrol_is_chase = false;
                npc.aggro = None;
                continue;
            }
            let (target_dead, target_peaceful, target_valid) = match accounts.get(acct).and_then(|a| a.role.as_ref()) {
                Some(r) => {
                    let dead = r.stats.is_dead();
                    let peaceful = r.stats.fight_state == 0;
                    let valid = r.world == npc.world
                        && !dead
                        && !peaceful
                        && !safe_zones
                            .get(&npc.world)
                            .is_some_and(|s| s.contains(&(r.x.div_euclid(32), r.y.div_euclid(32))))
                        && scene_dist(r.x, r.y, npc.spawn_x, npc.spawn_y) <= leash;
                    (dead, peaceful, valid)
                }
                None => (true, false, false),
            };
            npc.check_attack_target(None, target_dead, target_peaceful);
            if !target_valid || npc.aggro.is_none() {
                npc.patrol_target = None;
                npc.patrol_is_chase = false;
                npc.next_ai_tick = 0;
                npc.aggro = None;
                continue;
            }
            let Some(role) = accounts.get_mut(acct).and_then(|a| a.role.as_mut()) else {
                npc.patrol_target = None;
                npc.patrol_is_chase = false;
                npc.aggro = None;
                continue;
            };
            // Mirror `KNpc::Activate` (`0x080a3120`):
            // 1) Run `KNpcAI::Activate` (`0x080a92d0`) -> `ProcCommand` when `now >= m_NextAITime`.
            // 2) Run `OnWalk` (`0x0809b480`) once per tick for any active `do_walk` destination.
            if now >= npc.next_ai_tick {
                npc.next_ai_tick = now + npc.ai_max_time as u64;
                let dist = scene_dist(npc.x, npc.y, role.x, role.y);
                let skill_radius = |sid: u16, slv: i32| -> i32 {
                    if sid == 0 {
                        return 0;
                    }
                    let r = match root {
                        Some(r) => player_tables.skill_range_at_level(r, sid, slv),
                        None => player_tables
                            .skill_def(sid)
                            .map(|d| d.attack_radius)
                            .unwrap_or(112),
                    };
                    r.max(112)
                };
                // Mirror `KNpc::LoadDataFromTemplate` (`0x0809ffe0`):
                // `m_AiParam[10] = max(attack_radius across m_Skills[1..=4])^2`.
                let max_atk_radius = npc
                    .skills
                    .iter()
                    .map(|&(sid, slv)| skill_radius(sid, slv))
                    .max()
                    .unwrap_or(0)
                    .max(112);
                let dist_sq = {
                    let dx = (role.x - npc.x) as i64;
                    let dy = (role.y - npc.y) as i64;
                    dx * dx + dy * dy
                };
                let atk_range_sq = (max_atk_radius as i64) * (max_atk_radius as i64);
                let decision = npc.process_ai_type(
                    true,
                    dist_sq,
                    atk_range_sq,
                    role.x,
                    role.y,
                    &mut ai_add_life_time,
                    &mut ai_rng,
                );
                match decision {
                    AiDecision::Idle => {
                        // In `KNpcAI::ProcessAIType01`, returning early leaves any active `do_walk` running.
                    }
                    AiDecision::CommonAction => {
                        if let Some((px, py)) = npc.common_action(&mut ai_rng) {
                            let in_safe = safe_zones
                                .get(&npc.world)
                                .is_some_and(|sz| sz.contains(&(px.div_euclid(32), py.div_euclid(32))));
                            let spd = (npc.walk_speed.max(5)
                                * (100 + npc.status.curse_walk_speed_p(now)).clamp(10, 300)
                                / 100)
                                .max(1);
                            let spd = if now < npc.status.slow_until {
                                (spd / 2).max(2)
                            } else {
                                spd
                            };
                            if !in_safe
                                && walkable(obstacles, npc.world, px, py)
                                && scene_dist(npc.x, npc.y, px, py) > spd as f64
                            {
                                npc.patrol_target = Some((px, py));
                                npc.patrol_is_chase = false;
                                npc.next_patrol_tick = now + 54;
                            } else {
                                npc.patrol_target = None;
                                npc.patrol_is_chase = false;
                                npc.state = NpcState::Stand;
                                continue;
                            }
                        } else {
                            npc.patrol_target = None;
                            npc.patrol_is_chase = false;
                            npc.state = NpcState::Stand;
                            continue;
                        }
                    }
                    AiDecision::ReturnToOrigin => {
                        npc.patrol_target = None;
                        npc.patrol_is_chase = false;
                        npc.aggro = None;
                        if let Some((nx, ny)) = step_toward(npc.x, npc.y, npc.spawn_x, npc.spawn_y, npc.walk_speed.max(5), npc.world, obstacles, false) {
                            npc.x = nx;
                            npc.y = ny;
                            npc.state = NpcState::Walk;
                        } else {
                            npc.state = NpcState::Stand;
                        }
                        continue;
                    }
                    AiDecision::Flee(fx, fy) => {
                        npc.patrol_target = None;
                        npc.patrol_is_chase = false;
                        let spd = (npc.walk_speed.max(5) * (100 + npc.status.curse_walk_speed_p(now)).clamp(10, 300) / 100).max(1);
                        let spd = if now < npc.status.slow_until { (spd / 2).max(2) } else { spd };
                        if let Some((nx, ny)) = step_toward(npc.x, npc.y, fx, fy, spd, npc.world, obstacles, false) {
                            let enters_safe = safe_zones
                                .get(&npc.world)
                                .is_some_and(|s| s.contains(&(nx.div_euclid(32), ny.div_euclid(32))));
                            if !enters_safe {
                                npc.x = nx;
                                npc.y = ny;
                                npc.state = NpcState::Walk;
                            } else {
                                npc.state = NpcState::Stand;
                            }
                        } else {
                            npc.state = NpcState::Stand;
                        }
                        continue;
                    }
                    AiDecision::SelfHealSkill(_slot) => {
                        npc.patrol_target = None;
                        npc.patrol_is_chase = false;
                        if now >= npc.next_attack_tick {
                            npc.hp = (npc.hp + npc.hp_max / 4).min(npc.hp_max);
                            let base_cast = npc.cast_frame.max(npc.attack_frame).max(1) as i32;
                            let cast_mod = npc.status.curse_cast_speed_v(now);
                            npc.next_attack_tick =
                                now + crate::player::action_total_frames(base_cast, cast_mod) as u64;
                            npc.state = NpcState::Attack { until: now + 10 };
                        }
                        continue;
                    }
                    AiDecision::FollowAttack { skill_slot: chosen_slot } => {
                        let active_slot = if chosen_slot >= 1 && chosen_slot <= 4 && npc.skills[chosen_slot - 1].0 > 0 {
                            chosen_slot
                        } else {
                            1
                        };
                        let skill_atk_radius = skill_radius(
                            npc.skills[active_slot - 1].0,
                            npc.skills[active_slot - 1].1,
                        )
                        .max(112);
                        let follow_action = npc.follow_attack(
                            role.x,
                            role.y,
                            active_slot,
                            skill_atk_radius,
                            false,
                            false,
                            (now % 4) as u32,
                        );
                        let (walk_goal_x, walk_goal_y) = match follow_action {
                            FollowAttackAction::WalkTo { x, y } => (x, y),
                            _ => (role.x, role.y),
                        };
                        let too_close_reposition = matches!(follow_action, FollowAttackAction::WalkTo { .. }) && dist <= 32.0;
                        let can_ranged_cast = matches!(follow_action, FollowAttackAction::CastSkill { .. }) && dist > 112.0;
                        if !too_close_reposition && dist <= skill_atk_radius as f64 && (dist <= 112.0 || can_ranged_cast) {
                            npc.patrol_target = None;
                            npc.patrol_is_chase = false;
                            if now >= npc.next_attack_tick {
                                npc.state = NpcState::Attack { until: now + 10 };
                                role.last_combat_tick = now;
                                let seed = now ^ ((npc.id as u64) << 16);
                                let raw = damage_roll(npc.min_dmg, npc.max_dmg, seed ^ 0x55AA);
                                let (used_skill_id, used_skill_lv) = match follow_action {
                                    FollowAttackAction::CastSkill { skill_id, skill_lv } => (skill_id, skill_lv.max(1)),
                                    _ => (npc.skills[0].0, npc.skills[0].1.max(1)),
                                };
                                let sdef = (used_skill_id > 0)
                                    .then(|| player_tables.skill_def(used_skill_id))
                                    .flatten();
                                let resolved_opt = match (root, sdef) {
                                    (Some(r), Some(d)) => Some(d.resolved_at_level(r, used_skill_lv)),
                                    _ => None,
                                };
                                let active_def = resolved_opt.as_ref().or(sdef);
                                let use_server_missiles = npc_skill_casts.is_some()
                                    && resolved_opt.as_ref().is_some_and(|d| d.uses_server_missiles())
                                    && !crate::player::CharacterStats::is_basic_attack(used_skill_id);
                                let mut eval = match (root, active_def) {
                                    (Some(r), Some(d)) => crate::player::SkillDef::evaluate_skill_damage(
                                        r,
                                        Some(d),
                                        used_skill_id,
                                        raw,
                                        used_skill_lv,
                                        seed ^ 0x5A5A,
                                    ),
                                    _ => crate::player::EvaluatedSkillDamage {
                                        phys_dmg: raw,
                                        is_outer: true,
                                        series: npc.series as i32,
                                        ..Default::default()
                                    },
                                };
                                npc.apply_base_elem_damage(&mut eval, seed ^ 0xBA5E);
                                // `KNpc::CalcPhysicsAttribDamage` (`0x0809272b`) checks `m_Kind == kind_player` (`1`)
                                // before calling `GetWeaponEnhance()`; NPCs never apply `addphysicsdamage_p`.
                                let deadly_p = npc.status.curse_deadly_strike_p(now);
                                if deadly_p != 0 {
                                    eval.deadly_pct = (eval.deadly_pct + deadly_p).max(0);
                                }
                                let eff_npc_ar = ((npc.ar as i64) * (100 + npc.status.curse_ar_pct(now) as i64).max(0) / 100) as i32;
                                let is_melee = active_def.map(|d| d.is_melee).unwrap_or(true);
                                let uses_ar = active_def.map(|d| d.is_use_ar).unwrap_or(true);
                                npc.next_attack_tick = if matches!(follow_action, FollowAttackAction::CastSkill { .. })
                                    && (dist > 112.0 || !is_melee)
                                {
                                    let base_cast = npc.cast_frame.max(npc.attack_frame).max(1) as i32;
                                    let cast_mod = npc.status.curse_cast_speed_v(now);
                                    now + crate::player::action_total_frames(base_cast, cast_mod) as u64
                                } else {
                                    now + npc.attack_frame.max(1)
                                };
                                if used_skill_id > 0
                                    && !crate::player::CharacterStats::is_basic_attack(used_skill_id)
                                {
                                    let dx = (role.x - npc.x) as f32;
                                    let dy = (role.y - npc.y) as f32;
                                    let angle = dy.atan2(dx).rem_euclid(std::f32::consts::TAU);
                                    let dir = ((angle / (std::f32::consts::TAU / 8.0)).round() as i32).rem_euclid(8);
                                    if use_server_missiles {
                                        world_ncasts.push((
                                            npc.world,
                                            format!(
                                                "ncast {} {} {} {} {} {} {} {} srv",
                                                npc.id, used_skill_id, dir, npc.x, npc.y, role.x, role.y, used_skill_lv
                                            ),
                                        ));
                                    } else if dist > 112.0
                                        || !is_melee
                                        || matches!(sdef.map(|d| d.skill_style), Some(1))
                                    {
                                        world_ncasts.push((
                                            npc.world,
                                            format!(
                                                "ncast {} {} {} {} {} {} {} {}",
                                                npc.id, used_skill_id, dir, npc.x, npc.y, role.x, role.y, used_skill_lv
                                            ),
                                        ));
                                    }
                                }
                                if use_server_missiles {
                                    npc_skill_casts
                                        .as_deref_mut()
                                        .expect("checked is_some")
                                        .push(PendingNpcSkillCast {
                                            npc_id: npc.id,
                                            npc_world: npc.world,
                                            npc_series: npc.series as i32,
                                            npc_min_dmg: npc.min_dmg,
                                            npc_max_dmg: npc.max_dmg,
                                            npc_ar: eff_npc_ar,
                                            target_acct: acct.clone(),
                                            skill_id: used_skill_id,
                                            skill_lv: used_skill_lv,
                                            resolved: resolved_opt.expect("checked is_some"),
                                            start_x: npc.x,
                                            start_y: npc.y,
                                            aim_x: role.x,
                                            aim_y: role.y,
                                            uses_ar,
                                            eval,
                                            seed,
                                        });
                                } else {
                                    let flight = active_def
                                        .filter(|d| !is_melee && d.missle_move_kind != 0 && d.missle_speed > 0)
                                        .map(|d| d.projectile_flight_frames(used_skill_id, dist).max(1))
                                        .unwrap_or(0);
                                    if flight > 0 {
                                        let hit_radius = active_def
                                            .map(|d| (d.missle_dmg_range.max(1) * 32) as f64)
                                            .unwrap_or(64.0)
                                            .max(48.0);
                                        npc_projectiles.push(PendingNpcProjectile {
                                            npc_id: npc.id,
                                            npc_world: npc.world,
                                            npc_series: npc.series as i32,
                                            npc_ar: eff_npc_ar,
                                            target_acct: acct.clone(),
                                            skill_id: used_skill_id,
                                            skill_lv: used_skill_lv,
                                            start_x: npc.x,
                                            start_y: npc.y,
                                            aim_x: role.x,
                                            aim_y: role.y,
                                            hit_radius,
                                            arrive_tick: now + flight,
                                            is_melee: false,
                                            uses_ar,
                                            eval,
                                            seed,
                                        });
                                    } else {
                                        let around = combat_players
                                            .get(&role.world)
                                            .map(|ps| around_teammate_count_for_hit(team_leaders, ps, acct, role.x, role.y))
                                            .unwrap_or(0);
                                        if let Some(ev) = apply_npc_skill_hit_to_player_with_team(
                                            now,
                                            npc.id,
                                            npc.series as i32,
                                            eff_npc_ar,
                                            Some(npc),
                                            acct,
                                            role,
                                            player_tables,
                                            ground_items,
                                            next_uid,
                                            team_leaders,
                                            &eval,
                                            is_melee,
                                            uses_ar,
                                            seed,
                                            around,
                                        ) {
                                            poison_deaths.push(ev);
                                        }
                                        if role.stats.life <= 0 {
                                            npc.aggro = None;
                                        }
                                    }
                                }
                            } else if npc.state == NpcState::Walk {
                                npc.state = NpcState::Stand;
                            }
                            continue;
                        }
                        npc.patrol_target = Some((walk_goal_x, walk_goal_y));
                        npc.patrol_is_chase = true;
                        npc.next_patrol_tick = now + 54;
                    }
                }
            }
            // Phase 2: step once per tick toward any active `do_walk` destination (`KNpc::OnWalk`).
            if let Some((px, py)) = npc.patrol_target {
                let spd = (npc.walk_speed.max(5)
                    * (100 + npc.status.curse_walk_speed_p(now)).clamp(10, 300)
                    / 100)
                    .max(1);
                let spd = if now < npc.status.slow_until {
                    (spd / 2).max(2)
                } else {
                    spd
                };
                if now >= npc.next_patrol_tick || scene_dist(npc.x, npc.y, px, py) <= spd as f64 {
                    npc.patrol_target = None;
                    npc.patrol_is_chase = false;
                    npc.state = NpcState::Stand;
                } else if let Some((nx, ny)) = step_toward(
                    npc.x,
                    npc.y,
                    px,
                    py,
                    spd,
                    npc.world,
                    obstacles,
                    npc.patrol_is_chase || !walkable(obstacles, npc.world, npc.x, npc.y),
                ) {
                    let enters_safe = safe_zones
                        .get(&npc.world)
                        .is_some_and(|s| s.contains(&(nx.div_euclid(32), ny.div_euclid(32))));
                    if enters_safe {
                        npc.patrol_target = None;
                        if npc.patrol_is_chase {
                            npc.aggro = None;
                        }
                        npc.patrol_is_chase = false;
                        npc.state = NpcState::Stand;
                    } else {
                        npc.x = nx;
                        npc.y = ny;
                        npc.state = NpcState::Walk;
                    }
                } else {
                    npc.patrol_target = None;
                    npc.patrol_is_chase = false;
                    npc.state = NpcState::Stand;
                }
            } else if npc.state == NpcState::Walk {
                npc.state = NpcState::Stand;
            }
        } else if npc.walk_speed > 0 && npc.can_attack() {
            let idle_decision = npc.process_ai_type(
                false,
                i64::MAX,
                0,
                npc.spawn_x,
                npc.spawn_y,
                &mut ai_add_life_time,
                &mut ai_rng,
            );
            if idle_decision == AiDecision::ReturnToOrigin {
                if let Some((nx, ny)) = step_toward(npc.x, npc.y, npc.spawn_x, npc.spawn_y, npc.walk_speed.max(5), npc.world, obstacles, false) {
                    npc.x = nx;
                    npc.y = ny;
                    npc.state = NpcState::Walk;
                } else {
                    npc.state = NpcState::Stand;
                }
                continue;
            }
            if npc.patrol_target.is_none() && now >= npc.next_patrol_tick {
                let candidate = if idle_decision == AiDecision::CommonAction {
                    npc.common_action(&mut ai_rng)
                } else {
                    let s = now ^ ((npc.id as u64).wrapping_mul(0x9E37_79B9));
                    let ox = (rng_percent(s) * 256 / 100) - 128;
                    let oy = (rng_percent(s ^ 0x5A5A_A5A5) * 256 / 100) - 128;
                    Some((npc.spawn_x + ox, npc.spawn_y + oy))
                };
                if let Some((px, py)) = candidate {
                    let in_safe = safe_zones
                        .get(&npc.world)
                        .is_some_and(|sz| sz.contains(&(px.div_euclid(32), py.div_euclid(32))));
                    let moved = (px - npc.spawn_x).abs().max((py - npc.spawn_y).abs()) >= 32;
                    if !in_safe && walkable(obstacles, npc.world, px, py) && moved {
                        npc.patrol_target = Some((px, py));
                    } else {
                        npc.next_patrol_tick = now + 54;
                    }
                } else {
                    npc.next_patrol_tick = now + 54;
                }
            }
            if let Some((gx, gy)) = npc.patrol_target {
                let spd = npc.walk_speed.max(3);
                if scene_dist(npc.x, npc.y, gx, gy) <= spd as f64 {
                    npc.patrol_target = None;
                    npc.state = NpcState::Stand;
                    npc.next_patrol_tick = now + 72 + (rng_percent(now ^ npc.id as u64) as u64 % 72);
                } else if let Some((nx, ny)) = step_toward(npc.x, npc.y, gx, gy, spd, npc.world, obstacles, false) {
                    let enters_safe = safe_zones
                        .get(&npc.world)
                        .is_some_and(|s| s.contains(&(nx.div_euclid(32), ny.div_euclid(32))));
                    if enters_safe {
                        npc.patrol_target = None;
                        npc.state = NpcState::Stand;
                        npc.next_patrol_tick = now + 90;
                    } else {
                        npc.x = nx;
                        npc.y = ny;
                        npc.state = NpcState::Walk;
                    }
                } else {
                    npc.patrol_target = None;
                    npc.state = NpcState::Stand;
                    npc.next_patrol_tick = now + 54;
                }
            }
        } else if npc.x != npc.spawn_x || npc.y != npc.spawn_y {
            if let Some((nx, ny)) = step_toward(
                npc.x,
                npc.y,
                npc.spawn_x,
                npc.spawn_y,
                npc.walk_speed.max(5),
                npc.world,
                obstacles,
                false,
            ) {
                npc.x = nx;
                npc.y = ny;
                npc.state = NpcState::Walk;
            } else {
                npc.x = npc.spawn_x;
                npc.y = npc.spawn_y;
                npc.state = NpcState::Stand;
            }
        }
    }
    for (wid, line) in world_ncasts {
        for acc in accounts.values_mut() {
            if let Some(role) = acc.role.as_mut() {
                if role.world == wid {
                    role.pending_events.push(line.clone());
                }
            }
        }
    }
    poison_deaths
}

#[cfg(test)]
mod tests {
    use crate::player::PlayerTables;
    use std::collections::HashSet;
    use jx_data::Obstacles;
    use super::*;
    use std::path::Path;

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn gold_npc_templates_load_and_follow_minhphung_defense_and_revive_lifecycle() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let gold_templates = jx_legacy_loader::load_npc_gold_templates(&root);
        assert_eq!(gold_templates.len(), 16, "expected 16 rows in SHXT 2006 NpcGoldTemplate.txt");
        for tpl in &gold_templates.rows {
            assert!(tpl.def_mul >= 2, "gold defense multiplier should be >= 2");
            assert!(tpl.ar_mul >= 2, "gold AR multiplier should be >= 2");
            assert!(tpl.phys_res >= 50, "gold physical resist should be >= 50%");
            assert!(tpl.fire_res >= 50 && tpl.cold_res >= 50 && tpl.light_res >= 50 && tpl.poison_res >= 50);
        }

        let slots = crate::world::load_worlds(&root);
        let slot = slots.iter().find(|s| s.id == 53).expect("Ba Lăng Huyện");
        let map = crate::region::load_map(&root, slot).expect("load map 53");
        let templates = jx_legacy_loader::load_npc_templates(&root);
        let mut npcs = build_npcs(&root, &[map], &templates);

        // Authentic Minh Phụng: bSpecialNpc spawns start as normal (elite == 0), NOT pre-promoted
        let special_count = npcs.iter().filter(|n| n.can_be_gold).count();
        assert_eq!(special_count, 2, "Ba Lăng Huyện has 2 bSpecialNpc spawns");
        assert!(
            npcs.iter().all(|n| n.elite != 1),
            "no monster should be pre-promoted to elite=1 before revive"
        );

        // Apply a gold template to a special spawn: defense doubles, 50%+ resist halves damage
        let idx = npcs.iter().position(|n| n.can_be_gold).unwrap();
        let base_def = npcs[idx].def;
        let base_hp = npcs[idx].hp_max;
        let base_name = npcs[idx].name.clone();
        let base_phys_res = npcs[idx].phys_res;
        let base_phys_dmg = npcs[idx].apply_resist(100, None);
        assert_eq!(base_phys_dmg, 100 - base_phys_res);

        npcs[idx].apply_gold_template(0, &gold_templates.rows[0]);
        assert_eq!(npcs[idx].elite, 1);
        assert_eq!(npcs[idx].name, format!("[Tinh Anh] {base_name}"));
        assert_eq!(npcs[idx].def, base_def * gold_templates.rows[0].def_mul);
        assert_eq!(npcs[idx].hp_max, base_hp * gold_templates.rows[0].life_mul);
        assert_eq!(npcs[idx].apply_resist(100, None), 50);
        assert_eq!(npcs[idx].apply_resist(100, Some(crate::player::SkillElement::Fire)), 50);

        // On death, RecoverBackData() reverts to normal stats (including base resists from NpcS.txt)
        npcs[idx].recover_gold_data();
        assert_eq!(npcs[idx].elite, 0);
        assert_eq!(npcs[idx].gold_type, None);
        assert_eq!(npcs[idx].name, base_name);
        assert_eq!(npcs[idx].def, base_def);
        assert_eq!(npcs[idx].hp_max, base_hp);
        assert_eq!(npcs[idx].phys_res, base_phys_res);
        assert_eq!(npcs[idx].apply_resist(100, None), base_phys_dmg);

        // Across 200 revives, a bSpecialNpc spawn rolls ~20% elite (never 100% continuous)
        let mut gold_hits = 0usize;
        for trial in 1..=200u64 {
            npcs[idx].recover_gold_data();
            if npcs[idx].rand_change_gold(trial * 7919, &gold_templates) {
                gold_hits += 1;
            }
        }
        assert!(
            (20..=65).contains(&gold_hits),
            "expected ~20% (40/200) gold revives, got {gold_hits}/200"
        );

        // Non-special spawns never turn elite on revive
        let normal_idx = npcs.iter().position(|n| n.kind == 0 && !n.can_be_gold && n.elite == 0).unwrap();
        for trial in 1..=50u64 {
            assert!(!npcs[normal_idx].rand_change_gold(trial * 7919, &gold_templates));
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn aggressive_npcs_auto_aggro_while_passive_and_safe_zone_stay_calm() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let templates = jx_legacy_loader::load_npc_templates(&root);
        assert!(
            templates.rows.iter().any(|t| t.kind == 0 && matches!(t.ai_mode, 1..=3) && t.vision_radius > 0),
            "expected aggressive Kind=0 templates parsed from NpcS.txt"
        );
        assert!(
            templates.rows.iter().any(|t| t.kind == 0 && t.ai_mode >= 4),
            "expected passive Kind=0 templates parsed from NpcS.txt"
        );

        let tables = jx_legacy_loader::load_player_tables(&root);
        let make_npc = |id: u32, ai_mode: i32, x: i32, y: i32| NpcInstance {
            id,
            world: 53,
            template: 0,
            name: "TestMob".into(),
            base_name: "TestMob".into(),
            script: String::new(),
            kind: 0,
            level: 10,
            cur_frame: 0,
            spawn_x: x,
            spawn_y: y,
            x,
            y,
            hp: 500,
            hp_max: 500,
            exp: 100,
            ar: 100,
            def: 20,
            min_dmg: 10,
            max_dmg: 20,
            walk_speed: 6,
            run_speed: 10,
            attack_frame: 20,
            cast_frame: 20,
            ai_mode,
            ai_params: [0; 9],
            ai_max_time: 25,
            vision_radius: 400,
            active_radius: 700,
            current_active_radius: 700,
            skills: [(0, 0); 4],
            aura_skill: (0, 0),
            passive_skill: (0, 0),
            base_elem_damage: NpcBaseElemDamage::default(),
            can_be_gold: false,
            elite: 0,
            gold_type: None,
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
            base_hp_max: 500,
            base_exp: 100,
            base_ar: 100,
            base_def: 20,
            base_min_dmg: 10,
            base_max_dmg: 20,
            base_walk_speed: 6,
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
            next_patrol_tick: 999,
            next_ai_tick: 0,
            patrol_is_chase: false,
            status: crate::combat::CombatStatus::default(),
            death_calc_exp: Default::default(),
            cur_camp: None,
        };

        let mut stats = crate::player::CharacterStats::new_wood(&tables);
        stats.fight_state = 1;
        let role = crate::listen::Role {
            name: "tester".into(),
            world: 53,
            x: 10_000,
            y: 10_000,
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
            status: CombatStatus::default(),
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
        };

        let mut accounts = HashMap::new();
        accounts.insert(
            "tester".into(),
            Account {
                password: String::new(),
                role: Some(role),
                active_session: Some(1),
            },
        );
        let gold_templates = NpcGoldTemplateTable::default();
        let player_tables = jx_legacy_loader::load_player_tables(&DataRoot::open("../../data/server").unwrap());
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let obstacles = HashMap::new();
        let mut safe_zones: HashMap<i32, HashSet<(i32, i32)>> = HashMap::new();

        // 1. Aggressive mob in vision (dist=200 <= 400) auto-aggros; passive mob (ai_mode=4) & far mob (dist=500 > 400) do not
        let mut npcs = vec![
            make_npc(1, 3, 10_200, 10_000),
            make_npc(2, 4, 10_200, 10_000),
            make_npc(3, 1, 10_500, 10_000),
        ];
        tick_npcs(
            100,
            &mut accounts,
            &mut npcs,
            &gold_templates,
            &player_tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &HashMap::new(),
        );
        assert_eq!(npcs[0].aggro.as_deref(), Some("tester"), "AIMode=3 must auto-aggro player in VisionRadius");
        assert_eq!(npcs[1].aggro, None, "AIMode=4 (passive) must not auto-aggro");
        assert_eq!(npcs[2].aggro, None, "mob outside VisionRadius must not auto-aggro");

        // 2. Player standing in safe zone or with fight_state=0 must not be auto-aggroed
        let mut npcs_safe = vec![make_npc(4, 1, 10_200, 10_000)];
        safe_zones
            .entry(53)
            .or_default()
            .insert((10_000_i32.div_euclid(32), 10_000_i32.div_euclid(32)));
        tick_npcs(
            101,
            &mut accounts,
            &mut npcs_safe,
            &gold_templates,
            &player_tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &HashMap::new(),
        );
        assert_eq!(npcs_safe[0].aggro, None, "must not aggro player inside safe_zones");

        safe_zones.clear();
        accounts.get_mut("tester").unwrap().role.as_mut().unwrap().stats.fight_state = 0;
        tick_npcs(
            102,
            &mut accounts,
            &mut npcs_safe,
            &gold_templates,
            &player_tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &HashMap::new(),
        );
        assert_eq!(npcs_safe[0].aggro, None, "must not aggro player with fight_state == 0");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn poison_dot_kill_emits_npc_death_event_with_script_and_drops() {
        let mut npc = NpcInstance {
            id: 42,
            template: 1,
            world: 179,
            x: 57909,
            y: 83279,
            spawn_x: 57909,
            spawn_y: 83279,
            name: "罗宵七鬼".into(),
            base_name: "罗宵七鬼".into(),
            level: 30,
            cur_frame: 0,
            kind: 0,
            script: r"\script\江南区\罗霄山\罗霄山
pc\战斗_wul20_罗宵七鬼.lua".into(),
            hp: 5,
            hp_max: 500,
            exp: 350,
            ar: 100,
            def: 20,
            min_dmg: 10,
            max_dmg: 20,
            walk_speed: 6,
            run_speed: 10,
            attack_frame: 20,
            cast_frame: 20,
            ai_mode: 3,
            ai_params: [0; 9],
            ai_max_time: 25,
            vision_radius: 400,
            active_radius: 700,
            current_active_radius: 700,
            skills: [(0, 0); 4],
            aura_skill: (0, 0),
            passive_skill: (0, 0),
            base_elem_damage: NpcBaseElemDamage::default(),
            can_be_gold: false,
            elite: 0,
            gold_type: None,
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
            base_hp_max: 500,
            base_exp: 350,
            base_ar: 100,
            base_def: 20,
            base_min_dmg: 10,
            base_max_dmg: 20,
            base_walk_speed: 6,
            base_has_drops: true,
            base_treasure: 1,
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
            treasure: 1,
            revive_ticks: 960,
            has_drops: true,
            drop_rate_file: String::new(),
            state: NpcState::Stand,
            aggro: Some("matansat".into()),
            next_attack_tick: 999,
            patrol_target: None,
            next_patrol_tick: 999,
            next_ai_tick: 0,
            patrol_is_chase: false,
            status: CombatStatus {
                slow_until: 0,
                stun_until: 0,
                hurt_until: 0,
                poison_ticks: 2,
                poison_dmg: 25,
                next_poison_tick: 100,
                poison_interval: 18,
                poison_caster: Some("matansat".into()),
                curses: Vec::new(),
            },
            death_calc_exp: Default::default(),
            cur_camp: None,
        };
        let mut accounts = HashMap::new();
        let gold_templates = NpcGoldTemplateTable::default();
        let player_tables = jx_legacy_loader::load_player_tables(&DataRoot::open("../../data/server").unwrap());
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let obstacles = HashMap::new();
        let safe_zones = HashMap::new();

        let deaths = tick_npcs(
            100,
            &mut accounts,
            std::slice::from_mut(&mut npc),
            &gold_templates,
            &player_tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &HashMap::new(),
        );
        assert!(npc.state.is_dead());
        assert_eq!(deaths.len(), 1);
        assert_eq!(deaths[0].acct, "matansat");
        assert_eq!(deaths[0].npc_id, 42);
        assert_eq!(deaths[0].exp, 350);
        assert_eq!(
            deaths[0].script,
            r"\script\江南区\罗霄山\罗霄山
pc\战斗_wul20_罗宵七鬼.lua"
        );
        assert!(deaths[0].has_drops);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudu_curses_scale_poison_duration_and_reduce_resistance() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else {
            return;
        };
        let tables = jx_legacy_loader::load_player_tables(&root);
        let s73 = tables.skill_def(73).expect("Vạn Độc Thực Tâm (73)");
        assert!(s73.is_curse(), "skill 73 must be recognized as a curse");
        let c73_lv1 = s73.evaluate_curse(&root, 73, 1);
        assert_eq!(c73_lv1.state_special_id, 7);
        assert_eq!(c73_lv1.duration_frames, 18 * 45);
        assert_eq!(c73_lv1.poison_time_reduce_p, -100);

        let c73_lv20 = s73.evaluate_curse(&root, 73, 20);
        assert_eq!(c73_lv20.duration_frames, 18 * 120);
        assert_eq!(c73_lv20.poison_time_reduce_p, -200);

        let s72 = tables.skill_def(72).expect("Xuyên Tâm Độc Thích (72)");
        assert!(s72.is_curse(), "skill 72 must be recognized as a curse");
        let c72_lv20 = s72.evaluate_curse(&root, 72, 20);
        assert_eq!(c72_lv20.state_special_id, 11);
        assert_eq!(c72_lv20.poison_res_p, -49);
        assert_eq!(c72_lv20.duration_frames, 18 * 90);

        let mut npc = NpcInstance {
            id: 77,
            world: 183,
            template: 1,
            cur_frame: 0,
            kind: 0,
            level: 40,
            elite: 0,
            can_be_gold: false,
            gold_type: None,
            base_name: "TestMob".into(),
            name: "TestMob".into(),
            script: String::new(),
            spawn_x: 1000,
            spawn_y: 1000,
            x: 1000,
            y: 1000,
            hp: 1000,
            hp_max: 1000,
            exp: 100,
            ar: 100,
            def: 100,
            min_dmg: 10,
            max_dmg: 20,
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
            base_elem_damage: NpcBaseElemDamage::default(),
            phys_res: 0,
            fire_res: 0,
            cold_res: 0,
            light_res: 0,
            poison_res: 20,
            phys_res_max: 0,
            fire_res_max: 0,
            cold_res_max: 0,
            light_res_max: 0,
            poison_res_max: 0,
            fatally_strike_res: 0,
            life_replenish: 0,
            hit_recover: 0,
            hurt_frame: 10,
            base_hp_max: 1000,
            base_exp: 100,
            base_ar: 100,
            base_def: 100,
            base_min_dmg: 10,
            base_max_dmg: 20,
            base_walk_speed: 4,
            base_has_drops: false,
            base_treasure: 0,
            base_phys_res: 0,
            base_fire_res: 0,
            base_cold_res: 0,
            base_light_res: 0,
            base_poison_res: 20,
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
            next_attack_tick: 999,
            patrol_target: None,
            next_patrol_tick: 999,
            next_ai_tick: 0,
            patrol_is_chase: false,
            status: crate::combat::CombatStatus::default(),
            death_calc_exp: Default::default(),
            cur_camp: None,
        };

        // Baseline: 60 frames poison stays 60 frames; 100 poison dmg against 20% res -> 80
        assert_eq!(npc.scale_poison_time(60, 100), 60);
        assert_eq!(npc.apply_resist(100, Some(crate::player::SkillElement::Poison)), 80);

        // Apply Vạn Độc Thực Tâm Lv.1 (-100% -> 2x poison duration)
        npc.apply_curse(100, &c73_lv1);
        assert_eq!(npc.scale_poison_time(60, 100), 120);
        assert_eq!(npc.active_curse_state_ids(100), vec![7]);

        // Upgrade to Lv.20 (-200% -> 3x poison duration) and stack Xuyên Tâm Độc Thích Lv.20 (-49% poison res)
        npc.apply_curse(100, &c73_lv20);
        npc.apply_curse(100, &c72_lv20);
        assert_eq!(npc.scale_poison_time(60, 100), 180);
        assert_eq!(npc.active_curse_state_ids(100), vec![7, 11]);
        // 20% base res - 49% curse = -29% -> 100 * 129 / 100 = 129
        assert_eq!(npc.apply_resist(100, Some(crate::player::SkillElement::Poison)), 129);

        // After 120s (2160 frames), both curses expire
        npc.prune_curses(100 + 18 * 120);
        assert!(npc.active_curse_state_ids(100 + 18 * 120).is_empty());
        assert_eq!(npc.scale_poison_time(60, 100 + 18 * 120), 60);
        assert_eq!(npc.apply_resist(100, Some(crate::player::SkillElement::Poison)), 80);

        // Casting Vạn Độc Thực Tâm on an ALREADY poisoned mob immediately extends remaining poison_ticks,
        // and Poison DoT must tick even while the NPC is in Hurt or Attack state.
        npc.hp = 500;
        npc.status.poison_ticks = 6;
        npc.status.poison_dmg = 40;
        npc.status.poison_interval = 10;
        npc.status.next_poison_tick = 200;
        npc.status.poison_caster = Some("wudu".into());
        // KNpc::SetStateSkillEffect (0x080a11b0) does NOT retroactively alter running poison_ticks.
        npc.apply_curse(200, &c73_lv1);
        assert_eq!(npc.status.poison_ticks, 6, "apply_curse must not extend active poison_ticks per 0x080a11b0");

        npc.state = NpcState::Hurt { until: 220 };
        let mut accounts = HashMap::new();
        let gold_templates = NpcGoldTemplateTable::default();
        let player_tables = jx_legacy_loader::load_player_tables(&DataRoot::open("../../data/server").unwrap());
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let obstacles = HashMap::new();
        let safe_zones = HashMap::new();

        tick_npcs(
            200,
            &mut accounts,
            std::slice::from_mut(&mut npc),
            &gold_templates,
            &player_tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &HashMap::new(),
        );
        assert!(npc.hp < 500, "poison DoT must deal damage during Hurt state");
        assert_eq!(npc.status.poison_ticks, 5);

        let hp_after_hurt = npc.hp;
        npc.state = NpcState::Attack { until: 230 };
        tick_npcs(
            210,
            &mut accounts,
            std::slice::from_mut(&mut npc),
            &gold_templates,
            &player_tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &HashMap::new(),
        );
        assert!(npc.hp < hp_after_hurt, "poison DoT must deal damage during Attack state");
        assert_eq!(npc.status.poison_ticks, 4);
    }

    #[test]
    fn death_calc_exp_tracks_three_parties_clamps_and_expires() {
        let mut tracker = NpcDeathCalcExp::default();
        tracker.add_damage("p1", 300);
        tracker.add_damage("p2", 200);
        tracker.add_damage("p3", 100);
        // 4th party is ignored when all 3 slots are occupied.
        tracker.add_damage("p4", 500);
        assert_eq!(tracker.slots[0].attack_acct, "p1");
        assert_eq!(tracker.slots[1].attack_acct, "p2");
        assert_eq!(tracker.slots[2].attack_acct, "p3");

        // Advance 1199 frames; refresh p1 only.
        for _ in 0..(MAX_CALC_EXP_TIME - 1) {
            tracker.active();
        }
        tracker.add_damage("p1", 50);
        assert_eq!(tracker.slots[0].total_damage, 350);
        assert_eq!(tracker.slots[0].time_left, MAX_CALC_EXP_TIME);
        assert_eq!(tracker.slots[1].time_left, 1);

        // One more tick expires p2 and p3, keeping p1.
        tracker.active();
        assert_eq!(tracker.slots[0].attack_acct, "p1");
        assert!(tracker.slots[1].attack_acct.is_empty());
        assert!(tracker.slots[2].attack_acct.is_empty());

        // Freed slot accepts p4.
        tracker.add_damage("p4", 250);
        let entries = tracker.take_entries();
        assert_eq!(entries, vec![("p1".to_string(), 350), ("p4".to_string(), 250)]);
        assert!(tracker.slots.iter().all(|s| s.attack_acct.is_empty() && s.total_damage == 0 && s.time_left == 0));
    }

    #[test]
    fn record_damage_clamps_to_remaining_hp() {
        let mut tracker = NpcDeathCalcExp::default();
        let mut npc_hp = 80;
        let clamp = |hp: i32, raw: i32| raw.max(0).min(hp.max(0));
        tracker.add_damage("a", clamp(npc_hp, 50));
        npc_hp -= 50;
        tracker.add_damage("b", clamp(npc_hp, 9999));
        let entries = tracker.take_entries();
        assert_eq!(entries, vec![("a".to_string(), 50), ("b".to_string(), 30)]);
    }

    fn test_npc() -> NpcInstance {
        NpcInstance {
            id: 1,
            world: 53,
            template: 0,
            name: "Test".into(),
            base_name: "Test".into(),
            script: String::new(),
            kind: 0,
            level: 10,
            elite: 0,
            can_be_gold: false,
            gold_type: None,
            cur_frame: 0,
            spawn_x: 0,
            spawn_y: 0,
            x: 0,
            y: 0,
            hp: 1000,
            hp_max: 1000,
            exp: 100,
            ar: 100,
            def: 100,
            min_dmg: 10,
            max_dmg: 20,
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
            base_elem_damage: NpcBaseElemDamage::default(),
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
            base_hp_max: 1000,
            base_exp: 100,
            base_ar: 100,
            base_def: 100,
            base_min_dmg: 10,
            base_max_dmg: 20,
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
            next_patrol_tick: 0,
            next_ai_tick: 0,
            patrol_is_chase: false,
            status: crate::combat::CombatStatus::default(),
            death_calc_exp: NpcDeathCalcExp::default(),
            cur_camp: None,
        }
    }

    #[test]
    fn do_hurt_follows_jx_linux_y_hit_recover_and_chance() {
        let mut npc = test_npc();
        npc.hurt_frame = 12;
        npc.hit_recover = 100;
        for seed in 0..50u64 {
            assert!(!npc.try_do_hurt(100, seed), "HitRecover >= 100 must never hurt");
        }
        assert_eq!(npc.state, NpcState::Stand);

        npc.hit_recover = 50;
        let hurt_seed = (0..1000u64).find(|&s| rng_percent(s) >= 50).unwrap();
        let no_hurt_seed = (0..1000u64).find(|&s| rng_percent(s) < 50).unwrap();
        assert!(!npc.try_do_hurt(100, no_hurt_seed));
        assert!(npc.try_do_hurt(100, hurt_seed));
        // (12 * (100 - 50) / 100).max(1) = 6 frames
        assert_eq!(npc.state, NpcState::Hurt { until: 106 });
        // Already Hurt -> ignored
        assert!(!npc.try_do_hurt(102, hurt_seed));
    }

    #[test]
    fn apply_resist_respects_resist_max_and_95_cap() {
        let mut npc = test_npc();
        npc.fire_res = 80;
        npc.fire_res_max = 60;
        // KNpc::CalcCurRes (0x08090320): 60 + ((80 - 60) * (95 - 60)) / 400 = 61 -> dmg = 39.
        assert_eq!(npc.apply_resist(100, Some(crate::player::SkillElement::Fire)), 39);

        npc.fire_res = 99;
        npc.fire_res_max = 0; // fallback cap 95
        assert_eq!(npc.apply_resist(100, Some(crate::player::SkillElement::Fire)), 5);

        npc.fire_res = 99;
        npc.fire_res_max = 120; // still capped at 95
        assert_eq!(npc.apply_resist(100, Some(crate::player::SkillElement::Fire)), 5);
    }

    #[test]
    fn recover_gold_data_restores_base_resists_and_regen() {
        let mut npc = test_npc();
        npc.can_be_gold = true;
        npc.gold_type = Some(0);
        npc.base_fire_res = 35;
        npc.base_cold_res = 20;
        npc.base_light_res = 15;
        npc.base_poison_res = 10;
        npc.base_phys_res = 25;
        npc.base_fire_res_max = 75;
        npc.base_life_replenish = 12;
        npc.fire_res = 85;
        npc.fire_res_max = 90;
        npc.life_replenish = 50;

        npc.recover_gold_data();
        assert_eq!(npc.fire_res, 35);
        assert_eq!(npc.cold_res, 20);
        assert_eq!(npc.light_res, 15);
        assert_eq!(npc.poison_res, 10);
        assert_eq!(npc.phys_res, 25);
        assert_eq!(npc.fire_res_max, 75);
        assert_eq!(npc.life_replenish, 12);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn npc_template_and_level_data_load_from_npcs_txt() {
        let Ok(root) = DataRoot::open("../../data/server") else {
            return;
        };
        let tpls = jx_legacy_loader::load_npc_templates(&root);
        let mut eval = NpcLevelScriptEvaluator::new(&root);
        let mut saw_resist = false;
        let mut saw_regen = false;
        let mut saw_hit_recover_100 = false;
        for row in &tpls.rows {
            if row.hit_recover >= 100 {
                saw_hit_recover_100 = true;
            }
            if row.kind != 0 || row.level_script.is_empty() {
                continue;
            }
            if !saw_resist || !saw_regen {
                let s = eval.eval_with_series_and_level_data(
                    &row.level_script,
                    row.series,
                    50,
                    &row.params,
                    &row.level_data,
                );
                if s.fire_res != 0 || s.cold_res != 0 || s.light_res != 0 || s.poison_res != 0 || s.phys_res != 0 {
                    saw_resist = true;
                }
                if s.life_replenish != 0 {
                    saw_regen = true;
                }
            }
            if saw_resist && saw_regen && saw_hit_recover_100 {
                break;
            }
        }
        assert!(saw_resist, "expected at least one NpcS.txt monster with non-zero resist via GetNpcLevelData");
        assert!(saw_regen, "expected at least one NpcS.txt monster with non-zero LifeReplenish via GetNpcLevelData");
        assert!(saw_hit_recover_100, "expected at least one NpcS.txt monster with HitRecover >= 100");
    }

    #[test]
    fn mana_shield_matches_calc_damage_0x0809e790() {
        // Enough mana: deducts from both mana and HP damage.
        assert_eq!(apply_mana_shield(100, 80, 30), (70, 50));
        // Insufficient mana: mana becomes 0, HP damage is NOT reduced.
        assert_eq!(apply_mana_shield(100, 20, 30), (100, 0));
        // Zero/disabled shield: unchanged.
        assert_eq!(apply_mana_shield(100, 80, 0), (100, 80));
    }

    #[test]
    fn elemental_armor_absorbs_and_breaks_cleanly() {
        assert_eq!(apply_elemental_armor(40, 100), (0, 60));
        assert_eq!(apply_elemental_armor(120, 100), (20, 0));
        assert_eq!(apply_elemental_armor(50, 0), (50, 0));
    }

    #[test]
    fn fatally_strike_knockback_and_stun_roll_match_receive_damage() {
        // 100% fatally strike on 400 HP with 0 res -> 100 extra dmg; with 40% res -> 60 extra dmg.
        assert_eq!(apply_fatally_strike(400, 100, 0, 1), 100);
        assert_eq!(apply_fatally_strike(400, 100, 40, 1), 60);
        assert_eq!(apply_fatally_strike(400, 100, 120, 1), 0);
        assert_eq!(apply_fatally_strike(400, 0, 0, 1), 0);
        // Knockback & stun at 0% / 100%.
        assert!(!roll_knockback(0, 1));
        assert!(roll_knockback(100, 1));
        assert_eq!(roll_stun_frames(0, 18, 1), 0);
        assert_eq!(roll_stun_frames(100, 18, 1), 18);
    }

    #[test]
    fn poison_damage_reduce_v_matches_0x080ae070() {
        let mut st = CombatStatus::default();
        st.apply_poison_mix(0, "p1", 50, 5, 10, 0);
        st.apply_poison_damage_reduce(20);
        assert_eq!(st.poison_dmg, 30);
        assert!(st.poison_ticks > 0);
        st.apply_poison_damage_reduce(30);
        assert_eq!(st.poison_dmg, 0);
        assert_eq!(st.poison_ticks, 0);
        assert!(st.poison_caster.is_none());
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn npcs_txt_loads_ai_params_skills_and_speeds_hb2r() {
        let root_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        if !root_path.join("settings/NpcS.txt").exists() && !root_path.join("settings/npcs.txt").exists() {
            return;
        }
        let root = DataRoot::open(&root_path).expect("open data/server");
        let tbl = jx_legacy_loader::load_npc_templates(&root);
        let sample = tbl
            .rows
            .iter()
            .find(|r| r.skills[0].0 == 153 && r.walk_speed == 6 && r.attack_frame == 18)
            .expect("expected monster row with Skill1=153, WalkSpeed=6, AttackSpeed=18");
        assert_eq!(sample.run_speed, 6);
        assert_eq!(sample.cast_frame, 18);
        assert_eq!(sample.ai_mode, 1);
        assert_eq!(sample.ai_params[0], 60);
        assert_eq!(sample.ai_params[1], 100);
        assert_eq!(sample.ai_max_time, 36);
        assert!(sample.skill_level_exprs[0].starts_with('1'));
        assert_eq!(eval_pipe_level_expr("1|0.2", 90, 1), 19);
    }

    #[test]
    fn knpcai_base_helpers_match_jx_linux_y() {
        let mut npc = test_npc();
        npc.spawn_x = 1000;
        npc.spawn_y = 2000;
        npc.x = 1000;
        npc.y = 2000;
        npc.active_radius = 700;
        npc.current_active_radius = 700;

        // CommonAction: kind == 3 returns None (do_stand)
        npc.kind = 3;
        assert_eq!(npc.common_action(&mut |_| 99), None);

        // CommonAction: roll <= 79 walks back to origin
        npc.kind = 0;
        assert_eq!(npc.common_action(&mut |_| 50), Some((1000, 2000)));

        // CommonAction: roll > 79 picks offset within current_active_radius / 2 (odd negated)
        let mut seq = [80u32, 3, 4].into_iter();
        assert_eq!(
            npc.common_action(&mut |_| seq.next().unwrap_or(0)),
            Some((997, 2004))
        );

        // KeepActiveRange: inside range returns None
        assert_eq!(npc.keep_active_range(), None);
        assert_eq!(npc.current_active_radius, 700);

        // KeepActiveRange: outside active_radius halves current_active_radius and returns origin
        npc.x = 1800;
        assert_eq!(npc.keep_active_range(), Some((1000, 2000)));
        assert_eq!(npc.current_active_radius, 350);

        // KeepActiveRange: returning within halved range resets current_active_radius
        npc.x = 1200;
        assert_eq!(npc.keep_active_range(), None);
        assert_eq!(npc.current_active_radius, 700);

        // Flee: moves away from threat using exact integer formula from 0x080a6330
        npc.x = 1000;
        npc.y = 1000;
        let (fx, fy) = npc.flee_target(900, 1100);
        assert!(fx > npc.x);
        assert!(fy < npc.y);
    }

    #[test]
    fn shared_pve_pvp_combat_status_and_mitigation_q32w() {
        let mut npc = test_npc();
        let mut role_status = CombatStatus::default();
        let curse = crate::player::EvaluatedCurse {
            skill_id: 73,
            level: 1,
            state_special_id: 73,
            duration_frames: 180,
            poison_time_reduce_p: -100,
            freeze_time_reduce_p: 0,
            stun_time_reduce_p: 0,
            poison_res_p: -20,
            fire_res_p: 0,
            cold_res_p: 0,
            light_res_p: 0,
            phys_res_p: 0,
            all_res_p: 0,
            def_add: 0,
            walk_speed_p: 0,
            ..Default::default()
        };
        npc.apply_curse(100, &curse);
        role_status.apply_curse(100, &curse);
        assert_eq!(
            npc.status.curse_res_delta(100, Some(crate::player::SkillElement::Poison)),
            role_status.curse_res_delta(100, Some(crate::player::SkillElement::Poison)),
        );
        assert_eq!(
            npc.apply_resist_with_delta(100, Some(crate::player::SkillElement::Poison), 0),
            mitigate_channel(100, npc.poison_res, -20, 0, -100, 90),
        );

        let eval = crate::player::EvaluatedSkillDamage {
            phys_dmg: 0,
            elem_dmg: 50,
            elem: Some(crate::player::SkillElement::Poison),
            poison_dmg: 20,
            poison_ticks: 6,
            poison_interval: 10,
            slow_frames: 36,
            stun_frames: 18,
            ..Default::default()
        };
        apply_hit_element_effects(
            &mut npc.status,
            100,
            "caster",
            &eval,
            eval.elem,
            1,
            0,
            0,
            0,
            0,
            0,
            1,
            1,
            0,
            42,
        );
        apply_hit_element_effects(
            &mut role_status,
            100,
            "caster",
            &eval,
            eval.elem,
            1,
            0,
            0,
            0,
            0,
            0,
            1,
            1,
            0,
            42,
        );
        assert_eq!(npc.status.slow_until, role_status.slow_until);
        assert_eq!(npc.status.stun_until, role_status.stun_until);
        assert_eq!(npc.status.poison_dmg, role_status.poison_dmg);
        assert_eq!(npc.status.poison_ticks, role_status.poison_ticks);
        assert_eq!(npc.status.poison_interval, role_status.poison_interval);
    }

    #[test]
    fn player_do_hurt_matches_0x08099270_and_locks_actions_ecs8() {
        let mut st = CombatStatus::default();
        // Dead or HitRecover >= 100 never stagger.
        for seed in 0..32u64 {
            assert!(!st.try_do_hurt(100, 10, 0, true, seed));
            assert!(!st.try_do_hurt(100, 10, 100, false, seed));
        }
        // Find a triggering seed (50% chance).
        let hit_seed = (0..128u64).find(|&s| rng_percent(s) >= 50).unwrap();
        let miss_seed = (0..128u64).find(|&s| rng_percent(s) < 50).unwrap();
        assert!(!st.try_do_hurt(100, 10, 40, false, miss_seed));
        assert!(!st.is_locked(100));

        assert!(st.try_do_hurt(100, 10, 40, false, hit_seed));
        // Duration = max(1, 10 * (100 - 40) / 100) = 6 frames -> hurt_until = 106.
        assert_eq!(st.hurt_until, 106);
        assert!(st.is_locked(105));
        assert!(!st.is_locked(106));
        // Does not re-trigger while already staggered.
        assert!(!st.try_do_hurt(103, 10, 0, false, hit_seed));
    }

    #[test]
    fn curse_level_overwrite_def_add_and_walk_speed_p_6w37() {
        let mut st = CombatStatus::default();
        let lv10 = crate::player::EvaluatedCurse {
            skill_id: 72,
            level: 10,
            state_special_id: 11,
            duration_frames: 180,
            def_add: -50,
            walk_speed_p: -30,
            ..Default::default()
        };
        let lv3 = crate::player::EvaluatedCurse {
            skill_id: 72,
            level: 3,
            state_special_id: 11,
            duration_frames: 360,
            def_add: -10,
            walk_speed_p: -5,
            ..Default::default()
        };
        let lv15 = crate::player::EvaluatedCurse {
            skill_id: 72,
            level: 15,
            state_special_id: 11,
            duration_frames: 180,
            def_add: -80,
            walk_speed_p: -45,
            ..Default::default()
        };
        st.apply_curse(100, &lv10);
        assert_eq!(st.curse_def_add(100), -50);
        assert_eq!(st.curse_walk_speed_p(100), -30);

        // Lower level must NOT overwrite higher level (`KNpc::SetStateSkillEffect` 0x080a11b0).
        st.apply_curse(120, &lv3);
        assert_eq!(st.curse_def_add(120), -50);
        assert_eq!(st.curse_walk_speed_p(120), -30);

        // Higher level upgrades cleanly.
        st.apply_curse(130, &lv15);
        assert_eq!(st.curse_def_add(130), -80);
        assert_eq!(st.curse_walk_speed_p(130), -45);
    }

    #[test]
    fn calc_cur_res_and_poison_enh_parity() {
        // KNpc::CalcCurRes (0x08090320): res=115, max_res=75 -> 75 + (40 * 20) / 400 = 77 -> dmg = 23.
        assert_eq!(mitigate_channel(100, 115, 0, 0, MIN_RESIST_FLOOR, 75), 23);
        // When max_res == 95, cap stays at 95 -> dmg = 5.
        assert_eq!(mitigate_channel(100, 120, 0, 0, MIN_RESIST_FLOOR, MAX_RESIST_CAP), 5);

        // poison_enh=50 halves equipment poison interval from 10 to 5 frames, keeping 60 total frames (12 ticks).
        let mut st = CombatStatus::default();
        let eval = crate::player::EvaluatedSkillDamage {
            poison_enh: 50,
            ..Default::default()
        };
        apply_hit_element_effects(&mut st, 100, "p1", &eval, None, 1, 0, 0, 0, 0, 20, 1, 1, 0, 1);
        assert_eq!(st.poison_interval, 5);
        assert_eq!(st.poison_ticks, 12);

        // Shared damage return helper matches PvE and PvP.
        assert_eq!(calc_damage_return(10, 25, 200), 60);
        assert_eq!(calc_damage_return(-5, -10, 200), 0);
    }

    #[test]
    fn process_ai_types_01_to_06_match_jx_linux_y_47l4() {
        let base_npc = |ai_mode: i32| {
            let mut npc = test_npc();
            npc.ai_mode = ai_mode;
            npc.spawn_x = 1000;
            npc.spawn_y = 1000;
            npc.x = 1000;
            npc.y = 1000;
            npc.hp = 200;
            npc.hp_max = 1000;
            npc.active_radius = 700;
            npc.current_active_radius = 700;
            npc.skills = [(153, 1), (154, 1), (0, 0), (0, 0)];
            npc
        };
        let mut heals = 0;

        // Type 1: aggressive, weighted skill 1..4 in range
        let mut n1 = base_npc(1);
        n1.ai_params = [50, 60, 40, 0, 0, 10, 20, 0, 0];
        assert_eq!(
            n1.process_ai_type(true, 100, 1000, 900, 900, &mut heals, &mut |_| 10),
            AiDecision::FollowAttack { skill_slot: 1 }
        );
        // Out of range: r=5 < p[5]=10 -> Idle; r=20 < 30 -> CommonAction; r=50 -> chase
        assert_eq!(
            n1.process_ai_type(true, 2000, 1000, 900, 900, &mut heals, &mut |_| 5),
            AiDecision::Idle
        );
        assert_eq!(
            n1.process_ai_type(true, 2000, 1000, 900, 900, &mut heals, &mut |_| 20),
            AiDecision::CommonAction
        );
        assert_eq!(
            n1.process_ai_type(true, 2000, 1000, 900, 900, &mut heals, &mut |_| 50),
            AiDecision::FollowAttack { skill_slot: 0 }
        );

        // Type 2: low HP flees when hp_pct < p[1] and roll < p[2]
        let mut n2 = base_npc(2);
        n2.ai_params = [50, 50, 100, 0, 100, 0, 0, 0, 0];
        assert!(matches!(
            n2.process_ai_type(true, 100, 1000, 900, 900, &mut heals, &mut |_| 0),
            AiDecision::Flee(_, _)
        ));

        // Type 3: low HP attacks with skill 1 when roll < p[3]
        let mut n3 = base_npc(3);
        n3.ai_params = [50, 50, 100, 100, 100, 0, 0, 0, 0];
        assert_eq!(
            n3.process_ai_type(true, 100, 1000, 900, 900, &mut heals, &mut |_| 0),
            AiDecision::FollowAttack { skill_slot: 1 }
        );

        // Type 4: passive without target idles when roll >= p[0]
        let mut n4 = base_npc(4);
        n4.ai_params = [30, 100, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(
            n4.process_ai_type(false, 0, 1000, 900, 900, &mut heals, &mut |_| 80),
            AiDecision::Idle
        );

        // Type 5: passive with low HP flees
        let mut n5 = base_npc(5);
        n5.ai_params = [0, 50, 100, 0, 100, 0, 0, 0, 0];
        assert!(matches!(
            n5.process_ai_type(true, 100, 1000, 900, 900, &mut heals, &mut |_| 0),
            AiDecision::Flee(_, _)
        ));

        // Type 6: passive with low HP attacks with skill 1 or flees
        let mut n6 = base_npc(6);
        n6.ai_params = [0, 50, 100, 100, 100, 0, 0, 0, 0];
        assert_eq!(
            n6.process_ai_type(true, 100, 1000, 900, 900, &mut heals, &mut |_| 0),
            AiDecision::FollowAttack { skill_slot: 1 }
        );
    }

    #[test]
    fn follow_attack_keep_range_and_camp_target_k71u() {
        let mut npc = test_npc();
        npc.x = 1000;
        npc.y = 1000;
        npc.walk_speed = 6;
        npc.vision_radius = 400;
        npc.skills = [(153, 18), (0, 0), (0, 0), (0, 0)];

        // Trường Bạch Sơn monster casts Skill1=153 from range (300px < 400px vision & 360px atk).
        assert_eq!(
            npc.follow_attack(1300, 1000, 1, 360, false, false, 0),
            FollowAttackAction::CastSkill {
                skill_id: 153,
                skill_lv: 18,
            }
        );
        // Out of range: walks toward enemy stopping half radius away.
        assert_eq!(
            npc.follow_attack(1600, 1000, 1, 360, false, false, 0),
            FollowAttackAction::WalkTo { x: 1420, y: 1000 }
        );
        // Too close (dist_sq <= 0x400): repositions via KeepAttackRange.
        assert!(matches!(
            npc.follow_attack(1010, 1000, 1, 360, false, false, 0),
            FollowAttackAction::WalkTo { .. }
        ));
        // Dead enemy returns None.
        assert_eq!(
            npc.follow_attack(1200, 1000, 1, 360, true, false, 0),
            FollowAttackAction::None
        );

        // CheckAttackTarget: switches to last damager, clears on peaceful/dead.
        npc.check_attack_target(Some("hero"), false, false);
        assert_eq!(npc.aggro.as_deref(), Some("hero"));
        npc.check_attack_target(None, false, true);
        assert_eq!(npc.aggro, None);

        // Camp hostility check (camp 1 vs camp 2 hostile, camp 1 vs camp 1 allied).
        assert!(is_hostile_camp(Some(1), 2));
        assert!(!is_hostile_camp(Some(1), 1));
        assert!(is_hostile_camp(None, 0));
    }

    #[test]
    fn issue_343_npc_skill_elements_projectiles_and_return() {
        use crate::item::{ItemInstance, MagicLine};
        use crate::player::{CharacterStats, EvaluatedSkillDamage, PlayerTables, SkillElement};
        use std::sync::atomic::AtomicU32;

        // Negative pipe expression like `1|-40` clamps to >= 1 when applied at spawn.
        assert_eq!(eval_pipe_level_expr("1|-40", 10, 1).max(1), 1);

        let root = jx_data::DataRoot::open(std::env::temp_dir()).unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        let make_role = |x: i32, y: i32, extra_lines: Vec<MagicLine>| {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.life_max = 2000;
            stats.life = 2000;
            stats.fight_state = 1;
            if !extra_lines.is_empty() {
                stats.equipped[0] = Some(ItemInstance {
                    uid: 1,
                    name: "TestEquip".into(),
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
                    price: 0,
                    base_price: 0,
                    icon: String::new(),
                    obj_idx: 0,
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
                    magic: extra_lines,
                    magic_times: Vec::new(),
                    forbit_sell: false,
                    stack: jx_item::StackRule::NONE,
                });
            }
            crate::listen::Role {
                name: "Hero".into(),
                world: 53,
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
                status: CombatStatus::default(),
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
        };
        let mline = |attr: u16, val: i32| MagicLine { attr_id: attr, val, param3: 0 };
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let leaders = HashMap::new();

        // 1. Elemental resistance reduces Lightning, Fire, Cold, and Poison separately,
        //    and applies Cold slow, Poison DoT, and Lightning stun.
        let mut cases = [
            (SkillElement::Light, 103, 100),  // lightingres_p
            (SkillElement::Fire, 102, 100),   // fireres_p
            (SkillElement::Cold, 105, 100),   // coldres_p
            (SkillElement::Poison, 101, 100), // poisonres_p
        ];
        for (elem, res_attr, dmg) in &mut cases {
            let mut role_no_res = make_role(100, 100, vec![]);
            let mut role_res = make_role(100, 100, vec![mline(*res_attr, 50)]);
            let eval = EvaluatedSkillDamage {
                phys_dmg: 0,
                elem_dmg: *dmg,
                elem: Some(*elem),
                poison_dmg: if *elem == SkillElement::Poison { 15 } else { 0 },
                poison_ticks: if *elem == SkillElement::Poison { 4 } else { 0 },
                poison_interval: 10,
                slow_frames: if *elem == SkillElement::Cold { 36 } else { 0 },
                stun_pct: if *elem == SkillElement::Light { 100 } else { 0 },
                stun_frames: if *elem == SkillElement::Light { 9 } else { 0 },
                ..Default::default()
            };
            apply_npc_skill_hit_to_player(
                100, 1, 0, 1000, None, "hero", &mut role_no_res, &tables, &mut ground, &next_uid, &leaders, &eval, false, false, 1,
            );
            apply_npc_skill_hit_to_player(
                100, 1, 0, 1000, None, "hero", &mut role_res, &tables, &mut ground, &next_uid, &leaders, &eval, false, false, 1,
            );
            let taken_no_res = 2000 - role_no_res.stats.life;
            let taken_res = 2000 - role_res.stats.life;
            assert!(taken_res < taken_no_res, "50% resist must reduce {elem:?} damage: {taken_res} vs {taken_no_res}");
            match elem {
                SkillElement::Cold => assert!(role_no_res.status.slow_until > 100, "cold must slow"),
                SkillElement::Poison => assert_eq!(role_no_res.status.poison_dmg, 15, "poison must apply DoT"),
                SkillElement::Light => assert_eq!(role_no_res.status.stun_until, 109, "lightning must stun"),
                SkillElement::Fire => {}
            }
        }

        // 2. Ranged NPC projectile has flight time and misses when the player leaves its path.
        let mut projs = vec![PendingNpcProjectile {
            npc_id: 77,
            npc_world: 53,
            npc_series: 0,
            npc_ar: 1000,
            target_acct: "hero".into(),
            skill_id: 153,
            skill_lv: 5,
            start_x: 0,
            start_y: 0,
            aim_x: 200,
            aim_y: 0,
            hit_radius: 48.0,
            arrive_tick: 120,
            is_melee: false,
            uses_ar: false,
            eval: EvaluatedSkillDamage { phys_dmg: 80, ..Default::default() },
            seed: 9,
        }];
        let mut accounts = HashMap::new();
        accounts.insert(
            "hero".into(),
            Account { password: String::new(), role: Some(make_role(200, 0, vec![])), active_session: Some(1) },
        );
        let mut npcs = Vec::new();
        // Before arrive_tick: no damage.
        tick_npc_projectiles(110, &mut projs, &mut accounts, &mut npcs, &tables, &mut ground, &next_uid, &leaders);
        assert_eq!(accounts.get("hero").unwrap().role.as_ref().unwrap().stats.life, 2000);
        assert_eq!(projs.len(), 1);
        // Player dodges away before arrive_tick: projectile misses.
        accounts.get_mut("hero").unwrap().role.as_mut().unwrap().x = 500;
        tick_npc_projectiles(120, &mut projs, &mut accounts, &mut npcs, &tables, &mut ground, &next_uid, &leaders);
        assert_eq!(accounts.get("hero").unwrap().role.as_ref().unwrap().stats.life, 2000);
        assert!(accounts.get("hero").unwrap().role.as_ref().unwrap().pending_events.iter().any(|e| e == "pmiss 77"));

        // 3. Melee vs ranged damage return: melee_ret (117) only reflects melee, range_ret (119) only reflects ranged.
        let mut role_melee = make_role(100, 100, vec![mline(117, 25)]);
        let eval = EvaluatedSkillDamage { phys_dmg: 100, ..Default::default() };
        let mut mob_melee = test_npc();
        mob_melee.hp = 500;
        mob_melee.hp_max = 500;
        apply_npc_skill_hit_to_player(
            100, 1, 0, 1000, Some(&mut mob_melee), "hero", &mut role_melee, &tables, &mut ground, &next_uid, &leaders, &eval, true, false, 1,
        );
        assert_eq!(mob_melee.hp, 475, "melee hit must trigger melee_ret (25)");

        let mut role_ranged = make_role(100, 100, vec![mline(119, 40)]);
        let mut mob_ranged = test_npc();
        mob_ranged.hp = 500;
        mob_ranged.hp_max = 500;
        apply_npc_skill_hit_to_player(
            100, 2, 0, 1000, Some(&mut mob_ranged), "hero", &mut role_ranged, &tables, &mut ground, &next_uid, &leaders, &eval, false, false, 1,
        );
        assert_eq!(mob_ranged.hp, 460, "ranged hit must trigger range_ret (40), not melee_ret");
    }

    #[test]
    fn tick_npcs_exercises_all_6_ai_types_and_low_hp_and_skills() {
        use crate::listen::Account;
        use crate::player::{CharacterStats, PlayerTables};
        use std::sync::atomic::AtomicU32;

        let root = jx_data::DataRoot::open(std::env::temp_dir()).unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        let make_world = |px: i32, py: i32| {
            let mut accounts = HashMap::new();
            let mut stats = CharacterStats::new_wood(&tables);
            stats.life_max = 1000;
            stats.life = 1000;
            stats.fight_state = 1;
            stats.cur_camp = 1;
            let role = crate::listen::Role {
                name: "Hero".into(),
                world: 53,
                x: px,
                y: py,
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
                status: CombatStatus::default(),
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
            };
            accounts.insert(
                "hero".to_string(),
                Account {
                    password: String::new(),
                    role: Some(role),
                    active_session: Some(1),
                },
            );
            let mut obs = HashMap::new();
            for rx in 0..4 {
                for ry in 0..4 {
                    obs.insert((53, rx, ry), Box::new([0u8; 16 * 32]));
                }
            }
            (accounts, obs)
        };
        let make_mob = |mode: i32, hp: i32, params: [i32; 9]| {
            let mut npc = test_npc();
            npc.id = 100 + mode as u32;
            npc.world = 53;
            npc.spawn_x = 500;
            npc.spawn_y = 500;
            npc.x = 500;
            npc.y = 500;
            npc.hp = hp;
            npc.hp_max = 1000;
            npc.min_dmg = 10;
            npc.max_dmg = 20;
            npc.walk_speed = 8;
            npc.vision_radius = 400;
            npc.active_radius = 700;
            npc.current_active_radius = 700;
            npc.ai_mode = mode;
            npc.ai_params = params;
            npc.ai_max_time = 25;
            npc.attack_frame = 10;
            npc.cast_frame = 10;
            npc.skills = [(101, 1), (102, 1), (103, 1), (104, 1)];
            npc
        };

        let gold = NpcGoldTemplateTable::default();
        let safe = HashMap::new();
        let leaders = HashMap::new();
        let next_uid = AtomicU32::new(1);

        // 1. Type 1 (aggressive) acquires target proactively and attacks with AIParam-selected skill slot 2.
        let (mut acc, obs) = make_world(560, 500);
        let mut npcs = [make_mob(1, 1000, [0, 0, 100, 0, 0, 0, 0, 0, 0])];
        let mut ground = Vec::new();
        tick_npcs(10, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert_eq!(npcs[0].aggro.as_deref(), Some("hero"), "type 1 must proactively aggro");
        // `CheckAttackTarget` sets `m_NextAITime = now + m_AIMAXTime` (`10 + 25 = 35`).
        tick_npcs(35, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert!(matches!(npcs[0].state, NpcState::Attack { .. }), "type 1 must attack via skill slot 2");

        // 2. Type 2 (low HP) flees away from the player through tick_npcs.
        let (mut acc, obs) = make_world(560, 500);
        let mut mob2 = make_mob(2, 100, [0, 50, 100, 0, 100, 0, 0, 0, 0]);
        mob2.aggro = Some("hero".into());
        let mut npcs = [mob2];
        tick_npcs(10, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert!(npcs[0].x < 500, "type 2 at low HP must flee away from player at x=560, got x={}", npcs[0].x);
        assert_eq!(npcs[0].state, NpcState::Walk);

        // 3. Type 3 (low HP) uses skill 1 instead of fleeing when p[3] = 100.
        let (mut acc, obs) = make_world(560, 500);
        let mut mob3 = make_mob(3, 100, [0, 50, 100, 100, 100, 0, 0, 0, 0]);
        mob3.aggro = Some("hero".into());
        let mut npcs = [mob3];
        tick_npcs(10, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert!(matches!(npcs[0].state, NpcState::Attack { .. }), "type 3 at low HP must attack with skill 1");

        // 4. Type 4 (passive) does NOT proactively aggro, attacks when aggroed using AIParam skill slot 4.
        let (mut acc, obs) = make_world(560, 500);
        let mut npcs = [make_mob(4, 1000, [0, 0, 0, 0, 100, 0, 0, 0, 0])];
        tick_npcs(10, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert_eq!(npcs[0].aggro, None, "type 4 must not proactively aggro");
        npcs[0].aggro = Some("hero".into());
        tick_npcs(20, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert!(matches!(npcs[0].state, NpcState::Attack { .. }), "type 4 must attack with slot 4");

        // 5. Type 5 (passive low HP) flees when aggroed at low HP.
        let (mut acc, obs) = make_world(560, 500);
        let mut mob5 = make_mob(5, 100, [0, 50, 100, 0, 100, 0, 0, 0, 0]);
        mob5.aggro = Some("hero".into());
        let mut npcs = [mob5];
        tick_npcs(10, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert!(npcs[0].x < 500, "type 5 at low HP must flee");

        // 6. Type 6 (passive low HP) attacks with skill 1 when p[3] = 100.
        let (mut acc, obs) = make_world(560, 500);
        let mut mob6 = make_mob(6, 100, [0, 50, 100, 100, 100, 0, 0, 0, 0]);
        mob6.aggro = Some("hero".into());
        let mut npcs = [mob6];
        tick_npcs(10, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
        assert!(matches!(npcs[0].state, NpcState::Attack { .. }), "type 6 at low HP must attack with skill 1");

        // Out-of-range AIMode values (0, 9, 700) must not panic or proactively aggro.
        for bad_mode in [0i32, 9, 700] {
            let (mut acc, obs) = make_world(560, 500);
            let mut npcs = [make_mob(bad_mode, 1000, [0; 9])];
            tick_npcs(10, &mut acc, &mut npcs, &gold, &tables, &mut ground, &next_uid, &obs, &safe, &leaders);
            assert_eq!(npcs[0].aggro, None, "mode {bad_mode} must not proactively aggro");
        }
    }

    #[test]
    fn issue_302_apply_hit_element_effects_no_fallbacks() {
        // 1. Poison element without poison_dmg must NOT synthesize `(15 + skill_lv * 3)` fallback.
        let mut st = CombatStatus::default();
        let eval_no_poison = crate::player::EvaluatedSkillDamage {
            phys_dmg: 20,
            elem: Some(crate::player::SkillElement::Poison),
            poison_dmg: 0,
            poison_ticks: 0,
            poison_interval: 0,
            ..Default::default()
        };
        apply_hit_element_effects(
            &mut st,
            100,
            "caster",
            &eval_no_poison,
            eval_no_poison.elem,
            10,
            0,
            0,
            0,
            0,
            0,
            4,
            18,
            22,
            1,
        );
        assert_eq!(st.poison_dmg, 0, "missing poison_dmg must not fall back to formula");
        assert_eq!(st.poison_ticks, 0);

        // 2. Fixed-tick poison applies exact per-tick damage, ticks, and interval.
        let eval_poison = crate::player::EvaluatedSkillDamage {
            phys_dmg: 50,
            elem_dmg: 0,
            elem: Some(crate::player::SkillElement::Poison),
            poison_dmg: 12,
            poison_ticks: 5,
            poison_interval: 10,
            ..Default::default()
        };
        apply_hit_element_effects(
            &mut st,
            100,
            "caster",
            &eval_poison,
            eval_poison.elem,
            1,
            0,
            0,
            0,
            0,
            0,
            1,
            1,
            0,
            1,
        );
        assert_eq!(st.poison_dmg, 12);
        assert_eq!(st.poison_ticks, 5);
        assert_eq!(st.poison_interval, 10);

        // 3. Hit without stun_p / stun_frames must never stun, even when stun_pct comes from equipment.
        let eval_equip_stun_only = crate::player::EvaluatedSkillDamage {
            phys_dmg: 30,
            elem: Some(crate::player::SkillElement::Light),
            stun_pct: 100, // e.g. from equipment line 72/147
            stun_frames: 0,
            ..Default::default()
        };
        for seed in 0..16u64 {
            apply_hit_element_effects(
                &mut st,
                100,
                "caster",
                &eval_equip_stun_only,
                eval_equip_stun_only.elem,
                1,
                0,
                0,
                0,
                0,
                0,
                1,
                1,
                22,
                seed,
            );
        }
        assert_eq!(st.stun_until, 0, "equipment stun_pct without skill stun_frames must not stun");

        // 4. With skill stun_frames > 0, equipment stun_pct enables stunning at 100% chance.
        let eval_with_skill_stun = crate::player::EvaluatedSkillDamage {
            stun_pct: 100,
            stun_frames: 9,
            ..Default::default()
        };
        apply_hit_element_effects(
            &mut st,
            100,
            "caster",
            &eval_with_skill_stun,
            None,
            1,
            0,
            0,
            0,
            0,
            0,
            1,
            1,
            0,
            7,
        );
        assert_eq!(st.stun_until, 109);
    }

    #[test]
    fn around_teammate_count_excludes_self_and_checks_radius() {
        let mut leaders = HashMap::new();
        leaders.insert("dead".into(), "lead".into());
        leaders.insert("near".into(), "lead".into());
        leaders.insert("far".into(), "lead".into());
        leaders.insert("other".into(), "other_lead".into());

        let players = vec![
            ("dead".into(), 1000, 1000),
            ("near".into(), 2023, 1000), // dx = 1023 -> dx^2 = 1_046_529 <= 0xfffff (counted)
            ("far".into(), 2024, 1000),  // dx = 1024 -> dx^2 = 1_048_576 > 0xfffff (excluded)
            ("other".into(), 1000, 1000), // different party (excluded)
        ];
        assert_eq!(around_teammate_count(&leaders, &players, "dead", 1000, 1000), 1);
        assert_eq!(around_teammate_count(&leaders, &players, "solo", 1000, 1000), 0);
    }

    #[test]
    fn status_time_reduce_caps_and_additive_curse_stacking_333() {
        // Poison and stun cap at 75% (frames / 4 at >= 75%).
        for pct in [74, 75, 100] {
            let expected = if pct >= 75 { 25 } else { 26 };
            assert_eq!(apply_poison_or_stun_time_reduce(100, pct), expected, "pct={pct}");
        }
        // Freeze/slow caps at FreezeTimeReduceMax = 77.
        assert_eq!(apply_freeze_time_reduce(100, 76), 24);
        assert_eq!(apply_freeze_time_reduce(100, 77), 23);
        assert_eq!(apply_freeze_time_reduce(100, 100), 23);

        // Exact issue example: 60-frame poison, curse 73 lv 20 (-200), equipment +50% ->
        // summed reduce = -150% -> 60 * (100 - (-150)) / 100 = 150 frames (NOT 90 frames).
        let mut status = CombatStatus::default();
        status.apply_curse(
            0,
            &crate::player::EvaluatedCurse {
                skill_id: 73,
                level: 20,
                duration_frames: 1000,
                poison_time_reduce_p: -200,
                ..Default::default()
            },
        );
        status.apply_poison_mix(0, "attacker", 10, 6, 10, 50);
        assert_eq!(status.poison_ticks as u64 * status.poison_interval, 150);
    }

    #[test]
    fn series_counter_lowers_max_resist_and_uses_uncapped_base_351() {
        // Below max (50 < 75): no counter -> 50% (500 dmg); counter -60 -> -10% (1100 dmg).
        assert_eq!(mitigate_channel(1000, 50, 0, 0, MIN_RESIST_FLOOR, 75), 500);
        assert_eq!(mitigate_channel(1000, 50, 0, -60, MIN_RESIST_FLOOR, 75), 1100);

        // At max (75 == 75): no counter -> 75% (250 dmg); counter -60 -> 15% (850 dmg).
        assert_eq!(mitigate_channel(1000, 75, 0, 0, MIN_RESIST_FLOOR, 75), 250);
        assert_eq!(mitigate_channel(1000, 75, 0, -60, MIN_RESIST_FLOOR, 75), 850);

        // Over max (120 > 75):
        // - no counter: ((120 - 75) * (95 - 75)) / 400 + 75 = 77 -> 230 dmg.
        // - counter -60: eff_max = 75 + (-60 / 7) = 67; res = 120 - 60 = 60 (<= 67) -> 400 dmg.
        assert_eq!(mitigate_channel(1000, 120, 0, 0, MIN_RESIST_FLOOR, 75), 230);
        assert_eq!(mitigate_channel(1000, 120, 0, -60, MIN_RESIST_FLOOR, 75), 400);

        // Over max after counter (140 > 75, counter -60 -> res = 80 > eff_max 67):
        // ((80 - 67) * (95 - 67)) / 400 + 67 = (13 * 28) / 400 + 67 = 67 -> 330 dmg.
        assert_eq!(mitigate_channel(1000, 140, 0, -60, MIN_RESIST_FLOOR, 75), 330);
    }

    #[test]
    fn hit_result_tokens_include_elem_crit_and_fatal() {
        let normal = HitResult {
            dmg: 120,
            elem: HitResult::elem_token(Some(crate::player::SkillElement::Fire)),
            crit: false,
            fatal: false,
            channels: [0, 0, 120, 0, 0],
        };
        assert_eq!(normal.tokens(), "elem=fire");

        let crit_only = HitResult {
            dmg: 240,
            elem: HitResult::elem_token(None),
            crit: true,
            fatal: false,
            channels: [240, 0, 0, 0, 0],
        };
        assert_eq!(crit_only.tokens(), "elem=phys crit");

        let both = HitResult {
            dmg: 480,
            elem: HitResult::elem_token(Some(crate::player::SkillElement::Cold)),
            crit: true,
            fatal: true,
            channels: [0, 480, 0, 0, 0],
        };
        assert_eq!(both.tokens(), "elem=cold crit fatal");

        let multi = HitResult {
            dmg: 185,
            elem: HitResult::dominant_elem(
                Some(crate::player::SkillElement::Fire),
                [120, 20, 45, 0, 0],
            ),
            crit: true,
            fatal: false,
            channels: [120, 20, 45, 0, 0],
        };
        assert_eq!(multi.tokens(), "elem=fire phys=120 cold=20 fire=45 crit");

        let scaled = HitResult::scale_channels_for_display([120, 20, 45, 0, 0], 37);
        assert_eq!(scaled.iter().sum::<i32>(), 37);
        assert!(scaled[0] > scaled[2] && scaled[2] > scaled[1] && scaled[1] > 0);
    }

    #[test]
    fn do_hurt_zero_never_staggers_327() {
        let mut npc = crate::aura::tests::make_test_npc(1, 53, 1000, 1000, 100);
        npc.hit_recover = 0;
        npc.hurt_frame = 10;
        for seed in 0..500u64 {
            assert!(!npc.try_do_hurt_with_chance(100, 0, seed), "DoHurt=0 must never stagger");
        }
    }

    #[test]
    fn npc_hit_player_respects_do_hurt_gate_997() {
        let tables = crate::player::PlayerTables::default();
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let team_leaders = HashMap::new();

        let eval_zero = crate::player::EvaluatedSkillDamage {
            phys_dmg: 10,
            elem: None,
            do_hurt: 0,
            ..Default::default()
        };
        let eval_eighty = crate::player::EvaluatedSkillDamage {
            do_hurt: 80,
            ..eval_zero.clone()
        };
        let eval_hundred = crate::player::EvaluatedSkillDamage {
            do_hurt: 100,
            ..eval_zero.clone()
        };

        let make_role = || {
            let mut stats = crate::player::CharacterStats::new_wood(&tables);
            stats.life = 10_000;
            stats.life_max = 10_000;
            crate::listen::Role {
                name: "t".into(),
                world: 53,
                x: 1000,
                y: 1000,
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
                status: CombatStatus::default(),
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
        };

        let mut hurt_0 = 0;
        let mut hurt_80 = 0;
        let mut hurt_100 = 0;
        for seed in 0..1000u64 {
            for (eval, counter) in [
                (&eval_zero, &mut hurt_0),
                (&eval_eighty, &mut hurt_80),
                (&eval_hundred, &mut hurt_100),
            ] {
                let mut role = make_role();
                apply_npc_skill_hit_to_player(
                    100,
                    1,
                    0,
                    100,
                    None,
                    "t",
                    &mut role,
                    &tables,
                    &mut ground,
                    &next_uid,
                    &team_leaders,
                    eval,
                    true,
                    false,
                    seed,
                );
                if role.status.hurt_until > 100 {
                    *counter += 1;
                }
            }
        }
        assert_eq!(hurt_0, 0, "DoHurt=0 must never stagger player");
        assert!(
            hurt_80 > 0 && hurt_80 < hurt_100,
            "DoHurt=80 ({hurt_80}) should stagger fewer times than DoHurt=100 ({hurt_100})"
        );
    }

    #[test]
    fn npc_base_elem_damage_adds_outer_or_magic_channels_344() {
        let mut npc = crate::aura::tests::make_test_npc(1, 53, 1000, 1000, 100);
        npc.base_elem_damage = NpcBaseElemDamage {
            damage_base: [(10, 10), (20, 20), (0, 0), (0, 0), (0, 0)], // phys, poison
            magic_base: [(0, 0), (0, 0), (0, 0), (50, 50), (0, 0)],   // fire
        };
        let mut outer = crate::player::EvaluatedSkillDamage {
            phys_dmg: 100,
            is_outer: true,
            ..Default::default()
        };
        npc.apply_base_elem_damage(&mut outer, 1);
        assert_eq!(outer.phys_dmg, 110);
        assert_eq!(outer.eq_poison, 20);
        assert_eq!(outer.eq_fire, 0);

        let mut inner = crate::player::EvaluatedSkillDamage {
            phys_dmg: 0,
            is_outer: false,
            ..Default::default()
        };
        npc.apply_base_elem_damage(&mut inner, 1);
        assert_eq!(inner.phys_dmg, 0);
        assert_eq!(inner.eq_poison, 0);
        assert_eq!(inner.eq_fire, 50);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn npc_passive_and_aura_skills_344() {
        let dir = std::path::Path::new("../../data/server");
        if !dir.is_dir() {
            return;
        }
        let root = DataRoot::open(dir).unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        // Passive skill 297 (mianyi.lua) grants fasthitrecover_v=100, status time reduce, fatallystrikeres_p=99.
        let mut npc = crate::aura::tests::make_test_npc(1, 53, 1000, 1000, 5000);
        npc.passive_skill = (297, 10);
        assert_eq!(npc.hit_recover, 0);
        apply_npc_passive_skill(&mut npc, &root, &tables);
        assert_eq!(npc.hit_recover, 100, "passive skill 297 must apply fasthitrecover_v=100");

        // Aura skill 86 (Lưu Thủy) resolves for NPCs without player stats.
        let spec = crate::aura::resolve_npc_aura_spec(&tables, &root, 86, 1);
        assert!(spec.is_some(), "aura skill 86 must resolve for NPC");
    }

    #[test]
    fn return_damage_per_channel_and_res_cap_346() {
        // 1-element hit: flat 20 once.
        assert_eq!(calc_return_damage_mitigated(20, 0, &[100], 0, 100), 20);
        // 2-element hit: flat 20 once per non-zero channel => 40.
        assert_eq!(calc_return_damage_mitigated(20, 0, &[100, 50], 0, 100), 40);
        // Zero channels do not trigger return.
        assert_eq!(calc_return_damage_mitigated(20, 0, &[100, 0, 50, 0], 0, 100), 40);
        // Percent + flat per channel, with returnres_p capped at 95%.
        assert_eq!(calc_return_damage_mitigated(20, 10, &[100], 50, 100), 15);
        assert_eq!(calc_return_damage_mitigated(20, 10, &[100], 120, 100), 1); // (30 * 5) / 100 = 1
        assert_eq!(calc_return_damage_mitigated(100, 0, &[100], 120, 100), 5); // capped at 95%
        // PK rate applies per channel after returnres_p.
        assert_eq!(calc_return_damage_mitigated(100, 0, &[50, 50], 0, 30), 60);
    }

    #[test]
    fn fatally_strike_uses_res_346() {
        assert_eq!(apply_fatally_strike(400, 100, 0, 1), 100);
        assert_eq!(apply_fatally_strike(400, 100, 40, 1), 60);
        assert_eq!(apply_fatally_strike(400, 100, 100, 1), 0);
        assert_eq!(apply_fatally_strike(400, 100, 120, 1), 0);
    }

    #[test]
    fn knockback_stops_before_obstacle_346() {
        // Obstacle grid for region (0, 0) in world 53.
        let mut obs: Obstacles = Box::new([0u8; 512]);
        let start_x = 100;
        let start_y = 100;
        let atk_x = 60;
        let atk_y = 100;
        // Block the cell around x = 132 (32 px ahead of start_x).
        let (_, block_cell, _, _) = jx_data::locate_with_offset(132, start_y);
        obs[block_cell] = 1;
        let mut map = HashMap::new();
        map.insert((53, 0, 0), obs);
        let (nx, ny) = knockback_pos(start_x, start_y, atk_x, atk_y, 64, 53, &map);
        assert_eq!(ny, start_y);
        assert!(nx >= start_x && nx < 132, "knockback must stop before obstacle: nx={nx}");
        // Without obstacles, full distance 64.
        let empty = HashMap::new();
        let (fx, fy) = knockback_pos(start_x, start_y, atk_x, atk_y, 64, 53, &empty);
        assert_eq!((fx, fy), (164, 100));
    }

    #[test]
    fn dynamic_magic_shield_formula_and_pve_350() {
        use crate::item::{ItemInstance, MagicLine};
        use crate::player::{AuraStateBonus, CharacterStats, EvaluatedSkillDamage, PlayerTables, SkillElement};
        use std::sync::atomic::AtomicU32;

        // Pure formula checks for lv 1 (50), lv 10 (230), lv 20 (550).
        for (shield, want_single) in [(50, 950), (230, 770), (550, 450)] {
            assert_eq!(apply_dynamic_magic_shield(1000, shield, 1000), want_single);
            let p = apply_dynamic_magic_shield(600, shield, 1000);
            let l = apply_dynamic_magic_shield(400, shield, 1000);
            assert_eq!(p + l, want_single);
        }
        assert_eq!(apply_dynamic_magic_shield(300, 550, 300), 1);
        assert_eq!(apply_dynamic_magic_shield(100, 550, 300), 1);
        assert_eq!(apply_dynamic_magic_shield(200, 550, 300), 1);
        assert_eq!(apply_dynamic_magic_shield(100, 0, 100), 100);

        let root = jx_data::DataRoot::open(std::env::temp_dir()).unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        let make_role = |shield: i32, extra_lines: Vec<MagicLine>| {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.life_max = 5000;
            stats.life = 5000;
            stats.fight_state = 1;
            if shield > 0 {
                stats.passive_bonuses.push((
                    630,
                    1,
                    AuraStateBonus {
                        dynamic_magic_shield: shield,
                        ..Default::default()
                    },
                ));
            }
            if !extra_lines.is_empty() {
                stats.equipped[0] = Some(ItemInstance {
                    uid: 1,
                    name: "TestEquip".into(),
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
                    price: 0,
                    base_price: 0,
                    icon: String::new(),
                    obj_idx: 0,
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
                    magic: extra_lines,
                    magic_times: Vec::new(),
                    forbit_sell: false,
                    stack: jx_item::StackRule::NONE,
                });
            }
            crate::listen::Role {
                name: "Kunlun".into(),
                world: 53,
                x: 100,
                y: 100,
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
                status: CombatStatus::default(),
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
        };
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let leaders = HashMap::new();

        // Single-element and two-element hits at lv 1 (50), 10 (230), 20 (550).
        let (base_rphy, _, base_rlight, _, base_rpois) = make_role(0, vec![]).stats.resistances(&tables);
        for shield in [50, 230, 550] {
            let mut r1 = make_role(shield, vec![]);
            let single = EvaluatedSkillDamage {
                phys_dmg: 1000,
                ..Default::default()
            };
            let want_single = (1000 - shield) * (100 - base_rphy) / 100;
            apply_npc_skill_hit_to_player(
                100, 1, 0, 1000, None, "kl", &mut r1, &tables, &mut ground, &next_uid, &leaders, &single, false, false, 1,
            );
            assert_eq!(5000 - r1.stats.life, want_single, "PvE single shield={shield}");

            // Shield is NOT consumed across consecutive hits.
            apply_npc_skill_hit_to_player(
                120, 1, 0, 1000, None, "kl", &mut r1, &tables, &mut ground, &next_uid, &leaders, &single, false, false, 2,
            );
            assert_eq!(5000 - r1.stats.life, want_single * 2, "PvE shield must persist");

            // Two-element hit with +50% phys resist (attr 104) proves shield runs BEFORE resistance.
            let mut r2 = make_role(shield, vec![MagicLine { attr_id: 104, val: 50, param3: 0 }]);
            let (r2_phy, _, r2_light, ..) = r2.stats.resistances(&tables);
            let p_after_shield = 600 - shield * 600 / 1000;
            let l_after_shield = 400 - shield * 400 / 1000;
            let want_two_with_res = p_after_shield * (100 - r2_phy) / 100 + l_after_shield * (100 - r2_light) / 100;
            let two = EvaluatedSkillDamage {
                phys_dmg: 600,
                elem_dmg: 400,
                elem: Some(SkillElement::Light),
                ..Default::default()
            };
            apply_npc_skill_hit_to_player(
                100, 1, 0, 1000, None, "kl", &mut r2, &tables, &mut ground, &next_uid, &leaders, &two, false, false, 1,
            );
            assert_eq!(5000 - r2.stats.life, want_two_with_res, "PvE two-elem shield={shield}");
        }

        // Below-shield hits leave 1 point (before resist) for each non-poison channel.
        let mut r_low1 = make_role(550, vec![]);
        let low_single = EvaluatedSkillDamage { phys_dmg: 300, ..Default::default() };
        apply_npc_skill_hit_to_player(
            100, 1, 0, 1000, None, "kl", &mut r_low1, &tables, &mut ground, &next_uid, &leaders, &low_single, false, false, 1,
        );
        assert_eq!(5000 - r_low1.stats.life, (1 * (100 - base_rphy) / 100).max(1));

        let mut r_low2 = make_role(550, vec![]);
        let low_two = EvaluatedSkillDamage {
            phys_dmg: 100,
            elem_dmg: 200,
            elem: Some(SkillElement::Light),
            ..Default::default()
        };
        apply_npc_skill_hit_to_player(
            100, 1, 0, 1000, None, "kl", &mut r_low2, &tables, &mut ground, &next_uid, &leaders, &low_two, false, false, 1,
        );
        assert_eq!(
            5000 - r_low2.stats.life,
            (1 * (100 - base_rphy) / 100).max(1) + (1 * (100 - base_rlight) / 100).max(1)
        );

        // Poison channel is excluded from total_non_poison and is NOT reduced by dynamic shield.
        let mut r_pois = make_role(230, vec![]);
        let with_poison = EvaluatedSkillDamage {
            phys_dmg: 600,
            elem_dmg: 400,
            elem: Some(SkillElement::Poison),
            ..Default::default()
        };
        apply_npc_skill_hit_to_player(
            100, 1, 0, 1000, None, "kl", &mut r_pois, &tables, &mut ground, &next_uid, &leaders, &with_poison, false, false, 1,
        );
        assert_eq!(
            5000 - r_pois.stats.life,
            370 * (100 - base_rphy) / 100 + 400 * (100 - base_rpois) / 100
        );
    }

    #[test]
    fn boss_common_action_commits_walk_target_and_follow_attack_repositions_586() {
        use crate::listen::{Account, Role};
        use crate::player::{CharacterStats, PlayerTables};
        use std::sync::atomic::AtomicU32;

        let root = jx_data::DataRoot::open(std::env::temp_dir()).unwrap();
        let tables = jx_legacy_loader::load_player_tables(&root);
        let mut obstacles = HashMap::new();
        for rx in 0..4 {
            for ry in 0..4 {
                obstacles.insert((53, rx, ry), Box::new([0u8; 16 * 32]));
            }
        }
        let safe_zones = HashMap::new();
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let leaders = HashMap::new();
        let gold_templates = NpcGoldTemplateTable::default();

        let mut stats = CharacterStats::new_wood(&tables);
        stats.life_max = 10_000;
        stats.life = 10_000;
        stats.fight_state = 1;
        stats.cur_camp = 1;
        let role = Role {
            name: "Hero".into(),
            world: 53,
            x: 1000,
            y: 1000,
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
            status: CombatStatus::default(),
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
        };
        let mut accounts = HashMap::new();
        accounts.insert(
            "p1".into(),
            Account {
                password: String::new(),
                role: Some(role),
                active_session: Some(1),
            },
        );

        let base_npc = |id: u32, x: i32, y: i32, sx: i32, sy: i32| {
            let mut npc = test_npc();
            npc.id = id;
            npc.kind = 0;
            npc.world = 53;
            npc.x = x;
            npc.y = y;
            npc.spawn_x = sx;
            npc.spawn_y = sy;
            npc.hp = 50_000;
            npc.hp_max = 50_000;
            npc.min_dmg = 25;
            npc.max_dmg = 50;
            npc.walk_speed = 10;
            npc.active_radius = 400;
            npc.current_active_radius = 400;
            npc.vision_radius = 400;
            npc.ai_mode = 1;
            npc.ai_params = [100, 100, 0, 0, 0, 0, 0, 0, 0];
            npc.skills = [(0, 0); 4];
            npc.elite = 2;
            npc.aggro = Some("p1".into());
            npc.patrol_target = None;
            npc.next_patrol_tick = 0;
            npc.next_attack_tick = 0;
            npc.state = NpcState::Stand;
            npc
        };

        // 1. `AIMode = 1` NPC with empty skill slots (forces `CommonAction` every AI roll)
        // must commit `patrol_target` and walk smoothly toward a single destination instead
        // of re-rolling every tick.
        // Place boss within `default_atk_radius` (112) and away from spawn so `ai_params[1]=100`
        // rolls empty slot 1 -> `CommonAction` targeting spawn/random point.
        let mut boss1 = base_npc(1, 1080, 1000, 1000, 1000);
        boss1.walk_speed = 5;
        let mut npcs = vec![boss1];
        let mut targets = Vec::new();
        for tick in 1..=5u64 {
            let mut projs = Vec::new();
            tick_npcs_with_skills(
                tick,
                None,
                &mut projs,
                &mut accounts,
                &mut npcs,
                &gold_templates,
                &tables,
                &mut ground,
                &next_uid,
                &obstacles,
                &safe_zones,
                &leaders,
            );
            targets.push(npcs[0].patrol_target);
        }
        let first_target = targets[0].expect("CommonAction must commit patrol_target");
        for (i, t) in targets.iter().enumerate() {
            assert_eq!(*t, Some(first_target), "tick {} must keep committed walk target", i + 1);
        }

        // 2. When player stands right on top of boss (`dist <= 32px`), `FollowAttack` must
        // reposition away using `KeepAttackRange` instead of swinging in place at distance 0.
        let mut close_boss = base_npc(2, 1000, 1000, 1000, 1000);
        close_boss.ai_params = [0, 100, 0, 0, 0, 0, 0, 0, 0];
        close_boss.skills = [(1, 1), (0, 0), (0, 0), (0, 0)];
        close_boss.walk_speed = 12;
        let mut npcs = vec![close_boss];
        let mut projs = Vec::new();
        tick_npcs_with_skills(
            1,
            None,
            &mut projs,
            &mut accounts,
            &mut npcs,
            &gold_templates,
            &tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &leaders,
        );
        assert!(
            scene_dist(npcs[0].x, npcs[0].y, 1000, 1000) > 0.0,
            "boss standing at dist 0 must step away via KeepAttackRange"
        );
        assert_eq!(npcs[0].state, NpcState::Walk);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn boss_ai_param10_max_radius_and_single_step_walk_586() {
        use crate::listen::{Account, Role};
        use crate::player::{CharacterStats, PlayerTables};
        use std::sync::atomic::AtomicU32;

        let root_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let root = jx_data::DataRoot::open(root_path).expect("data/server");
        let tables = jx_legacy_loader::load_player_tables(&root);
        // Boss 562 skills: 368 = Nhân Kiếm Hợp Nhất (melee, r=90), 365 = Thiên Địa Vô Cực (Lua r=480 at lv10).
        let r368 = tables.skill_range_at_level(&root, 368, 20);
        let r365 = tables.skill_range_at_level(&root, 365, 10);
        assert!(r368 <= 112, "expected melee radius for 368, got {r368}");
        assert!(r365 >= 448, "expected ranged Lua radius for 365 lv10, got {r365}");

        let mut obstacles = HashMap::new();
        for rx in 0..4 {
            for ry in 0..4 {
                obstacles.insert((53, rx, ry), Box::new([0u8; 16 * 32]));
            }
        }
        let safe_zones = HashMap::new();
        let mut ground = Vec::new();
        let next_uid = AtomicU32::new(1);
        let leaders = HashMap::new();
        let gold_templates = NpcGoldTemplateTable::default();

        let mk_accounts = |px: i32, py: i32| {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.life_max = 10_000;
            stats.life = 10_000;
            stats.fight_state = 1;
            let role = Role {
                name: "Hero".into(),
                world: 53,
                x: px,
                y: py,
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
                status: CombatStatus::default(),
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
            };
            let mut accounts = HashMap::new();
            accounts.insert(
                "p1".into(),
                Account {
                    password: String::new(),
                    role: Some(role),
                    active_session: Some(1),
                },
            );
            accounts
        };

        // 1. `m_AiParam[10]` uses max attack radius across all 4 slots (slot 1 melee 368, slot 3 ranged 365).
        // At dist = 450 with `ai_params = [0, 0, 0, 100, 0, 0, 100, 0, 0]`, the boss must enter
        // the in-range branch and cast slot 3 (emitting `ncast`) instead of running `CommonAction`.
        let mut accounts = mk_accounts(1000, 1000);
        let mut ranged_boss = test_npc();
        ranged_boss.id = 1;
        ranged_boss.world = 53;
        ranged_boss.x = 1450;
        ranged_boss.y = 1000;
        ranged_boss.spawn_x = 1450;
        ranged_boss.spawn_y = 1000;
        ranged_boss.walk_speed = 10;
        ranged_boss.active_radius = 1000;
        ranged_boss.current_active_radius = 1000;
        ranged_boss.vision_radius = 1000;
        ranged_boss.ai_mode = 1;
        ranged_boss.ai_max_time = 3;
        ranged_boss.ai_params = [0, 0, 0, 100, 0, 0, 100, 0, 0];
        ranged_boss.skills = [(368, 20), (0, 0), (365, 10), (0, 0)];
        ranged_boss.aggro = Some("p1".into());
        ranged_boss.next_ai_tick = 0;
        ranged_boss.next_attack_tick = 0;
        let mut npcs = vec![ranged_boss];
        let mut projs = Vec::new();
        tick_npcs_with_skills(
            1,
            Some(&root),
            &mut projs,
            &mut accounts,
            &mut npcs,
            &gold_templates,
            &tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &leaders,
        );
        let events = &accounts.get("p1").unwrap().role.as_ref().unwrap().pending_events;
        assert!(
            events.iter().any(|e| e.starts_with("ncast 1 365 ")),
            "expected slot 3 ranged cast (skill 365) via m_AiParam[10] max radius, got {events:?}"
        );
        assert_eq!(npcs[0].patrol_target, None);

        // 2. `FollowAttack::WalkTo` takes exactly 1 step on the AI tick (no double step),
        // continues walking during `now < next_ai_tick`, and keeps walking on a subsequent `Idle` roll.
        let mut accounts = mk_accounts(1000, 1000);
        let mut chase_boss = test_npc();
        chase_boss.id = 2;
        chase_boss.world = 53;
        chase_boss.x = 1300;
        chase_boss.y = 1000;
        chase_boss.spawn_x = 1300;
        chase_boss.spawn_y = 1000;
        chase_boss.walk_speed = 10;
        chase_boss.active_radius = 1000;
        chase_boss.current_active_radius = 1000;
        chase_boss.vision_radius = 1000;
        chase_boss.ai_mode = 1;
        chase_boss.ai_max_time = 3;
        chase_boss.ai_params = [0, 100, 0, 0, 0, 0, 0, 0, 0];
        chase_boss.skills = [(368, 20), (0, 0), (365, 10), (0, 0)];
        chase_boss.aggro = Some("p1".into());
        chase_boss.next_ai_tick = 0;
        chase_boss.next_attack_tick = 0;
        let mut npcs = vec![chase_boss];
        let mut projs = Vec::new();

        // Tick 1 (AI tick): must move exactly 10px (1 step, not 20px).
        tick_npcs_with_skills(
            1,
            Some(&root),
            &mut projs,
            &mut accounts,
            &mut npcs,
            &gold_templates,
            &tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &leaders,
        );
        assert_eq!(npcs[0].x, 1290, "AI tick must take exactly 1 walk step");
        assert_eq!(npcs[0].state, NpcState::Walk);
        assert!(npcs[0].patrol_target.is_some());

        // Tick 2 & 3 (`now < next_ai_tick = 4`): must keep stepping 10px per tick.
        for (t, expected_x) in [(2u64, 1280), (3u64, 1270)] {
            tick_npcs_with_skills(
                t,
                Some(&root),
                &mut projs,
                &mut accounts,
                &mut npcs,
                &gold_templates,
                &tables,
                &mut ground,
                &next_uid,
                &obstacles,
                &safe_zones,
                &leaders,
            );
            assert_eq!(npcs[0].x, expected_x, "tick {t} must continue walking smoothly");
            assert_eq!(npcs[0].state, NpcState::Walk);
        }

        // Tick 4 (`now >= next_ai_tick`): force `AiDecision::Idle` — must preserve `do_walk` and keep stepping!
        npcs[0].ai_params = [0, 0, 0, 0, 0, 100, 0, 0, 0];
        tick_npcs_with_skills(
            4,
            Some(&root),
            &mut projs,
            &mut accounts,
            &mut npcs,
            &gold_templates,
            &tables,
            &mut ground,
            &next_uid,
            &obstacles,
            &safe_zones,
            &leaders,
        );
        assert_eq!(npcs[0].x, 1260, "Idle roll must preserve active FollowAttack do_walk");
        assert_eq!(npcs[0].state, NpcState::Walk);
    }
}
