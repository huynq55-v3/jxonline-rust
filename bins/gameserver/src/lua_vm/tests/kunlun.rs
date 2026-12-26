//! Kiểm thử qua Lua VM cho Côn Lôn (#563): nhập môn ở cấp cao, `add_kl` chuẩn SHXT
//! (giữ `630`, bỏ `717/1080/1081`), nhiệm vụ cấp 10 (`112..116`, giữ nhánh `task 132` và
//! `75/53`) và nhiệm vụ cấp 20 (`item 7`, không xung đột `task 130`).

use super::*;

const RECRUITER: &str = r"\script\global\各派接引弟子\昆仑接引弟子.lua";
const SKILLS_TABLE: &str = r"\script\global\skills_table.lua";
const XIAOHAN: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_小寒.lua";
const KLL10_MOB: &str = r"\script\西北北区\药王谷\药王谷\npc\战斗_kll10_动物.lua";
const TANXI: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_叹息老人.lua";
const KLL20_MOB: &str = r"\script\西北北区\药王谷\药王洞一层\npc\战斗_kll20_土匪.lua";

fn earth_player(tables: &PlayerTables, level: i32, world: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 4; // Hệ Thổ
    stats.level = level;
    stats.camp = 0;
    stats.cur_camp = 0;
    ScriptPlayerView {
        name: "KunlunTester".into(),
        team: Default::default(),
        world,
        x: 0,
        y: 0,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_enroll_high_level_only_grants_169_179_and_advances_uworld1000() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);

    // Kiểm tra điều kiện cấp < 10 không cho nhập môn.
    let mut low = earth_player(&tables, 9, 53);
    let out = run_script(&root, &tables, &HashMap::new(), RECRUITER, "enroll_select", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(low.stats.faction, "");

    // Kiểm tra sai hệ không hiện nút gia nhập.
    let mut wrong_series = earth_player(&tables, 20, 53);
    wrong_series.stats.series = 0;
    let out = run_script(&root, &tables, &HashMap::new(), RECRUITER, "enroll_select", &mut wrong_series).unwrap();
    assert!(out.dialog.is_none());

    // Nhập môn ở cấp 90 với Uworld1000 = 240 và 250 đều chuyển 260, chỉ cấp 169 và 179.
    for uworld1000 in [240, 250] {
        let mut p = earth_player(&tables, 90, 53);
        p.stats.tasks.insert(1000, uworld1000);
        let initial: Vec<u16> = p.stats.skills.iter().map(|s| s.id).collect();
        let out = run_script(&root, &tables, &HashMap::new(), RECRUITER, "enroll_select", &mut p).unwrap();
        assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));

        run_script(&root, &tables, &HashMap::new(), RECRUITER, "go", &mut p).unwrap();
        assert_eq!(p.stats.tasks.get(&9).copied(), Some(10 * 256));
        assert_eq!(p.stats.faction, "kunlun");
        assert_eq!(p.stats.camp, 3);
        assert_eq!(p.stats.cur_camp, 3);
        assert_eq!(p.stats.rank, 19);
        assert_eq!(p.stats.rev_pos, (131, 57));
        assert_eq!(p.stats.last_faction, 9);
        assert_eq!(p.stats.tasks.get(&1000).copied(), Some(260));

        let mut new_skills: Vec<u16> = p
            .stats
            .skills
            .iter()
            .map(|s| s.id)
            .filter(|id| !initial.contains(id))
            .collect();
        new_skills.sort();
        assert_eq!(new_skills, vec![169, 179]);
    }

    // kl_check_yes() đã được vô hiệu hóa, không ghi đè task 1 (Nga My).
    let mut p = earth_player(&tables, 50, 131);
    p.stats.tasks.insert(1, 0);
    run_script(&root, &tables, &HashMap::new(), RECRUITER, "kl_check_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&1).copied(), Some(0));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_add_kl_keeps_630_and_removes_post_shxt_skills() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);

    let mut p70 = earth_player(&tables, 70, 131);
    p70.stats.faction = "kunlun".into();
    run_script_with_arg(&root, &tables, &HashMap::new(), SKILLS_TABLE, "add_kl", 70, &mut p70).unwrap();
    assert!(p70.stats.have_magic(630) >= 0, "add_kl(70) phải giữ 630 Huyền Thiên Vô Cực");

    let mut p90 = earth_player(&tables, 90, 131);
    p90.stats.faction = "kunlun".into();
    run_script_with_arg(&root, &tables, &HashMap::new(), SKILLS_TABLE, "add_kl", 90, &mut p90).unwrap();
    for kept in [169, 179, 167, 168, 171, 392, 174, 172, 173, 178, 393, 175, 181, 90, 176, 182, 275, 630, 372, 375, 394] {
        assert!(p90.stats.have_magic(kept) >= 0, "add_kl(90) thiếu skill SHXT {kept}");
    }
    for removed in [717, 1080, 1081] {
        assert_eq!(p90.stats.have_magic(removed), -1, "add_kl(90) không được cấp {removed}");
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_level10_and_level20_quests_full_lua_vm_flow() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);

    // --- Cấp 10: sai cấp / sai phái ---
    let mut wrong = earth_player(&tables, 15, 131);
    wrong.stats.faction = "wudang".into();
    wrong.stats.tasks.insert(9, 10 * 256);
    let out = run_script(&root, &tables, &HashMap::new(), XIAOHAN, "main", &mut wrong).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { callback, .. }) if callback.is_empty()));

    let mut low = earth_player(&tables, 9, 131);
    low.stats.faction = "kunlun".into();
    low.stats.tasks.insert(9, 10 * 256);
    let out = run_script(&root, &tables, &HashMap::new(), XIAOHAN, "main", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // --- Cấp 10: nhận -> thiếu 1 món -> đủ 5 món (112..116) -> trả -> chặn trả lặp ---
    let mut p = earth_player(&tables, 10, 131);
    p.stats.faction = "kunlun".into();
    p.stats.camp = 3;
    p.stats.cur_camp = 3;
    p.stats.tasks.insert(9, 10 * 256);
    p.stats.learn_magic(169, 1);
    p.stats.learn_magic(179, 1);

    let out = run_script(&root, &tables, &HashMap::new(), XIAOHAN, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &HashMap::new(), XIAOHAN, "L10_get_talk", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(10 * 256 + 10));

    // Đánh quái Dược Vương Cốc (140) nhận lần lượt 112..115, sau đó 116 (50%).
    p.world = 140;
    for id in ["112", "113", "114", "115"] {
        run_script(&root, &tables, &HashMap::new(), KLL10_MOB, "OnDeath", &mut p).unwrap();
        assert_eq!(p.stats.event_items.get(id).copied(), Some(1), "thiếu dược liệu {id}");
    }
    // Thiếu 116 chưa cho trả.
    let out = run_script(&root, &tables, &HashMap::new(), XIAOHAN, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { callback, .. }) if callback.is_empty()));
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(10 * 256 + 10));

    // Tiếp tục đánh tới khi rớt 116.
    for _ in 0..100 {
        if p.stats.event_items.get("116").copied().unwrap_or(0) > 0 {
            break;
        }
        run_script(&root, &tables, &HashMap::new(), KLL10_MOB, "OnDeath", &mut p).unwrap();
    }
    assert!(p.stats.event_items.get("116").copied().unwrap_or(0) >= 1, "không rớt Linh Chi 116");

    // Bảo toàn nhánh task 132 và nhánh task 75/53 trong 战斗_kll10_动物.lua.
    let mut city_q = earth_player(&tables, 30, 140);
    city_q.stats.tasks.insert(132, 10);
    run_script(&root, &tables, &HashMap::new(), KLL10_MOB, "OnDeath", &mut city_q).unwrap();
    assert_eq!(city_q.stats.event_items.get("112").copied(), Some(1));

    let mut qqth = earth_player(&tables, 30, 140);
    qqth.stats.tasks.insert(75, 10);
    qqth.stats.tasks.insert(53, 10);
    for _ in 0..100 {
        if qqth.stats.event_items.get("112").copied().unwrap_or(0) > 0 {
            break;
        }
        run_script(&root, &tables, &HashMap::new(), KLL10_MOB, "OnDeath", &mut qqth).unwrap();
    }
    assert!(qqth.stats.event_items.get("112").copied().unwrap_or(0) >= 1);

    // Trả Tiểu Hàn: xóa 112..116, lên 20*256, rank 20, cấp 167/168/171/392.
    p.world = 131;
    run_script(&root, &tables, &HashMap::new(), XIAOHAN, "main", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(20 * 256));
    assert_eq!(p.stats.rank, 20);
    for id in ["112", "113", "114", "115", "116"] {
        assert_eq!(p.stats.event_items.get(id).copied().unwrap_or(0), 0, "chưa xóa {id}");
    }
    for sid in [167, 168, 171, 392] {
        assert!(p.stats.have_magic(sid) >= 0, "thiếu skill cấp 10 {sid}");
    }
    // Chặn trả lặp.
    let out = run_script(&root, &tables, &HashMap::new(), XIAOHAN, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { callback, .. }) if callback.is_empty()));

    // --- Cấp 20: sai cấp (< 20) chưa nhận được ---
    p.stats.level = 19;
    let out = run_script(&root, &tables, &HashMap::new(), TANXI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { callback, .. }) if callback.is_empty()));

    // Nhận ở cấp 20 -> 20*256+10.
    p.stats.level = 20;
    let out = run_script(&root, &tables, &HashMap::new(), TANXI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L20_get"));
    run_script(&root, &tables, &HashMap::new(), TANXI, "L20_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(20 * 256 + 10));

    // Đánh Thổ Phỉ ở map 141 lấy item 7 (60%).
    p.world = 141;
    for _ in 0..100 {
        if p.stats.event_items.get("7").copied().unwrap_or(0) > 0 {
            break;
        }
        run_script(&root, &tables, &HashMap::new(), KLL20_MOB, "OnDeath", &mut p).unwrap();
    }
    assert_eq!(p.stats.event_items.get("7").copied(), Some(1));

    // Trả Thán Tức Lão Nhân: xóa item 7, lên 30*256, rank 21, cấp 174; không đổi task 130.
    p.world = 131;
    p.stats.tasks.insert(130, 0);
    let out = run_script(&root, &tables, &HashMap::new(), TANXI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L20_prise"));
    run_script(&root, &tables, &HashMap::new(), TANXI, "L20_prise", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("7").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(30 * 256));
    assert_eq!(p.stats.rank, 21);
    assert!(p.stats.have_magic(174) >= 0, "thiếu skill cấp 20 (174)");
    assert_eq!(p.stats.tasks.get(&130).copied(), Some(0), "không được chạm task 130");
}
