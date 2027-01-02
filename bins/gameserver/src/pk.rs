//! PK rules between players: relation by camp, revenge (cừu sát), damage, PK value and the
//! death penalty. Ported from `KPlayerPK.cpp`, `KNpcSet.cpp` and `KNpc.cpp`.
//!
//! Lock order: `accounts` -> `trades` -> `ground_items`.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use jx_data::{DataRoot, IniFile, TabFile};

use crate::combat::{
    apply_fatally_strike, apply_mana_shield, attack_connects, roll_knockback, scene_dist,
};
use crate::item::{GroundItem, GroundKind, ITEM_GENRE_QUEST};
use crate::listen::{clear_role_effects_on_death, hit_deadly_pct, Account, Role, World};
use crate::player::{
    faction_camp, series_counters, AbradeKind, CharacterStats, EvaluatedSkillDamage, MoveState, PlayerTables,
    SkillElement,
};
use crate::team::{around, fnv1a, wire_name};

pub use jx_pk::*;

/// `KNpcSet::GenOneRelation` for two players.


/// Relation of attacker `a` to target `b` (account `b_acct`).
///
/// Mirrors `KNpcSet::GetRelation(KPlayer*, KPlayer*)` (`re/dump/src/KNpcSet.c:955-1060`):
/// 1. Safe zone (`fight_state == 0`) or novice (`CAMP_BEGIN`) falls back to the camp table.
/// 2. Active revenge (cừu sát) is always `Enemy`.
/// 3. Party members are `Ally`.
/// 4. Same guild members (when neither is `CAMP_FREE`) are `Ally`.
/// 5. If either side is in Đồ sát (`pk_mode == 2`), `LAB_080b665f` returns `Enemy` unless both
///    share the same camp color in `1..=3` (so Luyện công can self-defend against Đồ sát, and
///    `CAMP_FREE` vs `CAMP_FREE` is `Enemy`).
/// 6. Otherwise the camp table decides when both are in Chiến đấu (`pk_mode == 1`).
pub fn relation(a: &Role, b: &Role, b_acct: &str) -> Relation {
    let (ca, cb) = (
        base_camp(&a.stats, crate::player::shxt_factions()),
        base_camp(&b.stats, crate::player::shxt_factions()),
    );
    let fighting = a.stats.fight_state != 0 && b.stats.fight_state != 0;
    if !fighting || ca == CAMP_BEGIN || cb == CAMP_BEGIN {
        return match camp_relation(ca, cb) {
            Relation::Enemy => Relation::None,
            r => r,
        };
    }
    if a.revenge.as_ref().is_some_and(|r| r.active && r.aim == b_acct) {
        return Relation::Enemy;
    }
    if a.team_id != 0 && a.team_id == b.team_id {
        return Relation::Ally;
    }
    // `KNpcSet::GetRelation` (`0x080b6686`): same-guild check runs before Đồ sát (`pk_mode == 2`)
    // forces Enemy, except when either side is `CAMP_FREE` (4) or active enmity above.
    if !a.stats.tong_name.is_empty()
        && a.stats.tong_name == b.stats.tong_name
        && ca != CAMP_FREE
        && cb != CAMP_FREE
    {
        return Relation::Ally;
    }
    if a.stats.pk_mode == 2 || b.stats.pk_mode == 2 {
        let same_color = (1..=3).contains(&ca) && ca == cb;
        return if same_color {
            Relation::Ally
        } else {
            Relation::Enemy
        };
    }
    match camp_relation(ca, cb) {
        Relation::Enemy if a.stats.pk_mode == 0 || b.stats.pk_mode == 0 => Relation::None,
        r => r,
    }
}

