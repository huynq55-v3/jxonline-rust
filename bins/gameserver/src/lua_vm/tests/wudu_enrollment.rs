use std::collections::HashMap;
use std::path::Path;

use super::*;

const RECRUITER: &str = r"\script\global\各派接引弟子\五毒接引弟子.lua";
const MASTER: &str =
    r"\script\江南区\五毒教\总寨\npc\路人_教主黑面郎君.lua";

fn has_region_files(dir: &Path, suffix: &str) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let path = entry.path();
            path.is_dir()
                && std::fs::read_dir(&path)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|f| {
                        f.file_name()
                            .to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(suffix)
                    })
        })
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wudu_649_enrollment_levels_and_world_task() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    for level in [10, 60, 90] {
        for world_task in [240, 250] {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.series = 1;
            stats.level = level;
            stats.tasks.insert(1000, world_task);
            let initial: Vec<u16> = stats.skills.iter().map(|s| s.id).collect();
            let mut p = ScriptPlayerView {
                name: "Ngũ Độc".into(),
                team: Default::default(),
                world: 53,
                x: 0,
                y: 0,
                stats,
            };
            let out = run_script(
                &root,
                &tables,
                &HashMap::new(),
                RECRUITER,
                "enroll_select",
                &mut p,
            )
            .unwrap();
            assert!(matches!(out.dialog, Some(LuaDialog::Select { .. })));
            run_script(&root, &tables, &HashMap::new(), RECRUITER, "go", &mut p).unwrap();
            assert_eq!(p.stats.tasks.get(&10), Some(&(10 * 256)));
            assert_eq!(p.stats.tasks.get(&1000), Some(&260));
            assert_eq!(p.stats.faction, "wudu");
            let mut added: Vec<_> = p
                .stats
                .skills
                .iter()
                .map(|s| s.id)
                .filter(|id| !initial.contains(id))
                .collect();
            added.sort();
            assert_eq!(added, [63, 65]);
        }
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn wudu_649_master_opens_legacy_dialog_without_later_hooks() {
    let root = server_data().expect("cần data/server");
    let tables = jx_legacy_loader::load_player_tables(&root);
    let mut stats = CharacterStats::new_wood(&tables);
    stats.series = 1;
    stats.level = 50;
    stats.faction = "wudu".into();
    stats.tasks.insert(10, 60 * 256);
    let mut p = ScriptPlayerView {
        name: "Ngũ Độc".into(),
        team: Default::default(),
        world: 189,
        x: 0,
        y: 0,
        stats,
    };
    let out = run_script(&root, &tables, &HashMap::new(), MASTER, "main", &mut p).unwrap();
    assert!(matches!(
        out.dialog,
        Some(LuaDialog::Select { options, .. })
            if options.iter().any(|(_, cb)| cb == "L60_get_yes")
                && options
                    .iter()
                    .all(|(_, cb)| !cb.contains("120") && !cb.contains("daiyitoushi"))
    ));
    let text = root.read_text(MASTER).unwrap();
    for hook in [
        "tbVNG_LY2011",
        "vt06_",
        "teachersday06_v",
        "lvl120skill",
        "daiyitoushi",
        "allbrother_0801",
    ] {
        assert!(!text.contains(hook), "{hook}");
    }
}

#[test]
#[cfg_attr(any(no_server_data, no_client_data), ignore = "cần data/client và data/server")]
fn wudu_649_manifest_maps_load() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let root = DataRoot::open(base.join("server")).expect("cần data/server");
    let client = DataRoot::open(base.join("client")).expect("cần data/client");
    let manifest: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../scripts/wudu_data_manifest.json"
    ))
    .unwrap();
    let worlds = crate::world::load_worlds(&root);

    let mut maps = HashMap::new();
    for (id, folder) in manifest["maps"].as_object().unwrap() {
        let id: i32 = id.parse().unwrap();
        let slots: Vec<_> = worlds.iter().filter(|w| w.id == id).collect();
        assert_eq!(slots.len(), 1, "WorldSet map {id} phải đăng ký đúng 1 lần");
        assert_eq!(
            slots[0].folder.replace('\\', "/"),
            folder.as_str().unwrap()
        );
        assert!(
            matches!(slots[0].state, crate::world::WorldState::Loaded { .. }),
            "map {id}: {:?}",
            slots[0].state
        );
        let map = crate::region::load_map(&root, slots[0]).unwrap();
        assert!(!map.real_regions.is_empty(), "map {id}: thiếu vùng server");
        let cli_dir = client
            .dir(&format!("maps/{}", slots[0].folder))
            .unwrap_or_default();
        assert!(
            has_region_files(&cli_dir, "_region_c.dat"),
            "map {id}: thiếu vùng client ({})",
            cli_dir.display()
        );
        maps.insert(id, map);
    }

    // Y Dược Phòng Đường Môn (map 32, dùng chung với sync_tangmen.py).
    {
        let slot32 = worlds.iter().find(|w| w.id == 32).expect("thiếu map 32");
        assert!(matches!(slot32.state, crate::world::WorldState::Loaded { .. }));
        let map32 = crate::region::load_map(&root, slot32).unwrap();
        assert!(!map32.real_regions.is_empty(), "map 32: thiếu vùng server");
        let cli32 = client
            .dir(&format!("maps/{}", slot32.folder))
            .unwrap_or_default();
        assert!(has_region_files(&cli32, "_region_c.dat"), "map 32: thiếu vùng client");
        maps.insert(32, map32);
    }

    let mut targets = HashMap::new();
    let mut register_trap = |path: &str| {
        let text = root.read_text(path).unwrap();
        if let Some(target) = crate::region::parse_newworld_target(&text) {
            let vpath = format!("\\{}", path.replace('/', "\\"));
            let id = jx_pak::file_name_to_id(&jx_data::encode_gbk(&vpath));
            targets.insert(id, target);
        }
    };

    for path in manifest["scripts"].as_array().unwrap() {
        let path = path.as_str().unwrap();
        assert!(root.exists(path), "thiếu {path}");
        if path.contains("/trap/") {
            register_trap(path);
        }
    }
    // Các trap chiều đi từ Long Tuyền Thôn (174) tới Ngũ Độc / Vũ Di Sơn / Nhạn Đãng Sơn.
    for path in [
        "script/江南区/龙泉村/trap/龙泉村to五毒教.lua",
        "script/江南区/龙泉村/trap/龙泉村to武夷山.lua",
        "script/江南区/龙泉村/trap/龙泉村to雁荡山.lua",
    ] {
        assert!(root.exists(path), "thiếu {path}");
        register_trap(path);
    }

    // Kiểm tra đi lại hai chiều giữa tất cả các map nối trực tiếp bằng trap trong chuỗi Ngũ Độc.
    for (a, b) in [
        (174, 183),
        (174, 193),
        (174, 195),
        (183, 184),
        (183, 185),
        (183, 186),
        (183, 187),
        (183, 188),
        (183, 189),
        (183, 190),
        (183, 193),
        (193, 194),
        (193, 182),
        (182, 196),
        (195, 196),
    ] {
        for (from, to) in [(a, b), (b, a)] {
            assert!(
                maps[&from].traps.values().any(|tid| targets.get(tid) == Some(&to)),
                "thiếu trap đặt trên map {from} tới {to}"
            );
        }
    }

    // Chiến Đấu Kim Xà Trại (234): vào từ Kim Xà Trại (185) qua Vân Bất Tà, rời về 185 qua trap ly_khai.lua.
    assert!(
        maps[&234].traps.values().any(|tid| targets.get(tid) == Some(&185)),
        "map 234 thiếu trap rời về 185"
    );
    let van_bat_ta = root
        .read_text("script/江南区/五毒教/金蛇寨/npc/路人_云不邪.lua")
        .unwrap();
    assert!(
        van_bat_ta.contains("NewWorld(234"),
        "路人_云不邪.lua không gọi NewWorld(234)"
    );

    // Kiểm tra mọi NPC và quái của chuỗi Ngũ Độc đều có mặt trên đúng map và nằm trong vùng đã nạp.
    for (id, suffix) in [
        (183, "五毒卖武器.lua"),
        (183, "五毒卖药品.lua"),
        (183, "五毒卖装备.lua"),
        (183, "五毒帮助npc.lua"),
        (183, "战斗_wul40_眼镜王蟒蛇.lua"),
        (183, "路人_五毒弟子1.lua"),
        (184, "路人_屠异.lua"),
        (185, "路人_云不邪.lua"),
        (186, "路人_桑珠.lua"),
        (187, "路人_汤弼.lua"),
        (188, "路人_白莹莹.lua"),
        (189, "路人_教主黑面郎君.lua"),
        (190, "战斗_wuen_01毒蛇.lua"),
        (190, "战斗_wuen_02毒蝎.lua"),
        (190, "战斗_wuen_03蜘蛛.lua"),
        (190, "战斗_wuen_04蟾蜍.lua"),
        (190, "战斗_wuen_05蜈蚣.lua"),
        (190, "路人_五毒弟子2.lua"),
        (193, "战斗_wul30_叛贼.lua"),
        (193, "战斗_wul30_叛贼头目.lua"),
        (194, "战斗_wul50_流寇.lua"),
        (182, "战斗_wul50_强盗.lua"),
        (195, "战斗_wul10_蜘蛛.lua"),
        (196, "战斗_wul60_雁荡派1代弟子.lua"),
        (196, "战斗_wul60_雁荡派掌门.lua"),
        (234, "战斗_云不邪.lua"),
        (32, "tmnpc10.lua"),
    ] {
        let map = &maps[&id];
        let matches: Vec<_> = map
            .npcs
            .iter()
            .map(|n| (&n.script, n.x, n.y))
            .chain(map.objs.iter().map(|o| (&o.script, o.x, o.y)))
            .filter(|(s, _, _)| s.to_ascii_lowercase().ends_with(suffix))
            .collect();
        assert!(!matches.is_empty(), "map {id} thiếu {suffix}");
        for (script, x, y) in matches {
            assert!(root.exists(script), "map {id}: thiếu script {script}");
            assert!(
                map.real_regions
                    .contains(&(x.div_euclid(512), y.div_euclid(1024))),
                "map {id}: {suffix} không nằm trong vùng đã nạp"
            );
        }
    }
}
