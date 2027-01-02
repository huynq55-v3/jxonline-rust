//! Hành trình liên tục Thiên Vương qua Lua VM và F12.
use super::*;
use crate::quest_walk::{data, Walk};

const RECRUITER: &str = r"\script\global\cac_phai_tiep_dan_de_tu\thien_vuong_tiep_dan_de_tu.lua";
const TWNPC02: &str = r"\script\luong_ho_khu\thien_vuong_bang\tien_dien\npc\twnpc02\twnpc02.lua";
const TWENEMY01: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_dao_son_dong\npc\twenemy01\twenemy01.lua";
const TWNPC03: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc03\twnpc03.lua";
const TWENEMY02_1: &str =
    r"\script\luong_ho_khu\vu_lang_son\bach_thuy_dong_me_cung\npc\twenemy02_1\twenemy02_1.lua";
const TWENEMY02_2: &str =
    r"\script\luong_ho_khu\vu_lang_son\bach_thuy_dong_me_cung\npc\twenemy02_2\twenemy02_2.lua";
const TWENEMY02_3: &str =
    r"\script\luong_ho_khu\vu_lang_son\bach_thuy_dong_me_cung\npc\twenemy02_3\twenemy02_3.lua";
const TWNPC04: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc04\twnpc04.lua";
const TWENEMY03: &str =
    r"\script\luong_ho_khu\than_nong_gia\yen_tu_dong_me_cung\npc\twenemy03\twenemy03.lua";
const TWNPC05: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_dai_dien\npc\twnpc05\twnpc05.lua";
const MED_BOSS: &str =
    r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_duoc_diem_lao_ban_doi_thoai.lua";
const GROCER: &str =
    r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_tap_hoa_diem_lao_ban_doi_thoai.lua";
const TWNPC06: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc06\twnpc06.lua";
const TWNPC07: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc07\twnpc07.lua";
const TWNPC08: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc08\twnpc08.lua";
const TWENEMY04: &str =
    r"\script\luong_ho_khu\vu_lang_son\phuc_luu_dong_me_cung\npc\twenemy04\twenemy04.lua";
const NPC50: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc09\twnpc09.lua";
const MASTER: &str = r"\script\luong_ho_khu\thien_vuong_bang\tam_cung\npc\twnpc10\twnpc10.lua";
const WATER: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\dong_dinh_ho_de_son_dong_2\npc\twenemy05\twenemy05.lua";
const BOAT: &str = r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\thien_vuong_bang_ma_dau_bang_chung_doi_thoai.lua";
const RETURN_BOAT: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao\npc\twnpc11\twnpc11.lua";
const ISLAND: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao\npc\twenemy06_1\twenemy06_1.lua";
const CAVE: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao_son_dong\npc\twenemy06_2\twenemy06_2.lua";
const CHEST: &str = r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao\obj\twobj01.lua";
const ENTER_CAVE: &str = r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao\trap\thanh_loa_dao_to_thanh_loa_dao_son_dong.lua";
const EXIT_CAVE: &str = r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao_son_dong\trap\thanh_loa_dao_son_dong_to_thanh_loa_dao.lua";
const ENTER_PALACE: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\trap\thien_vuong_bang_to_tam_cung.lua";
const EXIT_PALACE: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\tam_cung\trap\tam_cung_to_thien_vuong_bang.lua";
const TWNPC01: &str =
    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc01\twnpc01.lua";
const WINE_BOSS: &str =
    r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_tuu_diem_lao_ban_doi_thoai.lua";
const TW_ONTIME: &str = r"\script\luong_ho_khu\ba_lang_huyen\npc\tw_ontime.lua";
const TWOBJ02: &str = r"\script\luong_ho_khu\vu_lang_son\vu_lang_son\obj\twobj02.lua";
const TWOBJ03: &str = r"\script\luong_ho_khu\vu_lang_son\vu_lang_son\obj\twobj03.lua";
const TWOBJ04: &str = r"\script\luong_ho_khu\vu_lang_son\vu_lang_son\obj\twobj04.lua";
const ZHANG_XIAOQUAN: &str =
    r"\script\giang_nam_khu\lam_an\lam_an\npc\lo_nhan_truong_tieu_tuyen.lua";