/// `Ok` when `a` can attack `b`, else the reason for the player.
pub fn can_attack(a: &Role, b: &Role, b_acct: &str) -> Result<(), &'static str> {
    if relation(a, b, b_acct) == Relation::Enemy {
        return Ok(());
    }
    let (ca, cb) = (
        base_camp(&a.stats, crate::player::shxt_factions()),
        base_camp(&b.stats, crate::player::shxt_factions()),
    );
    Err(if ca == CAMP_BEGIN || cb == CAMP_BEGIN {
        "Không thể tấn công người chơi chữ trắng (tân thủ)!"
    } else if a.stats.pk_mode == 0 {
        "Bạn đang ở chế độ Luyện công, không thể tấn công người chơi khác!"
    } else if a.team_id != 0 && a.team_id == b.team_id {
        "Không thể tấn công đồng đội!"
    } else if !a.stats.tong_name.is_empty()
        && a.stats.tong_name == b.stats.tong_name
        && ca != CAMP_FREE
        && cb != CAMP_FREE
    {
        "Không thể tấn công thành viên cùng bang!"
    } else if ca == cb && ca != CAMP_FREE {
        "Hai người cùng màu không thể tấn công nhau!"
    } else if a.stats.pk_mode == 1 && b.stats.pk_mode == 0 {
        "Đối phương đang ở chế độ Luyện công, không thể tấn công ở chế độ Chiến đấu!"
    } else {
        "Không thể tấn công người chơi này!"
    })
}

fn role<'a>(accounts: &'a HashMap<String, Account>, acct: &str) -> Option<&'a Role> {
    accounts.get(acct)?.role.as_ref()
}

fn role_mut<'a>(accounts: &'a mut HashMap<String, Account>, acct: &str) -> Option<&'a mut Role> {
    accounts.get_mut(acct)?.role.as_mut()
}

// ---- revenge ----

/// `pk_revenge <state> <player_id> <name>`: 0 closed, 1 countdown, 2 active.
pub fn revenge_line(accounts: &HashMap<String, Account>, acct: &str) -> String {
    role(accounts, acct)
        .and_then(|r| r.revenge.as_ref())
        .and_then(|rv| {
            let state = if rv.active { 2 } else { 1 };
            Some(format!("pk_revenge {state} {} {}", fnv1a(&rv.aim), wire_name(&role(accounts, &rv.aim)?.name)))
        })
        .unwrap_or_else(|| "pk_revenge 0 0 -".to_string())
}

/// `KPlayerPK::EnmityPKClose`: closes the revenge of `acct` for both people.
pub fn close_revenge(accounts: &mut HashMap<String, Account>, acct: &str) {
    let Some(rv) = role_mut(accounts, acct).and_then(|r| r.revenge.take()) else {
        return;
    };
    let mut people = vec![acct];
    if let Some(aim) = role_mut(accounts, &rv.aim) {
        if aim.revenge.as_ref().is_some_and(|r| r.aim == acct) {
            aim.revenge = None;
            people.push(&rv.aim);
        }
    }
    for p in people {
        if let Some(r) = role_mut(accounts, p) {
            r.pending_events.push("pk_revenge 0 0 -".to_string());
            // SHXT 2006 client `0x14021c`: "Nhiệm vụ cừu sát của bạn kết thúc!"
            r.pending_msgs.push("Nhiệm vụ cừu sát của bạn kết thúc!".to_string());
        }
    }
}

/// `KPlayerPK::EnmityPKOpen`. The checks run in the order of the original.
pub fn open_revenge(
    accounts: &mut HashMap<String, Account>,
    acct: &str,
    aim: &str,
    now: u64,
) -> Result<(), &'static str> {
    let (Some(me), Some(other)) = (role(accounts, acct), role(accounts, aim)) else {
        return Err("Không tìm thấy người chơi đó.");
    };
    if acct == aim {
        return Err("Không thể cừu sát chính mình!");
    }
    if !around((me.world, me.x, me.y), (other.world, other.x, other.y)) {
        return Err("Người chơi đó ở quá xa.");
    }
    if me.stats.fight_state == 0 {
        return Err("Bạn đang ở trạng thái phi chiến đấu!");
    }
    if other.stats.fight_state == 0 {
        return Err("Đối phương đang ở trạng thái phi chiến đấu!");
    }
    if me.stats.forbid_enmity || other.stats.forbid_enmity {
        return Err("Khu vực này cấm cừu sát!");
    }
    // `m_Camp`: the own camp, not the camp of the party.
    let own_camp = |s: &CharacterStats| if s.camp != 0 { s.camp } else { faction_camp(&s.faction) };
    if own_camp(&me.stats) == CAMP_BEGIN {
        return Err("Người mới không thể cừu sát!");
    }
    if me.revenge.is_some() {
        return Err("Bạn đang cừu sát với người khác!");
    }
    if own_camp(&other.stats) == CAMP_BEGIN {
        return Err("Bạn không thể cừu sát người mới!");
    }
    if me.stats.is_dead() || other.stats.is_dead() {
        return Err("Không thể cừu sát lúc này!");
    }
    let names = [other.name.clone(), me.name.clone()];
    close_revenge(accounts, aim);
    for (i, (who, with)) in [(acct, aim), (aim, acct)].into_iter().enumerate() {
        if let Some(r) = role_mut(accounts, who) {
            r.revenge = Some(Revenge { aim: with.to_string(), launcher: i == 0, start_tick: now + REVENGE_COUNTDOWN, active: false });
            // `SetFightMode` before the declaration does not close it.
            r.stats.fight_mode_set = false;
            // SHXT 2006 client `0x140240` & `0x14025c`.
            r.pending_msgs.push(format!("{} cùng với bạn cừu sát!", names[i]));
            r.pending_msgs.push("Sau 10 giây bắt đầu tiến hành cừu sát!".to_string());
        }
        let line = revenge_line(accounts, who);
        if let Some(r) = role_mut(accounts, who) {
            r.pending_events.push(line);
        }
    }
    Ok(())
}

