use super::*;
use crate::module::WorldData;

fn load_tw40_world(ids: &[i32]) -> Option<ScenarioWorld> {
    let mut sc = ScenarioWorld::from_server_data(59)?;
    let w = &mut sc.world;
    w.obstacles.ready.clear();
    let root = w.root.get_mut().unwrap();
    let slots = crate::world::load_worlds(root);
    let maps: Vec<_> = ids
        .iter()
        .map(|id| {
            let slot = slots.iter().find(|s| s.id == *id).expect("world slot");
            crate::region::load_map(root, slot).expect("load map")
        })
        .collect();
    let templates = jx_legacy_loader::load_npc_templates(root);
    let npcs = crate::combat::build_npcs(root, &maps, &templates);
    let trap_scripts = index_trap_scripts(root);
    let (revive_positions, default_revive) = load_revive_positions(root);
    let map_names = crate::map_names::MapNames::of_jx(root, &maps);

    let map_objs = build_map_objs(root, &maps);
    let pack = jx_data::Pack::open(jx_data::original_pack_dir()).expect("packs/jx");
    let modules = crate::module::Modules::of_pack(&pack.modules).expect("modules of packs/jx");
    modules.load(&WorldData {
        root,
        maps: &maps,
        npcs: &npcs,
        trap_scripts: &trap_scripts,
        map_names: &map_names,
    });
    w.modules = modules;

    w.map_objs = map_objs;
    w.trap_scripts = trap_scripts;
    w.revive_positions = revive_positions;
    w.default_revive = default_revive;
    w.map_names = map_names;
    *w.npcs.get_mut().unwrap() = npcs;
    for m in &maps {
        w.traps.ready.extend(m.traps.iter().map(|(&(gx, gy), &tid)| ((m.id, gx, gy), tid)));
        w.obstacles
            .ready
            .extend(m.obstacles.iter().map(|(&(rx, ry), g)| ((m.id, rx, ry), g.clone())));
        w.real_regions.insert(m.id, m.real_regions.clone());
        w.loaded_worlds.insert(m.id, (m.spawn_x, m.spawn_y));
        if m.indoor {
            w.indoor_worlds.insert(m.id);
        }
    }
    Some(sc)
}

fn find_npc(sc: &ScenarioWorld, world_id: i32, script_suffix: &str) -> (u32, i32, i32) {
    let npcs = sc.world.npcs.lock().expect("npcs");
    let npc = npcs
        .iter()
        .find(|n| n.world == world_id && n.script.to_ascii_lowercase().ends_with(&script_suffix.to_ascii_lowercase()))
        .unwrap_or_else(|| panic!("missing npc {script_suffix} on world {world_id}"));
    (npc.id, npc.x, npc.y)
}

fn teleport_to(sc: &ScenarioWorld, acct: &str, world_id: i32, x: i32, y: i32) {
    sc.with_role_mut(acct, |r| {
        r.world = world_id;
        r.x = x;
        r.y = y;
        r.dialog = None;
    });
}

fn task_val(sc: &ScenarioWorld, acct: &str, id: i32) -> i32 {
    let accounts = sc.world.accounts.lock().expect("accounts");
    accounts[acct].role.as_ref().unwrap().stats.tasks.get(&id).copied().unwrap_or(0)
}

fn quest_item_cnt(sc: &ScenarioWorld, acct: &str, detail: u16) -> i32 {
    let accounts = sc.world.accounts.lock().expect("accounts");
    accounts[acct].role.as_ref().unwrap().stats.quest_item_count(detail)
}

fn lv40_tracker_line(sc: &ScenarioWorld, acct: &str) -> String {
    let out = sc.exec(acct, "quests");
    out.lines()
        .find(|l| l.contains("Nhiệm vụ Thiên Vương Bang cấp 40"))
        .unwrap_or("")
        .to_string()
}

fn talk_and_advance(sc: &ScenarioWorld, acct: &str, world_id: i32, script_suffix: &str, choices: &[usize]) -> String {
    let (id, x, y) = find_npc(sc, world_id, script_suffix);
    teleport_to(sc, acct, world_id, x, y);
    let mut last = sc.exec(acct, &format!("talk {id}"));
    for &idx in choices {
        last = sc.exec(acct, &format!("choose {idx}"));
    }
    last
}

fn talk_until_closed(sc: &ScenarioWorld, acct: &str, world_id: i32, script_suffix: &str) -> String {
    let (id, x, y) = find_npc(sc, world_id, script_suffix);
    teleport_to(sc, acct, world_id, x, y);
    let mut out = sc.exec(acct, &format!("talk {id}"));
    for _ in 0..10 {
        if out.contains("dlg_close") {
            break;
        }
        if !out.contains("dlg_opt ") {
            break;
        }
        out = sc.exec(acct, "choose 0");
    }
    out
}

