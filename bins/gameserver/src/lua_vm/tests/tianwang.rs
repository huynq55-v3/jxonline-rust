//! Kiểm thử qua Lua VM cho Thiên Vương (#565): nhập môn ở cấp cao, `add_tw` chuẩn SHXT
//! (bỏ `708/1058/1059/1060`), nhiệm vụ cấp 10 (Kê Huyết Thạch `item 91` giới hạn 3 viên),
//! và nhiệm vụ cấp 20 (dọn `EventSys`, `TaskTemp(10)` bitmask + đánh lại khi mất `92`).

use super::*;

const RECRUITER: &str = r"\script\global\各派接引弟子\天王接引弟子.lua";
const SKILLS_TABLE: &str = r"\script\global\skills_table.lua";
const TWNPC02: &str = r"\script\两湖区\天王帮\前殿\npc\twnpc02\twnpc02.lua";
const TWENEMY01: &str = r"\script\两湖区\天王帮\天王岛山洞\npc\twenemy01\twenemy01.lua";
const TWNPC03: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc03\twnpc03.lua";
const TWENEMY02_1: &str = r"\script\两湖区\武陵山\白水洞迷宫\npc\twenemy02_1\twenemy02_1.lua";
const TWENEMY02_2: &str = r"\script\两湖区\武陵山\白水洞迷宫\npc\twenemy02_2\twenemy02_2.lua";
const TWENEMY02_3: &str = r"\script\两湖区\武陵山\白水洞迷宫\npc\twenemy02_3\twenemy02_3.lua";