/// Every tick: closes the revenge of people who died, changed fight mode or left, and starts the
/// ones whose countdown is over (`KPlayerPK::EnmityPKCountDown`).
pub fn tick(accounts: &mut HashMap<String, Account>, now: u64) {
    let mut close = Vec::new();
    let mut start = Vec::new();
    for (acct, acc) in accounts.iter_mut() {
        let Some(r) = acc.role.as_mut() else { continue };
        let fight_mode_set = std::mem::take(&mut r.stats.fight_mode_set);
        if let Some(rv) = r.revenge.as_ref() {
            if fight_mode_set || r.stats.is_dead() {
                close.push(acct.clone());
            } else if !rv.active && now >= rv.start_tick {
                start.push(acct.clone());
            }
        }
    }
    for (acct, acc) in accounts.iter() {
        if let Some(r) = acc.role.as_ref() {
            if let Some(rv) = r.revenge.as_ref() {
                // Also closes when either side changes subworld (`KPlayerSet::PrepareExchange` `0x080dcb57`).
                let paired = role(accounts, &rv.aim).is_some_and(|o| {
                    o.world == r.world && o.revenge.as_ref().is_some_and(|orv| orv.aim == *acct)
                });
                if !paired {
                    close.push(acct.clone());
                }
            }
        }
    }
    for acct in close {
        close_revenge(accounts, &acct);
    }
    for acct in start {
        let Some(rv) = role_mut(accounts, &acct).and_then(|r| r.revenge.as_mut()) else {
            continue;
        };
        rv.active = true;
        let line = revenge_line(accounts, &acct);
        if let Some(r) = role_mut(accounts, &acct) {
            r.pending_events.push(line);
            // SHXT 2006 client `0x140284`.
            r.pending_msgs.push("Bây giờ bắt đầu tiến hành cừu sát!".to_string());
        }
    }
}

// ---- damage ----

/// `KNpc::ReceiveDamage` and `KNpc::CalcDamage` between two players.
/// Returns the damage, `None` for a miss. The caller settles the deaths.
pub fn strike(tables: &PlayerTables, attacker: &mut Role, a_acct: &str, target: &mut Role, t_acct: &str, blow: &Blow) -> Option<i32> {
    strike_detailed(tables, attacker, a_acct, target, t_acct, blow).map(|r| r.dmg)
}

/// Same as [`strike`], preserving element/crit/fatal metadata for floating damage text.
pub fn strike_detailed(
    tables: &PlayerTables,
    attacker: &mut Role,
    a_acct: &str,
    target: &mut Role,
    t_acct: &str,
    blow: &Blow,
) -> Option<crate::combat::HitResult> {
    strike_detailed_with_obstacles::<HashMap<jx_combat::lookup::CellKey, jx_data::Obstacles>>(
        tables, attacker, a_acct, target, t_acct, blow, None,
    )
}

