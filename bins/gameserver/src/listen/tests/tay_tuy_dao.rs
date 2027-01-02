//! Kiểm chứng dữ liệu Tẩy Tủy đảo (242-318), NPC/cọc tập đánh, 12 trap và bản vá SHXT (#843).

use super::*;
use std::collections::HashSet;
use std::path::Path;

const CLEARSKILL_SCRIPTS: [&str; 7] = [
    r"\script\missions\clearskill\head.lua",
    r"\script\missions\clearskill\clearhole.lua",
    r"\script\missions\clearskill\testhole.lua",
    r"\script\missions\clearskill\mission.lua",
    r"\script\missions\clearskill\timer.lua",
    r"\script\missions\clearskill\camperman.lua",
    r"\script\missions\clearskill\playerdeath.lua",
];

const NPC_THICH_MINH: &str =
    r"\script\global\dac_thu_dung_dia\mong_canh\npc\lo_nhan_ban_tang.lua";
const NPC_DUOC_PHIEN: &str =
    r"\script\global\dac_thu_dung_dia\mong_canh\npc\lo_nhan_duoc_phien.lua";

const ISLAND_TRAPS: [&str; 8] = [
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_1.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_2.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_3.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\chien_dau_thiet_hoan_diem_4.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\mong_canh_to_mong_canh_son_dong_1.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\mong_canh_to_mong_canh_son_dong_2.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\mong_canh_to_mong_canh_son_dong_3.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh\trap\mong_canh_to_mong_canh_son_dong_4.lua",
];

const CAVE_TRAPS: [&str; 4] = [
    r"\script\global\dac_thu_dung_dia\mong_canh_son_dong\trap\mong_canh_son_dong_to_mong_canh_1.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh_son_dong\trap\mong_canh_son_dong_to_mong_canh_2.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh_son_dong\trap\mong_canh_son_dong_to_mong_canh_3.lua",
    r"\script\global\dac_thu_dung_dia\mong_canh_son_dong\trap\mong_canh_son_dong_to_mong_canh_4.lua",
];

fn trap_id_of(vpath: &str) -> u32 {
    let gbk = jx_data::encode_gbk(&jx_data::ten_file::to_original(vpath));
    jx_pak::file_name_to_id(&gbk)
}

fn find_tab_script(text: &str, target_id: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut cols = line.split('\t');
        let id = cols.next()?.trim().trim_start_matches('\u{feff}');
        let script = cols.next()?.trim();
        (id == target_id).then(|| script.to_ascii_lowercase())
    })
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_tuy_dao_maps_242_318_configs_npcs_dummies_and_traps_load_cleanly_843() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let (root, start, ..) = crate::open_data(data.to_str().unwrap(), None).expect("data/server");

    // 1. WorldSet.ini + MapList.ini có đủ 77 map 242..=318.
    let all_ids: Vec<i32> = (242..=318).collect();
    let (all_slots, _) = crate::find_maps(&root, Some(&all_ids));
    assert_eq!(all_slots.len(), 77, "thiếu map 242..=318 trong WorldSet.ini/MapList.ini");
    let slot_ids: HashSet<i32> = all_slots.iter().map(|s| s.id).collect();
    for wid in 242..=318 {
        assert!(slot_ids.contains(&wid), "thiếu map {wid} trong WorldSet.ini");
    }

    // 2. RevivePos.ini có điểm hồi sinh [242]..[248] -> 1 = (51680, 102400).
    let (rev_pos, _) = load_revive_positions(&root);
    for wid in 242..=248 {
        assert_eq!(
            rev_pos.get(&(wid, 1)),
            Some(&(51680, 102400)),
            "RevivePos.ini thiếu/lệch [{wid}] mục 1"
        );
    }

    // 3. missions.txt (ID 10) và timertask.txt (ID 20) khớp clearskill.
    let missions_txt = root
        .read_text(r"\settings\task\missions.txt")
        .expect("missions.txt");
    assert_eq!(
        find_tab_script(&missions_txt, "10").as_deref(),
        Some(r"\script\missions\clearskill\mission.lua"),
        "missions.txt thiếu/lệch Mission ID 10"
    );

    let timer_txt = root
        .read_text(r"\settings\timertask.txt")
        .expect("timertask.txt");
    assert_eq!(
        find_tab_script(&timer_txt, "20").as_deref(),
        Some(r"\script\missions\clearskill\timer.lua"),
        "timertask.txt thiếu/lệch Timer ID 20"
    );

    // 4. Nạp 7 map đảo (242..=248) + 8 map sơn động đại diện cho đủ 7 thành (249..318).
    let sample_maps = [242, 243, 244, 245, 246, 247, 248, 249, 259, 269, 279, 289, 299, 309, 318];
    let (slots, tables) = crate::find_maps(&root, Some(&sample_maps));
    assert_eq!(slots.len(), sample_maps.len());
    let maps = crate::load_maps(&root, &slots);
    assert_eq!(maps.len(), sample_maps.len());
    let world = build_world(
        root,
        &maps,
        None,
        start,
        Modules::of_pack(&[]).unwrap(),
        tables,
        None,
        None,
    );

    // Kiểm tra tên map và tọa độ hồi sinh không bị chặn vật cản trên 7 đảo.
    for wid in 242..=248 {
        assert_eq!(world.map_names.label(wid), "Tẩy Tủy Đảo", "tên map {wid}");
        let (reg, cell) = jx_data::locate(51680, 102400);
        let grid = world
            .obstacles
            .get(&(wid, reg.0, reg.1))
            .unwrap_or_else(|| panic!("map {wid} thiếu vùng hồi sinh {reg:?}"));
        assert!(
            !jx_data::is_blocked(grid, cell),
            "map {wid} điểm hồi sinh (51680, 102400) bị chặn"
        );
    }
    for wid in [249, 259, 269, 279, 289, 299, 309, 318] {
        let label = world.map_names.label(wid);
        assert!(
            label.contains("Tẩy Tủy đảo sơn động"),
            "map {wid} tên không phải tiếng Việt: {label}"
        );
    }

    // 5. Kiểm tra NPC Thích Minh, Dược sư và 3 loại cọc tập đánh (3000 / 10000 / 30000 máu) trên đảo 242.
    let npcs = world.npcs.lock().unwrap();
    let island_npcs: Vec<_> = npcs.iter().filter(|n| n.world == 242).collect();
    assert!(!island_npcs.is_empty(), "map 242 không có NPC nào");

    let has_thich_minh = island_npcs.iter().any(|n| {
        n.script
            .to_ascii_lowercase()
            .ends_with(r"lo_nhan_ban_tang.lua")
    });
    assert!(has_thich_minh, "map 242 thiếu NPC lo_nhan_ban_tang.lua (Thích Minh)");

    let has_duoc_phien = island_npcs.iter().any(|n| {
        n.script
            .to_ascii_lowercase()
            .ends_with(r"lo_nhan_duoc_phien.lua")
    });
    assert!(has_duoc_phien, "map 242 thiếu NPC lo_nhan_duoc_phien.lua");

    let dummies: HashSet<(i32, i32)> = island_npcs
        .iter()
        .filter(|n| n.kind == 0)
        .map(|n| (n.template, n.hp_max))
        .collect();
    for (tpl, expected_hp, label) in [
        (585, 3000, "Cọc gỗ"),
        (587, 10000, "Bao cát"),
        (586, 30000, "Mộc nhân"),
    ] {
        assert!(
            dummies.contains(&(tpl, expected_hp)),
            "map 242 thiếu {label} (template={tpl}, hp_max={expected_hp}); thấy: {dummies:?}"
        );
    }

    // 6. Kiểm tra đủ 12 trap khớp bảng băm ten_file.tsv và gắn thực tế vào map 242 / 249.
    let island_trap_ids: HashSet<u32> = maps
        .iter()
        .find(|m| m.id == 242)
        .unwrap()
        .traps
        .values()
        .copied()
        .collect();
    for vpath in ISLAND_TRAPS {
        let tid = trap_id_of(vpath);
        assert!(
            world.trap_scripts.contains_key(&tid),
            "world.trap_scripts thiếu trap đảo {vpath} (0x{tid:08x})"
        );
        assert!(
            island_trap_ids.contains(&tid),
            "Region_S map 242 thiếu trap {vpath} (0x{tid:08x})"
        );
    }

    let cave_trap_ids: HashSet<u32> = maps
        .iter()
        .find(|m| m.id == 249)
        .unwrap()
        .traps
        .values()
        .copied()
        .collect();
    for vpath in CAVE_TRAPS {
        let tid = trap_id_of(vpath);
        assert!(
            world.trap_scripts.contains_key(&tid),
            "world.trap_scripts thiếu trap động {vpath} (0x{tid:08x})"
        );
        assert!(
            cave_trap_ids.contains(&tid),
            "Region_S map 249 thiếu trap {vpath} (0x{tid:08x})"
        );
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_tuy_dao_scripts_are_shxt_clean_and_compile_in_lua_vm_843() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let root = DataRoot::open(&data).expect("data/server");

    // 1. Kiểm tra bản vá SHXT trong lo_nhan_ban_tang.lua, clearhole.lua và head.lua.
    let ban_tang = root.read_text(NPC_THICH_MINH).expect("lo_nhan_ban_tang.lua");
    assert!(
        !ban_tang.contains("OnCanCel"),
        "lo_nhan_ban_tang.lua vẫn còn lỗi gõ nhầm OnCanCel"
    );
    assert!(
        ban_tang.contains("function OnCancel()"),
        "lo_nhan_ban_tang.lua thiếu hàm OnCancel()"
    );

    let clearhole = root
        .read_text(r"\script\missions\clearskill\clearhole.lua")
        .expect("clearhole.lua");
    for forbidden in [
        "CSP_JEnterClearMap_Skill2",
        "CSP_JEnterClearMap_Prop2",
        "CSP_JEnterClearMap_All2",
        "2390",
        "2391",
        "Bạch Ngọc",
        "Tử Ngọc",
    ] {
        assert!(
            !clearhole.contains(forbidden),
            "clearhole.lua vẫn còn phần hậu SHXT: {forbidden}"
        );
    }

    // 2. Biên dịch và nạp toàn bộ 21 script Tẩy Tủy đảo qua Lua VM để đảm bảo không lỗi cú pháp/Include.
    let tables = jx_legacy_loader::load_player_tables(&root);
    let worlds = HashMap::new();
    let mut player = crate::lua_vm::ScriptPlayerView {
        name: "TayTuyCheck".into(),
        team: Default::default(),
        world: 242,
        x: 51680,
        y: 102400,
        stats: CharacterStats::new_wood(&tables),
    };

    let all_scripts = CLEARSKILL_SCRIPTS
        .iter()
        .chain([NPC_THICH_MINH, NPC_DUOC_PHIEN].iter())
        .chain(ISLAND_TRAPS.iter())
        .chain(CAVE_TRAPS.iter());
    for script in all_scripts {
        let res = crate::lua_vm::run_script(&root, &tables, &worlds, script, "__nonexistent_syntax_check__", &mut player);
        assert!(
            res.is_ok(),
            "script {script} lỗi nạp/biên dịch Lua: {:?}",
            res.err()
        );
    }
}

