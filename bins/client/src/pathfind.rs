//! Client side of the shared pathfinder `jx-nav`: loads the obstacle grid of the current map and
//! runs long searches in Bevy background tasks, for main-map and minimap click-to-move.

use std::collections::HashMap;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

pub use jx_nav::{
    scene_to_cell, ObstacleMap, LONG_PATH_BUDGET, LONG_PATH_DIST, LONG_PATH_H_WEIGHT_X10, SHORT_PATH_BUDGET,
};

use crate::files::Files;
use crate::world::MapView;
use crate::Form;

#[derive(Resource, Default)]
pub struct PathGrid {
    pub loaded_dir: Option<PathBuf>,
    pending: Option<(PathBuf, Task<ObstacleMap>)>,
    path_task: Option<(bool, Task<Option<Vec<Vec2>>>)>,
    pub map: ObstacleMap,
}

impl PathGrid {
    pub fn cancel_path_task(&mut self) {
        self.path_task = None;
    }

    /// Spawn a long-distance Weighted A* search on `AsyncComputeTaskPool` so the main thread never stalls.
    pub fn spawn_long_path(
        &mut self,
        start: Vec2,
        goal: Vec2,
        fallback: HashMap<(i32, i32), jx_data::Obstacles>,
        notify_on_fail: bool,
    ) {
        let map = self.map.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            map.find_path_with_options(
                start,
                goal,
                Some(&fallback),
                LONG_PATH_BUDGET,
                LONG_PATH_H_WEIGHT_X10,
                true,
            )
        });
        self.path_task = Some((notify_on_fail, task));
    }

    /// Poll an in-flight async pathfinding task; returns `Some((notify_on_fail, result))` once done.
    pub fn poll_path_task(&mut self) -> Option<(bool, Option<Vec<Vec2>>)> {
        let (notify, mut task) = self.path_task.take()?;
        if let Some(res) = block_on(future::poll_once(&mut task)) {
            Some((notify, res))
        } else {
            self.path_task = Some((notify, task));
            None
        }
    }
}

