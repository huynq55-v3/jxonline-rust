//! Hành trình liên tục Thiên Nhẫn qua Lua VM và F12.
use super::*;
use crate::quest_walk::{data, Walk};

const RECRUITER: &str = r"\script\global\各派接引弟子\天忍接引弟子.lua";
const TRNPC02: &str =
    r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc02\trnpc02.lua";
const TRNPC03: &str =
    r"\script\中原北区\天忍教\天忍教室外\npc\trnpc03\trnpc03.lua";
const TRNPC04: &str =
    r"\script\中原北区\天忍教\天忍教室外\npc\trnpc04\trnpc04.lua";
const TROBJ05: &str =
    r"\script\中原北区\天忍教\天忍教室外\obj\trobj05\trobj05.lua";
const TROBJ06: &str =
    r"\script\中原北区\天忍教\天忍教室外\obj\trobj06\trobj06.lua";
const TRENEMY02: [&str; 7] = [
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_1\trenemy02_1.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_2\trenemy02_2.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_3\trenemy02_3.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_4\trenemy02_4.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_5\trenemy02_5.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_6\trenemy02_6.lua",
    r"\script\中原北区\天忍教\七杀洞迷宫\npc\trenemy02_7\trenemy02_7.lua",
];
const TR05: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc05\trnpc05.lua";
const TR06: &str = r"\script\西北南区\秦陵\秦陵\npc\trnpc06\trnpc06.lua";
const TR07: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc07\trnpc07.lua";
const TR08: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc08\trnpc08.lua";
const GEM: [&str; 3] = [
    r"\script\西北南区\秦陵\秦始皇陵地下一层\npc\trenemy03_1\trenemy03_1.lua",
    r"\script\西北南区\秦陵\秦始皇陵地下一层\npc\trenemy03_2\trenemy03_2.lua",
    r"\script\西北南区\秦陵\秦始皇陵地下一层\npc\trenemy03_3\trenemy03_3.lua",
];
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
const TR09: &str = r"\script\中原北区\天忍教\天忍教室内3\npc\trnpc09\trnpc09.lua";
const BLACKSMITH: &str = r"\script\中原北区\汴京\汴京\npc\汴京_铁匠1对话.lua";
const WIDOW: &str =
    r"\script\中原北区\汴京\汴京\npc\汴京_路人13张寡妇对话.lua";
const SCHOLAR: &str =
    r"\script\中原北区\汴京\汴京\npc\汴京_路人12孙秀才对话.lua";
const GAMBLER: &str = r"\script\中原北区\汴京\汴京\npc\汴京_赌徒1对话.lua";
const DONGMEI: &str =
    r"\script\中原北区\汴京\汴京\npc\汴京_路人14冬梅对话.lua";
const XIAOHAI: &str =
    r"\script\中原北区\汴京\汴京\npc\汴京_路人3小海对话.lua";
const BEGGAR: &str =
    r"\script\中原北区\汴京\汴京\npc\汴京_路人16乞丐对话.lua";
const TRAP_TO_SANCTUM1: &str = r"\script\中原北区\天忍教\天忍教室内3\trap\天忍教室内3to天忍教圣洞1.lua";
const TRAP_TO_SANCTUM2: &str = r"\script\中原北区\天忍教\天忍教圣洞1\trap\天忍教圣洞1to天忍教圣洞2.lua";
const SANCTUM1_BOSSES: [&str; 4] = [
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_1\trenemy06_1.lua",
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_2\trenemy06_2.lua",
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_3\trenemy06_3.lua",
    r"\script\中原北区\天忍教\天忍教圣洞1\npc\trenemy06_4\trenemy06_4.lua",
];
const SANCTUM2_BOSS: &str =
    r"\script\中原北区\天忍教\天忍教圣洞2\npc\trenemy06_5\trenemy06_5.lua";
const SANCTUM2_CHEST: &str =
    r"\script\中原北区\天忍教\天忍教圣洞2\obj\trobj04.lua";
