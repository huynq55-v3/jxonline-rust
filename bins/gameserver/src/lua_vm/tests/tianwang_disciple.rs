//! Kiểm thử qua Lua VM cho Thiên Vương (#566): Ký danh đệ tử (`task 38` byte 1),
//! bộ đếm 1 giờ (`SetTimer`/`GetTimerId`/`GetRestSec`/`StopTimer` + `tw_ontime.lua`),
//! nhánh fallback hết giờ, cấp lại `item 90`, cách ly byte 1/byte 2 (Thiếu Lâm),
//! và 3 NPC cửa hàng Thiên Vương.

use super::*;

const TWNPC01: &str = r"\script\两湖区\天王帮\天王帮\npc\twnpc01\twnpc01.lua";
const WINE_BOSS: &str = r"\script\两湖区\巴陵县\npc\巴陵县_酒店老板对话.lua";
const TW_ONTIME: &str = r"\script\两湖区\巴陵县\npc\tw_ontime.lua";
const TWOBJ02: &str = r"\script\两湖区\武陵山\武陵山\obj\twobj02.lua";
const TWOBJ03: &str = r"\script\两湖区\武陵山\武陵山\obj\twobj03.lua";
const TWOBJ04: &str = r"\script\两湖区\武陵山\武陵山\obj\twobj04.lua";
const SHOPS: [(&str, i32); 3] = [
    (r"\script\两湖区\天王帮\天王帮\npc\天王帮_卖兵器的对话.lua", 57),
    (r"\script\两湖区\天王帮\天王帮\npc\天王帮_卖药的对话.lua", 59),
    (r"\script\两湖区\天王帮\天王帮\npc\天王帮_卖装备的对话.lua", 58),
];
const ONE_HOUR_FRAMES: u64 = 1 * 600 * 18; // 1 * CTime * FramePerSec = 10800

fn outsider(tables: &PlayerTables, level: i32, shaolin_byte: u8) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 0;
    stats.level = level;
    stats.faction = "".into();
    // byte 1 = ký danh Thiên Vương (0), byte 2 = ký danh Thiếu Lâm
    stats.tasks.insert(38, i32::from(shaolin_byte) << 8);
    ScriptPlayerView {
        name: "TWDiscipleTester".into(),
        team: Default::default(),
        world: 59,
        x: 0,
        y: 0,
        stats,
    }
}

fn byte1(v: i32) -> u8 {
    (v & 0xff) as u8
}
fn byte2(v: i32) -> u8 {
    ((v >> 8) & 0xff) as u8
}

