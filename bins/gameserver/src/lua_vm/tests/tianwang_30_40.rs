//! Kiểm thử qua Lua VM cho Thiên Vương (#570): nhiệm vụ cấp 30 (Yến Tử động map 77),
//! nhiệm vụ cấp 40 (Lộ Vân Viễn, Ngô Thần Y, Phục Lưu động map 73, chuỗi phụ `task 14`
//! `0->1->3->5->7->9->10`, cấp lại vật phẩm mất, dọn `allbrother_0801` trên `twnpc06.lua`,
//! bảo toàn nhánh Sơ nhập Long Ngũ `yboss`/`zboss` trên NPC Ba Lăng).

use super::*;

const TWNPC04: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc04\twnpc04.lua";
const TWENEMY03: &str = r"\script\两湖区\神农架\燕子洞迷宫\npc\twenemy03\twenemy03.lua";
const TWNPC05: &str = r"\script\两湖区\天王帮\天王大殿\npc\twnpc05\twnpc05.lua";
const MED_BOSS: &str = r"\script\两湖区\巴陵县\npc\巴陵县_药店老板对话.lua";
const GROCER: &str = r"\script\两湖区\巴陵县\npc\巴陵县_杂货店老板对话.lua";
const TWNPC06: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc06\twnpc06.lua";
const TWNPC07: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc07\twnpc07.lua";
const TWNPC08: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc08\twnpc08.lua";
const TWENEMY04: &str = r"\script\两湖区\武陵山\伏流洞迷宫\npc\twenemy04\twenemy04.lua";