const HE_MUXUE: &str =
    r"\script\tay_nam_nam_khu\thuy_yen_mon\bach_hoa_dinh\npc\lo_nhan_ha_mo_tuyet.lua";
const QIU_YING: &str =
    r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_khau_anh.lua";

fn relog(w: &mut Walk) {
    use crate::listen::Role;
    let p = &w.pv;
    let role = Role {
        name: p.name.clone(),
        world: p.world,
        x: p.x,
        y: p.y,
        stats: p.stats.clone(),
        stat_dirty: false,
        inv_dirty: false,
        last_combat_tick: 0,
        last_trap_id: 0,
        dialog: None,
        pending_events: Vec::new(),
        pending_msgs: Vec::new(),
        pending_warp: None,
        open_box_at: None,
        open_shop_at: None,
        open_shop_id: 0,
        open_ktc: false,
        active_aura: None,
        status: Default::default(),
        last_move_at: None,
        action_ready_frame: 0,
        skill_next_cast_frame: HashMap::new(),
        last_chat_tick: None,
        last_view_equip_frame: None,
        menu_state: 0,
        trade_banner: String::new(),
        muted_channels: 0,
        pk_switch_at: None,
        revenge: None,
        dir: 0,
        last_pushed_sflags: 0,
        last_quest_hash: 0,
        team_id: 0,
        is_simbot: false,
        dev_flags: crate::listen::DevFlags::default(),
    };
    let bytes = serde_json::to_vec(&role.to_role_data("tianwang")).unwrap();
    let saved = serde_json::from_slice(&bytes).unwrap();
    let loaded = Role::from_role_data(
        &saved,
        &w.tables,
        &jx_legacy_loader::load_item_catalog(&w.root),
        &HashMap::new(),
        (p.world, p.x, p.y),
    );
    assert_eq!(loaded.stats.tasks, p.stats.tasks);
    w.pv.stats = loaded.stats;
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_continuous_journey_579() {
    let root = data(&[RECRUITER, TWNPC02, MASTER]).expect("cần dữ liệu Thiên Vương");
    let mut w = Walk::new(root, 53, 0, 0, 10);
    let (_, _, guide) = crate::module::quest_guide::tests::build_index_for_worlds(&[
        37, 53, 59, 60, 61, 62, 65, 66, 67, 68, 69, 70, 71, 73, 74, 77, 131, 155, 176,
    ])
    .expect("cần bản đồ Thiên Vương");
    macro_rules! check {
        ($title:expr, $status:expr, $text:expr) => {{
            let entries = guide.build_entries(w.pv.world, &w.pv.stats);
            let e = entries
                .iter()
                .find(|e| e.title == ($title).to_string())
                .unwrap_or_else(|| panic!("thiếu F12 {}", $title));
            assert_eq!(e.status, $status, "{e:?}");
            assert!(
                e.desc.contains($text) || e.location.contains($text),
                "{e:?}"
            );
        }};
    }
    macro_rules! tier {
        ($lv:expr, $status:expr, $text:expr) => {
            check!(
                &format!("Nhiệm vụ Thiên Vương Bang cấp {}", $lv),
                $status,
                $text
            )
        };
    }
    macro_rules! lost {
        ($item:expr, $title:expr, $target:expr) => {{
            let mut stats = w.pv.stats.clone();
            assert!(stats.remove_quest_item($item));
            let entries = guide.build_entries(w.pv.world, &stats);
            let entry = entries.iter().find(|e| e.title == $title).unwrap();
            assert!(entry.location.contains($target), "{entry:?}");
        }};
    }
    w.call(RECRUITER, "select");
    w.call(RECRUITER, "go");
    assert_eq!(w.task(3), 10 * 256);
    w.pv.world = 60;
    w.call(TWNPC02, "L10_get_yes");
    tier!(10, "active", "0/3");
    w.pv.world = 65;
    w.hunt(TWENEMY01, |w| w.item("91") == 3);
    tier!(10, "active", "Kê Huyết Thạch");
    w.pv.world = 60;
    w.talk(TWNPC02, &[]);
    assert_eq!(w.task(3), 20 * 256);
    w.talk(TWNPC02, &[]);
    assert_eq!(w.task(3), 20 * 256);
    relog(&mut w);
    w.pv.stats.level = 20;
    w.pv.world = 59;
    w.call(TWNPC03, "L20_get_yes");
    assert_eq!(w.task(3), 20 * 256 + 50);
    w.pv.world = 71;
    w.call(TWENEMY02_1, "OnDeath");
    tier!(20, "active", "1/3");
    // Đọc lại làm mất TaskTemp. Đánh lại đủ ba boss để tiếp tục.
    relog(&mut w);
    assert_eq!(w.pv.stats.task_temps.get(&10).copied().unwrap_or(0), 0);
    for boss in [TWENEMY02_1, TWENEMY02_2, TWENEMY02_3] {
        w.call(boss, "OnDeath");
    }
    assert_eq!(w.item("92"), 1);
    tier!(20, "active", "Cẩm Kỳ");
    w.pv.world = 59;
    w.talk(TWNPC03, &[]);
    assert_eq!(w.task(3), 30 * 256);
    w.talk(TWNPC03, &[]);
    assert_eq!(w.task(3), 30 * 256);
    w.pv.stats.level = 30;
    w.call(TWNPC04, "L30_get_yes");
    tier!(30, "active", "Yến Tử");
    w.pv.world = 77;
    w.hunt(TWENEMY03, |w| w.item("145") == 1);
    tier!(30, "active", "giao Thiên Vương Lệnh");
    w.pv.world = 59;
    w.talk(TWNPC04, &[]);
    assert_eq!(w.task(3), 40 * 256);
    w.talk(TWNPC04, &[]);
    assert_eq!(w.task(3), 40 * 256);
    w.pv.stats.level = 40;
    w.pv.world = 61;
    w.call(TWNPC05, "L40_get_yes");
    tier!(40, "active", "Ngô Thần Y");
    assert_eq!(w.task(3), 40 * 256 + 20);
    w.pv.world = 53;
    w.call(MED_BOSS, "L40_tw_talk2");
    assert_eq!(w.task(3), 40 * 256 + 50);
    w.pv.world = 73;
    w.hunt(TWENEMY04, |w| w.item("93") == 1);
    w.pv.world = 59;
    for (npc, step) in [(TWNPC08, 1), (TWNPC07, 3), (TWNPC06, 5)] {
        w.talk(npc, &[]);
        assert_eq!(w.task(14), step);
    }
    w.pv.world = 53;
    w.pv.stats.cash = 500;
    w.call(GROCER, "yes1");
    assert_eq!(w.item("148"), 1);
    tier!(40, "active", "Hà Tẩu");
    w.pv.world = 59;
    for (npc, step) in [(TWNPC06, 7), (TWNPC07, 9), (TWNPC08, 10)] {
        w.talk(npc, &[]);
        assert_eq!(w.task(14), step);
        if step == 7 {
            tier!(40, "active", "Thủy Sinh");
            lost!(149, "Nhiệm vụ Thiên Vương Bang cấp 40", "Hà Tẩu");
        }
        if step == 9 {
            tier!(40, "active", "Điếu Ngư Ông");
            lost!(150, "Nhiệm vụ Thiên Vương Bang cấp 40", "Thủy Sinh");
        }
    }
    assert_eq!(w.item("94"), 1);
    lost!(94, "Nhiệm vụ Thiên Vương Bang cấp 40", "Điếu Ngư Ông");
    tier!(40, "active", "giao vảy");
    w.pv.world = 61;
    w.talk(TWNPC05, &[]);
    assert_eq!(w.task(3), 50 * 256);
    w.talk(TWNPC05, &[]);
    assert_eq!(w.task(3), 50 * 256);
    w.pv.stats.level = 50;
    tier!(50, "ready", "Hạ Thành");
    w.call(NPC50, "L50_get_yes");
    tier!(50, "active", "Ngũ Sắc");
    w.pv.world = 67;
    w.hunt(WATER, |w| w.item("95") == 1);
    tier!(50, "active", "giao Đá Ngũ Sắc");
    w.pv.world = 59;
    w.talk(NPC50, &[]);
    assert_eq!(w.task(3), 60 * 256);
    w.pv.stats.level = 49;
    tier!(60, "locked", "cấp 50");
    w.pv.stats.level = 50;
    tier!(60, "ready", "cấp 50");
    w.pv.world = 62;
    w.call(MASTER, "L60_get_yes");
    assert_eq!(w.task(3), 60 * 256 + 20);
    w.pv.world = 68;
    w.hunt(ISLAND, |w| w.item("101") == 1);
    w.talk(CHEST, &[]);
    assert_eq!(w.task(3), 60 * 256 + 40);
    w.call(ENTER_CAVE, "main");
    w.hunt(CAVE, |w| w.item("96") == 1);
    w.call(EXIT_CAVE, "main");
    w.pv.world = 59;
    w.talk(RETURN_BOAT, &["yes"]);
    w.call(ENTER_PALACE, "main");
    w.talk(MASTER, &[]);
    assert_eq!(w.task(3), 70 * 256);
    assert_eq!(w.pv.stats.faction, "");
    relog(&mut w);
    w.pv.world = 59;
    w.call(TWNPC01, "Uworld38_get_yes");
    check!("Ký danh đệ tử Thiên Vương", "active", "quán rượu");
    w.pv.world = 53;
    w.talk(WINE_BOSS, &[]);
    assert_eq!(w.task(38) & 255, 40);
    check!("Ký danh đệ tử Thiên Vương", "active", "ba vị thuốc");
    w.pv.world = 70;
    for herb in [TWOBJ02, TWOBJ03, TWOBJ04] {
        w.call(herb, "main");
    }
    w.pv.world = 53;
    w.talk(WINE_BOSS, &[]);
    assert_eq!(w.task(38) & 255, 60);
    assert_eq!(w.pv.stats.timer_task_id, 1);
    check!("Ký danh đệ tử Thiên Vương", "active", "600 giây");
    w.pv.stats.timer_rest_frames = 0;
    w.call(TW_ONTIME, "OnTimer");
    w.talk(WINE_BOSS, &[]);
    assert_eq!(w.item("90"), 1);
    check!("Ký danh đệ tử Thiên Vương", "active", "Bồng Lai Xuân");
    w.pv.world = 59;
    w.talk(TWNPC01, &[]);
    assert_eq!(w.task(38) & 255, 127);
    w.talk(TWNPC01, &[]);
    relog(&mut w);
    w.pv.stats.level = 60;
    w.pv.stats.cash = 50_000;
    check!("Trùng phản Thiên Vương", "ready", "50.000");
    w.call(MASTER, "return_select");
    w.call(MASTER, "return_yes");
    assert_eq!(w.task(3), 70 * 256 + 20);
    w.call(MASTER, "return_complete");
    assert_eq!(w.task(3), 80 * 256);
    assert_eq!(w.pv.stats.faction, "tianwang");
    assert_eq!(w.pv.stats.cash, 0);
    for id in [32, 36, 41, 324] {
        assert!(w.pv.stats.have_magic(id) >= 0, "thiếu kỹ năng {id}");
    }
    w.pv.stats.level = 90;
    check!("Nhiệm vụ Thiên Vương cấp 90", "locked", "hạ sơn");
    w.call(MASTER, "goff_yes");
    assert_eq!(w.task(3), 70 * 256);
    assert_eq!(w.pv.stats.faction, "");
    w.pv.stats.level = 90;
    w.pv.stats.add_repute(250);
    w.pv.world = 176;
    check!("Nhiệm vụ Thiên Vương cấp 90", "ready", "Trương Tiểu Tuyền");
    w.call(ZHANG_XIAOQUAN, "Uworld121_getjd");
    assert_eq!(w.task(121), 10);
    lost!(373, "Nhiệm vụ Thiên Vương cấp 90", "Trương Tiểu Tuyền");
    check!("Nhiệm vụ Thiên Vương cấp 90", "active", "Hà Mộ Tuyết");
    w.call(HE_MUXUE, "Uworld121_lose");
    assert_eq!(w.task(121), 20);
    lost!(10, "Nhiệm vụ Thiên Vương cấp 90", "Hà Mộ Tuyết");
    check!("Nhiệm vụ Thiên Vương cấp 90", "active", "Dương Hồ");
    w.call(TWNPC03, "Uworld121_yanghu");
    assert_eq!(w.task(121), 30);
    check!("Nhiệm vụ Thiên Vương cấp 90", "active", "Hà Mộ Tuyết");
    w.call(HE_MUXUE, "Uworld121_Step4");
    w.call(HE_MUXUE, "Uworld121_sijin");
    assert_eq!(w.task(121), 40);
    lost!(376, "Nhiệm vụ Thiên Vương cấp 90", "Hà Mộ Tuyết");
    check!("Nhiệm vụ Thiên Vương cấp 90", "active", "Khâu Anh");
    w.call(QIU_YING, "Uworld121_qiuying");
    assert_eq!(w.task(121), 50);
    check!("Nhiệm vụ Thiên Vương cấp 90", "active", "Dương Hồ");
    w.call(TWNPC03, "Uworld121_yanghu2");
    assert_eq!(w.task(121), 255);
    for id in [322, 323, 325] {
        assert_eq!(w.pv.stats.have_magic(id), 1);
    }
    for id in [708, 1058, 1059, 1060] {
        assert_eq!(w.pv.stats.have_magic(id), -1);
    }
    let rep = w.pv.stats.repute();
    w.talk(TWNPC03, &[]);
    assert_eq!(w.pv.stats.repute(), rep);
    assert!(!guide
        .build_entries(w.pv.world, &w.pv.stats)
        .iter()
        .any(|e| e.title == "Nhiệm vụ Thiên Vương cấp 90"));
    relog(&mut w);
    assert_eq!(w.task(121), 255);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_other_faction_cannot_receive_both_endings_579() {
    let root = data(&[TWNPC03, ZHANG_XIAOQUAN]).expect("cần dữ liệu Thiên Vương");
    let mut w = Walk::new(root, 59, 0, 0, 90);
    w.pv.stats.faction = "gaibang".into();
    w.pv.stats.last_faction = 1;
    w.pv.stats.camp = 3;
    // Trạng thái đầu ca cho nhánh phái khác.
    w.pv.stats.tasks.insert(121, 50);
    let rep = w.pv.stats.repute();
    w.talk(TWNPC03, &[]);
    assert_eq!(w.task(121), 245);
    assert!(w.pv.stats.repute() > rep);
    let after = w.pv.stats.repute();
    w.talk(TWNPC03, &[]);
    w.talk(ZHANG_XIAOQUAN, &[]);
    assert_eq!(w.task(121), 245);
    assert_eq!(w.pv.stats.repute(), after);
    for id in [322, 323, 325, 708, 1058, 1059, 1060] {
        assert_eq!(w.pv.stats.have_magic(id), -1);
    }
}
