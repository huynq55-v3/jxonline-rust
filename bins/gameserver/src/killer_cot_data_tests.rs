//! Data verification tests for Killer (Sát thủ) & Challenge of Time (Thách thức thời gian).
use jx_data::{DataRoot, IniFile};

use crate::{
    region::load_map,
    world::{load_worlds, WorldState},
};

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn challenge_of_time_maps_464_to_495_registered_and_loadable() {
    let root = DataRoot::open("../../data/server").expect("cần data/server đã chuẩn bị");
    let worlds = load_worlds(&root);

    for id in 464..=495 {
        let slots: Vec<_> = worlds.iter().filter(|s| s.id == id).collect();
        assert_eq!(slots.len(), 1, "WorldSet thiếu/trùng map {id}");
        let slot = slots[0];
        assert_eq!(slot.folder, r"特殊用地\杀手的试炼", "map {id} folder mismatch");
        assert!(
            matches!(slot.state, WorldState::Loaded { .. }),
            "map {id} failed to load .wor: {:?}",
            slot.state
        );
    }

    // Load at least one basic map (464) and one advanced map (480).
    for id in [464, 480] {
        let slot = worlds.iter().find(|s| s.id == id).expect("slot exists");
        let map = load_map(&root, slot).expect("load_map succeeded");
        assert_eq!(map.real_regions.len(), 24, "map {id} must load all 24 region_s.dat files");
        // Verify BOAT_POSX=1559, BOAT_POSY=3226 (from include.lua) lies within the .wor rect.
        let (rx, ry) = ((1559 * 32) / 512, (3226 * 32) / 1024);
        if let WorldState::Loaded {
            left,
            top,
            right,
            bottom,
            ..
        } = slot.state
        {
            assert!(
                (left..=right).contains(&rx) && (top..=bottom).contains(&ry),
                "map {id} spawn region ({rx},{ry}) outside .wor rect ({left},{top},{right},{bottom})"
            );
        }
    }
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn killer_boss_table_and_droprates_present() {
    let root = DataRoot::open("../../data/server").expect("cần data/server đã chuẩn bị");
    let killer_txt = root
        .read_text(r"\settings\task\tollgate\killer\killer.txt")
        .expect("killer.txt");
    let lines: Vec<&str> = killer_txt
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(lines.len(), 161, "killer.txt must have header + 160 bosses");
    for (idx, line) in lines[1..].iter().enumerate() {
        let id: usize = line
            .split('\t')
            .next()
            .unwrap()
            .trim()
            .parse()
            .expect("boss id integer");
        assert_eq!(id, idx + 1, "killer.txt boss IDs must be contiguous 1..=160");
    }

    for lv in (20..=90).step_by(10) {
        let path = format!(r"\settings\droprate\boss\bosstask_lev{lv}.ini");
        assert!(root.read_text(&path).is_ok(), "missing {path}");
    }
}

#[test]
#[cfg_attr(no_client_data, ignore = "cần data/client")]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn challenge_of_time_wor_matches_shxt_client() {
    let server = DataRoot::open("../../data/server").expect("cần data/server");
    let client = DataRoot::open("../../data/client").expect("cần data/client");
    let s_wor = IniFile::parse(&server.read_text(r"\maps\特殊用地\杀手的试炼.wor").unwrap());
    let c_wor = IniFile::parse(&client.read_text(r"\maps\特殊用地\杀手的试炼.wor").unwrap());
    assert_eq!(
        s_wor.get_rect("MAIN", "rect"),
        c_wor.get_rect("MAIN", "rect"),
        "server and SHXT 2006 client .wor rect must match"
    );
}
