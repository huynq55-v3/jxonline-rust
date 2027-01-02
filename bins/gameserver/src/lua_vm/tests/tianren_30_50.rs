//! #571: chạy script nhiệm vụ thật; chỉ đặt checkpoint ở đầu mỗi hành trình.
use super::*;

const TR03: &str = r"\script\中原北区\天忍教\天忍教室外\npc\trnpc03\trnpc03.lua";
const TR05: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc05\trnpc05.lua";
const TR06: &str = r"\script\西北南区\秦陵\秦陵\npc\trnpc06\trnpc06.lua";
const TR07: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc07\trnpc07.lua";
const TR08: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc08\trnpc08.lua";
const GEM: [&str; 3] = [
    r"\script\西北南区\秦陵\秦始皇陵地下一层\npc\trenemy03_1\trenemy03_1.lua",
    r"\script\西北南区\秦陵\秦始皇陵地下一层\npc\trenemy03_2\trenemy03_2.lua",
    r"\script\西北南区\秦陵\秦始皇陵地下一层\npc\trenemy03_3\trenemy03_3.lua",
];
const DECOY: &str = r"\script\西北南区\剑阁西北\锁云洞迷宫\npc\trenemy04_1\trenemy04_1.lua";
const TARGET: &str = r"\script\西北南区\剑阁西北\锁云洞迷宫\npc\trenemy04_2\trenemy04_2.lua";
const GUARD: [&str; 3] = [
    r"\script\中原北区\汴京\铁塔迷宫1\npc\trenemy05_1\trenemy05_1.lua",
    r"\script\中原北区\汴京\铁塔迷宫2\npc\trenemy05_2\trenemy05_2.lua",
    r"\script\中原北区\汴京\铁塔迷宫3\npc\trenemy05_3\trenemy05_3.lua",
];
const CHEST: [&str; 3] = [
    r"\script\中原北区\汴京\铁塔迷宫1\obj\trobj01.lua",
    r"\script\中原北区\汴京\铁塔迷宫2\obj\trobj02.lua",
    r"\script\中原北区\汴京\铁塔迷宫3\obj\trobj03.lua",
];

fn player(tables: &PlayerTables, level: i32, checkpoint: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 3;
    stats.level = level;
    stats.faction = "tianren".into();
    stats.last_faction = 7;
    stats.camp = 2;
    stats.cur_camp = 2;
    stats.tasks.insert(4, checkpoint * 256);
    ScriptPlayerView {
        name: "Tianren571".into(),
        team: Default::default(),
        world: 49,
        x: 0,
        y: 0,
        stats,
    }
}

fn count(p: &ScriptPlayerView, item: i32) -> i32 {
    p.stats.quest_item_count(item as u16)
}

fn task(p: &ScriptPlayerView, id: i32) -> i32 {
    p.stats.tasks.get(&id).copied().unwrap_or(0)
}

fn step(
    root: &DataRoot,
    tables: &PlayerTables,
    p: &mut ScriptPlayerView,
    script: &str,
    entry: &str,
) -> ScriptOutcome {
    let worlds = [(7, (0, 0)), (43, (0, 0))].into_iter().collect();
    run_script(root, tables, &worlds, script, entry, p)
        .unwrap_or_else(|e| panic!("{script}:{entry}: {e}"))
}

fn choose(
    root: &DataRoot,
    tables: &PlayerTables,
    p: &mut ScriptPlayerView,
    script: &str,
    callback: &str,
) {
    let out = step(root, tables, p, script, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == callback)),
        "{script}: {callback} phải có trong lựa chọn thật: {:?}",
        out.dialog
    );
    step(root, tables, p, script, callback);
}