fn metal_player(tables: &PlayerTables, level: i32, world: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 0; // Hệ Kim
    stats.level = level;
    stats.camp = 0;
    stats.cur_camp = 0;
    ScriptPlayerView {
        name: "TianwangTester".into(),
        team: Default::default(),
        world,
        x: 0,
        y: 0,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_enroll_high_level_only_grants_29_30_34_and_advances_uworld1000() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);

    // Chặn cấp < 10.
    let mut low = metal_player(&tables, 9, 53);
    let out = run_script(&root, &tables, &HashMap::new(), RECRUITER, "select", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // Chặn sai hệ.
    let mut wrong = metal_player(&tables, 20, 53);
    wrong.stats.series = 4;
    let out = run_script(&root, &tables, &HashMap::new(), RECRUITER, "select", &mut wrong).unwrap();
    assert!(out.dialog.is_none());

    // Chặn người đã nhận nhập môn Thiếu Lâm (task 7 trong (5*256, 10*256)).
    let mut shaolin_pending = metal_player(&tables, 20, 53);
    shaolin_pending.stats.tasks.insert(7, 5 * 256 + 10);
    let out = run_script(&root, &tables, &HashMap::new(), RECRUITER, "select", &mut shaolin_pending).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // Nhập môn ở cấp 90 với Uworld1000 = 240 và 250 -> 260, chỉ cấp 29/30/34.
    for uworld1000 in [240, 250] {
        let mut p = metal_player(&tables, 90, 53);
        p.stats.tasks.insert(1000, uworld1000);
        let initial: Vec<u16> = p.stats.skills.iter().map(|s| s.id).collect();
        let out = run_script(&root, &tables, &HashMap::new(), RECRUITER, "select", &mut p).unwrap();
        assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));

        run_script(&root, &tables, &HashMap::new(), RECRUITER, "go", &mut p).unwrap();
        assert_eq!(p.stats.tasks.get(&3).copied(), Some(10 * 256));
        assert_eq!(p.stats.faction, "tianwang");
        assert_eq!(p.stats.camp, 3);
        assert_eq!(p.stats.cur_camp, 3);
        assert_eq!(p.stats.rank, 43);
        assert_eq!(p.stats.rev_pos, (59, 21));
        assert_eq!(p.stats.last_faction, 1);
        assert_eq!(p.stats.tasks.get(&1000).copied(), Some(260));

        let mut new_skills: Vec<u16> = p
            .stats
            .skills
            .iter()
            .map(|s| s.id)
            .filter(|id| !initial.contains(id))
            .collect();
        new_skills.sort();
        assert_eq!(new_skills, vec![29, 30, 34]);
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_add_tw_removes_post_shxt_skills() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);

    let mut p90 = metal_player(&tables, 90, 59);
    p90.stats.faction = "tianwang".into();
    run_script_with_arg(&root, &tables, &HashMap::new(), SKILLS_TABLE, "add_tw", 90, &mut p90).unwrap();
    for kept in [29, 30, 34, 23, 24, 26, 33, 31, 35, 37, 40, 42, 32, 36, 41, 324, 322, 323, 325] {
        assert!(p90.stats.have_magic(kept) >= 0, "add_tw(90) thiếu skill SHXT {kept}");
    }
    for removed in [708, 1058, 1059, 1060] {
        assert_eq!(p90.stats.have_magic(removed), -1, "add_tw(90) không được cấp {removed}");
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_level10_and_level20_quests_full_lua_vm_flow() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);

    let mut p = metal_player(&tables, 10, 60);
    p.stats.faction = "tianwang".into();
    p.stats.camp = 3;
    p.stats.cur_camp = 3;
    p.stats.tasks.insert(3, 10 * 256);
    for id in [29, 30, 34] {
        p.stats.learn_magic(id, 1);
    }

    // --- Cấp 10: nhận -> rớt đúng 3 viên item 91 -> trả Vương Tá -> chặn trả lặp ---
    let out = run_script(&root, &tables, &HashMap::new(), TWNPC02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &HashMap::new(), TWNPC02, "L10_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(10 * 256 + 20));

    // Đánh quái 5 lần ở map 65: chỉ nhận tối đa 3 Kê Huyết Thạch (item 91).
    p.world = 65;
    for _ in 0..5 {
        run_script(&root, &tables, &HashMap::new(), TWENEMY01, "OnDeath", &mut p).unwrap();
    }
    assert_eq!(p.stats.event_items.get("91").copied(), Some(3), "twenemy01 phải giới hạn 3 viên item 91");

    // Trả Vương Tá.
    p.world = 60;
    run_script(&root, &tables, &HashMap::new(), TWNPC02, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("91").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(20 * 256));
    assert_eq!(p.stats.rank, 44);
    for sid in [23, 24, 26] {
        assert!(p.stats.have_magic(sid) >= 0, "thiếu skill cấp 10 {sid}");
    }
    // Chặn trả lặp.
    let out = run_script(&root, &tables, &HashMap::new(), TWNPC02, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { callback, .. }) if callback.is_empty()));

    // --- Cấp 20: chạy qua main() (không còn EventSys) ---
    p.world = 59;
    p.stats.level = 20;
    let out = run_script(&root, &tables, &HashMap::new(), TWNPC03, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &HashMap::new(), TWNPC03, "L20_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(20 * 256 + 50));

    // Diệt 3 boss twenemy02_1/2/3 ở Bạch Thủy động (71) -> TaskTemp(10) == 7 -> nhận item 92.
    p.world = 71;
    for (boss, bit_val) in [(TWENEMY02_1, 1), (TWENEMY02_2, 3), (TWENEMY02_3, 7)] {
        run_script(&root, &tables, &HashMap::new(), boss, "OnDeath", &mut p).unwrap();
        assert_eq!(p.stats.task_temps.get(&10).copied(), Some(bit_val));
    }
    assert_eq!(p.stats.event_items.get("92").copied(), Some(1));

    // Mô phỏng thoát game mất TaskTemp(10) và mất item 92 -> đánh lại vẫn nhận lại được 92.
    p.stats.task_temps.remove(&10);
    p.stats.event_items.remove("92");
    for boss in [TWENEMY02_1, TWENEMY02_2, TWENEMY02_3] {
        run_script(&root, &tables, &HashMap::new(), boss, "OnDeath", &mut p).unwrap();
    }
    assert_eq!(p.stats.event_items.get("92").copied(), Some(1));

    // Trả Dương Hồ qua main(): xóa 92, lên 30*256, rank 45, cấp skill 33.
    p.world = 59;
    run_script(&root, &tables, &HashMap::new(), TWNPC03, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("92").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(30 * 256));
    assert_eq!(p.stats.rank, 45);
    assert!(p.stats.have_magic(33) >= 0, "thiếu skill cấp 20 (33)");

    // Bảo toàn nhánh nhiệm vụ cấp 90 (Uworld121 == 20, có item 10) trên twnpc03.lua.
    let mut u121 = metal_player(&tables, 90, 59);
    u121.stats.faction = "gaibang".into();
    u121.stats.tasks.insert(121, 20);
    u121.stats.event_items.insert("10".into(), 1);
    let out = run_script(&root, &tables, &HashMap::new(), TWNPC03, "main", &mut u121).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld121_yanghu"));
}
