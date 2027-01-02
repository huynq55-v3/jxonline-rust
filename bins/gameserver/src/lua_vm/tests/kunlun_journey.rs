//! Hành trình Côn Lôn qua Lua VM, gồm lưu/đọc RoleData tại các mốc.

use super::*;

const BASE: &str = r"\script\西北北区\昆仑派";
const XIAO: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_小寒.lua";
const TANXI: &str =
    r"\script\西北北区\昆仑派\昆仑派\npc\路人_叹息老人.lua";
const ZHU: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_朱缺.lua";
const LIAN: &str = r"\script\西北北区\昆仑派\紫微殿\npc\路人_青莲子.lua";
const YUHENG: &str =
    r"\script\西北北区\昆仑派\天微殿\npc\路人_玉衡子.lua";
const MASTER: &str = r"\script\西北北区\昆仑派\正殿\npc\路人_璇玑子.lua";
const TONG: &str =
    r"\script\西北北区\昆仑派\昆仑派\npc\路人_童夕颜.lua";
const SHAO: &str =
    r"\script\西北北区\昆仑派\昆仑派\npc\路人_邵玉飞.lua";
const YU: &str = r"\script\西北北区\昆仑派\昆仑派\npc\路人_鱼素真.lua";
const SHAO_BOSS: &str =
    r"\script\西北北区\昆仑派\昆仑后山\npc\战斗_邵玉飞.lua";
const YU_BOSS: &str =
    r"\script\西北北区\昆仑派\昆仑后山\npc\战斗_鱼素真.lua";

