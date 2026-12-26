//! Kiểm thử qua Lua VM cho Côn Lôn (#569): nhiệm vụ cấp 30 (`item 111`,
//! vá `GetItemCount("Dạ Minh Châu")` → `GetItemCount(111)`), và nhiệm vụ cấp 40
//! (tiểu đầu mục → thủ lĩnh rơi chìa `212` → rương trao kiếm `9`, mất chìa/kiếm).

use super::*;

const ZHU_QUE: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_朱缺.lua";
const SNOW_LEOPARD: &str = r"\script\西北北区\药王谷\雪豹洞一层\npc\战斗_kll30_雪豹.lua";
const QING_LIANZI: &str = r"\script\西北北区\昆仑派\紫微殿\npc\路人_青莲子.lua";
const BANDIT_SUB: &str = r"\script\西北北区\昆仑派\见性峰山洞\npc\战斗_kll40_山贼小头目.lua";
const BANDIT_BOSS: &str = r"\script\西北北区\昆仑派\见性峰山洞\npc\战斗_kll40_山贼首领.lua";
const CHEST: &str = r"\script\西北北区\昆仑派\见性峰山洞\obj\捡拾_kll40_宝箱.lua";

fn kunlun_player(tables: &PlayerTables, level: i32, task9: i32, world: i32) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 4; // Hệ Thổ
    stats.level = level;
    stats.faction = "kunlun".into();
    stats.camp = 3;
    stats.cur_camp = 3;
    stats.tasks.insert(9, task9);
    ScriptPlayerView {
        name: "Kunlun3040Tester".into(),
        team: Default::default(),
        world,
        x: 0,
        y: 0,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_level30_and_level40_quests_full_lua_vm_flow() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();

    // --- Chặn sai phái / sai cấp / sai bước ở cấp 30 ---
    let mut wrong_faction = kunlun_player(&tables, 30, 30 * 256, 131);
    wrong_faction.stats.faction = "wudang".into();
    let out = run_script(&root, &tables, &empty, ZHU_QUE, "main", &mut wrong_faction).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    let mut low = kunlun_player(&tables, 29, 30 * 256, 131);
    let out = run_script(&root, &tables, &empty, ZHU_QUE, "main", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // --- Nhiệm vụ cấp 30: nhận -> rơi đủ 3 item 111 (dừng ở 3) -> thiếu không trả -> trả đủ ---
    let mut p = kunlun_player(&tables, 30, 30 * 256, 131);
    let out = run_script(&root, &tables, &empty, ZHU_QUE, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &empty, ZHU_QUE, "L30_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(30 * 256 + 10));

    // Đánh Tuyết Báo ở map 145: rớt tối đa 3 viên Dạ Minh Châu (111).
    p.world = 145;
    for _ in 0..80 {
        run_script(&root, &tables, &empty, SNOW_LEOPARD, "OnDeath", &mut p).unwrap();
    }
    assert_eq!(p.stats.event_items.get("111").copied(), Some(3));

    // Thiếu số lượng (2 viên) -> Chu Khuyết không hoàn thành nhiệm vụ.
    p.world = 131;
    p.stats.event_items.insert("111".into(), 2);
    let out = run_script(&root, &tables, &empty, ZHU_QUE, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(30 * 256 + 10));
    assert_eq!(p.stats.event_items.get("111").copied(), Some(2));

    // Đủ 3 viên -> xóa hết 111, task 9 = 40*256, rank = 22, cấp 172/173/178/393.
    p.stats.event_items.insert("111".into(), 3);
    run_script(&root, &tables, &empty, ZHU_QUE, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("111").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(40 * 256));
    assert_eq!(p.stats.rank, 22);
    for skill in [172, 173, 178, 393] {
        assert!(p.stats.have_magic(skill) >= 0, "thiếu skill cấp 30 {skill}");
    }

    // Chặn trả lặp cấp 30.
    p.stats.event_items.insert("111".into(), 3);
    run_script(&root, &tables, &empty, ZHU_QUE, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("111").copied(), Some(3));
    p.stats.event_items.remove("111");

    // --- Chặn sai cấp / sai bước ở cấp 40 ---
    p.world = 139;
    p.stats.level = 39;
    let out = run_script(&root, &tables, &empty, QING_LIANZI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));

    // --- Nhiệm vụ cấp 40: nhận -> tiểu đầu mục -> thủ lĩnh (chìa 212) -> rương (kiếm 9) ---
    p.stats.level = 40;
    let out = run_script(&root, &tables, &empty, QING_LIANZI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &empty, QING_LIANZI, "L40_get_yes", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(40 * 256 + 10));

    // Đánh thủ lĩnh TRƯỚC tiểu đầu mục -> không rơi chìa 212.
    p.world = 135;
    for _ in 0..50 {
        run_script(&root, &tables, &empty, BANDIT_BOSS, "OnDeath", &mut p).unwrap();
    }
    assert_eq!(p.stats.event_items.get("212").copied().unwrap_or(0), 0);

    // Mở rương khi chưa có chìa -> bị khóa.
    let out = run_script(&root, &tables, &empty, CHEST, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(p.stats.event_items.get("9").copied().unwrap_or(0), 0);

    // Đánh tiểu đầu mục: 40*256+10 -> 40*256+20.
    run_script(&root, &tables, &empty, BANDIT_SUB, "OnDeath", &mut p).unwrap();
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(40 * 256 + 20));

    // Đánh thủ lĩnh (30% rơi chìa 212).
    for _ in 0..80 {
        run_script(&root, &tables, &empty, BANDIT_BOSS, "OnDeath", &mut p).unwrap();
        if p.stats.event_items.get("212").copied().unwrap_or(0) == 1 {
            break;
        }
    }
    assert_eq!(p.stats.event_items.get("212").copied(), Some(1));

    // Giả lập mất chìa 212 -> đánh lại thủ lĩnh vẫn rơi lại được.
    p.stats.event_items.remove("212");
    for _ in 0..80 {
        run_script(&root, &tables, &empty, BANDIT_BOSS, "OnDeath", &mut p).unwrap();
        if p.stats.event_items.get("212").copied().unwrap_or(0) == 1 {
            break;
        }
    }
    assert_eq!(p.stats.event_items.get("212").copied(), Some(1));

    // Mở rương: xóa chìa 212, nhận Huyết Hồn Thần Kiếm (item 9).
    run_script(&root, &tables, &empty, CHEST, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("212").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("9").copied(), Some(1));

    // Giả lập mất kiếm 9 -> đánh lại thủ lĩnh lấy chìa 212 rồi mở lại rương vẫn nhận lại được kiếm 9.
    p.stats.event_items.remove("9");
    for _ in 0..80 {
        run_script(&root, &tables, &empty, BANDIT_BOSS, "OnDeath", &mut p).unwrap();
        if p.stats.event_items.get("212").copied().unwrap_or(0) == 1 {
            break;
        }
    }
    assert_eq!(p.stats.event_items.get("212").copied(), Some(1));
    run_script(&root, &tables, &empty, CHEST, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("9").copied(), Some(1));

    // Trả Thanh Liên Tử: xóa 9, task 9 = 50*256, rank = 23, cấp 175/181.
    p.world = 139;
    let out = run_script(&root, &tables, &empty, QING_LIANZI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "L40_prise"));
    run_script(&root, &tables, &empty, QING_LIANZI, "L40_prise", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("9").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.tasks.get(&9).copied(), Some(50 * 256));
    assert_eq!(p.stats.rank, 23);
    for skill in [175, 181] {
        assert!(p.stats.have_magic(skill) >= 0, "thiếu skill cấp 40 {skill}");
    }

    // Chặn trả lặp cấp 40.
    p.stats.event_items.insert("9".into(), 1);
    let out = run_script(&root, &tables, &empty, QING_LIANZI, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(p.stats.event_items.get("9").copied(), Some(1));
}