fn assert_talk_contains(out: &ScriptOutcome, needle: &str) {
    match &out.dialog {
        Some(LuaDialog::Talk { pages, .. }) => {
            assert!(
                pages.iter().any(|p| p.contains(needle)),
                "không tìm thấy {needle:?} trong {pages:?}"
            );
        }
        other => panic!("kỳ vọng Talk chứa {needle:?}, nhận {other:?}"),
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_disciple_full_flow_timer_and_byte_isolation() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();

    // Chặn người cấp < 10 và đệ tử đang ở Thiên Vương.
    let mut low = outsider(&tables, 9, 0x55);
    let out = run_script(&root, &tables, &empty, TWNPC01, "main", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(byte1(low.stats.tasks.get(&38).copied().unwrap_or(0)), 0);

    let mut member = outsider(&tables, 15, 0x55);
    member.stats.faction = "tianwang".into();
    let out = run_script(&root, &tables, &empty, TWNPC01, "main", &mut member).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(byte1(member.stats.tasks.get(&38).copied().unwrap_or(0)), 0);

    // --- Luồng đầy đủ với byte 2 (Thiếu Lâm) = 0x55 ---
    let mut p = outsider(&tables, 15, 0x55);

    // 3 cửa hàng từ chối trước khi byte 1 == 127.
    for (shop, _) in SHOPS {
        let out = run_script(&root, &tables, &empty, shop, "main", &mut p).unwrap();
        assert!(out.open_shop.is_none());
        assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })), "{shop} phải từ chối người ngoài");
    }

    // 1. Nhận nhiệm vụ tại Tôn Đạo Lĩnh: byte 1: 0 -> 20, byte 2 giữ 0x55.
    let out = run_script(&root, &tables, &empty, TWNPC01, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
    run_script(&root, &tables, &empty, TWNPC01, "Uworld38_get_yes", &mut p).unwrap();
    let t38 = p.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38), byte2(t38)), (20, 0x55));

    // 2. Gặp Chủ quán rượu Ba Lăng: byte 1: 20 -> 40, byte 2 giữ 0x55.
    p.world = 53;
    let out = run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    let t38 = p.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38), byte2(t38)), (40, 0x55));

    // Khi chưa đủ 3 vị thuốc -> không bắt đầu timer, giữ byte 1 = 40.
    let out = run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert_talk_contains(&out, "Vũ Lăng sơn");
    assert_eq!(p.stats.timer_task_id, 0);
    assert_eq!(byte1(p.stats.tasks.get(&38).copied().unwrap_or(0)), 40);

    // 3. Hái 3 vị thuốc ở Vũ Lăng sơn (map 70).
    p.world = 70;
    run_script(&root, &tables, &empty, TWOBJ02, "main", &mut p).unwrap();
    run_script(&root, &tables, &empty, TWOBJ03, "main", &mut p).unwrap();
    run_script(&root, &tables, &empty, TWOBJ04, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("116").copied(), Some(1));
    assert_eq!(p.stats.event_items.get("135").copied(), Some(1));
    assert_eq!(p.stats.event_items.get("144").copied(), Some(1));

    // 4. Chặn chồng timer khi GetTimerId() > 0.
    p.world = 53;
    p.stats.timer_task_id = 9;
    p.stats.timer_rest_frames = 500;
    let out = run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert_talk_contains(&out, "nhiệm vụ cấp bách");
    assert_eq!(p.stats.timer_task_id, 9);
    assert_eq!(p.stats.timer_rest_frames, 500);
    assert_eq!(p.stats.event_items.get("116").copied(), Some(1));
    assert_eq!(p.stats.event_items.get("135").copied(), Some(1));
    assert_eq!(p.stats.event_items.get("144").copied(), Some(1));
    assert_eq!(byte1(p.stats.tasks.get(&38).copied().unwrap_or(0)), 40);

    // 5. Không còn timer khác -> giao 3 vị thuốc, byte 1 = 60, SetTimer(10800, 1).
    p.stats.timer_task_id = 0;
    p.stats.timer_rest_frames = 0;
    let out = run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert!(out.timer_changed);
    assert_eq!(p.stats.event_items.get("116").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("135").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.event_items.get("144").copied().unwrap_or(0), 0);
    assert_eq!(p.stats.timer_task_id, 1);
    assert_eq!(p.stats.timer_rest_frames, ONE_HOUR_FRAMES);
    let t38 = p.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38), byte2(t38)), (60, 0x55));

    // 6. Hỏi sớm: GetRestSec(1) trả đúng floor(1800 / 18) = 100 giây.
    p.stats.timer_rest_frames = 1800;
    let out = run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert_talk_contains(&out, "100");
    assert_eq!(byte1(p.stats.tasks.get(&38).copied().unwrap_or(0)), 60);

    // 7. Callback OnTimer() trong tw_ontime.lua dừng timer và đặt byte 1 = 80.
    let out = run_script(&root, &tables, &empty, TW_ONTIME, "OnTimer", &mut p).unwrap();
    assert!(out.timer_changed);
    assert_eq!(p.stats.timer_task_id, 0);
    assert_eq!(p.stats.timer_rest_frames, 0);
    let t38 = p.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38), byte2(t38)), (80, 0x55));

    // 8. Khi byte 1 == 80 và chưa có item 90 -> cấp item 90 (cũng dùng khi mất rượu).
    let out = run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert!(out.dialog.is_none());
    assert_eq!(p.stats.event_items.get("90").copied(), Some(1));

    // Vẫn chặn 3 cửa hàng khi byte 1 == 80 (< 127).
    for (shop, _) in SHOPS {
        let out = run_script(&root, &tables, &empty, shop, "main", &mut p).unwrap();
        assert!(out.open_shop.is_none());
        assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    }

    // Giả lập mất item 90 -> nói chuyện lại với Chủ quán rượu được cấp lại.
    p.stats.event_items.remove("90");
    run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert_eq!(p.stats.event_items.get("90").copied(), Some(1));

    // 9. Nộp item 90 cho Tôn Đạo Lĩnh: main() gọi thẳng Uworld38_prise(), xóa 90, ReturnRepute(15, 19, 2), byte 1 = 127.
    p.world = 59;
    let repute_before = p.stats.repute();
    let out = run_script(&root, &tables, &empty, TWNPC01, "main", &mut p).unwrap();
    assert_talk_contains(&out, "Bồng Lai Xuân");
    assert_eq!(p.stats.event_items.get("90").copied().unwrap_or(0), 0);
    // Cấp 15 <= 19 -> không bị suy giảm, nhận đủ 15 danh vọng.
    assert_eq!(p.stats.repute() - repute_before, 15);
    let t38 = p.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38), byte2(t38)), (127, 0x55));

    // Chặn trả lặp (đã 127, dù nhét lại item 90 cũng không tăng danh vọng nữa).
    p.stats.event_items.insert("90".into(), 1);
    let out = run_script(&root, &tables, &empty, TWNPC01, "main", &mut p).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback.is_empty()));
    assert_eq!(p.stats.repute() - repute_before, 15);

    // 10. Đã byte 1 == 127 -> cả 3 cửa hàng Thiên Vương đều mở đúng shop ID (dù byte 2 = 0x55).
    for (shop, expected_id) in SHOPS {
        let out = run_script(&root, &tables, &empty, shop, "main", &mut p).unwrap();
        assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })), "{shop} phải cho phép mua");
        let sale = run_script(&root, &tables, &empty, shop, "yes", &mut p).unwrap();
        assert_eq!(sale.open_shop, Some(expected_id));
    }

    // 11. Kiểm chứng ghi ngược byte 2 (Thiếu Lâm) không làm thay đổi byte 1 (127).
    let mut shaolin_check = outsider(&tables, 20, 0x7f);
    shaolin_check.stats.tasks.insert(38, (127) | (0x7f << 8));
    let t38_rev = shaolin_check.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38_rev), byte2(t38_rev)), (127, 0x7f));
    let out = run_script(&root, &tables, &empty, SHOPS[0].0, "main", &mut shaolin_check).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_disciple_manual_timeout_fallback_and_repute_scaling() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();

    // Kiểm tra nhánh fallback thủ công khi byte 1 == 60 và GetRestSec(1) <= 0.
    let mut p = outsider(&tables, 25, 0x7f);
    p.world = 53;
    p.stats.tasks.insert(38, 60 | (0x7f << 8));
    p.stats.timer_task_id = 1;
    p.stats.timer_rest_frames = 17; // floor(17 / 18) == 0 -> <= 0

    let out = run_script(&root, &tables, &empty, WINE_BOSS, "main", &mut p).unwrap();
    assert!(out.timer_changed);
    assert_eq!(p.stats.timer_task_id, 0);
    assert_eq!(p.stats.timer_rest_frames, 0);
    let t38 = p.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38), byte2(t38)), (80, 0x7f));
    assert_eq!(p.stats.event_items.get("90").copied(), Some(1));

    // Nộp ở cấp 25 (> 19) -> ReturnRepute(15, 19, 2) phải bị suy giảm nhưng > 0.
    p.world = 59;
    let repute_before = p.stats.repute();
    run_script(&root, &tables, &empty, TWNPC01, "Uworld38_prise", &mut p).unwrap();
    let gain = p.stats.repute() - repute_before;
    assert!(gain > 0 && gain < 15, "kỳ vọng danh vọng suy giảm (0 < {gain} < 15)");
    let t38 = p.stats.tasks.get(&38).copied().unwrap_or(0);
    assert_eq!((byte1(t38), byte2(t38)), (127, 0x7f));
}
