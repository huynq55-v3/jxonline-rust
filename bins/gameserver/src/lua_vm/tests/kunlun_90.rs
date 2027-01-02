//! Kiểm tra nhiệm vụ cấp 90 Côn Lôn (task 130) và hai nhánh thưởng qua Lua VM (#575).

use super::*;

const TANXI: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_叹息老人.lua";
const SHAO_NPC: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_邵玉飞.lua";
const YU_NPC: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_鱼素真.lua";
const SHAO_BOSS: &str = r"\script\西北北区\昆仑派\昆仑后山\npc\战斗_邵玉飞.lua";
const YU_BOSS: &str = r"\script\西北北区\昆仑派\昆仑后山\npc\战斗_鱼素真.lua";

fn player90(tables: &PlayerTables, level: i32, camp: i32, faction: &str, task9: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 4;
    stats.level = level;
    stats.camp = camp;
    stats.cur_camp = camp;
    stats.faction = faction.into();
    stats.tasks.insert(crate::player::TASK_REPUTE, 250); // GetReputeLevel(250) >= 5
    stats.tasks.insert(9, task9);
    stats.tasks.insert(31, 127 * 256); // byte 2 = 127 (ký danh)
    ScriptPlayerView {
        name: "Kunlun90".into(),
        team: Default::default(),
        world: 131,
        x: 1530,
        y: 3228,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_level90_task130_gates_orders_and_dual_rewards_575() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = [(131, (1530, 3228)), (228, (1600, 3224))].into_iter().collect();

    // 1. Chặn các điều kiện khóa: cấp < 90, danh vọng < 240, chưa ký danh, bạch danh, đang ở phái.
    for (level, repute, task31, camp, faction) in [
        (89, 250, 127 * 256, 3, ""),
        (90, 200, 127 * 256, 3, ""),
        (90, 250, 0, 3, ""),
        (90, 250, 127 * 256, 3, "kunlun"),
    ] {
        let mut p = player90(&tables, level, camp, faction, 70 * 256);
        p.stats.tasks.insert(crate::player::TASK_REPUTE, repute);
        p.stats.tasks.insert(31, task31);
        let out = run_script(&root, &tables, &worlds, TANXI, "main", &mut p).unwrap();
        assert_eq!(p.stats.tasks.get(&130).copied().unwrap_or(0), 0);
        if matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld130_get") {
            panic!("không được mở Uworld130_get khi level={level} repute={repute} task31={task31} faction={faction}");
        }
    }

    // Bạch danh camp == 0 && task 75 < 255 bị chặn ở Uworld130_get.
    let mut white = player90(&tables, 90, 0, "", 70 * 256);
    white.stats.tasks.insert(75, 0);
    let out = run_script(&root, &tables, &worlds, TANXI, "main", &mut white).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld130_get"));
    let _ = run_script(&root, &tables, &worlds, TANXI, "Uworld130_get", &mut white).unwrap();
    assert_eq!(white.stats.tasks.get(&130).copied().unwrap_or(0), 0);

    // 2. Luồng đầy đủ nhánh 255 (Côn Lôn đã xuất sư) theo thứ tự Shao -> Yu (30 -> 33 -> 40).
    let mut p = player90(&tables, 90, 4, "", 70 * 256);
    let out = run_script(&root, &tables, &worlds, TANXI, "Uworld130_get", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == "Uworld130_yes")));
    run_script(&root, &tables, &worlds, TANXI, "Uworld130_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&130], 10);
    run_script(&root, &tables, &worlds, SHAO_NPC, "Uworld130_find", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&130], 20);
    run_script(&root, &tables, &worlds, TANXI, "Uworld130_help", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&130], 30);

    // Vào map 228.
    let out = run_script(&root, &tables, &worlds, SHAO_NPC, "Uworld130_jump", &mut p).unwrap();
    assert_eq!(out.warped, Some((228, 1600 * 32, 3224 * 32)));
    p.world = 228;
    run_script(&root, &tables, &worlds, SHAO_BOSS, "OnDeath", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&130], 33);

    // Cho phép vào lại map 228 khi đang ở 33.
    p.world = 131;
    let out = run_script(&root, &tables, &worlds, YU_NPC, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld130_jump"));
    p.world = 228;
    run_script(&root, &tables, &worlds, YU_BOSS, "OnDeath", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&130], 40);
    let out = run_script(&root, &tables, &worlds, YU_BOSS, "Uworld130_good", &mut p).unwrap();
    assert_eq!(out.warped, Some((131, 1530 * 32, 3228 * 32)));

    // Hoàn thành nhánh 255: cấp 372 (1), 375 (1), 394 (0) + danh vọng, không cấp 717/1080/1081.
    p.world = 131;
    let rep_before = p.stats.repute();
    run_script(&root, &tables, &worlds, TANXI, "Uworld130_finish", &mut p).unwrap();
    assert_eq!(p.stats.tasks[&130], 255);
    assert_eq!(p.stats.have_magic(372), 1);
    assert_eq!(p.stats.have_magic(375), 1);
    assert_eq!(p.stats.have_magic(394), 0);
    assert_eq!(p.stats.have_magic(717), -1);
    assert_eq!(p.stats.have_magic(1080), -1);
    assert_eq!(p.stats.have_magic(1081), -1);
    assert!(p.stats.repute() > rep_before);

    // Chặn nhận thưởng lặp qua main().
    let rep_after = p.stats.repute();
    let out = run_script(&root, &tables, &worlds, TANXI, "main", &mut p).unwrap();
    assert!(!matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld130_finish"));
    assert_eq!(p.stats.repute(), rep_after);

}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_level90_other_faction_cannot_receive_both_endings_578() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = [(131, (1530, 3228)), (228, (1600, 3224))].into_iter().collect();
    // 3. Nhánh 245 (phái khác) theo thứ tự Yu -> Shao (30 -> 36 -> 40).
    let mut other = player90(&tables, 90, 4, "shaolin", 0);
    other.stats.tasks.insert(130, 30);
    other.world = 228;
    run_script(&root, &tables, &worlds, YU_BOSS, "OnDeath", &mut other).unwrap();
    assert_eq!(other.stats.tasks[&130], 36);
    other.world = 131;
    let out = run_script(&root, &tables, &worlds, SHAO_NPC, "main", &mut other).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld130_jump"));
    other.world = 228;
    run_script(&root, &tables, &worlds, SHAO_BOSS, "OnDeath", &mut other).unwrap();
    assert_eq!(other.stats.tasks[&130], 40);
    other.world = 131;
    let rep_before = other.stats.repute();
    run_script(&root, &tables, &worlds, TANXI, "Uworld130_finish", &mut other).unwrap();
    assert_eq!(other.stats.tasks[&130], 245);
    assert!(other.stats.repute() > rep_before);
    assert_eq!(other.stats.have_magic(372), -1);
    assert_eq!(other.stats.have_magic(375), -1);
    assert_eq!(other.stats.have_magic(394), -1);
    let repute_after = other.stats.repute();
    let out = run_script(&root, &tables, &worlds, TANXI, "main", &mut other).unwrap();
    assert!(!matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld130_finish"));
    assert_eq!(other.stats.tasks[&130], 245);
    assert_eq!(other.stats.repute(), repute_after);
}