fn tw_player(tables: &PlayerTables, level: i32, task3: i32, world: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 0; // Hệ Kim
    stats.level = level;
    stats.faction = "tianwang".into();
    stats.camp = 3;
    stats.cur_camp = 3;
    stats.tasks.insert(3, task3);
    ScriptPlayerView {
        name: "Tianwang3040Tester".into(),
        team: Default::default(),
        world,
        x: 0,
        y: 0,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_level30_and_level40_quests_full_lua_vm_flow() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();

    // --- Cấp 30: chặn sai cấp / sai phái ---
    let mut low = tw_player(&tables, 29, 30 * 256, 59);
    let out = run_script(&root, &tables, &empty, TWNPC04, "main", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    let mut wrong_faction = tw_player(&tables, 30, 30 * 256, 59);
    wrong_faction.stats.faction = "shaolin".into();
    let out = run_script(&root, &tables, &empty, TWNPC04, "main", &mut wrong_faction).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // Nhận -> đánh Yến Tử động (map 77) rơi item 145 -> trả Cổ Bách -> chặn trả lặp.
    let mut p = tw_player(&tables, 30, 30 * 256, 59);
    let out = run_script(&root, &tables, &empty, TWNPC04, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &empty, TWNPC04, "L30_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(30 * 256 + 20));

    p.world = 77;
    for _ in 0..40 {
        run_script(&root, &tables, &empty, TWENEMY03, "OnDeath", &mut p).unwrap();
        if p.stats.event_items.get("145").copied().unwrap_or(0) == 1 {
            break;
        }
    }
    assert_eq!(p.stats.event_items.get("145").copied(), Some(1));

    p.world = 59;
    run_script(&root, &tables, &empty, TWNPC04, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("145").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(40 * 256));
    assert_eq!(p.stats.rank, 46);
    for skill in [31, 35, 37] {
        assert!(p.stats.have_magic(skill) >= 0, "thiếu skill cấp 30 {skill}");
    }

    // Chặn trả lặp cấp 30.
    p.stats.event_items.insert("145".into(), 1);
    run_script(&root, &tables, &empty, TWNPC04, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("145").copied(), Some(1));
    p.stats.event_items.remove("145");

    // --- Bảo toàn nhánh Long Ngũ (yboss/zboss) & UTask_world18 == 1 trên NPC Ba Lăng ---
    let mut non_tw = tw_player(&tables, 10, 0, 53);
    non_tw.stats.faction = "".into();
    let out = run_script(&root, &tables, &empty, MED_BOSS, "main", &mut non_tw).unwrap();
    match out.dialog {
        Some(LuaDialog::Select { options, .. }) => {
            assert!(
                options.iter().any(|(_, cb)| cb == "yboss"),
                "巴陵县_药店老板对话.lua phải giữ nhánh yboss: {options:?}"
            );
        }
        other => panic!("kỳ vọng Select chứa yboss, nhận {other:?}"),
    }
    non_tw.stats.tasks.insert(46, 1); // UTask_world18 == 1
    let out = run_script(&root, &tables, &empty, MED_BOSS, "main", &mut non_tw).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // --- Cấp 40: nhận tại Lộ Vân Viễn (map 61) -> reset task 14 = 0 ---
    p.world = 61;
    p.stats.level = 40;
    p.stats.tasks.insert(14, 99);
    let out = run_script(&root, &tables, &empty, TWNPC05, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L40_get"));
    run_script(&root, &tables, &empty, TWNPC05, "L40_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(40 * 256 + 20));
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(0));

    // Gặp Ngô Thần Y (map 53): 40*256+20 -> 40*256+50.
    p.world = 53;
    let out = run_script(&root, &tables, &empty, MED_BOSS, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L40_tw_talk2"));
    run_script(&root, &tables, &empty, MED_BOSS, "L40_tw_talk2", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(40 * 256 + 50));

    // Nhánh 1 — Phục Lưu động (map 73): rơi item 93 (50%).
    p.world = 73;
    for _ in 0..40 {
        run_script(&root, &tables, &empty, TWENEMY04, "OnDeath", &mut p).unwrap();
        if p.stats.event_items.get("93").copied().unwrap_or(0) == 1 {
            break;
        }
    }
    assert_eq!(p.stats.event_items.get("93").copied(), Some(1));

    // Nhánh reset lỗi khi task 14 lệch giá trị tại Lão Ngư Ông.
    p.world = 59;
    p.stats.tasks.insert(14, 4);
    run_script(&root, &tables, &empty, TWNPC08, "main", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(0));

    // Nhánh 2 — Chuỗi phụ task 14: 0 -> 1 -> 3 -> 5 -> 7 -> 9 -> 10.
    run_script(&root, &tables, &empty, TWNPC08, "main", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(1));

    run_script(&root, &tables, &empty, TWNPC07, "main", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(3));

    run_script(&root, &tables, &empty, TWNPC06, "main", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(5));

    // Mua Hạt Sen (item 148, 500 lượng) tại tạp hóa Ba Lăng — giữ cả zboss!
    p.world = 53;
    let out = run_script(&root, &tables, &empty, GROCER, "main", &mut p).unwrap();
    match out.dialog {
        Some(LuaDialog::Select { options, .. }) => {
            assert!(
                options.iter().any(|(label, _)| label.contains("hạt sen")),
                "tạp hóa phải có option mua hạt sen: {options:?}"
            );
            assert!(
                options.iter().any(|(label, _)| label.contains("Sơ Nhập")),
                "tạp hóa phải giữ nhánh Sơ nhập Long Ngũ zboss: {options:?}"
            );
        }
        other => panic!("kỳ vọng Select ở tạp hóa Ba Lăng, nhận {other:?}"),
    }

    // Thiếu tiền (499 lượng) -> không mua được item 148.
    p.stats.cash = 499;
    run_script(&root, &tables, &empty, GROCER, "yes1", &mut p).unwrap();
    assert_eq!(p.stats.cash, 499);
    assert_eq!(p.stats.event_items.get("148").copied().unwrap_or(0), 0);

    // Đủ tiền (500 lượng) -> mua được item 148.
    p.stats.cash = 500;
    run_script(&root, &tables, &empty, GROCER, "yes1", &mut p).unwrap();
    assert_eq!(p.stats.cash, 0);
    assert_eq!(p.stats.event_items.get("148").copied(), Some(1));

    // Giao 148 cho Hà Tẩu -> 149 (task 14 = 7), kiểm tra mất 149 -> cấp lại.
    p.world = 59;
    run_script(&root, &tables, &empty, TWNPC06, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("148").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("149").copied(), Some(1));
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(7));
    p.stats.event_items.remove("149");
    run_script(&root, &tables, &empty, TWNPC06, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("149").copied(), Some(1));

    // Giao 149 cho Thủy Sinh -> 150 (task 14 = 9), kiểm tra mất 150 -> cấp lại.
    run_script(&root, &tables, &empty, TWNPC07, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("149").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("150").copied(), Some(1));
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(9));
    p.stats.event_items.remove("150");
    run_script(&root, &tables, &empty, TWNPC07, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("150").copied(), Some(1));

    // Giao 150 cho Lão Ngư Ông -> 94 (task 14 = 10), kiểm tra mất 94 -> cấp lại.
    run_script(&root, &tables, &empty, TWNPC08, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("150").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("94").copied(), Some(1));
    assert_eq!(p.stats.tasks.get(&14).copied(), Some(10));
    p.stats.event_items.remove("94");
    run_script(&root, &tables, &empty, TWNPC08, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("94").copied(), Some(1));

    // Trả Lộ Vân Viễn: xóa 93 và 94, task 3 = 50*256, rank = 47, cấp 40.
    p.world = 61;
    run_script(&root, &tables, &empty, TWNPC05, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("93").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("94").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&3).copied(), Some(50 * 256));
    assert_eq!(p.stats.rank, 47);
    assert!(p.stats.have_magic(40) >= 0);

    // Chặn trả lặp cấp 40.
    p.stats.event_items.insert("93".into(), 1);
    p.stats.event_items.insert("94".into(), 1);
    run_script(&root, &tables, &empty, TWNPC05, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("93").copied(), Some(1));
    assert_eq!(p.stats.event_items.get("94").copied(), Some(1));
}
