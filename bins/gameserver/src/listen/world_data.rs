use super::*;

#[derive(Debug, Clone)]
pub struct MapObjInstance {
    pub id: u32,
    pub world: i32,
    pub x: i32,
    pub y: i32,
    pub data_id: i32,
    pub dir: i16,
    pub name: String,
    pub script: String,
}

pub(crate) fn build_map_objs(root: &DataRoot, maps: &[LoadedMap]) -> Vec<MapObjInstance> {
    let mut obj_names: HashMap<i32, String> = HashMap::new();
    if let Ok(txt) = root.read_text(r"\settings\obj\ObjData.txt") {
        let mut lines = txt.lines();
        if let Some(hdr_line) = lines.next() {
            let hdr: Vec<&str> = hdr_line.trim_end_matches('\r').split('\t').map(str::trim).collect();
            let col = |name: &str| hdr.iter().position(|h| h.eq_ignore_ascii_case(name));
            if let (Some(c_id), Some(c_name)) = (col("DataID"), col("Name")) {
                for line in lines {
                    let cols: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
                    let Ok(id) = cols.get(c_id).map(|s| s.trim()).unwrap_or("").parse::<i32>() else {
                        continue;
                    };
                    let nm = cols.get(c_name).map(|s| s.trim()).unwrap_or("");
                    if !nm.is_empty() {
                        obj_names.insert(id, nm.to_string());
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut next_id = 1u32;
    for m in maps {
        for o in &m.objs {
            if o.script.trim().is_empty() {
                continue;
            }
            let name = wudang_quest_obj_name(&o.script)
                .map(str::to_string)
                .or_else(|| obj_names.get(&o.data_id).cloned())
                .unwrap_or_default();
            out.push(MapObjInstance {
                id: next_id,
                world: m.id,
                x: o.x,
                y: o.y,
                data_id: o.data_id,
                dir: o.dir,
                name,
                script: o.script.clone(),
            });
            next_id += 1;
        }
    }
    out
}

/// Original `Region_S.dat` reuses `DataID=2` ("Bảo rương 2") for all three Wudang
/// graduation chests (`wdobj01..03`) and `DataID=279` ("Đương Quy") for four of the
/// five herbs (`wdobj04..07`). Override labels from the script path so map labels
/// match the chest order and `AddEventItem(...)` rewards.
pub(super) fn wudang_quest_obj_name(script: &str) -> Option<&'static str> {
    let low = script.replace('/', "\\").to_ascii_lowercase();
    if low.ends_with(r"\vo_dang_phai\vo_dang_phai\obj\wdobj01.lua") {
        Some("Bảo rương 1")
    } else if low.ends_with(r"\vo_dang_phai\vo_dang_phai\obj\wdobj02.lua") {
        Some("Bảo rương 2")
    } else if low.ends_with(r"\vo_dang_phai\vo_dang_phai\obj\wdobj03.lua") {
        Some("Bảo rương 3")
    } else if low.ends_with(r"\phuc_nguu_son\phuc_nguu_son_dong\obj\wdobj04.lua") {
        Some("Đương Quy")
    } else if low.ends_with(r"\phuc_nguu_son\phuc_nguu_son_dong\obj\wdobj05.lua") {
        Some("Hợp Hoan")
    } else if low.ends_with(r"\phuc_nguu_son\phuc_nguu_son_dong\obj\wdobj06.lua") {
        Some("Huyền Sâm")
    } else if low.ends_with(r"\phuc_nguu_son\phuc_nguu_son_dong\obj\wdobj07.lua") {
        Some("Phòng Kỷ")
    } else if low.ends_with(r"\phuc_nguu_son\phuc_nguu_son_dong\obj\wdobj08.lua") {
        Some("Chu Sa")
    } else {
        None
    }
}

pub(super) fn load_revive_positions(root: &DataRoot) -> (HashMap<(i32, i32), (i32, i32)>, HashMap<i32, (i32, i32)>) {
    let mut exact = HashMap::new();
    let mut defaults = HashMap::new();
    let Ok(txt) = root.read_text(r"\settings\RevivePos.ini") else {
        return (exact, defaults);
    };
    let mut cur_world: Option<i32> = None;
    for raw in txt.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            cur_world = line[1..line.len() - 1].trim().parse::<i32>().ok();
            continue;
        }
        let Some(wid) = cur_world else { continue };
        let Some((k, v)) = line.split_once('=') else { continue };
        let Ok(rev_id) = k.trim().parse::<i32>() else { continue };
        let mut nums = v.split(',').filter_map(|p| p.trim().parse::<i32>().ok());
        let (Some(x), Some(y)) = (nums.next(), nums.next()) else { continue };
        exact.insert((wid, rev_id), (x, y));
        defaults.entry(wid).or_insert((x, y));
    }
    (exact, defaults)
}

impl World {
    pub(super) fn validate_revive_candidate(&self, w: i32, x: i32, y: i32) -> Option<(i32, i32, i32)> {
        if !self.loaded_worlds.contains_key(&w) {
            return None;
        }
        let min_cells = if self.indoor_worlds.contains(&w) {
            1
        } else {
            MIN_OUTDOOR_OPEN_CELLS
        };
        find_nearest_open_walkable(&self.obstacles, w, x, y, min_cells, 64)
            .map(|(nx, ny)| (w, nx, ny))
    }

    pub(super) fn resolve_revive_pos(&self, rev_world: i32, rev_id: i32, cur_world: i32) -> (i32, i32, i32) {
        if let Some(&(x, y)) = self.revive_positions.get(&(rev_world, rev_id)) {
            if let Some(pos) = self.validate_revive_candidate(rev_world, x, y) {
                return pos;
            }
        }
        if let Some(&(x, y)) = self.default_revive.get(&rev_world) {
            if let Some(pos) = self.validate_revive_candidate(rev_world, x, y) {
                return pos;
            }
        }
        if let Some(&(x, y)) = self.default_revive.get(&cur_world) {
            if let Some(pos) = self.validate_revive_candidate(cur_world, x, y) {
                return pos;
            }
        }
        if let Some(&(x, y)) = self.loaded_worlds.get(&rev_world) {
            if let Some(pos) = self.validate_revive_candidate(rev_world, x, y) {
                return pos;
            }
        }
        if let Some(&(x, y)) = self.loaded_worlds.get(&cur_world) {
            if let Some(pos) = self.validate_revive_candidate(cur_world, x, y) {
                return pos;
            }
        }
        (self.spawn_world, self.spawn_x, self.spawn_y)
    }
}

pub(super) fn index_trap_scripts(root: &DataRoot) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    for rel in root.list_under("/script") {
        if !rel.to_ascii_lowercase().ends_with(".lua") {
            continue;
        }
        let vpath = format!("\\{}", rel.trim_start_matches('/').replace('/', "\\"));
        let gbk = jx_data::encode_gbk(&jx_data::ten_file::to_original(&vpath));
        let id = jx_pak::file_name_to_id(&gbk);
        map.entry(id).or_insert(vpath);
    }
    map
}

pub(super) fn parse_set_pos_args(code_line: &str) -> Option<(i32, i32)> {
    let idx = code_line.find("SetPos")?;
    let rest = &code_line[idx + "SetPos".len()..];
    let open = rest.find('(')?;
    let close = rest[open + 1..].find(')')?;
    let inner = &rest[open + 1..open + 1 + close];
    let (a, b) = inner.split_once(',')?;
    let x = a.trim().parse::<i32>().ok()?;
    let y = b.trim().parse::<i32>().ok()?;
    Some((x, y))
}

impl World {
    pub(super) fn objs_of(&self, map: i32) -> impl Iterator<Item = &MapObjInstance> {
        let late = self.late_maps.iter().flat_map(move |maps| maps.objs(map));
        self.map_objs.iter().filter(move |obj| obj.world == map).chain(late)
    }
}

/// The start reads the gates once for all maps, so only tests use this.
#[cfg(test)]
pub(super) fn build_safe_zones(
    root: &DataRoot,
    maps: &[LoadedMap],
    trap_scripts: &HashMap<u32, String>,
    map_rules: &MapRules,
) -> (HashMap<i32, SafeCells>, HashSet<u32>) {
    let gates = gate_seeds(root, trap_scripts);
    (safe_zones_of(maps, &gates, map_rules), gates.into_keys().collect())
}

/// The traps that switch the fight state, each with a cell on the safe side when its script has one.
pub(crate) type GateSeeds = HashMap<u32, Option<(i32, i32)>>;

pub(super) fn gate_seeds(root: &DataRoot, trap_scripts: &HashMap<u32, String>) -> GateSeeds {
    let mut toggle_in_seeds: HashMap<u32, Option<(i32, i32)>> = HashMap::new();
    for (&tid, vpath) in trap_scripts {
        let Ok(txt) = root.read_text(vpath) else { continue };
        let mut has_fight_0 = false;
        let mut has_fight_1 = false;
        let mut last_pos: Option<(i32, i32)> = None;
        let mut in_seed: Option<(i32, i32)> = None;
        for raw in txt.lines() {
            let code = raw.split("--").next().unwrap_or("");
            if let Some(pt) = parse_set_pos_args(code) {
                last_pos = Some(pt);
            }
            let compact: String = code.chars().filter(|c| !c.is_whitespace()).collect();
            if compact.contains("SetFightState(0)") {
                has_fight_0 = true;
                if in_seed.is_none() {
                    in_seed = last_pos;
                }
            }
            if compact.contains("SetFightState(1)") {
                has_fight_1 = true;
            }
        }
        if has_fight_0 && has_fight_1 {
            toggle_in_seeds.insert(tid, in_seed);
        }
    }
    toggle_in_seeds
}

pub(crate) fn safe_zones_of(
    maps: &[LoadedMap],
    toggle_in_seeds: &GateSeeds,
    map_rules: &MapRules,
) -> HashMap<i32, SafeCells> {
    let mut safe_zones = HashMap::new();

    for map in maps {
        let gate_cells: HashSet<(i32, i32)> = map
            .traps
            .iter()
            .filter(|(_, tid)| toggle_in_seeds.contains_key(tid))
            .map(|(&cell, _)| cell)
            .collect();
        if gate_cells.is_empty() {
            if let Some((cx, cy, radius)) = map_rules.safe_circle(map.id) {
                let r_cells = (radius / 32).max(1);
                let gcx = cx.div_euclid(32);
                let gcy = cy.div_euclid(32);
                let r2 = (radius as i64) * (radius as i64);
                let mut safe = HashSet::new();
                for gy in (gcy - r_cells)..=(gcy + r_cells) {
                    for gx in (gcx - r_cells)..=(gcx + r_cells) {
                        let dx = (gx * 32 + 16 - cx) as i64;
                        let dy = (gy * 32 + 16 - cy) as i64;
                        if dx * dx + dy * dy <= r2 {
                            safe.insert((gx, gy));
                        }
                    }
                }
                if !safe.is_empty() {
                    safe_zones.insert(map.id, safe);
                }
            }
            continue;
        }

        let cell_raw = |gx: i32, gy: i32| -> Option<u8> {
            let rx = gx.div_euclid(16);
            let ry = gy.div_euclid(32);
            let cx = gx.rem_euclid(16) as usize;
            let cy = gy.rem_euclid(32) as usize;
            map.obstacles
                .get(&(rx, ry))
                .map(|g| jx_data::obstacle_raw(g, cx * 32 + cy))
        };
        let walk_s = |gx: i32, gy: i32| -> bool {
            cell_raw(gx, gy)
                .is_some_and(|raw| jx_data::raw_obstacle_kind(raw) == jx_data::OBSTACLE_NULL)
        };
        let edge_open = |raw: u8, dx: i32, dy: i32| -> bool {
            if jx_data::raw_obstacle_kind(raw) == jx_data::OBSTACLE_NULL {
                return true;
            }
            match jx_data::raw_obstacle_type(raw) {
                jx_data::OBSTACLE_TYPE_LT => matches!((dx, dy), (1, 0) | (0, 1)),
                jx_data::OBSTACLE_TYPE_RT => matches!((dx, dy), (-1, 0) | (0, 1)),
                jx_data::OBSTACLE_TYPE_LB => matches!((dx, dy), (1, 0) | (0, -1)),
                jx_data::OBSTACLE_TYPE_RB => matches!((dx, dy), (-1, 0) | (0, -1)),
                _ => false,
            }
        };
        let can_step = |ux: i32, uy: i32, dx: i32, dy: i32| -> bool {
            let (Some(ru), Some(rv)) = (cell_raw(ux, uy), cell_raw(ux + dx, uy + dy)) else {
                return false;
            };
            edge_open(ru, dx, dy) && edge_open(rv, -dx, -dy)
        };

        let mut barrier = HashSet::with_capacity(gate_cells.len() * 9);
        for &(gx, gy) in &gate_cells {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    barrier.insert((gx + dx, gy + dy));
                }
            }
        }

        let mut seeds = Vec::new();
        let present_tids: HashSet<u32> = map
            .traps
            .values()
            .copied()
            .filter(|tid| toggle_in_seeds.contains_key(tid))
            .collect();
        for tid in present_tids {
            if let Some(Some(pt)) = toggle_in_seeds.get(&tid) {
                if walk_s(pt.0, pt.1) {
                    if !barrier.contains(pt) {
                        seeds.push(*pt);
                    } else {
                        'ring: for r in 1..=3 {
                            for dx in -r..=r {
                                for dy in -r..=r {
                                    let c = (pt.0 + dx, pt.1 + dy);
                                    if walk_s(c.0, c.1) && !barrier.contains(&c) {
                                        seeds.push(c);
                                        break 'ring;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if seeds.is_empty() {
            let sp = (map.spawn_x.div_euclid(32), map.spawn_y.div_euclid(32));
            if walk_s(sp.0, sp.1) && !barrier.contains(&sp) {
                seeds.push(sp);
            }
        }

        let mut safe: HashSet<(i32, i32)> = seeds.iter().copied().collect();
        let mut q: VecDeque<(i32, i32)> = seeds.into_iter().collect();
        while let Some((ux, uy)) = q.pop_front() {
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let v = (ux + dx, uy + dy);
                if safe.contains(&v) || barrier.contains(&v) || !can_step(ux, uy, dx, dy) {
                    continue;
                }
                safe.insert(v);
                q.push_back(v);
            }
        }

        let halo_in: Vec<(i32, i32)> = barrier
            .difference(&gate_cells)
            .copied()
            .filter(|&(x, y)| {
                [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .iter()
                    .any(|&(dx, dy)| {
                        safe.contains(&(x + dx, y + dy)) && can_step(x + dx, y + dy, -dx, -dy)
                    })
            })
            .collect();
        safe.extend(halo_in);

        if !safe.is_empty() {
            safe_zones.insert(map.id, safe);
        }
    }

    safe_zones
}

pub(crate) fn sync_zone_fight_state(
    safe_zones: &impl Lookup<i32, SafeCells>,
    role: &mut Role,
) -> Option<&'static str> {
    let safe = safe_zones.get(&role.world)?;
    let cell = (role.x.div_euclid(32), role.y.div_euclid(32));
    let want = if safe.contains(&cell) { 0 } else { 1 };
    if role.stats.fight_state == want {
        return None;
    }
    role.stats.set_fight_state(want);
    role.stat_dirty = true;
    Some(if want != 0 {
        "Bạn đã rời khu an toàn trong thành (Chiến đấu — chạy sẽ tiêu hao thể lực)."
    } else {
        "Bạn đã vào khu an toàn trong thành (Phi chiến đấu — không thể chiến đấu, chạy không tốn thể lực)."
    })
}

/// General fight-state rule across map/script/warp transitions:
/// - When `role.world` has a `safe_zones` table, delegate to `sync_zone_fight_state`.
/// - When `role.world` has no `safe_zones` table (wilderness/cave maps like 195 Nhạn Đãng Sơn)
///   and the player moved from another map (`prev_world != role.world`) while previously in
///   non-combat state (`prev_fight_state == 0`) without the script explicitly enabling safe/peace
///   mode (`role.stats.fight_state == 0`), default to combat mode (`fight_state = 1`).
pub(crate) fn sync_world_transition_fight_state(
    safe_zones: &impl Lookup<i32, SafeCells>,
    prev_world: i32,
    prev_fight_state: i32,
    role: &mut Role,
) -> Option<&'static str> {
    if safe_zones.contains_key(&role.world) {
        return sync_zone_fight_state(safe_zones, role);
    }
    if prev_world != role.world && prev_fight_state == 0 && role.stats.fight_state == 0 {
        role.stats.set_fight_state(1);
        role.stat_dirty = true;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trap trong file bản đồ lưu mã băm của đường dẫn gốc, nên tên trên đĩa không được làm đổi mã.
    #[test]
    fn trap_ids_come_from_the_original_names() {
        let new = r"\script\luong_ho_khu\ba_lang_huyen\trap\a.lua";
        let old = jx_data::ten_file::to_original(new);
        assert_ne!(old, new);
        for (case, on_disk) in [("old", old.as_ref()), ("new", new)] {
            let dir = std::env::temp_dir().join(format!("jx-trap-ids-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let file = dir.join(on_disk.trim_start_matches('\\').replace('\\', "/"));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "function main() end").unwrap();
            let root = DataRoot::open(&dir).unwrap();
            // Mã băm GBK của đường dẫn gốc, tính bằng một chương trình khác.
            assert_eq!(index_trap_scripts(&root), HashMap::from([(0xfb37_0eab, new.to_string())]), "{case}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
