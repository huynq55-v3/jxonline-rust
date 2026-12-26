//! Kiểm tra manifest dữ liệu Thiên Vương (#561): 18 map, vùng, NPC/obj, trap 2 chiều,
//! tuyến thuyền Ba Lăng ↔ Thiên Vương ↔ Thanh Loa đảo, bảo toàn nhánh Long Ngũ và giữ đóng 63/64.

use std::collections::HashMap;
use std::path::Path;

use jx_data::DataRoot;

use crate::quest_guide::parse_newworld_target;
use crate::region::load_map;
use crate::world::{load_worlds, WorldState};

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn tianwang_manifest_maps_producers_traps_and_boat_routes() {
    let root =
        DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server")).unwrap();
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../scripts/tianwang_data_manifest.json")).unwrap();
    let worlds = load_worlds(&root);

    for excluded in [63, 64] {
        assert!(
            !worlds.iter().any(|w| w.id == excluded),
            "map {excluded} (phòng đệ tử Thiên Vương) ngoài phạm vi, không được mở"
        );
    }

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

    // Các cặp trap/obj cầu thang hai chiều trong chuỗi Thiên Vương.
    for (a, b) in [
        (59, 60),
        (59, 61),
        (59, 62),
        (59, 65),
        (59, 66),
        (68, 69),
        (53, 70),
        (70, 71),
        (70, 73),
        (71, 73),
        (53, 74),
        (74, 77),
    ] {
        for (from, to) in [(a, b), (b, a)] {
            assert!(
                maps[&from].traps.values().any(|tid| targets.get(tid) == Some(&to)),
                "thiếu trap đặt trên map {from} tới {to}"
            );
        }
    }

    // Đáy Động Đình hồ tầng 1 ↔ tầng 2 (66 ↔ 67) đặt bằng OBJ cầu thang chạy script trong /trap/.
    for (from, to, suffix) in [
        (66, 67, "洞庭湖底1to洞庭湖底2.lua"),
        (67, 66, "洞庭湖底2to洞庭湖底1.lua"),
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

    // Tuyến thuyền hai chiều: Ba Lăng (53) ↔ Thiên Vương (59) ↔ Thanh Loa đảo (68).
    for (npc_script, target_maps) in [
        (
            "script/两湖区/巴陵县/npc/巴陵县_洞庭湖码头船夫1对话.lua",
            &[59][..],
        ),
        (
            "script/两湖区/巴陵县/npc/巴陵县_洞庭湖码头船夫2对话.lua",
            &[59][..],
        ),
        (
            "script/两湖区/天王帮/天王帮/npc/天王帮_码头帮众对话.lua",
            &[53, 68][..],
        ),
        ("script/两湖区/天王帮/青螺岛/npc/twnpc11/twnpc11.lua", &[59][..]),
    ] {
        let text = root.read_text(npc_script).unwrap();
        for to in target_maps {
            assert!(
                text.contains(&format!("NewWorld({to}")),
                "{npc_script} không gọi NewWorld({to})"
            );
        }
    }

    // Bảo toàn nhánh Sơ nhập Long Ngũ trên NPC dùng chung ở Ba Lăng huyện.
    for shared in [
        "script/两湖区/巴陵县/npc/巴陵县_杂货店老板对话.lua",
        "script/两湖区/巴陵县/npc/巴陵县_药店老板对话.lua",
    ] {
        let text = root.read_text(shared).unwrap();
        assert!(
            text.contains("jiaoyutasknpc.lua"),
            "{shared} mất nhánh Sơ nhập Long Ngũ"
        );
    }

    // Kiểm tra các producer NPC / obj nhiệm vụ Thiên Vương nằm trong vùng đã nạp.
    for (id, suffix) in [
        (53, "巴陵县_酒店老板对话.lua"),
        (53, "巴陵县_杂货店老板对话.lua"),
        (53, "巴陵县_药店老板对话.lua"),
        (53, "巴陵县_洞庭湖码头船夫1对话.lua"),
        (59, "天王帮_码头帮众对话.lua"),
        (59, "twnpc01.lua"),
        (59, "twnpc03.lua"),
        (59, "twnpc04.lua"),
        (59, "twnpc06.lua"),
        (59, "twnpc07.lua"),
        (59, "twnpc08.lua"),
        (59, "twnpc09.lua"),
        (60, "twnpc02.lua"),
        (61, "twnpc05.lua"),
        (62, "twnpc10.lua"),
        (65, "twenemy01.lua"),
        (67, "twenemy05.lua"),
        (68, "twnpc11.lua"),
        (68, "twenemy06_1.lua"),
        (68, "twobj01.lua"),
        (69, "twenemy06_2.lua"),
        (70, "twobj02.lua"),
        (70, "twobj03.lua"),
        (70, "twobj04.lua"),
        (71, "twenemy02_1.lua"),
        (71, "twenemy02_2.lua"),
        (71, "twenemy02_3.lua"),
        (73, "twenemy04.lua"),
        (77, "twenemy03.lua"),
        (131, "路人_丘英.lua"),
        (155, "路人_何暮雪.lua"),
        (176, "路人_张小泉.lua"),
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