const STATION_SCRIPT: &str = r"\script\global\station.lua";
const CLEARHOLE_SCRIPT: &str = r"\script\missions\clearskill\clearhole.lua";
const HEART_HEAD_SCRIPT: &str = r"\script\item\heart_head.lua";

const SEVEN_CITIES: [(i32, i32, i32); 7] = [
    (1, 242, 1),   // Phượng Tường -> đảo 242
    (11, 243, 2),  // Thành Đô -> đảo 243
    (162, 244, 3), // Đại Lý -> đảo 244
    (37, 245, 4),  // Biện Kinh -> đảo 245
    (78, 246, 5),  // Tương Dương -> đảo 246
    (80, 247, 6),  // Dương Châu -> đảo 247
    (176, 248, 7), // Lâm An -> đảo 248
];

fn add_quest_jewels(
    catalog: &ItemCatalog,
    stats: &mut CharacterStats,
    detail: u16,
    count: usize,
    uid_seq: &mut u32,
) {
    for _ in 0..count {
        *uid_seq += 1;
        let item = catalog
            .make_lua_item(crate::item::ITEM_GENRE_QUEST, detail, 0, 1, 0, *uid_seq)
            .unwrap_or_else(|| panic!("thiếu quest item detail={detail}"));
        stats.add_to_bag(item).expect("còn ô trống hành trang");
    }
}

