use jx_data::{DataRoot, IniFile};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldState {
    Loaded {
        regions: i32,
        indoor: bool,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    },
    MissingWor,
    BadWor,
    NoFolder,
}

#[derive(Debug, Clone)]
pub struct WorldSlot {
    pub index: i32,
    pub id: i32,
    pub folder: String,
    pub npc_auto_level: Option<(i16, i16)>,
    pub state: WorldState,
}

/// `KSubWorldSet::Load` then `KSubWorld::LoadMap`, stopping at the `.wor` rect.
///
/// The rect is a bounding box. Cells with no region file are empty ground, and
/// the original server skips them. This step does not open those files.
pub fn load_worlds(root: &DataRoot) -> Vec<WorldSlot> {
    let Ok(world_text) = root.read_text(r"\maps\WorldSet.ini") else {
        return Vec::new();
    };
    let worldset = IniFile::parse(&world_text);
    let count = worldset.get_int("Init", "Count", 0);
    let ids: Vec<i32> = (0..count).map(|index| worldset.get_int("World", &format!("World{index:02}"), 0)).collect();
    worlds_of(root, &ids)
}

/// The maps with these numbers, in this order.
pub fn worlds_of(root: &DataRoot, ids: &[i32]) -> Vec<WorldSlot> {
    let maplist = root
        .read_text(r"\settings\MapList.ini")
        .map(|text| IniFile::parse(&text))
        .unwrap_or_default();

    let mut slots = Vec::with_capacity(ids.len());
    for (index, &id) in (0..).zip(ids) {
        let folder = maplist
            .get("List", &id.to_string())
            .map(|f| f.to_string())
            .unwrap_or_default();
        let state = if folder.is_empty() {
            WorldState::NoFolder
        } else {
            wor_state(root, &folder)
        };
        // Mirrors `KSubWorld::LoadMap` (`re/dump/src/KSubWorld.c:1980-1996`).
        let npc_auto_level = if maplist.get_int("List", &format!("{id}_NpcAutoLevelFlag"), 0) != 0 {
            let min = maplist.get_int("List", &format!("{id}_NpcAutoLevelMin"), 1);
            let max = maplist.get_int("List", &format!("{id}_NpcAutoLevelMax"), 1);
            if min < 1 || max < 1 || max < min {
                Some((1, 1))
            } else {
                Some((min as i16, max as i16))
            }
        } else {
            None
        };
        slots.push(WorldSlot {
            index,
            id,
            folder,
            npc_auto_level,
            state,
        });
    }
    slots
}

fn wor_state(root: &DataRoot, folder: &str) -> WorldState {
    let path = format!(r"\maps\{folder}.wor");
    let text = match root.read_text(&path) {
        Ok(t) => t,
        Err(_) if root.hides(&path) => return WorldState::MissingWor,
        Err(_) => match crate::pak_overlay::PakOverlay::global().read_text(&path) {
            Some(t) => t,
            None => return WorldState::MissingWor,
        },
    };
    let wor = IniFile::parse(&text);
    let Some((left, top, right, bottom)) = wor.get_rect("MAIN", "rect") else {
        return WorldState::BadWor;
    };
    let width = right - left + 1;
    let height = bottom - top + 1;
    if width <= 0 || height <= 0 {
        return WorldState::BadWor;
    }
    WorldState::Loaded {
        regions: width * height,
        indoor: wor.get_int("MAIN", "IsInDoor", 0) != 0,
        left,
        top,
        right,
        bottom,
    }
}