fn relog(p: &mut ScriptPlayerView, root: &DataRoot, tables: &PlayerTables) {
    use crate::listen::Role;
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
    let bytes = serde_json::to_vec(&role.to_role_data("kunlun")).unwrap();
    let saved = serde_json::from_slice(&bytes).unwrap();
    let loaded = Role::from_role_data(
        &saved,
        tables,
        &jx_legacy_loader::load_item_catalog(root),
        &HashMap::new(),
        (p.world, p.x, p.y),
    );
    assert_eq!(loaded.stats.tasks, p.stats.tasks);
    p.stats = loaded.stats;
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn kunlun_continuous_journey_578() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = (0..=250)
        .map(|id| (id, (1530, 3228)))
        .collect::<HashMap<_, _>>();
    let mut stats = CharacterStats::new_wood(&tables);
    stats.series = 4;
    stats.level = 10;
    stats.camp = 0;
    stats.cur_camp = 0;
    let mut p = ScriptPlayerView {
        name: "Côn Lôn".into(),
        team: Default::default(),
        world: 53,
        x: 0,
        y: 0,
        stats,
    };
    let (_, _, guide) = crate::module::quest_guide::tests::build_index_for_worlds(&[
        122, 125, 126, 127, 128, 129, 130, 131, 132, 135, 136, 137, 138, 139, 140, 141, 145, 228,
    ])
    .expect("cần bản đồ Côn Lôn");
    macro_rules! guide {
        ($title:expr, $status:expr, $text:expr) => {{
            let entries = guide.build_entries(p.world, &p.stats);
            let entry = entries
                .iter()
                .find(|e| e.title == ($title).to_string())
                .unwrap_or_else(|| panic!("thiếu F12: {}", $title));
            assert_eq!(entry.status, $status, "{entry:?}");
            assert!(entry.location.contains('('), "F12 thiếu tọa độ: {entry:?}");
            assert!(
                entry.desc.contains($text) || entry.location.contains($text),
                "{entry:?}"
            );
        }};
    }
    macro_rules! run {
        ($path:expr, $cb:expr) => {
            run_script(&root, &tables, &worlds, $path, $cb, &mut p).unwrap()
        };
    }
    macro_rules! task {
        ($value:expr) => {{
            assert_eq!(p.stats.tasks.get(&9).copied(), Some($value));
            if p.stats.faction == "kunlun" && $value < 70 * 256 {
                let tier = (($value / 256) / 10 * 10).clamp(10, 60);
                let title = format!("Nhiệm vụ Côn Lôn cấp {tier}");
                let status = if $value > tier * 256 {
                    "active"
                } else if p.stats.level >= tier.min(50) {
                    "ready"
                } else {
                    "locked"
                };
                guide!(&title, status, "");
            }
        }};
    }
    macro_rules! back {
        ($path:expr) => {{
            let before = p.stats.tasks.clone();
            let skills: Vec<_> = p.stats.skills.iter().map(|s| (s.id, s.level, s.exp)).collect();
            let repute = p.stats.repute();
            run!($path, "main");
            assert_eq!(p.stats.tasks, before, "nộp lặp không đổi tiến độ");
            assert_eq!(p.stats.skills.iter().map(|s| (s.id, s.level, s.exp)).collect::<Vec<_>>(), skills, "không nhận kỹ năng lặp");
            assert_eq!(p.stats.repute(), repute, "không nhận danh vọng lặp");
        }};
    }
    run!(
        r"\script\global\各派接引弟子\昆仑接引弟子.lua",
        "enroll_select"
    );
    run!(
        r"\script\global\各派接引弟子\昆仑接引弟子.lua",
        "go"
    );
    task!(10 * 256);
    p.world = 131;
    run!(XIAO, "L10_get_talk");
    task!(10 * 256 + 10);
    guide!("Nhiệm vụ Côn Lôn cấp 10", "active", "5 vị thuốc");
    p.world = 140;
    let mob =
        r"\script\西北北区\药王谷\药王谷\npc\战斗_kll10_动物.lua";
    for _ in 0..300 {
        if (112..=116).all(|id| p.stats.quest_item_count(id) > 0) {
            break;
        }
        run!(mob, "OnDeath");
    }
    assert!((112..=116).all(|id| p.stats.quest_item_count(id) > 0));
    relog(&mut p, &root, &tables);
    assert!((112..=116).all(|id| p.stats.quest_item_count(id) > 0));
    p.world = 131;
    guide!("Nhiệm vụ Côn Lôn cấp 10", "active", "giao đủ 5 vị thuốc");
    run!(XIAO, "main");
    task!(20 * 256);
    back!(XIAO);
    relog(&mut p, &root, &tables);
    p.stats.level = 20;
    run!(TANXI, "L20_get_yes");
    task!(20 * 256 + 10);
    guide!("Nhiệm vụ Côn Lôn cấp 20", "active", "lạc đà");
    p.world = 141;
    for _ in 0..300 {
        if p.stats.quest_item_count(7) > 0 {
            break;
        }
        run!(
            r"\script\西北北区\药王谷\药王洞一层\npc\战斗_kll20_土匪.lua",
            "OnDeath"
        );
    }
    assert_eq!(p.stats.quest_item_count(7), 1);
    p.world = 131;
    guide!("Nhiệm vụ Côn Lôn cấp 20", "active", "giao xương đầu lạc đà");
    run!(TANXI, "L20_prise");
    task!(30 * 256);
    back!(TANXI);
    p.stats.level = 30;
    run!(ZHU, "L30_get_yes");
    task!(30 * 256 + 10);
    guide!("Nhiệm vụ Côn Lôn cấp 30", "active", "Dạ Minh Châu");
    p.world = 145;
    for _ in 0..300 {
        if p.stats.quest_item_count(111) >= 3 {
            break;
        }
        run!(
            r"\script\西北北区\药王谷\雪豹洞一层\npc\战斗_kll30_雪豹.lua",
            "OnDeath"
        );
    }
    assert_eq!(p.stats.quest_item_count(111), 3);
    p.world = 131;
    guide!("Nhiệm vụ Côn Lôn cấp 30", "active", "giao 3 viên Dạ Minh Châu");
    run!(ZHU, "main");
    task!(40 * 256);
    back!(ZHU);
    p.stats.level = 40;
    p.world = 139;
    run!(LIAN, "L40_get_yes");
    task!(40 * 256 + 10);
    p.world = 135;
    let bandit = r"\script\西北北区\昆仑派\见性峰山洞\npc";
    run!(
        &format!(r"{bandit}\战斗_kll40_山贼小头目.lua"),
        "OnDeath"
    );
    task!(40 * 256 + 20);
    guide!("Nhiệm vụ Côn Lôn cấp 40", "active", "thủ lĩnh");
    for _ in 0..300 {
        if p.stats.quest_item_count(212) > 0 {
            break;
        }
        run!(
            &format!(r"{bandit}\战斗_kll40_山贼首领.lua"),
            "OnDeath"
        );
    }
    assert_eq!(p.stats.quest_item_count(212), 1);
    guide!("Nhiệm vụ Côn Lôn cấp 40", "active", "Mở bảo rương");
    run!(
        r"\script\西北北区\昆仑派\见性峰山洞\obj\捡拾_kll40_宝箱.lua",
        "main"
    );
    assert_eq!(p.stats.quest_item_count(9), 1);
    p.world = 139;
    guide!("Nhiệm vụ Côn Lôn cấp 40", "active", "giao Huyết Hồn Thần Kiếm");
    run!(LIAN, "L40_prise");
    task!(50 * 256);
    back!(LIAN);
    relog(&mut p, &root, &tables);
    p.stats.level = 50;
    p.world = 137;
    run!(YUHENG, "L50_get_yes");
    task!(50 * 256 + 64);
    guide!("Nhiệm vụ Côn Lôn cấp 50", "active", "Đại Tuyết Quái");
    p.world = 132;
    for n in 1..=5 {
        let path =
            format!(r"{BASE}\冰穴山洞\npc\战斗_kll50_大雪怪{n:02}.lua");
        run!(&path, "OnDeath");
        if n < 5 { guide!("Nhiệm vụ Côn Lôn cấp 50", "active", &format!("{n}/5")); }
        let before = p.stats.tasks[&9];
        run!(&path, "OnDeath");
        task!(before);
    }
    task!(50 * 256 + 127);
    run!(
        &format!(r"{BASE}\冰穴山洞\npc\战斗_kll50_冰穴怪人.lua"),
        "OnDeath"
    );
    assert_eq!(p.stats.quest_item_count(10), 1);
    p.world = 137;
    guide!("Nhiệm vụ Côn Lôn cấp 50", "active", "giao nắm tóc");
    run!(YUHENG, "main");
    task!(60 * 256);
    back!(YUHENG);
    p.world = 138;
    run!(MASTER, "L60_get_yes");
    task!(60 * 256 + 10);
    p.world = 122;
    run!(
        r"\script\西北北区\黄河源头\黄河源头\npc\路人_kll60_老者.lua",
        "main"
    );
    task!(60 * 256 + 20);
    guide!("Nhiệm vụ Côn Lôn cấp 60", "active", "Lưu Tiên");
    let river = r"\script\西北北区\黄河源头";
    for (i, (floor, name)) in [
        ("一", "中原山贼首领"),
        ("二", "西南山贼首领"),
        ("三", "江南山贼首领"),
        ("四", "西北山贼首领"),
        ("五", "山贼首领"),
    ]
    .iter()
    .enumerate()
    {
        p.world = 125 + i as i32;
        let path = format!(r"{river}\留仙洞{floor}层\npc\战斗_kll60_{name}.lua");
        let id = 11 + i as u16;
        for _ in 0..300 {
            if p.stats.quest_item_count(id) > 0 {
                break;
            }
            run!(&path, "OnDeath");
        }
        assert_eq!(p.stats.quest_item_count(id), 1);
        if i < 4 { guide!("Nhiệm vụ Côn Lôn cấp 60", "active", &format!("{}/5", i + 1)); }
    }
    p.world = 130;
    guide!("Nhiệm vụ Côn Lôn cấp 60", "active", "Mở bảo rương");
    run!(
        &format!(r"{river}\留仙洞六层\obj\捡拾_kll60_宝箱.lua"),
        "main"
    );
    assert_eq!(p.stats.quest_item_count(16), 1);
    p.world = 138;
    guide!("Nhiệm vụ Côn Lôn cấp 60", "active", "giao Ngũ Sắc Thạch");
    run!(MASTER, "L60_prise");
    task!(70 * 256);
    assert_eq!(p.stats.camp, 4);
    assert!(!guide
        .build_entries(p.world, &p.stats)
        .iter()
        .any(|e| e.title == "Nhiệm vụ Côn Lôn cấp 60"));
    assert!(p.stats.faction.is_empty());
    back!(MASTER);
    relog(&mut p, &root, &tables);
    run!(TONG, "enroll_get_yes");
    guide!("Ký danh đệ tử Côn Lôn", "active", "Sơn Lý Hồng");
    p.world = 136;
    run!(
        &format!(r"{BASE}\快活林迷宫\obj\捡拾_klen_山里红.lua"),
        "main"
    );
    run!(
        &format!(r"{BASE}\快活林迷宫\npc\战斗_klen_金丝猴王.lua"),
        "OnDeath"
    );
    p.world = 131;
    guide!("Ký danh đệ tử Côn Lôn", "active", "Đồng Tịch Nhan");
    run!(TONG, "Uworld31_get_Monkey");
    guide!("Ký danh đệ tử Côn Lôn", "active", "Tuyền Cơ Tử");
    p.world = 138;
    run!(MASTER, "enroll_prise");
    assert_eq!((p.stats.tasks[&31] >> 8) & 255, 127);
    back!(MASTER);
    relog(&mut p, &root, &tables);
    p.stats.level = 60;
    guide!("Trùng phản Côn Lôn", "ready", "50.000");
    p.stats.cash = 50_000;
    run!(MASTER, "return_select");
    run!(MASTER, "return_yes");
    task!(70 * 256 + 20);
    guide!("Trùng phản Côn Lôn", "active", "50.000");
    run!(MASTER, "return_complete");
    task!(80 * 256);
    assert_eq!(p.stats.cash, 0);
    assert_eq!(p.stats.faction, "kunlun");
    for id in [182, 275, 630] {
        assert!(p.stats.have_magic(id) >= 0);
    }
    back!(MASTER);
    relog(&mut p, &root, &tables);
    p.stats.level = 90;
    guide!("Nhiệm vụ Côn Lôn cấp 90", "locked", "hạ sơn");
    run!(MASTER, "goff_yes");
    assert_eq!(p.stats.faction, "");
    task!(70 * 256);
    back!(MASTER);
    p.stats.level = 90;
    p.stats.add_repute(250);
    p.world = 131;
    guide!("Nhiệm vụ Côn Lôn cấp 90", "ready", "Thán Tức");
    run!(TANXI, "Uworld130_yes");
    guide!("Nhiệm vụ Côn Lôn cấp 90", "active", "Thiếu Ngọc Phi");
    run!(SHAO, "Uworld130_find");
    guide!("Nhiệm vụ Côn Lôn cấp 90", "active", "Thán Tức");
    run!(TANXI, "Uworld130_help");
    guide!("Nhiệm vụ Côn Lôn cấp 90", "active", "Hậu sơn");
    assert_eq!(p.stats.tasks[&130], 30);
    p.world = 228;
    run!(SHAO_BOSS, "OnDeath");
    assert_eq!(p.stats.tasks[&130], 33);
    guide!("Nhiệm vụ Côn Lôn cấp 90", "active", "Ngư Tố Trân");
    run!(YU_BOSS, "OnDeath");
    assert_eq!(p.stats.tasks[&130], 40);
    guide!("Nhiệm vụ Côn Lôn cấp 90", "active", "Thán Tức");
    p.world = 131;
    run!(TANXI, "Uworld130_finish");
    assert_eq!(p.stats.tasks[&130], 255);
    assert!(!guide
        .build_entries(p.world, &p.stats)
        .iter()
        .any(|e| e.title == "Nhiệm vụ Côn Lôn cấp 90"));
    for id in [372, 375, 394] {
        assert!(p.stats.have_magic(id) >= 0);
    }
    for id in [717, 1080, 1081] {
        assert_eq!(p.stats.have_magic(id), -1);
    }
    back!(TANXI);
    relog(&mut p, &root, &tables);
    assert_eq!(p.stats.tasks[&130], 255);
    assert!(!guide
        .build_entries(p.world, &p.stats)
        .iter()
        .any(|e| e.title == "Nhiệm vụ Côn Lôn cấp 90"));
}