/// Same as [`strike_detailed`], checking `obstacles` during `knockback_p`
/// (`KNpc::DoKnockBack` `0x08099b80` -> `TestMovePos` `0x08099900`) when provided.
pub fn strike_detailed_with_obstacles<O: jx_combat::lookup::Lookup<jx_combat::lookup::CellKey, jx_data::Obstacles>>(
    tables: &PlayerTables,
    attacker: &mut Role,
    a_acct: &str,
    target: &mut Role,
    t_acct: &str,
    blow: &Blow,
    obstacles: Option<&O>,
) -> Option<crate::combat::HitResult> {
    let Blow { eval, now, seed, .. } = *blow;
    target.last_combat_tick = now;
    if target.is_simbot && !attacker.is_simbot {
        target.pending_events.push(format!("bot_pvp_hit {a_acct} {now}"));
    }
    let eff_def = (target.stats.defense() + target.status.curse_def_add(now)).max(0);
    if !attack_connects(blow.uses_ar, blow.attack_rating, eff_def, eval.ignore_def, seed ^ 0x7711) {
        target.pending_events.push(format!("pmiss {}", fnv1a(a_acct)));
        return None;
    }
    let res_pairs = target.stats.resistances_raw_and_max(tables);
    let tb = target.stats.compute_equip_bonuses();
    let deadly_pct = (hit_deadly_pct(&attacker.stats, eval) + attacker.status.curse_deadly_strike_p(now)).max(0);
    let res_deltas = [
        target.status.curse_res_delta(now, None),
        target.status.curse_res_delta(now, Some(SkillElement::Cold)),
        target.status.curse_res_delta(now, Some(SkillElement::Fire)),
        target.status.curse_res_delta(now, Some(SkillElement::Light)),
        target.status.curse_res_delta(now, Some(SkillElement::Poison)),
    ];
    let armors = [
        tb.physics_armor_v,
        tb.cold_armor_v,
        tb.fire_armor_v,
        tb.light_armor_v,
        tb.poison_armor_v,
    ];
    let resolved = crate::combat::resolve_five_channel_hit(crate::combat::FiveChannelHitInput {
        eval,
        attacker_phys_dmg_p: attacker.status.curse_phys_dmg_p(now),
        attacker_series: eval.series,
        defender_series: target.stats.series as i32,
        defender_hp: target.stats.life,
        res_pairs,
        res_deltas,
        armors,
        min_res_floor: crate::combat::MIN_RESIST_FLOOR,
        dynamic_magic_shield: tb.dynamic_magic_shield,
        deadly_pct,
        fatally_strike_pct: 0, // rolled below after mana_shield on remaining life
        fatally_strike_res: 0,
        crit_seed: seed ^ 0xC817,
        fatal_seed: seed ^ 0xFA7A,
    });
    let [phys, m_cold, m_fire, m_light, m_poison] = resolved.channels;
    let crit = resolved.crit;
    let series_delta = resolved.series_delta;
    let m_skill_elem = m_cold + m_fire + m_light + m_poison;
    let sum = phys + m_skill_elem;
    let scaled_dmg = tables.pk.scale(sum);

    crate::combat::apply_hit_element_effects_with_series_delta(
        &mut target.status,
        now,
        a_acct,
        eval,
        eval.elem,
        1,
        tb.freeze_reduce,
        tb.stun_reduce,
        tb.poison_reduce,
        tb.poison_dmg_reduce,
        eval.eq_poison,
        series_delta,
        1,
        1,
        0,
        seed,
    );

    let hp_before = target.stats.life.max(0);
    let (dmg, phys_after_shield, new_mana) = if target.dev_flags.god {
        (0, 0, target.stats.mana)
    } else if tb.mana_shield_pct > 0 {
        let scaled_ch = [phys, m_cold, m_fire, m_light, m_poison]
            .map(|c| if c > 0 { tables.pk.scale(c) } else { 0 });
        let (post_ch, total_after, next_mana) =
            crate::combat::apply_mana_shield_channels(scaled_ch, target.stats.mana, tb.mana_shield_pct);
        (total_after, post_ch[0], next_mana)
    } else {
        let phys_rem = if phys <= 0 { 0 } else { tables.pk.scale(phys) };
        (scaled_dmg, phys_rem, target.stats.mana)
    };
    let phys_hp_lost = phys_after_shield.clamp(0, hp_before);
    target.stats.mana = new_mana;
    let fatal_extra = if target.dev_flags.god {
        target.stats.life = target.stats.life_max;
        0
    } else {
        target.stats.life = (target.stats.life - dmg).max(0);
        let fe = apply_fatally_strike(
            target.stats.life,
            eval.fatally_strike_pct,
            tb.fatally_strike_res,
            seed ^ 0xFA7A,
        );
        if fe > 0 {
            target.stats.life = (target.stats.life - fe).max(0);
        }
        fe
    };
    if target.stats.life > 0
        && eval.do_hurt > 0
        && (eval.do_hurt >= 100 || crate::combat::rng_percent(seed ^ 0xD048_5552) < eval.do_hurt)
    {
        target
            .status
            .try_do_hurt(now, tables.hurt_frame, tb.hit_recover + target.status.curse_hit_recover_v(now), false, seed ^ 0x4855_5254);
    }
    if roll_knockback(eval.knockback_pct, seed ^ 0x4B42) {
        if let Some(obs) = obstacles {
            let (nx, ny) = crate::combat::knockback_pos(
                target.x,
                target.y,
                attacker.x,
                attacker.y,
                64,
                target.world,
                obs,
            );
            target.x = nx;
            target.y = ny;
        } else {
            let dx = target.x - attacker.x;
            let dy = target.y - attacker.y;
            let len = ((dx as f64).hypot(dy as f64)).max(1.0);
            target.x += (dx as f64 / len * 64.0) as i32;
            target.y += (dy as f64 / len * 64.0) as i32;
        }
    }
    attacker.stats.apply_steal(phys_hp_lost, eval.steal_life, eval.steal_mana);
    if tb.dmg_to_mana > 0 {
        target.stats.mana = (target.stats.mana + tb.dmg_to_mana * dmg / 100).min(target.stats.mana_max);
    }
    // The returned part comes from each non-zero damage channel before `rate`, then passes
    // through the attacker's `returnres_p` (max 95%), PK `rate`, and `manashield_p`.
    let (flat, pct) = if blow.is_melee {
        (
            tb.melee_ret,
            (tb.melee_ret_pct + target.status.curse_melee_return_p(now)).max(0),
        )
    } else {
        (
            tb.range_ret,
            (tb.range_ret_pct + target.status.curse_range_return_p(now)).max(0),
        )
    };
    let ret_channels = [phys, m_cold, m_fire, m_light, m_poison];
    let ab = attacker.stats.compute_equip_bonuses();
    let returned_raw = crate::combat::calc_return_damage_mitigated(
        flat,
        pct,
        &ret_channels,
        ab.return_res_p,
        tables.pk.rate,
    );
    if returned_raw > 0 && !attacker.dev_flags.god {
        let (returned, new_atk_mana) =
            apply_mana_shield(returned_raw, attacker.stats.mana, ab.mana_shield_pct);
        attacker.stats.mana = new_atk_mana;
        if returned > 0 {
            attacker.stats.life = (attacker.stats.life - returned).max(0);
            attacker.pending_events.push(format!("phit {} {returned}", fnv1a(t_acct)));
        }
        attacker.stat_dirty = true;
    }
    let (worn, notices) = target.stats.abrade_equipped(AbradeKind::Defend, seed ^ 0x4445_4641);
    if worn {
        target.inv_dirty = true;
        target.pending_msgs.extend(notices);
    }
    target.stat_dirty = true;
    target.pending_events.push(format!("phit {} {dmg}", fnv1a(a_acct)));
    let display_channels =
        crate::combat::HitResult::scale_channels_for_display(ret_channels, dmg);
    Some(crate::combat::HitResult {
        dmg,
        elem: crate::combat::HitResult::dominant_elem(eval.elem, display_channels),
        crit,
        fatal: fatal_extra > 0,
        channels: display_channels,
    })
}