fn kill_one_twenemy04(sc: &ScenarioWorld, acct: &str) -> String {
    let (id, x, y) = {
        let mut npcs = sc.world.npcs.lock().expect("npcs");
        let n = npcs
            .iter_mut()
            .find(|n| n.world == 73 && n.script.to_ascii_lowercase().ends_with("twenemy04.lua"))
            .expect("twenemy04 on map 73");
        // Ensure alive and easy to kill in 1 hit for deterministic test speed
        n.state = crate::combat::NpcState::Stand;
        n.hp = 10;
        n.hp_max = n.hp_max.max(10);
        (n.id, n.x, n.y)
    };
    teleport_to(sc, acct, 73, x + 32, y);
    sc.with_role_mut(acct, |r| {
        r.stats.fight_state = 1;
        r.stats.life = r.stats.life_max;
        r.stats.mana = r.stats.mana_max;
        r.last_combat_tick = 0;
    });
    let mut last = String::new();
    for _ in 0..20 {
        sc.tick(20);
        last = sc.exec(acct, &format!("attack {id} 53"));
        if last.contains("hit ") && last.contains(" 0 ") {
            break;
        }
        let alive = sc
            .world
            .npcs
            .lock()
            .expect("npcs")
            .iter()
            .find(|n| n.id == id)
            .is_some_and(|n| !n.state.is_dead());
        if !alive {
            break;
        }
    }
    last
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tianwang_lv40_full_ingame_flow() {
    let Some(mut sc) = load_tw40_world(&[53, 59, 61, 70, 73]) else {
        return;
    };
    let acct = "tw40_tester";
    sc.spawn_player(PlayerCfg {
        acct,
        name: "TVB40Test",
        faction: "tianwang",
        series: 0,
        camp: 3,
        level: 40,
        fight_state: 1,
        skills: vec![(53, 1)],
        ..PlayerCfg::new(acct, "TVB40Test")
    });
    sc.with_role_mut(acct, |r| {
        r.stats.cur_camp = 3;
        r.stats.cash = 1000;
        r.stats.tasks.insert(3, 40 * 256);
    });

    let mut report = ScenarioReport::new("Thiên Vương Bang cấp 40 — test in-game end-to-end");

    // 1. Accept quest from Lộ Vân Viễn (twnpc05.lua, map 61)
    talk_and_advance(&sc, acct, 61, "twnpc05.lua", &[0, 0, 0, 0]);
    let q1 = lv40_tracker_line(&sc, acct);
    let ok1 = task_val(&sc, acct, 3) == 40 * 256 + 20
        && task_val(&sc, acct, 14) == 0
        && q1.contains("Ngô Thần Y")
        && !q1.contains("Phục Lưu");
    report.record(
        "1. Nhận NV tại Lộ Vân Viễn (map 61)",
        "Task3=40*256+20, Task14=0, hướng dẫn Ngô Thần Y",
        format!("Task3={}, Task14={}, line={q1}", task_val(&sc, acct, 3), task_val(&sc, acct, 14)),
        ok1,
        "",
    );

    // 2. Negative check: kill twenemy04 BEFORE talking to Ngô Thần Y -> must NOT drop item 93
    let mut dropped_early = false;
    for _ in 0..8 {
        let _ = kill_one_twenemy04(&sc, acct);
        if quest_item_cnt(&sc, acct, 93) > 0 {
            dropped_early = true;
            break;
        }
    }
    report.record(
        "2. Đánh thằn lằn trước khi gặp Ngô Thần Y (8 lần)",
        "Không rơi vảy (item 93 = 0)",
        format!("item93={}, dropped_early={dropped_early}", quest_item_cnt(&sc, acct, 93)),
        !dropped_early && quest_item_cnt(&sc, acct, 93) == 0,
        "",
    );

    // 3. Talk to Ngô Thần Y (ba_lang_huyen_duoc_diem_lao_ban_doi_thoai.lua, map 53)
    talk_until_closed(&sc, acct, 53, "ba_lang_huyen_duoc_diem_lao_ban_doi_thoai.lua");
    let q3 = lv40_tracker_line(&sc, acct);
    let ok3 = task_val(&sc, acct, 3) == 40 * 256 + 50 && q3.contains("Phục Lưu Động");
    report.record(
        "3. Gặp Ngô Thần Y (map 53)",
        "Task3=40*256+50, hướng dẫn Phục Lưu Động",
        format!("Task3={}, line={q3}", task_val(&sc, acct, 3)),
        ok3,
        "",
    );

    // 4. Kill twenemy04 AFTER talking to Ngô Thần Y -> drops item 93 (50% chance)
    let mut kills_needed = 0;
    let mut got_inv_line = false;
    for attempt in 1..=30 {
        let res = kill_one_twenemy04(&sc, acct);
        kills_needed = attempt;
        if quest_item_cnt(&sc, acct, 93) >= 1 {
            got_inv_line = res.contains("inv_end");
            break;
        }
    }
    let q4 = lv40_tracker_line(&sc, acct);
    let ok4 = quest_item_cnt(&sc, acct, 93) == 1 && got_inv_line && q4.contains("Điếu Ngư Ông");
    report.record(
        "4. Đánh thằn lằn lửa sau khi gặp Ngô Thần Y (map 73)",
        "Rơi item 93 vào túi, gửi inv, hướng dẫn Điếu Ngư Ông",
        format!("kills={kills_needed}, item93={}, inv_sent={got_inv_line}, line={q4}", quest_item_cnt(&sc, acct, 93)),
        ok4,
        "",
    );

    // 5. Điếu Ngư Ông (twnpc08.lua, map 59) -> Task14 = 1
    talk_until_closed(&sc, acct, 59, "twnpc08.lua");
    let q5 = lv40_tracker_line(&sc, acct);
    report.record(
        "5. Gặp Điếu Ngư Ông lần 1 (map 59)",
        "Task14=1, hướng dẫn Thủy Sinh",
        format!("Task14={}, line={q5}", task_val(&sc, acct, 14)),
        task_val(&sc, acct, 14) == 1 && q5.contains("Thủy Sinh"),
        "",
    );

    // 6. Thủy Sinh (twnpc07.lua, map 59) -> Task14 = 3
    talk_until_closed(&sc, acct, 59, "twnpc07.lua");
    let q6 = lv40_tracker_line(&sc, acct);
    report.record(
        "6. Gặp Thủy Sinh lần 1 (map 59)",
        "Task14=3, hướng dẫn Hà Tẩu",
        format!("Task14={}, line={q6}", task_val(&sc, acct, 14)),
        task_val(&sc, acct, 14) == 3 && q6.contains("Hà Tẩu"),
        "",
    );

    // 7. Hà Tẩu (twnpc06.lua, map 59) -> Task14 = 5
    talk_until_closed(&sc, acct, 59, "twnpc06.lua");
    let q7 = lv40_tracker_line(&sc, acct);
    report.record(
        "7. Gặp Hà Tẩu lần 1 (map 59)",
        "Task14=5, hướng dẫn Tiệm Tạp Hóa Ba Lăng Huyện",
        format!("Task14={}, line={q7}", task_val(&sc, acct, 14)),
        task_val(&sc, acct, 14) == 5 && q7.contains("Tiệm Tạp Hóa Ba Lăng Huyện"),
        "",
    );

    // 8. Mua hạt sen tại Tiệm Tạp Hóa Ba Lăng Huyện (DailogClass -> lotus -> yes1)
    let (gid, gx, gy) = find_npc(&sc, 53, "ba_lang_huyen_tap_hoa_diem_lao_ban_doi_thoai.lua");
    teleport_to(&sc, acct, 53, gx, gy);
    let shop_dlg = sc.exec(acct, &format!("talk {gid}"));
    let lotus_idx = shop_dlg
        .lines()
        .find_map(|l| {
            let rest = l.strip_prefix("dlg_opt ")?;
            let (idx_s, label) = rest.split_once(' ')?;
            if label.contains("hạt sen") {
                idx_s.parse::<usize>().ok()
            } else {
                None
            }
        });
    let mut buy_out = String::new();
    if let Some(idx) = lotus_idx {
        let _ = sc.exec(acct, &format!("choose {idx}"));
        buy_out = sc.exec(acct, "choose 0");
    }
    let cash_after = {
        let accounts = sc.world.accounts.lock().expect("accounts");
        accounts[acct].role.as_ref().unwrap().stats.cash
    };
    let q8 = lv40_tracker_line(&sc, acct);
    report.record(
        "8. Mua hạt sen tại Tạp Hóa Ba Lăng (map 53)",
        "Thấy option hạt sen, trừ 500 lượng, nhận item 148, hướng dẫn Hà Tẩu",
        format!(
            "lotus_idx={lotus_idx:?}, cash={cash_after}, item148={}, line={q8}",
            quest_item_cnt(&sc, acct, 148)
        ),
        lotus_idx.is_some()
            && cash_after == 500
            && quest_item_cnt(&sc, acct, 148) == 1
            && q8.contains("Hà Tẩu"),
        buy_out.trim(),
    );

    // 9. Giao 148 cho Hà Tẩu -> nhận 149, Task14 = 7
    talk_until_closed(&sc, acct, 59, "twnpc06.lua");
    let q9 = lv40_tracker_line(&sc, acct);
    report.record(
        "9. Giao hạt sen cho Hà Tẩu (map 59)",
        "Mất 148, nhận 149, Task14=7, hướng dẫn Thủy Sinh",
        format!(
            "item148={}, item149={}, Task14={}, line={q9}",
            quest_item_cnt(&sc, acct, 148),
            quest_item_cnt(&sc, acct, 149),
            task_val(&sc, acct, 14)
        ),
        quest_item_cnt(&sc, acct, 148) == 0
            && quest_item_cnt(&sc, acct, 149) == 1
            && task_val(&sc, acct, 14) == 7
            && q9.contains("Thủy Sinh"),
        "",
    );

    // 10. Giao 149 cho Thủy Sinh -> nhận 150, Task14 = 9
    talk_until_closed(&sc, acct, 59, "twnpc07.lua");
    let q10 = lv40_tracker_line(&sc, acct);
    report.record(
        "10. Giao trứng cho Thủy Sinh (map 59)",
        "Mất 149, nhận 150, Task14=9, hướng dẫn Điếu Ngư Ông",
        format!(
            "item149={}, item150={}, Task14={}, line={q10}",
            quest_item_cnt(&sc, acct, 149),
            quest_item_cnt(&sc, acct, 150),
            task_val(&sc, acct, 14)
        ),
        quest_item_cnt(&sc, acct, 149) == 0
            && quest_item_cnt(&sc, acct, 150) == 1
            && task_val(&sc, acct, 14) == 9
            && q10.contains("Điếu Ngư Ông"),
        "",
    );

    // 11. Giao 150 cho Điếu Ngư Ông -> nhận 94, Task14 = 10
    talk_until_closed(&sc, acct, 59, "twnpc08.lua");
    let q11 = lv40_tracker_line(&sc, acct);
    report.record(
        "11. Giao giun đất cho Điếu Ngư Ông (map 59)",
        "Mất 150, nhận 94, Task14=10, hướng dẫn quay về Lộ Vân Viễn",
        format!(
            "item150={}, item94={}, Task14={}, line={q11}",
            quest_item_cnt(&sc, acct, 150),
            quest_item_cnt(&sc, acct, 94),
            task_val(&sc, acct, 14)
        ),
        quest_item_cnt(&sc, acct, 150) == 0
            && quest_item_cnt(&sc, acct, 94) == 1
            && task_val(&sc, acct, 14) == 10
            && q11.contains("Quay về gặp Lộ Vân Viễn"),
        "",
    );

    // 12. Trả NV tại Lộ Vân Viễn (map 61)
    talk_until_closed(&sc, acct, 61, "twnpc05.lua");
    let (rank, has_skill40) = {
        let accounts = sc.world.accounts.lock().expect("accounts");
        let s = &accounts[acct].role.as_ref().unwrap().stats;
        (s.rank, s.have_magic(40) >= 0)
    };
    report.record(
        "12. Trả NV tại Lộ Vân Viễn (map 61)",
        "Mất 93+94, Task3=50*256, Rank=47, học skill 40",
        format!(
            "item93={}, item94={}, Task3={}, Rank={rank}, skill40={has_skill40}",
            quest_item_cnt(&sc, acct, 93),
            quest_item_cnt(&sc, acct, 94),
            task_val(&sc, acct, 3)
        ),
        quest_item_cnt(&sc, acct, 93) == 0
            && quest_item_cnt(&sc, acct, 94) == 0
            && task_val(&sc, acct, 3) == 50 * 256
            && rank == 47
            && has_skill40,
        "",
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

fn give_shenxingfu(sc: &ScenarioWorld, acct: &str) {
    sc.with_role_mut(acct, |r| {
        let uid = sc.world.next_uid.fetch_add(1, Ordering::Relaxed);
        let item = sc
            .world
            .item_catalog
            .make_lua_item(crate::item::ITEM_GENRE_MAGIC, 1, 1266, 1, 0, uid)
            .expect("make shenxingfu");
        r.stats.add_to_bag(item).expect("add shenxingfu");
    });
}

fn clear_tp_cooldown(sc: &ScenarioWorld, acct: &str) {
    sc.world
        .quest_tp_last_tick
        .lock()
        .expect("quest_tp_last_tick")
        .remove(acct);
}

fn role_pos(sc: &ScenarioWorld, acct: &str) -> (i32, i32, i32) {
    let accounts = sc.world.accounts.lock().expect("accounts");
    let r = accounts[acct].role.as_ref().unwrap();
    (r.world, r.x, r.y)
}

fn find_obj(sc: &ScenarioWorld, world_id: i32, script_suffix: &str) -> (u32, i32, i32) {
    let o = sc
        .world
        .objs_of(world_id)
        .find(|o| o.script.to_ascii_lowercase().ends_with(&script_suffix.to_ascii_lowercase()))
        .unwrap_or_else(|| panic!("missing obj {script_suffix} on world {world_id}"));
    (o.id, o.x, o.y)
}

fn kill_one_npc_by_script(sc: &ScenarioWorld, acct: &str, world_id: i32, script_suffix: &str) -> String {
    let (id, x, y) = {
        let mut npcs = sc.world.npcs.lock().expect("npcs");
        let n = npcs
            .iter_mut()
            .find(|n| {
                n.world == world_id
                    && n.script.to_ascii_lowercase().ends_with(&script_suffix.to_ascii_lowercase())
            })
            .unwrap_or_else(|| panic!("missing monster {script_suffix} on world {world_id}"));
        n.state = crate::combat::NpcState::Stand;
        n.hp = 10;
        n.hp_max = n.hp_max.max(10);
        (n.id, n.x, n.y)
    };
    teleport_to(sc, acct, world_id, x + 32, y);
    sc.with_role_mut(acct, |r| {
        r.stats.fight_state = 1;
        r.stats.life = r.stats.life_max;
        r.stats.mana = r.stats.mana_max;
        r.last_combat_tick = 0;
    });
    let mut last = String::new();
    for _ in 0..20 {
        sc.tick(20);
        last = sc.exec(acct, &format!("attack {id} 53"));
        if last.contains("hit ") && last.contains(" 0 ") {
            break;
        }
        let alive = sc
            .world
            .npcs
            .lock()
            .expect("npcs")
            .iter()
            .find(|n| n.id == id)
            .is_some_and(|n| !n.state.is_dead());
        if !alive {
            break;
        }
    }
    last
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tianwang_lv50_and_lv60_ingame_flow() {
    let Some(mut sc) = load_tw40_world(&[53, 59, 62, 66, 67, 68, 69]) else {
        return;
    };
    let acct = "tw5060_tester";
    sc.spawn_player(PlayerCfg {
        acct,
        name: "TVB5060Test",
        faction: "tianwang",
        series: 0,
        camp: 3,
        level: 60,
        fight_state: 1,
        skills: vec![(53, 1)],
        ..PlayerCfg::new(acct, "TVB5060Test")
    });
    sc.with_role_mut(acct, |r| {
        r.stats.cur_camp = 3;
        r.stats.tasks.insert(3, 50 * 256);
    });
    give_shenxingfu(&sc, acct);

    let mut report = ScenarioReport::new("Thiên Vương Bang cấp 50 & 60 — test in-game end-to-end");

    // ===== NV 50: Thủy quái ở Đáy Động Đình hồ tầng 2 (map 67) =====
    talk_until_closed(&sc, acct, 59, "twnpc09.lua");
    let t50_accepted = task_val(&sc, acct, 3) == 50 * 256 + 20;
    report.record(
        "1. [NV50] Nhận NV tại Hạ Thành (twnpc09, map 59)",
        "Task3=50*256+20",
        format!("Task3={}", task_val(&sc, acct, 3)),
        t50_accepted,
        "",
    );

    // quest_tp from map 53 (Ba Lăng Huyện) -> outdoor entrance on map 59
    teleport_to(&sc, acct, 53, 51200, 102400);
    clear_tp_cooldown(&sc, acct);
    let tp53 = sc.exec(acct, "quest_tp Nhiệm vụ Thiên Vương Bang cấp 50");
    let pos53 = role_pos(&sc, acct);
    report.record(
        "2. [NV50] quest_tp từ Ba Lăng (53) đến cửa hang",
        "ok quest_tp, đáp tại map 59",
        format!("pos={pos53:?}"),
        tp53.contains("ok quest_tp") && pos53.0 == 59,
        tp53.trim(),
    );

    // quest_tp from map 59 -> entrance to floor 1 (66) on map 59
    clear_tp_cooldown(&sc, acct);
    let tp59 = sc.exec(acct, "quest_tp Nhiệm vụ Thiên Vương Bang cấp 50");
    let pos59 = role_pos(&sc, acct);
    report.record(
        "3. [NV50] quest_tp từ Thiên Vương Đảo (59) tới cửa tầng 1",
        "ok quest_tp, đáp tại map 59",
        format!("pos={pos59:?}"),
        tp59.contains("ok quest_tp") && pos59.0 == 59,
        tp59.trim(),
    );

    // Enter map 66 (Đáy Động Đình hồ tầng 1) and quest_tp -> right next to OBJ stairs to map 67
    let (stair_id, stair_x, stair_y) = find_obj(&sc, 66, "dong_dinh_ho_de_1_to_dong_dinh_ho_de_2.lua");
    teleport_to(&sc, acct, 66, 51200, 102400);
    clear_tp_cooldown(&sc, acct);
    let tp66 = sc.exec(acct, "quest_tp Nhiệm vụ Thiên Vương Bang cấp 50");
    let pos66 = role_pos(&sc, acct);
    let dist_to_stair = scene_dist(pos66.1, pos66.2, stair_x, stair_y);
    report.record(
        "4. [NV50] quest_tp trong tầng 1 (66) tới cầu thang xuống tầng 2",
        "ok quest_tp, ở map 66 và cách OBJ cầu thang <= 400",
        format!("pos={pos66:?}, stair=({stair_x}, {stair_y}), dist={dist_to_stair:.1}"),
        tp66.contains("ok quest_tp") && pos66.0 == 66 && dist_to_stair <= 400.0,
        tp66.trim(),
    );

    // Use OBJ stairs -> actually warp to map 67 (Đáy Động Đình hồ tầng 2)
    let stair_out = sc.exec(acct, &format!("useobj {stair_id}"));
    let pos_after_stair = role_pos(&sc, acct);
    report.record(
        "5. [NV50] Bấm OBJ cầu thang xuống tầng 2 (67)",
        "ok useobj, sang map 67",
        format!("pos={pos_after_stair:?}"),
        stair_out.contains("ok useobj") && pos_after_stair.0 == 67,
        stair_out.trim(),
    );

    // Inside map 67: quest_tp -> monster coords & kill Thủy quái (twenemy05) for item 95
    clear_tp_cooldown(&sc, acct);
    let tp67 = sc.exec(acct, "quest_tp Nhiệm vụ Thiên Vương Bang cấp 50");
    let pos67 = role_pos(&sc, acct);
    let mut kills_50 = 0;
    for attempt in 1..=35 {
        let _ = kill_one_npc_by_script(&sc, acct, 67, "twenemy05.lua");
        kills_50 = attempt;
        if quest_item_cnt(&sc, acct, 95) >= 1 {
            break;
        }
    }
    report.record(
        "6. [NV50] quest_tp trong tầng 2 (67) & đánh Thủy quái",
        "ok quest_tp trong map 67, rơi item 95 (Đá Ngũ Sắc)",
        format!("pos={pos67:?}, kills={kills_50}, item95={}", quest_item_cnt(&sc, acct, 95)),
        tp67.contains("ok quest_tp") && pos67.0 == 67 && quest_item_cnt(&sc, acct, 95) == 1,
        tp67.trim(),
    );

    // Turn in NV 50 at twnpc09 (map 59)
    talk_until_closed(&sc, acct, 59, "twnpc09.lua");
    let (rank50, has_skill42) = {
        let accounts = sc.world.accounts.lock().expect("accounts");
        let s = &accounts[acct].role.as_ref().unwrap().stats;
        (s.rank, s.have_magic(42) >= 0)
    };
    report.record(
        "7. [NV50] Trả NV tại Hạ Thành (map 59)",
        "Mất 95, Task3=60*256, Rank=48, học skill 42",
        format!("item95={}, Task3={}, Rank={rank50}, skill42={has_skill42}", quest_item_cnt(&sc, acct, 95), task_val(&sc, acct, 3)),
        quest_item_cnt(&sc, acct, 95) == 0 && task_val(&sc, acct, 3) == 60 * 256 && rank50 == 48 && has_skill42,
        "",
    );

    // ===== NV 60: Xuất sư — Đồ Nhân tại Thanh Loa đảo sơn động (map 69) =====
    talk_until_closed(&sc, acct, 62, "twnpc10.lua");
    report.record(
        "8. [NV60] Nhận NV xuất sư tại Dương Anh (map 62)",
        "Task3=60*256+20",
        format!("Task3={}", task_val(&sc, acct, 3)),
        task_val(&sc, acct, 3) == 60 * 256 + 20,
        "",
    );

    // Kill twenemy06_1 on map 68 -> item 101 (key)
    let mut kills_60a = 0;
    for attempt in 1..=35 {
        let _ = kill_one_npc_by_script(&sc, acct, 68, "twenemy06_1.lua");
        kills_60a = attempt;
        if quest_item_cnt(&sc, acct, 101) >= 1 {
            break;
        }
    }
    let (chest_id, chest_x, chest_y) = find_obj(&sc, 68, "twobj01.lua");
    teleport_to(&sc, acct, 68, chest_x, chest_y);
    let _ = sc.exec(acct, &format!("useobj {chest_id}"));
    let _ = sc.exec(acct, "choose 0");
    let _ = sc.exec(acct, "choose 0");
    report.record(
        "9. [NV60] Lấy chìa khóa (map 68) & mở rương twobj01",
        "Task3=60*256+40, mất chìa khóa 101",
        format!("kills={kills_60a}, item101={}, Task3={}", quest_item_cnt(&sc, acct, 101), task_val(&sc, acct, 3)),
        quest_item_cnt(&sc, acct, 101) == 0 && task_val(&sc, acct, 3) == 60 * 256 + 40,
        "",
    );

    // Check Đồ Nhân (twenemy06_2) on map 69: MUST be hostile monster (kind=0, hp_max > 100), NOT dialoger!
    let (dn_id, dn_kind, dn_hp_max, dn_x, dn_y) = {
        let npcs = sc.world.npcs.lock().expect("npcs");
        let dn = npcs
            .iter()
            .find(|n| n.world == 69 && n.script.to_ascii_lowercase().ends_with("twenemy06_2.lua"))
            .expect("twenemy06_2 on map 69");
        (dn.id, dn.kind, dn.hp_max, dn.x, dn.y)
    };
    teleport_to(&sc, acct, 69, dn_x + 32, dn_y);
    let talk_dn = sc.exec(acct, &format!("talk {dn_id}"));
    report.record(
        "10. [NV60] Đồ Nhân (map 69) là quái đánh được",
        "kind=0, hp_max>100, talk trả fail not_talker",
        format!("kind={dn_kind}, hp_max={dn_hp_max}, talk={}", talk_dn.trim()),
        dn_kind == 0 && dn_hp_max > 100 && talk_dn.contains("fail not_talker"),
        "",
    );

    // Attack & kill Đồ Nhân until item 96 (Thiên Vương Di Thư) drops (25%)
    let mut kills_60b = 0;
    let mut saw_not_hostile = false;
    for attempt in 1..=50 {
        let out = kill_one_npc_by_script(&sc, acct, 69, "twenemy06_2.lua");
        if out.contains("not_hostile") {
            saw_not_hostile = true;
            break;
        }
        kills_60b = attempt;
        if quest_item_cnt(&sc, acct, 96) >= 1 {
            break;
        }
    }
    report.record(
        "11. [NV60] Đánh Đồ Nhân rơi Thiên Vương Di Thư (item 96)",
        "Không lỗi not_hostile, rơi item 96",
        format!("kills={kills_60b}, not_hostile={saw_not_hostile}, item96={}", quest_item_cnt(&sc, acct, 96)),
        !saw_not_hostile && quest_item_cnt(&sc, acct, 96) == 1,
        "",
    );

    // Turn in NV 60 at Dương Anh (map 62) -> graduate
    talk_until_closed(&sc, acct, 62, "twnpc10.lua");
    let (rank60, faction60, camp60) = {
        let accounts = sc.world.accounts.lock().expect("accounts");
        let s = &accounts[acct].role.as_ref().unwrap().stats;
        (s.rank, s.faction.clone(), s.camp)
    };
    report.record(
        "12. [NV60] Trả NV xuất sư tại Dương Anh (map 62)",
        "Mất 96, Task3=70*256, Rank=79, xuất sư (faction='', camp=4)",
        format!("item96={}, Task3={}, Rank={rank60}, faction={faction60:?}, camp={camp60}", quest_item_cnt(&sc, acct, 96), task_val(&sc, acct, 3)),
        quest_item_cnt(&sc, acct, 96) == 0 && task_val(&sc, acct, 3) == 70 * 256 && rank60 == 79 && faction60.is_empty() && camp60 == 4,
        "",
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn add_npc_builds_from_template_and_never_clones_kind3_talker() {
    let Some(mut sc) = ScenarioWorld::from_server_data(59) else {
        return;
    };
    sc.world.npc_templates = jx_legacy_loader::load_npc_templates(sc.world.root.get_mut().unwrap());
    let acct = "addnpc_tester";
    sc.spawn_player(PlayerCfg {
        acct,
        name: "Tester",
        faction: "tianwang",
        series: 0,
        camp: 3,
        pk_mode: 0,
        pk_value: 0,
        team_id: 0,
        level: 80,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 5_000,
        fight_state: 1,
        weapon_particular: None,
        skills: vec![(53, 1)],
    });

    // Seed two decoy dialogue NPCs (`kind == 3`, non-empty dialogue script):
    // - template 511 exists in `npcs.txt` with `Kind=0` (Trương Tông Chính, makeboss.lua)
    // - template 99999 does NOT exist in `npcs.txt` (tests the fallback path when `from_tpl` is `None`)
    {
        let mut npcs = sc.world.npcs.lock().expect("npcs");
        let make_decoy = |id: u32, template: i32| NpcInstance {
            id,
            world: 59,
            template,
            name: "Decoy Talker".to_string(),
            base_name: "Decoy Talker".to_string(),
            script: r"\script\decoy_dialog.lua".to_string(),
            kind: 3,
            level: 10,
            elite: 0,
            can_be_gold: false,
            gold_type: None,
            series: 0,
            treasure: 0,
            base_treasure: 0,
            cur_frame: 0,
            spawn_x: 1500,
            spawn_y: 1500,
            x: 1500,
            y: 1500,
            hp: 100,
            hp_max: 100,
            exp: 0,
            ar: 0,
            def: 0,
            min_dmg: 0,
            max_dmg: 0,
            walk_speed: 0,
            run_speed: 0,
            attack_frame: 20,
            cast_frame: 20,
            ai_mode: 0,
            ai_params: [0; 9],
            ai_max_time: 25,
            vision_radius: 0,
            active_radius: 0,
            current_active_radius: 0,
            skills: [(0, 0); 4],
            aura_skill: (0, 0),
            passive_skill: (0, 0),
            base_elem_damage: Default::default(),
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
            base_hp_max: 100,
            base_exp: 0,
            base_ar: 0,
            base_def: 0,
            base_min_dmg: 0,
            base_max_dmg: 0,
            base_walk_speed: 0,
            base_has_drops: false,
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
            revive_ticks: 0,
            has_drops: false,
            drop_rate_file: String::new(),
            state: NpcState::Stand,
            aggro: None,
            next_attack_tick: 0,
            patrol_target: None,
            next_patrol_tick: 0,
            next_ai_tick: 0,
            patrol_is_chase: false,
            status: Default::default(),
            cur_camp: None,
            death_calc_exp: Default::default(),
        };
        npcs.push(make_decoy(1, 511));
        npcs.push(make_decoy(2, 99999));
    }

    let mut outcome = crate::lua_vm::ScriptOutcome::default();
    outcome.npc_ops.push(crate::lua_vm::NpcOp::Add {
        pending_id: 10,
        template_id: 511,
        level: 95,
        series: 2,
        world_id: 59,
        mps_x: 1032,
        mps_y: 1000,
        no_revive: true,
        is_boss: 1,
        name: "Boss511".to_string(),
    });
    outcome.npc_ops.push(crate::lua_vm::NpcOp::Add {
        pending_id: 11,
        template_id: 99999,
        level: 40,
        series: 1,
        world_id: 59,
        mps_x: 1032,
        mps_y: 1000,
        no_revive: true,
        is_boss: 0,
        name: "Mob99999".to_string(),
    });
    commands::apply_mission_and_npc_ops(&sc.world, acct, &outcome, 100);

    let (b_id, b_kind, b_hp, b_scr, f_id, f_kind, f_hp, f_scr) = {
        let npcs = sc.world.npcs.lock().expect("npcs");
        let b = npcs.iter().find(|n| n.name == "Boss511").expect("spawned Boss511");
        let f = npcs.iter().find(|n| n.name == "Mob99999").expect("spawned Mob99999");
        (b.id, b.kind, b.hp_max, b.script.clone(), f.id, f.kind, f.hp_max, f.script.clone())
    };

    assert_eq!(b_kind, 0, "Boss511 must be hostile (kind=0), not cloned from kind=3 decoy");
    assert!(b_hp > 100, "Boss511 must get stats from npcs.txt, got hp_max={b_hp}");
    assert!(b_scr.is_empty(), "Boss511 must not inherit decoy dialogue script, got {b_scr:?}");

    assert_eq!(f_kind, 0, "Mob99999 must not clone kind=3 decoy when template is missing");
    assert!(f_hp > 100, "Mob99999 must have fallback hp_max > 100, got {f_hp}");
    assert!(f_scr.is_empty(), "Mob99999 must not inherit decoy dialogue script, got {f_scr:?}");

    let atk_b = sc.exec(acct, &format!("attack {b_id} 53"));
    assert!(
        !atk_b.contains("not_hostile"),
        "attack on Boss511 returned not_hostile: {atk_b}"
    );
    sc.with_role_mut(acct, |r| r.reset_action_timers());
    let atk_f = sc.exec(acct, &format!("attack {f_id} 53"));
    assert!(
        !atk_f.contains("not_hostile"),
        "attack on Mob99999 returned not_hostile: {atk_f}"
    );
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tianwang_shxt_skills_322() {
    let Some(sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new("Thiên Vương: tăng tiến sát thương/mana và không lọt skill 120 (#322)");
    let root = sc.world.root.lock().unwrap();

    // 1. No post-SHXT skill 708 in sect_skill_list("tianwang").
    let list = crate::player::sect_skill_list("tianwang");
    report.record(
        "Danh sách Thiên Vương không chứa skill 120 (708)",
        "false",
        format!("{}", list.contains(&708)),
        !list.contains(&708),
        String::new(),
    );

    // 2. Monotonic damage & positive mana cost for core attack skills at lv 1/10/20.
    for sid in [29u16, 30, 34, 37, 41, 322, 323, 325] {
        let sdef = sc.world.player_tables.skill_def(sid).expect("tianwang skill");
        let eval_at = |lv: i32| {
            let d = crate::player::SkillDef::evaluate_skill_damage(&root, Some(sdef), sid, 100, lv, 0);
            d.phys_dmg + d.elem_dmg
        };
        let (d1, d10, d20) = (eval_at(1), eval_at(10), eval_at(20));
        let (m1, m10, m20) = (
            sdef.mana_cost_at_level(&root, 1),
            sdef.mana_cost_at_level(&root, 10),
            sdef.mana_cost_at_level(&root, 20),
        );
        let ok = d1 <= d10 && d10 <= d20 && d20 > 0 && m1 > 0 && m1 <= m10 && m10 <= m20;
        report.record(
            format!("Tăng tiến cấp 1/10/20 skill {sid}"),
            "dmg/mana không giảm và > 0",
            format!("dmg={d1}/{d10}/{d20}, mana={m1}/{m10}/{m20}"),
            ok,
            String::new(),
        );
    }

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn scenario_tianwang_9x_skill_exp_crit01() {
    let Some(mut sc) = ScenarioWorld::from_server_data(53) else {
        return;
    };
    let mut report = ScenarioReport::new(
        "Thiên Vương: 322/323/325 tăng SkillExp qua chiêu con 326/327/408 (CRIT-01, #780)",
    );

    sc.spawn_player(PlayerCfg {
        faction: "天王帮",
        series: 0,
        camp: 1,
        pk_mode: 2,
        fight_state: 1,
        x: 1000,
        y: 1000,
        life: 10_000,
        mana: 10_000,
        skills: vec![(322, 1), (323, 1), (325, 1)],
        ..PlayerCfg::new("tw_exp", "ThienVuongExp")
    });
    sc.spawn_player(PlayerCfg {
        camp: 2,
        pk_mode: 2,
        fight_state: 1,
        x: 1048,
        y: 1000,
        life: 50_000,
        mana: 1_000,
        ..PlayerCfg::new("tw_tgt", "TwPvpTarget")
    });
    sc.with_role_mut("tw_exp", |r| {
        r.stats.dexterity = 500;
        r.stats.strength = 200;
    });
    sc.with_role_mut("tw_tgt", |r| {
        r.stats.life_max = 50_000;
        r.stats.life = 50_000;
        r.stats.dexterity = 10;
    });
    let dummy_id = sc.spawn_dummy(DummyCfg {
        def: 0,
        ..DummyCfg::new(9402, 1048, 1000, 100_000)
    });

    let exp_of = |sc: &ScenarioWorld, sid: u16| -> i64 {
        let acc = sc.world.accounts.lock().unwrap();
        acc["tw_exp"]
            .role
            .as_ref()
            .unwrap()
            .stats
            .skills
            .iter()
            .find(|s| s.id == sid)
            .map(|s| s.exp)
            .unwrap_or(-1)
    };

    for (parent_id, child_id, weapon_part, label) in [
        (322u16, 326u16, 1u16, "Phá Thiên Trảm (đao)"),
        (323u16, 327u16, 3u16, "Truy Tinh Trục Nguyệt (thương)"),
        (325u16, 408u16, 4u16, "Truy Phong Quyết (chùy)"),
    ] {
        // 1. Metadata check: child addskillexp1 points to parent.
        let award = {
            let root = sc.world.root.lock().unwrap();
            sc.world
                .player_tables
                .skill_def(child_id)
                .unwrap()
                .skill_exp_award_at_level(&root, 1)
        };
        report.record(
            format!("Chiêu con {child_id} ánh xạ addskillexp1 về {parent_id}"),
            format!("({parent_id}, 1)"),
            format!("{award:?}"),
            award == (parent_id, 1),
            String::new(),
        );

        // 2. PvE hits award SkillExp to parent skill.
        let hp_before = sc.dummy_hp(dummy_id);
        let mut last_out = String::new();
        for _ in 0..20 {
            sc.with_role_mut("tw_exp", |r| {
                r.stats.equipped[2] = Some(crate::item::ItemInstance {
                    uid: 600 + weapon_part as u32,
                    detail: 0,
                    particular: weapon_part,
                    min_dmg: 60,
                    max_dmg: 90,
                    ..Default::default()
                });
                r.stats.mana = 10_000;
                r.reset_action_timers();
            });
            last_out = sc.exec("tw_exp", &format!("attack {dummy_id} {parent_id}"));
            sc.tick(25);
        }
        let exp_after = exp_of(&sc, parent_id);
        let hp_after = sc.dummy_hp(dummy_id);
        report.record(
            format!("PvE {parent_id} {label} cộng SkillExp qua {child_id}"),
            "dummy mất HP, exp > 0",
            format!("dummy_hp={hp_before}->{hp_after}, exp_{parent_id}={exp_after}"),
            hp_after < hp_before && exp_after > 0,
            last_out,
        );
    }

    // 3. PvP check with 322 (blade -> child 326).
    let tgt_hash = crate::team::fnv1a("tw_tgt");
    let exp_before_pvp = exp_of(&sc, 322);
    let mut last_pvp_out = String::new();
    for _ in 0..20 {
        sc.with_role_mut("tw_exp", |r| {
            r.stats.equipped[2] = Some(crate::item::ItemInstance {
                uid: 601,
                detail: 0,
                particular: 1,
                min_dmg: 60,
                max_dmg: 90,
                ..Default::default()
            });
            r.stats.mana = 10_000;
            r.reset_action_timers();
        });
        last_pvp_out = sc.exec("tw_exp", &format!("attack {tgt_hash} 322"));
        sc.tick(25);
    }
    let exp_after_pvp = exp_of(&sc, 322);
    let pvp_hp = sc.role_snapshot("tw_tgt").0;
    report.record(
        "PvP 322 Phá Thiên Trảm cộng SkillExp qua 326",
        "tw_tgt mất HP, exp_322 tăng thêm",
        format!("pvp_hp={pvp_hp}, exp_322={exp_before_pvp}->{exp_after_pvp}"),
        pvp_hp < 50_000 && exp_after_pvp > exp_before_pvp,
        last_pvp_out,
    );

    println!("{}", report.to_markdown());
    report.assert_all_passed();
}