/// Async-load all `Region_C.dat` obstacle headers for the current map directory without blocking frames.
pub fn sync_path_grid(f: Res<Form>, view: Res<MapView>, files: Res<Files>, mut grid: ResMut<PathGrid>) {
    if !f.in_game {
        return;
    }
    if grid.loaded_dir != view.dir {
        grid.loaded_dir = view.dir.clone();
        grid.map = ObstacleMap::default();
        grid.pending = None;
        grid.path_task = None;
        if let Some(ref dir) = view.dir {
            let dir_bg = dir.clone();
            let dir_key = dir.clone();
            let files = files.clone();
            let task = AsyncComputeTaskPool::get().spawn(async move {
                let map = files.map_obstacles(&dir_bg);
                info!("pathfind loaded {} region obstacle grids from {}", map.regions.len(), dir_bg.display());
                map
            });
            grid.pending = Some((dir_key, task));
        }
    }
    if let Some((dir, mut task)) = grid.pending.take() {
        if let Some(loaded) = block_on(future::poll_once(&mut task)) {
            if grid.loaded_dir.as_ref() == Some(&dir) {
                grid.map = loaded;
            }
        } else {
            grid.pending = Some((dir, task));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jx_nav::cell_center;
    use std::path::Path;

    fn empty_region() -> jx_data::Obstacles {
        Box::new([0u8; 16 * 32])
    }

    fn set_blocked(regions: &mut HashMap<(i32, i32), jx_data::Obstacles>, gx: i32, gy: i32) {
        let rx = gx.div_euclid(16);
        let ry = gy.div_euclid(32);
        let cx = gx.rem_euclid(16) as usize;
        let cy = gy.rem_euclid(32) as usize;
        let grid = regions.entry((rx, ry)).or_insert_with(empty_region);
        grid[cx * 32 + cy] = 1;
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn loads_baling_obstacle_grid_and_finds_real_town_and_wilds_paths() {
        let client = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let Some(dir) = jx_data::DataRoot::open(client).ok().and_then(|r| r.dir("maps/luong_ho_khu/ba_lang_huyen")) else {
            return;
        };
        let map = ObstacleMap::load_dir(&dir);
        assert!(map.regions.len() >= 500, "regions {}", map.regions.len());

        let spawn = Vec2::new(50432.0, 100864.0);
        for (label, goal) in [
            ("Tangmen Guard", Vec2::new(51623.0, 101582.0)),
            ("Deer East", Vec2::new(54000.0, 100651.0)),
            ("Deer West", Vec2::new(48414.0, 99947.0)),
            ("South Wilds", Vec2::new(49984.0, 106000.0)),
            ("North Click (snaps)", Vec2::new(52192.0, 97000.0)),
        ] {
            let path = map
                .find_path(spawn, goal, None)
                .unwrap_or_else(|| panic!("expected path for {label}"));
            assert!(!path.is_empty(), "{label} empty path");
            let mut prev_pt = spawn;
            for pt in &path {
                assert!(map.is_walkable_point(*pt, None), "{label} blocked waypoint {pt:?}");
                assert!(
                    map.scene_line_clear(prev_pt, *pt, None),
                    "{label} non-clear segment {prev_pt:?}->{pt:?}"
                );
                prev_pt = *pt;
            }
        }
    }

    fn simulate_walk_strict(map: &ObstacleMap, start: Vec2, path: &[Vec2]) -> Vec2 {
        let mut pos = start;
        let max_step = 3.0_f32;
        for &wp in path {
            for _ in 0..4000 {
                let d = wp - pos;
                let dist = d.length();
                if dist <= max_step {
                    assert!(
                        map.is_walkable_point(wp, None),
                        "blocked waypoint {wp:?} cell {:?}",
                        scene_to_cell(wp)
                    );
                    pos = wp;
                    break;
                }
                let next = pos + (d / dist) * max_step;
                assert!(
                    map.is_walkable_point(next, None),
                    "walked into blocked point {next:?} (cell {:?}) moving from {pos:?} toward {wp:?}",
                    scene_to_cell(next)
                );
                pos = next;
            }
            assert!((pos - wp).length() < 0.01, "failed to reach waypoint {wp:?}");
        }
        pos
    }

    #[test]
    fn main_map_click_behind_wall_simulates_cleanly_from_wall_corner() {
        let mut map = ObstacleMap::default();
        map.regions.insert((0, 0), empty_region());
        // Vertical wall at gx=5 from gy=2..=8; player hugs the top-right corner of cell (4,5).
        for gy in 2..=8 {
            set_blocked(&mut map.regions, 5, gy);
        }
        let start = Vec2::new(4.0 * 32.0 + 30.0, 5.0 * 32.0 + 2.0);
        let goal = Vec2::new(6.0 * 32.0 + 2.0, 5.0 * 32.0 + 2.0);
        assert!(!map.scene_line_clear(start, goal, None));

        let path = map.find_path(start, goal, None).expect("path around wall");
        let end = simulate_walk_strict(&map, start, &path);
        assert!(end.distance(goal) <= 8.0, "ended at {end:?}, goal {goal:?}");
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn baling_main_map_obstacles_and_521_977_simulate_cleanly() {
        let client = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let Some(dir) = jx_data::DataRoot::open(client).ok().and_then(|r| r.dir("maps/luong_ho_khu/ba_lang_huyen")) else {
            return;
        };
        let map = ObstacleMap::load_dir(&dir);

        // (52100, 97700) is HUD (521, 977) inside region (101, 95) (zero-length sec0 = open grass).
        let pos_521_977 = Vec2::new(52100.0, 97700.0);
        let c521 = scene_to_cell(pos_521_977);
        assert!(map.is_walkable_cell(c521.0, c521.1, None), "(521, 977) must be walkable");
        let north_gate = Vec2::new(52192.0, 99072.0);
        let p1 = map.find_path(north_gate, pos_521_977, None).expect("path to 521,977");
        let e1 = simulate_walk_strict(&map, north_gate, &p1);
        assert!(e1.distance(pos_521_977) <= 24.0, "ended at {e1:?}");

        // Main-map clicks near Baling spawn behind real buildings/fences must route cleanly.
        let spawn = Vec2::new(50432.0, 100864.0);
        for goal in [Vec2::new(49936.0, 100624.0), Vec2::new(50960.0, 100592.0)] {
            assert!(map.is_walkable_point(goal, None), "goal {goal:?} walkable");
            assert!(!map.scene_line_clear(spawn, goal, None), "expected obstacle between spawn and {goal:?}");
            let path = map.find_path(spawn, goal, None).expect("route around town building");
            assert!(path.len() >= 2, "expected multi-waypoint detour, got {path:?}");
            let end = simulate_walk_strict(&map, spawn, &path);
            assert!(end.distance(goal) <= 24.0, "ended at {end:?} vs {goal:?}");
        }
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn long_tuyen_thon_client_regions_parse_and_walk_cleanly() {
        let client = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let Some(dir) = jx_data::DataRoot::open(client).ok().and_then(|r| r.dir("maps/giang_nam_khu/long_tuyen_thon")) else {
            return;
        };
        let map = ObstacleMap::load_dir(&dir);
        assert!(
            map.regions.len() >= 600,
            "expected >= 600 decompressed Region_C cells, got {}",
            map.regions.len()
        );
        // Warp landing from Ngũ Độc (1520, 3569) and both RevivePos entries (65, 66)
        let wudu_entry = Vec2::new(1520.0 * 32.0, 3569.0 * 32.0);
        let rev65 = Vec2::new(52960.0, 105472.0);
        let rev66 = Vec2::new(51808.0, 102208.0);
        for pt in [wudu_entry, rev65, rev66] {
            let c = scene_to_cell(pt);
            assert!(
                map.is_walkable_cell(c.0, c.1, None),
                "Long Tuyền Thôn point {pt:?} (cell {c:?}) must be walkable"
            );
        }
        let path = map
            .find_path_with_budget(wudu_entry, rev65, None, 35_000)
            .expect("path from Wudu warp entry into Long Tuyen Thon");
        assert!(!path.is_empty());
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn vu_di_son_grass_regions_fill_rect_and_walk_cleanly() {
        let client = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let Some(dir) = jx_data::DataRoot::open(client).ok().and_then(|r| r.dir("maps/giang_nam_khu/vu_di_son/vu_di_son")) else {
            return;
        };
        let map = ObstacleMap::load_dir(&dir);
        assert_eq!(
            map.regions.len(),
            2_376,
            "expected all 2376 Vu Di Son regions (72x33) in jxonline-data"
        );
        // Walk across real regions inside Vũ Di Sơn (`v_079`, x=73..107)
        let start = map
            .nearest_walkable((89 * 16 + 8, 79 * 32 + 16), 16, None)
            .map(|c| map.cell_anchor(c, None))
            .expect("walkable start in Vu Di Son");
        let goal = map
            .nearest_walkable((91 * 16 + 8, 79 * 32 + 16), 16, None)
            .map(|c| map.cell_anchor(c, None))
            .expect("walkable goal in Vu Di Son");
        let path = map
            .find_path_with_budget(start, goal, None, 35_000)
            .expect("path across real regions in Vu Di Son");
        assert!(!path.is_empty());
        let end = simulate_walk_strict(&map, start, &path);
        assert!(end.distance(goal) <= 8.0, "ended at {end:?}, goal {goal:?}");
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn wudu_148_174_bridges_path_and_walk_cleanly() {
        let client = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let Some(dir) = jx_data::DataRoot::open(client).ok().and_then(|r| r.dir("maps/giang_nam_khu/ngu_doc_giao/ngu_doc")) else {
            return;
        };
        let map = ObstacleMap::load_dir(&dir);

        // Standing on the upper wooden bridge at HUD (148, 174) -> cell (1187, 2784) (OBSTACLE_TYPE_RB = 0x51)
        let on_upper_bridge = map.cell_anchor((1187, 2784), None);
        assert!(
            map.is_walkable_point(on_upper_bridge, None),
            "upper bridge anchor {on_upper_bridge:?} must be walkable"
        );

        // Cross upper bridge SW to open bank (1181, 2789) and NE to (1188, 2782)
        let sw_bank = cell_center((1181, 2789));
        let ne_bank = cell_center((1188, 2782));
        let p_sw = map
            .find_path(on_upper_bridge, sw_bank, None)
            .expect("path across upper bridge SW");
        let end_sw = simulate_walk_strict(&map, on_upper_bridge, &p_sw);
        assert!(end_sw.distance(sw_bank) <= 8.0);

        let p_ne = map
            .find_path(end_sw, ne_bank, None)
            .expect("path across upper bridge NE");
        let end_ne = simulate_walk_strict(&map, end_sw, &p_ne);
        assert!(end_ne.distance(ne_bank) <= 8.0);

        // Cross lower bridge from NW bank (1179, 2791) to SE bank (1186, 2798)
        let nw_lower = cell_center((1179, 2791));
        let se_lower = cell_center((1186, 2798));
        let p_lower = map
            .find_path(nw_lower, se_lower, None)
            .expect("path across lower bridge");
        let end_lower = simulate_walk_strict(&map, nw_lower, &p_lower);
        assert!(end_lower.distance(se_lower) <= 8.0);
    }
}
