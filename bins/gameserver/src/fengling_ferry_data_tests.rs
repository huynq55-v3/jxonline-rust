//! Kiểm tra dữ liệu và script SHXT cho Phong Lăng Độ (#551).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use jx_data::DataRoot;

use crate::lua_vm::{run_script, ScriptPlayerView};
use crate::player::{CharacterStats, PlayerTables};
use crate::region::load_map;
use crate::world::{load_worlds, WorldState};

const FORBIDDEN: &[&str] = &[
    "pgaming",
    "jiefang_jieri",
    "activitysys",
    "change_destiny",
    "huoyuedu",
    "1692",
    "signet_head",
    "1094",
    "2745",
    "AddStatData",
    "tbLog",
    "check_new_shuizeitask",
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

#[test]
#[cfg_attr(any(no_server_data, no_client_data), ignore = "cần data/client và data/server")]
fn fengling_ferry_maps_and_spawn_table_valid() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let server_root = DataRoot::open(base.join("server")).expect("open data/server");
    let client_root = DataRoot::open(base.join("client")).expect("open data/client");
    let worlds = load_worlds(&server_root);

    for id in 336..=339 {
        let slot = worlds
            .iter()
            .find(|w| w.id == id)
            .unwrap_or_else(|| panic!("map {id} chưa có trong WorldSet.ini"));
        assert!(
            matches!(slot.state, WorldState::Loaded { .. }),
            "map {id} chưa Loaded: {:?}",
            slot.state
        );
        let map = load_map(&server_root, slot).expect("load_map");
        assert!(!map.real_regions.is_empty(), "map {id}: thiếu vùng server");
        let cli_dir = client_root.dir(&format!("maps/{}", slot.folder)).unwrap_or_default();
        assert!(has_region_files(&cli_dir, "_region_c.dat"), "map {id}: thiếu vùng client");
    }

    // Kiểm tra MapList.ini không còn PARTNER_OFF cho 337-339.
    let maplist = server_root.read_text(r"\settings\MapList.ini").unwrap();
    for id in 337..=339 {
        assert!(
            !maplist.contains(&format!("{id}_NewWorldParam=PARTNER_OFF")),
            "MapList.ini vẫn còn {id}_NewWorldParam=PARTNER_OFF"
        );
    }

    // Kiểm tra systemtimetask.txt có đủ 24 mốc giờ phút 0 cho fldmap_boat1.lua.
    let stt = server_root.read_text(r"\settings\systemtimetask.txt").unwrap();
    let mut hours = Vec::new();
    for line in stt.lines().skip(1) {
        if line.to_ascii_lowercase().contains("fldmap_boat1.lua") {
            let cols: Vec<&str> = line.split('\t').collect();
            assert_eq!(cols[1].trim(), "0", "dòng lệch phút: {line}");
            hours.push(cols[0].trim().parse::<i32>().unwrap());
        }
    }
    hours.sort();
    assert_eq!(hours, (0..24).collect::<Vec<_>>());
}

#[test]
#[cfg_attr(no_server_data, ignore = "cần data/server")]
fn fengling_ferry_scripts_clean_and_tabfile_loads_via_lua() {
    let root =
        DataRoot::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server")).unwrap();
    let tables = jx_legacy_loader::load_player_tables(&root);
    let scripts = [
        r"\script\missions\fengling_ferry\bossdeath.lua",
        r"\script\missions\fengling_ferry\fld_death.lua",
        r"\script\missions\fengling_ferry\fld_head.lua",
        r"\script\missions\fengling_ferry\fld_landingtimer.lua",
        r"\script\missions\fengling_ferry\fld_smalltimer.lua",
        r"\script\missions\fengling_ferry\fldmap_boat1.lua",
        r"\script\missions\fengling_ferry\fldmap_boat2.lua",
        r"\script\missions\fengling_ferry\fldmap_boat3.lua",
        r"\script\missions\fengling_ferry\mission.lua",
        r"\script\missions\fengling_ferry\shuizeideath.lua",
        r"\script\中原北区\风陵渡\npc\south_boatman_head.lua",
        r"\script\中原北区\风陵渡\npc\north_boatman_head.lua",
    ];
    for path in scripts {
        let text = root.read_text(path).unwrap_or_else(|e| panic!("đọc {path}: {e}"));
        let lower = text.to_ascii_lowercase();
        for tok in FORBIDDEN {
            assert!(
                !lower.contains(&tok.to_ascii_lowercase()),
                "{path} vẫn còn tham chiếu cấm `{tok}`"
            );
        }
    }

    // Xác nhận sửa lỗi fld_death.lua & fld_head.lua.
    let fld_death = root.read_text(r"\script\missions\fengling_ferry\fld_death.lua").unwrap();
    assert!(fld_death.contains("Msg2MSAll(MISSIONID,"));
    let fld_head = root.read_text(r"\script\missions\fengling_ferry\fld_head.lua").unwrap();
    assert!(fld_head.contains("posation <= 0 or posation > 3"));

    // Xác nhận 渡船刷怪点.txt nạp qua TabFile_Load / fld_getadata và fld_landingpos chạy đúng.
    let stats = CharacterStats::new_wood(&tables);
    let mut player = ScriptPlayerView {
        name: "test_fld".to_string(),
        team: Default::default(),
        world: 337,
        x: 50400,
        y: 102240,
        stats,
    };
    let loaded_worlds = HashMap::from([(336, (37056, 94848)), (337, (50400, 102240))]);
    let check_code = r#"
Include("\\script\\missions\\fengling_ferry\\fld_head.lua")
function __verify_fld()
    local rows = GetTabFileHeight(npcthiefpos)
    if rows < 60 then error("expected >= 60 rows, got " .. tostring(rows)) end
    local x, y = fld_getadata(npcthiefpos)
    if not x or not y or x < 49000 or x > 54000 or y < 100000 or y > 106000 then
        error("bad coord: " .. tostring(x) .. "," .. tostring(y))
    end
    local m0 = fld_landingpos(0)
    local m4 = fld_landingpos(4)
    if m0 ~= nil or m4 ~= nil then error("out-of-range landingpos must return nil") end
    local m1, x1, y1 = fld_landingpos(1)
    if m1 ~= 336 or x1 ~= 1158 or y1 ~= 2964 then error("bad landingpos(1)") end
    Msg2Player("FLD_OK rows=" .. rows .. " x=" .. x .. " y=" .. y)
end
"#;
    let tmp_rel = "script/__verify_fld_551.lua";
    let tmp_path = root.root().join(tmp_rel);
    fs::write(&tmp_path, check_code).unwrap();
    let res = run_script(
        &root,
        &tables,
        &loaded_worlds,
        r"\script\__verify_fld_551.lua",
        "__verify_fld",
        &mut player,
    );
    let _ = fs::remove_file(&tmp_path);
    let outcome = res.expect("Lua verify failed");
    assert!(
        outcome.messages.iter().any(|m| m.starts_with("FLD_OK ")),
        "messages: {:?}",
        outcome.messages
    );
}