const LIU: &str =
    r"\script\中原北区\汴京\汴京\npc\汴京_路人15刘员外对话.lua";
const BIRD: &str = r"\script\西北南区\剑阁西北\剑阁西北\npc\战斗_uworld127_大雕.lua";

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
    let saved = serde_json::from_slice(&serde_json::to_vec(&role.to_role_data("tianren")).unwrap()).unwrap();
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

fn pick(w: &mut Walk, script: &str, callback: &str) {
    let dialog = w.call(script, "main");
    assert!(
        matches!(dialog, Some(LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, c)| c == callback)),
        "{script}: {callback}: {dialog:?}"
    );
    w.call(script, callback);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_continuous_journey_580() {
    let root = data(&[RECRUITER, TRNPC02, TR09, LIU]).expect("cần dữ liệu Thiên Nhẫn");
    let mut w = Walk::new(root, 45, 3, 0, 10);
    w.pv.stats.cash = 2000;
    let (_, _, guide) = crate::module::quest_guide::tests::build_index_for_worlds(&[
        2, 3, 6, 7, 8, 37, 38, 39, 40, 43, 45, 49, 50, 51, 52,
    ])
    .expect("cần bản đồ Thiên Nhẫn");
    macro_rules! check {
        ($title:expr, $status:expr, $text:expr) => {{
            let entries = guide.build_entries(w.pv.world, &w.pv.stats);
            let e = entries.iter().find(|e| e.title == ($title).to_string()).unwrap_or_else(|| panic!("thiếu F12 {}", $title));
            assert_eq!(e.status, $status, "{e:?}");
            assert!(e.desc.contains($text) || e.location.contains($text), "{e:?}");
        }};
    }
    macro_rules! tier {
        ($lv:expr, $status:expr, $text:expr) => {
            check!(&format!("Nhiệm vụ Thiên Nhẫn Giáo cấp {}", $lv), $status, $text)
        };
    }
    w.call(RECRUITER, "select");
    w.call(RECRUITER, "yes");
    assert_eq!(w.task(4), 10 * 256);
    tier!(10, "ready", "Ngột Ngạo");
    pick(&mut w, TRNPC02, "L10_get_yes");
    tier!(10, "active", "0/3");
    w.pv.world = 50;
    for script in TRENEMY02.iter().take(3) {
        w.hunt(script, |w| {
            let i = TRENEMY02.iter().position(|s| s == script).unwrap();
            w.item(&(51 + i).to_string()) > 0
        });
    }
    tier!(10, "active", "giao 3 mảnh");
    w.pv.world = 49;
    w.talk(TRNPC02, &[]);
    assert_eq!(w.task(4), 20 * 256);
    relog(&mut w);
    w.pv.stats.level = 20;
    tier!(20, "ready", "Ô Hợp Tát");
    w.call(TRNPC03, "main");
    for cb in ["L20_get_fail", "L20_get_pre", "L20_get_yes"] {
        w.call(TRNPC03, cb);
        if cb != "L20_get_yes" {
            tier!(20, "active", "Ô Hợp Tát");
        }
    }
    tier!(20, "active", "đứa bé");
    w.call(TRNPC04, "no");
    w.call(TRNPC04, "L20_Q1_true");
    w.call(TROBJ05, "main");
    w.call(TROBJ06, "main");
    w.call(TRNPC04, "main");
    tier!(20, "active", "giao Nhật Nguyệt");
    w.talk(TRNPC03, &[]);
    assert_eq!(w.task(4), 30 * 256);
    w.pv.stats.level = 30;
    pick(&mut w, TR05, "L30_get_yes");
    tier!(30, "active", "4 viên");
    w.call(TRNPC03, "L30_deliver_yes");
    w.call(TR06, "select");
    for (i, script) in GEM.iter().enumerate() {
        w.hunt(script, |w| w.item(&(59 + i).to_string()) == 1);
    }
    tier!(30, "active", "giao đủ 4");
    w.talk(TR05, &[]);
    assert_eq!(w.task(4), 40 * 256);
    w.pv.stats.level = 40;
    pick(&mut w, TR07, "L40_get_yes");
    w.call(TRNPC03, "L40_deliver_yes");
    w.hunt(TARGET, |w| w.item("159") == 1);
    tier!(40, "active", "giao mật thư");
    w.call(TR07, "main");
    w.call(TR07, "L40_prise");
    assert_eq!(w.task(4), 50 * 256);
    w.pv.stats.level = 50;
    pick(&mut w, TR08, "yes");
    for i in 0..3 {
        w.hunt(GUARD[i], |w| w.item(&(160 + i).to_string()) == 1);
        w.call(CHEST[i], "main");
        tier!(50, "active", if i == 2 { "báo đã cứu" } else { "Thiết Tháp" });
    }
    w.talk(TR08, &[]);
    assert_eq!(w.task(4), 60 * 256);
    w.pv.stats.level = 49;
    tier!(60, "locked", "cấp 50");
    w.pv.stats.level = 50;
    pick(&mut w, TR09, "L60_get_yes");
    w.pv.stats.cash = 2000;
    tier!(60, "active", "5 thanh");
    let dialog = w.call(BLACKSMITH, "main");
    let cb = match dialog {
        Some(LuaDialog::Select { options, .. }) => {
            options.iter().find(|(s, _)| s.contains("nói giúp")).unwrap().1.clone()
        }
        _ => panic!("{dialog:?}"),
    };
    w.call(BLACKSMITH, &cb);
    tier!(60, "active", "Trương quả phụ");
    w.call(WIDOW, "main");
    w.call(BLACKSMITH, "main");
    for cb in ["L60_sub2_Q2", "L60_sub2_Q3", "L60_sub2_Q4", "L60_sub2_Q5", "L60_sub2_prise"] {
        w.call(SCHOLAR, cb);
    }
    w.call(GAMBLER, "main");
    w.call(GAMBLER, "select");
    pick(&mut w, DONGMEI, "L60_sub3_yes");
    tier!(60, "active", "Tiểu Hải");
    w.call(XIAOHAI, "main");
    w.call(DONGMEI, "main");
    for cb in ["yes1", "yes2", "yes3"] {
        pick(&mut w, BEGGAR, cb);
    }
    for id in 127..=131 {
        assert_eq!(w.item(&id.to_string()), 1);
    }
    tier!(60, "active", "báo đã đủ");
    w.talk(TR09, &[]);
    assert_eq!(w.task(4), 60 * 256 + 50);
    relog(&mut w);
    w.call(TRAP_TO_SANCTUM1, "main");
    for boss in SANCTUM1_BOSSES {
        w.call(boss, "OnDeath");
    }
    assert_eq!(w.task(28) & 15, 15);
    tier!(60, "active", "Thánh Động 1");
    w.call(TRAP_TO_SANCTUM2, "main");
    w.hunt(SANCTUM2_BOSS, |w| w.item("102") == 1);
    tier!(60, "active", "Mở rương");
    w.call(SANCTUM2_CHEST, "main");
    w.call(TR09, "main");
    w.call(TR09, "L60_prise");
    assert_eq!(w.task(4), 70 * 256);
    assert_eq!(w.pv.stats.faction, "");
    w.pv.stats.level = 60;
    w.pv.stats.cash = 50_000;
    check!("Trùng phản Thiên Nhẫn", "ready", "50.000");
    w.call(TR09, "main");
    w.call(TR09, "return_sele");
    w.call(TR09, "return_yes");
    check!("Trùng phản Thiên Nhẫn", "active", "50.000");
    pick(&mut w, TR09, "return_complete");
    assert_eq!(w.task(4), 80 * 256);
    assert_eq!(w.pv.stats.faction, "tianren");
    assert_eq!(w.pv.stats.cash, 0);
    w.call(TR09, "goff_yes");
    assert_eq!(w.task(4), 70 * 256);
    assert_eq!(w.pv.stats.faction, "");
    w.pv.world = 45;

    w.call(TRNPC01, "get_yes");
    check!("Ký danh đệ tử Thiên Nhẫn", "active", "Hoa Sơn");
    w.pv.stats.cash = 500;
    w.call(TRNPC03, "W30_deliver_yes");
    w.hunt(WIND_ENEMY, |w| w.item("50") == 1);
    w.call(TRNPC01, "main");
    assert_eq!(w.task(30) & 255, 127);
    relog(&mut w);
    w.pv.stats.level = 90;
    w.pv.stats.add_repute(250);
    check!("Nhiệm vụ Thiên Nhẫn cấp 90", "ready", "Lưu Viên Ngoại");
    w.call(LIU, "U127_get");
    check!("Nhiệm vụ Thiên Nhẫn cấp 90", "active", "Hoàn Nhan Tuyết Y");
    // Mất lệnh bài 374 -> F12 chỉ quay lại Lưu Viên Ngoại lấy lại.
    {
        let mut lost = w.pv.stats.clone();
        assert!(lost.remove_quest_item(374));
        let e = guide
            .build_entries(w.pv.world, &lost)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Nhẫn cấp 90")
            .unwrap();
        assert!(e.location.contains("Lưu Viên Ngoại"), "{e:?}");
    }
    w.call(TR05, "Uworld127_killer");
    check!("Nhiệm vụ Thiên Nhẫn cấp 90", "active", "Đại điêu");
    w.hunt(BIRD, |w| w.item("369") == 1);
    check!("Nhiệm vụ Thiên Nhẫn cấp 90", "active", "Hoàn Nhan Tuyết Y");
    w.call(TR05, "Uworld127_over");
    assert_eq!(w.task(127), 110);
    w.call(LIU, "U127_finish");
    assert_eq!(w.task(127), 255);
    assert_eq!(w.pv.stats.have_magic(361), 1, "thiếu kỹ năng 9x Thiên Nhẫn 361");
    assert_eq!(w.pv.stats.have_magic(362), 1, "thiếu kỹ năng 9x Thiên Nhẫn 362");
    assert_eq!(w.pv.stats.have_magic(391), 0, "thiếu kỹ năng 9x Thiên Nhẫn 391");
    for id in [715, 1075, 1076] {
        assert_eq!(w.pv.stats.have_magic(id), -1);
    }
    let rep = w.pv.stats.repute();
    w.call(LIU, "main");
    assert_eq!(w.pv.stats.repute(), rep);
    assert!(!guide.build_entries(w.pv.world, &w.pv.stats).iter().any(|e| e.title == "Nhiệm vụ Thiên Nhẫn cấp 90"));
    relog(&mut w);
    assert_eq!(w.task(127), 255);
}

