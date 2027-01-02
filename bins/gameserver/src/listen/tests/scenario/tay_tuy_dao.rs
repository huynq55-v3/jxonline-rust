//! Kịch bản tổng thể cho Epic #370 (Tẩy Tủy đảo) & Issue #846 (Sơn động thí luyện Mission 10).
//!
//! Chạy với `cargo test -p gameserver tay_tuy_dao_full_lifecycle_and_mission10_cave_scenario_846 -- --nocapture`
//! để in bảng kiểm chứng Markdown đầy đủ.

use super::*;
use crate::listen::commands::{
    apply_other_script_players_locked, deliver_other_script_players, emit_script_outcome,
    run_role_script, tick_player_timers_and_missions,
};
use std::path::Path;

const CLEARHOLE_SCRIPT: &str = r"\script\missions\clearskill\clearhole.lua";
const NPC_THICH_MINH: &str = r"\script\global\dac_thu_dung_dia\mong_canh\npc\lo_nhan_ban_tang.lua";
const SWITCH_TRAPS: [&str; 4] = [
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_1.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_2.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_3.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_4.lua",
];
const ENTER_CAVE_TRAP_1: &str =
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\mong_canh_to_mong_canh_son_dong_1.lua";
const EXIT_CAVE_TRAP_1: &str =
    r"\script\global\dac_thu_dung_dia\mong_canh_son_dong\trap\mong_canh_son_dong_to_mong_canh_1.lua";

fn refundable_skill_total(s: &CharacterStats, tables: &PlayerTables) -> i32 {
    let spent: i32 = s
        .skills
        .iter()
        .filter(|sk| {
            !CharacterStats::is_basic_attack(sk.id)
                && !matches!(sk.id, 210 | 400)
                && !tables
                    .skill_def(sk.id)
                    .is_some_and(|d| d.weapon_skill || d.is_exp_skill)
        })
        .map(|sk| sk.level.max(0))
        .sum();
    spent + s.skill_points
}

fn total_attr_points(s: &CharacterStats) -> i32 {
    s.strength + s.dexterity + s.vitality + s.energy + s.attr_points
}

fn find_trap_mps(world: &World, map_id: i32, script_vpath: &str) -> (i32, i32) {
    let want_tid = world
        .trap_scripts
        .iter()
        .find(|(_, vp)| vp.eq_ignore_ascii_case(script_vpath))
        .map(|(&tid, _)| tid)
        .unwrap_or_else(|| panic!("chưa index script trap {script_vpath}"));
    let mut cells: Vec<(i32, i32)> = world
        .traps
        .ready
        .iter()
        .filter(|(&(w, _, _), &tid)| w == map_id && tid == want_tid)
        .map(|(&(_, gx, gy), _)| (gx, gy))
        .collect();
    cells.sort_unstable();
    let is_walkable = |mx: i32, my: i32| -> bool {
        let ((rx, ry), cell, dx, dy) = jx_data::locate_with_offset(mx, my);
        world
            .obstacles
            .get(&(map_id, rx, ry))
            .is_some_and(|g| !jx_data::is_blocked_at(g, cell, dx, dy))
    };
    for &(gx, gy) in &cells {
        let (mx, my) = (gx * 32 + 16, gy * 32 + 16);
        if is_walkable(mx, my) {
            return (mx, my);
        }
    }
    for &(gx, gy) in &cells {
        for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (mx, my) = ((gx + ox) * 32 + 16, (gy + oy) * 32 + 16);
            if is_walkable(mx, my) {
                return (mx, my);
            }
        }
    }
    cells
        .first()
        .map(|&(gx, gy)| (gx * 32 + 16, gy * 32 + 16))
        .unwrap_or_else(|| panic!("không tìm thấy trap {script_vpath} (tid={want_tid:#x}) trên map {map_id}"))
}

fn run_script_on_account(world: &World, acct: &str, script: &str, func: &str) -> String {
    let (outcome, snap) = run_role_script(world, acct, script, func)
        .unwrap_or_else(|e| panic!("run_role_script({acct}, {script}, {func}) failed: {e}"));
    let (out, other_deliveries) = {
        let mut accounts = world.accounts.lock().unwrap();
        let role = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
        let prev_world = role.world;
        let prev_fight = role.stats.fight_state;
        role.world = snap.world;
        role.x = snap.x;
        role.y = snap.y;
        role.stats = snap.stats;
        if !outcome.fight_state_set {
            let _ = crate::listen::sync_world_transition_fight_state(
                &world.safe_zones,
                prev_world,
                prev_fight,
                role,
            );
        }
        let mut out = String::new();
        emit_script_outcome(
            script.into(),
            outcome,
            role,
            &world.player_tables,
            &world.root,
            &world.modules,
            &world.item_catalog,
            &world.next_uid,
            &mut out,
        );
        let deliveries = apply_other_script_players_locked(world, &mut accounts, script, snap.others);
        (out, deliveries)
    };
    deliver_other_script_players(world, other_deliveries);
    out
}

