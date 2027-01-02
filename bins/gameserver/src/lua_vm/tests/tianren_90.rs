//! Kiểm tra nhiệm vụ cấp 90 Thiên Nhẫn (task 127) và hai nhánh thưởng qua Lua VM (#577).

use super::*;

const LIU: &str = r"\script\中原北区\汴京\汴京\npc\汴京_路人15刘员外对话.lua";
const TR05: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc05\trnpc05.lua";
const BIRD: &str = r"\script\西北南区\剑阁西北\剑阁西北\npc\战斗_uworld127_大雕.lua";

fn player90(tables: &PlayerTables, level: i32, camp: i32, faction: &str, task4: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 3;
    stats.level = level;
    stats.camp = camp;
    stats.cur_camp = camp;
    stats.faction = faction.into();
    stats.tasks.insert(crate::player::TASK_REPUTE, 250); // GetReputeLevel(250) >= 5
    stats.tasks.insert(4, task4);
    stats.tasks.insert(30, 127); // byte 1 = 127 (ký danh)
    ScriptPlayerView {
        name: "Tianren90".into(),
        team: Default::default(),
        world: 37,
        x: 0,
        y: 0,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_level90_task127_gates_retries_and_dual_rewards_577() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = HashMap::new();

    // 1. Chặn điều kiện khóa: cấp < 90, danh vọng < 240, chưa ký danh, đang ở phái Thiên Nhẫn.
    for (level, repute, task30, faction) in [
        (89, 250, 127, ""),
        (90, 200, 127, ""),
        (90, 250, 0, ""),
        (90, 250, 127, "tianren"),
    ] {
        let mut p = player90(&tables, level, 4, faction, 70 * 256);
        p.stats.tasks.insert(crate::player::TASK_REPUTE, repute);
        p.stats.tasks.insert(30, task30);
        let out = run_script(&root, &tables, &worlds, LIU, "main", &mut p).unwrap();
        assert!(!matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld127_step1"));
    }

    // Bạch danh camp == 0 && task 75 < 255 bị chặn ở Uworld127_step1.
    let mut white = player90(&tables, 90, 0, "", 70 * 256);
    white.stats.tasks.insert(75, 0);
    let out = run_script(&root, &tables, &worlds, LIU, "Uworld127_step1", &mut white).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // 2. Luồng đầy đủ nhánh 110 -> 255 (Thiên Nhẫn đã xuất sư), gồm cấp lại 374 và đánh lại 369.
    let mut p = player90(&tables, 90, 4, "", 70 * 256);
    run_script(&root, &tables, &worlds, LIU, "U127_get", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&127], 10);
    assert_eq!(p.stats.quest_item_count(374), 1);

    // Mất lệnh bài 374 -> cấp lại tại Lưu Viên Ngoại.
    p.stats.remove_test_quest_item(374);
    assert_eq!(p.stats.quest_item_count(374), 0);
    run_script(&root, &tables, &worlds, LIU, "main", &mut p).unwrap();
    assert_eq!(p.stats.quest_item_count(374), 1);

    // Giao lệnh bài cho Hoàn Nhan Tuyết Y.
    p.world = 49;
    run_script(&root, &tables, &worlds, TR05, "Uworld127_killer", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&127], 20);
    assert_eq!(p.stats.quest_item_count(374), 0);

    // Đánh Đại điêu (66% rơi) đến khi nhận 369.
    p.world = 3;
    for _ in 0..40 {
        run_script(&root, &tables, &worlds, BIRD, "OnDeath", &mut p).unwrap();
        if p.stats.quest_item_count(369) == 1 {
            break;
        }
    }
    assert_eq!(p.stats.quest_item_count(369), 1);
    assert_eq!(p.stats.tasks[&127], 30);

    // Mất 369 khi task 127 == 30 -> đánh lại vẫn rơi.
    p.stats.remove_test_quest_item(369);
    for _ in 0..40 {
        run_script(&root, &tables, &worlds, BIRD, "OnDeath", &mut p).unwrap();
        if p.stats.quest_item_count(369) == 1 {
            break;
        }
    }
    assert_eq!(p.stats.quest_item_count(369), 1);

    // Giao 369 -> nhánh 110: cấp 361 (1), 362 (1), 391 (0), không cấp 715/1075/1076.
    p.world = 49;
    run_script(&root, &tables, &worlds, TR05, "Uworld127_over", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&127], 110);
    assert_eq!(p.stats.have_magic(361), 1);
    assert_eq!(p.stats.have_magic(362), 1);
    assert_eq!(p.stats.have_magic(391), 0);
    assert_eq!(p.stats.have_magic(715), -1);
    assert_eq!(p.stats.have_magic(1075), -1);
    assert_eq!(p.stats.have_magic(1076), -1);

    // Báo cáo Lưu Viên Ngoại -> 255 + danh vọng, chặn lặp.
    p.world = 37;
    let rep_before = p.stats.repute();
    run_script(&root, &tables, &worlds, LIU, "U127_finish", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&127], 255);
    assert!(p.stats.repute() > rep_before);
    let out = run_script(&root, &tables, &worlds, LIU, "main", &mut p).unwrap();
    assert!(!matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "U127_finish"));

    // 3. Nhánh 100 -> 245 (phái khác): chỉ danh vọng, không cấp kỹ năng.
    let mut other = player90(&tables, 90, 4, "shaolin", 0);
    other.stats.tasks.insert(127, 30);
    other.world = 49;
    run_script(&root, &tables, &worlds, TR05, "Uworld127_over", &mut other).unwrap();
    assert_eq!(other.stats.tasks[&127], 100);
    assert_eq!(other.stats.have_magic(361), -1);
    assert_eq!(other.stats.have_magic(362), -1);
    assert_eq!(other.stats.have_magic(391), -1);
    other.world = 37;
    let rep_before = other.stats.repute();
    run_script(&root, &tables, &worlds, LIU, "U127_finish", &mut other).unwrap();
    assert_eq!(other.stats.tasks[&127], 245);
    assert!(other.stats.repute() > rep_before);

    // 4. Nhánh nhiệm vụ cấp 30 trên trnpc05.lua vẫn hoạt động.
    let mut lvl30 = player90(&tables, 30, 2, "tianren", 30 * 256);
    lvl30.world = 49;
    let out = run_script(&root, &tables, &worlds, TR05, "main", &mut lvl30).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
}
