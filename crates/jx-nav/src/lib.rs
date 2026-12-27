//! Full-map obstacle grid & 8-directional A* pathfinding, without a game engine.
//!
//! All points are scene coordinates; a cell is 32 x 32 scene units.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub use glam;
use glam::Vec2;

const SCENE_CELL: f32 = 32.0;
const REGION_CELLS_W: i32 = 16;
const REGION_CELLS_H: i32 = 32;
const MAX_EXPANDED: usize = 65_000;
pub const LONG_PATH_DIST: f32 = 1200.0;
pub const SHORT_PATH_BUDGET: usize = 4_000;
pub const LONG_PATH_BUDGET: usize = 350_000;
pub const LONG_PATH_H_WEIGHT_X10: u32 = 13;
const MAX_START_SNAP: i32 = 6;
const MAX_GOAL_SNAP: i32 = 24;
const MAX_SEGMENT_CELLS: i32 = 24;

#[inline]
pub fn scene_to_cell(p: Vec2) -> (i32, i32) {
    (
        (p.x.floor() as i32).div_euclid(32),
        (p.y.floor() as i32).div_euclid(32),
    )
}

#[inline]
pub fn cell_center(cell: (i32, i32)) -> Vec2 {
    Vec2::new(
        cell.0 as f32 * SCENE_CELL + SCENE_CELL * 0.5,
        cell.1 as f32 * SCENE_CELL + SCENE_CELL * 0.5,
    )
}

#[derive(Default, Clone)]
pub struct ObstacleMap {
    pub regions: HashMap<(i32, i32), jx_data::Obstacles>,
    pub blocked_overrides: HashSet<(i32, i32)>,
}

