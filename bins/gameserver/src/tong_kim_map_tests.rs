//! Kiểm tra nạp map Tống Kim (44, 323-386, 516-517) và vùng client của 357-359 (#527).

use std::fs;
use std::path::Path;

use jx_data::{obstacles_of, DataRoot};

use crate::region::load_map;
use crate::world::{load_worlds, WorldState};

fn tong_kim_registered_maps() -> Vec<i32> {
    let mut ids = vec![44];
    ids.extend(323..=331);
    ids.extend(344..=355);
    ids.extend(357..=380);
    ids.extend(384..=386);
    ids.extend([516, 517]);
    ids
}

fn count_region_files(dir: &Path, suffix: &str) -> (usize, usize) {
    let mut total = 0usize;
    let mut valid_obstacles = 0usize;
    let Ok(rows) = fs::read_dir(dir) else {
        return (0, 0);
    };
    for row in rows.flatten() {
        let p = row.path();
        if !p.is_dir() {
            continue;
        }
        let Ok(files) = fs::read_dir(&p) else {
            continue;
        };
        for f in files.flatten() {
            let fp = f.path();
            let Some(name) = fp.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.to_ascii_lowercase().ends_with(suffix) {
                total += 1;
                if let Ok(bytes) = fs::read(&fp) {
                    if obstacles_of(&bytes).is_some() {
                        valid_obstacles += 1;
                    }
                }
            }
        }
    }
    (total, valid_obstacles)
}

#[test]
#[cfg_attr(any(no_server_data, no_client_data), ignore = "cần data/client và data/server")]
fn tong_kim_maps_load_server_and_client_regions() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let server_root = DataRoot::open(base.join("server")).expect("open data/server");
    let client_root = DataRoot::open(base.join("client")).expect("open data/client");
    let worlds = load_worlds(&server_root);

    for id in tong_kim_registered_maps() {
        let matches: Vec<_> = worlds.iter().filter(|w| w.id == id).collect();
        assert_eq!(matches.len(), 1, "WorldSet map {id} phải đăng ký đúng 1 lần");
        let slot = matches[0];
        assert!(
            matches!(slot.state, WorldState::Loaded { .. }),
            "map {id} chưa Loaded: {:?}",
            slot.state
        );
        let map = load_map(&server_root, slot).expect("load_map");
        assert!(!map.real_regions.is_empty(), "map {id}: thiếu vùng server thực");

        let rel = slot.folder.replace('\\', "/");
        let cli_dir = client_root.dir(&format!("maps/{rel}")).unwrap_or_default();
        let (cli_cnt, cli_ok) = count_region_files(&cli_dir, "_region_c.dat");
        assert!(cli_cnt > 0, "map {id} ({rel}): thiếu _Region_C.dat ở client");
        assert_eq!(cli_cnt, cli_ok, "map {id} ({rel}): có _Region_C.dat lỗi header/obstacle");
    }

    // 357-359: 21 vùng server và 25 vùng client từ update01.pak SHXT 2006.
    for id in 357..=359 {
        let slot = worlds.iter().find(|w| w.id == id).unwrap();
        let map = load_map(&server_root, slot).unwrap();
        assert_eq!(map.real_regions.len(), 21, "map {id}: kỳ vọng 21 vùng server");
        let rel = slot.folder.replace('\\', "/");
        let (cli_cnt, cli_ok) =
            count_region_files(&client_root.dir(&format!("maps/{rel}")).unwrap_or_default(), "_region_c.dat");
        assert_eq!(cli_cnt, 25, "map {id}: kỳ vọng 25 vùng client");
        assert_eq!(cli_ok, 25, "map {id}: 25 vùng client phải đọc được obstacle");
    }

    // 381-383: blocker thiếu _Region_S.dat nên chưa đăng ký WorldSet (chỉ kiểm tra có 420 vùng client).
    let (milin_c, milin_ok) = count_region_files(
        &client_root.dir("maps/特殊用地/密林战场").unwrap_or_default(),
        "_region_c.dat",
    );
    assert_eq!(milin_c, 420, "381-383: kỳ vọng 420 vùng client");
    assert_eq!(milin_ok, 420, "381-383: 420 vùng client phải đọc được obstacle");
    for id in 381..=383 {
        assert!(
            !worlds.iter().any(|w| w.id == id),
            "map {id} chưa có đủ _Region_S.dat thì chưa được đăng ký WorldSet"
        );
    }
}