/// Area part of an attack on `main`: other enemies near it, as against monsters.
/// Returns the accounts that were hit.
pub fn splash(
    tables: &PlayerTables,
    accounts: &mut HashMap<String, Account>,
    a_acct: &str,
    main: &str,
    cells: i32,
    blow: &Blow,
) -> Vec<String> {
    let (Some(attacker), Some(center)) = (role(accounts, a_acct), role(accounts, main)) else {
        return Vec::new();
    };
    if cells <= 0 {
        return Vec::new();
    }
    let mut near: Vec<(f64, String)> = accounts
        .iter()
        .filter_map(|(k, a)| Some((k, a.role.as_ref()?)))
        .filter(|(k, r)| {
            *k != a_acct
                && *k != main
                && r.world == center.world
                && !r.stats.is_dead()
                && r.stats.fight_state != 0
                && relation(attacker, r, k) == Relation::Enemy
        })
        .filter(|(_, r)| crate::combat::in_missile_damage_cells((center.x, center.y), (r.x, r.y), cells, false))
        .map(|(k, r)| (scene_dist(r.x, r.y, center.x, center.y), k.clone()))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    // `KMissle::ProcessDamage` (`0x0808c720`): every target in the area takes 100% damage with no count cap.
    let eval = blow.eval.clone();
    let mut hit = Vec::new();
    for (_, acct) in near {
        let [Some(a), Some(t)] = accounts.get_disjoint_mut([a_acct, acct.as_str()]) else {
            continue;
        };
        let (Some(a), Some(t)) = (a.role.as_mut(), t.role.as_mut()) else {
            continue;
        };
        if a.stats.is_dead() {
            break;
        }
        let one = Blow { eval: &eval, uses_ar: false, seed: blow.seed ^ fnv1a(&acct) as u64, ..*blow };
        if let Some(res) = strike_detailed(tables, a, a_acct, t, &acct, &one) {
            let tokens = res.tokens();
            a.pending_events.push(format!("hit {} {} {} {} {tokens}", fnv1a(&acct), res.dmg, t.stats.life, t.stats.life_max));
        }
        hit.push(acct);
    }
    hit
}

