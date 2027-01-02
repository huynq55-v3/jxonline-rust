//! Kiểm tra 12 động luyện công Hoàng Hà và Dược Vương Cốc (#365):
//! nạp server/client, nối trap hai chiều từ 122/140/141/145, cấp quái MapList.ini,
//! và lối sang map 125 an toàn khi map 125 chưa được tải.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;

use jx_data::DataRoot;

use crate::lua_vm::{run_script, ScriptPlayerView};
use crate::player::{CharacterStats, PlayerTables};
use crate::region::parse_newworld_target;
use crate::region::load_map;
use crate::world::{load_worlds, WorldState};

const ENTRY_MAPS: [i32; 4] = [122, 140, 141, 145];
const TARGET_LEVELS: [(i32, i32); 12] = [
    (123, 75),
    (124, 95),
    (142, 75),
    (143, 85),
    (144, 95),
    (146, 35),
    (147, 55),
    (148, 65),
    (149, 75),
    (150, 85),
    (151, 85),
    (152, 95),
];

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
fn huanghe_yaowang_maps_load_levels_and_two_way_reachability() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let server_root = DataRoot::open(base.join("server")).expect("open data/server");
    let client_root = DataRoot::open(base.join("client")).expect("open data/client");
    let worlds = load_worlds(&server_root);

    let all_ids: Vec<i32> = ENTRY_MAPS
        .iter()
        .copied()
        .chain(TARGET_LEVELS.iter().map(|(id, _)| *id))
        .collect();
    let allowed: HashSet<i32> = all_ids.iter().copied().collect();

    let mut maps = HashMap::new();
    for id in &all_ids {
        let slot = worlds
            .iter()
            .find(|w| w.id == *id)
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
        maps.insert(*id, loaded);
    }

    // Kiểm tra cấp quái trong MapList.ini.
    let maplist = server_root.read_text(r"\settings\MapList.ini").unwrap();
    let mut kv = HashMap::new();
    for line in maplist.lines() {
        if let Some((k, v)) = line.trim().split_once('=') {
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    for (id, want) in TARGET_LEVELS {
        let want_s = want.to_string();
        assert_eq!(kv.get(&format!("{id}_NpcAutoLevelFlag")).map(String::as_str), Some("1"));
        assert_eq!(kv.get(&format!("{id}_NpcAutoLevelMin")).map(String::as_str), Some(want_s.as_str()));
        assert_eq!(kv.get(&format!("{id}_NpcAutoLevelMax")).map(String::as_str), Some(want_s.as_str()));
    }

    // Xây dựng đồ thị đi lại thực tế qua trap đã đặt trên _Region_S.dat.
    let mut trap_targets = HashMap::new();
    collect_trap_targets(&server_root, "script/西北北区/黄河源头", &mut trap_targets);
    collect_trap_targets(&server_root, "script/西北北区/药王谷", &mut trap_targets);

    let mut fwd: HashMap<i32, HashSet<i32>> = HashMap::new();
    let mut rev: HashMap<i32, HashSet<i32>> = HashMap::new();
    for (&from, map) in &maps {
        for tid in map.traps.values() {
            if let Some(&to) = trap_targets.get(tid) {
                if allowed.contains(&to) {
                    fwd.entry(from).or_default().insert(to);
                    rev.entry(to).or_default().insert(from);
                }
            }
        }
    }

    let bfs = |graph: &HashMap<i32, HashSet<i32>>| -> HashSet<i32> {
        let mut seen: HashSet<i32> = ENTRY_MAPS.iter().copied().collect();
        let mut q: VecDeque<i32> = ENTRY_MAPS.iter().copied().collect();
        while let Some(u) = q.pop_front() {
            if let Some(nexts) = graph.get(&u) {
                for &v in nexts {
                    if seen.insert(v) {
                        q.push_back(v);
                    }
                }
            }
        }
        seen
    };
    let reachable_fwd = bfs(&fwd);
    let reachable_rev = bfs(&rev);
    for (id, _) in TARGET_LEVELS {
        assert!(reachable_fwd.contains(&id), "không đi tới được map {id} từ 122/140/141/145");
        assert!(reachable_rev.contains(&id), "không quay lại được 122/140/141/145 từ map {id}");
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn huanghe_trap_to_unloaded_125_is_safe() {
    let root =
        DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let stats = CharacterStats::new_wood(&tables);
    let mut player = ScriptPlayerView {
        name: "test_hh".to_string(),
        team: Default::default(),
        world: 122,
        x: 51200,
        y: 102400,
        stats,
    };
    let mut loaded_worlds = HashMap::new();
    loaded_worlds.insert(122, (51200, 102400));
    // Cố ý không nạp map 125 để xác nhận trap vẫn an toàn khi 125-130 chưa mở.
    let outcome = run_script(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\西北北区\黄河源头\黄河源头\trap\黄河源头4to留仙洞一层1.lua",
        "main",
        &mut player,
    )
    .expect("trap script should not error");
    assert_eq!(outcome.warped, None);
    assert_eq!(player.world, 122);
    assert!(
        outcome.messages.iter().any(|m| m.contains("125")),
        "kỳ vọng thông báo map 125 chưa tải: {:?}",
        outcome.messages
    );
}
