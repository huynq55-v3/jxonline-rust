//! Kiểm thử qua Lua VM cho Thiên Nhẫn (#567): nhập môn ở cấp cao (`add_tr(10)`),
//! `add_tr` chuẩn SHXT (bỏ `715/1075/1076`), nhiệm vụ cấp 10 (kể cả hành vi gốc
//! `check_token()` xóa mảnh trước khi kiểm `>= 3`), và nhiệm vụ cấp 20 (câu đố,
//! mất `item 58`, giữ `Uworld51 == 50` và các dịch chuyển trên `trnpc03.lua`).

use super::*;

const RECRUITER: &str = r"\script\global\各派接引弟子\天忍接引弟子.lua";
const SKILLS_TABLE: &str = r"\script\global\skills_table.lua";
const TRNPC02: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc02\trnpc02.lua";
const TRNPC03: &str = r"\script\中原北区\天忍教\天忍教室外\npc\trnpc03\trnpc03.lua";
const TRNPC04: &str = r"\script\中原北区\天忍教\天忍教室外\npc\trnpc04\trnpc04.lua";
const TROBJ05: &str = r"\script\中原北区\天忍教\天忍教室外\obj\trobj05\trobj05.lua";
const TROBJ06: &str = r"\script\中原北区\天忍教\天忍教室外\obj\trobj06\trobj06.lua";
const TRENEMY02: [&str; 7] = [
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_1\trenemy02_1.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_2\trenemy02_2.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_3\trenemy02_3.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_4\trenemy02_4.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_5\trenemy02_5.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_6\trenemy02_6.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_7\trenemy02_7.lua",
];