fn follow(
    root: &DataRoot,
    tables: &PlayerTables,
    p: &mut ScriptPlayerView,
    script: &str,
    callback: &str,
) {
    let out = step(root, tables, p, script, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Talk { callback: ref cb, .. }) if cb == callback),
        "{script}: callback mong đợi {callback}, thực tế {:?}",
        out.dialog
    );
    step(root, tables, p, script, callback);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_30_40_full_lua_flow_money_decoy_and_repeat() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut p = player(&tables, 29, 30);
    step(&root, &tables, &mut p, TR05, "main");
    assert_eq!(task(&p, 4), 30 * 256);
    p.stats.level = 30;
    p.stats.learn_magic(137, 5);
    choose(&root, &tables, &mut p, TR05, "L30_get_yes");
    assert_eq!(task(&p, 4), 30 * 256 + 20);
    p.stats.cash = 499;
    choose(&root, &tables, &mut p, TR03, "L30_deliver_yes");
    assert_eq!((p.stats.cash, p.world), (499, 49));
    p.stats.cash = 599;
    choose(&root, &tables, &mut p, TR03, "L30_deliver_yes");
    assert_eq!(
        (p.stats.cash, p.world, p.x, p.y),
        (99, 7, 2235 * 32, 2847 * 32)
    );
    follow(&root, &tables, &mut p, TR06, "select");
    assert_eq!((p.stats.cash, count(&p, 62)), (99, 0));
    p.stats.cash = 100;
    follow(&root, &tables, &mut p, TR06, "select");
    assert_eq!((p.stats.cash, count(&p, 62)), (0, 1));
    // Nói lại với nông dân không mua/trừ tiền lần hai.
    let out = step(&root, &tables, &mut p, TR06, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty())
    );
    p.world = 8;
    for (i, script) in GEM.iter().enumerate() {
        step(&root, &tables, &mut p, script, "OnDeath");
        step(&root, &tables, &mut p, script, "OnDeath");
        assert_eq!(count(&p, 59 + i as i32), 1);
    }
    p.stats.remove_test_quest_item(60); // Mất đá: không trả được, đánh lại lấy lại.
    p.world = 49;
    step(&root, &tables, &mut p, TR05, "main");
    assert_eq!(task(&p, 4), 30 * 256 + 20);
    assert_eq!(count(&p, 59), 1);
    p.world = 8;
    step(&root, &tables, &mut p, GEM[1], "OnDeath");
    p.world = 49;
    step(&root, &tables, &mut p, TR05, "main");
    assert_eq!((task(&p, 4), p.stats.rank), (40 * 256, 58));
    for id in 59..=62 {
        assert_eq!(count(&p, id), 0);
    }
    for id in [138, 140, 141] {
        assert!(p.stats.have_magic(id) >= 0);
    }
    assert_eq!(p.stats.have_magic(137), 5);
    let skills = p.stats.skills.len();
    step(&root, &tables, &mut p, TR05, "main");
    assert_eq!((p.stats.skills.len(), p.stats.rank), (skills, 58));

    p.stats.level = 39;
    step(&root, &tables, &mut p, TR07, "main");
    assert_eq!(task(&p, 4), 40 * 256);
    p.stats.level = 40;
    choose(&root, &tables, &mut p, TR07, "L40_get_yes");
    assert_eq!(task(&p, 4), 40 * 256 + 20);
    p.stats.cash = 699;
    choose(&root, &tables, &mut p, TR03, "L40_deliver_yes");
    assert_eq!((p.stats.cash, p.world), (699, 49));
    p.stats.cash = 700;
    choose(&root, &tables, &mut p, TR03, "L40_deliver_yes");
    assert_eq!(
        (p.stats.cash, p.world, p.x, p.y),
        (0, 43, 1695 * 32, 3200 * 32)
    );
    p.world = 6;
    step(&root, &tables, &mut p, DECOY, "OnDeath");
    assert_eq!(count(&p, 159), 0);
    assert_eq!(task(&p, 4), 40 * 256 + 20);
    for _ in 0..2 {
        step(&root, &tables, &mut p, TARGET, "OnDeath");
    }
    assert_eq!(count(&p, 159), 1);
    p.stats.remove_test_quest_item(159);
    step(&root, &tables, &mut p, TARGET, "OnDeath");
    assert_eq!(count(&p, 159), 1);
    p.world = 49;
    follow(&root, &tables, &mut p, TR07, "L40_prise");
    assert_eq!(
        (task(&p, 4), p.stats.rank, count(&p, 159)),
        (50 * 256, 59, 0)
    );
    assert!(p.stats.have_magic(364) >= 0);
    let skills = p.stats.skills.len();
    step(&root, &tables, &mut p, TR07, "main");
    assert_eq!(
        (task(&p, 4), p.stats.rank, p.stats.skills.len()),
        (50 * 256, 59, skills)
    );
    println!("| Cấp | Task cuối | Rank | Kỹ năng |\n|---|---|---|---|\n| 30 | 40×256 | 58 | 138, 140, 141 |\n| 40 | 50×256 | 59 | 364 |");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_50_three_chests_all_orders_keys_and_repeats() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut p = player(&tables, 49, 50);
        step(&root, &tables, &mut p, TR08, "main");
        assert_eq!(task(&p, 4), 50 * 256);
        p.stats.level = 50;
        choose(&root, &tables, &mut p, TR08, "yes");
        assert_eq!(task(&p, 4), 50 * 256 + 20);
        let mut bits = 0;
        for floor in order {
            p.world = 38 + floor as i32;
            step(&root, &tables, &mut p, CHEST[floor], "main");
            assert_eq!(task(&p, 21), bits, "không chìa không mở rương");
            let item = 160 + floor as i32;
            for _ in 0..256 {
                step(&root, &tables, &mut p, GUARD[floor], "OnDeath");
                if count(&p, item) == 1 {
                    break;
                }
            }
            assert_eq!(count(&p, item), 1, "chìa tầng {}", floor + 1);
            step(&root, &tables, &mut p, GUARD[floor], "OnDeath");
            assert_eq!(count(&p, item), 1, "không rơi trùng khi giữ chìa");
            step(&root, &tables, &mut p, CHEST[floor], "main");
            bits |= 1 << floor;
            assert_eq!(task(&p, 21), bits);
            assert_eq!(count(&p, item), 0);
            step(&root, &tables, &mut p, CHEST[floor], "main");
            step(&root, &tables, &mut p, GUARD[floor], "OnDeath");
            assert_eq!(task(&p, 21), bits, "mở lại không đổi bit");
            assert_eq!(count(&p, item), 0, "rương đã mở không rơi lại chìa");
            assert_eq!(task(&p, 4), 50 * 256 + if bits == 7 { 50 } else { 20 });
        }
        p.world = 49;
        step(&root, &tables, &mut p, TR08, "main");
        assert_eq!((task(&p, 4), task(&p, 21), p.stats.rank), (60 * 256, 0, 60));
        assert!(p.stats.have_magic(143) >= 0);
        let skills = p.stats.skills.len();
        let out = step(&root, &tables, &mut p, TR08, "main");
        assert!(
            matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty())
        );
        assert_eq!(
            (p.stats.skills.len(), task(&p, 4), p.stats.rank),
            (skills, 60 * 256, 60)
        );
        for id in [715, 1075, 1076] {
            assert_eq!(p.stats.have_magic(id), -1);
        }
    }
    println!("| Cấp | Thứ tự rương | Task cuối | Rank | Skill |\n|---|---|---|---|---|\n| 50 | Cả 6 hoán vị, mở lặp | 60×256; task21=0 | 60 | 143 |");
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_50_shared_1003_and_tangmen_123_branches_remain_reachable() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut p = player(&tables, 60, 50);
    p.stats.tasks.insert(1003, 360);
    p.stats.tasks.insert(123, 60);
    p.stats.add_test_quest_item(377, 1);
    follow(&root, &tables, &mut p, TR08, "task_level60_02");
    assert_eq!(
        (task(&p, 1003), task(&p, 4), task(&p, 123), count(&p, 377)),
        (400, 50 * 256, 60, 1)
    );

    for eligible in [true, false] {
        let mut p = player(&tables, 90, 0);
        p.stats.series = 0;
        p.stats.faction = "tangmen".into();
        p.stats
            .tasks
            .insert(2, if eligible { 70 * 256 } else { 75 * 256 });
        p.stats.tasks.insert(123, 60);
        p.stats.add_test_quest_item(377, 1);
        p.stats.learn_magic(339, 5);
        follow(
            &root,
            &tables,
            &mut p,
            TR08,
            if eligible {
                "Uworld123_step4a"
            } else {
                "Uworld123_step4b"
            },
        );
        assert_eq!(task(&p, 123), if eligible { 75 } else { 70 });
        assert_eq!(count(&p, 377), 0);
        assert_eq!(p.stats.have_magic(339), 5);
        for id in [302, 342] {
            assert_eq!(p.stats.have_magic(id), if eligible { 1 } else { -1 });
        }
        assert_eq!(p.stats.have_magic(351), if eligible { 0 } else { -1 });
        let skills = p.stats.skills.len();
        let out = step(&root, &tables, &mut p, TR08, "main");
        assert!(
            matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty())
        );
        assert_eq!(p.stats.skills.len(), skills);
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_50_key_drop_thresholds_use_original_lua() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    // Chỉ cố định RNG trong bản sao script kiểm thử; không thay điều kiện OnDeath.
    let tmp = std::env::temp_dir().join(format!("jx571-rolls-{}", std::process::id()));
    std::fs::create_dir_all(tmp.join("settings/item")).unwrap();
    let qk = root.read_text(r"\settings\item\questkey.txt").expect("questkey.txt");
    std::fs::write(tmp.join("settings/item/questkey.txt"), qk).unwrap();
    let fixture = DataRoot::open(&tmp).unwrap();
    for (floor, threshold) in [(1, 50), (2, 25)] {
        let source = root.read_text(GUARD[floor]).unwrap();
        let path = tmp.join(format!("floor{floor}.lua"));
        std::fs::write(&path, format!("{source}\nfunction test_roll(n)\n random = function() return n end\n OnDeath()\nend\n")).unwrap();
        for roll in [threshold - 1, threshold] {
            let mut p = player(&tables, 50, 50);
            p.stats.tasks.insert(4, 50 * 256 + 20);
            run_script_with_arg(
                &fixture,
                &tables,
                &HashMap::new(),
                &format!("floor{floor}.lua"),
                "test_roll",
                roll,
                &mut p,
            )
            .unwrap();
            assert_eq!(count(&p, 160 + floor as i32), i32::from(roll < threshold));
        }
    }
    std::fs::remove_dir_all(tmp).unwrap();
}
