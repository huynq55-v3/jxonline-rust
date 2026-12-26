//! Kiểm thử qua Lua VM cho Thiên Nhẫn (#568): Ký danh đệ tử (`task 30` byte 1),
//! bản vá `Utask_world30`/`Uworld30` trên `trnpc01.lua`, bản vá `GetByte(GetTask(30),1) == 5`
//! trên `trnpc03.lua`, cách ly byte 1/byte 2 (Cái Bang), và 3 NPC cửa hàng Thiên Nhẫn.

use super::*;

const TRNPC01: &str = r"\script\中原北区\天忍教\天忍教室外\npc\trnpc01\trnpc01.lua";
const TRNPC03: &str = r"\script\中原北区\天忍教\天忍教室外\npc\trnpc03\trnpc03.lua";
const TRENEMY01_1: &str = r"\script\西北南区\华山\npc\trenemy01_1\trenemy01_1.lua";
const TRENEMY01_2: &str = r"\script\西北南区\华山\npc\trenemy01_2\trenemy01_2.lua";
const SHOPS: [(&str, i32); 3] = [
    (r"\script\中原北区\天忍教\天忍教室内3\npc\天忍教_卖兵器的对话.lua", 60),
    (r"\script\中原北区\天忍教\天忍教室内3\npc\天忍教_卖药的对话.lua", 62),
    (r"\script\中原北区\天忍教\天忍教室内3\npc\天忍教_卖装备的对话.lua", 61),
];

fn outsider(tables: &PlayerTables, level: i32, gaibang_byte: u8) -> ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.series = 3;
    stats.level = level;
    stats.faction = "".into();
    // byte 1 = ký danh Thiên Nhẫn (0), byte 2 = ký danh Cái Bang
    stats.tasks.insert(30, i32::from(gaibang_byte) << 8);
    ScriptPlayerView {
        name: "TRDiscipleTester".into(),
        team: Default::default(),
        world: 45,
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

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_disciple_full_flow_byte_isolation_and_shops() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();
    let mut worlds = HashMap::new();
    worlds.insert(2, (0, 0));

    // Chặn người cấp < 10 và đệ tử đang ở Thiên Nhẫn.
    let mut low = outsider(&tables, 9, 10);
    let out = run_script(&root, &tables, &empty, TRNPC01, "main", &mut low).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(byte1(low.stats.tasks.get(&30).copied().unwrap_or(0)), 0);

    let mut member = outsider(&tables, 15, 10);
    member.stats.faction = "tianren".into();
    let out = run_script(&root, &tables, &empty, TRNPC01, "main", &mut member).unwrap();
    assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })));
    assert_eq!(byte1(member.stats.tasks.get(&30).copied().unwrap_or(0)), 0);

    // Chạy đủ với byte 2 (Cái Bang) = 0, 10, 127.
    for gb_byte in [0u8, 10, 127] {
        let mut p = outsider(&tables, 15, gb_byte);

        // 3 cửa hàng từ chối trước khi byte 1 == 127.
        for (shop, _) in SHOPS {
            let out = run_script(&root, &tables, &empty, shop, "main", &mut p).unwrap();
            assert!(out.open_shop.is_none());
            assert!(matches!(out.dialog, Some(LuaDialog::Talk { .. })), "{shop} phải từ chối người ngoài");
        }

        // 1. Nhận tại trnpc01.lua: byte 1: 0 -> 5, giữ nguyên byte 2.
        let out = run_script(&root, &tables, &empty, TRNPC01, "main", &mut p).unwrap();
        assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
        run_script(&root, &tables, &empty, TRNPC01, "get_yes", &mut p).unwrap();
        let t30 = p.stats.tasks.get(&30).copied().unwrap_or(0);
        assert_eq!((byte1(t30), byte2(t30)), (5, gb_byte));

        // 2. Dịch chuyển Hoa Sơn ở trnpc03.lua phải mở được dù byte 2 != 0.
        let out = run_script(&root, &tables, &worlds, TRNPC03, "main", &mut p).unwrap();
        assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })), "trnpc03 phải mở dịch chuyển Hoa Sơn khi byte 1 == 5 và byte 2 == {gb_byte}");
        p.stats.cash = 500;
        run_script(&root, &tables, &worlds, TRNPC03, "W30_deliver_yes", &mut p).unwrap();
        assert_eq!(p.stats.cash, 200); // Pay(300) dù thoại ghi 500 lượng
        assert_eq!((p.world, p.x, p.y), (2, 2288 * 32, 4091 * 32));

        // 3. Đánh trenemy01_1 (kiếm giả) nhiều lần -> không bao giờ tạo item 50.
        for _ in 0..30 {
            run_script(&root, &tables, &worlds, TRENEMY01_1, "OnDeath", &mut p).unwrap();
        }
        assert_eq!(p.stats.event_items.get("50").copied().unwrap_or(0), 0);

        // 4. Đánh trenemy01_2 (50% rơi item 50) tới khi rơi.
        for _ in 0..40 {
            run_script(&root, &tables, &worlds, TRENEMY01_2, "OnDeath", &mut p).unwrap();
            if p.stats.event_items.get("50").copied().unwrap_or(0) == 1 {
                break;
            }
        }
        assert_eq!(p.stats.event_items.get("50").copied(), Some(1));

        // 5. Trả trnpc01.lua (main() gọi thẳng world30_prise()): xóa 50, +500 lượng, ReturnRepute(15,19,6), byte 1 = 127.
        p.world = 45;
        let cash_before = p.stats.cash;
        let repute_before = p.stats.repute();
        run_script(&root, &tables, &empty, TRNPC01, "main", &mut p).unwrap();
        assert_eq!(p.stats.event_items.get("50").copied().unwrap_or(0), 0);
        assert_eq!(p.stats.cash - cash_before, 500);
        assert_eq!(p.stats.repute() - repute_before, 15);
        let t30 = p.stats.tasks.get(&30).copied().unwrap_or(0);
        assert_eq!((byte1(t30), byte2(t30)), (127, gb_byte));

        // 6. Chặn trả lặp.
        p.stats.event_items.insert("50".into(), 1);
        run_script(&root, &tables, &empty, TRNPC01, "main", &mut p).unwrap();
        assert_eq!(p.stats.event_items.get("50").copied(), Some(1));
        assert_eq!(p.stats.cash - cash_before, 500);
        assert_eq!(p.stats.repute() - repute_before, 15);

        // 7. Đã byte 1 == 127 -> cả 3 cửa hàng mở đúng shop ID.
        for (shop, expected_id) in SHOPS {
            let out = run_script(&root, &tables, &empty, shop, "main", &mut p).unwrap();
            assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
            let sale = run_script(&root, &tables, &empty, shop, "yes", &mut p).unwrap();
            assert_eq!(sale.open_shop, Some(expected_id));
        }
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_disciple_legacy_10_conversion_preserves_gaibang_byte2() {
    let root = server_data().expect("cần data/server");
    let tables = PlayerTables::load(&root);
    let empty = HashMap::new();

    for gb_byte in [0u8, 10, 127] {
        let mut p = outsider(&tables, 20, gb_byte);
        p.stats.tasks.insert(30, 10 | (i32::from(gb_byte) << 8));
        run_script(&root, &tables, &empty, TRNPC01, "main", &mut p).unwrap();
        let t30 = p.stats.tasks.get(&30).copied().unwrap_or(0);
        assert_eq!(
            (byte1(t30), byte2(t30)),
            (127, gb_byte),
            "nhánh chuyển đổi == 10 không được ghi đè mất byte 2 của Cái Bang"
        );
    }
}