// ---- death ----

/// `KNpc::DeathCalcPKValue` (`0x080948c0`): PK value that `killer` gets for the death of `victim`.
fn killer_gain(cfg: &PkConfig, victim: &Role, killer: &Role, k_acct: &str) -> i32 {
    if victim.revenge.as_ref().is_some_and(|r| r.active && r.aim == k_acct) {
        let launcher = killer.revenge.as_ref().is_some_and(|r| r.launcher);
        return if launcher { cfg.enmity_add } else { 0 };
    }
    // Butcher (Đồ sát, mode 2) killing a Luyện công (mode 0) player grants `ButcherPKExercise` at ANY level.
    if killer.stats.pk_mode == 2 && victim.stats.pk_mode == 0 {
        return cfg.butcher_pk_exercise;
    }
    0
}

/// `KNpc::DeathPunish(enumDEATH_MODE_PLAYER_PUNISH)`. Returns `(lost_exp, lost_money, ground)`.
fn punish(r: &mut Role, row: Punish, trading: bool, seed: u64) -> (i32, i32, Vec<GroundKind>) {
    let s = &mut r.stats;
    let part = |v: i32, permille: i32| (v.max(0) as i64 * permille as i64 / 1000) as i32;
    // `KPlayer::DirectAddExp`: EXP can go down to `-next_exp`. The level stays.
    let before = s.exp;
    let mut loss = part(s.next_exp, row.exp);
    if row.max_exp_loss > 0 {
        loss = loss.min(row.max_exp_loss);
    }
    s.exp = (s.exp - loss).max(-s.next_exp);
    let lost_exp = before - s.exp;
    let lost_money = part(s.cash, row.money);
    s.cash -= lost_money;
    let mut ground = Vec::new();
    if lost_money / 2 > 0 {
        ground.push(GroundKind::Money(lost_money / 2));
    }

    let mut items = Vec::new();
    if !trading && row.item > 0 {
        let mut i = 0;
        s.bag.retain(|it| {
            i += 1;
            let falls = it.genre != ITEM_GENRE_QUEST && roll(seed ^ (i << 20), 1000) < row.item as u64;
            if falls {
                items.push(it.clone());
            }
            !falls
        });
    }
    if roll(seed ^ 0xE901, 1000) < row.equip as u64 {
        let worn = |s: &CharacterStats, i: usize| if s.equipped[i].is_some() { EQUIP_DROP_WEIGHT[i] } else { 0 };
        let total: u64 = (0..EQUIP_DROP_WEIGHT.len()).map(|i| worn(s, i)).sum();
        if total > 0 {
            let mut pick = roll(seed ^ 0xE902, total);
            for i in 0..EQUIP_DROP_WEIGHT.len() {
                let w = worn(s, i);
                if pick < w {
                    items.extend(s.equipped[i].take());
                    break;
                }
                pick -= w;
            }
        }
    }
    // The next flush sends the bag and recalculates the bonuses of worn items.
    r.inv_dirty |= !items.is_empty();
    for it in items {
        r.pending_msgs.push(format!("Bạn đã đánh rơi [{}]!", it.name));
        ground.push(GroundKind::Item(it));
    }
    (lost_exp, lost_money, ground)
}

