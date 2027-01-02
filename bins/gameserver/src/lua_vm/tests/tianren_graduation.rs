//! #574: Thiên Nhẫn xuất sư (5 đoản kiếm Biện Kinh + Thánh động 1-2) và trùng phản sư môn.
use super::*;

const TR09: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc09\trnpc09.lua";
const BLACKSMITH: &str = r"\script\中原北区\汴京\汴京\npc\汴京_铁匠1对话.lua";
const WIDOW: &str = r"\script\中原北区\汴京\汴京\npc\汴京_路人13张寡妇对话.lua";
const SCHOLAR: &str = r"\script\中原北区\汴京\汴京\npc\汴京_路人12孙秀才对话.lua";
const GAMBLER: &str = r"\script\中原北区\汴京\汴京\npc\汴京_赌徒1对话.lua";
const DONGMEI: &str = r"\script\中原北区\汴京\汴京\npc\汴京_路人14冬梅对话.lua";
const XIAOHAI: &str = r"\script\中原北区\汴京\汴京\npc\汴京_路人3小海对话.lua";
const BEGGAR: &str = r"\script\中原北区\汴京\汴京\npc\汴京_路人16乞丐对话.lua";

const TRAP_TO_SANCTUM1: &str = r"\script\中原北区\天忍教\天忍教室内3\trap\天忍教室内3to天忍教圣洞1.lua";
const TRAP_TO_SANCTUM2: &str = r"\script\中原北区\天忍教\天忍教圣洞1\trap\天忍教圣洞1to天忍教圣洞2.lua";
const SANCTUM1_BOSSES: [&str; 4] = [
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_1\trenemy06_1.lua",
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_2\trenemy06_2.lua",
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_3\trenemy06_3.lua",
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_4\trenemy06_4.lua",
];
const SANCTUM2_BOSS: &str = r"\script\中原北区\天忍教\天忍教圣洞2\npc\trenemy06_5\trenemy06_5.lua";
const SANCTUM2_CHEST: &str = r"\script\中原北区\天忍教\天忍教圣洞2\obj\trobj04.lua";

fn player(tables: &PlayerTables, level: i32, cash: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 3;
    stats.level = level;
    stats.faction = "tianren".into();
    stats.last_faction = 7;
    stats.camp = 2;
    stats.cur_camp = 2;
    stats.rank = 60;
    stats.cash = cash;
    stats.tasks.insert(4, 60 * 256);
    ScriptPlayerView {
        name: "Tianren574".into(),
        team: Default::default(),
        world: 49,
        x: 1749 * 32,
        y: 3081 * 32,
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
    let worlds = [(37, (0, 0)), (49, (0, 0)), (51, (0, 0)), (52, (0, 0))]
        .into_iter()
        .collect();
    run_script(root, tables, &worlds, script, entry, p)
        .unwrap_or_else(|e| panic!("{script}:{entry}: {e}"))
}

fn choose(
    root: &DataRoot,
    tables: &PlayerTables,
    p: &mut ScriptPlayerView,
    script: &str,
    callback: &str,
) -> ScriptOutcome {
    let out = step(root, tables, p, script, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == callback)),
        "{script}: {callback} phải có trong lựa chọn thật: {:?}",
        out.dialog
    );
    step(root, tables, p, script, callback)
}

fn follow(
    root: &DataRoot,
    tables: &PlayerTables,
    p: &mut ScriptPlayerView,
    script: &str,
    callback: &str,
) -> ScriptOutcome {
    let out = step(root, tables, p, script, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Talk { callback: ref cb, .. }) if cb == callback),
        "{script}: callback mong đợi {callback}, thực tế {:?}",
        out.dialog
    );
    step(root, tables, p, script, callback)
}