fn form_party(world: &World, leader: &str, member: &str) {
    crate::team::clear_invite_cooldown(world, leader);
    // Đặt 2 người gần nhau để hợp lệ khoảng cách mời tổ đội.
    {
        let mut accounts = world.accounts.lock().unwrap();
        let (lw, lx, ly) = {
            let l = accounts.get(leader).unwrap().role.as_ref().unwrap();
            (l.world, l.x, l.y)
        };
        let m = accounts.get_mut(member).unwrap().role.as_mut().unwrap();
        m.world = lw;
        m.x = lx + 32;
        m.y = ly;
    }
    let mut a_acct = Some(leader.to_string());
    let mut b_acct = Some(member.to_string());
    let leader_hash = crate::team::fnv1a(leader);
    let member_hash = crate::team::fnv1a(member);
    let r1 = command(&format!("team_invite {member_hash}"), &mut a_acct, 1, world);
    assert!(r1.contains("ok team_invite"), "team_invite failed: {r1}");
    let r2 = command(&format!("team_reply {leader_hash} 1"), &mut b_acct, 2, world);
    assert!(r2.contains("ok team_reply"), "team_reply failed: {r2}");
}

fn step_on_trap(world: &World, acct: &str, session_id: u64, map_id: i32, script_vpath: &str) -> String {
    let (tx, ty) = find_trap_mps(world, map_id, script_vpath);
    {
        let mut accounts = world.accounts.lock().unwrap();
        let role = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
        role.world = map_id;
        role.x = tx;
        role.y = ty;
        role.last_trap_id = 0;
        role.last_move_at = None;
    }
    let mut a = Some(acct.to_string());
    command(&format!("move {tx} {ty}"), &mut a, session_id, world)
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_tuy_dao_full_lifecycle_and_mission10_cave_scenario_846() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let (root, start, ..) = crate::open_data(data.to_str().unwrap(), None).expect("data/server");
    let (slots, tables) = crate::find_maps(&root, Some(&[1, 242, 249, 250]));
    let maps = crate::load_maps(&root, &slots);
    let world = build_world(
        root,
        &maps,
        None,
        start,
        Modules::of_pack(&[]).unwrap(),
        tables,
        None,
        None,
    );
    let mut report = ScenarioReport::new(
        "Vòng đời Tẩy Tủy đảo (#370) & Sơn động thí luyện Mission 10 (#846)",
    );

    // Tạo 2 nhân vật Thiếu Lâm lv 90 ở Phượng Tường (1) có kỹ năng thường, bị động, aura, 9x (318), 210/400 và đao yêu cầu req_str=100.
    let make_hero = |acct: &str, name: &str, uid_seed: u32| -> Role {
        let mut r = Role::from_role_data(
            &jx_role::starter_role_data(acct, name, 0, 0, 1),
            &world.player_tables,
            &world.item_catalog,
            &world.obstacles,
            (1, 51200, 102400),
        );
        r.stats.set_level(90, &world.player_tables);
        r.stats.camp = 1;
        r.stats.cur_camp = 1;
        r.stats.faction = "少林派".into();
        r.stats.rev_pos = (1, 1);
        r.stats.cash = 50_000;
        r.stats.exp = 123_456;
        r.stats.add_stat(crate::player::StatKind::Strength, 100, &world.player_tables).unwrap();
        r.stats.learn_magic(14, 15);
        r.stats.learn_magic(10, 10);
        r.stats.learn_magic(21, 10); // Dịch Cân Kinh (passive)
        r.stats.learn_magic(16, 12); // La Hán Trận (aura)
        r.stats.learn_magic(318, 16); // Đạt Ma Độ Giang (9x IsExpSkill)
        if let Some(sk) = r.stats.skills.iter_mut().find(|s| s.id == 318) {
            sk.exp = 88_888;
        }
        r.stats.learn_magic(210, 1);
        r.stats.learn_magic(400, 1);
        r.stats.skill_points = 42;
        let blade = ItemInstance {
            uid: uid_seed,
            name: "Huyền Thiết Đao".into(),
            genre: crate::item::ITEM_GENRE_EQUIP,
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
            min_dmg: 60,
            max_dmg: 100,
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
            magic: vec![crate::item::MagicLine { attr_id: 85, val: 200, param3: 0 }],
            magic_times: Vec::new(),
            forbit_sell: false,
            stack: jx_item::StackRule::NONE,
        };
        r.stats.equipped[2] = Some(blade);
        r.stats.recalc_equip_bonuses(&world.player_tables);
        r.active_aura = Some((16, 12));
        r.stats.set_aura_bonus(16, crate::player::AuraStateBonus { melee_ret_pct: 40, ..Default::default() });
        r.stats.refresh_passives(&world.player_tables, || world.root.lock().unwrap());
        r
    };

    let hero_a = make_hero("ttd_a", "DoiTruong", 7001);
    let hero_b = make_hero("ttd_b", "ThanhVien", 7002);
    let init_skill_total_a = refundable_skill_total(&hero_a.stats, &world.player_tables);
    let init_attr_total_a = total_attr_points(&hero_a.stats);
    let init_skill_total_b = refundable_skill_total(&hero_b.stats, &world.player_tables);
    let init_attr_total_b = total_attr_points(&hero_b.stats);

    let (tx_a, mut rx_a) = std::sync::mpsc::channel::<String>();
    let (tx_b, rx_b) = std::sync::mpsc::channel::<String>();
    world.push_txs.lock().unwrap().insert(1, tx_a);
    world.push_txs.lock().unwrap().insert(2, tx_b);
    {
        let mut accounts = world.accounts.lock().unwrap();
        accounts.insert("ttd_a".into(), Account { password: String::new(), role: Some(hero_a), active_session: Some(1) });
        accounts.insert("ttd_b".into(), Account { password: String::new(), role: Some(hero_b), active_session: Some(2) });
    }

    // --- Bước 1: Cả 2 vào Tẩy Tủy đảo (242) miễn phí từ Phượng Tường (1) ---
    for acct in ["ttd_a", "ttd_b"] {
        world.accounts.lock().unwrap().get_mut(acct).unwrap().role.as_mut().unwrap().stats.task_temps.insert(101, 1);
        let _ = run_script_on_account(&world, acct, CLEARHOLE_SCRIPT, "CSP_FreeEnterClearMap");
    }
    let step1_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        a.world == 242 && b.world == 242 && a.stats.disabled_use_town_p && b.stats.disabled_use_town_p && !a.stats.death_punish
    };
    report.record(
        "1. Vào Tẩy Tủy đảo (242) từ Phượng Tường (1)",
        "Cả 2 lên đảo 242, khóa phù/sạp, SetPunish(0)",
        format!("world_a/b=242, valid={step1_ok}"),
        step1_ok,
        "",
    );

    // --- Bước 2: Tẩy kỹ năng + tiềm năng, bảo toàn 9x/210/400, tắt aura, kiểm tra req_str và cộng lại ---
    let clear_sk_out = run_script_on_account(&world, "ttd_a", NPC_THICH_MINH, "DoClearSkillCore");
    let _ = run_script_on_account(&world, "ttd_a", NPC_THICH_MINH, "DoClearPropCore");
    let mid_respec_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let sk318 = a.stats.skills.iter().find(|s| s.id == 318).unwrap();
        clear_sk_out.contains("aura 0\n")
            && a.active_aura.is_none()
            && a.stats.passive_bonuses.is_empty()
            && sk318.level == 16
            && sk318.exp == 88_888
            && a.stats.have_magic(210) == 1
            && a.stats.have_magic(400) == 1
            && !a.stats.is_equip_slot_active(2)
            && refundable_skill_total(&a.stats, &world.player_tables) == init_skill_total_a
            && total_attr_points(&a.stats) == init_attr_total_a
    };
    let mut acct_a = Some("ttd_a".to_string());
    let _ = command("addstat str 65", &mut acct_a, 1, &world); // 35 + 65 = 100 -> kích hoạt lại đao
    let _ = command("addskill 14", &mut acct_a, 1, &world);
    let after_realloc_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        a.stats.is_equip_slot_active(2)
            && refundable_skill_total(&a.stats, &world.player_tables) == init_skill_total_a
            && total_attr_points(&a.stats) == init_attr_total_a
    };
    report.record(
        "2. Tẩy điểm kỹ năng/tiềm năng & cộng lại trên đảo",
        "Giữ 9x(318)+210+400, tắt aura, đao tắt rồi bật lại, tổng điểm bất biến",
        format!("mid_ok={mid_respec_ok}, realloc_ok={after_realloc_ok}, sk={init_skill_total_a}, attr={init_attr_total_a}"),
        mid_respec_ok && after_realloc_ok,
        clear_sk_out,
    );

    // --- Bước 3: Kiểm chứng 4 trap CSP_SwitchTrap trên đảo & đánh thử 3 loại cọc tập đánh ---
    let mut all_4_traps_ok = true;
    for trap in SWITCH_TRAPS {
        let _ = step_on_trap(&world, "ttd_a", 1, 242, trap);
        let f1 = {
            let accounts = world.accounts.lock().unwrap();
            let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
            a.stats.fight_state == 1 && a.stats.pk_mode == 0 && a.stats.forbid_change_pk && a.stats.logout_rv
        };
        let _ = step_on_trap(&world, "ttd_a", 1, 242, trap);
        let f0 = {
            let accounts = world.accounts.lock().unwrap();
            let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
            a.stats.fight_state == 0 && a.stats.pk_mode == 1 && !a.stats.forbid_change_pk
        };
        if !(f1 && f0) {
            all_4_traps_ok = false;
        }
    }
    // Chuyển sang fight_state=1 qua trap 1 rồi đánh thử Cọc gỗ (585, 3000), Bao cát (587, 10000), Mộc nhân (586, 30000).
    let _ = step_on_trap(&world, "ttd_a", 1, 242, SWITCH_TRAPS[0]);
    let mut dummies_hit = 0usize;
    for (tpl, want_hp) in [(585, 3000), (587, 10000), (586, 30000)] {
        let (nid, nx, ny, hp_before) = {
            let npcs = world.npcs.lock().unwrap();
            let n = npcs
                .iter()
                .find(|n| n.world == 242 && n.template == tpl && n.hp_max == want_hp)
                .unwrap_or_else(|| panic!("thiếu cọc tập đánh tpl={tpl} hp={want_hp} trên 242"));
            (n.id, n.x, n.y, n.hp)
        };
        {
            let mut accounts = world.accounts.lock().unwrap();
            let a = accounts.get_mut("ttd_a").unwrap().role.as_mut().unwrap();
            a.x = nx - 32;
            a.y = ny;
            a.action_ready_frame = 0;
            a.skill_next_cast_frame.clear();
        }
        let mut hit = false;
        for _ in 0..8 {
            {
                let mut accounts = world.accounts.lock().unwrap();
                let a = accounts.get_mut("ttd_a").unwrap().role.as_mut().unwrap();
                a.action_ready_frame = 0;
                a.skill_next_cast_frame.clear();
            }
            let atk = command(&format!("attack {nid} 1"), &mut acct_a, 1, &world);
            for _ in 0..6 {
                let now = world.frames.fetch_add(1, Ordering::Relaxed) + 1;
                tick_pending_casts(&world, now);
                tick_pending_melee(&world, now);
                tick_projectiles(&world, now);
                tick_missiles(&world, now);
            }
            let hp_after = world.npcs.lock().unwrap().iter().find(|n| n.id == nid).unwrap().hp;
            if atk.contains("ok attack") && hp_after < hp_before {
                hit = true;
                break;
            }
        }
        if hit {
            dummies_hit += 1;
        }
    }
    report.record(
        "3. 4 trap CSP_SwitchTrap & đánh 3 loại cọc tập (3000/10000/30000 HP)",
        "Cả 4 trap bật/tắt chiến đấu đúng; đánh mất máu đủ 3 loại cọc",
        format!("all_4_traps_ok={all_4_traps_ok}, dummies_hit={dummies_hit}/3"),
        all_4_traps_ok && dummies_hit == 3,
        "",
    );

    // --- Bước 4: Cổng TeamEnterHole (chặn solo) & tổ đội 2 người vào sơn động 249 (Mission 10) ---
    let solo_deny = step_on_trap(&world, "ttd_a", 1, 242, ENTER_CAVE_TRAP_1);
    let solo_blocked = solo_deny.contains("tổ đội") && world.accounts.lock().unwrap().get("ttd_a").unwrap().role.as_ref().unwrap().world == 242;
    let _ = command("choose 0", &mut acct_a, 1, &world); // đóng hộp thoại Say để hết khóa di chuyển

    form_party(&world, "ttd_a", "ttd_b");
    // Thành viên (không phải đội trưởng) không thể dẫn đội vào động.
    let member_deny = step_on_trap(&world, "ttd_b", 2, 242, ENTER_CAVE_TRAP_1);
    let member_blocked = member_deny.contains("tổ trưởng") && world.accounts.lock().unwrap().get("ttd_b").unwrap().role.as_ref().unwrap().world == 242;
    let mut acct_b_tmp = Some("ttd_b".to_string());
    let _ = command("choose 0", &mut acct_b_tmp, 2, &world);

    // Đội trưởng dẫn cả đội vào sơn động qua trap 1.
    let enter_cave_out = step_on_trap(&world, "ttd_a", 1, 242, ENTER_CAVE_TRAP_1);
    let (cave_ok, camper_npc_id) = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        let mgr = world.missions.lock().unwrap();
        let mv1 = mgr.get_world_value(249, 1);
        let mv2 = mgr.get_world_value(249, 2);
        let ms_count = mgr.get(249, 10).map(|m| m.members_in_group(0).len()).unwrap_or(0);
        let has_timer20 = mgr
            .get(249, 10)
            .is_some_and(|m| m.timers.iter().flatten().any(|t| t.timer_id == 20));
        let npcs = world.npcs.lock().unwrap();
        let camper = npcs.iter().find(|n| n.world == 249 && n.template == 68 && n.script.contains("camperman.lua"));
        let camper_id = camper.map(|n| n.id).unwrap_or(0);
        let ok = solo_blocked
            && member_blocked
            && a.world == 249
            && b.world == 249
            && a.stats.fight_state == 1
            && b.stats.fight_state == 1
            && a.stats.pk_mode == 1
            && b.stats.pk_mode == 1
            && !a.stats.forbid_change_pk
            && !b.stats.forbid_change_pk
            && !a.stats.death_punish
            && !b.stats.death_punish
            && a.stats.death_script.contains("playerdeath.lua")
            && b.stats.death_script.contains("playerdeath.lua")
            && a.stats.death_rev_pos.as_ref().and_then(|d| d.mps) == Some((1582 * 32, 3303 * 32))
            && b.stats.death_rev_pos.as_ref().and_then(|d| d.mps) == Some((1582 * 32, 3303 * 32))
            && mv1 == 1
            && mv2 == camper_id as i32
            && camper_id > 0
            && ms_count == 2
            && has_timer20;
        (ok, camper_id)
    };
    report.record(
        "4. TeamEnterHole chặn solo/thành viên; tổ đội mở Mission 10 tại động 249",
        "Đủ 2 người vào 249, MissionV(1)=1, Timer 20 chạy, NPC 68 camperman.lua khớp MissionV(2)",
        format!("solo_blocked={solo_blocked}, member_blocked={member_blocked}, cave_ok={cave_ok}, npc68={camper_npc_id}"),
        cave_ok,
        enter_cave_out,
    );

    // --- Bước 5: Đổi phe qua camperman.lua, PK tự do, chết chạy playerdeath.lua, không phạt, hồi sinh điểm tạm ---
    // Đặt cả 2 cạnh NPC 68 (1582*32, 3303*32) để đối thoại camperman.lua.
    {
        let mut accounts = world.accounts.lock().unwrap();
        for acct in ["ttd_a", "ttd_b"] {
            let r = accounts.get_mut(acct).unwrap().role.as_mut().unwrap();
            r.x = 1582 * 32;
            r.y = 3303 * 32;
        }
    }
    let mut acct_b = Some("ttd_b".to_string());
    let talk_a = command(&format!("talk {camper_npc_id}"), &mut acct_a, 1, &world);
    let _ = command("choose 0", &mut acct_a, 1, &world); // Phe chính nghĩa -> cur_camp = 1
    let _ = command(&format!("talk {camper_npc_id}"), &mut acct_b, 2, &world);
    let _ = command("choose 2", &mut acct_b, 2, &world); // Phe sát thủ -> cur_camp = 4
    let camp4_ok = world.accounts.lock().unwrap().get("ttd_b").unwrap().role.as_ref().unwrap().stats.cur_camp == 4;
    let _ = command(&format!("talk {camper_npc_id}"), &mut acct_b, 2, &world);
    let _ = command("choose 1", &mut acct_b, 2, &world); // Phe tà ác -> cur_camp = 2
    let camps_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        talk_a.contains("Phe chính nghĩa") && camp4_ok && a.stats.cur_camp == 1 && b.stats.cur_camp == 2
    };

    // Hạ HP của ttd_b về 1 để 1 đòn PK hạ gục, dịch ra xa điểm tạm để xác nhận revive đưa về đúng (1582*32, 3303*32).
    let (exp_before, cash_before, pk_a_before, b_hash) = {
        let mut accounts = world.accounts.lock().unwrap();
        let b = accounts.get_mut("ttd_b").unwrap().role.as_mut().unwrap();
        b.x = 1600 * 32;
        b.y = 3300 * 32;
        b.stats.life = 1;
        let a = accounts.get_mut("ttd_a").unwrap().role.as_mut().unwrap();
        a.x = 1599 * 32;
        a.y = 3300 * 32;
        a.action_ready_frame = 0;
        a.skill_next_cast_frame.clear();
        let eb = accounts.get("ttd_b").unwrap().role.as_ref().unwrap().stats.exp;
        let cb = accounts.get("ttd_b").unwrap().role.as_ref().unwrap().stats.cash;
        let pka = accounts.get("ttd_a").unwrap().role.as_ref().unwrap().stats.pk_value;
        (eb, cb, pka, crate::team::fnv1a("ttd_b"))
    };
    // Dọn queue cũ của ttd_b trước khi PK.
    while rx_b.try_recv().is_ok() {}
    let mut pk_out = String::new();
    for _ in 0..8 {
        {
            let mut accounts = world.accounts.lock().unwrap();
            let a = accounts.get_mut("ttd_a").unwrap().role.as_mut().unwrap();
            a.action_ready_frame = 0;
            a.skill_next_cast_frame.clear();
        }
        pk_out = command(&format!("attack {b_hash} 1"), &mut acct_a, 1, &world);
        for _ in 0..6 {
            let now = world.frames.fetch_add(1, Ordering::Relaxed) + 1;
            tick_pending_casts(&world, now);
            tick_pending_melee(&world, now);
            tick_projectiles(&world, now);
            tick_missiles(&world, now);
        }
        if world.accounts.lock().unwrap().get("ttd_b").unwrap().role.as_ref().unwrap().stats.is_dead() {
            break;
        }
    }
    let mut b_pushed = String::new();
    while let Ok(msg) = rx_b.try_recv() {
        b_pushed.push_str(&msg);
    }
    let death_no_punish_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        b.stats.is_dead()
            && b.stats.exp == exp_before
            && b.stats.cash == cash_before
            && b.stats.equipped[2].is_some()
            && a.stats.pk_value == pk_a_before
            && b_pushed.contains("Bạn bị thương rồi")
    };
    let rev_out = command("revive", &mut acct_b, 2, &world);
    let revive_temp_ok = {
        let accounts = world.accounts.lock().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        rev_out.contains("ok revive 249 50624 105696")
            && (b.world, b.x, b.y) == (249, 1582 * 32, 3303 * 32)
            && b.stats.fight_state == 0
            && !b.stats.is_dead()
    };
    report.record(
        "5. Đổi phe camperman.lua, PK chết chạy playerdeath.lua, không phạt, hồi sinh điểm tạm",
        "Đổi phe 1/2/4 OK; PK chết 0 mất EXP/bạc/đồ/PK; revive về (249, 50624, 105696) fight=0",
        format!("camps_ok={camps_ok}, no_punish={death_no_punish_ok}, revive_ok={revive_temp_ok}"),
        camps_ok && death_no_punish_ok && revive_temp_ok,
        format!("{pk_out} | {b_pushed} | {rev_out}"),
    );

    // --- Bước 6: Rời động bằng trap LeaveGame -> giải phóng Mission 10 (xóa NPC 68, MissionV(1)=0) ---
    let trap_exit_out = step_on_trap(&world, "ttd_b", 2, 249, EXIT_CAVE_TRAP_1);
    let exit_trap_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        let mgr = world.missions.lock().unwrap();
        let npcs = world.npcs.lock().unwrap();
        let npc68_left = npcs.iter().any(|n| n.world == 249 && n.template == 68);
        a.world == 242
            && b.world == 242
            && a.stats.cur_camp == a.stats.camp
            && b.stats.cur_camp == b.stats.camp
            && a.stats.pk_mode == 0
            && b.stats.pk_mode == 0
            && a.stats.forbid_change_pk
            && b.stats.forbid_change_pk
            && a.stats.death_script.is_empty()
            && b.stats.death_script.is_empty()
            && a.stats.rev_pos == (242, 1)
            && b.stats.rev_pos == (242, 1)
            && mgr.get(249, 10).is_none()
            && mgr.get_world_value(249, 1) == 0
            && !npc68_left
    };
    report.record(
        "6. Rời động bằng trap (LeaveGame) & đóng Mission 10 khi <= 1 người",
        "Cả 2 về đảo 242, khôi phục camp/PK/death_script/rev_pos, xóa NPC 68, MissionV(1)=0",
        format!("exit_trap_ok={exit_trap_ok}"),
        exit_trap_ok,
        trap_exit_out,
    );

    // --- Bước 7: Vào lại động 249 (chứng minh tái sử dụng được) và hết giờ Timer 20 (5 phút = 5400 frame) ---
    form_party(&world, "ttd_a", "ttd_b");
    let _ = step_on_trap(&world, "ttd_a", 1, 242, ENTER_CAVE_TRAP_1);
    let reentered_249 = {
        let accounts = world.accounts.lock().unwrap();
        accounts.get("ttd_a").unwrap().role.as_ref().unwrap().world == 249
            && accounts.get("ttd_b").unwrap().role.as_ref().unwrap().world == 249
            && world.missions.lock().unwrap().get_world_value(249, 1) == 1
    };
    // Tua Timer 20 về 1 frame rồi gọi tick_player_timers_and_missions (tránh lặp 5400 lần tốn thời gian không cần thiết).
    {
        let mut mgr = world.missions.lock().unwrap();
        let m = mgr.get_mut(249, 10).expect("Mission 10 active");
        let t20 = m.timers.iter_mut().flatten().find(|t| t.timer_id == 20).expect("Timer 20");
        assert_eq!(t20.interval_frames, 18 * 60 * 5);
        t20.rest_frames = 1;
    }
    let now_timer = world.frames.fetch_add(1, Ordering::Relaxed) + 1;
    tick_player_timers_and_missions(&world, now_timer);
    let timer_end_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        let mgr = world.missions.lock().unwrap();
        let npc68_left = world.npcs.lock().unwrap().iter().any(|n| n.world == 249 && n.template == 68);
        reentered_249
            && a.world == 242
            && b.world == 242
            && a.stats.pk_mode == 0
            && b.stats.pk_mode == 0
            && a.stats.forbid_change_pk
            && b.stats.forbid_change_pk
            && a.stats.death_script.is_empty()
            && b.stats.death_script.is_empty()
            && mgr.get(249, 10).is_none()
            && mgr.get_world_value(249, 1) == 0
            && !npc68_left
    };
    report.record(
        "7. Hết giờ Timer 20 (CSP_PKTIME=5400 frame -> timer.lua -> EndMission)",
        "Tái sử dụng động 249 OK; hết giờ đẩy cả 2 về 242, xóa NPC 68, MissionV(1)=0",
        format!("reentered_249={reentered_249}, timer_end_ok={timer_end_ok}"),
        timer_end_ok,
        "",
    );

    // --- Bước 8: Thoát game giữa chừng trong sơn động -> OnLeave đóng Mission 10; relog về đảo 242 & tổng điểm bất biến ---
    form_party(&world, "ttd_a", "ttd_b");
    let _ = step_on_trap(&world, "ttd_a", 1, 242, ENTER_CAVE_TRAP_1);
    let saved_a_before_disc_check = world.accounts.lock().unwrap().get("ttd_a").unwrap().role.as_ref().unwrap().world == 249;
    // Lưu lại RoleData sau khi OnLeave chạy trong disconnect_session bằng cách chụp ngay lúc OnLeave hoàn tất hoặc đọc trực tiếp:
    // Vì disconnect_session take() role khi RAM-only, ta kiểm chứng trực tiếp OnLeave + to_role_data + reload!
    let saved_a_json = {
        // Ngắt kết nối giống hệt disconnect_session nhưng giữ lại bản RoleData trước khi drop khỏi RAM-only accounts.
        crate::team::leave_party(&world, "ttd_a");
        let left_missions = world.missions.lock().unwrap().remove_player_everywhere("ttd_a");
        let now = world.frames.load(Ordering::Relaxed);
        let pid = crate::team::fnv1a("ttd_a");
        for (wid, script) in left_missions {
            super::super::commands::run_mission_player_hook(&world, wid, &script, "OnLeave", "ttd_a", pid, &[pid as i64], now, 0);
        }
        let mut accounts = world.accounts.lock().unwrap();
        let acc = accounts.get_mut("ttd_a").unwrap();
        acc.active_session = None;
        let role_a = acc.role.take().unwrap();
        assert!(role_a.stats.logout_rv, "OnLeave phải đặt SetLogoutRV(1)");
        assert_eq!(role_a.stats.pk_mode, 0, "OnLeave phải tắt PK");
        assert!(role_a.stats.forbid_change_pk, "OnLeave phải đặt ForbidChangePK(1)");
        assert!(role_a.stats.death_script.is_empty(), "OnLeave phải xóa death_script");
        serde_json::to_string(&role_a.to_role_data("ttd_a")).unwrap()
    };
    let disc_mission_closed_ok = {
        let accounts = world.accounts.lock().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        let mgr = world.missions.lock().unwrap();
        let npc68_left = world.npcs.lock().unwrap().iter().any(|n| n.world == 249 && n.template == 68);
        saved_a_before_disc_check
            && b.world == 242
            && b.stats.pk_mode == 0
            && b.stats.death_script.is_empty()
            && mgr.get(249, 10).is_none()
            && mgr.get_world_value(249, 1) == 0
            && !npc68_left
    };
    // Đăng nhập lại ttd_a từ JSON đã lưu -> logout_rv đưa về đảo (242, 51680, 102400) phi chiến đấu.
    let reloaded_a: jx_role::RoleData = serde_json::from_str(&saved_a_json).unwrap();
    let rev_spawn_a = world.resolve_revive_pos(reloaded_a.rev_pos.0, reloaded_a.rev_pos.1, reloaded_a.world);
    let mut restored_a = Role::from_role_data(
        &reloaded_a,
        &world.player_tables,
        &world.item_catalog,
        &world.obstacles,
        rev_spawn_a,
    );
    world.map_rules.apply(restored_a.world, &mut restored_a.stats);
    let relog_a_ok = (restored_a.world, restored_a.x, restored_a.y) == (242, 51680, 102400)
        && restored_a.stats.fight_state == 0
        && restored_a.stats.disabled_use_town_p
        && restored_a.stats.cur_camp == restored_a.stats.camp
        && refundable_skill_total(&restored_a.stats, &world.player_tables) == init_skill_total_a
        && total_attr_points(&restored_a.stats) == init_attr_total_a;
    {
        let mut accounts = world.accounts.lock().unwrap();
        let acc = accounts.get_mut("ttd_a").unwrap();
        acc.role = Some(restored_a);
        acc.active_session = Some(1);
    }
    report.record(
        "8. Thoát game giữa chừng trong động 249 -> OnLeave đóng Mission 10 & relog bất biến",
        "Động 249 giải phóng + đẩy b về 242; a relog về (242,51680,102400), tổng điểm bất biến",
        format!("disc_closed={disc_mission_closed_ok}, relog_a_ok={relog_a_ok}"),
        disc_mission_closed_ok && relog_a_ok,
        "",
    );

    // --- Bước 9: Rời Tẩy Tủy đảo về thành Phượng Tường (1) & kiểm tra tổng điểm bất biến ---
    let leave_a = run_script_on_account(&world, "ttd_a", NPC_THICH_MINH, "LeaveHere_yes");
    let leave_b = run_script_on_account(&world, "ttd_b", NPC_THICH_MINH, "LeaveHere_yes");
    let final_ok = {
        let accounts = world.accounts.lock().unwrap();
        let a = accounts.get("ttd_a").unwrap().role.as_ref().unwrap();
        let b = accounts.get("ttd_b").unwrap().role.as_ref().unwrap();
        a.world == 1
            && b.world == 1
            && a.stats.tasks.get(&144).copied() == Some(1)
            && b.stats.tasks.get(&144).copied() == Some(1)
            && !a.stats.disabled_use_town_p
            && !a.stats.disabled_use_heart
            && !a.stats.disabled_stall
            && a.stats.death_punish
            && refundable_skill_total(&a.stats, &world.player_tables) == init_skill_total_a
            && total_attr_points(&a.stats) == init_attr_total_a
            && refundable_skill_total(&b.stats, &world.player_tables) == init_skill_total_b
            && total_attr_points(&b.stats) == init_attr_total_b
    };
    let _ = &mut rx_a;
    report.record(
        "9. Rời đảo về Phượng Tường (1) & xác nhận tổng điểm kỹ năng/tiềm năng bất biến",
        "Cả 2 về thành 1, task 144=1, mở lại phù/sạp/SetPunish(1), tổng điểm = ban đầu",
        format!("final_ok={final_ok}, sk_a={init_skill_total_a}, attr_a={init_attr_total_a}"),
        final_ok,
        format!("{leave_a} | {leave_b}"),
    );

    report.assert_all_passed();
}