const TRNPC01: &str =
    r"\script\中原北区\天忍教\天忍教室外\npc\trnpc01\trnpc01.lua";
const WIND_ENEMY: &str = r"\script\西北南区\华山\npc\trenemy01_2\trenemy01_2.lua";

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_other_faction_ending_580() {
    let root = data(&[LIU, TR05]).expect("cần dữ liệu Thiên Nhẫn");
    let mut w = Walk::new(root, 37, 3, 0, 90);
    w.pv.stats.faction = "shaolin".into();
    w.pv.stats.camp = 4;
    w.pv.stats.tasks.insert(4, 0);
    w.pv.stats.tasks.insert(127, 30);
    w.call(TR05, "Uworld127_over");
    assert_eq!(w.task(127), 100);
    w.call(LIU, "U127_finish");
    assert_eq!(w.task(127), 245);
    let rep = w.pv.stats.repute();
    let dialog = w.call(LIU, "main");
    assert!(!matches!(dialog, Some(LuaDialog::Talk { ref callback, .. }) if callback == "U127_finish"));
    assert_eq!((w.task(127), w.pv.stats.repute()), (245, rep));
    for id in [361, 362, 391, 715, 1075, 1076] {
        assert_eq!(w.pv.stats.have_magic(id), -1);
    }
}
