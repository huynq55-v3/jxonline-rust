//! Kiểm tra Tây Sơn thôn (175) và Lưỡng Thủy động (181) (#366):
//! nạp server/client, trap hai chiều với 179/193/195, cấp quái 181=85, và 0 NPC đời sau ở 175.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use jx_data::DataRoot;

use crate::region::parse_newworld_target;
use crate::region::load_map;
use crate::world::{load_worlds, WorldState};

fn has_region_files(dir: &Path, suffix: &str) -> bool {
    let Ok(rows) = fs::read_dir(dir) else {
        return false;
    };
    for row in rows.flatten() {
        let p = row.path();
        if !p.is_dir() {
            continue;
        }
        if let Ok(files) = fs::read_dir(&p) {
            for f in files.flatten() {
                if f.path()
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(suffix))
                {
                    return true;
                }
            }
        }
    }
    false
}

fn collect_trap_targets(root: &DataRoot, dir: &str, out: &mut HashMap<u32, i32>) {
    let full = root.dir(dir).unwrap_or_default();
    let Ok(entries) = fs::read_dir(&full) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let rel = path.strip_prefix(root.root()).unwrap().to_str().unwrap();
            collect_trap_targets(root, rel, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("lua") {
            let rel = path.strip_prefix(root.root()).unwrap().to_str().unwrap();
            if !rel.replace('\\', "/").contains("/trap/") {
                continue;
            }
            if let Ok(text) = root.read_text(rel) {
                if let Some(target) = parse_newworld_target(&text) {
                    let vpath = format!("\\{}", rel.replace('/', "\\"));
                    out.insert(jx_pak::file_name_to_id(&jx_data::encode_gbk(&vpath)), target);
                }
            }
        }
    }
}

#[test]
#[cfg_attr(any(no_server_data, no_client_data), ignore = "cần data/client và data/server")]
fn xishan_liangshui_maps_load_traps_and_levels() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let server_root = DataRoot::open(base.join("server")).expect("open data/server");
    let client_root = DataRoot::open(base.join("client")).expect("open data/client");
    let worlds = load_worlds(&server_root);

    let mut maps = HashMap::new();
    for id in [175, 181, 179, 193, 195] {
        let slot = worlds
            .iter()
            .find(|w| w.id == id)
            .unwrap_or_else(|| panic!("map {id} chưa có trong WorldSet.ini"));
        assert!(
            matches!(slot.state, WorldState::Loaded { .. }),
            "map {id} chưa Loaded: {:?}",
            slot.state
        );
        let loaded = load_map(&server_root, slot).expect("load_map");
        assert!(!loaded.real_regions.is_empty(), "map {id}: thiếu vùng server");
        let cli_dir = client_root.dir(&format!("maps/{}", slot.folder)).unwrap_or_default();
        assert!(has_region_files(&cli_dir, "_region_c.dat"), "map {id}: thiếu vùng client");
        maps.insert(id, loaded);
    }

    // Map 175 có 0 NPC cứng trong _Region_S.dat (10 NPC SHXT được nạp qua addxishancunnpc.lua).
    assert_eq!(maps[&175].npcs.len(), 0, "map 175 kỳ vọng 0 NPC trong _Region_S.dat");

    // Kiểm tra cấp quái trong MapList.ini.
    let maplist = server_root.read_text(r"\settings\MapList.ini").unwrap();
    let mut kv = HashMap::new();
    for line in maplist.lines() {
        if let Some((k, v)) = line.trim().split_once('=') {
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    assert_eq!(kv.get("181_NpcAutoLevelFlag").map(String::as_str), Some("1"));
    assert_eq!(kv.get("181_NpcAutoLevelMin").map(String::as_str), Some("85"));
    assert_eq!(kv.get("181_NpcAutoLevelMax").map(String::as_str), Some("85"));
    assert!(!kv.contains_key("175_NpcAutoLevelFlag"));

    // Kiểm tra đủ các cặp trap hai chiều (ngoại trừ lối sang map 196 thuộc #298).
    let mut targets = HashMap::new();
    for dir in [
        "script/江南区/西山村",
        "script/江南区/罗霄山/两水洞迷宫",
        "script/江南区/罗霄山/罗霄山/trap",
        "script/江南区/武夷山/武夷山/trap",
        "script/江南区/雁荡山/雁荡山/trap",
    ] {
        collect_trap_targets(&server_root, dir, &mut targets);
    }
    for (a, b) in [(175, 195), (181, 179), (181, 193), (181, 195)] {
        for (from, to) in [(a, b), (b, a)] {
            assert!(
                maps[&from].traps.values().any(|tid| targets.get(tid) == Some(&to)),
                "thiếu trap đặt trên map {from} tới {to}"
            );
        }
    }
}