fn fire_player(tables: &PlayerTables, level: i32, world: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 3; // Hệ Hỏa
    stats.level = level;
    stats.camp = 0;
    stats.cur_camp = 0;
    ScriptPlayerView {
        name: "TianrenTester".into(),
        team: Default::default(),
        world,
        x: 0,
        y: 0,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_enroll_high_level_only_grants_135_145_and_advances_uworld1000() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();

    // Chặn cấp < 10.
    let mut low = fire_player(&tables, 9, 49);
    let out = run_script(&root, &tables, &empty, RECRUITER, "select", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // Chặn sai hệ.
    let mut wrong = fire_player(&tables, 20, 49);
    wrong.stats.series = 0;
    let out = run_script(&root, &tables, &empty, RECRUITER, "select", &mut wrong).unwrap();
    assert!(out.dialog.is_none());

    // Chặn người đã nhận nhập môn Cái Bang (task 8 trong (5*256, 10*256)).
    let mut gb_pending = fire_player(&tables, 20, 49);
    gb_pending.stats.tasks.insert(8, 5 * 256 + 10);
    let out = run_script(&root, &tables, &empty, RECRUITER, "select", &mut gb_pending).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // Nhập môn ở cấp 90 với Uworld1000 = 240 và 250 -> 260, chỉ cấp 135/145.
    for uworld1000 in [240, 250] {
        let mut p = fire_player(&tables, 90, 49);
        p.stats.tasks.insert(1000, uworld1000);
        let initial: Vec<u16> = p.stats.skills.iter().map(|s| s.id).collect();
        let out = run_script(&root, &tables, &empty, RECRUITER, "select", &mut p).unwrap();
        assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));

        run_script(&root, &tables, &empty, RECRUITER, "yes", &mut p).unwrap();
        assert_eq!(p.stats.tasks.get(&4).copied(), Some(10 * 256));
        assert_eq!(p.stats.faction, "tianren");
        assert_eq!(p.stats.camp, 2);
        assert_eq!(p.stats.cur_camp, 2);
        assert_eq!(p.stats.rank, 55);
        assert_eq!(p.stats.rev_pos, (49, 28));
        assert_eq!(p.stats.last_faction, 7);
        assert_eq!(p.stats.tasks.get(&1000).copied(), Some(260));

        let mut new_skills: Vec<u16> = p
            .stats
            .skills
            .iter()
            .map(|s| s.id)
            .filter(|id| !initial.contains(id))
            .collect();
        new_skills.sort();
        assert_eq!(new_skills, vec![135, 145]);
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_add_tr_removes_post_shxt_skills() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let mut p90 = fire_player(&tables, 90, 49);
    p90.stats.faction = "tianren".into();

    run_script_with_arg(&root, &tables, &HashMap::new(), SKILLS_TABLE, "add_tr", 90, &mut p90).unwrap();
    for kept in [135, 145, 131, 132, 136, 137, 138, 140, 141, 364, 143, 142, 148, 150, 361, 362, 391] {
        assert!(p90.stats.have_magic(kept) >= 0, "add_tr(90) thiếu skill SHXT {kept}");
    }
    for removed in [715, 1075, 1076] {
        assert_eq!(p90.stats.have_magic(removed), -1, "add_tr(90) không được cấp {removed}");
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_level10_and_level20_quests_full_lua_vm_flow() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();

    let mut p = fire_player(&tables, 10, 49);
    p.stats.faction = "tianren".into();
    p.stats.camp = 2;
    p.stats.cur_camp = 2;
    p.stats.tasks.insert(4, 10 * 256);
    for id in [135, 145] {
        p.stats.learn_magic(id, 1);
    }

    // --- Cấp 10: nhận -> cầm < 3 mảnh (check_token gốc xóa trước khi kiểm >= 3) -> đủ 3 mảnh -> trả ---
    let out = run_script(&root, &tables, &empty, TRNPC02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &empty, TRNPC02, "L10_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(10 * 256 + 50));

    // Nhặt 2 mảnh (51, 52) rồi trả thiếu -> script gốc xóa cả 51/52 nhưng vẫn giữ 10*256+50.
    p.world = 50;
    run_script(&root, &tables, &empty, TRENEMY02[0], "OnDeath", &mut p).unwrap();
    run_script(&root, &tables, &empty, TRENEMY02[1], "OnDeath", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("51").copied(), Some(1));
    assert_eq!(p.stats.event_items.get("52").copied(), Some(1));

    p.world = 49;
    let out = run_script(&root, &tables, &empty, TRNPC02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(10 * 256 + 50));
    assert_eq!(p.stats.event_items.get("51").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("52").copied().unwrap_or(0), 0);

    // Đánh đủ 3 mảnh (53, 54, 55) rồi nộp.
    p.world = 50;
    for idx in 2..5 {
        run_script(&root, &tables, &empty, TRENEMY02[idx], "OnDeath", &mut p).unwrap();
    }
    p.world = 49;
    let out = run_script(&root, &tables, &empty, TRNPC02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L10_prise"));
    run_script(&root, &tables, &empty, TRNPC02, "L10_prise", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(20 * 256));
    assert_eq!(p.stats.rank, 56);
    for id in [131, 132, 136] {
        assert!(p.stats.have_magic(id) >= 0, "thiếu skill cấp 10 {id}");
    }

    // Chặn trả lặp cấp 10.
    let out = run_script(&root, &tables, &empty, TRNPC02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));

    // --- Cấp 20: Ô Hợp Tát -> Tiểu Nam Hài -> trobj05/06 -> mất 58 -> trả Ô Hợp Tát ---
    p.world = 45;
    p.stats.level = 19;
    let out = run_script(&root, &tables, &empty, TRNPC03, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));

    p.stats.level = 20;
    let out = run_script(&root, &tables, &empty, TRNPC03, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L20_get_test"));
    run_script(&root, &tables, &empty, TRNPC03, "L20_get_fail", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(20 * 256 + 10));
    run_script(&root, &tables, &empty, TRNPC03, "L20_get_pre", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(20 * 256 + 20));
    run_script(&root, &tables, &empty, TRNPC03, "L20_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(20 * 256 + 30));

    // Tiểu Nam Hài: sai -> 20*256+40, đúng -> 20*256+50.
    run_script(&root, &tables, &empty, TRNPC04, "no", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(20 * 256 + 40));
    run_script(&root, &tables, &empty, TRNPC04, "L20_Q1_true", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(20 * 256 + 50));

    // Nhặt 125 và 126 đổi lấy Nhật Nguyệt Song Luân (58).
    run_script(&root, &tables, &empty, TROBJ05, "main", &mut p).unwrap();
    run_script(&root, &tables, &empty, TROBJ06, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("125").copied(), Some(1));
    assert_eq!(p.stats.event_items.get("126").copied(), Some(1));
    run_script(&root, &tables, &empty, TRNPC04, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("125").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("126").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("58").copied(), Some(1));
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(20 * 256 + 80));

    // Mất item 58 -> nói chuyện lại với Tiểu Nam Hài được cấp lại.
    p.stats.event_items.remove("58");
    run_script(&root, &tables, &empty, TRNPC04, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("58").copied(), Some(1));

    // Trả Ô Hợp Tát.
    run_script(&root, &tables, &empty, TRNPC03, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("58").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&4).copied(), Some(30 * 256));
    assert_eq!(p.stats.rank, 57);
    assert!(p.stats.have_magic(137) >= 0);

    // Chặn trả lặp cấp 20.
    p.stats.event_items.insert("58".into(), 1);
    run_script(&root, &tables, &empty, TRNPC03, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("58").copied(), Some(1));

    // Bảo toàn nhánh thế giới Uworld51 == 50 và 3 dịch chuyển có phí trên trnpc03.lua.
    p.stats.tasks.insert(51, 50);
    let out = run_script(&root, &tables, &empty, TRNPC03, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld51_55"));
    run_script(&root, &tables, &empty, TRNPC03, "Uworld51_55", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&51).copied(), Some(55));

    p.stats.tasks.insert(51, 0);
    p.stats.cash = 2000;
    let mut worlds = HashMap::new();
    worlds.insert(2, (0, 0));
    worlds.insert(7, (0, 0));
    worlds.insert(43, (0, 0));

    run_script(&root, &tables, &worlds, TRNPC03, "W30_deliver_yes", &mut p).unwrap();
    assert_eq!(p.stats.cash, 1700); // Trừ 300 dù thoại ghi 500
    assert_eq!((p.world, p.x, p.y), (2, 2288 * 32, 4091 * 32));
    run_script(&root, &tables, &worlds, TRNPC03, "L30_deliver_yes", &mut p).unwrap();
    assert_eq!(p.stats.cash, 1200);
    assert_eq!((p.world, p.x, p.y), (7, 2235 * 32, 2847 * 32));
    run_script(&root, &tables, &worlds, TRNPC03, "L40_deliver_yes", &mut p).unwrap();
    assert_eq!(p.stats.cash, 500);
    assert_eq!((p.world, p.x, p.y), (43, 1695 * 32, 3200 * 32));
}
