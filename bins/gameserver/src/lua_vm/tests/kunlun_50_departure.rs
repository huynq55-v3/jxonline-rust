//! Kiểm tra nhiệm vụ 50, xuất sư và trùng phản Côn Lôn qua Lua VM (#572).

use super::*;

const YUHENG: &str = r"\script\西北北区\昆仑派\天微殿\npc\路人_玉衡子.lua";
const XUANJI: &str = r"\script\西北北区\昆仑派\正殿\npc\路人_璇玑子.lua";
const ICE: &str = r"\script\西北北区\昆仑派\冰穴山洞";
const RIVER: &str = r"\script\西北北区\黄河源头";

fn player(tables: &PlayerTables, level: i32, task: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 4;
    stats.level = level;
    stats.faction = "kunlun".into();
    stats.camp = 3;
    stats.cur_camp = 3;
    stats.last_faction = 9;
    stats.tasks.insert(9, task);
    ScriptPlayerView {
        name: "Côn Lôn".into(),
        team: Default::default(),
        world: 137,
        x: 0,
        y: 0,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_level50_departure_and_return_lua_flow() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = HashMap::new();
    let mut p = player(&tables, 49, 50 * 256);
    let out = run_script(&root, &tables, &worlds, YUHENG, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    p.stats.level = 50;
    let out = run_script(&root, &tables, &worlds, YUHENG, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &worlds, YUHENG, "L50_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 50 * 256 + 64);
    p.world = 132;
    let boss = format!(r"{ICE}\npc\战斗_kll50_冰穴怪人.lua");
    run_script(&root, &tables, &worlds, &boss, "OnDeath", &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(10), 0);
    for n in 1..=5 {
        let path = format!(r"{ICE}\npc\战斗_kll50_大雪怪{n:02}.lua");
        run_script(&root, &tables, &worlds, &path, "OnDeath", &mut p).unwrap();
        let task = p.stats.tasks[&9];
        run_script(&root, &tables, &worlds, &path, "OnDeath", &mut p).unwrap();
        assert_eq!(p.stats.tasks[&9], task);
    }
    assert_eq!(p.stats.tasks[&9], 50 * 256 + 127);
    run_script(&root, &tables, &worlds, &boss, "OnDeath", &mut p).unwrap();
    run_script(&root, &tables, &worlds, &boss, "OnDeath", &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(10), 1);
    p.stats.remove_test_quest_item(10);
    run_script(&root, &tables, &worlds, &boss, "OnDeath", &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(10), 1);
    p.world = 137;
    run_script(&root, &tables, &worlds, YUHENG, "main", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 60 * 256);
    assert_eq!(p.stats.rank, 24);
    assert_eq!(p.stats.quest_item_count(10), 0);
    for skill in [90, 176] {
        assert!(p.stats.have_magic(skill) >= 0);
    }

    p.world = 138;
    let out = run_script(&root, &tables, &worlds, XUANJI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &worlds, XUANJI, "L60_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 60 * 256 + 10);
    let elder = r"\script\西北北区\黄河源头\黄河源头\npc\路人_kll60_老者.lua";
    p.world = 122;
    run_script(&root, &tables, &worlds, elder, "main", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 60 * 256 + 20);
    let bosses = [
        ("一", "中原山贼首领"),
        ("二", "西南山贼首领"),
        ("三", "江南山贼首领"),
        ("四", "西北山贼首领"),
        ("五", "山贼首领"),
    ];
    let chest = format!(r"{RIVER}\留仙洞六层\obj\捡拾_kll60_宝箱.lua");
    let out = run_script(&root, &tables, &worlds, &chest, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    for (i, (floor, name)) in bosses.iter().enumerate() {
        p.world = 125 + i as i32;
        let path = format!(r"{RIVER}\留仙洞{floor}层\npc\战斗_kll60_{name}.lua");
        let key = (11 + i).to_string();
        for _ in 0..200 {
            run_script(&root, &tables, &worlds, &path, "OnDeath", &mut p).unwrap();
            if p.stats.has_quest_item(key.parse::<u16>().unwrap()) {
                break;
            }
        }
        assert_eq!(p.stats.quest_item_count(key.parse::<u16>().unwrap()), 1);
    }
    p.world = 130;
    run_script(&root, &tables, &worlds, &chest, "main", &mut p).unwrap();
    for key in 11..=15 {
        assert_eq!(p.stats.quest_item_count(key as u16), 0);
    }
    assert_eq!(p.stats.quest_item_count(16), 1);
    p.world = 138;
    let out = run_script(&root, &tables, &worlds, XUANJI, "main", &mut p).unwrap();
    assert!(
        matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L60_prise")
    );
    run_script(&root, &tables, &worlds, XUANJI, "L60_prise", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 70 * 256);
    assert_eq!(p.stats.rank, 65);
    assert_eq!(p.stats.camp, 4);
    assert_eq!(p.stats.cur_camp, 4);
    assert!(p.stats.faction.is_empty());
    assert_eq!(p.stats.last_faction, 9);
    // Trùng phản yêu cầu cấp >= 60 và task 5 < 5*256 hoặc == 75*256.
    p.stats.level = 59;
    let out = run_script(&root, &tables, &worlds, XUANJI, "main", &mut p).unwrap();
    assert!(!matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "return_select"));
    p.stats.level = 60;
    p.stats.tasks.insert(5, 10 * 256);
    let out = run_script(&root, &tables, &worlds, XUANJI, "main", &mut p).unwrap();
    assert!(!matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "return_select"));
    p.stats.tasks.insert(5, 75 * 256);
    p.stats.cash = 49_999;
    let out = run_script(&root, &tables, &worlds, XUANJI, "main", &mut p).unwrap();
    assert!(
        matches!(out.dialog, Some(LuaDialog::Talk { callback, .. }) if callback == "return_select")
    );
    run_script(&root, &tables, &worlds, XUANJI, "return_select", &mut p).unwrap();
    run_script(&root, &tables, &worlds, XUANJI, "return_yes", &mut p).unwrap();
    run_script(&root, &tables, &worlds, XUANJI, "return_complete", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 70 * 256 + 20);
    assert_eq!(p.stats.cash, 49_999);
    p.stats.cash = 50_000;
    run_script(&root, &tables, &worlds, XUANJI, "return_complete", &mut p).unwrap();
    assert_eq!(p.stats.cash, 0);
    assert_eq!(p.stats.tasks[&9], 80 * 256);
    assert_eq!(p.stats.rank, 75);
    assert_eq!(p.stats.cur_camp, 3);
    assert_eq!(p.stats.faction, "kunlun");
    for skill in [182, 275, 630] {
        assert!(p.stats.have_magic(skill) >= 0);
    }
    // check_skill() không còn gọi Say thứ hai; oldentence() không còn đái nghệ đầu sư.
    let chk = run_script(&root, &tables, &worlds, XUANJI, "check_skill", &mut p).unwrap();
    assert!(chk.dialog.is_none(), "check_skill() không được mở Say trùng");
    let old = run_script(&root, &tables, &worlds, XUANJI, "oldentence", &mut p).unwrap();
    assert!(
        matches!(old.dialog, Some(LuaDialog::Select { ref options, .. }) if options.iter().all(|(_, cb)| !cb.contains("daiyitoushi"))),
        "oldentence() không được còn đái nghệ đầu sư: {:?}",
        old.dialog
    );
    run_script(&root, &tables, &worlds, XUANJI, "goff_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 70 * 256);
    assert_eq!(p.stats.camp, 4);
    assert_eq!(p.stats.cur_camp, 4);
    assert_eq!(p.stats.last_faction, 9);
    assert!(p.stats.faction.is_empty());
    // Trùng phản lại sau khi hạ sơn tự do.
    p.stats.cash = 50_000;
    run_script(&root, &tables, &worlds, XUANJI, "return_yes", &mut p).unwrap();
    run_script(&root, &tables, &worlds, XUANJI, "return_complete", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&9], 80 * 256);
    assert_eq!(p.stats.faction, "kunlun");
    assert_eq!(p.stats.camp, 3);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_departure_puzzles_require_keys_and_correct_answers() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds: HashMap<_, _> = (126..=130).map(|id| (id, (0, 0))).collect();
    let puzzles = [
        ("一", "一层4to留仙洞二层1", 1, 11, 126),
        ("一", "一层5to留仙洞二层2", 1, 11, 126),
        ("一", "一层6to留仙洞二层3", 1, 11, 126),
        ("二", "二层4to留仙洞三层1", 2, 12, 127),
        ("二", "二层5to留仙洞三层2", 2, 12, 127),
        ("三", "三层3to留仙洞四层1", 3, 13, 128),
        ("三", "三层4to留仙洞四层2", 3, 13, 128),
        ("三", "三层5to留仙洞四层3", 3, 13, 128),
        ("四", "四层4to留仙洞五层1", 4, 14, 129),
        ("四", "四层5to留仙洞五层2", 4, 14, 129),
        ("五", "五层3to留仙洞六层", 5, 15, 130),
    ];
    for (floor, suffix, question, key, destination) in puzzles {
        let path = format!(r"{RIVER}\留仙洞{floor}层\trap\留仙洞{suffix}.lua");
        let mut p = player(&tables, 60, 60 * 256 + 20);
        p.world = 124 + question as i32;
        let initial_world = p.world;
        let correct = format!("L60_S{question}_correct");
        let wrong = format!("L60_S{question}_wrong");
        let out = run_script(&root, &tables, &worlds, &path, "main", &mut p).unwrap();
        assert!(
            matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == &format!("L60_q{question}"))
        );
        run_script(
            &root,
            &tables,
            &worlds,
            &path,
            &format!("L60_q{question}"),
            &mut p,
        )
        .unwrap();
        let out = run_script(&root, &tables, &worlds, &path, &correct, &mut p).unwrap();
        assert!(out.warped.is_none(), "không có chìa {key}: {path}");
        p.stats.add_test_quest_item(key as u16, 1);
        let out = run_script(&root, &tables, &worlds, &path, &wrong, &mut p).unwrap();
        assert!(out.warped.is_none(), "đáp án sai: {path}");
        p.stats.faction = "wudang".into();
        let out = run_script(&root, &tables, &worlds, &path, &correct, &mut p).unwrap();
        assert!(out.warped.is_none(), "sai phái: {path}");
        p.stats.faction = "kunlun".into();
        let out = run_script(&root, &tables, &worlds, &path, &correct, &mut p).unwrap();
        assert_eq!(out.warped.map(|v| v.0), Some(destination), "{path}");
        assert_ne!(p.world, initial_world);
    }
}
