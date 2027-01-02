//! Kiểm tra dữ liệu Tây Sơn đảo (342) (#380): nạp server/client, cấp quái 95,
//! tắt mục hậu SHXT trong goldendroprate_jinshandao.ini, NPC lối vào map 175 và
//! script SHXT 2005 sạch không còn PGaming/DiViSonDao.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use jx_data::DataRoot;

use crate::combat::{build_npcs, NpcTemplateTable};
use crate::map_spawns::PlacedNpcs;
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

#[test]
#[cfg_attr(any(no_server_data, no_client_data), ignore = "cần data/client và data/server")]
fn tay_son_dao_342_loads_regions_npcs_mobs_droprate_and_shxt_scripts() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let server_root = DataRoot::open(base.join("server")).expect("open data/server");
    let client_root = DataRoot::open(base.join("client")).expect("open data/client");
    let worlds = load_worlds(&server_root);

    let slot_342 = worlds
        .iter()
        .find(|w| w.id == 342)
        .expect("map 342 chưa có trong WorldSet.ini");
    assert!(
        matches!(slot_342.state, WorldState::Loaded { .. }),
        "map 342 chưa Loaded: {:?}",
        slot_342.state
    );
    let mut map_342 = load_map(&server_root, slot_342).expect("load_map 342");
    assert!(!map_342.real_regions.is_empty(), "map 342 thiếu vùng server");

    let cli_dir = client_root
        .dir(&format!("maps/{}", slot_342.folder))
        .unwrap_or_default();
    assert!(
        has_region_files(&cli_dir, "_region_c.dat"),
        "map 342 thiếu vùng client"
    );

    // Kiểm tra MapList.ini cấp quái 95..=95.
    let maplist = server_root.read_text(r"\settings\MapList.ini").unwrap();
    let mut kv = HashMap::new();
    for line in maplist.lines() {
        if let Some((k, v)) = line.trim().split_once('=') {
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    assert_eq!(kv.get("342_NpcAutoLevelFlag").map(String::as_str), Some("1"));
    assert_eq!(kv.get("342_NpcAutoLevelMin").map(String::as_str), Some("95"));
    assert_eq!(kv.get("342_NpcAutoLevelMax").map(String::as_str), Some("95"));

    // Kiểm tra mục hậu SHXT 6,1,1672 đã bị tắt (RandRate=0) trong goldendroprate_jinshandao.ini.
    let gold = server_root
        .read_text(r"\settings\droprate\goldennpc\goldendroprate_jinshandao.ini")
        .unwrap();
    let mut cur_particular = "";
    for raw in gold.lines() {
        let s = raw.trim();
        if s.starts_with('[') && s.ends_with(']') {
            cur_particular = "";
        } else if let Some(val) = s.strip_prefix("Particular=") {
            cur_particular = val.trim();
        } else if cur_particular == "1672" {
            if let Some(rate) = s.strip_prefix("RandRate=") {
                assert_eq!(rate.trim(), "0", "6,1,1672 phải có RandRate=0");
            }
        }
    }

    // Kiểm tra NPC lối vào đặt qua placed_npcs.txt trên map 175.
    let slot_175 = worlds
        .iter()
        .find(|w| w.id == 175)
        .expect("map 175 chưa có trong WorldSet.ini");
    let mut map_175 = load_map(&server_root, slot_175).expect("load_map 175");
    PlacedNpcs::of_jx().place(std::slice::from_mut(&mut map_175));
    assert!(
        map_175.npcs.iter().any(|n| n.template == 306
            && n.script.to_ascii_lowercase().contains("npc_buxingrenshi.lua")),
        "thiếu Bất Tỉnh Nhân Sĩ trên map 175"
    );
    assert!(
        map_175.npcs.iter().any(|n| n.template == 242
            && n.script.to_ascii_lowercase().contains("npc_xishanxiaoer.lua")),
        "thiếu Tây Sơn Tiểu Nhị trên map 175"
    );

    // Kiểm tra script NPC đảo trên map 342 và số lượng quái chiến đấu cấp 95.
    PlacedNpcs::of_jx().place(std::slice::from_mut(&mut map_342));
    for needle in ["boatman.lua", "npc_tiejiang.lua", "npc_yaofan.lua"] {
        assert!(
            map_342
                .npcs
                .iter()
                .any(|n| n.script.to_ascii_lowercase().contains(needle)),
            "map 342 thiếu NPC script {needle}"
        );
    }
    let templates = jx_legacy_loader::load_npc_templates(&server_root);
    let live_npcs = build_npcs(&server_root, std::slice::from_ref(&map_342), &templates);
    let mobs: Vec<_> = live_npcs.iter().filter(|n| n.kind == 0).collect();
    println!(
        "map 342 loaded: npcs_total={}, combat_mobs={}, mob_levels={:?}",
        live_npcs.len(),
        mobs.len(),
        mobs.iter().map(|m| m.level).take(5).collect::<Vec<_>>()
    );
    assert!(!mobs.is_empty(), "map 342 không có quái chiến đấu nào");
    assert!(
        mobs.iter().all(|m| m.level == 95),
        "mọi quái trên map 342 phải cấp 95"
    );
    // NPC đối thoại (kind != 0) không bị ghi đè bởi NpcAutoLevelFlag.
    let dialogs: Vec<_> = live_npcs.iter().filter(|n| n.kind != 0).collect();
    assert!(!dialogs.is_empty(), "map 342 phải có NPC đối thoại");
    assert!(
        dialogs.iter().any(|n| n.level != 95),
        "NPC đối thoại không được bị ghi đè cấp bởi NpcAutoLevelFlag"
    );

    // Kiểm tra hai script lối vào sạch PGaming / hậu SHXT.
    for path in [
        r"\script\江南区\西山村\npc\npc_buxingrenshi.lua",
        r"\script\江南区\西山村\npc\npc_xishanxiaoer.lua",
    ] {
        let txt = server_root.read_text(path).expect(path);
        for banned in ["DiViSonDao", "pgaming", "G_ACTIVITY", "DailogClass"] {
            assert!(!txt.contains(banned), "{path} vẫn còn {banned}");
        }
    }
}