fn make_city_player(tables: &PlayerTables, world: i32, level: i32, camp: i32) -> crate::lua_vm::ScriptPlayerView {
    let mut stats = CharacterStats::new_wood(tables);
    stats.level = level;
    stats.camp = camp;
    stats.cur_camp = camp;
    stats.faction = if camp == 0 { String::new() } else { "少林派".into() };
    stats.rev_pos = (world, 1);
    crate::lua_vm::ScriptPlayerView {
        name: "TayTuyHero".into(),
        team: crate::lua_vm::ScriptTeamView {
            id: 1,
            is_leader: true,
            members: vec![1, 2],
        },
        world,
        x: 51200,
        y: 102400,
        stats,
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_tuy_dao_seven_cities_gates_free_and_jewel_entries_844() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let root = DataRoot::open(&data).expect("data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let catalog = jx_legacy_loader::load_item_catalog(&root);

    let mut worlds: HashMap<i32, (i32, i32)> = HashMap::new();
    for (city, island, _) in SEVEN_CITIES {
        worlds.insert(city, (51200, 102400));
        worlds.insert(island, (51680, 102400));
    }

    // 1. Chặn cấp < 50 và bạch danh (camp == 0).
    let mut low_lv = make_city_player(&tables, 1, 49, 1);
    let out = crate::lua_vm::run_script(&root, &tables, &worlds, STATION_SCRIPT, "GotoClearSkillMap", &mut low_lv).unwrap();
    assert!(out.warped.is_none());
    assert!(matches!(out.dialog, Some(crate::lua_vm::LuaDialog::Talk { ref pages, .. }) if pages.iter().any(|p| p.contains("50"))));

    let mut white = make_city_player(&tables, 1, 60, 0);
    let out = crate::lua_vm::run_script(&root, &tables, &worlds, STATION_SCRIPT, "GotoClearSkillMap", &mut white).unwrap();
    assert!(out.warped.is_none());
    assert!(matches!(out.dialog, Some(crate::lua_vm::LuaDialog::Talk { ref pages, .. }) if pages.iter().any(|p| p.contains("kỹ năng"))));

    // 2. Vào miễn phí từ đủ 7 thành qua station.lua -> CSP_FreeEnterClearMap, rồi rời đảo về đúng thành.
    for (city, island, _) in SEVEN_CITIES {
        let mut p = make_city_player(&tables, city, 60, 1);
        p.stats.rev_pos = (city, 3);
        let out = crate::lua_vm::run_script(&root, &tables, &worlds, STATION_SCRIPT, "GotoClearSkillMap", &mut p).unwrap();
        assert!(
            matches!(out.dialog, Some(crate::lua_vm::LuaDialog::Select { ref options, .. }) if options.iter().any(|(_, cb)| cb == "CSP_FreeEnterClearMap")),
            "thành {city} phải mở menu miễn phí"
        );

        let enter_out = crate::lua_vm::run_script(&root, &tables, &worlds, STATION_SCRIPT, "CSP_FreeEnterClearMap", &mut p).unwrap();
        assert!(enter_out.leave_team, "thành {city} phải rời đội khi vào đảo");
        assert_eq!(enter_out.warped, Some((island, 1615 * 32, 3200 * 32)), "thành {city} vào sai đảo");
        assert_eq!(p.stats.tasks.get(&145).copied(), Some(3), "lần miễn phí phải là chế độ toàn phần (3)");
        assert_eq!(p.stats.tasks.get(&204).copied(), Some(city), "lưu rev_pos world cũ");
        assert_eq!(p.stats.tasks.get(&205).copied(), Some(3), "lưu rev_pos id cũ");
        assert_eq!(p.stats.rev_pos, (island, 1), "đặt rev_pos tạm trên đảo");
        assert!(!p.stats.death_punish, "SetPunish(0) trên đảo");
        assert!(p.stats.disabled_use_town_p, "DisabledUseTownP(1)");
        assert!(p.stats.disabled_use_heart, "DisabledUseHeart(1)");
        assert!(p.stats.disabled_stall, "DisabledStall(1)");
        assert_eq!(p.stats.fight_state, 0, "SetFightState(0)");

        // Rời đảo qua Thích Minh (lo_nhan_ban_tang.lua -> LeaveHere_yes); giả lập đang có tổ đội trên đảo.
        p.world = island;
        p.x = 1615 * 32;
        p.y = 3200 * 32;
        p.team = crate::lua_vm::ScriptTeamView {
            id: 2,
            is_leader: true,
            members: vec![1, 2],
        };
        let leave_out = crate::lua_vm::run_script(&root, &tables, &worlds, NPC_THICH_MINH, "LeaveHere_yes", &mut p).unwrap();
        assert!(leave_out.leave_team);
        let (back_city, _, _) = leave_out.warped.expect("phải dịch chuyển về thành gốc");
        assert_eq!(back_city, city, "đảo {island} phải đưa về đúng thành {city}");
        assert_eq!(p.stats.rev_pos, (city, 3), "khôi phục rev_pos gốc từ task 204/205");
        assert!(!p.stats.disabled_use_town_p);
        assert!(!p.stats.disabled_use_heart);
        assert!(!p.stats.disabled_stall);
        assert!(p.stats.death_punish, "SetPunish(1) khi rời đảo");
        assert!(!p.stats.logout_rv, "SetLogoutRV(0) khi rời đảo");
        assert_eq!(p.stats.tasks.get(&144).copied(), Some(1), "tăng bộ đếm miễn phí task 144");
        assert_eq!(p.stats.tasks.get(&150).copied().unwrap_or(0), 0);
    }

    // 3. Các lần sau (task 144 == 1): kiểm tra menu CreateTaskSay và 3 chế độ bảo thạch (thiếu / dư / đủ).
    let mut uid = 1000u32;

    // 3a. Chỉ kỹ năng: < 3 Thủy Tinh bị chặn, > 3 bị chặn, đúng 3 (238 + 239 + 240) vào thành công.
    let mut p_skill = make_city_player(&tables, 78, 80, 1);
    p_skill.stats.tasks.insert(144, 1);
    let menu = crate::lua_vm::run_script(&root, &tables, &worlds, STATION_SCRIPT, "GotoClearSkillMap", &mut p_skill).unwrap();
    let callbacks: Vec<String> = match menu.dialog {
        Some(crate::lua_vm::LuaDialog::Select { options, .. }) => options.into_iter().map(|(_, cb)| cb).collect(),
        other => panic!("CreateTaskSay phải tạo Select menu, nhận: {other:?}"),
    };
    assert!(callbacks.contains(&"CSP_JEnterClearMap_Skill".to_string()));
    assert!(callbacks.contains(&"CSP_JEnterClearMap_Prop".to_string()));
    assert!(callbacks.contains(&"CSP_JEnterClearMap_All".to_string()));
    assert!(!callbacks.iter().any(|c| c.ends_with('2')), "không còn nhánh hậu SHXT Bạch/Tử Ngọc");

    add_quest_jewels(&catalog, &mut p_skill.stats, 238, 2, &mut uid);
    let fail_low = crate::lua_vm::run_script(&root, &tables, &worlds, CLEARHOLE_SCRIPT, "CSP_JEnterClearMap_Skill", &mut p_skill).unwrap();
    assert!(fail_low.warped.is_none(), "mang 2 Thủy Tinh phải bị chặn");
    assert_eq!(p_skill.stats.quest_item_count(238), 2);

    add_quest_jewels(&catalog, &mut p_skill.stats, 239, 1, &mut uid);
    add_quest_jewels(&catalog, &mut p_skill.stats, 240, 1, &mut uid); // tổng 4 viên -> dư
    let fail_high = crate::lua_vm::run_script(&root, &tables, &worlds, CLEARHOLE_SCRIPT, "CSP_JEnterClearMap_Skill", &mut p_skill).unwrap();
    assert!(fail_high.warped.is_none(), "mang 4 Thủy Tinh phải bị chặn do dư");

    // Gỡ 1 viên 238 để còn đúng 3 viên hỗn hợp (238 + 239 + 240).
    let pos_238 = p_skill.stats.bag.iter().position(|i| i.genre == 4 && i.detail == 238).unwrap();
    p_skill.stats.bag.remove(pos_238);
    let ok_skill = crate::lua_vm::run_script(&root, &tables, &worlds, CLEARHOLE_SCRIPT, "CSP_JEnterClearMap_Skill", &mut p_skill).unwrap();
    assert_eq!(ok_skill.warped, Some((246, 1615 * 32, 3200 * 32)));
    assert_eq!(p_skill.stats.tasks.get(&145).copied(), Some(1));
    assert_eq!(p_skill.stats.quest_item_count(238), 0);
    assert_eq!(p_skill.stats.quest_item_count(239), 0);
    assert_eq!(p_skill.stats.quest_item_count(240), 0);

    // Rời đảo -> tăng task 150 (không tăng task 144).
    p_skill.world = 246;
    let leave_j = crate::lua_vm::run_script(&root, &tables, &worlds, NPC_THICH_MINH, "LeaveHere_yes", &mut p_skill).unwrap();
    assert_eq!(leave_j.warped.map(|w| w.0), Some(78));
    assert_eq!(p_skill.stats.tasks.get(&144).copied(), Some(1));
    assert_eq!(p_skill.stats.tasks.get(&150).copied(), Some(1));

    // 3b. Chỉ tiềm năng: 5 viên Tinh Hồng Bảo Thạch (353) bị chặn; 6 viên vào thành công (task 145 = 2).
    let mut p_prop = make_city_player(&tables, 37, 80, 1);
    p_prop.stats.tasks.insert(144, 1);
    p_prop.stats.task_temps.insert(101, 4); // Biện Kinh -> đảo 245
    add_quest_jewels(&catalog, &mut p_prop.stats, 353, 5, &mut uid);
    let fail_prop = crate::lua_vm::run_script(&root, &tables, &worlds, CLEARHOLE_SCRIPT, "CSP_JEnterClearMap_Prop", &mut p_prop).unwrap();
    assert!(fail_prop.warped.is_none());
    assert_eq!(p_prop.stats.quest_item_count(353), 5);

    add_quest_jewels(&catalog, &mut p_prop.stats, 353, 1, &mut uid);
    let ok_prop = crate::lua_vm::run_script(&root, &tables, &worlds, CLEARHOLE_SCRIPT, "CSP_JEnterClearMap_Prop", &mut p_prop).unwrap();
    assert_eq!(ok_prop.warped, Some((245, 1615 * 32, 3200 * 32)));
    assert_eq!(p_prop.stats.tasks.get(&145).copied(), Some(2));
    assert_eq!(p_prop.stats.quest_item_count(353), 0);

    // 3c. Cả hai: cần đúng 3 Thủy Tinh + 6 Tinh Hồng Bảo Thạch -> task 145 = 3.
    let mut p_all = make_city_player(&tables, 176, 80, 1);
    p_all.stats.tasks.insert(144, 1);
    p_all.stats.task_temps.insert(101, 7); // Lâm An -> đảo 248
    add_quest_jewels(&catalog, &mut p_all.stats, 353, 6, &mut uid);
    add_quest_jewels(&catalog, &mut p_all.stats, 238, 2, &mut uid);
    let fail_all = crate::lua_vm::run_script(&root, &tables, &worlds, CLEARHOLE_SCRIPT, "CSP_JEnterClearMap_All", &mut p_all).unwrap();
    assert!(fail_all.warped.is_none(), "thiếu Thủy Tinh không được trừ 353");
    assert_eq!(p_all.stats.quest_item_count(353), 6);

    add_quest_jewels(&catalog, &mut p_all.stats, 240, 1, &mut uid);
    let ok_all = crate::lua_vm::run_script(&root, &tables, &worlds, CLEARHOLE_SCRIPT, "CSP_JEnterClearMap_All", &mut p_all).unwrap();
    assert_eq!(ok_all.warped, Some((248, 1615 * 32, 3200 * 32)));
    assert_eq!(p_all.stats.tasks.get(&145).copied(), Some(3));
    assert_eq!(p_all.stats.quest_item_count(353), 0);
    assert_eq!(p_all.stats.quest_item_count(238), 0);
    assert_eq!(p_all.stats.quest_item_count(240), 0);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_tuy_dao_blocks_portal_heart_stall_and_persists_state_across_relog_844() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let (root, start, ..) = crate::open_data(data.to_str().unwrap(), None).expect("data/server");
    let (slots, tables) = crate::find_maps(&root, Some(&[1, 242]));
    let maps = crate::load_maps(&root, &slots);
    let world = build_world(
        root,
        &maps,
        None,
        start,
        Modules::of_pack(&[]).unwrap(),
        tables,
        None,
        None,
    );

    // Tạo nhân vật ở Phượng Tường (1) và cho vào Tẩy Tủy đảo (242) qua Lua.
    let mut role = Role::from_role_data(
        &jx_role::starter_role_data("ttd_acct", "TayTuyUser", 0, 0, 1),
        &world.player_tables,
        &world.item_catalog,
        &world.obstacles,
        (1, 51200, 102400),
    );
    role.stats.level = 65;
    role.stats.camp = 1;
    role.stats.cur_camp = 1;
    role.stats.faction = "少林派".into();
    role.stats.rev_pos = (1, 1);
    // Thêm Thổ Địa Phù + Thần Hành Phù vào hành trang.
    let tp = world
        .item_catalog
        .make_lua_item(crate::item::ITEM_GENRE_TOWNPORTAL, 0, 0, 1, 0, 9001)
        .expect("town portal");
    let sxf = world
        .item_catalog
        .make_lua_item(crate::item::ITEM_GENRE_MAGIC, 1, 1266, 1, 0, 9002)
        .expect("shenxingfu");
    role.stats.add_to_bag(tp).unwrap();
    role.stats.add_to_bag(sxf).unwrap();

    let mut pv = crate::lua_vm::ScriptPlayerView {
        name: role.name.clone(),
        team: Default::default(),
        world: 1,
        x: 51200,
        y: 102400,
        stats: role.stats.clone(),
    };
    pv.stats.task_temps.insert(101, 1);
    {
        let root_guard = world.root.lock().unwrap();
        let out = crate::lua_vm::run_script(
            &root_guard,
            &world.player_tables,
            &world.loaded_worlds,
            CLEARHOLE_SCRIPT,
            "CSP_FreeEnterClearMap",
            &mut pv,
        )
        .unwrap();
        assert_eq!(out.warped, Some((242, 1615 * 32, 3200 * 32)));
    }
    role.world = 242;
    role.x = 1615 * 32;
    role.y = 3200 * 32;
    role.stats = pv.stats;
    role.stats.fight_state = 1; // giả lập đang đứng ngoài vùng chiến đấu để thử Thổ Địa Phù
    role.stats.logout_rv = true; // như sau khi qua trap CSP_SwitchTrap

    // 1. Lưu ra RoleData -> JSON -> nạp lại (giả lập thoát game giữa chừng trên đảo).
    let saved = role.to_role_data("ttd_acct");
    assert!(saved.disabled_use_town_p);
    assert!(saved.disabled_use_heart);
    assert!(saved.disabled_stall);
    assert!(saved.logout_rv);
    let json = serde_json::to_string(&saved).unwrap();
    let reloaded_data: jx_role::RoleData = serde_json::from_str(&json).unwrap();
    let rev_spawn = world.resolve_revive_pos(
        reloaded_data.rev_pos.0,
        reloaded_data.rev_pos.1,
        reloaded_data.world,
    );
    assert_eq!(rev_spawn, (242, 51680, 102400));

    let mut restored = Role::from_role_data(
        &reloaded_data,
        &world.player_tables,
        &world.item_catalog,
        &world.obstacles,
        rev_spawn,
    );
    world.map_rules.apply(restored.world, &mut restored.stats);

    // Sau đăng nhập lại: logout_rv đưa về điểm hồi sinh đảo (242, 51680, 102400) phi chiến đấu,
    // đồng thời giữ nguyên cờ disabled_use_town_p / disabled_use_heart / disabled_stall.
    assert_eq!((restored.world, restored.x, restored.y), (242, 51680, 102400));
    assert_eq!(restored.stats.fight_state, 0);
    assert!(!restored.stats.logout_rv);
    assert!(restored.stats.disabled_use_town_p);
    assert!(restored.stats.disabled_use_heart);
    assert!(restored.stats.disabled_stall);
    assert_eq!(restored.stats.tasks.get(&204).copied(), Some(1));
    assert_eq!(restored.stats.tasks.get(&205).copied(), Some(1));
    assert_eq!(restored.stats.tasks.get(&144).copied().unwrap_or(0), 0);

    // 2. Sau khi relog, nói chuyện với Thích Minh phải hợp lệ (CSP_CheckValid() == 1, không báo bất hợp pháp).
    {
        let root_guard = world.root.lock().unwrap();
        let mut view = crate::lua_vm::ScriptPlayerView {
            name: restored.name.clone(),
            team: Default::default(),
            world: restored.world,
            x: restored.x,
            y: restored.y,
            stats: restored.stats.clone(),
        };
        let dlg = crate::lua_vm::run_script(
            &root_guard,
            &world.player_tables,
            &world.loaded_worlds,
            NPC_THICH_MINH,
            "main",
            &mut view,
        )
        .unwrap();
        let crate::lua_vm::LuaDialog::Select { text: prompt, options } = dlg.dialog.expect("menu Thích Minh") else {
            panic!("phải mở menu Select hợp lệ sau relog");
        };
        assert!(!prompt.contains("không thể vào đảo Tẩy Tủy"), "bị coi là vào đảo bất hợp pháp: {prompt}");
        assert!(options.iter().any(|(_, cb)| cb == "DoClearSkill"));
        assert!(options.iter().any(|(_, cb)| cb == "DoClearProp"));

        // Kiểm tra Tâm Tâm Tương Ánh Phù bị chặn bởi IsDisabledUseHeart(PlayerIndex) == 1.
        let heart_out = crate::lua_vm::run_script(
            &root_guard,
            &world.player_tables,
            &world.loaded_worlds,
            HEART_HEAD_SCRIPT,
            "use_heart",
            &mut view,
        )
        .unwrap();
        assert!(
            heart_out.messages.iter().any(|m| m.contains("Tâm Tâm")),
            "Tâm Tâm Tương Ánh Phù phải bị chặn trên đảo: {:?}",
            heart_out.messages
        );
    }

    // 3. Kiểm tra lệnh server chặn Thổ Địa Phù và Thần Hành Phù sau relog.
    restored.stats.fight_state = 1;
    world.accounts.lock().unwrap().insert(
        "ttd_acct".into(),
        Account {
            password: String::new(),
            role: Some(restored),
            active_session: Some(1),
        },
    );
    let mut acct = Some("ttd_acct".to_string());
    let tp_resp = command("use_portal", &mut acct, 1, &world);
    assert!(
        tp_resp.contains("fail town_portal_disabled"),
        "Thổ Địa Phù phải bị chặn trên đảo sau relog: {tp_resp}"
    );
    let sxf_resp = crate::listen::commands::run_quest_tp(
        &world,
        "ttd_acct",
        |_, _| Some((1, 51200, 102400, "Phượng Tường".into())),
        |_| false,
    );
    assert!(
        sxf_resp.contains("fail forbidden_map"),
        "Thần Hành Phù phải bị chặn trên đảo sau relog: {sxf_resp}"
    );

    // 4. Kiểm tra đường đăng nhập lại khi Role còn cached trong RAM cũng áp dụng logout_rv.
    {
        let mut accounts = world.accounts.lock().unwrap();
        let r = accounts.get_mut("ttd_acct").unwrap().role.as_mut().unwrap();
        r.x = 1584 * 32;
        r.y = 3232 * 32;
        r.stats.fight_state = 1;
        r.stats.logout_rv = true;
    }
    let mut relog_acct = Some("ttd_acct".to_string());
    let enter_resp = command("enter TayTuyUser", &mut relog_acct, 2, &world);
    assert!(
        enter_resp.contains("ok TayTuyUser 242 51680 102400"),
        "cached re-enter với logout_rv phải đưa về điểm hồi sinh 242: {enter_resp}"
    );
    let accounts = world.accounts.lock().unwrap();
    let r = accounts.get("ttd_acct").unwrap().role.as_ref().unwrap();
    assert_eq!(r.stats.fight_state, 0);
    assert!(!r.stats.logout_rv);
    assert!(r.stats.disabled_use_town_p);
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_tuy_dao_respec_skills_preserves_9x_210_400_clears_aura_and_conserves_points_845() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let (root, start, ..) = crate::open_data(data.to_str().unwrap(), None).expect("data/server");
    let (slots, tables) = crate::find_maps(&root, Some(&[242]));
    let maps = crate::load_maps(&root, &slots);
    let world = build_world(
        root,
        &maps,
        None,
        start,
        Modules::of_pack(&[]).unwrap(),
        tables,
        None,
        None,
    );

    // Tạo nhân vật Thiếu Lâm cấp 90 trên Tẩy Tủy đảo (242) có đủ:
    // - Đánh thường (1, 53)
    // - Kỹ năng môn phái thường (14 lv 15, 10 lv 10)
    // - Bị động (21 Dịch Cân Kinh lv 10) & vòng sáng đang bật (16 La Hán Trận lv 12)
    // - Kỹ năng 9x luyện độ thuần thục IsExpSkill (318 Đạt Ma Độ Giang lv 16, exp 65432)
    // - Khinh công (210 lv 1) & Kiếp Phú Tế Bần (400 lv 1)
    let mut role = Role::from_role_data(
        &jx_role::starter_role_data("respec_sk", "RespecSkill", 0, 0, 242),
        &world.player_tables,
        &world.item_catalog,
        &world.obstacles,
        (242, 1615 * 32, 3200 * 32),
    );
    role.stats.set_level(90, &world.player_tables);
    role.stats.camp = 1;
    role.stats.cur_camp = 1;
    role.stats.faction = "少林派".into();
    role.stats.set_disabled_func_bit(crate::player::DISABLED_FUNC_TOWN_P, true);
    role.stats.tasks.insert(204, 1);
    role.stats.tasks.insert(205, 1);
    role.stats.tasks.insert(145, 3);
    role.stats.learn_magic(14, 15);
    role.stats.learn_magic(10, 10);
    role.stats.learn_magic(21, 10); // passive (Dịch Cân Kinh)
    role.stats.learn_magic(16, 12); // aura (La Hán Trận)
    role.stats.learn_magic(318, 16); // 9x IsExpSkill
    if let Some(sk) = role.stats.skills.iter_mut().find(|s| s.id == 318) {
        sk.exp = 65_432;
    }
    role.stats.learn_magic(210, 1);
    role.stats.learn_magic(400, 1);
    role.stats.skill_points = 42; // 15 + 10 + 10 + 12 + 42 = 89 = level - 1

    assert!(world.player_tables.skill_def(21).is_some_and(|d| d.is_passive()));
    assert!(world.player_tables.skill_def(16).is_some_and(|d| d.is_aura));
    assert!(world.player_tables.skill_def(318).is_some_and(|d| d.is_exp_skill));

    // Bật vòng sáng 16 và nạp bị động 21 trước khi tẩy.
    role.active_aura = Some((16, 12));
    role.stats.set_aura_bonus(16, crate::player::AuraStateBonus { melee_ret_pct: 45, ..Default::default() });
    role.stats.apply_skill_state(16, 12, 1800);
    role.stats.refresh_passives(&world.player_tables, || world.root.lock().unwrap());
    assert!(!role.stats.passive_bonuses.is_empty(), "bị động 21 phải có hiệu lực trước tẩy");

    let refundable_total = |s: &crate::player::CharacterStats, tables: &crate::player::PlayerTables| -> i32 {
        let spent: i32 = s
            .skills
            .iter()
            .filter(|sk| {
                !crate::player::CharacterStats::is_basic_attack(sk.id)
                    && !matches!(sk.id, 210 | 400)
                    && !tables.skill_def(sk.id).is_some_and(|d| d.weapon_skill || d.is_exp_skill)
            })
            .map(|sk| sk.level.max(0))
            .sum();
        spent + s.skill_points
    };
    let expected_total = refundable_total(&role.stats, &world.player_tables);
    assert_eq!(expected_total, 89);

    world.accounts.lock().unwrap().insert(
        "respec_sk".into(),
        Account {
            password: String::new(),
            role: Some(role),
            active_session: Some(1),
        },
    );

    // Thực thi DoClearSkillCore qua run_role_script + emit_script_outcome (đường lệnh server thật).
    let run_clear_skill = |world: &World| -> String {
        let (outcome, snap) =
            crate::listen::commands::run_role_script(world, "respec_sk", NPC_THICH_MINH, "DoClearSkillCore")
                .expect("DoClearSkillCore");
        let mut accounts = world.accounts.lock().unwrap();
        let role = accounts.get_mut("respec_sk").unwrap().role.as_mut().unwrap();
        role.stats = snap.stats;
        let mut out = String::new();
        crate::listen::commands::emit_script_outcome(
            NPC_THICH_MINH.into(),
            outcome,
            role,
            &world.player_tables,
            &world.root,
            &world.modules,
            &world.item_catalog,
            &world.next_uid,
            &mut out,
        );
        out
    };

    let out1 = run_clear_skill(&world);
    assert!(out1.contains("aura 0\n"), "phải tắt vòng sáng 16 ngay khi tẩy kỹ năng: {out1}");
    assert!(out1.contains("skills_end\n"), "phải đồng bộ lại danh sách kỹ năng");

    {
        let accounts = world.accounts.lock().unwrap();
        let r = accounts.get("respec_sk").unwrap().role.as_ref().unwrap();
        assert_eq!(r.active_aura, None);
        assert!(r.stats.aura_bonuses.is_empty());
        assert!(r.stats.passive_bonuses.is_empty(), "bị động cũ không được rò rỉ sau tẩy");
        assert_eq!(r.stats.have_magic(14), 0);
        assert_eq!(r.stats.have_magic(10), 0);
        assert_eq!(r.stats.have_magic(21), 0);
        assert_eq!(r.stats.have_magic(16), 0);
        // 210, 400 và 9x IsExpSkill (318 + exp) phải giữ nguyên!
        assert_eq!(r.stats.have_magic(210), 1);
        assert_eq!(r.stats.have_magic(400), 1);
        let sk318 = r.stats.skills.iter().find(|s| s.id == 318).expect("318");
        assert_eq!(sk318.level, 16);
        assert_eq!(sk318.exp, 65_432);
        assert_eq!(r.stats.skill_points, expected_total);
        assert_eq!(refundable_total(&r.stats, &world.player_tables), expected_total);
    }

    // Lặp tẩy lần 2 liên tiếp: không tăng, không mất điểm, vẫn giữ 210/400/318.
    let _ = run_clear_skill(&world);
    {
        let accounts = world.accounts.lock().unwrap();
        let r = accounts.get("respec_sk").unwrap().role.as_ref().unwrap();
        assert_eq!(r.stats.skill_points, expected_total);
        assert_eq!(r.stats.have_magic(210), 1);
        assert_eq!(r.stats.have_magic(400), 1);
        assert_eq!(r.stats.have_magic(318), 16);
    }

    // Cộng lại một phần kỹ năng, lưu JSON -> nạp lại (giả lập thoát game giữa chừng) -> tẩy lại lần 3.
    {
        let mut accounts = world.accounts.lock().unwrap();
        let r = accounts.get_mut("respec_sk").unwrap().role.as_mut().unwrap();
        for _ in 0..5 {
            r.stats.add_skill(14, &world.player_tables).unwrap();
        }
        assert_eq!(refundable_total(&r.stats, &world.player_tables), expected_total);
        let saved = r.to_role_data("respec_sk");
        let json = serde_json::to_string(&saved).unwrap();
        let reloaded: jx_role::RoleData = serde_json::from_str(&json).unwrap();
        let restored = Role::from_role_data(
            &reloaded,
            &world.player_tables,
            &world.item_catalog,
            &world.obstacles,
            (242, 1615 * 32, 3200 * 32),
        );
        assert_eq!(refundable_total(&restored.stats, &world.player_tables), expected_total);
        let sk318 = restored.stats.skills.iter().find(|s| s.id == 318).expect("318 after reload");
        assert_eq!((sk318.level, sk318.exp), (16, 65_432));
        *r = restored;
    }
    let _ = run_clear_skill(&world);
    {
        let accounts = world.accounts.lock().unwrap();
        let r = accounts.get("respec_sk").unwrap().role.as_ref().unwrap();
        assert_eq!(r.stats.skill_points, expected_total);
        assert_eq!(refundable_total(&r.stats, &world.player_tables), expected_total);
    }

    // Trường hợp nhân vật CHƯA từng học 210 / 400 (`HaveMagic == -1`): không được cộng thêm điểm ảo.
    {
        let mut accounts = world.accounts.lock().unwrap();
        let r = accounts.get_mut("respec_sk").unwrap().role.as_mut().unwrap();
        r.stats.skills.retain(|s| !matches!(s.id, 210 | 400));
        r.stats.learn_magic(14, 10);
        r.stats.skill_points = 79;
        assert_eq!(refundable_total(&r.stats, &world.player_tables), 89);
    }
    let _ = run_clear_skill(&world);
    {
        let accounts = world.accounts.lock().unwrap();
        let r = accounts.get("respec_sk").unwrap().role.as_ref().unwrap();
        assert_eq!(r.stats.have_magic(210), -1);
        assert_eq!(r.stats.have_magic(400), -1);
        assert_eq!(r.stats.skill_points, 89);
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tay_tuy_dao_respec_props_all_five_series_task88_gear_reqs_asknum_and_clear_types_845() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
    let (root, start, ..) = crate::open_data(data.to_str().unwrap(), None).expect("data/server");
    let (slots, tables) = crate::find_maps(&root, Some(&[242]));
    let maps = crate::load_maps(&root, &slots);
    let world = build_world(
        root,
        &maps,
        None,
        start,
        Modules::of_pack(&[]).unwrap(),
        tables,
        None,
        None,
    );

    // 1. Kiểm tra DoClearPropCore cho đủ 5 hệ (0=Kim, 1=Mộc, 2=Thủy, 3=Hỏa, 4=Thổ) + task 88 thưởng điểm.
    let base_table: [[i32; 4]; 5] = [
        [35, 25, 25, 15],
        [20, 35, 20, 25],
        [25, 25, 25, 25],
        [30, 20, 30, 20],
        [20, 15, 25, 40],
    ];
    let bonus_bytes: [u8; 4] = [3, 2, 5, 1]; // task 88 bytes 1..4
    let task88_val = i32::from_le_bytes(bonus_bytes);
    let total_attr = |s: &crate::player::CharacterStats| s.strength + s.dexterity + s.vitality + s.energy + s.attr_points;

    for series in 0u8..5 {
        let mut stats = crate::player::CharacterStats::new_for_series(series, 0, &world.player_tables);
        stats.set_level(80, &world.player_tables);
        stats.camp = 1;
        stats.cur_camp = 1;
        // Giả lập điểm thưởng nhiệm vụ task 88 đã cộng thẳng vào chỉ số gốc nhân vật.
        stats.strength += i32::from(bonus_bytes[0]);
        stats.dexterity += i32::from(bonus_bytes[1]);
        stats.vitality += i32::from(bonus_bytes[2]);
        stats.energy += i32::from(bonus_bytes[3]);
        stats.tasks.insert(88, task88_val);
        // Phân phối một phần tiềm năng tự do.
        stats.add_stat(crate::player::StatKind::Strength, 100, &world.player_tables).unwrap();
        stats.add_stat(crate::player::StatKind::Dexterity, 60, &world.player_tables).unwrap();
        stats.add_stat(crate::player::StatKind::Vitality, 80, &world.player_tables).unwrap();
        stats.add_stat(crate::player::StatKind::Energy, 40, &world.player_tables).unwrap();
        let expected_total = total_attr(&stats);

        let mut pv = crate::lua_vm::ScriptPlayerView {
            name: format!("Series{series}"),
            team: Default::default(),
            world: 242,
            x: 1615 * 32,
            y: 3200 * 32,
            stats,
        };
        let root_guard = world.root.lock().unwrap();
        crate::lua_vm::run_script(
            &root_guard,
            &world.player_tables,
            &world.loaded_worlds,
            NPC_THICH_MINH,
            "DoClearPropCore",
            &mut pv,
        )
        .unwrap();
        assert_eq!(pv.stats.strength, base_table[series as usize][0] + i32::from(bonus_bytes[0]), "series={series}");
        assert_eq!(pv.stats.dexterity, base_table[series as usize][1] + i32::from(bonus_bytes[1]), "series={series}");
        assert_eq!(pv.stats.vitality, base_table[series as usize][2] + i32::from(bonus_bytes[2]), "series={series}");
        assert_eq!(pv.stats.energy, base_table[series as usize][3] + i32::from(bonus_bytes[3]), "series={series}");
        assert_eq!(total_attr(&pv.stats), expected_total, "tổng điểm phải bất biến ở hệ {series}");

        // Lặp tẩy lần 2 liên tiếp: giữ nguyên tuyệt đối.
        crate::lua_vm::run_script(
            &root_guard,
            &world.player_tables,
            &world.loaded_worlds,
            NPC_THICH_MINH,
            "DoClearPropCore",
            &mut pv,
        )
        .unwrap();
        assert_eq!(total_attr(&pv.stats), expected_total, "lặp tẩy lần 2 hệ {series}");
    }

    // 2. Kiểm tra chế độ `CSP_TID_ClearType` (`1` chỉ kỹ năng, `2` chỉ tiềm năng, `3` cả hai).
    for (clear_type, want_skill, want_prop) in [(1, true, false), (2, false, true), (3, true, true)] {
        let mut pv = crate::lua_vm::ScriptPlayerView {
            name: "ClearTypeCheck".into(),
            team: Default::default(),
            world: 242,
            x: 1615 * 32,
            y: 3200 * 32,
            stats: crate::player::CharacterStats::new_for_series(0, 0, &world.player_tables),
        };
        pv.stats.set_level(80, &world.player_tables);
        pv.stats.camp = 1;
        pv.stats.cur_camp = 1;
        pv.stats.set_disabled_func_bit(crate::player::DISABLED_FUNC_TOWN_P, true);
        pv.stats.tasks.insert(204, 1);
        pv.stats.tasks.insert(205, 1);
        pv.stats.tasks.insert(145, clear_type);
        let root_guard = world.root.lock().unwrap();
        let out = crate::lua_vm::run_script(
            &root_guard,
            &world.player_tables,
            &world.loaded_worlds,
            NPC_THICH_MINH,
            "main",
            &mut pv,
        )
        .unwrap();
        let crate::lua_vm::LuaDialog::Select { options, .. } = out.dialog.expect("menu Thích Minh") else {
            panic!("phải mở menu Select cho ClearType={clear_type}");
        };
        assert_eq!(options.iter().any(|(_, cb)| cb == "DoClearSkill"), want_skill, "ClearType={clear_type}");
        assert_eq!(options.iter().any(|(_, cb)| cb == "DoClearProp"), want_prop, "ClearType={clear_type}");
    }

    // 3. Kiểm tra xuyên suốt trên server: trang bị yêu cầu req_str, F3 `addstat`,
    //    `AskClientForNumber` -> `asknum` (cả giá trị hợp lệ & ngoài biên), và save/reload giữa chừng.
    let mut role = Role::from_role_data(
        &jx_role::starter_role_data("respec_prop", "RespecProp", 0, 0, 242),
        &world.player_tables,
        &world.item_catalog,
        &world.obstacles,
        (242, 1615 * 32, 3200 * 32),
    );
    role.stats.set_level(80, &world.player_tables);
    role.stats.camp = 1;
    role.stats.cur_camp = 1;
    role.stats.tasks.insert(204, 1);
    role.stats.tasks.insert(205, 1);
    role.stats.tasks.insert(145, 3);
    role.stats.add_stat(crate::player::StatKind::Strength, 100, &world.player_tables).unwrap(); // 35 + 100 = 135
    let expected_total = total_attr(&role.stats);

    let heavy_blade = crate::item::ItemInstance {
        uid: 8801,
        name: "Huyền Thiết Đao".into(),
        genre: crate::item::ITEM_GENRE_EQUIP,
        count: 1,
        detail: 0,
        particular: 1,
        series: 0,
        level: 6,
        req_level: 50,
        req_sex: None,
        req_str: 100,
        req_dex: 0,
        req_vit: 0,
        req_eng: 0,
        req_series: None,
        req_faction: None,
        quality: 1,
        min_dmg: 50,
        max_dmg: 90,
        defense: 0,
        attack_rating_pct: 0,
        durability: 100,
        max_durability: 100,
        width: 1,
        height: 3,
        grid_x: 0,
        grid_y: 0,
        grid_tab: 0,
        gold_id: 0,
        ma_levels: [0; 6],
        gold_set_id: 0,
        gold_set_total: 0,
        magic_level_sum: 0,
        base_price: 0,
        price: 0,
        obj_idx: 0,
        icon: String::new(),
        magic: vec![crate::item::MagicLine { attr_id: 85, val: 250, param3: 0 }],
        magic_times: Vec::new(),
        forbit_sell: false,
        stack: jx_item::StackRule::NONE,
    };
    role.stats.equipped[2] = Some(heavy_blade);
    role.stats.recalc_equip_bonuses(&world.player_tables);
    assert!(role.stats.is_equip_slot_active(2));
    let hp_with_weapon = role.stats.life_max;

    world.accounts.lock().unwrap().insert(
        "respec_prop".into(),
        Account {
            password: String::new(),
            role: Some(role),
            active_session: Some(1),
        },
    );

    // Tẩy tiềm năng -> vũ khí req_str=100 phải tự mất hiệu lực và trừ 250 HP bonus.
    {
        let (outcome, snap) =
            crate::listen::commands::run_role_script(&world, "respec_prop", NPC_THICH_MINH, "DoClearPropCore")
                .unwrap();
        let mut accounts = world.accounts.lock().unwrap();
        let r = accounts.get_mut("respec_prop").unwrap().role.as_mut().unwrap();
        r.stats = snap.stats;
        let mut out = String::new();
        crate::listen::commands::emit_script_outcome(
            NPC_THICH_MINH.into(),
            outcome,
            r,
            &world.player_tables,
            &world.root,
            &world.modules,
            &world.item_catalog,
            &world.next_uid,
            &mut out,
        );
        assert_eq!(r.stats.strength, 35);
        assert_eq!(total_attr(&r.stats), expected_total);
        assert!(!r.stats.is_equip_slot_active(2));
        assert_eq!(r.stats.equipped_weapon_code(), -1);
        assert_eq!(r.stats.life_max, hp_with_weapon - 250);
    }

    // Cộng 30 điểm qua F3 `addstat str 30` (str = 65, vẫn < 100).
    let mut acct = Some("respec_prop".to_string());
    let f3_resp = command("addstat str 30", &mut acct, 1, &world);
    assert!(f3_resp.contains("ok addstat\n"), "f3_resp={f3_resp}");

    // Mở hộp nhập số `add_prop_str` (`AskClientForNumber("enter_str_num", 0, GetProp(), ...)`) -> gửi ngoài biên bị chặn, gửi 35 thành công!
    {
        let (outcome, snap) =
            crate::listen::commands::run_role_script(&world, "respec_prop", NPC_THICH_MINH, "add_prop_str")
                .unwrap();
        let mut accounts = world.accounts.lock().unwrap();
        let r = accounts.get_mut("respec_prop").unwrap().role.as_mut().unwrap();
        r.stats = snap.stats;
        let mut out = String::new();
        crate::listen::commands::emit_script_outcome(
            NPC_THICH_MINH.into(),
            outcome,
            r,
            &world.player_tables,
            &world.root,
            &world.modules,
            &world.item_catalog,
            &world.next_uid,
            &mut out,
        );
        assert!(out.contains("ask_number 0|"), "phải mở ask_number: {out}");
    }
    let bad_num = command("asknum 999999", &mut acct, 1, &world);
    assert!(bad_num.contains("fail out_of_range"), "giá trị vượt GetProp phải bị từ chối: {bad_num}");
    let ok_num = command("asknum 35", &mut acct, 1, &world);
    assert!(ok_num.contains("ok asknum\n"), "asknum 35 phải thành công: {ok_num}");

    // Sau 35 + 30 + 35 = 100 Str: vũ khí kích hoạt lại, HP bonus trở về đúng `hp_with_weapon`, tổng điểm bất biến!
    {
        let mut accounts = world.accounts.lock().unwrap();
        let r = accounts.get_mut("respec_prop").unwrap().role.as_mut().unwrap();
        assert_eq!(r.stats.strength, 100);
        assert_eq!(total_attr(&r.stats), expected_total);
        assert!(r.stats.is_equip_slot_active(2));
        assert_eq!(r.stats.equipped_weapon_code(), 1);
        assert_eq!(r.stats.life_max, hp_with_weapon);

        // Lưu & nạp lại giữa chừng khi đang cộng dở tiềm năng -> bất biến tổng điểm & hiệu lực trang bị.
        let saved = r.to_role_data("respec_prop");
        let json = serde_json::to_string(&saved).unwrap();
        let reloaded: jx_role::RoleData = serde_json::from_str(&json).unwrap();
        let restored = Role::from_role_data(
            &reloaded,
            &world.player_tables,
            &world.item_catalog,
            &world.obstacles,
            (242, 1615 * 32, 3200 * 32),
        );
        assert_eq!(restored.stats.strength, 100);
        assert_eq!(total_attr(&restored.stats), expected_total);
        assert!(restored.stats.is_equip_slot_active(2));
        assert_eq!(restored.stats.life_max, hp_with_weapon);
    }
}