impl ObstacleMap {
    /// Load only the section header + section 0 obstacle grid (`<= 2560` bytes) of every `Region_C.dat` under `dir`.
    pub fn load_dir(dir: &Path) -> Self {
        let mut regions = HashMap::new();
        let Ok(rows) = std::fs::read_dir(dir) else {
            return Self::default();
        };
        let mut buf = [0u8; 2560];
        for row in rows.flatten() {
            let rpath = row.path();
            if !rpath.is_dir() {
                continue;
            }
            let Some(ry) = rpath
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_prefix("v_").or_else(|| n.strip_prefix("V_")))
                .and_then(|n| n.parse::<i32>().ok())
            else {
                continue;
            };
            let Ok(files) = std::fs::read_dir(&rpath) else {
                continue;
            };
            for file in files.flatten() {
                let fpath = file.path();
                let Some(fname) = fpath.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if !fname.to_ascii_lowercase().ends_with("_region_c.dat") {
                    continue;
                }
                let Some(rx) = fname.split('_').next().and_then(|n| n.parse::<i32>().ok()) else {
                    continue;
                };
                let Ok(mut f) = File::open(&fpath) else {
                    continue;
                };
                let mut total = 0usize;
                while total < buf.len() {
                    match f.read(&mut buf[total..]) {
                        Ok(0) => break,
                        Ok(n) => total += n,
                        Err(_) => {
                            total = 0;
                            break;
                        }
                    }
                }
                if total >= 12 {
                    if let Some(obs) = jx_data::obstacles_of(&buf[..total]) {
                        regions.insert((rx, ry), obs);
                    }
                }
            }
        }
        Self {
            regions,
            blocked_overrides: HashSet::new(),
        }
    }

    pub fn obstacle_raw_at(
        &self,
        gx: i32,
        gy: i32,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> u8 {
        if self.blocked_overrides.contains(&(gx, gy)) {
            return jx_data::OBSTACLE_NORMAL;
        }
        let rx = gx.div_euclid(REGION_CELLS_W);
        let ry = gy.div_euclid(REGION_CELLS_H);
        let cx = gx.rem_euclid(REGION_CELLS_W) as usize;
        let cy = gy.rem_euclid(REGION_CELLS_H) as usize;
        let idx = cx * (REGION_CELLS_H as usize) + cy;

        if let Some(grid) = self.regions.get(&(rx, ry)) {
            return jx_data::obstacle_raw(grid, idx);
        }
        fallback
            .and_then(|fb| fb.get(&(rx, ry)))
            .map(|grid| jx_data::obstacle_raw(grid, idx))
            .unwrap_or(jx_data::OBSTACLE_NORMAL)
    }

    pub fn is_walkable_cell(
        &self,
        gx: i32,
        gy: i32,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> bool {
        let raw = self.obstacle_raw_at(gx, gy, fallback);
        if jx_data::raw_obstacle_kind(raw) == jx_data::OBSTACLE_NULL {
            return true;
        }
        jx_data::is_half_diagonal_type(jx_data::raw_obstacle_type(raw))
    }

    pub fn is_walkable_cell_offset(
        &self,
        gx: i32,
        gy: i32,
        dx: i32,
        dy: i32,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> bool {
        let raw = self.obstacle_raw_at(gx, gy, fallback);
        jx_data::raw_obstacle_kind_at_offset(raw, dx, dy) == jx_data::OBSTACLE_NULL
    }

    pub fn obstacle_kind_at(
        &self,
        gx: i32,
        gy: i32,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> u8 {
        jx_data::raw_obstacle_kind(self.obstacle_raw_at(gx, gy, fallback))
    }

    pub fn obstacle_kind_at_point(
        &self,
        p: Vec2,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> u8 {
        let ix = p.x.floor() as i32;
        let iy = p.y.floor() as i32;
        let gx = ix.div_euclid(32);
        let gy = iy.div_euclid(32);
        let dx = ix.rem_euclid(32);
        let dy = iy.rem_euclid(32);
        jx_data::raw_obstacle_kind_at_offset(self.obstacle_raw_at(gx, gy, fallback), dx, dy)
    }

    pub fn is_walkable_point(
        &self,
        p: Vec2,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> bool {
        self.obstacle_kind_at_point(p, fallback) == jx_data::OBSTACLE_NULL
    }

    /// Walkable scene anchor inside `cell`: center `(16, 16)` for full-open cells, or the
    /// centroid of the walkable half-triangle for `LT`/`RT`/`LB`/`RB` diagonal cells.
    pub fn cell_anchor(
        &self,
        cell: (i32, i32),
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> Vec2 {
        let raw = self.obstacle_raw_at(cell.0, cell.1, fallback);
        let (ox, oy) = if jx_data::raw_obstacle_kind(raw) == jx_data::OBSTACLE_NULL {
            (16.0, 16.0)
        } else {
            match jx_data::raw_obstacle_type(raw) {
                jx_data::OBSTACLE_TYPE_LT => (24.0, 24.0),
                jx_data::OBSTACLE_TYPE_RT => (8.0, 24.0),
                jx_data::OBSTACLE_TYPE_LB => (24.0, 8.0),
                jx_data::OBSTACLE_TYPE_RB => (8.0, 8.0),
                _ => (16.0, 16.0),
            }
        };
        Vec2::new(cell.0 as f32 * SCENE_CELL + ox, cell.1 as f32 * SCENE_CELL + oy)
    }

    /// Khinh Công raycast matching server `compute_jump_pos`: leaps over `Jump`/`JumpFly` cells up to 400 scene units.
    pub fn compute_jump_landing(
        &self,
        start: Vec2,
        target: Vec2,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> Option<Vec2> {
        const MAX_JUMP_DIST: f32 = 400.0;
        const JUMP_STEP: f32 = 12.0;

        let delta = target - start;
        let raw_dist = delta.length();
        if raw_dist < 16.0 {
            return None;
        }
        let steps = (raw_dist.min(MAX_JUMP_DIST) / JUMP_STEP).floor() as i32;
        if steps < 1 {
            return None;
        }
        let dir = delta / raw_dist;
        let mut last_valid = None;
        for i in 1..=steps {
            let p = start + dir * (JUMP_STEP * i as f32);
            match self.obstacle_kind_at_point(p, fallback) {
                jx_data::OBSTACLE_NULL => last_valid = Some(p),
                jx_data::OBSTACLE_NORMAL | jx_data::OBSTACLE_FLY => break,
                _ => {}
            }
        }
        last_valid.filter(|p| p.distance(start) >= 16.0)
    }

    pub fn nearest_walkable(
        &self,
        origin: (i32, i32),
        max_radius: i32,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> Option<(i32, i32)> {
        if self.is_walkable_cell(origin.0, origin.1, fallback) {
            return Some(origin);
        }
        let mut best: Option<(i32, (i32, i32))> = None;
        for r in 1..=max_radius {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let nx = origin.0 + dx;
                    let ny = origin.1 + dy;
                    if self.is_walkable_cell(nx, ny, fallback) {
                        let d2 = dx * dx + dy * dy;
                        if best.is_none_or(|(bd2, _)| d2 < bd2) {
                            best = Some((d2, (nx, ny)));
                        }
                    }
                }
            }
            if let Some((_, c)) = best {
                // Early exit once ring radius exceeds sqrt(d2)
                if r * r >= best.unwrap().0 {
                    return Some(c);
                }
            }
        }
        best.map(|(_, c)| c)
    }

    /// Conservative grid line-of-sight check between cell anchors.
    pub fn line_clear(
        &self,
        a: (i32, i32),
        b: (i32, i32),
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> bool {
        if (b.0 - a.0).abs().max((b.1 - a.1).abs()) > MAX_SEGMENT_CELLS {
            return false;
        }
        self.scene_line_clear(
            self.cell_anchor(a, fallback),
            self.cell_anchor(b, fallback),
            fallback,
        )
    }

    /// Exact scene-space straight-line walkability check (samples every <= 4 scene units,
    /// checks sub-cell `(dx, dy)` triangles, and rejects diagonal corner cutting).
    pub fn scene_line_clear(
        &self,
        a: Vec2,
        b: Vec2,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> bool {
        let dist = (b - a).length();
        let mut prev = scene_to_cell(a);
        let end = scene_to_cell(b);
        if (end.0 - prev.0).abs().max((end.1 - prev.1).abs()) > MAX_SEGMENT_CELLS {
            return false;
        }
        if !self.is_walkable_point(a, fallback) || !self.is_walkable_point(b, fallback) {
            return false;
        }
        let steps = dist.ceil().max(1.0) as i32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let pt = a.lerp(b, t);
            if !self.is_walkable_point(pt, fallback) {
                return false;
            }
            let cur = scene_to_cell(pt);
            if cur == prev {
                continue;
            }
            if cur.0 != prev.0 && cur.1 != prev.1 {
                // Check the exact corners touching the shared grid vertex `(max(prev.0, cur.0)*32, max(prev.1, cur.1)*32)`.
                let (dx1, dy1) = (
                    if cur.0 > prev.0 { 0 } else { 31 },
                    if cur.1 > prev.1 { 0 } else { 31 },
                );
                let (dx2, dy2) = (
                    if cur.0 > prev.0 { 31 } else { 0 },
                    if cur.1 > prev.1 { 31 } else { 0 },
                );
                if !self.is_walkable_cell_offset(cur.0, prev.1, dx1, dy1, fallback)
                    || !self.is_walkable_cell_offset(prev.0, cur.1, dx2, dy2, fallback)
                {
                    return false;
                }
            }
            prev = cur;
        }
        true
    }

    /// Find a walkable waypoint sequence in scene coordinates from `start_scene` toward `goal_scene`.
    pub fn find_path(
        &self,
        start_scene: Vec2,
        goal_scene: Vec2,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
    ) -> Option<Vec<Vec2>> {
        self.find_path_with_budget(start_scene, goal_scene, fallback, MAX_EXPANDED)
    }

    /// Bounded A* pathfinding: use a smaller `max_expanded` for main-map clicks/holds to avoid frame stalls
    /// on disconnected/blocked regions, and a larger budget for long-distance minimap clicks.
    pub fn find_path_with_budget(
        &self,
        start_scene: Vec2,
        goal_scene: Vec2,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
        max_expanded: usize,
    ) -> Option<Vec<Vec2>> {
        self.find_path_with_options(start_scene, goal_scene, fallback, max_expanded, 10, false)
    }

    /// Weighted bounded A* pathfinding (`h_weight_x10 = 10` is exact A*; `13` is `w = 1.3`).
    /// When `require_reached` is `true`, returns `None` if the goal cannot actually be reached
    /// (instead of walking toward the closest cell on the wrong side of a wall/cliff).
    pub fn find_path_with_options(
        &self,
        start_scene: Vec2,
        goal_scene: Vec2,
        fallback: Option<&HashMap<(i32, i32), jx_data::Obstacles>>,
        max_expanded: usize,
        h_weight_x10: u32,
        require_reached: bool,
    ) -> Option<Vec<Vec2>> {
        let raw_start = scene_to_cell(start_scene);
        let raw_goal = scene_to_cell(goal_scene);
        let start = self.nearest_walkable(raw_start, MAX_START_SNAP, fallback)?;
        let exact_goal_walkable = self.is_walkable_point(goal_scene, fallback);
        let goal = self.nearest_walkable(raw_goal, MAX_GOAL_SNAP, fallback)?;

        if start == goal {
            let goal_anchor = self.cell_anchor(goal, fallback);
            return Some(vec![
                if exact_goal_walkable && self.scene_line_clear(start_scene, goal_scene, fallback) {
                    goal_scene
                } else {
                    goal_anchor
                },
            ]);
        }

        const DIRS: [(i32, i32, u32); 8] = [
            (-1, 0, 10),
            (1, 0, 10),
            (0, -1, 10),
            (0, 1, 10),
            (-1, -1, 14),
            (1, -1, 14),
            (-1, 1, 14),
            (1, 1, 14),
        ];
        #[inline]
        fn octile(a: (i32, i32), b: (i32, i32)) -> u32 {
            let dx = (a.0 - b.0).unsigned_abs();
            let dy = (a.1 - b.1).unsigned_abs();
            10 * dx.max(dy) + 4 * dx.min(dy)
        }

        let mut pq: BinaryHeap<Reverse<(u32, u32, i32, i32)>> = BinaryHeap::new();
        let mut g_score: HashMap<(i32, i32), u32> = HashMap::new();
        let mut parent: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
        let mut closed: HashSet<(i32, i32)> = HashSet::new();

        g_score.insert(start, 0);
        let start_h = octile(start, goal);
        pq.push(Reverse(((start_h * h_weight_x10) / 10, 0, start.0, start.1)));

        let mut best_node = start;
        let mut best_h = start_h;
        let mut reached = false;
        let mut expanded = 0usize;

        while let Some(Reverse((_, g, ux, uy))) = pq.pop() {
            let u = (ux, uy);
            if !closed.insert(u) {
                continue;
            }
            if u == goal {
                reached = true;
                best_node = u;
                break;
            }
            let h_u = octile(u, goal);
            if h_u < best_h {
                best_h = h_u;
                best_node = u;
            }
            expanded += 1;
            if expanded >= max_expanded {
                break;
            }

            let u_half = jx_data::is_half_diagonal_type(jx_data::raw_obstacle_type(
                self.obstacle_raw_at(ux, uy, fallback),
            ));

            for (dx, dy, cost) in DIRS {
                let v = (ux + dx, uy + dy);
                if closed.contains(&v) || !self.is_walkable_cell(v.0, v.1, fallback) {
                    continue;
                }
                if dx != 0 && dy != 0 {
                    if !self.is_walkable_cell(ux + dx, uy, fallback)
                        || !self.is_walkable_cell(ux, uy + dy, fallback)
                    {
                        continue;
                    }
                    let (cdx1, cdy1) = (if dx > 0 { 0 } else { 31 }, if dy > 0 { 0 } else { 31 });
                    let (cdx2, cdy2) = (if dx > 0 { 31 } else { 0 }, if dy > 0 { 31 } else { 0 });
                    if !self.is_walkable_cell_offset(ux + dx, uy, cdx1, cdy1, fallback)
                        || !self.is_walkable_cell_offset(ux, uy + dy, cdx2, cdy2, fallback)
                    {
                        continue;
                    }
                }
                let v_half = jx_data::is_half_diagonal_type(jx_data::raw_obstacle_type(
                    self.obstacle_raw_at(v.0, v.1, fallback),
                ));
                if (u_half || v_half)
                    && !self.scene_line_clear(
                        self.cell_anchor(u, fallback),
                        self.cell_anchor(v, fallback),
                        fallback,
                    )
                {
                    continue;
                }
                let ng = g + cost;
                if ng < g_score.get(&v).copied().unwrap_or(u32::MAX) {
                    g_score.insert(v, ng);
                    parent.insert(v, u);
                    let f = ng + (octile(v, goal) * h_weight_x10) / 10;
                    pq.push(Reverse((f, ng, v.0, v.1)));
                }
            }
        }

        if require_reached && !reached {
            return None;
        }
        let end_cell = if reached { goal } else { best_node };
        if end_cell == start {
            return None;
        }

        let mut cells = Vec::new();
        let mut cur = end_cell;
        cells.push(cur);
        while let Some(&prev) = parent.get(&cur) {
            cells.push(prev);
            if prev == start {
                break;
            }
            cur = prev;
        }
        cells.reverse();

        // Greedy string-pull smoothing along walkable line-of-sight segments.
        // For the first hop, test directly from the player's exact `start_scene` so we never
        // backtrack to `cell_anchor(start)` behind the player when a forward cell is clear.
        let mut pts: Vec<Vec2> = Vec::new();
        let mut idx = 0usize;
        let seg_window = MAX_SEGMENT_CELLS as usize + 1;
        if cells.len() >= 2 {
            let mut first_clear: Option<usize> = None;
            for cand in (1..cells.len().min(seg_window)).rev() {
                let target_pt = self.cell_anchor(cells[cand], fallback);
                if self.scene_line_clear(start_scene, target_pt, fallback) {
                    first_clear = Some(cand);
                    break;
                }
            }
            if let Some(first_idx) = first_clear {
                pts.push(self.cell_anchor(cells[first_idx], fallback));
                idx = first_idx;
            } else {
                // Rare corner case: player is wedged against a wall corner; step via cell anchor first.
                let start_anchor = self.cell_anchor(start, fallback);
                if start_scene.distance(start_anchor) > 1.0 {
                    pts.push(start_anchor);
                }
                let mut next = 1usize;
                for cand in (2..cells.len().min(seg_window)).rev() {
                    if self.line_clear(cells[0], cells[cand], fallback) {
                        next = cand;
                        break;
                    }
                }
                pts.push(self.cell_anchor(cells[next], fallback));
                idx = next;
            }
        }
        while idx + 1 < cells.len() {
            let mut next = idx + 1;
            let limit = (idx + seg_window).min(cells.len());
            for cand in (idx + 2..limit).rev() {
                if self.line_clear(cells[idx], cells[cand], fallback) {
                    next = cand;
                    break;
                }
            }
            pts.push(self.cell_anchor(cells[next], fallback));
            idx = next;
        }

        if pts.is_empty() {
            return None;
        }
        if reached && exact_goal_walkable {
            let prev_pt = if pts.len() >= 2 {
                pts[pts.len() - 2]
            } else {
                start_scene
            };
            if self.scene_line_clear(prev_pt, goal_scene, fallback) {
                if let Some(last) = pts.last_mut() {
                    *last = goal_scene;
                }
            } else if self.scene_line_clear(self.cell_anchor(goal, fallback), goal_scene, fallback) {
                pts.push(goal_scene);
            }
        }
        Some(pts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn astar_routes_around_wall_without_corner_cutting_and_snaps_blocked_goal() {
        let mut map = ObstacleMap::default();
        map.regions.insert((0, 0), empty_region());
        // Vertical wall at gx=5 for gy=0..=10, leaving a doorway at gy=11.
        for gy in 0..=10 {
            set_blocked(&mut map.regions, 5, gy);
        }

        let path = map
            .find_path(cell_center((2, 2)), cell_center((8, 2)), None)
            .expect("path around wall");
        assert!(!path.is_empty());
        assert!((path.last().unwrap().x - cell_center((8, 2)).x).abs() < 1.0);
        // Every waypoint cell must be walkable and avoid cutting across the wall.
        for pt in &path {
            let (cx, cy) = scene_to_cell(*pt);
            assert!(map.is_walkable_cell(cx, cy, None));
        }
        assert!(path.iter().any(|p| scene_to_cell(*p).1 >= 11));

        // Clicking directly inside the wall snaps to nearest walkable cell and succeeds.
        let snapped = map
            .find_path(cell_center((2, 2)), cell_center((5, 3)), None)
            .expect("snapped path");
        let (sx, sy) = scene_to_cell(*snapped.last().unwrap());
        assert!(map.is_walkable_cell(sx, sy, None));
    }

    #[test]
    fn compute_jump_landing_leaps_over_jumpfly_and_stops_at_normal_wall() {
        let mut map = ObstacleMap::default();
        let mut grid = empty_region();
        grid[5 * 32 + 5] = jx_data::OBSTACLE_JUMP_FLY;
        grid[9 * 32 + 5] = jx_data::OBSTACLE_NORMAL;
        map.regions.insert((0, 0), grid);

        let start = cell_center((3, 5));
        let landing = map
            .compute_jump_landing(start, cell_center((12, 5)), None)
            .expect("should jump across OBSTACLE_JUMP_FLY fence");
        let lc = scene_to_cell(landing);
        assert!(lc.0 > 5 && lc.0 < 9, "landed at {lc:?}");

        let blocked = map.compute_jump_landing(
            Vec2::new(8.0 * 32.0 + 24.0, 5.0 * 32.0 + 16.0),
            cell_center((10, 5)),
            None,
        );
        assert!(blocked.is_none());
    }

    #[test]
    fn weighted_astar_routes_around_long_wall_cleanly() {
        let mut map = ObstacleMap::default();
        // Open 16x10 region area (256 x 320 cells) with a 120-cell barrier blocking the direct line.
        for ry in 0..8 {
            for rx in 0..10 {
                map.regions.insert((rx, ry), empty_region());
            }
        }
        for gy in 20..140 {
            set_blocked(&mut map.regions, 80, gy);
        }

        let start = cell_center((20, 80));
        let goal = cell_center((140, 80));
        let path = map
            .find_path_with_options(start, goal, None, LONG_PATH_BUDGET, LONG_PATH_H_WEIGHT_X10, true)
            .expect("weighted A* should route around 120-cell wall");
        assert!(!path.is_empty());
        assert!(
            path.last().unwrap().distance(goal) <= 1.0,
            "expected goal {:?}, got {:?}",
            goal,
            path.last()
        );
        let mut prev = start;
        for wp in &path {
            assert!(map.is_walkable_point(*wp, None), "blocked waypoint {wp:?}");
            assert!(
                map.scene_line_clear(prev, *wp, None),
                "non-clear segment {prev:?}->{wp:?}"
            );
            prev = *wp;
        }
    }

    #[test]
    fn disconnected_island_returns_none_instead_of_partial_path() {
        let mut map = ObstacleMap::default();
        map.regions.insert((0, 0), empty_region());
        // Full vertical wall at gx=8 cutting region (0,0) into two disconnected halves.
        for gy in 0..32 {
            set_blocked(&mut map.regions, 8, gy);
        }

        let west = cell_center((3, 10));
        let east = cell_center((12, 10));
        assert!(
            map.find_path_with_options(west, east, None, LONG_PATH_BUDGET, LONG_PATH_H_WEIGHT_X10, true)
                .is_none(),
            "disconnected area must return None instead of leading into the wall"
        );
    }
}