/// Death of `victim` by the player `killer`: PK value, penalty and end of the revenge.
/// Returns what falls on the ground. `trading` keeps the bag (`CheckTrading`).
fn settle(
    accounts: &mut HashMap<String, Account>,
    tables: &PlayerTables,
    victim: &str,
    killer: &str,
    trading: bool,
    seed: u64,
) -> Vec<GroundKind> {
    let cfg = &tables.pk;
    let Some(v) = role(accounts, victim) else {
        return Vec::new();
    };
    // `DeathCalcPKValue`: outside fight mode the death counts as one by a monster.
    let by_player = v.stats.fight_state != 0;
    if by_player {
        let gain = role(accounts, killer).map(|k| killer_gain(cfg, v, k, killer)).unwrap_or(0);
        if let Some(k) = role_mut(accounts, killer).filter(|_| gain != 0) {
            k.stats.set_pk_value(k.stats.pk_value + gain);
            k.stat_dirty = true;
        }
    }
    let Some(v) = role_mut(accounts, victim) else {
        return Vec::new();
    };
    clear_role_effects_on_death(v);
    let (lost_exp, lost_money, ground) = if !v.stats.death_punish {
        (0, 0, Vec::new())
    } else if by_player {
        let row = cfg.punish[v.stats.pk_value.clamp(0, MAX_PK_VALUE) as usize];
        let out = punish(v, row, trading, seed);
        let pct_after = exp_percent(v.stats.exp, v.stats.next_exp);
        if pct_after > cfg.not_sub_pk_exp_pct {
            v.stats.set_pk_value(v.stats.pk_value + cfg.be_killed_add);
        }
        if pct_after <= cfg.not_fight_exp_pct {
            v.stats.pk_mode = 0;
        }
        out
    } else {
        let (exp, money, dropped) = v.stats.apply_npc_death_punish();
        (exp, money, if dropped > 0 { vec![GroundKind::Money(dropped)] } else { Vec::new() })
    };
    v.stats.move_state = MoveState::Stand;
    v.dialog = None;
    v.stat_dirty = true;
    v.pending_events.push(format!("pdead {lost_exp} {lost_money} {}", match ground.first() {
        Some(GroundKind::Money(m)) => *m,
        _ => 0,
    }));
    close_revenge(accounts, victim);
    ground
}

/// [`settle`] with the trade and ground locks. The caller holds `accounts`.
pub fn settle_death(world: &World, accounts: &mut HashMap<String, Account>, victim: &str, killer: &str, now: u64) {
    let trading = world.modules.is_busy(victim);
    let seed = now ^ (fnv1a(victim) as u64) << 21 ^ fnv1a(killer) as u64;
    // `KNpc::DeathPunish` (`0x08098305..0x0809833d`) only enters `KPlayer::PkPunish` (`0x080cd5f9`
    // -> `KPlayerChat::MakeEnemy`) when `nMode == 2` (active fight mode + death punish enabled).
    let pk_punished = role(accounts, victim).is_some_and(|v| v.stats.fight_state != 0 && v.stats.death_punish);
    let falls = settle(accounts, &world.player_tables, victim, killer, trading, seed);
    if pk_punished {
        crate::social::make_enemy_on_pk_death(accounts, victim, killer);
    }
    world.modules.on_death(world, accounts, victim);
    let Some(v) = role(accounts, victim) else { return };
    let mut ground = world.ground_items.lock().expect("ground_items");
    for kind in falls {
        ground.push(GroundItem {
            id: world.next_uid.fetch_add(1, Ordering::Relaxed),
            world: v.world,
            x: v.x,
            y: v.y,
            spawned_tick: now,
            owner: None,
            belong_until: 0,
            life_ticks: crate::item::DEFAULT_GROUND_LIFE_TICKS,
            kind,
        });
    }
}

#[cfg(test)]
#[path = "pk_tests.rs"]
pub(crate) mod tests;
