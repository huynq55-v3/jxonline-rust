//! #576: Nhiệm vụ cấp 90 Thiên Vương (`task 121` — Bi Luyến Mộ Tuyết) và hai nhánh thưởng `255`/`245`.
use super::*;

const ZHANG_XIAOQUAN: &str = r"\script\江南区\临安\临安\npc\路人_张小泉.lua";
const HE_MUXUE: &str = r"\script\西南南区\翠烟门\百花厅\npc\路人_何暮雪.lua";
const TWNPC03: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc03\twnpc03.lua";
const QIU_YING: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_丘英.lua";

fn player(tables: &PlayerTables, level: i32, repute: i32, task3: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 0;
    stats.level = level;
    stats.add_repute(repute);
    stats.faction = "".into();
    stats.last_faction = 1;
    stats.camp = 4;
    stats.cur_camp = 4;
    stats.tasks.insert(3, task3);
    // Byte 1 của task 38 = 127 (đã ký danh Thiên Vương).
    stats.tasks.insert(38, 127);
    ScriptPlayerView {
        name: "Tianwang576".into(),
        team: Default::default(),
        world: 176,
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
    let worlds = [(59, (0, 0)), (131, (0, 0)), (155, (0, 0)), (176, (0, 0))]
        .into_iter()
        .collect();
    run_script(root, tables, &worlds, script, entry, p)
        .unwrap_or_else(|e| panic!("{script}:{entry}: {e}"))
}

fn follow(
    root: &DataRoot,
    tables: &PlayerTables,
    p: &mut ScriptPlayerView,
    script: &str,
    expected_cb: &str,
) -> ScriptOutcome {
    let out = step(root, tables, p, script, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == expected_cb),
        "{script}: callback mong đợi '{expected_cb}', thực tế: {:?}",
        out.dialog
    );
    step(root, tables, p, script, expected_cb)
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_90_scripts_cleaned_and_gates_enforced() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);

    let twnpc03_src = root.read_text(TWNPC03).expect("đọc twnpc03.lua");
    assert!(!twnpc03_src.contains("<<ẻ´ãưềở>>"));
    assert!(!twnpc03_src.contains("EventSys"));
    for path in [HE_MUXUE, QIU_YING] {
        let src = root.read_text(path).expect("đọc NPC liên phái");
        assert!(!src.contains("allbrother_0801"), "{path} vẫn còn allbrother_0801");
    }

    // 1. Chặn cấp < 90.
    let mut lv89 = player(&tables, 89, 300, 70 * 256);
    let out = step(&root, &tables, &mut lv89, ZHANG_XIAOQUAN, "main");
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(task(&lv89, 121), 0);

    // 2. Chặn danh vọng < 240 (GetReputeLevel < 5).
    let mut low_rep = player(&tables, 90, 239, 70 * 256);
    let out = step(&root, &tables, &mut low_rep, ZHANG_XIAOQUAN, "main");
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(task(&low_rep, 121), 0);

    // 3. Chặn chưa ký danh Thiên Vương (task 38 byte 1 != 127).
    let mut no_disciple = player(&tables, 90, 240, 70 * 256);
    no_disciple.stats.tasks.insert(38, 126);
    let out = step(&root, &tables, &mut no_disciple, ZHANG_XIAOQUAN, "main");
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(task(&no_disciple, 121), 0);

    // 4. Chặn khi đang ở trong phái Thiên Vương.
    let mut in_sect = player(&tables, 90, 240, 70 * 256);
    in_sect.stats.faction = "tianwang".into();
    let out = step(&root, &tables, &mut in_sect, ZHANG_XIAOQUAN, "main");
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(task(&in_sect, 121), 0);

    // 5. Chặn bạch danh (camp == 0 && task 75 < 255).
    let mut white_name = player(&tables, 90, 240, 0);
    white_name.stats.camp = 0;
    white_name.stats.cur_camp = 0;
    white_name.stats.tasks.insert(75, 0);
    let gate = follow(&root, &tables, &mut white_name, ZHANG_XIAOQUAN, "Uworld121_get");
    assert!(matches!(gate.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(task(&white_name, 121), 0);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_90_full_flow_lost_items_and_both_reward_branches() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);

    // A. Nhánh xuất sư Thiên Vương (task 3 = 70*256 -> task 121 = 255, cấp 322/323/325 lv 1).
    let mut p = player(&tables, 90, 240, 70 * 256);
    let sel = follow(&root, &tables, &mut p, ZHANG_XIAOQUAN, "Uworld121_get");
    assert!(matches!(
        sel.dialog,
        Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == "Uworld121_getjd")
    ));
    step(&root, &tables, &mut p, ZHANG_XIAOQUAN, "Uworld121_getjd");
    assert_eq!((task(&p, 121), count(&p, 373)), (10, 1));

    // Mất kéo 373 -> Trương Tiểu Tuyền cấp lại.
    p.stats.remove_test_quest_item(373);
    step(&root, &tables, &mut p, ZHANG_XIAOQUAN, "main");
    assert_eq!(count(&p, 373), 1);

    // Hà Mộ Tuyết (155): thu 373, trao búi tóc 10, task 121 = 20.
    follow(&root, &tables, &mut p, HE_MUXUE, "Uworld121_lose");
    assert_eq!((task(&p, 121), count(&p, 373), count(&p, 10)), (20, 0, 1));
    p.stats.remove_test_quest_item(10);
    step(&root, &tables, &mut p, HE_MUXUE, "main");
    assert_eq!(count(&p, 10), 1, "mất búi tóc 10 phải cấp lại");

    // Dương Hồ (59) chặn nếu đang trong phái Thiên Vương, ngoài phái thì thu 10 -> task 121 = 30.
    p.stats.faction = "tianwang".into();
    let blocked_yh = step(&root, &tables, &mut p, TWNPC03, "main");
    assert!(matches!(blocked_yh.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(task(&p, 121), 20);
    p.stats.faction.clear();

    follow(&root, &tables, &mut p, TWNPC03, "Uworld121_yanghu");
    assert_eq!((task(&p, 121), count(&p, 10)), (30, 0));

    // Hà Mộ Tuyết -> trao khăn thêu 376, task 121 = 40 (mất 376 cấp lại).
    let step4 = follow(&root, &tables, &mut p, HE_MUXUE, "Uworld121_Step4");
    assert!(matches!(
        step4.dialog,
        Some(LuaDialog::Talk { ref callback, .. }) if callback == "Uworld121_sijin"
    ));
    step(&root, &tables, &mut p, HE_MUXUE, "Uworld121_sijin");
    assert_eq!((task(&p, 121), count(&p, 376)), (40, 1));
    p.stats.remove_test_quest_item(376);
    step(&root, &tables, &mut p, HE_MUXUE, "main");
    assert_eq!(count(&p, 376), 1, "mất khăn thêu 376 phải cấp lại");

    // Khâu Anh (131): thu 376, task 121 = 50.
    follow(&root, &tables, &mut p, QIU_YING, "Uworld121_qiuying");
    assert_eq!((task(&p, 121), count(&p, 376)), (50, 0));

    // Dương Hồ trả thưởng nhánh 255.
    let rep_before = p.stats.repute();
    let reward = follow(&root, &tables, &mut p, TWNPC03, "Uworld121_yanghu2");
    assert_eq!(task(&p, 121), 255);
    assert!(p.stats.repute() > rep_before);
    assert!(
        reward.messages.iter().any(|m| m.contains(" điểm.") && !m.contains("<<ẻ´ãưềở>>")),
        "thông báo danh vọng phải sửa đúng: {:?}",
        reward.messages
    );
    for id in [322, 323, 325] {
        assert_eq!(p.stats.have_magic(id), 1, "nhánh 255 phải cấp skill {id} lv 1");
    }
    for id in [708, 1058, 1059, 1060] {
        assert_eq!(p.stats.have_magic(id), -1, "không cấp skill hậu SHXT {id}");
    }
    // Chặn nhận thưởng lặp.
    let repeat_msg = step(&root, &tables, &mut p, TWNPC03, "main");
    assert!(matches!(repeat_msg.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    let repeat_start = step(&root, &tables, &mut p, ZHANG_XIAOQUAN, "main");
    assert!(matches!(repeat_start.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));

    // B. Nhánh phái khác / phản sư (task 3 = 75*256 -> task 121 = 245, chỉ danh vọng, không cấp skill).
    let mut other = player(&tables, 90, 240, 75 * 256);
    other.stats.faction = "gaibang".into();
    other.stats.tasks.insert(121, 50);
    let rep2 = other.stats.repute();
    follow(&root, &tables, &mut other, TWNPC03, "Uworld121_yanghu2");
    assert_eq!(task(&other, 121), 245);
    assert!(other.stats.repute() > rep2);
    for id in [322, 323, 325, 708, 1058, 1059, 1060] {
        assert_eq!(other.stats.have_magic(id), -1, "nhánh 245 không cấp skill {id}");
    }
    let repeat_other = step(&root, &tables, &mut other, ZHANG_XIAOQUAN, "main");
    assert!(matches!(repeat_other.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_90_preserves_cuiyan_level30_branch_on_he_muxue() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut cy = player(&tables, 30, 0, 0);
    cy.stats.series = 2;
    cy.stats.faction = "cuiyan".into();
    cy.stats.tasks.insert(6, 30 * 256);

    let sel = follow(&root, &tables, &mut cy, HE_MUXUE, "L30_get");
    assert!(matches!(
        sel.dialog,
        Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == "L30_get_yes")
    ));
    step(&root, &tables, &mut cy, HE_MUXUE, "L30_get_yes");
    assert_eq!(task(&cy, 6), 30 * 256 + 10);

    cy.stats.tasks.insert(6, 30 * 256 + 40);
    cy.stats.add_test_quest_item(2, 1);
    cy.stats.add_test_quest_item(3, 1);
    cy.stats.add_test_quest_item(4, 1);
    step(&root, &tables, &mut cy, HE_MUXUE, "main");
    assert_eq!((task(&cy, 6), cy.stats.rank), (40 * 256, 34));
    for id in [2, 3, 4] {
        assert_eq!(count(&cy, id), 0);
    }
}