fn choose_say_label(
    root: &DataRoot,
    tables: &PlayerTables,
    p: &mut ScriptPlayerView,
    script: &str,
    label_part: &str,
) -> ScriptOutcome {
    let out = step(root, tables, p, script, "main");
    let cb = match out.dialog {
        Some(LuaDialog::Select { ref options, .. }) => options
            .iter()
            .find(|(lbl, _)| lbl.contains(label_part))
            .map(|(_, cb)| cb.clone())
            .unwrap_or_else(|| panic!("{script}: không thấy lựa chọn chứa '{label_part}': {options:?}")),
        other => panic!("{script}: mong đợi Select, thực tế: {other:?}"),
    };
    step(root, tables, p, script, &cb)
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn trnpc09_cleaned_of_post_shxt_hooks_and_blocks_under_lv50() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let source = root.read_text(TR09).expect("đọc trnpc09.lua");
    for banned in [
        "tbVNG_LY2011",
        "vt06_isactive",
        "lvl120skill_learn",
        "daiyitoushi_main",
    ] {
        assert!(!source.contains(banned), "trnpc09.lua vẫn còn {banned}");
    }

    // Chưa đủ cấp 50 không nhận được nhiệm vụ xuất sư; gọi thẳng vào common_talk().
    let mut low = player(&tables, 49, 0);
    let out = step(&root, &tables, &mut low, TR09, "main");
    assert!(
        matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()),
        "cấp 49 phải đi thẳng vào Talk trong common_talk(), thực tế: {:?}",
        out.dialog
    );
    assert_eq!(task(&low, 4), 60 * 256);

    // Đủ cấp 50 ở trạng thái 60*256 nhận nhiệm vụ -> 60*256+20.
    let mut ok = player(&tables, 50, 0);
    choose(&root, &tables, &mut ok, TR09, "L60_get_yes");
    assert_eq!(task(&ok, 4), 60 * 256 + 20);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_graduation_five_swords_byte_isolation_and_shaolin_preserved() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut p = player(&tables, 50, 660);
    choose(&root, &tables, &mut p, TR09, "L60_get_yes");
    assert_eq!(task(&p, 4), 60 * 256 + 20);

    // 1. Yểm Nhật (127, byte 1): Thợ rèn 1 (tiejiang_city -> #g_DailogBack(1)) -> 63 -> Trương quả phụ -> 64 -> Thợ rèn 1 -> 127.
    choose_say_label(&root, &tables, &mut p, BLACKSMITH, "nói giúp");
    assert_eq!((count(&p, 63), task(&p, 28) & 0xff), (1, 1));
    p.stats.remove_test_quest_item(63);
    step(&root, &tables, &mut p, BLACKSMITH, "main");
    assert_eq!(count(&p, 63), 1, "mất Ngân trâm 63 phải cấp lại");
    step(&root, &tables, &mut p, WIDOW, "main");
    assert_eq!((count(&p, 63), count(&p, 64), task(&p, 28) & 0xff), (0, 1, 2));
    p.stats.remove_test_quest_item(64);
    step(&root, &tables, &mut p, WIDOW, "main");
    assert_eq!(count(&p, 64), 1, "mất Hương nang 64 phải cấp lại");
    step(&root, &tables, &mut p, BLACKSMITH, "main");
    assert_eq!((count(&p, 64), count(&p, 127), task(&p, 28) & 0xff), (0, 1, 10));
    p.stats.remove_test_quest_item(127);
    step(&root, &tables, &mut p, BLACKSMITH, "main");
    assert_eq!(count(&p, 127), 1, "mất Yểm Nhật 127 phải cấp lại");

    // 2. Đoản Thủy (128, byte 2): 5 câu đố chữ (Q5 có hai lựa chọn nhãn "Liệu ").
    // Trả lời sai Q1 đặt byte 2 = 2 và lần nói chuyện sau bắt đầu lại từ Q1.
    choose(&root, &tables, &mut p, SCHOLAR, "no1");
    assert_eq!((task(&p, 28) >> 8) & 0xff, 2);
    let q1 = step(&root, &tables, &mut p, SCHOLAR, "main");
    assert!(matches!(q1.dialog, Some(LuaDialog::Select { .. })));
    let q2 = step(&root, &tables, &mut p, SCHOLAR, "L60_sub2_Q2");
    assert!(matches!(q2.dialog, Some(LuaDialog::Select { .. })));
    let q3 = step(&root, &tables, &mut p, SCHOLAR, "L60_sub2_Q3");
    assert!(matches!(q3.dialog, Some(LuaDialog::Select { .. })));
    let q4 = step(&root, &tables, &mut p, SCHOLAR, "L60_sub2_Q4");
    assert!(matches!(q4.dialog, Some(LuaDialog::Select { .. })));
    let q5 = step(&root, &tables, &mut p, SCHOLAR, "L60_sub2_Q5");
    if let Some(LuaDialog::Select { options, .. }) = q5.dialog {
        assert_eq!(
            options.iter().filter(|(label, _)| label.trim() == "Liệu").count(),
            2,
            "câu 5 phải có đúng 2 lựa chọn hiển thị 'Liệu': {options:?}"
        );
        assert_eq!(options[0].1, "L60_sub2_prise");
        assert_eq!(options[1].1, "no5");
    } else {
        panic!("câu 5 phải trả về LuaDialog::Select");
    }
    step(&root, &tables, &mut p, SCHOLAR, "L60_sub2_prise");
    assert_eq!((count(&p, 128), (task(&p, 28) >> 8) & 0xff), (1, 10));
    p.stats.remove_test_quest_item(128);
    step(&root, &tables, &mut p, SCHOLAR, "main");
    assert_eq!(count(&p, 128), 1, "mất Đoản Thủy 128 phải cấp lại");

    // 3. Chuyển Hồn (129): kiểm tra thiếu tiền rồi mua 500 lượng.
    let saved_cash = p.stats.cash;
    p.stats.cash = 499;
    follow(&root, &tables, &mut p, GAMBLER, "select");
    assert_eq!((count(&p, 129), p.stats.cash), (0, 499));
    p.stats.cash = saved_cash;
    follow(&root, &tables, &mut p, GAMBLER, "select");
    assert_eq!((count(&p, 129), p.stats.cash), (1, saved_cash - 500));

    // 4. Khứ Tà (130, byte 3): Đông Mai -> Tiểu Hải -> Đông Mai.
    choose(&root, &tables, &mut p, DONGMEI, "L60_sub3_yes");
    assert_eq!((task(&p, 28) >> 16) & 0xff, 2);
    step(&root, &tables, &mut p, XIAOHAI, "main");
    assert_eq!((task(&p, 28) >> 16) & 0xff, 4);
    step(&root, &tables, &mut p, DONGMEI, "main");
    assert_eq!((count(&p, 130), (task(&p, 28) >> 16) & 0xff), (1, 10));
    p.stats.remove_test_quest_item(130);
    step(&root, &tables, &mut p, DONGMEI, "main");
    assert_eq!(count(&p, 130), 1, "mất Khứ Tà 130 phải cấp lại");

    // 5. Diệt Hồn (131, byte 4): Ăn mày 16 (10 + 50 + 100 lượng, dư thiếu tiền).
    // Kiểm tra byte 1..3 giữ nguyên 10 sau mỗi bước trên byte 4.
    let cash_before_beggar = p.stats.cash; // 160
    p.stats.cash = 9;
    choose(&root, &tables, &mut p, BEGGAR, "yes1");
    assert_eq!((task(&p, 28) >> 24) & 0xff, 0);
    p.stats.cash = cash_before_beggar;
    choose(&root, &tables, &mut p, BEGGAR, "yes1");
    choose(&root, &tables, &mut p, BEGGAR, "yes2");
    choose(&root, &tables, &mut p, BEGGAR, "yes3");
    assert_eq!(p.stats.cash, cash_before_beggar - 160);
    assert_eq!(
        (
            count(&p, 131),
            task(&p, 28) & 0xff,
            (task(&p, 28) >> 8) & 0xff,
            (task(&p, 28) >> 16) & 0xff,
            (task(&p, 28) >> 24) & 0xff,
        ),
        (1, 10, 10, 10, 10)
    );
    p.stats.remove_test_quest_item(131);
    step(&root, &tables, &mut p, BEGGAR, "main");
    assert_eq!(count(&p, 131), 1, "mất Diệt Hồn 131 phải cấp lại");

    // 6. Nộp 5 đoản kiếm cho trnpc09: xóa 127..131, reset task 28 = 0, task 4 = 60*256+50.
    // Trước khi nộp, trap vào Thánh động 1 phải đẩy lùi về map 49 (SetPos(1749, 3081)).
    let blocked = step(&root, &tables, &mut p, TRAP_TO_SANCTUM1, "main");
    assert_eq!(blocked.warped, Some((49, 1749 * 32, 3081 * 32)));
    step(&root, &tables, &mut p, TR09, "main");
    for id in 127..=131 {
        assert_eq!(count(&p, id), 0, "item {id} phải bị thu sau khi nộp");
    }
    assert_eq!((task(&p, 28), task(&p, 4)), (0, 60 * 256 + 50));

    // 7. Bảo toàn nhánh ký danh Thiếu Lâm (task 38 byte 2) trên Ăn mày 16.
    let mut shaolin = player(&tables, 15, 0);
    shaolin.stats.faction = "".into();
    shaolin.stats.tasks.insert(4, 0);
    shaolin.stats.tasks.insert(38, 10 << 8);
    shaolin.stats.add_test_quest_item(121, 1);
    shaolin.stats.add_test_quest_item(122, 1);
    shaolin.stats.add_test_quest_item(218, 1);
    choose(&root, &tables, &mut shaolin, BEGGAR, "SLenroll_S4_yes");
    assert_eq!((task(&shaolin, 38) >> 8) & 0xff, 20);
    assert_eq!(count(&shaolin, 219), 1);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_graduation_sanctum_rejoin_and_free_departure() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut p = player(&tables, 60, 50_000);
    p.stats.tasks.insert(4, 60 * 256 + 50);

    // 1. Trap vào Thánh động 1: chặn người ngoài phái (đẩy về 49), cho đệ tử Thiên Nhẫn ở 60*256+50 vào map 51.
    let mut outsider = p.clone();
    outsider.stats.faction = "gaibang".into();
    assert_eq!(
        step(&root, &tables, &mut outsider, TRAP_TO_SANCTUM1, "main").warped,
        Some((49, 1749 * 32, 3081 * 32))
    );

    let enter1 = step(&root, &tables, &mut p, TRAP_TO_SANCTUM1, "main");
    assert_eq!(enter1.warped, Some((51, 1666 * 32, 3291 * 32)));
    assert_eq!(p.stats.fight_state, 1);

    // 2. Thánh động 1: chưa đủ 4 boss bị đẩy lùi trên map 51; diệt cả 4 boss bật bit 1..4 (task 28 == 15).
    for (idx, boss) in SANCTUM1_BOSSES.iter().enumerate() {
        assert_eq!(
            step(&root, &tables, &mut p, TRAP_TO_SANCTUM2, "main").warped,
            Some((51, 1767 * 32, 3186 * 32))
        );
        step(&root, &tables, &mut p, boss, "OnDeath");
        assert_eq!((task(&p, 28) >> idx) & 1, 1);
    }
    assert_eq!(task(&p, 28), 15);

    let enter2 = step(&root, &tables, &mut p, TRAP_TO_SANCTUM2, "main");
    assert_eq!(enter2.warped, Some((52, 1729 * 32, 3225 * 32)));
    assert_eq!((task(&p, 4), task(&p, 28)), (60 * 256 + 70, 0));
    // Có thể vào lại tầng 2 khi đã ở >= 60*256+70.
    let reenter2 = step(&root, &tables, &mut p, TRAP_TO_SANCTUM2, "main");
    assert_eq!(reenter2.warped, Some((52, 1729 * 32, 3225 * 32)));

    // 3. Thánh động 2: chưa có chìa 102 không mở được rương; diệt boss lấy 102 -> mở rương lấy 132.
    step(&root, &tables, &mut p, SANCTUM2_CHEST, "main");
    assert_eq!(count(&p, 132), 0);
    step(&root, &tables, &mut p, SANCTUM2_BOSS, "OnDeath");
    assert_eq!(count(&p, 102), 1);
    step(&root, &tables, &mut p, SANCTUM2_CHEST, "main");
    assert_eq!((count(&p, 102), count(&p, 132)), (0, 1));

    // 4. Trả sách da dê 132 cho Hoàn Nhan Hồng Liệt: xuất sư +120 danh vọng, 70*256, rank 71, camp 4, last_faction=7.
    let rep_before = p.stats.repute();
    follow(&root, &tables, &mut p, TR09, "L60_prise");
    assert_eq!(count(&p, 132), 0);
    assert_eq!(p.stats.repute(), rep_before + 120);
    assert_eq!(
        (
            task(&p, 28),
            task(&p, 4),
            p.stats.rank,
            p.stats.camp,
            p.stats.cur_camp,
            p.stats.last_faction,
        ),
        (0, 70 * 256, 71, 4, 4, 7)
    );
    assert_eq!(p.stats.faction, "");

    // 5. Trùng phản sư môn: kiểm tra chặn < 60, chặn task 8 >= 5*256, chặn thiếu 50.000 lượng.
    let mut too_low = p.clone();
    too_low.stats.level = 59;
    let out_low = step(&root, &tables, &mut too_low, TR09, "main");
    assert!(matches!(out_low.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback != "return_sele"));

    // oldentence() tự sửa task 8 trong [5*256, 10*256) về 0; còn task 8 >= 10*256 bị chặn trùng phản ở common_talk().
    let mut legacy_task8 = p.clone();
    legacy_task8.stats.tasks.insert(8, 5 * 256);
    let out_legacy = step(&root, &tables, &mut legacy_task8, TR09, "main");
    assert!(matches!(out_legacy.dialog, Some(LuaDialog::Select { ref options, .. }) if options.is_empty()));
    assert_eq!(task(&legacy_task8, 8), 0);

    let mut defecting = p.clone();
    defecting.stats.tasks.insert(8, 10 * 256);
    let out_def = step(&root, &tables, &mut defecting, TR09, "main");
    assert!(matches!(out_def.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback != "return_sele"));

    follow(&root, &tables, &mut p, TR09, "return_sele");
    step(&root, &tables, &mut p, TR09, "return_yes");
    assert_eq!(task(&p, 4), 70 * 256 + 20);

    p.stats.cash = 49_999;
    choose(&root, &tables, &mut p, TR09, "return_complete");
    assert_eq!((task(&p, 4), p.stats.cash), (70 * 256 + 20, 49_999));

    p.stats.cash = 50_000;
    choose(&root, &tables, &mut p, TR09, "return_complete");
    assert_eq!(
        (
            task(&p, 4),
            p.stats.cash,
            p.stats.camp,
            p.stats.cur_camp,
            p.stats.rank,
            p.stats.last_faction,
        ),
        (80 * 256, 0, 2, 2, 81, 7)
    );
    assert_eq!(p.stats.faction, "tianren");
    for id in [142, 148, 150] {
        assert!(p.stats.have_magic(id) >= 0, "trùng phản phải cấp skill {id}");
    }
    for id in [715, 1075, 1076] {
        assert_eq!(p.stats.have_magic(id), -1, "không cấp skill hậu SHXT {id}");
    }

    // 6. Hạ sơn tự do (goff_yes -> 70*256, camp 4) và quay lại lần nữa.
    choose(&root, &tables, &mut p, TR09, "goff_yes");
    assert_eq!((task(&p, 4), p.stats.camp, p.stats.cur_camp, p.stats.last_faction), (70 * 256, 4, 4, 7));
    assert_eq!(p.stats.faction, "");

    p.stats.cash = 50_000;
    follow(&root, &tables, &mut p, TR09, "return_sele");
    step(&root, &tables, &mut p, TR09, "return_yes");
    choose(&root, &tables, &mut p, TR09, "return_complete");
    assert_eq!((task(&p, 4), p.stats.camp, p.stats.rank), (80 * 256, 2, 81));
    assert_eq!(p.stats.faction, "tianren");
}
