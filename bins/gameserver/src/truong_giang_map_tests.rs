//! Kiểm tra dữ liệu và trap của map 9, 12, 23 (#112).
use std::collections::HashMap;
use std::path::Path;

use jx_data::DataRoot;

use crate::region::{load_map, parse_newworld_target};
use crate::world::{load_worlds, WorldState};

fn trap(root: &DataRoot, path: &str, target: i32) -> u32 {
    let vpath = format!(r"\script\{}", path.replace('/', "\\"));
    let text = root.read_text(&vpath).expect("đọc Lua trap");
    assert_eq!(parse_newworld_target(&text), Some(target), "{vpath}");
    jx_pak::file_name_to_id(&jx_data::encode_gbk(&vpath))
}

#[test]
#[cfg_attr(
    any(no_server_data, no_client_data),
    ignore = "cần data/client và data/server"
)]
fn truong_giang_maps_load_and_connect() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let server = DataRoot::open(base.join("server")).expect("data/server");
    let client = DataRoot::open(base.join("client")).expect("data/client");
    let worlds = load_worlds(&server);
    let mut maps = HashMap::new();
    for id in [9, 12, 23, 11, 13, 21] {
        let slot = worlds
            .iter()
            .find(|w| w.id == id)
            .expect("WorldSet thiếu map");
        assert!(
            matches!(slot.state, WorldState::Loaded { .. }),
            "map {id}: {:?}",
            slot.state
        );
        let map = load_map(&server, slot).expect("load_map");
        assert!(!map.real_regions.is_empty(), "map {id}: thiếu vùng server");
        let dir = client
            .dir(&format!("maps/{}", slot.folder))
            .expect("thư mục client");
        assert!(
            std::fs::read_dir(dir).unwrap().flatten().any(|e| {
                e.path().is_dir()
                    && std::fs::read_dir(e.path()).is_ok_and(|files| {
                        files.flatten().any(|f| {
                            f.file_name()
                                .to_string_lossy()
                                .to_ascii_lowercase()
                                .ends_with("_region_c.dat")
                        })
                    })
            }),
            "map {id}: thiếu vùng client"
        );
        maps.insert(id, map);
    }
    let links = [
        (9, 11, "西南北区/长江源头/长江源头/trap/长江源头to成都.lua"),
        (11, 9, "西南北区/成都/成都/连接trap/成都to长江源头.lua"),
        (9, 13, "西南北区/长江源头/长江源头/trap/长江源头to峨嵋派.lua"),
        (13, 9, "西南北区/峨嵋派/峨嵋派/trap/峨嵋派to长江源头.lua"),
        (12, 11, "西南北区/成都/信相寺后院地道/trap/信相寺后院地道to成都.lua"),
        (11, 12, "西南北区/成都/成都/连接trap/成都to信相寺后院地道迷宫.lua"),
        (21, 23, "西南北区/青城山/青城山/trap/青城山to神仙洞接口6.lua"),
        (23, 21, "西南北区/青城山/神仙洞迷宫/trap/神仙洞接口6to青城山.lua"),
        (21, 23, "西南北区/青城山/青城山/trap/青城山to神仙洞接口8.lua"),
        (23, 21, "西南北区/青城山/神仙洞迷宫/trap/神仙洞接口8to青城山.lua"),
        (21, 23, "西南北区/青城山/青城山/trap/青城山to神仙洞接口9.lua"),
        (23, 21, "西南北区/青城山/神仙洞迷宫/trap/神仙洞接口9to青城山.lua"),
    ];
    for (from, to, path) in links {
        let id = trap(&server, path, to);
        assert!(
            maps[&from].traps.values().any(|&t| t == id),
            "map {from} thiếu trap tới {to}"
        );
    }
    let closed = trap(
        &server,
        "西南北区/长江源头/长江源头/trap/长江源头to雁石洞.lua",
        10,
    );
    assert!(maps[&9].traps.values().any(|&t| t == closed));
    // NewWorld chỉ nhận đích có trong loaded_worlds. Kiểm tra Lua thật khi map 10 đóng.
    let tables = jx_legacy_loader::load_player_tables(&server);
    let mut view = crate::lua_vm::ScriptPlayerView {
        name: "Kiểm tra".into(),
        team: Default::default(),
        world: 9,
        x: 32,
        y: 32,
        stats: crate::player::CharacterStats::new_wood(&tables),
    };
    let loaded = HashMap::from([(9, (32, 32))]);
    let outcome = crate::lua_vm::run_script(
        &server,
        &tables,
        &loaded,
        r"\script\西南北区\长江源头\长江源头\trap\长江源头to雁石洞.lua",
        "main",
        &mut view,
    )
    .unwrap();
    assert!(outcome.warped.is_none());
    assert_eq!(view.world, 9);
}
