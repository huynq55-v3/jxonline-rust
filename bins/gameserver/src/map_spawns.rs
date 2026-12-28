//! People and bosses that the pack places on maps, and fallback safe-zone radii
//! for towns/cities without `Region_S.dat` trap gates.

use jx_data::{DataRoot, TabFile};

use crate::region::{LoadedMap, NpcSpawn};

const PLACED_NPCS: &str = r"\settings\placed_npcs.txt";

/// Safe zone radius for towns/cities without `Region_S.dat` trap gates.
pub fn dynamic_town_safe_zone(world_id: i32) -> Option<(i32, i32, i32)> {
    Some(match world_id {
        // Long Môn Trấn & Côn Lôn Phái (chưa có Region_S.dat)
        121 => (64000, 143200, 2600), // Long Môn Trấn
        131 => (50624, 101600, 2200), // Côn Lôn Phái
        _ => return None,
    })
}

/// One row of `placed_npcs.txt`. A cell has 32 units.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PlacedNpc {
    map: i32,
    template: i32,
    level: i16,
    kind: i16,
    cell_x: i32,
    cell_y: i32,
    name: String,
    script: String,
}

/// The people and bosses that a pack adds to the ones in the map files.
/// The original game places its own with `autoexec_npc.lua` (`addnewtasknpc`).
#[derive(Debug, Default)]
pub struct PlacedNpcs(Vec<PlacedNpc>);

impl PlacedNpcs {
    /// Without the file there are none. A row that cannot be read is left out with a message.
    pub fn load(root: &DataRoot) -> Self {
        let Ok(text) = root.read_text(PLACED_NPCS) else {
            return Self::default();
        };
        let table = TabFile::parse(&text);
        let mut placed = Vec::with_capacity(table.data_rows());
        for row in 2..=table.height() {
            match read_row(&table, row) {
                Some(npc) => placed.push(npc),
                None => eprintln!("  {PLACED_NPCS}: row {row} is wrong and is left out"),
            }
        }
        Self(placed)
    }

    /// Adds the people of each map, in the order of the file, unless the map file already has them.
    pub fn place(&self, maps: &mut [LoadedMap]) {
        for map in maps {
            for spec in self.0.iter().filter(|spec| spec.map == map.id) {
                let x = spec.cell_x * 32;
                let y = spec.cell_y * 32;
                let already = map.npcs.iter().any(|n| {
                    n.template == spec.template
                        && n.script.eq_ignore_ascii_case(&spec.script)
                        && (n.x - x).abs() <= 64
                        && (n.y - y).abs() <= 64
                });
                if already {
                    continue;
                }
                map.npcs.push(NpcSpawn {
                    template: spec.template,
                    x,
                    y,
                    special: false,
                    name: spec.name.clone(),
                    level: spec.level,
                    cur_frame: 0,
                    kind: spec.kind,
                    script: spec.script.clone(),
                });
            }
        }
    }

    /// The people of the pack `jx`, for tests that load single maps.
    #[cfg(test)]
    pub fn of_jx() -> Self {
        let pack = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/jx/server");
        Self::load(&DataRoot::open(pack).expect("packs/jx"))
    }
}

fn read_row(table: &TabFile, row: usize) -> Option<PlacedNpc> {
    let text = |column| table.get(row, column).map(str::trim);
    Some(PlacedNpc {
        map: text("Map")?.parse().ok()?,
        template: text("Template")?.parse().ok()?,
        level: text("Level")?.parse().ok()?,
        kind: text("Kind")?.parse().ok()?,
        cell_x: text("CellX")?.parse().ok()?,
        cell_y: text("CellY")?.parse().ok()?,
        name: text("Name")?.to_string(),
        script: text("Script")?.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(id: i32) -> LoadedMap {
        LoadedMap {
            id,
            folder: String::new(),
            indoor: false,
            cells: 0,
            npcs: Vec::new(),
            objs: Vec::new(),
            spawn_x: 0,
            spawn_y: 0,
            obstacles: Default::default(),
            real_regions: Default::default(),
            traps: Default::default(),
        }
    }

    #[test]
    fn places_the_people_of_the_original_game_once() {
        let placed = PlacedNpcs::of_jx();
        assert_eq!(placed.0.len(), 68);
        let mut maps = [map(53), map(332), map(2)];
        placed.place(&mut maps);
        placed.place(&mut maps);
        assert_eq!(maps.each_ref().map(|map| map.npcs.len()), [1, 10, 0]);
        let npc = &maps[0].npcs[0];
        assert_eq!((npc.name.as_str(), npc.template, npc.level, npc.kind), ("Long Ngũ", 663, 80, 3));
        assert_eq!((npc.x, npc.y), (1618 * 32, 3169 * 32));
        assert_eq!(npc.script, r"\script\task\newtask\education\路人_龙五.lua");
    }

    #[test]
    fn a_wrong_row_is_left_out() {
        let dir = std::env::temp_dir().join(format!("jx-placed-npcs-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("settings")).unwrap();
        std::fs::write(
            dir.join("settings/placed_npcs.txt"),
            "Map\tTemplate\tLevel\tKind\tCellX\tCellY\tName\tScript\n9\tx\t1\t3\t1\t1\tA\t\n9\t5\t1\t3\t1\t1\tB\t\n",
        )
        .unwrap();
        let placed = PlacedNpcs::load(&DataRoot::open(&dir).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(placed.0.iter().map(|npc| npc.name.as_str()).collect::<Vec<_>>(), ["B"]);
    }
}
