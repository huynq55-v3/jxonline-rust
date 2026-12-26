//! Kiểm tra manifest dữ liệu Thiên Nhẫn (#562): 18 map, vùng, NPC/obj, trap 2 chiều,
//! cầu thang OBJ Thiết Tháp 38 ↔ 39 ↔ 40, phối hợp map 6/43 (#364) và bảo toàn nhánh dùng chung.

use std::collections::HashMap;
use std::path::Path;

use jx_data::DataRoot;

use crate::quest_guide::parse_newworld_target;
use crate::region::load_map;
use crate::world::{load_worlds, WorldState};

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianren_manifest_maps_producers_traps_and_shared_branches() {
    let root =
        DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server")).unwrap();
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../scripts/tianren_data_manifest.json")).unwrap();
    let worlds = load_worlds(&root);

    let mut maps = HashMap::new();
    for (id, folder) in manifest["maps"].as_object().unwrap() {
        let id: i32 = id.parse().unwrap();
        let slots: Vec<_> = worlds.iter().filter(|w| w.id == id).collect();
        assert_eq!(slots.len(), 1, "WorldSet map {id} phải đăng ký đúng 1 lần");
        assert_eq!(slots[0].folder.replace('\\', "/"), folder.as_str().unwrap());
        assert!(
            matches!(slots[0].state, WorldState::Loaded { .. }),
            "map {id}: {:?}",
            slots[0].state
        );
        let map = load_map(&root, slots[0]).unwrap();
        assert!(!map.real_regions.is_empty(), "map {id}: thiếu vùng thực");
        maps.insert(id, map);
    }

    let mut targets = HashMap::new();
    for path in manifest["scripts"].as_array().unwrap() {
        let path = path.as_str().unwrap();
        assert!(root.exists(path), "thiếu {path}");
        if path.contains("/trap/") {
            let text = root.read_text(path).unwrap();
            if let Some(target) = parse_newworld_target(&text) {
                let vpath = format!("\\{}", path.replace('/', "\\"));
                targets.insert(jx_pak::file_name_to_id(&jx_data::encode_gbk(&vpath)), target);
            }
        }
    }

    // Các cặp trap hai chiều trong chuỗi Thiên Nhẫn.
    for (a, b) in [
        (7, 8),
        (37, 38),
        (37, 45),
        (45, 46),
        (46, 47),
        (46, 48),
        (47, 49),
        (48, 49),
        (47, 50),
        (48, 50),
        (49, 51),
        (51, 52),
    ] {
        for (from, to) in [(a, b), (b, a)] {
            assert!(
                maps[&from].traps.values().any(|tid| targets.get(tid) == Some(&to)),
                "thiếu trap đặt trên map {from} tới {to}"
            );
        }
    }

    // Thiết Tháp tầng 1 ↔ 2 ↔ 3 (38 ↔ 39 ↔ 40) đặt bằng OBJ cầu thang chạy script /trap/.
    for (from, to, suffix) in [
        (38, 39, "铁塔迷宫1to铁塔迷宫2.lua"),
        (39, 38, "铁塔迷宫2to铁塔迷宫1.lua"),
        (39, 40, "铁塔迷宫2to铁塔迷宫3.lua"),
        (40, 39, "铁塔迷宫3to铁塔迷宫2.lua"),
    ] {
        let obj = maps[&from]
            .objs
            .iter()
            .find(|o| o.script.ends_with(suffix))
            .unwrap_or_else(|| panic!("map {from} thiếu obj {suffix} tới {to}"));
        let text = root.read_text(&obj.script).unwrap();
        assert_eq!(parse_newworld_target(&text), Some(to));
        assert!(
            maps[&from]
                .real_regions
                .contains(&(obj.x.div_euclid(512), obj.y.div_euclid(1024))),
            "map {from}: obj {suffix} không nằm trong vùng đã nạp"
        );
    }

    // Phối hợp map 6/43 (#364): từ 43 có trap vào 6, và trnpc03 có đường NewWorld(43, ...).
    assert!(
        maps[&43].traps.values().any(|tid| targets.get(tid) == Some(&6)),
        "map 43 thiếu trap tới map 6"
    );
    let trnpc03 = root
        .read_text("script/中原北区/天忍教/天忍教室外/npc/trnpc03/trnpc03.lua")
        .unwrap();
    assert!(trnpc03.contains("NewWorld(43"), "trnpc03 thiếu NewWorld(43)");

    // Bảo toàn các nhánh nhiệm vụ dùng chung.
    let trnpc08 = root
        .read_text("script/中原北区/天忍教/天忍教室内3/npc/trnpc08/trnpc08.lua")
        .unwrap();
    for marker in ["123", "1003", "51"] {
        assert!(trnpc08.contains(marker), "trnpc08 mất nhánh task {marker}");
    }
    let beggar = root
        .read_text("script/中原北区/汴京/汴京/npc/汴京_路人16乞丐对话.lua")
        .unwrap();
    assert!(beggar.contains("GetTask(38)"), "汴京_路人16乞丐对话 mất nhánh task 38");
    let liu = root
        .read_text("script/中原北区/汴京/汴京/npc/汴京_路人15刘员外对话.lua")
        .unwrap();
    assert!(liu.contains("GetTask(30)"), "汴京_路人15刘员外对话 mất nhánh task 30");

    // Kiểm tra các producer NPC / obj nhiệm vụ Thiên Nhẫn nằm trong vùng đã nạp.
    for (id, suffix) in [
        (2, "trenemy01_1.lua"),
        (2, "trenemy01_2.lua"),
        (3, "战斗_uworld127_大雕.lua"),
        (6, "trenemy04_1.lua"),
        (6, "trenemy04_2.lua"),
        (7, "trnpc06.lua"),
        (8, "trenemy03_1.lua"),
        (8, "trenemy03_2.lua"),
        (8, "trenemy03_3.lua"),
        (37, "汴京_铁匠1对话.lua"),
        (37, "汴京_路人13张寡妇对话.lua"),
        (37, "汴京_路人12孙秀才对话.lua"),
        (37, "汴京_赌徒1对话.lua"),
        (37, "汴京_路人14冬梅对话.lua"),
        (37, "汴京_路人3小海对话.lua"),
        (37, "汴京_路人16乞丐对话.lua"),
        (37, "汴京_路人15刘员外对话.lua"),
        (38, "trenemy05_1.lua"),
        (38, "trobj01.lua"),
        (39, "trenemy05_2.lua"),
        (39, "trobj02.lua"),
        (40, "trenemy05_3.lua"),
        (40, "trobj03.lua"),
        (45, "trnpc01.lua"),
        (45, "trnpc03.lua"),
        (45, "trnpc04.lua"),
        (45, "trobj05.lua"),
        (45, "trobj06.lua"),
        (49, "trnpc02.lua"),
        (49, "trnpc05.lua"),
        (49, "trnpc07.lua"),
        (49, "trnpc08.lua"),
        (49, "trnpc09.lua"),
        (50, "trenemy02_1.lua"),
        (50, "trenemy02_7.lua"),
        (51, "trenemy06_1.lua"),
        (51, "trenemy06_4.lua"),
        (52, "trenemy06_5.lua"),
        (52, "trobj04.lua"),
    ] {
        let map = &maps[&id];
        let matches: Vec<_> = map
            .npcs
            .iter()
            .map(|n| (&n.script, n.x, n.y))
            .chain(map.objs.iter().map(|o| (&o.script, o.x, o.y)))
            .filter(|(s, _, _)| s.ends_with(suffix))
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
