//! Dynamic Quest Guide & Task Journal (`F12`) backed by live map NPCs, doorway traps, and `AddNote`.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

use jx_data::DataRoot;

use crate::combat::NpcInstance;
use crate::listen::{Role, World};
use crate::map_names::MapNames;
use crate::module::{Call, ServerModule, WorldData};
use crate::player::CharacterStats;
use crate::region::{parse_newworld_target, LoadedMap};

#[derive(Clone, Debug)]
struct NpcLoc {
    world: i32,
    x: i32,
    y: i32,
    name: String,
}

#[derive(Clone, Debug)]
pub struct QuestEntry {
    /// `"active"` (đang làm), `"ready"` (có thể nhận), `"locked"` (chưa đủ cấp), `"done"` (hoàn thành)
    pub status: &'static str,
    pub title: String,
    pub location: String,
    pub desc: String,
}

/// A tab-separated `settings/task/tasklink_*.txt` table (row 1 is header, data starts at row 2).
#[derive(Clone, Debug, Default)]
struct DatauTab {
    head: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl DatauTab {
    fn parse(text: &str) -> Self {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let cells = |l: &str| l.split('\t').map(|c| c.trim().to_string()).collect::<Vec<_>>();
        Self {
            head: lines.next().map(cells).unwrap_or_default(),
            rows: lines.map(cells).collect(),
        }
    }

    fn cell(&self, row: i32, name: &str) -> Option<&str> {
        let col = self.head.iter().position(|h| h.eq_ignore_ascii_case(name))?;
        let idx = usize::try_from(row).ok()?.checked_sub(2)?;
        let val = self.rows.get(idx)?.get(col)?.trim();
        (!val.is_empty()).then_some(val)
    }

    fn number(&self, row: i32, name: &str) -> Option<i32> {
        self.cell(row, name)?.parse().ok()
    }
}

#[derive(Clone, Debug, Default)]
struct DatauTables {
    buygoods: DatauTab,
    findgoods: DatauTab,
    showgoods: DatauTab,
    findmaps: DatauTab,
    upground: DatauTab,
    worldmaps: DatauTab,
}

impl DatauTables {
    fn load(root: &DataRoot) -> Self {
        let load_one = |name: &str| {
            let path = format!(r"\settings\task\tasklink_{name}.txt");
            DatauTab::parse(&root.read_text(&path).unwrap_or_default())
        };
        Self {
            buygoods: load_one("buygoods"),
            findgoods: load_one("findgoods"),
            showgoods: load_one("showgoods"),
            findmaps: load_one("findmaps"),
            upground: load_one("upground"),
            worldmaps: load_one("worldmaps"),
        }
    }

    fn by_kind(&self, kind: i32) -> Option<&DatauTab> {
        match kind {
            1 => Some(&self.buygoods),
            2 => Some(&self.findgoods),
            3 => Some(&self.showgoods),
            4 => Some(&self.findmaps),
            5 => Some(&self.upground),
            6 => Some(&self.worldmaps),
            _ => None,
        }
    }
}

fn cheapest_datau_shop_price(
    catalog: &crate::item::ItemCatalog,
    genre: u8,
    detail: u16,
    particular: u16,
    level: Option<i32>,
    series: Option<u8>,
) -> i32 {
    let mut all: Vec<usize> = catalog.shops.values().flatten().copied().collect();
    all.sort_unstable();
    all.dedup();
    all.into_iter()
        .filter_map(|g| {
            let spec = catalog.good_spec(g).filter(|s| s.coin_price <= 0)?;
            if (spec.genre, spec.detail, spec.particular) != (genre, detail, particular) {
                return None;
            }
            let (item, price) = catalog.make_good_instance(g, 0)?;
            if level.is_some_and(|l| l != item.level) || series.is_some_and(|s| s != item.series) {
                return None;
            }
            (price > 0).then_some(price)
        })
        .min()
        .unwrap_or(0)
}

/// Format the machine-readable `datau_task` protocol line for all 6 Dã Tẩu tasklink types:
/// `datau_task <kind>|<row>|<daily_done>|<cur>|<need>|<target_map>|<genre>|<detail>|<particular>|<level>|<series>|<magic_id>|<magic_min>|<magic_max>|<price>|<ready>|<summary>\n`
fn format_datau_task_line(
    datau_tables: &DatauTables,
    world_names: Option<&HashMap<i32, String>>,
    stats: &CharacterStats,
    tables: &crate::player::PlayerTables,
    item_catalog: &crate::item::ItemCatalog,
) -> String {
    let sanitize = |s: &str| s.replace(['\r', '\n', '|'], " ");
    let task = |id: i32| stats.tasks.get(&id).copied().unwrap_or(0);
    let daily_done = crate::module::activity_guide::datau_daily_done(&stats.tasks);
    let course = task(1028);
    if course != 1 {
        return format!("datau_task 0|0|{daily_done}|0|0|0|-1|-1|-1|-1|-1|0|0|0|0|0|\n");
    }

    let kind = task(1021);
    let row = task(1030);
    let tab = datau_tables.by_kind(kind);

    let mut cur = 0i32;
    let mut need = 0i32;
    let mut target_map = 0i32;
    let mut genre = -1i32;
    let mut detail = -1i32;
    let mut particular = -1i32;
    let mut level = -1i32;
    let mut series = -1i32;
    let mut magic_id = 0i32;
    let mut magic_min = 0i32;
    let mut magic_max = 0i32;
    let mut price = 0i32;
    let mut ready = false;
    let summary: String;

    match kind {
        1 => {
            let shop = tab
                .and_then(|t| t.cell(row, "TaskInfo"))
                .unwrap_or("Tiệm thành thị");
            let item = tab
                .and_then(|t| t.cell(row, "TaskInfo1"))
                .unwrap_or("vật phẩm yêu cầu");
            target_map = QuestGuideIndex::infer_buygoods_city_world(shop).unwrap_or(53);
            if let Some(t) = tab {
                genre = t.number(row, "Genre").unwrap_or(-1);
                detail = t.number(row, "Detail").unwrap_or(-1);
                particular = t.number(row, "Particular").unwrap_or(-1);
                level = t.number(row, "Level").unwrap_or(-1);
                series = t.number(row, "GoodsFive").unwrap_or(-1);
                if genre >= 0 && detail >= 0 && particular >= 0 {
                    price = cheapest_datau_shop_price(
                        item_catalog,
                        genre as u8,
                        detail as u16,
                        particular as u16,
                        (level >= 0).then_some(level),
                        (series >= 0).then_some(series as u8),
                    );
                }
                ready = QuestGuideIndex::bag_matches_datau_item(stats, 1, t, row);
            }
            need = 1;
            cur = i32::from(ready);
            summary = format!("Mua {item} tại {shop}");
        }
        2 => {
            let item = tab
                .and_then(|t| t.cell(row, "TaskInfo"))
                .unwrap_or("vật phẩm yêu cầu");
            if let Some(t) = tab {
                genre = t.number(row, "Genre").unwrap_or(-1);
                detail = t.number(row, "Detail").unwrap_or(-1);
                particular = t.number(row, "Particular").unwrap_or(-1);
                level = t.number(row, "Level").unwrap_or(-1);
                series = t.number(row, "GoodsFive").unwrap_or(-1);
                if let Some(mid) = t.number(row, "MagicEnName") {
                    magic_id = mid;
                    magic_min = t.number(row, "MinValue").unwrap_or(0);
                    magic_max = t.number(row, "MaxValue").unwrap_or(0);
                } else if genre >= 0 && detail >= 0 && particular >= 0 {
                    price = cheapest_datau_shop_price(
                        item_catalog,
                        genre as u8,
                        detail as u16,
                        particular as u16,
                        (level >= 0).then_some(level),
                        (series >= 0).then_some(series as u8),
                    );
                }
                ready = QuestGuideIndex::bag_matches_datau_item(stats, 2, t, row);
            }
            need = 1;
            cur = i32::from(ready);
            summary = format!("Tìm vật phẩm: {item}");
        }
        3 => {
            let magic = tab
                .and_then(|t| t.cell(row, "MagicCnName"))
                .unwrap_or("thuộc tính yêu cầu");
            if let Some(t) = tab {
                magic_id = t.number(row, "MagicEnName").unwrap_or(0);
                magic_min = t.number(row, "MinValue").unwrap_or(0);
                magic_max = t.number(row, "MaxValue").unwrap_or(0);
                ready = QuestGuideIndex::bag_matches_datau_item(stats, 3, t, row);
            }
            need = 1;
            cur = i32::from(ready);
            summary = format!("Cho xem: {magic} ({magic_min}-{magic_max})");
        }
        4 => {
            target_map = {
                let v = task(1031);
                if v > 0 {
                    v
                } else {
                    tab.and_then(|t| t.number(row, "MapID")).unwrap_or(0)
                }
            };
            let packed_map = task(1032) as u32;
            let map_type = {
                let v = (packed_map & 0xFF) as i32;
                if v > 0 {
                    v
                } else {
                    tab.and_then(|t| t.number(row, "MapType")).unwrap_or(1)
                }
            };
            need = {
                let v = ((packed_map >> 8) & 0xFF) as i32;
                if v > 0 {
                    v
                } else {
                    tab.and_then(|t| t.number(row, "Num")).unwrap_or(0)
                }
            };
            cur = task(1025).max(0);
            ready = need > 0 && cur >= need;
            let kind_lbl = if map_type == 2 {
                "Mật Chí"
            } else {
                "Địa Đồ Chí"
            };
            let map_name = tab
                .and_then(|t| t.cell(row, "TaskInfo1"))
                .map(str::to_string)
                .or_else(|| world_names.and_then(|m| m.get(&target_map)).cloned())
                .unwrap_or_else(|| format!("Bản đồ {target_map}"));
            summary = format!("{kind_lbl} {map_name} ({cur}/{need})");
        }
        5 => {
            let num_type = tab
                .and_then(|t| t.number(row, "NumericType"))
                .unwrap_or(0);
            need = tab
                .and_then(|t| t.number(row, "NumericValue"))
                .unwrap_or(0);
            magic_id = num_type;
            summary = match num_type {
                2 => {
                    let old_lv = task(1033);
                    let old_exp = (task(2574) as i64) * 100_000 + (task(1034) as i64);
                    let of_levels: i64 = (old_lv..stats.level)
                        .map(|l| i64::from(tables.next_exp(l)))
                        .sum();
                    let gained = if old_lv > 0 {
                        (of_levels - old_exp + i64::from(stats.exp)).max(0)
                    } else {
                        0
                    };
                    cur = gained.min(i32::MAX as i64) as i32;
                    ready = old_lv > 0 && need > 0 && gained >= i64::from(need);
                    format!("Tăng {need} Kinh nghiệm ({cur}/{need})")
                }
                3 => {
                    cur = (stats.repute() - task(1026)).max(0);
                    ready = need > 0 && cur >= need;
                    format!("Tăng Danh vọng ({cur}/{need})")
                }
                4 => {
                    cur = (task(151) - task(1026)).max(0);
                    ready = need > 0 && cur >= need;
                    format!("Tăng Phúc duyên ({cur}/{need})")
                }
                5 => {
                    cur = (stats.pk_value - task(1026)).max(0);
                    ready = need > 0 && cur >= need;
                    format!("Tăng điểm PK ({cur}/{need})")
                }
                6 => {
                    cur = (task(747) - task(1026)).max(0);
                    ready = need > 0 && cur >= need;
                    format!("Tăng Tống Kim ({cur}/{need})")
                }
                _ => "Nâng cấp chỉ số".to_string(),
            };
        }
        6 => {
            need = tab.and_then(|t| t.number(row, "Num")).unwrap_or(0);
            cur = task(1027).max(0);
            ready = need > 0 && cur >= need;
            summary = format!("Mảnh SHXT ({cur}/{need})");
        }
        _ => {
            summary = "Nhiệm vụ Dã Tẩu".to_string();
        }
    }

    let ready_flag = i32::from(ready);
    let summary = sanitize(&summary);
    format!(
        "datau_task {kind}|{row}|{daily_done}|{cur}|{need}|{target_map}|{genre}|{detail}|{particular}|{level}|{series}|{magic_id}|{magic_min}|{magic_max}|{price}|{ready_flag}|{summary}\n"
    )
}

/// Keep the original four fields intact; the optional fifth field describes the
/// displayed point, which may be on the outdoor side of an indoor doorway.
fn quest_protocol_entry(q: &QuestEntry, normalized_names: &[(i32, String)]) -> String {
    let sanitize = |s: &str| s.replace(['\r', '\n', '|'], " ");
    let waypoints = jx_legacy_loader::quest_coord::mapped_coordinates_normalized(&q.location, normalized_names)
        .into_iter()
        .filter_map(|(p, world)| world.map(|w| format!("{w}:{},{}", p.x, p.y)))
        .collect::<Vec<_>>()
        .join(";");
    format!(
        "quest {}|{}|{}|{}|{}\n",
        q.status,
        sanitize(&q.title),
        sanitize(&q.location),
        sanitize(&q.desc),
        waypoints
    )
}

/// The quest window of the player.
#[derive(Default)]
pub(crate) struct QuestGuideModule {
    index: OnceLock<QuestGuideIndex>,
}

#[cfg(test)]
pub(crate) fn quest_guide(modules: &crate::module::Modules) -> Option<&QuestGuideIndex> {
    modules.get::<QuestGuideModule>()?.index.get()
}

impl ServerModule for QuestGuideModule {
    fn id(&self) -> &'static str {
        "quest-guide"
    }

    fn commands(&self) -> &'static [&'static str] {
        &["quests", "quest_tp"]
    }

    fn command(&self, world: &World, call: &Call) -> String {
        if call.name == "quest_tp" {
            let raw_arg = call.args.join(" ");
            let raw_arg = raw_arg.trim();
            let (quest_title, choice_idx) = match raw_arg.rsplit_once('|') {
                Some((t, idx_s)) if !t.trim().is_empty() => match idx_s.trim().parse::<usize>() {
                    Ok(idx) => (t.trim(), idx),
                    Err(_) => (raw_arg, 0),
                },
                _ => (raw_arg, 0),
            };
            if quest_title.is_empty() {
                return "fail quest_tp <title>\n".to_string();
            }
            let Some(index) = self.index.get() else {
                return "msg Nhiệm vụ này chưa có điểm dịch chuyển hợp lệ.\nfail no_target\n"
                    .to_string();
            };
            return crate::listen::commands::run_quest_tp(
                world,
                call.account,
                |cur_world, stats| {
                    index
                        .resolve_teleport_target_choice(cur_world, stats, quest_title, choice_idx)
                        .map(|(dw, dx, dy)| (dw, dx, dy, index.world_label(dw)))
                },
                is_shenxingfu_forbidden_world,
            );
        }
        let mut accounts = world.accounts.lock().expect("accounts");
        let Some(role) = accounts.get_mut(call.account).and_then(|a| a.role.as_mut()) else {
            return "fail enter first\n".to_string();
        };
        let qlines = self.status_lines(role);
        role.last_quest_hash = crate::listen::fnv1a_64(&qlines);
        format!("{qlines}ok quests\n")
    }

    fn needs_all_maps(&self) -> bool {
        true
    }

    fn load(&self, data: &WorldData) {
        self.index.get_or_init(|| {
            QuestGuideIndex::build(data.root, data.maps, data.npcs, data.trap_scripts, data.map_names.clone())
        });
    }

    fn status_lines(&self, role: &Role) -> String {
        self.index.get().map_or_else(String::new, |index| index.protocol_lines(role.world, &role.stats))
    }

    fn datau_task_line(
        &self,
        root: Option<&std::sync::Mutex<DataRoot>>,
        stats: &CharacterStats,
        tables: &crate::player::PlayerTables,
        item_catalog: &crate::item::ItemCatalog,
    ) -> String {
        if let Some(idx) = self.index.get() {
            return format_datau_task_line(
                &idx.datau_tables,
                Some(&idx.world_names),
                stats,
                tables,
                item_catalog,
            );
        }
        if let Some(root) = root {
            let dt = {
                let guard = root.lock().expect("root");
                DatauTables::load(&guard)
            };
            return format_datau_task_line(&dt, None, stats, tables, item_catalog);
        }
        let daily_done = crate::module::activity_guide::datau_daily_done(&stats.tasks);
        format!("datau_task 0|0|{daily_done}|0|0|0|-1|-1|-1|-1|-1|0|0|0|0|0|\n")
    }
}

pub struct QuestGuideIndex {
    /// Lowercase normalized script path -> first matching dialog NPC location
    by_script: HashMap<String, NpcLoc>,
    /// Lowercase normalized script path -> all live spawn locations (both dialog NPCs and combat quest monsters)
    all_by_script: HashMap<String, Vec<NpcLoc>>,
    /// `(world, lowercase script suffix)` -> NPC location (for village-specific NPCs like Võ Sư / Sứ giả)
    by_world_suffix: Vec<(i32, String, NpcLoc)>,
    /// World IDs marked `IsInDoor=1` in `.wor`
    indoor_worlds: HashSet<i32>,
    /// `(src_world, dst_world)` -> doorway `(x, y)` in `src_world` (only when `src_world != dst_world` and `dst_world` is indoor)
    door_edges: HashMap<(i32, i32), (i32, i32)>,
    /// `dst_world` -> deterministic list of `(src_world, door_x, door_y, src_is_outdoor, walkable_count)`
    incoming_doors: HashMap<i32, Vec<(i32, i32, i32, bool, usize)>>,
    /// `world_id` -> display name
    world_names: HashMap<i32, String>,
    /// `world_id` -> default spawn point `(mps_x, mps_y)`
    world_spawns: HashMap<i32, (i32, i32)>,
    /// `(world_id, shop_kind)` -> live shopkeeper NPC (`grocery`, `smith`, `horse`, `pharmacy`)
    shop_npcs: HashMap<(i32, &'static str), NpcLoc>,
    /// `world_id` -> densest combat monster hunting spot `(mps_x, mps_y)`
    world_monster_spots: HashMap<i32, (i32, i32)>,
    /// Dã Tẩu (`tasklink_*.txt`) tables
    datau_tables: DatauTables,
    /// Pre-normalized `(world_id, name)` pairs for fast waypoint extraction in `protocol_lines`.
    normalized_world_names: Vec<(i32, String)>,
}

/// Convert raw MPS world coordinates `(x, y)` into authentic VLTK 1 display coordinates `(x / 256, y / 512)`.
#[inline]
pub fn vl1_coord(x: i32, y: i32) -> (i32, i32) {
    (x / 256, y / 512)
}

thread_local! {
    static EXACT_TP_COORDS: std::cell::RefCell<Option<HashMap<(i32, i32, i32), (i32, i32)>>> =
        const { std::cell::RefCell::new(None) };
}

struct ExactCoordRecorderGuard {
    prev: Option<HashMap<(i32, i32, i32), (i32, i32)>>,
}

impl ExactCoordRecorderGuard {
    fn new() -> Self {
        let prev = EXACT_TP_COORDS.with(|cell| cell.borrow_mut().replace(HashMap::new()));
        Self { prev }
    }

    fn take(&mut self) -> HashMap<(i32, i32, i32), (i32, i32)> {
        EXACT_TP_COORDS.with(|cell| cell.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default())
    }
}

impl Drop for ExactCoordRecorderGuard {
    fn drop(&mut self) {
        let prev = self.prev.take();
        EXACT_TP_COORDS.with(|cell| *cell.borrow_mut() = prev);
    }
}

#[inline]
fn record_vl1_coord(world: i32, x: i32, y: i32) -> (i32, i32) {
    let (hx, hy) = vl1_coord(x, y);
    EXACT_TP_COORDS.with(|cell| {
        if let Some(map) = cell.borrow_mut().as_mut() {
            map.entry((world, hx, hy)).or_insert((x, y));
        }
    });
    (hx, hy)
}

fn is_completion_note(note: &str) -> bool {
    let low = note.to_lowercase();
    low.contains("được phong")
        || low.contains("hoàn thành nhiệm vụ")
        || low.contains("đã hoàn thành")
        || low.contains("xuất sư")
}

const MAX_ACTIVE_NOTES: usize = 10;

fn active_notes<'a>(entries: &[QuestEntry], notes: &'a [String]) -> Vec<&'a str> {
    if !entries.iter().any(|e| e.status == "active") {
        return Vec::new();
    }
    let start = notes
        .iter()
        .rposition(|n| is_completion_note(n))
        .map_or(0, |idx| idx + 1);
    notes[start..]
        .iter()
        .rev()
        .take(MAX_ACTIVE_NOTES)
        .map(String::as_str)
        .collect()
}

fn norm_script(s: &str) -> String {
    jx_data::ten_file::to_new(s.trim()).replace('/', "\\").to_ascii_lowercase()
}

struct SectQuestTier {
    level: i32,
    script: &'static str,
    npc_vn: &'static str,
    hint: &'static str,
}

struct SectQuestLine {
    id: &'static str,
    name_vn: &'static str,
    task_id: i32,
    hq_world: i32,
    tiers: &'static [SectQuestTier],
}

const SECT_LINES: &[SectQuestLine] = &[
    SectQuestLine {
        id: "shaolin",
        name_vn: "Thiếu Lâm",
        task_id: 7,
        hq_world: 103,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\trung_nguyen_bac_khu\thieu_lam_phai\phuong_truong_thien_that\npc\lo_nhan_phuong_truong_huyen_nhan.lua", npc_vn: "Phương Trượng Huyền Nhân", hint: "Gặp Phương Trượng Huyền Nhân nhận nhiệm vụ môn phái cấp 10." },
            SectQuestTier { level: 20, script: r"\script\trung_nguyen_bac_khu\thieu_lam_phai\dat_ma_duong\npc\lo_nhan_huyen_bi.lua", npc_vn: "Huyền Bi Đại Sư", hint: "Gặp Huyền Bi Đại Sư tại Đạt Ma Đường nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\trung_nguyen_bac_khu\thieu_lam_phai\thieu_lam_phai\npc\lo_nhan_huyen_giac.lua", npc_vn: "Huyền Giác Đại Sư", hint: "Gặp Huyền Giác Đại Sư tại Thiếu Lâm nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\trung_nguyen_bac_khu\thieu_lam_phai\phuong_truong_thien_that\npc\lo_nhan_phuong_truong_huyen_nhan.lua", npc_vn: "Phương Trượng Huyền Nhân", hint: "Gặp Phương Trượng Huyền Nhân nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\trung_nguyen_bac_khu\thieu_lam_phai\tang_kinh_cac\npc\lo_nhan_huyen_tu.lua", npc_vn: "Huyền Từ Đại Sư", hint: "Gặp Huyền Từ tại Tàng Kinh Các nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\trung_nguyen_bac_khu\thieu_lam_phai\la_han_duong\npc\lo_nhan_huyen_nan.lua", npc_vn: "Huyền Nan Đại Sư", hint: "Gặp Huyền Nan tại La Hán Đường nhận nhiệm vụ Xuất sư cấp 60." },
        ],
    },
    SectQuestLine {
        id: "tianwang",
        name_vn: "Thiên Vương Bang",
        task_id: 3,
        hq_world: 59,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\luong_ho_khu\thien_vuong_bang\tien_dien\npc\twnpc02\twnpc02.lua", npc_vn: "Vương Tá", hint: "Gặp Vương Tá tại Tiền Điện nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc03\twnpc03.lua", npc_vn: "Hữu Sứ Dương Hồ", hint: "Gặp Hữu Sứ Dương Hồ tại Thiên Vương Đảo nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc04\twnpc04.lua", npc_vn: "Cổ Bách", hint: "Gặp Cổ Bách tại Thiên Vương Đảo nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_dai_dien\npc\twnpc05\twnpc05.lua", npc_vn: "Lộ Vân Viễn (Thiên Vương Đại Điện)", hint: "Vào Thiên Vương Đại Điện gặp Lộ Vân Viễn nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc09\twnpc09.lua", npc_vn: "Địa Hộ Pháp Hạ Thành", hint: "Gặp Địa Hộ Pháp Hạ Thành tại Thiên Vương Đảo nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\luong_ho_khu\thien_vuong_bang\tam_cung\npc\twnpc10\twnpc10.lua", npc_vn: "Bang Chủ Dương Anh", hint: "Vào Tẩm Cung gặp Bang Chủ Dương Anh nhận nhiệm vụ Xuất sư từ cấp 50." },
        ],
    },
    SectQuestLine {
        id: "tangmen",
        name_vn: "Đường Môn",
        task_id: 2,
        hq_world: 25,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\tay_nam_bac_khu\duong_mon\vo_cong_phong\npc\tmnpc05\tmnpc05.lua", npc_vn: "Đường Dã (Võ Công Phòng)", hint: "Vào Võ Công Phòng gặp Đường Dã nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\tay_nam_bac_khu\duong_mon\nghi_su_dai_sanh\npc\tmnpc06\tmnpc06.lua", npc_vn: "Đường Nhất Trần (Nghị Sự Sảnh)", hint: "Vào Nghị Sự Sảnh gặp Đường Nhất Trần nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\tay_nam_bac_khu\duong_mon\te_to_duong\npc\tmnpc08\tmnpc08.lua", npc_vn: "Đường Bất Nhiễm (Tế Tổ Sảnh)", hint: "Vào Tế Tổ Sảnh gặp Đường Bất Nhiễm nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\tay_nam_bac_khu\duong_mon\y_duoc_phong\npc\tmnpc10\tmnpc10.lua", npc_vn: "Đường Dã (Y Dược Phòng)", hint: "Vào Y Dược Phòng gặp Đường Dã nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\tay_nam_bac_khu\duong_mon\am_khi_phong\npc\tmnpc12\tmnpc12.lua", npc_vn: "Ám Khí Phòng", hint: "Vào Ám Khí Phòng nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\tay_nam_bac_khu\duong_mon\hoi_khach_dai_sanh\npc\tmnpc07\tmnpc07.lua", npc_vn: "Môn Chủ Đường Cừu", hint: "Vào Hội Khách Đại Sảnh gặp Môn Chủ Đường Cừu nhận nhiệm vụ Xuất sư cấp 60." },
        ],
    },
    SectQuestLine {
        id: "wudu",
        name_vn: "Ngũ Độc Giáo",
        task_id: 10,
        hq_world: 183,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\giang_nam_khu\ngu_doc_giao\mac_thu_trai\npc\lo_nhan_tang_chau.lua", npc_vn: "Tang Châu (Mặc Thù Trại)", hint: "Vào Mặc Thù Trại gặp Tang Châu nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\giang_nam_khu\ngu_doc_giao\ngan_thiem_trai\npc\lo_nhan_bach_oanh_oanh.lua", npc_vn: "Bạch Doanh Doanh (Ngân Thiềm Trại)", hint: "Vào Ngân Thiềm Trại gặp Bạch Doanh Doanh nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\giang_nam_khu\ngu_doc_giao\xich_yet_trai\npc\lo_nhan_do_di.lua", npc_vn: "Đồ Dị (Xích Yết Trại)", hint: "Vào Xích Yết Trại gặp Đồ Dị nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\giang_nam_khu\ngu_doc_giao\kim_xa_trai\npc\lo_nhan_van_bat_ta.lua", npc_vn: "Vân Bất Tà (Kim Xà Trại)", hint: "Vào Kim Xà Trại gặp Vân Bất Tà nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\giang_nam_khu\ngu_doc_giao\thanh_ngo_trai\npc\lo_nhan_thang_bat.lua", npc_vn: "Thang Bật (Thanh Ngô Trại)", hint: "Vào Thanh Ngô Trại gặp Thang Bật nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\giang_nam_khu\ngu_doc_giao\tong_trai\npc\lo_nhan_giao_chu_hac_dien_lang_quan.lua", npc_vn: "Giáo Chủ Hắc Diện Lang Quân", hint: "Vào cửa phải Tổng Trại gặp Giáo Chủ nhận nhiệm vụ Xuất sư cấp 60." },
        ],
    },
    SectQuestLine {
        id: "emei",
        name_vn: "Nga Mi",
        task_id: 1,
        hq_world: 13,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\tay_nam_bac_khu\nga_my_phai\tien_dien\npc\emnpc07\emnpc07.lua", npc_vn: "Diệu Như (Tiền Điện)", hint: "Vào Tiền Điện gặp Diệu Như nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\tay_nam_bac_khu\nga_my_phai\giang_kinh_duong\npc\emnpc08\emnpc08.lua", npc_vn: "Giảng Kinh Đường", hint: "Vào Giảng Kinh Đường nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\tay_nam_bac_khu\nga_my_phai\nga_my_phai\npc\emnpc09\emnpc09.lua", npc_vn: "Tô Tịnh (Nga Mi Sơn)", hint: "Gặp Tô Tịnh tại Nga Mi Sơn nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\tay_nam_bac_khu\nga_my_phai\ta_thien_dien\npc\emnpc10\emnpc10.lua", npc_vn: "Tả Thiên Điện", hint: "Vào Tả Thiên Điện nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\tay_nam_bac_khu\nga_my_phai\chinh_dien\npc\emnpc01\emnpc01.lua", npc_vn: "Chưởng Môn Thanh Hiểu Sư Thái", hint: "Vào Chính Điện gặp Thanh Hiểu Sư Thái nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\tay_nam_bac_khu\nga_my_phai\chinh_dien\npc\emnpc01\emnpc01.lua", npc_vn: "Chưởng Môn Thanh Hiểu Sư Thái", hint: "Vào Chính Điện gặp Thanh Hiểu Sư Thái nhận nhiệm vụ Xuất sư cấp 60." },
        ],
    },
    SectQuestLine {
        id: "cuiyan",
        name_vn: "Thúy Yên Môn",
        task_id: 6,
        hq_world: 154,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\tay_nam_nam_khu\thuy_yen_mon\chu_phong\npc\lo_nhan_doan_ham_yen.lua", npc_vn: "Môn Chủ Doãn Hàm Yên", hint: "Vào Chủ Phòng gặp Doãn Hàm Yên nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\tay_nam_nam_khu\thuy_yen_mon\thu_ngoc_sanh\npc\lo_nhan_yen_hieu_thien.lua", npc_vn: "Yên Hiểu Thiến (Thủ Ngọc Sảnh)", hint: "Vào Thủ Ngọc Sảnh gặp Yên Hiểu Thiến nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\tay_nam_nam_khu\thuy_yen_mon\bach_hoa_dinh\npc\lo_nhan_ha_mo_tuyet.lua", npc_vn: "Hà Mộ Tuyết (Bách Hoa Sảnh)", hint: "Vào Bách Hoa Sảnh gặp Hà Mộ Tuyết nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\tay_nam_nam_khu\thuy_yen_mon\thu_ngoc_sanh\npc\lo_nhan_yen_hieu_thien.lua", npc_vn: "Yên Hiểu Thiến (Thủ Ngọc Sảnh)", hint: "Vào Thủ Ngọc Sảnh gặp Yên Hiểu Thiến nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\tay_nam_nam_khu\thuy_yen_mon\chu_phong\npc\lo_nhan_doan_ham_yen.lua", npc_vn: "Môn Chủ Doãn Hàm Yên", hint: "Vào Chủ Phòng gặp Doãn Hàm Yên nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\tay_nam_nam_khu\thuy_yen_mon\thuy_yen_mon\npc\lo_nhan_xuan_huong_ba_ba.lua", npc_vn: "Xuân Hương Bà Bà", hint: "Gặp Xuân Hương Bà Bà tại Thúy Yên Môn nhận nhiệm vụ Xuất sư." },
        ],
    },
    SectQuestLine {
        id: "gaibang",
        name_vn: "Cái Bang",
        task_id: 8,
        hq_world: 115,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_ha_nhan_nga.lua", npc_vn: "Bang Chủ Hà Nhân Ngã", hint: "Gặp Bang Chủ Hà Nhân Ngã nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_manh_thuong_lang.lua", npc_vn: "Mạnh Thương Lãng", hint: "Gặp Mạnh Thương Lãng nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_la_khuong_sinh.lua", npc_vn: "La Khuông Sinh", hint: "Gặp La Khuông Sinh nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_nguy_lieu_ong.lua", npc_vn: "Ngụy Liễu Ông", hint: "Gặp Ngụy Liễu Ông nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_ha_nhan_nga.lua", npc_vn: "Bang Chủ Hà Nhân Ngã", hint: "Gặp Bang Chủ Hà Nhân Ngã nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_xa_tam_truong.lua", npc_vn: "Xa Tam Trượng", hint: "Gặp Xa Tam Trượng nhận nhiệm vụ Xuất sư cấp 60." },
        ],
    },
    SectQuestLine {
        id: "tianren",
        name_vn: "Thiên Nhẫn Giáo",
        task_id: 4,
        hq_world: 49,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc02\trnpc02.lua", npc_vn: "Hỏa Đường Đường Chủ Ngột Ngạo", hint: "Vào Thất Sát Điện (tầng 3) nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_ngoai\npc\trnpc03\trnpc03.lua", npc_vn: "Nhật Nguyệt Đàn Chủ Ô Hợp Tát", hint: "Gặp Ô Hợp Tát ngoài Thiên Nhẫn Giáo nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc05\trnpc05.lua", npc_vn: "Phong Đường Đường Chủ Hoàn Nhan Tuyết Y", hint: "Vào tầng 3 Thiên Nhẫn Giáo gặp Hoàn Nhan Tuyết Y nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc07\trnpc07.lua", npc_vn: "Hữu Hộ Pháp Gia Luật Tị Ly", hint: "Vào tầng 3 Thiên Nhẫn Giáo gặp Gia Luật Tị Ly nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc08\trnpc08.lua", npc_vn: "Tả Hộ Pháp Đoan Mộc Duệ", hint: "Vào tầng 3 Thiên Nhẫn Giáo gặp Đoan Mộc Duệ nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc09\trnpc09.lua", npc_vn: "Giáo Chủ Hoàn Nhan Hồng Liệt", hint: "Vào tầng 3 gặp Giáo Chủ Hoàn Nhan Hồng Liệt nhận nhiệm vụ Xuất sư từ cấp 50." },
        ],
    },
    SectQuestLine {
        id: "wudang",
        name_vn: "Võ Đang",
        task_id: 5,
        hq_world: 81,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\trung_nguyen_nam_khu\vo_dang_phai\tu_tieu_dai_dien\npc\wdnpc02\wdnpc02.lua", npc_vn: "Chưởng Môn Đạo Nhất Chân Nhân", hint: "Vào Tử Tiêu Đại Điện gặp Đạo Nhất Chân Nhân nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\trung_nguyen_nam_khu\vo_dang_phai\phu_mau_dien\npc\wdnpc04\wdnpc04.lua", npc_vn: "Diêu Thạch Môn (Phụ Mẫu Điện)", hint: "Vào Phụ Mẫu Điện gặp Diêu Thạch Môn nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\trung_nguyen_nam_khu\vo_dang_phai\thap_phuong_dien\npc\wdnpc05\wdnpc05.lua", npc_vn: "Từ Đại Nhạc (Thập Phương Điện)", hint: "Vào Thập Phương Điện gặp Từ Đại Nhạc nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\trung_nguyen_nam_khu\vo_dang_phai\vo_dang_phai\npc\wdnpc06\wdnpc06.lua", npc_vn: "Chu Vân Tuyền", hint: "Gặp Chu Vân Tuyền ở phía đông hồ Thanh Thủy nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\trung_nguyen_nam_khu\vo_dang_phai\long_ho_dien\npc\wdnpc08\wdnpc08.lua", npc_vn: "Đơn Tư Nam (Long Hổ Điện)", hint: "Vào Long Hổ Điện gặp Đơn Tư Nam nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\trung_nguyen_nam_khu\vo_dang_phai\tu_tieu_dai_dien\npc\wdnpc02\wdnpc02.lua", npc_vn: "Chưởng Môn Đạo Nhất Chân Nhân", hint: "Vào Tử Tiêu Đại Điện gặp Đạo Nhất Chân Nhân nhận nhiệm vụ Xuất sư." },
        ],
    },
    SectQuestLine {
        id: "kunlun",
        name_vn: "Côn Lôn",
        task_id: 9,
        hq_world: 131,
        tiers: &[
            SectQuestTier { level: 10, script: r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_tieu_han.lua", npc_vn: "Tiểu Hàn", hint: "Gặp Tiểu Hàn tại Côn Lôn Sơn nhận nhiệm vụ cấp 10." },
            SectQuestTier { level: 20, script: r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_than_tuc_lao_nhan.lua", npc_vn: "Thán Tức Lão Nhân", hint: "Gặp Thán Tức Lão Nhân tại Côn Lôn Sơn nhận nhiệm vụ cấp 20." },
            SectQuestTier { level: 30, script: r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_chu_khuyet.lua", npc_vn: "Chu Khuyết", hint: "Gặp Chu Khuyết tại Côn Lôn Sơn nhận nhiệm vụ cấp 30." },
            SectQuestTier { level: 40, script: r"\script\tay_bac_bac_khu\con_lon_phai\tu_vi_dien\npc\lo_nhan_thanh_lien_tu.lua", npc_vn: "Thanh Liên Tử (Tử Vi Điện)", hint: "Vào Tử Vi Điện gặp Thanh Liên Tử nhận nhiệm vụ cấp 40." },
            SectQuestTier { level: 50, script: r"\script\tay_bac_bac_khu\con_lon_phai\thien_vi_dien\npc\lo_nhan_ngoc_hanh_tu.lua", npc_vn: "Ngọc Hành Tử (Thiên Vi Điện)", hint: "Vào Thiên Vi Điện gặp Ngọc Hành Tử nhận nhiệm vụ cấp 50." },
            SectQuestTier { level: 60, script: r"\script\tay_bac_bac_khu\con_lon_phai\chinh_dien\npc\lo_nhan_tuyen_co_tu.lua", npc_vn: "Chưởng Môn Tuyền Cơ Tử", hint: "Vào Chính Điện gặp Tuyền Cơ Tử nhận nhiệm vụ Xuất sư từ cấp 50." },
        ],
    },
];

fn is_cell_walkable(map: &LoadedMap, gx: i32, gy: i32) -> bool {
    let rx = gx.div_euclid(16);
    let ry = gy.div_euclid(32);
    let cx = gx.rem_euclid(16) as usize;
    let cy = gy.rem_euclid(32) as usize;
    map.obstacles
        .get(&(rx, ry))
        .is_some_and(|g| !jx_data::is_blocked(g, cx * 32 + cy))
}

fn pick_doorway_point(map: &LoadedMap, cells: &[(i32, i32)]) -> ((i32, i32), usize) {
    let mut walkable: Vec<(i32, i32)> = cells
        .iter()
        .copied()
        .filter(|&(gx, gy)| is_cell_walkable(map, gx, gy))
        .collect();
    walkable.sort_unstable();
    walkable.dedup();
    let walkable_count = walkable.len();

    let pool = if !walkable.is_empty() {
        walkable
    } else {
        let mut all = cells.to_vec();
        all.sort_unstable();
        all.dedup();
        all
    };
    if pool.is_empty() {
        return ((map.spawn_x, map.spawn_y), 0);
    }

    // Group contiguous doorway cells (Chebyshev distance <= 2) so two separate
    // doors of a building are never averaged across an impassable wall.
    let mut visited = vec![false; pool.len()];
    let mut clusters: Vec<Vec<(i32, i32)>> = Vec::new();
    for start in 0..pool.len() {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        let mut cluster = vec![pool[start]];
        let mut queue = VecDeque::from([start]);
        while let Some(idx) = queue.pop_front() {
            let a = pool[idx];
            for next in 0..pool.len() {
                if visited[next] {
                    continue;
                }
                let b = pool[next];
                if (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= 2 {
                    visited[next] = true;
                    queue.push_back(next);
                    cluster.push(b);
                }
            }
        }
        clusters.push(cluster);
    }

    let best_cluster = clusters
        .iter()
        .min_by_key(|c| {
            let min_pt = c.iter().copied().min().unwrap_or((i32::MAX, i32::MAX));
            (Reverse(c.len()), min_pt)
        })
        .expect("non-empty pool yields at least one cluster");

    let n = best_cluster.len() as i64;
    let sum_x: i64 = best_cluster.iter().map(|c| c.0 as i64).sum();
    let sum_y: i64 = best_cluster.iter().map(|c| c.1 as i64).sum();
    let (best_gx, best_gy) = best_cluster
        .iter()
        .copied()
        .min_by_key(|&(gx, gy)| {
            let dx = gx as i64 * n - sum_x;
            let dy = gy as i64 * n - sum_y;
            (dx * dx + dy * dy, gx, gy)
        })
        .expect("non-empty cluster");

    ((best_gx * 32 + 16, best_gy * 32 + 16), walkable_count)
}

fn quest_item_total(stats: &CharacterStats, id: &str) -> i32 {
    let bag = id
        .parse::<u16>()
        .map(|d| stats.quest_item_count(d))
        .unwrap_or(0);
    let legacy = stats.event_items.get(id).copied().unwrap_or(0).max(0);
    bag + legacy
}

impl QuestGuideIndex {
    pub fn build(
        root: &DataRoot,
        maps: &[LoadedMap],
        npcs: &[NpcInstance],
        trap_scripts: &HashMap<u32, String>,
        map_names: MapNames,
    ) -> Self {
        let mut world_names: HashMap<i32, String> = map_names.pairs().into_iter().collect();
        // Tên dự phòng từ MapList SHXT khi pack không cung cấp tên bản đồ.
        for (id, name) in [
            (2, "Hoa Sơn"), (3, "Kiếm Các Tây Bắc"), (6, "Tỏa Vân động"),
            (7, "Tần Lăng"), (8, "Lăng Tần Thủy Hoàng"), (38, "Thiết tháp tầng 1"),
            (39, "Thiết tháp tầng 2"), (40, "Thiết tháp tầng 3"), (43, "Kiếm Các Trung Nguyên"),
            (65, "Thiên Vương đảo sơn động"), (66, "Đáy Động Đình hồ tầng 1"),
            (67, "Đáy Động Đình hồ tầng 2"), (68, "Thanh Loa đảo"),
            (69, "Thanh Loa đảo sơn động"), (70, "Vũ Lăng sơn"),
            (71, "Bạch Thủy động"), (73, "Phục Lưu động"), (74, "Miêu Lĩnh"), (77, "Yến Tử động"),
            (122, "Hoàng Hà Nguyên Đầu"), (125, "Lưu Tiên động tầng 1"),
            (126, "Lưu Tiên động tầng 2"), (127, "Lưu Tiên động tầng 3"),
            (128, "Lưu Tiên động tầng 4"), (129, "Lưu Tiên động tầng 5"),
            (130, "Lưu Tiên động tầng 6"), (132, "Băng Huyệt động"),
            (135, "Kiến Tính Phong sơn động"), (136, "Khoái Hoạt Lâm"),
            (140, "Dược Vương Cốc"), (141, "Dược Vương động tầng 1"),
            (145, "Tuyết Báo động tầng 1"), (228, "Hậu sơn Côn Lôn"),
        ] {
            world_names.entry(id).or_insert_with(|| name.to_string());
        }
        let mut world_spawns = HashMap::new();
        let mut indoor_worlds = HashSet::new();
        for m in maps {
            world_spawns.insert(m.id, (m.spawn_x, m.spawn_y));
            if m.indoor {
                indoor_worlds.insert(m.id);
            }
        }

        let mut by_script = HashMap::new();
        let mut all_by_script: HashMap<String, Vec<NpcLoc>> = HashMap::new();
        let mut by_world_suffix = Vec::new();
        let mut shop_candidates: Vec<(i32, &'static str, i32, i32, NpcLoc)> = Vec::new();
        let mut monsters_by_world: HashMap<i32, Vec<(i32, i32)>> = HashMap::new();
        for n in npcs {
            if n.kind == 0 {
                let low_script = n.script.to_ascii_lowercase();
                let is_dummy = low_script.contains("木桩")
                    || low_script.contains("沙袋")
                    || low_script.contains("木人")
                    || n.name.contains("木桩")
                    || n.name.contains("沙袋")
                    || n.name.contains("木人");
                if !is_dummy {
                    monsters_by_world.entry(n.world).or_default().push((n.x, n.y));
                }
            }
            if n.script.is_empty() {
                continue;
            }
            let key = norm_script(&n.script);
            let loc = NpcLoc {
                world: n.world,
                x: n.x,
                y: n.y,
                name: n.name.clone(),
            };
            all_by_script.entry(key.clone()).or_default().push(loc.clone());
            let orig_key = jx_data::ten_file::to_original(&key);
            if n.kind == 3 {
                by_script.entry(key.clone()).or_insert_with(|| loc.clone());
                let shop_kind = if orig_key.contains("杂货") {
                    Some("grocery")
                } else if orig_key.contains("铁匠") && !orig_key.contains("学徒") {
                    Some("smith")
                } else if orig_key.contains("马贩") {
                    Some("horse")
                } else if orig_key.contains("药店") {
                    Some("pharmacy")
                } else {
                    None
                };
                if let Some(sk) = shop_kind {
                    shop_candidates.push((n.world, sk, n.x, n.y, loc.clone()));
                }
            }
            if matches!(n.world, 20 | 53 | 99 | 100 | 101 | 121 | 153 | 174)
                && (n.kind == 3 || orig_key.contains("木桩") || orig_key.contains("沙袋") || orig_key.contains("木人"))
            {
                let fname = orig_key.rsplit('\\').next().unwrap_or(&orig_key).to_string();
                by_world_suffix.push((n.world, fname, loc));
            }
        }
        shop_candidates.sort_by_key(|&(w, sk, x, y, _)| (w, sk, x, y));
        let mut shop_npcs: HashMap<(i32, &'static str), NpcLoc> = HashMap::new();
        for (w, sk, _, _, loc) in shop_candidates {
            shop_npcs.entry((w, sk)).or_insert(loc);
        }
        let mut world_monster_spots: HashMap<i32, (i32, i32)> = HashMap::new();
        const SPOT_RADIUS_SQ: i64 = 2560_i64 * 2560_i64;
        for (w, mut pts) in monsters_by_world {
            if pts.is_empty() {
                continue;
            }
            pts.sort_unstable();
            let sample: Vec<(i32, i32)> = if pts.len() > 250 {
                let step = (pts.len() / 250).max(1);
                pts.iter().copied().step_by(step).collect()
            } else {
                pts
            };
            let best = sample
                .iter()
                .copied()
                .min_by_key(|&(ax, ay)| {
                    let count = sample
                        .iter()
                        .filter(|&&(bx, by)| {
                            let dx = (ax - bx) as i64;
                            let dy = (ay - by) as i64;
                            dx * dx + dy * dy <= SPOT_RADIUS_SQ
                        })
                        .count();
                    (Reverse(count), ax, ay)
                });
            if let Some(pt) = best {
                world_monster_spots.insert(w, pt);
            }
        }

        // Quest objects (flowers, switches) are targets of the guide too.
        for m in maps {
            for o in m.objs.iter().filter(|o| !o.script.trim().is_empty()) {
                all_by_script.entry(norm_script(&o.script)).or_default().push(NpcLoc {
                    world: m.id,
                    x: o.x,
                    y: o.y,
                    name: String::new(),
                });
            }
        }

        // Map indoor target worlds -> doorway coordinates in parent maps
        let mut trap_target: HashMap<u32, i32> = HashMap::new();
        for (&tid, vpath) in trap_scripts {
            if let Ok(txt) = root.read_text(vpath) {
                if let Some(tw) = parse_newworld_target(&txt) {
                    trap_target.insert(tid, tw);
                }
            }
        }
        let mut door_edges: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
        let mut incoming_doors: HashMap<i32, Vec<(i32, i32, i32, bool, usize)>> = HashMap::new();
        for m in maps {
            let mut cells_by_target: HashMap<i32, Vec<(i32, i32)>> = HashMap::new();
            for (&(gx, gy), &tid) in &m.traps {
                if let Some(&tw) = trap_target.get(&tid) {
                    if tw != m.id && indoor_worlds.contains(&tw) {
                        cells_by_target.entry(tw).or_default().push((gx, gy));
                    }
                }
            }
            for o in &m.objs {
                if o.script.trim().is_empty() {
                    continue;
                }
                if let Ok(txt) = root.read_text(&o.script) {
                    if let Some(tw) = parse_newworld_target(&txt) {
                        if tw != m.id && indoor_worlds.contains(&tw) {
                            cells_by_target
                                .entry(tw)
                                .or_default()
                                .push((o.x.div_euclid(32), o.y.div_euclid(32)));
                        }
                    }
                }
            }
            for (tw, cells) in cells_by_target {
                let ((dx, dy), walkable_count) = pick_doorway_point(m, &cells);
                door_edges.insert((m.id, tw), (dx, dy));
                incoming_doors
                    .entry(tw)
                    .or_default()
                    .push((m.id, dx, dy, !m.indoor, walkable_count));
            }
        }
        for doors in incoming_doors.values_mut() {
            doors.sort_by_key(|&(src_world, _, _, src_is_outdoor, walkable_count)| {
                (!src_is_outdoor, Reverse(walkable_count), src_world)
            });
        }

        let datau_tables = DatauTables::load(root);
        let normalized_world_names = jx_legacy_loader::quest_coord::normalize_map_names(&world_names.iter().map(|(&id, name)| (id, name.clone())).collect::<Vec<_>>());
        Self {
            by_script,
            all_by_script,
            by_world_suffix,
            indoor_worlds,
            door_edges,
            incoming_doors,
            world_names,
            world_spawns,
            shop_npcs,
            world_monster_spots,
            datau_tables,
            normalized_world_names,
        }
    }

    fn find_preferred_npc_loc(
        &self,
        cur_world: i32,
        script: &str,
        preferred_world: i32,
    ) -> Option<&NpcLoc> {
        let key = norm_script(script);
        if let Some(list) = self.all_by_script.get(&key) {
            if let Some(loc) = list
                .iter()
                .find(|l| l.world == cur_world)
                .or_else(|| list.iter().find(|l| l.world == preferred_world))
                .or_else(|| list.first())
            {
                return Some(loc);
            }
        }
        self.by_script.get(&key)
    }

    fn format_world_target(&self, cur_world: i32, target_world: i32) -> String {
        let wname = self.world_label(target_world);
        if self.indoor_worlds.contains(&target_world) && cur_world != target_world {
            if let Some(&(dx, dy)) = self.door_edges.get(&(cur_world, target_world)) {
                let (vx, vy) = record_vl1_coord(cur_world, dx, dy);
                return format!("Cửa vào {wname}: {} ({vx}, {vy})", self.world_label(cur_world));
            }
            if let Some(doors) = self.incoming_doors.get(&target_world) {
                if let Some(&(pw, dx, dy, _, _)) =
                    doors.iter().find(|d| d.3).or_else(|| doors.first())
                {
                    let (vx, vy) = record_vl1_coord(pw, dx, dy);
                    return format!("Cửa vào {wname}: {} ({vx}, {vy})", self.world_label(pw));
                }
            }
        }
        if let Some(&(sx, sy)) = self.world_spawns.get(&target_world) {
            let (hx, hy) = record_vl1_coord(target_world, sx, sy);
            return format!("{wname} ({hx}, {hy})");
        }
        wname
    }

    fn infer_buygoods_city_world(shop: &str) -> Option<i32> {
        let low = shop.to_lowercase();
        for (kw, wid) in [
            ("tương dương", 78),
            ("thành đô", 11),
            ("phượng tường", 1),
            ("biện kinh", 37),
            ("dương châu", 80),
            ("đại lý", 162),
            ("lâm an", 176),
            ("ba lăng", 53),
            ("giang tân", 20),
            ("vĩnh lạc", 99),
            ("chu tiên", 100),
            ("đạo hương", 101),
            ("long tuyền", 174),
            ("thạch cổ", 153),
            ("long môn", 121),
        ] {
            if low.contains(kw) {
                return Some(wid);
            }
        }
        None
    }

    fn infer_buygoods_shop_kind(shop: &str) -> Option<&'static str> {
        let low = shop.to_lowercase();
        if low.contains("tạp hóa") {
            Some("grocery")
        } else if low.contains("thợ rèn") || low.contains("vũ khí") {
            Some("smith")
        } else if low.contains("ngựa") {
            Some("horse")
        } else if low.contains("thuốc") || low.contains("dược") {
            Some("pharmacy")
        } else {
            None
        }
    }

    fn format_monster_spot_target(&self, cur_world: i32, target_world: i32) -> String {
        if self.indoor_worlds.contains(&target_world) && cur_world != target_world {
            return self.format_world_target(cur_world, target_world);
        }
        if let Some(&(mx, my)) = self.world_monster_spots.get(&target_world) {
            let (hx, hy) = record_vl1_coord(target_world, mx, my);
            return format!("Bãi quái — {} ({hx}, {hy})", self.world_label(target_world));
        }
        self.format_world_target(cur_world, target_world)
    }

    fn bag_matches_datau_item(
        stats: &CharacterStats,
        kind: i32,
        tab: &DatauTab,
        row: i32,
    ) -> bool {
        let item_key = || -> Option<(u8, u16, u16)> {
            Some((
                tab.number(row, "Genre")? as u8,
                tab.number(row, "Detail")? as u16,
                tab.number(row, "Particular")? as u16,
            ))
        };
        let magic = || -> Option<(u16, i32, i32)> {
            Some((
                tab.number(row, "MagicEnName")? as u16,
                tab.number(row, "MinValue")?,
                tab.number(row, "MaxValue")?,
            ))
        };
        let has_magic = |it: &crate::item::ItemInstance, (id, min, max): (u16, i32, i32)| {
            it.genre == crate::item::ITEM_GENRE_EQUIP
                && it
                    .magic
                    .iter()
                    .take(6)
                    .any(|m| m.attr_id == id && (min..=max).contains(&m.val))
        };

        match kind {
            1 => {
                let (Some(key), Some(lv), Some(five)) = (
                    item_key(),
                    tab.number(row, "Level"),
                    tab.number(row, "GoodsFive").map(|v| v as u8),
                ) else {
                    return false;
                };
                stats.bag.iter().any(|it| {
                    (it.genre, it.detail, it.particular) == key
                        && it.level == lv
                        && it.series == five
                })
            }
            2 => {
                let Some(key) = item_key() else {
                    return false;
                };
                if let Some(m) = magic() {
                    stats
                        .bag
                        .iter()
                        .any(|it| (it.genre, it.detail, it.particular) == key && has_magic(it, m))
                } else {
                    let lv = tab.number(row, "Level");
                    let five = tab.number(row, "GoodsFive").map(|v| v as u8);
                    stats.bag.iter().any(|it| {
                        (it.genre, it.detail, it.particular) == key
                            && lv.is_none_or(|l| it.level == l)
                            && five.is_none_or(|f| it.series == f)
                    })
                }
            }
            3 => {
                let Some(m) = magic() else {
                    return false;
                };
                stats.bag.iter().any(|it| has_magic(it, m))
            }
            _ => false,
        }
    }

    fn push_datau_entry(
        &self,
        cur_world: i32,
        stats: &CharacterStats,
        entries: &mut Vec<QuestEntry>,
    ) {
        let task = |id: i32| stats.tasks.get(&(id as _)).copied().unwrap_or(0);
        let course = task(1028);
        if course != 1 && course != 2 {
            return;
        }
        let packed = task(1020) as u32;
        let times = (packed & 0xFF) as i32;
        let links = ((packed >> 8) & 0xFF) as i32;
        let loops = ((packed >> 16) & 0xFF) as i32;
        let streak = loops * 400 + links * 20 + times;

        let datau_loc = self
            .find_preferred_npc_loc(cur_world, r"\script\global\seasonnpc.lua", 53)
            .map(|l| self.format_npc_location(cur_world, l, "Dã Tẩu", Some(53)))
            .unwrap_or_else(|| format!("Dã Tẩu — {}", self.format_world_target(cur_world, 53)));
        let title = format!("Nhiệm vụ Dã Tẩu (Chuỗi {streak})");

        if course == 2 {
            entries.push(QuestEntry {
                status: "ready",
                title,
                location: datau_loc,
                desc: "Đã hoàn thành nhiệm vụ Dã Tẩu! Quay về gặp Dã Tẩu nhận thưởng.".into(),
            });
            return;
        }

        let kind = task(1021);
        let row = task(1030);
        let tab = self.datau_tables.by_kind(kind);

        let (status, location, desc) = match kind {
            1 => {
                let shop = tab
                    .and_then(|t| t.cell(row, "TaskInfo"))
                    .unwrap_or("Tiệm thành thị");
                let item = tab
                    .and_then(|t| t.cell(row, "TaskInfo1"))
                    .unwrap_or("vật phẩm yêu cầu");
                if tab.is_some_and(|t| Self::bag_matches_datau_item(stats, 1, t, row)) {
                    (
                        "ready",
                        datau_loc.clone(),
                        format!("Đã mua đủ {item} (1/1)! Quay về giao cho Dã Tẩu."),
                    )
                } else {
                    let city_wid = Self::infer_buygoods_city_world(shop);
                    let shop_kind = Self::infer_buygoods_shop_kind(shop);
                    let loc = match (city_wid, shop_kind) {
                        (Some(wid), Some(sk)) => self
                            .shop_npcs
                            .get(&(wid, sk))
                            .map(|npc| self.format_npc_location(cur_world, npc, shop, Some(wid)))
                            .unwrap_or_else(|| {
                                format!("{shop} — {}", self.format_world_target(cur_world, wid))
                            }),
                        (Some(wid), None) => {
                            format!("{shop} — {}", self.format_world_target(cur_world, wid))
                        }
                        _ => datau_loc.clone(),
                    };
                    (
                        "active",
                        loc,
                        format!("Mua {item} tại {shop}, rồi mang về giao cho Dã Tẩu."),
                    )
                }
            }
            2 => {
                let item = tab
                    .and_then(|t| t.cell(row, "TaskInfo"))
                    .unwrap_or("vật phẩm yêu cầu");
                if tab.is_some_and(|t| Self::bag_matches_datau_item(stats, 2, t, row)) {
                    (
                        "ready",
                        datau_loc.clone(),
                        format!("Đã có {item} trong hành trang (1/1)! Quay về giao cho Dã Tẩu."),
                    )
                } else {
                    (
                        "active",
                        datau_loc.clone(),
                        format!("Tìm vật phẩm: {item}, rồi mang về giao cho Dã Tẩu."),
                    )
                }
            }
            3 => {
                let magic = tab
                    .and_then(|t| t.cell(row, "MagicCnName"))
                    .unwrap_or("thuộc tính yêu cầu");
                let min = tab.and_then(|t| t.cell(row, "MinValue")).unwrap_or("?");
                let max = tab.and_then(|t| t.cell(row, "MaxValue")).unwrap_or("?");
                if tab.is_some_and(|t| Self::bag_matches_datau_item(stats, 3, t, row)) {
                    (
                        "ready",
                        datau_loc.clone(),
                        format!(
                            "Đã có trang bị {magic} ({min} - {max}) trong hành trang (1/1)! Mang cho Dã Tẩu xem."
                        ),
                    )
                } else {
                    (
                        "active",
                        datau_loc.clone(),
                        format!(
                            "Tìm trang bị có thuộc tính {magic} ({min} - {max}) mang cho Dã Tẩu xem."
                        ),
                    )
                }
            }
            4 => {
                let map_id = {
                    let v = task(1031);
                    if v > 0 {
                        v
                    } else {
                        tab.and_then(|t| t.number(row, "MapID")).unwrap_or(0)
                    }
                };
                let packed_map = task(1032) as u32;
                let map_type = {
                    let v = (packed_map & 0xFF) as i32;
                    if v > 0 {
                        v
                    } else {
                        tab.and_then(|t| t.number(row, "MapType")).unwrap_or(1)
                    }
                };
                let need = {
                    let v = ((packed_map >> 8) & 0xFF) as i32;
                    if v > 0 {
                        v
                    } else {
                        tab.and_then(|t| t.number(row, "Num")).unwrap_or(0)
                    }
                };
                let cur = task(1025);
                let kind_lbl = if map_type == 2 {
                    "Mật Chí"
                } else {
                    "Địa Đồ Chí"
                };
                let map_name = tab
                    .and_then(|t| t.cell(row, "TaskInfo1"))
                    .map(str::to_string)
                    .unwrap_or_else(|| self.world_label(map_id));
                if need > 0 && cur >= need {
                    (
                        "ready",
                        datau_loc.clone(),
                        format!(
                            "Đã thu thập đủ {cur}/{need} {kind_lbl} ({map_name}). Quay về giao cho Dã Tẩu."
                        ),
                    )
                } else {
                    let loc = if map_id > 0 {
                        self.format_monster_spot_target(cur_world, map_id)
                    } else {
                        map_name.clone()
                    };
                    (
                        "active",
                        loc,
                        format!("Đánh quái tại {map_name} thu thập {kind_lbl} ({cur}/{need})."),
                    )
                }
            }
            5 => {
                let num_type = tab
                    .and_then(|t| t.number(row, "NumericType"))
                    .unwrap_or(0);
                let need = tab
                    .and_then(|t| t.number(row, "NumericValue"))
                    .unwrap_or(0);
                let (st, desc) = match num_type {
                    2 => {
                        let old_lv = task(1033);
                        let old_exp = (task(2574) as i64) * 100_000 + (task(1034) as i64);
                        let done = old_lv > 0
                            && (stats.level > old_lv
                                || (stats.level == old_lv
                                    && i64::from(stats.exp) >= old_exp + need as i64));
                        let st = if done { "ready" } else { "active" };
                        (
                            st,
                            format!("Tăng thêm {need} điểm Kinh nghiệm rồi quay về báo Dã Tẩu."),
                        )
                    }
                    3 => {
                        let cur = (stats.repute() - task(1026)).max(0);
                        let st = if need > 0 && cur >= need { "ready" } else { "active" };
                        (
                            st,
                            format!("Tăng điểm Danh vọng ({cur}/{need}), xong quay về báo Dã Tẩu."),
                        )
                    }
                    4 => {
                        let cur = (task(151) - task(1026)).max(0);
                        let st = if need > 0 && cur >= need { "ready" } else { "active" };
                        (
                            st,
                            format!("Tăng điểm Phúc duyên ({cur}/{need}), xong quay về báo Dã Tẩu."),
                        )
                    }
                    5 => {
                        let cur = (stats.pk_value - task(1026)).max(0);
                        let st = if need > 0 && cur >= need { "ready" } else { "active" };
                        (
                            st,
                            format!("Tăng điểm PK ({cur}/{need}), xong quay về báo Dã Tẩu."),
                        )
                    }
                    6 => {
                        let cur = (task(747) - task(1026)).max(0);
                        let st = if need > 0 && cur >= need { "ready" } else { "active" };
                        (
                            st,
                            format!(
                                "Tăng điểm tích lũy Tống Kim ({cur}/{need}), xong quay về báo Dã Tẩu."
                            ),
                        )
                    }
                    _ => (
                        "active",
                        "Đang thực hiện nhiệm vụ Dã Tẩu (nâng cấp chỉ số). Quay về gặp Dã Tẩu để kiểm tra tiến độ."
                            .to_string(),
                    ),
                };
                (st, datau_loc.clone(), desc)
            }
            6 => {
                let need = tab.and_then(|t| t.number(row, "Num")).unwrap_or(0);
                let cur = task(1027);
                let st = if need > 0 && cur >= need { "ready" } else { "active" };
                (
                    st,
                    datau_loc.clone(),
                    format!("Thu thập mảnh Bản đồ Sơn Hà Xã Tắc ({cur}/{need}) giao cho Dã Tẩu."),
                )
            }
            _ => (
                "active",
                datau_loc,
                "Đang thực hiện nhiệm vụ Dã Tẩu. Quay về gặp Dã Tẩu để kiểm tra tiến độ.".into(),
            ),
        };

        entries.push(QuestEntry {
            status,
            title,
            location,
            desc,
        });
    }

    pub(crate) fn world_label(&self, wid: i32) -> String {
        self.world_names
            .get(&wid)
            .cloned()
            .unwrap_or_else(|| format!("Bản đồ {wid}"))

    }

    fn find_village_npc(&self, cur_world: i32, keywords: &[&str]) -> Option<&NpcLoc> {
        let preferred = if matches!(cur_world, 20 | 53 | 99 | 100 | 101 | 121 | 153 | 174) {
            cur_world
        } else {
            53
        };
        for target_w in [preferred, 53] {
            for (w, fname, loc) in &self.by_world_suffix {
                if *w == target_w && keywords.iter().any(|kw| fname.contains(kw)) {
                    return Some(loc);
                }
            }
        }
        None
    }

    fn find_first_hop(&self, start_world: i32, target_world: i32) -> Option<(i32, i32, i32)> {
        if start_world == target_world {
            return None;
        }
        let mut visited = HashSet::from([start_world]);
        let mut queue: VecDeque<(i32, usize, Option<(i32, i32, i32)>)> =
            VecDeque::from([(start_world, 0, None)]);
        while let Some((cur, depth, first_hop)) = queue.pop_front() {
            if depth >= 4 {
                continue;
            }
            let mut neighbors: Vec<(i32, i32, i32)> = self
                .door_edges
                .iter()
                .filter_map(|(&(s, d), &(dx, dy))| (s == cur).then_some((d, dx, dy)))
                .collect();
            neighbors.sort_unstable();
            for (next_w, dx, dy) in neighbors {
                let hop = first_hop.unwrap_or((next_w, dx, dy));
                if next_w == target_world {
                    return Some(hop);
                }
                if visited.insert(next_w) {
                    queue.push_back((next_w, depth + 1, Some(hop)));
                }
            }
        }
        None
    }

    /// Walk `incoming_doors` backwards from an indoor `target_world` until reaching either
    /// `cur_world` or an outdoor map (at most 6 hops), returning `(src_world, door_x, door_y, mid_world)`.
    /// `mid_world` is `Some(next_indoor)` when the doorway leads through an intermediate floor
    /// (e.g. `59 -> 66 -> 67`).
    fn resolve_outdoor_entrance(
        &self,
        cur_world: i32,
        target_world: i32,
    ) -> Option<(i32, i32, i32, Option<i32>)> {
        let mut w = target_world;
        let mut visited = HashSet::from([target_world]);
        for _ in 0..6 {
            let doors = self.incoming_doors.get(&w)?;
            let &(src_world, dx, dy, _, _) = doors
                .iter()
                .find(|d| d.0 == cur_world)
                .or_else(|| doors.iter().find(|d| d.3))
                .or_else(|| doors.first())?;
            if src_world == cur_world || !self.indoor_worlds.contains(&src_world) {
                return Some((src_world, dx, dy, (w != target_world).then_some(w)));
            }
            if !visited.insert(src_world) {
                break;
            }
            w = src_world;
        }
        let doors = self.incoming_doors.get(&target_world)?;
        let &(src_world, dx, dy, _, _) = doors.iter().find(|d| d.3).or_else(|| doors.first())?;
        Some((src_world, dx, dy, None))
    }

    fn format_npc_location(
        &self,
        cur_world: i32,
        loc: &NpcLoc,
        fallback_name: &str,
        preferred_hq: Option<i32>,
    ) -> String {
        let npc = if !fallback_name.is_empty() {
            fallback_name
        } else {
            &loc.name
        };
        let wname = self.world_label(loc.world);
        let (hx, hy) = record_vl1_coord(loc.world, loc.x, loc.y);
        if cur_world == loc.world || !self.indoor_worlds.contains(&loc.world) {
            return format!("{npc} — {wname} ({hx}, {hy})");
        }

        if let Some(&(dx, dy)) = self.door_edges.get(&(cur_world, loc.world)) {
            let (vx, vy) = record_vl1_coord(cur_world, dx, dy);
            return format!(
                "Cửa vào {wname}: {} ({vx}, {vy}) — vào trong gặp {npc}",
                self.world_label(cur_world),
            );
        }
        if let Some((next_w, dx, dy)) = self.find_first_hop(cur_world, loc.world) {
            let (vx, vy) = record_vl1_coord(cur_world, dx, dy);
            return format!(
                "Đi từ {} ({vx}, {vy}) → {} → {wname} gặp {npc}",
                self.world_label(cur_world),
                self.world_label(next_w)
            );
        }
        if let Some(hq) = preferred_hq {
            if let Some(&(dx, dy)) = self.door_edges.get(&(hq, loc.world)) {
                let (vx, vy) = record_vl1_coord(hq, dx, dy);
                return format!(
                    "Cửa vào {wname}: {} ({vx}, {vy}) — vào trong gặp {npc}",
                    self.world_label(hq),
                );
            }
        }
        if let Some(doors) = self.incoming_doors.get(&loc.world) {
            if let Some(&(pw, dx, dy, _, _)) = doors.iter().find(|d| d.3) {
                let (vx, vy) = record_vl1_coord(pw, dx, dy);
                return format!(
                    "Cửa vào {wname}: {} ({vx}, {vy}) — vào trong gặp {npc}",
                    self.world_label(pw),
                );
            }
        }
        if let Some(hq) = preferred_hq {
            if let Some((next_w, dx, dy)) = self.find_first_hop(hq, loc.world) {
                let (vx, vy) = record_vl1_coord(hq, dx, dy);
                return format!(
                    "Đi từ {} ({vx}, {vy}) → {} → {wname} gặp {npc}",
                    self.world_label(hq),
                    self.world_label(next_w)
                );
            }
        }
        if let Some(doors) = self.incoming_doors.get(&loc.world) {
            if let Some(&(pw, dx, dy, _, _)) = doors.first() {
                let (vx, vy) = record_vl1_coord(pw, dx, dy);
                return format!(
                    "Cửa vào {wname}: {} ({vx}, {vy}) — vào trong gặp {npc}",
                    self.world_label(pw),
                );
            }
        }
        format!("{npc} — {wname}")
    }

    fn format_script_targets(
        &self,
        cur_world: i32,
        script: &str,
        max_coords: usize,
    ) -> Option<String> {
        let key = norm_script(script);
        let locs = self.all_by_script.get(&key)?;
        if locs.is_empty() {
            return None;
        }
        let world = locs
            .iter()
            .find(|l| l.world == cur_world)
            .map(|l| l.world)
            .unwrap_or(locs[0].world);
        let wname = self.world_label(world);
        if self.indoor_worlds.contains(&world) && cur_world != world {
            if let Some(&(dx, dy)) = self.door_edges.get(&(cur_world, world)) {
                let (vx, vy) = record_vl1_coord(cur_world, dx, dy);
                return Some(format!(
                    "Cửa vào {wname}: {} ({vx}, {vy})",
                    self.world_label(cur_world)
                ));
            }
            if let Some((next_w, dx, dy)) = self.find_first_hop(cur_world, world) {
                let (vx, vy) = record_vl1_coord(cur_world, dx, dy);
                return Some(format!(
                    "Đi từ {} ({vx}, {vy}) → {} → {wname}",
                    self.world_label(cur_world),
                    self.world_label(next_w)
                ));
            }
            if let Some((pw, dx, dy, mid_w)) = self.resolve_outdoor_entrance(cur_world, world) {
                let (vx, vy) = record_vl1_coord(pw, dx, dy);
                return if let Some(mid) = mid_w {
                    Some(format!(
                        "Đi từ {} ({vx}, {vy}) → {} → {wname}",
                        self.world_label(pw),
                        self.world_label(mid)
                    ))
                } else {
                    Some(format!(
                        "Cửa vào {wname}: {} ({vx}, {vy})",
                        self.world_label(pw)
                    ))
                };
            }
        }
        let mut pts: Vec<((i32, i32), (i32, i32))> = locs
            .iter()
            .filter(|l| l.world == world)
            .map(|l| (vl1_coord(l.x, l.y), (l.x, l.y)))
            .collect();
        pts.sort_unstable();
        pts.dedup_by_key(|(disp, _)| *disp);
        if pts.is_empty() {
            return None;
        }
        let shown = pts
            .iter()
            .take(max_coords)
            .map(|&(_, (ex, ey))| {
                let (x, y) = record_vl1_coord(world, ex, ey);
                format!("({x}, {y})")
            })
            .collect::<Vec<_>>()
            .join(", ");
        Some(format!("{wname} {shown}"))
    }

    fn active_sect_objective(
        &self,
        cur_world: i32,
        faction: &str,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        match (faction, tier_lv) {
            ("wudu", 10) => {
                let spiders = stats.quest_item_count(86);
                let arsenic = stats.quest_item_count(220);
                if spiders >= 10 && arsenic >= 1 {
                    return (
                        return_loc.to_string(),
                        format!("Quay về gặp {npc_vn} nộp 10 Nhện độc và 10 bao Tín thạch."),
                    );
                }
                if spiders < 10 {
                    let spider_loc = self
                        .format_script_targets(
                            cur_world,
                            r"\script\giang_nam_khu\nhan_dang_son\nhan_dang_son\npc\chien_dau_wul10_tri_chu.lua",
                            6,
                        )
                        .unwrap_or_else(|| {
                            "Nhạn Đãng Sơn (89, 182), (89, 190), (90, 198), (98, 195), (108, 190), (117, 193)".into()
                        });
                    return (
                        format!("Nhện độc ({spiders}/10): {spider_loc}"),
                        format!("Bắt đủ 10 Nhện độc tại Nhạn Đãng Sơn ({spiders}/10)."),
                    );
                }
                let pharm_loc = self
                    .format_script_targets(
                        cur_world,
                        r"\script\giang_nam_khu\long_tuyen_thon\npc\chuc_nang_duoc_diem_lao_ban.lua",
                        1,
                    )
                    .unwrap_or_else(|| "Long Tuyền Thôn (196, 203)".into());
                (
                    format!("Chủ Dược điếm — {pharm_loc}"),
                    "Mua 10 bao Tín thạch tại Dược điếm Long Tuyền Thôn.".to_string(),
                )
            }
            ("wudu", 20) => {
                let heads = stats.quest_item_count(85);
                if heads >= 7 {
                    return (
                        return_loc.to_string(),
                        format!("Quay về gặp {npc_vn} nộp 7 thủ cấp La Tiêu Thất Quỷ."),
                    );
                }
                let boss_loc = self
                    .format_script_targets(
                        cur_world,
                        r"\script\giang_nam_khu\la_tieu_son\la_tieu_son\npc\chien_dau_wul20_la_tieu_that_quy.lua",
                        7,
                    )
                    .unwrap_or_else(|| {
                        "La Tiêu Sơn (226, 162), (228, 166), (231, 159), (232, 169), (241, 169), (244, 166), (247, 170)".into()
                    });
                (
                    format!("La Tiêu Thất Quỷ ({heads}/7): {boss_loc}"),
                    format!("Đánh La Tiêu Thất Quỷ tại La Tiêu Sơn lấy đủ 7 thủ cấp ({heads}/7)."),
                )
            }
            ("wudu", 30) => {
                let utask = stats.tasks.get(&10).copied().unwrap_or(0);
                let fake_urn = stats.quest_item_count(87);
                let real_urn = stats.quest_item_count(221);
                if utask >= 30 * 256 + 20 {
                    if real_urn >= 1 {
                        return (
                            return_loc.to_string(),
                            format!("Quay về gặp {npc_vn} nộp Mộc Hương Đỉnh thật."),
                        );
                    }
                    let leader_loc = self
                        .format_script_targets(
                            cur_world,
                            r"\script\giang_nam_khu\vu_di_son\vu_di_son\npc\chien_dau_wul30_ban_tac_dau_muc.lua",
                            4,
                        )
                        .unwrap_or_else(|| "Vũ Di Sơn (145, 183)".into());
                    (
                        format!("Phản đồ Đầu Mục: {leader_loc}"),
                        format!("Đánh Phản đồ Đầu Mục trên Vũ Di Sơn lấy Mộc Hương Đỉnh thật ({real_urn}/1)."),
                    )
                } else if fake_urn >= 1 {
                    (
                        return_loc.to_string(),
                        format!("Quay về gặp {npc_vn} giao Mộc Hương Đỉnh."),
                    )
                } else {
                    let rebel_loc = self
                        .format_script_targets(
                            cur_world,
                            r"\script\giang_nam_khu\vu_di_son\vu_di_son\npc\chien_dau_wul30_ban_tac.lua",
                            4,
                        )
                        .map(|s| s.replace("(145, 182), (145, 183)", "(145, 183), (145, 182)"))
                        .unwrap_or_else(|| "Vũ Di Sơn (145, 183), (146, 182)".into());
                    (
                        format!("Phản đồ: {rebel_loc}"),
                        format!("Đánh Phản đồ trên Vũ Di Sơn lấy Mộc Hương Đỉnh ({fake_urn}/1)."),
                    )
                }
            }
            ("wudu", 40) => {
                let snake_item = stats.quest_item_count(143);
                if snake_item >= 1 {
                    return (
                        return_loc.to_string(),
                        format!("Quay về gặp {npc_vn} nộp Nhãn Kính Vương Mãng Xà."),
                    );
                }
                let musk_item = stats.quest_item_count(142);
                if musk_item < 1 {
                    let pharmacy_loc = self
                        .format_script_targets(
                            cur_world,
                            r"\script\trung_nguyen_nam_khu\duong_chau\npc\duong_chau_duoc_diem_lao_ban_doi_thoai.lua",
                            2,
                        )
                        .unwrap_or_else(|| "Dương Châu — Chủ Tiệm Thuốc".into());
                    return (
                        format!("Chủ Tiệm Thuốc: {pharmacy_loc}"),
                        "Đến Dược điếm Dương Châu mua Xạ Hương (500 lượng) (0/1) rồi vào Kim Xà Huyết Trạch bắt Nhãn Kính Vương Mãng Xà.".to_string(),
                    );
                }
                let snake_loc = self
                    .format_script_targets(
                        cur_world,
                        r"\script\giang_nam_khu\ngu_doc_giao\ngu_doc_giao\npc\chien_dau_wul40_nhan_kinh_vuong_mang_xa.lua",
                        6,
                    )
                    .unwrap_or_else(|| "Kim Xà Huyết Trạch — khu Ngũ Độc Giáo (183) / Kim Xà Trại (185)".into());
                (
                    format!("Nhãn Kính Vương Mãng Xà: {snake_loc}"),
                    "Mang theo Xạ Hương vào Kim Xà Huyết Trạch (khu Ngũ Độc) đánh Nhãn Kính Vương Mãng Xà bắt rắn (0/1).".to_string(),
                )
            }
            ("wudu", 50) => {
                let utask = stats.tasks.get(&10).copied().unwrap_or(0);
                let coral = stats.quest_item_count(88);
                if utask >= 50 * 256 + 20 {
                    if coral >= 1 {
                        return (
                            return_loc.to_string(),
                            format!("Quay về gặp {npc_vn} giao Ngọc San Hô."),
                        );
                    }
                    let bandit_loc = self
                        .format_script_targets(
                            cur_world,
                            r"\script\giang_nam_khu\la_tieu_son\nghiet_long_dong_me_cung\npc\chien_dau_wul50_cuong_dao.lua",
                            6,
                        )
                        .unwrap_or_else(|| "Nghiệt Long Động (182)".into());
                    (
                        format!("Cường Đạo: {bandit_loc}"),
                        "Vào Nghiệt Long Động (La Tiêu Sơn) đánh Cường Đạo lấy lại Ngọc San Hô (0/1).".to_string(),
                    )
                } else {
                    let outlaw_loc = self
                        .format_script_targets(
                            cur_world,
                            r"\script\giang_nam_khu\vu_di_son\ngoc_hoa_dong_me_cung\npc\chien_dau_wul50_luu_khau.lua",
                            6,
                        )
                        .unwrap_or_else(|| "Ngọc Hoa Động (194)".into());
                    (
                        format!("Lưu Khấu: {outlaw_loc}"),
                        "Đến Ngọc Hoa Động trên Vũ Di Sơn đánh Lưu Khấu để tìm tung tích Ngọc San Hô.".to_string(),
                    )
                }
            }
            ("cuiyan", _) => self.cuiyan_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("wudang", _) => self.wudang_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("tianwang", _) => self.tianwang_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("shaolin", _) => self.shaolin_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("tangmen", _) => self.tangmen_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("emei", _) => self.emei_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("gaibang", _) => self.gaibang_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("tianren", _) => self.tianren_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            ("kunlun", _) => self.kunlun_objective(cur_world, tier_lv, npc_vn, return_loc, stats),
            _ => (
                return_loc.to_string(),
                format!(
                    "Đang thực hiện nhiệm vụ cấp {tier_lv}. Quay về gặp {npc_vn} trả nhiệm vụ."
                ),
            ),
        }
    }

    fn npc_or_fallback(
        &self,
        cur_world: i32,
        script: &str,
        name: &str,
        preferred_world: i32,
        fallback: &str,
    ) -> String {
        self.find_preferred_npc_loc(cur_world, script, preferred_world)
            .map(|l| self.format_npc_location(cur_world, l, name, Some(preferred_world)))
            .unwrap_or_else(|| fallback.to_string())
    }

    fn target_or_fallback(&self, cur_world: i32, label: &str, script: &str, fallback: &str) -> String {
        let place = self.format_script_targets(cur_world, script, 6);
        format!("{label}: {}", place.unwrap_or_else(|| fallback.to_string()))
    }

    fn multi_target_or_fallback(
        &self,
        cur_world: i32,
        label: &str,
        scripts: &[&str],
        fallback: &str,
    ) -> String {
        let Some(&first) = scripts.first() else {
            return format!("{label}: {fallback}");
        };
        let world = self
            .all_by_script
            .get(&norm_script(first))
            .and_then(|locs| {
                locs.iter()
                    .find(|l| l.world == cur_world)
                    .or_else(|| locs.first())
            })
            .map(|l| l.world);
        let Some(world) = world else {
            return format!("{label}: {fallback}");
        };
        if self.indoor_worlds.contains(&world) && cur_world != world {
            return self.target_or_fallback(cur_world, label, first, fallback);
        }
        let mut pts = Vec::new();
        for script in scripts {
            if let Some(locs) = self.all_by_script.get(&norm_script(script)) {
                for l in locs.iter().filter(|l| l.world == world) {
                    let pt = record_vl1_coord(world, l.x, l.y);
                    if !pts.contains(&pt) {
                        pts.push(pt);
                    }
                }
            }
        }
        if pts.is_empty() {
            return format!("{label}: {fallback}");
        }
        let wname = self.world_label(world);
        let coords = pts
            .iter()
            .map(|(x, y)| format!("({x}, {y})"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{label}: {wname} {coords}")
    }

    /// Next step of Thiên Vương Bang quests (task 3).
    fn tianwang_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        let step = stats.tasks.get(&3).copied().unwrap_or(0) - tier_lv * 256;
        let sub40 = stats.tasks.get(&14).copied().unwrap_or(0);
        let count = |id: &str| quest_item_total(stats, id);
        let has = |id: &str| count(id) >= 1;
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if count("91") >= 3 => back("nộp 3 viên Kê Huyết Thạch"),
            10 => {
                let have = count("91").clamp(0, 3);
                (
                    self.target_or_fallback(cur_world, 
                        "Thiên Vương Đảo Sơn Động",
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_dao_son_dong\npc\twenemy01\twenemy01.lua",
                        "Thiên Vương Đảo Sơn Động",
                    ),
                    format!("Vào sơn động trên Thiên Vương Đảo đánh quái tìm Kê Huyết Thạch ({have}/3)."),
                )
            }
            20 if has("92") => back("giao Cẩm Kỳ (lá cờ Gấm)"),
            20 => {
                const LEADERS: [(i32, &str); 3] = [
                    (1, r"\script\luong_ho_khu\vu_lang_son\bach_thuy_dong_me_cung\npc\twenemy02_1\twenemy02_1.lua"),
                    (2, r"\script\luong_ho_khu\vu_lang_son\bach_thuy_dong_me_cung\npc\twenemy02_2\twenemy02_2.lua"),
                    (4, r"\script\luong_ho_khu\vu_lang_son\bach_thuy_dong_me_cung\npc\twenemy02_3\twenemy02_3.lua"),
                ];
                let mask = stats.task_temps.get(&10).copied().unwrap_or(0) & 0b111;
                let killed = mask.count_ones();
                let remaining: Vec<&str> = LEADERS
                    .iter()
                    .filter(|(bit, _)| mask & bit == 0)
                    .map(|(_, s)| *s)
                    .collect();
                let loc = if remaining.is_empty() {
                    self.target_or_fallback(
                        cur_world,
                        "Bạch Thủy Động",
                        LEADERS[0].1,
                        "Bạch Thủy Động (Vũ Lăng Sơn)",
                    )
                } else {
                    self.multi_target_or_fallback(
                        cur_world,
                        "Bạch Thủy Động",
                        &remaining,
                        "Bạch Thủy Động (Vũ Lăng Sơn)",
                    )
                };
                (
                    loc,
                    format!(
                        "Đến Bạch Thủy Động (Vũ Lăng Sơn) đánh bại 3 tên cầm đầu thổ phỉ ({killed}/3) để nhận lá cờ Gấm."
                    ),
                )
            }
            30 if has("145") => back("giao Thiên Vương Lệnh"),
            30 => (
                self.target_or_fallback(cur_world, 
                    "Yến Tử Động (Báo Tử)",
                    r"\script\luong_ho_khu\than_nong_gia\yen_tu_dong_me_cung\npc\twenemy03\twenemy03.lua",
                    "Yến Tử Động (Thần Nông Giá)",
                ),
                "Đến Yến Tử Động (Thần Nông Giá) đánh tên Báo Tử đoạt lại Thiên Vương Lệnh (0/1)."
                    .into(),
            ),
            40 if step < 50 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_duoc_diem_lao_ban_doi_thoai.lua",
                    "Ngô Thần Y (Tiệm thuốc Ba Lăng Huyện)",
                    53,
                    "Ngô Thần Y — Tiệm thuốc Ba Lăng Huyện",
                ),
                "Đến Ba Lăng Huyện gặp Ngô Thần Y (Chủ tiệm thuốc) hỏi xin thuốc giải độc rắn Xích Luyện."
                    .into(),
            ),
            40 if has("93") && has("94") => back("giao vảy thằn lằn lửa và rùa Lục Mão"),
            40 if !has("93") => (
                self.target_or_fallback(cur_world, 
                    "Phục Lưu Động (Thằn lằn lửa)",
                    r"\script\luong_ho_khu\vu_lang_son\phuc_luu_dong_me_cung\npc\twenemy04\twenemy04.lua",
                    "Phục Lưu Động (Vũ Lăng Sơn)",
                ),
                "Vào Phục Lưu Động (Vũ Lăng Sơn) đánh thằn lằn lửa lấy vảy (0/1).".into(),
            ),
            40 => match sub40 {
                0 => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc08\twnpc08.lua",
                        "Điếu Ngư Ông",
                        59,
                        "Điếu Ngư Ông — Thiên Vương Đảo",
                    ),
                    "Gặp Điếu Ngư Ông tại Thiên Vương Đảo hỏi xin rùa Lục Mão (ông cần giun đất để đổi)."
                        .into(),
                ),
                1 => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc07\twnpc07.lua",
                        "Thủy Sinh",
                        59,
                        "Thủy Sinh — Thiên Vương Đảo",
                    ),
                    "Gặp Thủy Sinh tại Thiên Vương Đảo nhờ đào giun đất (cậu bé cần 3 quả trứng gà)."
                        .into(),
                ),
                3 => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc06\twnpc06.lua",
                        "Hà Tẩu",
                        59,
                        "Hà Tẩu — Thiên Vương Đảo",
                    ),
                    "Gặp Hà Tẩu tại Thiên Vương Đảo hỏi đổi trứng gà (bà cần hạt sen từ Ba Lăng Huyện)."
                        .into(),
                ),
                5 if !has("148") => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_tap_hoa_diem_lao_ban_doi_thoai.lua",
                        "Tiệm Tạp Hóa Ba Lăng Huyện",
                        53,
                        "Tiệm Tạp Hóa — Ba Lăng Huyện",
                    ),
                    "Đến Tiệm Tạp Hóa Ba Lăng Huyện mua hạt sen (500 lượng) cho Hà Tẩu.".into(),
                ),
                5 => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc06\twnpc06.lua",
                        "Hà Tẩu",
                        59,
                        "Hà Tẩu — Thiên Vương Đảo",
                    ),
                    "Đem hạt sen giao cho Hà Tẩu tại Thiên Vương Đảo đổi 3 quả trứng gà.".into(),
                ),
                7 if has("149") => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc07\twnpc07.lua",
                        "Thủy Sinh",
                        59,
                        "Thủy Sinh — Thiên Vương Đảo",
                    ),
                    "Đem 3 quả trứng gà giao cho Thủy Sinh tại Thiên Vương Đảo đổi 5 con giun đất."
                        .into(),
                ),
                7 => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc06\twnpc06.lua",
                        "Hà Tẩu",
                        59,
                        "Hà Tẩu — Thiên Vương Đảo",
                    ),
                    "Quay lại gặp Hà Tẩu tại Thiên Vương Đảo xin lại 3 quả trứng gà.".into(),
                ),
                9 if has("150") => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc08\twnpc08.lua",
                        "Điếu Ngư Ông",
                        59,
                        "Điếu Ngư Ông — Thiên Vương Đảo",
                    ),
                    "Đem 5 con giun đất giao cho Điếu Ngư Ông tại Thiên Vương Đảo đổi rùa Lục Mão."
                        .into(),
                ),
                9 => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc07\twnpc07.lua",
                        "Thủy Sinh",
                        59,
                        "Thủy Sinh — Thiên Vương Đảo",
                    ),
                    "Quay lại gặp Thủy Sinh tại Thiên Vương Đảo xin lại 5 con giun đất.".into(),
                ),
                10.. => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc08\twnpc08.lua",
                        "Điếu Ngư Ông",
                        59,
                        "Điếu Ngư Ông — Thiên Vương Đảo",
                    ),
                    "Quay lại gặp Điếu Ngư Ông tại Thiên Vương Đảo xin lại rùa Lục Mão.".into(),
                ),
                _ => (
                    self.npc_or_fallback(
                        cur_world,
                        r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc08\twnpc08.lua",
                        "Điếu Ngư Ông",
                        59,
                        "Điếu Ngư Ông — Thiên Vương Đảo",
                    ),
                    "Gặp Điếu Ngư Ông tại Thiên Vương Đảo để tiếp tục chuỗi đổi rùa Lục Mão."
                        .into(),
                ),
            },
            50 if has("95") => back("giao Đá Ngũ Sắc"),
            50 => (
                self.target_or_fallback(cur_world, 
                    "Động Đình Hồ Đáy 2 (Thủy quái)",
                    r"\script\luong_ho_khu\thien_vuong_bang\dong_dinh_ho_de_son_dong_2\npc\twenemy05\twenemy05.lua",
                    "Động Đình Hồ đáy tầng 2",
                ),
                "Xuống Động Đình Hồ đáy tầng 2 đánh Thủy quái lấy Đá Ngũ Sắc (0/1).".into(),
            ),
            60 if has("96") => back("giao Thiên Vương Di Thư để xuất sư"),
            60 if step >= 40 => (
                self.target_or_fallback(cur_world, 
                    "Thanh Loa Đảo Sơn Động (Đồ Nhân)",
                    r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao_son_dong\npc\twenemy06_2\twenemy06_2.lua",
                    "Sơn động Thanh Loa Đảo",
                ),
                "Vào sơn động Thanh Loa Đảo đánh Đồ Nhân đoạt lại Thiên Vương Di Thư (0/1).".into(),
            ),
            60 if has("101") => (
                self.target_or_fallback(cur_world, 
                    "Rương báu (Thanh Loa Đảo)",
                    r"\script\luong_ho_khu\thien_vuong_bang\thanh_loa_dao\obj\twobj01.lua",
                    "Thanh Loa Đảo",
                ),
                "Đã có chìa khóa! Mở rương báu phía bắc hồ trên Thanh Loa Đảo.".into(),
            ),
            _ => (
                self.npc_or_fallback(cur_world,
                    r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\thien_vuong_bang_ma_dau_bang_chung_doi_thoai.lua",
                    "Bến thuyền Thanh Loa Đảo", 59, "Bến thuyền — Thiên Vương Đảo"),
                "Lên thuyền tới Thanh Loa Đảo, đánh quái tìm chìa khóa mở rương.".into(),
            ),
        }
    }

    /// Next step of Thiếu Lâm quests (task 7).
    fn shaolin_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        let step = stats.tasks.get(&7).copied().unwrap_or(0) - tier_lv * 256;
        let has = |id: &str| quest_item_total(stats, id) >= 1;
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if has("26") => back("nộp Kim Liên Hoa"),
            10 => (
                self.target_or_fallback(cur_world, 
                    "Mộc Nhân Hạng",
                    r"\script\trung_nguyen_bac_khu\thieu_lam_phai\moc_nhan_hang\npc\chien_dau_sll10_dich_nhan_01.lua",
                    "Mộc Nhân Hạng (Thiếu Lâm)",
                ),
                "Vào Mộc Nhân Hạng đánh bại đối thủ tìm Kim Liên Hoa (0/1).".into(),
            ),
            20 if step >= 128 => back("báo đã giáo huấn năm gã ngỗ ngược"),
            20 => {
                const BANDITS: [(i32, &str); 5] = [
                    (1, r"\script\trung_nguyen_bac_khu\phuc_nguu_son\phuc_nguu_son_tay\npc\chien_dau_sll20_man_nhan_1.lua"),
                    (2, r"\script\trung_nguyen_bac_khu\phuc_nguu_son\phuc_nguu_son_tay\npc\chien_dau_sll20_man_nhan_2.lua"),
                    (4, r"\script\trung_nguyen_bac_khu\phuc_nguu_son\phuc_nguu_son_tay\npc\chien_dau_sll20_man_nhan_3.lua"),
                    (8, r"\script\trung_nguyen_bac_khu\phuc_nguu_son\phuc_nguu_son_tay\npc\chien_dau_sll20_man_nhan_4.lua"),
                    (16, r"\script\trung_nguyen_bac_khu\phuc_nguu_son\phuc_nguu_son_tay\npc\chien_dau_sll20_man_nhan_5.lua"),
                ];
                let mask = (step - 64).max(0) & 0b1_1111;
                let killed = mask.count_ones();
                let remaining: Vec<&str> = BANDITS
                    .iter()
                    .filter(|(bit, _)| mask & bit == 0)
                    .map(|(_, s)| *s)
                    .collect();
                (
                    self.multi_target_or_fallback(
                        cur_world,
                        "Man Nhân (Phục Ngưu Sơn Tây)",
                        &remaining,
                        "Phục Ngưu Sơn Tây",
                    ),
                    format!("Đến Phục Ngưu Sơn Tây giáo huấn đủ 5 gã ngỗ ngược ({killed}/5)."),
                )
            }
            30 if has("27") => back("nộp Bát Nhã Ba La Mật Đa Tâm Kinh"),
            30 if step >= 20 => (
                self.target_or_fallback(cur_world, 
                    "Đạo Kinh Nhân (Kim Quang Động)",
                    r"\script\tay_bac_nam_khu\kiem_cac_tay_bac\kim_quang_dong_me_cung\npc\chien_dau_sll30_dao_kinh_nhan_01.lua",
                    "Kim Quang Động (Kiếm Các Tây Bắc)",
                ),
                "Đến Kim Quang Động (Kiếm Các Tây Bắc) đánh Đạo Kinh Nhân lấy lại Tâm Kinh (0/1)."
                    .into(),
            ),
            30 => (
                self.target_or_fallback(cur_world, 
                    "Tháp Lâm Đạo Tặc",
                    r"\script\trung_nguyen_bac_khu\thieu_lam_phai\thieu_lam_phai\npc\chien_dau_sll30_thap_lam_dao_tac_01.lua",
                    "Tháp Lâm (Thiếu Lâm Tự)",
                ),
                "Đến Tháp Lâm trong Thiếu Lâm Tự đánh bại bọn đạo tặc khả nghi.".into(),
            ),
            40 if step >= 50 => back("báo tin mật thất"),
            40 if step >= 20 => (
                self.target_or_fallback(cur_world, 
                    "Cửa nhỏ mật thất",
                    r"\script\trung_nguyen_bac_khu\thieu_lam_phai\thieu_lam_mat_that\obj\dia_do_sll40_tieu_mon_dich_doi_thoai.lua",
                    "Thiếu Lâm Mật Thất",
                ),
                "Đã có khẩu quyết: Án Ma Ni Bát Mê Hồng. Mở cửa nhỏ trong Thiếu Lâm Mật Thất.".into(),
            ),
            40 => (
                self.target_or_fallback(cur_world, 
                    "Quái mật thất",
                    r"\script\trung_nguyen_bac_khu\thieu_lam_phai\thieu_lam_mat_that\npc\chien_dau_sll40_quai_vat_01.lua",
                    "Thiếu Lâm Mật Thất",
                ),
                "Vào Thiếu Lâm Mật Thất đánh quái lấy khẩu quyết qua cửa.".into(),
            ),
            50 if has("28") => back("giao Dịch Cân Kinh"),
            50 if step >= 30 => (
                self.target_or_fallback(cur_world, 
                    "Tảng đá giấu kinh",
                    r"\script\trung_nguyen_bac_khu\thieu_lam_phai\thieu_lam_phai\obj\dia_do_sll50_thach_dau_1.lua",
                    "Thiếu Lâm Tự",
                ),
                "Trừng Tâm đã chỉ manh mối (4, 5, 3). Tìm tảng đá trong Thiếu Lâm Tự lấy Dịch Cân Kinh (0/1)."
                    .into(),
            ),
            50 if step >= 20 && has("123") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_bac_khu\thieu_lam_phai\thieu_lam_phai\npc\lo_nhan_trung_tam.lua",
                    "Trừng Tâm",
                    103,
                    "Trừng Tâm — Thiếu Lâm Tự",
                ),
                "Đem gà nướng giao cho Trừng Tâm tại Thiếu Lâm Tự để hỏi chỗ giấu Dịch Cân Kinh."
                    .into(),
            ),
            50 if step >= 20 && !has("123") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_tuu_lau_lao_ban_doi_thoai.lua",
                    "Chủ Tửu Lầu Biện Kinh",
                    37,
                    "Tửu Lầu — Biện Kinh",
                ),
                "Đến tửu lầu Biện Kinh mua một con gà nướng (0/1) mang về cho Trừng Tâm.".into(),
            ),
            50 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_bac_khu\thieu_lam_phai\thieu_lam_phai\npc\lo_nhan_trung_tam.lua",
                    "Trừng Tâm",
                    103,
                    "Trừng Tâm — Thiếu Lâm Tự",
                ),
                "Gặp Trừng Tâm tại Thiếu Lâm Tự hỏi chỗ giấu Dịch Cân Kinh.".into(),
            ),
            60 if ["214", "215", "216", "217"].iter().all(|id| has(id)) => {
                back("nộp đủ 4 tín vật xuất sư")
            }
            _ => {
                let got = ["214", "215", "216", "217"]
                    .iter()
                    .filter(|id| has(id))
                    .count();
                (
                    self.target_or_fallback(cur_world, 
                        "La Hán Trận",
                        r"\script\trung_nguyen_bac_khu\thieu_lam_phai\108_la_han_tran\npc\chien_dau_sll60_01.lua",
                        "108 La Hán Trận",
                    ),
                    format!(
                        "Vào 108 La Hán Trận tìm đủ 4 tín vật: Niệm Châu, Thiền Trượng, Mộc Ngư, Bát Vu ({got}/4)."
                    ),
                )
            }
        }
    }

    /// Next step of Đường Môn quests (task 2).
    fn tangmen_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        let step = stats.tasks.get(&2).copied().unwrap_or(0) - tier_lv * 256;
        let has = |id: &str| quest_item_total(stats, id) >= 1;
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if has("36") => back("giao Ma Vũ Châm"),
            10 if step >= 40 && !has("165") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tap_hoa_diem_lao_ban_doi_thoai.lua",
                    "Tiệm Tạp Hóa Thành Đô",
                    11,
                    "Tiệm Tạp Hóa — Thành Đô",
                ),
                "Mua nhẫn Mã Não tại Tiệm Tạp Hóa Thành Đô (0/1) để đổi Ma Vũ Châm.".into(),
            ),
            10 if step >= 40 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\lo_nhan_npc\tay_nam_bac_khu-thanh_do_phu-lo_nhan_22_ton_uyen_doi_thoai.lua",
                    "Tôn Uyển (Thành Đô)",
                    11,
                    "Tôn Uyển — Thành Đô",
                ),
                "Đem nhẫn Mã Não đến giao cho Tôn Uyển tại Thành Đô đổi Ma Vũ Châm.".into(),
            ),
            10 if step >= 30 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\lo_nhan_npc\tay_nam_bac_khu-thanh_do_phu-lo_nhan_22_ton_uyen_doi_thoai.lua",
                    "Tôn Uyển (Thành Đô)",
                    11,
                    "Tôn Uyển — Thành Đô",
                ),
                "Tìm Tôn Uyển tại Thành Đô hỏi tung tích Ma Vũ Châm.".into(),
            ),
            10 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\lo_nhan_npc\tay_nam_bac_khu-thanh_do_phu-lo_nhan_18_mai_thuc_tu_dich_doi_thoai.lua",
                    "Người bán Thục Tú (Thành Đô)",
                    11,
                    "Người bán Thục Tú — Thành Đô",
                ),
                "Đến Thành Đô hỏi Người bán Thục Tú tung tích Ma Vũ Châm.".into(),
            ),
            20 if has("41") && step >= 60 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\duong_mon\hoi_khach_dai_sanh\npc\tmnpc07\tmnpc07.lua",
                    "Môn Chủ Đường Cừu",
                    25,
                    "Hội Khách Đại Sảnh (Đường Môn)",
                ),
                "Đem Kim Hạng Quyển (dây chuyền vàng) về Hội Khách Đại Sảnh giao cho Đường Cừu."
                    .into(),
            ),
            20 if step >= 60 && !has("41") => (
                self.target_or_fallback(cur_world, 
                    "Bia đá trước phòng Đường U",
                    r"\script\tay_nam_bac_khu\duong_mon\duong_mon\obj\tmobj01.lua",
                    "Đường Môn",
                ),
                "Làm mất Kim Hạng Quyển: quay lại bia đá trước phòng Đường U để lấy lại (0/1)."
                    .into(),
            ),
            20 if step == 40 && !has("41") => (
                self.target_or_fallback(cur_world, 
                    "Xích Diệm Ngạc (Hồ Phỉ Thúy)",
                    r"\script\tay_nam_bac_khu\duong_mon\duong_mon\npc\tmenemy05\tmenemy05.lua",
                    "Hồ Phỉ Thúy (Đường Môn)",
                ),
                "Ra hồ Phỉ Thúy kế Đường Gia Bảo đánh Xích Diệm Ngạc lấy Kim Hạng Quyển (0/1)."
                    .into(),
            ),
            20 if ["37", "38", "39", "40"].iter().all(|id| has(id)) || has("41") => (
                self.target_or_fallback(cur_world, 
                    "Bia đá trước phòng Đường U",
                    r"\script\tay_nam_bac_khu\duong_mon\duong_mon\obj\tmobj01.lua",
                    "Đường Môn",
                ),
                "Quay lại bia đá trước phòng Đường U để tiếp tục nhiệm vụ.".into(),
            ),
            20 => {
                let first_missing = [
                    ("37", r"\script\tay_nam_bac_khu\duong_mon\duong_mon\npc\tmenemy04_1\tmenemy04_1.lua", "chữ Thiện"),
                    ("38", r"\script\tay_nam_bac_khu\duong_mon\duong_mon\npc\tmenemy04_2\tmenemy04_2.lua", "chữ Sấm"),
                    ("39", r"\script\tay_nam_bac_khu\duong_mon\duong_mon\npc\tmenemy04_3\tmenemy04_3.lua", "chữ Giả"),
                    ("40", r"\script\tay_nam_bac_khu\duong_mon\duong_mon\npc\tmenemy04_4\tmenemy04_4.lua", "chữ Tử"),
                ]
                .into_iter()
                .find(|(id, ..)| !has(id));
                let got = ["37", "38", "39", "40"].iter().filter(|id| has(id)).count();
                let (_, script, label) = first_missing.unwrap_or((
                    "37",
                    r"\script\tay_nam_bac_khu\duong_mon\duong_mon\npc\tmenemy04_1\tmenemy04_1.lua",
                    "chữ Thiện",
                ));
                (
                    self.target_or_fallback(cur_world, "Quái Vô Tâm Cốc", script, "Đường Môn"),
                    format!("Thu thập 4 mảnh khăn lụa ({got}/4), còn thiếu {label}."),
                )
            }
            30 if has("42") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\duong_mon\hoa_khi_phong\npc\tmnpc09\tmnpc09.lua",
                    "Đường Vân (Hỏa Khí Phòng)",
                    25,
                    "Hỏa Khí Phòng (Đường Môn)",
                ),
                "Quay về Hỏa Khí Phòng giao Hỏa Khí Phổ cho Đường Vân.".into(),
            ),
            30 if has("98") => (
                self.target_or_fallback(cur_world, 
                    "Rương Hỏa Khí Phổ (Bạch Vân Động)",
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\bach_van_dong_me_cung\obj\tmobj02.lua",
                    "Bạch Vân Động (Thanh Thành Sơn)",
                ),
                "Đã có chìa khóa! Mở rương trong Bạch Vân Động lấy Hỏa Khí Phổ (0/1).".into(),
            ),
            30 if step >= 30 => (
                self.target_or_fallback(cur_world, 
                    "Phỉ Tiểu Đầu Mục (Bạch Vân Động)",
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\bach_van_dong_me_cung\npc\tmenemy06_2\tmenemy06_2.lua",
                    "Bạch Vân Động (Thanh Thành Sơn)",
                ),
                "Trong Bạch Vân Động đánh Phỉ Tiểu Đầu Mục lấy chìa khóa mở rương (0/1).".into(),
            ),
            30 => (
                self.target_or_fallback(cur_world, 
                    "Cuồng Sa Đầu Mục (Bạch Vân Động)",
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\bach_van_dong_me_cung\npc\tmenemy06_1\tmenemy06_1.lua",
                    "Bạch Vân Động (Thanh Thành Sơn)",
                ),
                "Đến Bạch Vân Động (Thanh Thành Sơn) đánh bại Đại Đầu Mục Cuồng Sa.".into(),
            ),
            40 if step >= 80 => back("phục mệnh Đường Dã"),
            40 if step >= 60 => {
                let mats = [
                    ("43", r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_6\tmenemy07_6.lua", "Da cóc"),
                    ("44", r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_7\tmenemy07_7.lua", "Gan rắn"),
                    ("45", r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_8\tmenemy07_8.lua", "Vỏ anh túc"),
                    ("46", r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_9\tmenemy07_9.lua", "Đuôi bò cạp"),
                    ("47", r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_10\tmenemy07_10.lua", "Đầu Thiên Tàm"),
                ];
                let got = mats.iter().filter(|(id, ..)| has(id)).count();
                if got == mats.len() {
                    (
                        self.npc_or_fallback(
                            cur_world,
                            r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmnpc11\tmnpc11.lua",
                            "Cảnh Tử Kỳ",
                            21,
                            "Cảnh Tử Kỳ — Thanh Thành Sơn",
                        ),
                        "Đã đủ 5 dược liệu! Giao cho Cảnh Tử Kỳ tại phía tây Thanh Thành Sơn.".into(),
                    )
                } else {
                    let (_, script, name) = mats.iter().find(|(id, ..)| !has(id)).copied().unwrap();
                    (
                        self.target_or_fallback(cur_world, name, script, "Thanh Thành Sơn"),
                        format!("Đánh quái tại Thanh Thành Sơn tìm dược liệu cho Cảnh Tử Kỳ ({got}/5), thiếu {name}."),
                    )
                }
            }
            40 if step >= 40 => back("xin phương thuốc cứu con gái Cảnh Tử Kỳ"),
            40 => {
                const PETS: [(i32, &str); 5] = [
                    (1, r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_1\tmenemy07_1.lua"),
                    (2, r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_2\tmenemy07_2.lua"),
                    (4, r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_3\tmenemy07_3.lua"),
                    (8, r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_4\tmenemy07_4.lua"),
                    (16, r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmenemy07_5\tmenemy07_5.lua"),
                ];
                let mask = stats.task_temps.get(&4).copied().unwrap_or(0) & 0b1_1111;
                if mask == 31 {
                    (
                        self.npc_or_fallback(
                            cur_world,
                            r"\script\tay_nam_bac_khu\thanh_thanh_son\thanh_thanh_son\npc\tmnpc11\tmnpc11.lua",
                            "Cảnh Tử Kỳ",
                            21,
                            "Cảnh Tử Kỳ — Thanh Thành Sơn",
                        ),
                        "Đã hạ đủ 5 con gia súc! Gặp Cảnh Tử Kỳ tại phía tây Thanh Thành Sơn."
                            .into(),
                    )
                } else {
                    let killed = mask.count_ones();
                    let remaining: Vec<&str> = PETS
                        .iter()
                        .filter(|(bit, _)| mask & bit == 0)
                        .map(|(_, s)| *s)
                        .collect();
                    (
                        self.multi_target_or_fallback(
                            cur_world,
                            "Gia súc của Cảnh Tử Kỳ",
                            &remaining,
                            "Thanh Thành Sơn",
                        ),
                        format!("Đến Thanh Thành Sơn đánh bại 5 gia súc của Cảnh Tử Kỳ ({killed}/5) trước khi nói chuyện với ông."),
                    )
                }
            }
            50 if has("48") => back("giao Ám Khí Phổ"),
            50 if step >= 80 => (
                self.target_or_fallback(cur_world, 
                    "Kẻ địch (Hưởng Thủy Động)",
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\huong_thuy_dong_me_cung\npc\tmenemy08_3\tmenemy08_3.lua",
                    "Hưởng Thủy Động (Thanh Thành Sơn)",
                ),
                "Đánh bại kẻ địch trong Hưởng Thủy Động lấy lại Ám Khí Phổ (0/1).".into(),
            ),
            50 if step >= 60 => (
                self.target_or_fallback(cur_world, 
                    "Đường Hòa (Hưởng Thủy Động)",
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\huong_thuy_dong_me_cung\npc\tmenemy08_1\tmenemy08_1.lua",
                    "Hưởng Thủy Động (Thanh Thành Sơn)",
                ),
                "Đến Hưởng Thủy Động (Thanh Thành Sơn) đánh bại Đường Hòa.".into(),
            ),
            50 if step >= 40 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\giang_tan_thon\chuc_nang_npc\tmnpc13\tmnpc13.lua",
                    "Đường Nguyên (Giang Tân Thôn)",
                    20,
                    "Đường Nguyên — Giang Tân Thôn",
                ),
                "Đến Giang Tân Thôn tìm Đường Nguyên hỏi tung tích Đường Hòa.".into(),
            ),
            50 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\duong_mon\nghi_su_dai_sanh\npc\tmnpc06\tmnpc06.lua",
                    "Đường Nhất Trần",
                    25,
                    "Nghị Sự Đại Sảnh (Đường Môn)",
                ),
                "Vào Nghị Sự Đại Sảnh gặp Đường Nhất Trần hỏi manh mối Ám Khí Phổ.".into(),
            ),
            60 if has("49") => back("giao Thất Tinh Tuyệt Mệnh Kiếm để xuất sư"),
            60 if step >= 60 || has("100") => (
                self.target_or_fallback(cur_world, 
                    "Rương báu (Trúc Tơ Động 3)",
                    r"\script\tay_nam_bac_khu\duong_mon\truc_to_dong_tang_3\obj\tmobj03.lua",
                    "Trúc Tơ Động tầng 3",
                ),
                "Xuống Trúc Tơ Động tầng 3 đánh vỡ rương lấy Thất Tinh Tuyệt Mệnh Kiếm (0/1).".into(),
            ),
            60 if step >= 40 || has("99") => (
                self.target_or_fallback(cur_world, 
                    "Trúc Tơ Động tầng 2",
                    r"\script\tay_nam_bac_khu\duong_mon\truc_to_dong_tang_2\npc\tmenemy09_2\tmenemy09_2.lua",
                    "Trúc Tơ Động tầng 2",
                ),
                "Đánh bại kẻ địch ở Trúc Tơ Động tầng 2 lấy chìa khóa xuống tầng 3 (0/1).".into(),
            ),
            _ => (
                self.target_or_fallback(cur_world, 
                    "Trúc Tơ Động tầng 1",
                    r"\script\tay_nam_bac_khu\duong_mon\truc_to_dong_tang_1\npc\tmenemy09_1\tmenemy09_1.lua",
                    "Trúc Tơ Động tầng 1",
                ),
                "Vào Trúc Tơ Động tầng 1 đánh đầu lĩnh lấy chìa khóa xuống tầng 2 (0/1).".into(),
            ),
        }
    }

    /// Next step of Nga Mi quests (task 1).
    fn emei_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        let step = stats.tasks.get(&1).copied().unwrap_or(0) - tier_lv * 256;
        let has = |id: &str| quest_item_total(stats, id) >= 1;
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if step >= 80 => back("kể lại lời nhắn cho Diệu Ẩn"),
            10 if step >= 70 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\nga_my_phai\nga_my_phai\npc\emnpc11\emnpc11.lua",
                    "Tướng công Diệu Ẩn",
                    13,
                    "Chân núi Nga Mi",
                ),
                "Đem gương đồng hoàn chỉnh giao cho tướng công của Diệu Ẩn.".into(),
            ),
            10 if has("20") => back("đưa gương đồng hoàn chỉnh cho Diệu Ẩn"),
            10 if has("118") || step >= 60 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--thiet_tuong_pho_lao_ban_doi_thoai.lua",
                    "Thợ rèn Thành Đô",
                    11,
                    "Thợ rèn — Thành Đô",
                ),
                "Giao Lượng Ngân Khoáng cho Thợ rèn Thành Đô sửa gương đồng.".into(),
            ),
            10 if step >= 40 => (
                self.target_or_fallback(cur_world, 
                    "Lượng Ngân Khoáng",
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\dia_do_obj\emobj01.lua",
                    "Khu rừng phía tây Thành Đô",
                ),
                "Tìm một miếng Lượng Ngân Khoáng trong rừng phía tây Thành Đô (0/1).".into(),
            ),
            10 if has("19") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--thiet_tuong_pho_lao_ban_doi_thoai.lua",
                    "Thợ rèn Thành Đô",
                    11,
                    "Thợ rèn — Thành Đô",
                ),
                "Mang hai mảnh gương đồng đến Thợ rèn Thành Đô nhờ vá lại.".into(),
            ),
            10 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\nga_my_phai\nga_my_phai\npc\emnpc11\emnpc11.lua",
                    "Tướng công Diệu Ẩn",
                    13,
                    "Chân núi Nga Mi",
                ),
                "Tìm tướng công của Diệu Ẩn dưới chân núi lấy nửa gương đồng còn lại.".into(),
            ),
            20 if step >= 80 => back("báo đã thu phục Mãnh Hổ Vương"),
            20 => {
                let killed = (step - 50).clamp(0, 3);
                (
                    self.target_or_fallback(cur_world, 
                        "Bạch Hổ Tinh (Mãnh Hổ Động)",
                        r"\script\tay_nam_bac_khu\nga_my_phai\manh_ho_dong_huyet_me_cung\npc\emenemy02\emenemy02.lua",
                        "Mãnh Hổ Động (Nga Mi Sơn)",
                    ),
                    format!("Vào Mãnh Hổ Động sau núi đánh bại Bạch Hổ Tinh 3 lần liên tiếp ({killed}/3)."),
                )
            }
            30 if has("120") => back("giao Hỏa Hồ"),
            30 if !has("119") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tap_hoa_diem_lao_ban_doi_thoai.lua",
                    "Tiệm Tạp Hóa Thành Đô",
                    11,
                    "Tiệm Tạp Hóa — Thành Đô",
                ),
                "Mua đùi gà tại Tiệm Tạp Hóa Thành Đô (0/1) để dụ Hỏa Hồ.".into(),
            ),
            30 => (
                self.target_or_fallback(cur_world, 
                    "Rắn mối (Hồ cá sấu)",
                    r"\script\tay_nam_bac_khu\nga_my_phai\nga_my_phai\npc\emenemy03\emenemy03.lua",
                    "Hậu sơn Nga Mi",
                ),
                "Đến hồ cá sấu hậu sơn Nga Mi đánh rắn mối tìm Hỏa Hồ (0/1).".into(),
            ),
            40 if step >= 80 && has("22") => back("giao khúc phổ Bách Điểu Triều Phụng"),
            40 if step >= 80 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\than_tien_dong_me_cung\npc\emnpc12\emnpc12.lua",
                    "Cao nhân ẩn cư (Thần Tiên Động)",
                    21,
                    "Cao nhân ẩn cư — Thần Tiên Động (Thanh Thành Sơn)",
                ),
                "Làm mất khúc phổ: quay lại cao nhân trong Thần Tiên Động xin lại Bách Điểu Triều Phụng."
                    .into(),
            ),
            40 if step >= 60 && has("21") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\than_tien_dong_me_cung\npc\emnpc12\emnpc12.lua",
                    "Cao nhân ẩn cư (Thần Tiên Động)",
                    21,
                    "Cao nhân ẩn cư — Thần Tiên Động (Thanh Thành Sơn)",
                ),
                "Đem Phù Dung Cẩm Kê Đồ đến cao nhân trong Thần Tiên Động đổi Bách Điểu Triều Phụng."
                    .into(),
            ),
            40 if step >= 60 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tieu_cuc_lao_ban_doi_thoai.lua",
                    "Chủ Tiêu Cục (Thành Đô)",
                    11,
                    "Tiêu Cục — Thành Đô",
                ),
                "Làm mất Phù Dung Cẩm Kê Đồ: quay lại Chủ Tiêu Cục Thành Đô xin lại.".into(),
            ),
            40 if step >= 50 => {
                if has("166") && has("167") && has("168") {
                    (
                        self.npc_or_fallback(
                            cur_world,
                            r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tieu_cuc_lao_ban_doi_thoai.lua",
                            "Chủ Tiêu Cục (Thành Đô)",
                            11,
                            "Tiêu Cục — Thành Đô",
                        ),
                        "Đã đủ 3 tín vật! Đổi lấy Phù Dung Cẩm Kê Đồ tại Tiêu Cục Thành Đô.".into(),
                    )
                } else if !has("166") {
                    if !has("63") {
                        (
                            self.npc_or_fallback(
                                cur_world,
                                r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tap_hoa_diem_lao_ban_doi_thoai.lua",
                                "Tiệm Tạp Hóa Thành Đô",
                                11,
                                "Tiệm Tạp Hóa — Thành Đô",
                            ),
                            "Mua Ngân Trâm tại Tiệm Tạp Hóa Thành Đô để đổi Linh Xạ Hương Nang."
                                .into(),
                        )
                    } else {
                        (
                            self.npc_or_fallback(
                                cur_world,
                                r"\script\tay_nam_bac_khu\thanh_do\thanh_do\lo_nhan_npc\tay_nam_bac_khu-thanh_do_phu-lo_nhan_14_tiet_tieu_muoi_doi_thoai.lua",
                                "Tiết Tiểu Muội (Thành Đô)",
                                11,
                                "Tiết Tiểu Muội — Thành Đô",
                            ),
                            "Đem Ngân Trâm đổi Linh Xạ Hương Nang ở chỗ Tiết Tiểu Muội.".into(),
                        )
                    }
                } else if !has("167") {
                    (
                        self.npc_or_fallback(
                            cur_world,
                            r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tin_tuong_tu_tu_van_phap_su_doi_thoai.lua",
                            "Từ Vân Pháp Sư (Thành Đô)",
                            11,
                            "Tín Tướng Tự — Thành Đô",
                        ),
                        "Đến Tín Tướng Tự Thành Đô gặp Từ Vân Pháp Sư nhận Ưng Tình Hộ Thân Phù."
                            .into(),
                    )
                } else {
                    (
                        self.npc_or_fallback(
                            cur_world,
                            r"\script\tay_nam_bac_khu\thanh_do\thanh_do\lo_nhan_npc\tay_nam_bac_khu-thanh_do_phu-lo_nhan_16_tan_vien_ngoai_doi_thoai.lua",
                            "Tân Viên Ngoại (Thành Đô)",
                            11,
                            "Tân Viên Ngoại — Thành Đô",
                        ),
                        "Gặp Tân Viên Ngoại tại Thành Đô nhận Bích Tỷ Giới Chỉ.".into(),
                    )
                }
            }
            40 if step >= 40 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tieu_cuc_lao_ban_doi_thoai.lua",
                    "Chủ Tiêu Cục (Thành Đô)",
                    11,
                    "Tiêu Cục — Thành Đô",
                ),
                "Đến Tiêu Cục Thành Đô hỏi mua bức Phù Dung Cẩm Kê Đồ.".into(),
            ),
            40 if step >= 20 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\than_tien_dong_me_cung\npc\emnpc12\emnpc12.lua",
                    "Cao nhân ẩn cư (Thần Tiên Động)",
                    21,
                    "Cao nhân ẩn cư — Thần Tiên Động (Thanh Thành Sơn)",
                ),
                "Đã đánh bại linh thú! Gặp cao nhân ẩn cư trong Thần Tiên Động hỏi mượn khúc phổ."
                    .into(),
            ),
            40 => (
                self.target_or_fallback(cur_world, 
                    "Linh thú (Thần Tiên Động)",
                    r"\script\tay_nam_bac_khu\thanh_thanh_son\than_tien_dong_me_cung\npc\emenemy04\emenemy04.lua",
                    "Thần Tiên Động (Thanh Thành Sơn)",
                ),
                "Vào Thần Tiên Động (Thanh Thành Sơn) đánh bại linh thú của cao nhân ẩn cư.".into(),
            ),
            50 if step >= 80 => back("báo đã cứu Từ Hải và trao Kim Cang Kinh"),
            50 if !has("23") => back("xin lại Kim Cang Kinh (làm mất)"),
            50 if step >= 60 => (
                self.target_or_fallback(cur_world, 
                    "Phản Tăng đầu mục (Địa đạo Tín Tướng Tự)",
                    r"\script\tay_nam_bac_khu\thanh_do\tin_tuong_tu_hau_vien_dia_dao\npc\emenemy05\emenemy05.lua",
                    "Địa đạo hậu viện Tín Tướng Tự",
                ),
                "Xuống địa đạo hậu viện Tín Tướng Tự đánh Phản Tăng đầu mục cứu Từ Hải lấy kinh (0/1)."
                    .into(),
            ),
            50 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_nam_bac_khu\thanh_do\thanh_do\chuc_nang_npc\tay_nam_bac_khu-thanh_do_phu--tin_tuong_tu_tu_van_phap_su_doi_thoai.lua",
                    "Từ Vân Pháp Sư (Thành Đô)",
                    11,
                    "Tín Tướng Tự — Thành Đô",
                ),
                "Đến Tín Tướng Tự Thành Đô hỏi Từ Vân Pháp Sư tung tích Từ Hải đại sư.".into(),
            ),
            60 if has("24") => back("giao Yên Ngọc Chỉ Hoàn để xuất sư"),
            _ => (
                self.target_or_fallback(cur_world, 
                    "Phản đồ Thanh Hòa (Trường Giang Nguyên Đầu)",
                    r"\script\tay_nam_bac_khu\truong_giang_nguyen_dau\truong_giang_nguyen_dau\npc\emenemy06\emenemy06.lua",
                    "Trường Giang Nguyên Đầu",
                ),
                "Đến Trường Giang Nguyên Đầu đánh bại phản đồ Thanh Hòa lấy Yên Ngọc Chỉ Hoàn (0/1)."
                    .into(),
            ),
        }
    }

    /// Next step of Cái Bang quests (task 8).
    fn gaibang_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        let step = stats.tasks.get(&8).copied().unwrap_or(0) - tier_lv * 256;
        let has = |id: &str| quest_item_total(stats, id) >= 1;
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if ["76", "77", "78", "79", "80"].iter().all(|id| has(id)) => {
                back("giao đủ 5 loại mỹ tửu")
            }
            10 if !["77", "78", "79", "80"].iter().all(|id| has(id)) => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_nam_khu\duong_chau\npc\duong_chau_tuu_lau_lao_ban_doi_thoai.lua",
                    "Chủ Tửu Lầu Dương Châu",
                    80,
                    "Tửu Lầu — Dương Châu",
                ),
                "Đến tửu lầu Dương Châu lấy 4 loại rượu: Kim Lăng Xuân, Bách Hoa Xuân, Kinh Hoa Lộ, Song Câu Đại Khúc."
                    .into(),
            ),
            10 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_nam_khu\duong_chau\npc\duong_chau_lo_nhan_tuy_ban_tien.lua",
                    "Túy Bán Tiên (Dương Châu)",
                    80,
                    "Túy Bán Tiên — Dương Châu",
                ),
                "Gặp Túy Bán Tiên tại Dương Châu xin rượu Huệ Tuyền (0/1).".into(),
            ),
            20 if step >= 20 => back("báo đã giáo huấn Mạnh Viễn Tài"),
            20 if step >= 10 => (
                self.target_or_fallback(cur_world, 
                    "Mạnh Viễn Tài",
                    r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\chien_dau_manh_vien_tai.lua",
                    "Cái Bang",
                ),
                "Đánh bại Mạnh Viễn Tài tại Cái Bang để giáo huấn.".into(),
            ),
            20 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_nam_khu\cai_bang\cai_bang\npc\lo_nhan_cai_bang_de_tu_1.lua",
                    "Đệ tử Cái Bang",
                    115,
                    "Cái Bang",
                ),
                "Gặp đệ tử Cái Bang nhận chỉ dẫn giáo huấn Mạnh Viễn Tài.".into(),
            ),
            30 if has("81") => back("giao văn thư của Triệu Đà Chủ"),
            30 if step >= 30 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_nam_khu\duong_chau\npc\duong_chau_lo_nhan_cai_bang_trieu_da_chu.lua",
                    "Triệu Đà Chủ (Dương Châu)",
                    80,
                    "Triệu Đà Chủ — Dương Châu",
                ),
                "Quay lại Dương Châu báo tin cho Triệu Đà Chủ nhận văn thư.".into(),
            ),
            30 if step >= 20 => (
                self.target_or_fallback(cur_world, 
                    "Quân Kim (Thục Cương Sơn)",
                    r"\script\trung_nguyen_nam_khu\thuc_cuong_son\thuc_cuong_son\npc\chien_dau_gbl30_kim_binh.lua",
                    "Thục Cương Sơn",
                ),
                "Lên Thục Cương Sơn đánh quân Kim mai phục cứu đệ tử Cái Bang.".into(),
            ),
            30 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_nam_khu\duong_chau\npc\duong_chau_lo_nhan_cai_bang_trieu_da_chu.lua",
                    "Triệu Đà Chủ (Dương Châu)",
                    80,
                    "Triệu Đà Chủ — Dương Châu",
                ),
                "Đến Dương Châu gặp Triệu Đà Chủ hỏi nguyên nhân giao danh sách trễ.".into(),
            ),
            40 if step >= 30 => back("báo đã bảo vệ an toàn Trương Tuấn"),
            40 if step >= 20 && has("236") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_nam_khu\duong_chau\npc\duong_chau_lo_nhan_truong_tuan.lua",
                    "Trương Tuấn (Dương Châu)",
                    80,
                    "Trương Tuấn — Dương Châu",
                ),
                "Mang bức Thích Sát Mật Hàm giao cho Trương Tuấn tại Dương Châu.".into(),
            ),
            40 if step >= 20 => back("xin lại Thích Sát Mật Hàm (làm mất)"),
            40 if has("236") => {
                back("báo đã lấy được Thích Sát Mật Hàm trước khi đi gặp Trương Tuấn")
            }
            40 => (
                self.target_or_fallback(cur_world, 
                    "Sát thủ Kim (Long Cung Động)",
                    r"\script\giang_nam_khu\la_tieu_son\long_cung_dong_me_cung\npc\chien_dau_gbl40_kim_quoc_lat_khach.lua",
                    "Long Cung Động (La Tiêu Sơn)",
                ),
                "Vào Long Cung Động (La Tiêu Sơn) đánh sát thủ Kim lấy mật hàm (0/1).".into(),
            ),
            50 if step >= 60 => {
                back("báo đã giao Địa đồ Trung Nguyên cho Trương Tuấn trình Hoàng Thượng")
            }
            50 if step >= 50 && has("199") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\lam_an\npc\lo_nhan_truong_tuan.lua",
                    "Trương Tuấn (Lâm An)",
                    176,
                    "Trương Tuấn — Lâm An",
                ),
                "Giao lại Địa đồ Trung Nguyên cho Trương Tuấn tại Lâm An.".into(),
            ),
            50 if step >= 50 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\ngu_hoa_vien_son_dong\npc\lo_nhan_tao_cong_cong.lua",
                    "Tào Công Công",
                    178,
                    "Tào Công Công — Sơn động Ngự Hoa Viên (Lâm An)",
                ),
                "Đoạt lại Địa đồ Trung Nguyên từ Tào Công Công trong Sơn động Ngự Hoa Viên.".into(),
            ),
            50 if step >= 40 && matches!(cur_world, 177 | 178) => (
                self.target_or_fallback(cur_world, 
                    "Vệ sĩ Hoàng cung (Ngự Hoa Viên)",
                    r"\script\giang_nam_khu\lam_an\ngu_hoa_vien_son_dong\npc\chien_dau_hoang_cung_ve_si.lua",
                    "Sơn động Ngự Hoa Viên (Lâm An)",
                ),
                "Đánh bại vệ sĩ Hoàng cung trong Sơn động Ngự Hoa Viên để đoạt lại địa đồ.".into(),
            ),
            50 if step >= 40 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\lam_an\npc\lo_nhan_tieu_thai_giam.lua",
                    "Tiểu Thái Giám (Lâm An)",
                    176,
                    "Tiểu Thái Giám — Lâm An",
                ),
                "Nhờ Tiểu Thái Giám tại Lâm An lẻn vào Hoàng cung đánh Vệ sĩ.".into(),
            ),
            50 if step >= 30 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\lam_an\npc\lo_nhan_truong_tuan.lua",
                    "Trương Tuấn (Lâm An)",
                    176,
                    "Trương Tuấn — Lâm An",
                ),
                "Quay lại gặp Trương Tuấn tại Lâm An báo việc bị Tào Công Công lừa.".into(),
            ),
            50 if step >= 20 && !has("199") => back("xin lại Địa đồ Trung Nguyên (làm mất)"),
            50 if step >= 20 && !has("139") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\lam_an\npc\lo_nhan_truong_tuan.lua",
                    "Trương Tuấn (Lâm An)",
                    176,
                    "Trương Tuấn — Lâm An",
                ),
                "Gặp Trương Tuấn tại Lâm An xin lệnh bài vào Hoàng cung.".into(),
            ),
            50 if step >= 20 && matches!(cur_world, 177 | 178) => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\ngu_hoa_vien_son_dong\npc\lo_nhan_tao_cong_cong.lua",
                    "Tào Công Công",
                    178,
                    "Tào Công Công — Sơn động Ngự Hoa Viên (Lâm An)",
                ),
                "Giao Địa đồ Trung Nguyên cho Tào Công Công trong Sơn động Ngự Hoa Viên.".into(),
            ),
            50 if step >= 20 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\lam_an\npc\chuc_nang_hoang_cung_ve_binh.lua",
                    "Hoàng Cung Vệ Binh (Lâm An)",
                    176,
                    "Hoàng Cung Vệ Binh — Lâm An",
                ),
                "Đưa lệnh bài cho Hoàng Cung Vệ Binh tại Lâm An để vào Hoàng cung.".into(),
            ),
            50 if !has("199") => back("xin lại Địa đồ Trung Nguyên (làm mất)"),
            50 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\giang_nam_khu\lam_an\lam_an\npc\chuc_nang_hoang_cung_ve_binh.lua",
                    "Hoàng Cung Vệ Binh (Lâm An)",
                    176,
                    "Hoàng Cung Vệ Binh — Lâm An",
                ),
                "Đến Lâm An gặp Hoàng Cung Vệ Binh xin vào Hoàng cung dâng Địa đồ Trung Nguyên."
                    .into(),
            ),
            60 if ["200", "201", "205", "206", "207", "208", "209", "210", "211"]
                .iter()
                .all(|id| has(id)) =>
            {
                back("giao đủ 9 túi vải để xuất sư")
            }
            _ => {
                let got = ["200", "201", "205", "206", "207", "208", "209", "210", "211"]
                    .iter()
                    .filter(|id| has(id))
                    .count();
                let (label, script, hint) = if !has("201") || !has("211") {
                    if !has("203") {
                        (
                            "Đầu mục (Mật động tầng 1)",
                            r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_1\npc\chien_dau_gbl60_dau_muc.lua",
                            "Đánh đầu mục tầng 1 mật động lấy chìa khóa",
                        )
                    } else {
                        (
                            "Bảo rương 1 (Mật động tầng 1)",
                            r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_1\obj\dia_do_gbl60_bao_tuong_1.lua",
                            "Mở bảo rương tầng 1 lấy túi vải",
                        )
                    }
                } else if !has("208") {
                    (
                        "Bảo rương 2 (Mật động tầng 2)",
                        r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_2\obj\dia_do_gbl60_bao_tuong_2.lua",
                        "Mở bảo rương tầng 2 lấy túi vải thứ 3",
                    )
                } else if !has("209") || !has("210") {
                    (
                        "Bảo rương 3 (Mật động tầng 4)",
                        r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_4\obj\dia_do_gbl60_bao_tuong_3.lua",
                        "Mở bảo rương 3 ở tầng 4 lấy túi vải",
                    )
                } else if !has("206") || !has("207") {
                    if !has("204") {
                        (
                            "Đầu mục 2 (Mật động tầng 4)",
                            r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_4\npc\chien_dau_gbl60_dau_muc_2.lua",
                            "Đánh đầu mục tầng 4 lấy chìa khóa",
                        )
                    } else {
                        (
                            "Bảo rương 4 (Mật động tầng 4)",
                            r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_4\obj\dia_do_gbl60_bao_tuong_4.lua",
                            "Mở bảo rương 4 ở tầng 4 lấy túi vải",
                        )
                    }
                } else if !has("202") {
                    (
                        "Đầu mục 3 (Mật động tầng 5)",
                        r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_5\npc\chien_dau_gbl60_dau_muc_3.lua",
                        "Đánh đầu mục tầng 5 lấy chìa khóa",
                    )
                } else {
                    (
                        "Bảo rương 5 (Mật động tầng 5)",
                        r"\script\trung_nguyen_nam_khu\cai_bang\dia_ha_me_cung_tang_5\obj\dia_do_gbl60_bao_tuong_5.lua",
                        "Mở bảo rương tầng 5 lấy túi vải còn lại",
                    )
                };
                (
                    self.target_or_fallback(cur_world, label, script, "Mật động Cái Bang"),
                    format!("{hint} ({got}/9 túi vải)."),
                )
            }
        }
    }

    /// Next step of Thiên Nhẫn Giáo quests (task 4).
    fn tianren_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        let step = stats.tasks.get(&4).copied().unwrap_or(0) - tier_lv * 256;
        let has = |id: &str| quest_item_total(stats, id) >= 1;
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if ["51", "52", "53", "54", "55", "56", "57"]
                .iter()
                .filter(|id| has(id))
                .count() >= 3 =>
            {
                back("giao 3 mảnh Thất Sát Lệnh Bài")
            }
            10 => {
                let shards = [
                    ("51", r"\script\trung_nguyen_bac_khu\thien_nhan_giao\that_sat_dong_me_cung\npc\trenemy02_1\trenemy02_1.lua"),
                    ("52", r"\script\trung_nguyen_bac_khu\thien_nhan_giao\that_sat_dong_me_cung\npc\trenemy02_2\trenemy02_2.lua"),
                    ("53", r"\script\trung_nguyen_bac_khu\thien_nhan_giao\that_sat_dong_me_cung\npc\trenemy02_3\trenemy02_3.lua"),
                    ("54", r"\script\trung_nguyen_bac_khu\thien_nhan_giao\that_sat_dong_me_cung\npc\trenemy02_4\trenemy02_4.lua"),
                    ("55", r"\script\trung_nguyen_bac_khu\thien_nhan_giao\that_sat_dong_me_cung\npc\trenemy02_5\trenemy02_5.lua"),
                    ("56", r"\script\trung_nguyen_bac_khu\thien_nhan_giao\that_sat_dong_me_cung\npc\trenemy02_6\trenemy02_6.lua"),
                    ("57", r"\script\trung_nguyen_bac_khu\thien_nhan_giao\that_sat_dong_me_cung\npc\trenemy02_7\trenemy02_7.lua"),
                ];
                let got = shards.iter().filter(|(id, _)| has(id)).count();
                let (_, script) = shards.iter().find(|(id, _)| !has(id)).copied().unwrap();
                (
                    self.target_or_fallback(cur_world, "Thất Sát Động", script, "Thất Sát Động"),
                    format!("Vào Thất Sát Động thu thập mảnh Thất Sát Lệnh Bài ({got}/3)."),
                )
            }
            20 if step >= 80 && has("58") => back("giao Nhật Nguyệt Song Luân"),
            20 if step >= 80 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_ngoai\npc\trnpc04\trnpc04.lua",
                    "Đứa bé (rừng đông)",
                    45,
                    "Ngoài Thiên Nhẫn Giáo",
                ),
                "Làm mất Nhật Nguyệt Song Luân: quay lại đứa bé ở rừng đông xin lại.".into(),
            ),
            20 if step < 30 => back("tiếp tục trả lời câu đố để nhận nhiệm vụ"),
            20 if has("125") && has("126") => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_ngoai\npc\trnpc04\trnpc04.lua",
                    "Đứa bé (rừng đông)",
                    45,
                    "Ngoài Thiên Nhẫn Giáo",
                ),
                "Trả Tiểu Hoàng cẩu và Tiểu Khôi la cho đứa bé đổi Nhật Nguyệt Song Luân.".into(),
            ),
            20 if step >= 50 && !has("125") => (
                self.target_or_fallback(cur_world, 
                    "Tiểu Hoàng cẩu",
                    r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_ngoai\obj\trobj05\trobj05.lua",
                    "Ngoài Thiên Nhẫn Giáo",
                ),
                "Tìm Tiểu Hoàng cẩu đi lạc gần quảng trường Thiên Nhẫn Giáo (0/1).".into(),
            ),
            20 if step >= 50 => (
                self.target_or_fallback(cur_world, 
                    "Tiểu Khôi la",
                    r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_ngoai\obj\trobj06\trobj06.lua",
                    "Ngoài Thiên Nhẫn Giáo",
                ),
                "Tìm Tiểu Khôi la đi lạc gần quảng trường Thiên Nhẫn Giáo (0/1).".into(),
            ),
            20 => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_ngoai\npc\trnpc04\trnpc04.lua",
                    "Đứa bé (rừng đông)",
                    45,
                    "Ngoài Thiên Nhẫn Giáo",
                ),
                "Tìm đứa bé ở khu rừng phía đông quảng trường Thiên Nhẫn Giáo.".into(),
            ),
            30 if ["59", "60", "61", "62"].iter().all(|id| has(id)) => {
                back("giao đủ 4 viên Bảo Thạch")
            }
            30 => {
                let gems = [
                    ("59", r"\script\tay_bac_nam_khu\tan_lang\tan_thuy_hoang_lang_dia_ha_tang_1\npc\trenemy03_1\trenemy03_1.lua", "Bảo Thạch Cáp Huyết Hồng (1)"),
                    ("60", r"\script\tay_bac_nam_khu\tan_lang\tan_thuy_hoang_lang_dia_ha_tang_1\npc\trenemy03_2\trenemy03_2.lua", "Bảo Thạch Cáp Huyết Hồng (2)"),
                    ("61", r"\script\tay_bac_nam_khu\tan_lang\tan_thuy_hoang_lang_dia_ha_tang_1\npc\trenemy03_3\trenemy03_3.lua", "Bảo Thạch Tổ Mẫu Lục"),
                    ("62", r"\script\tay_bac_nam_khu\tan_lang\tan_lang\npc\trnpc06\trnpc06.lua", "Bảo Thạch Vân Mộng Tử"),
                ];
                let got = gems.iter().filter(|(id, ..)| has(id)).count();
                let (id, script, name) = gems.iter().find(|(id, ..)| !has(id)).copied().unwrap();
                let loc = if id == "62" {
                    self.npc_or_fallback(cur_world, script, "Nông dân (Tần Lăng)", 7, "Ngoài Tần Lăng")
                } else {
                    self.target_or_fallback(cur_world, name, script, "Tần Thủy Hoàng Lăng tầng 1")
                };
                (
                    loc,
                    format!("Thu thập đủ 4 viên Bảo Thạch ({got}/4), còn thiếu {name}."),
                )
            }
            40 if has("159") => back("giao mật thư gửi cho Tống quốc"),
            40 => (
                self.target_or_fallback(cur_world, 
                    "Tỏa Vân Động (tên họ Liêu)",
                    r"\script\tay_bac_nam_khu\kiem_cac_tay_bac\toa_van_dong_me_cung\npc\trenemy04_2\trenemy04_2.lua",
                    "Tỏa Vân Động (Kiếm Các Tây Bắc)",
                ),
                "Vào Tỏa Vân Động (Kiếm Các Tây Bắc) đánh tên họ Liêu đoạt mật thư (0/1).".into(),
            ),
            50 if step >= 50 => back("báo đã cứu Phụng Hấp Như"),
            50 => {
                let floors = [
                    (1, "160", r"\script\trung_nguyen_bac_khu\bien_kinh\thiet_thap_me_cung_1\npc\trenemy05_1\trenemy05_1.lua", r"\script\trung_nguyen_bac_khu\bien_kinh\thiet_thap_me_cung_1\obj\trobj01.lua", "Thiết Tháp tầng 1"),
                    (2, "161", r"\script\trung_nguyen_bac_khu\bien_kinh\thiet_thap_me_cung_2\npc\trenemy05_2\trenemy05_2.lua", r"\script\trung_nguyen_bac_khu\bien_kinh\thiet_thap_me_cung_2\obj\trobj02.lua", "Thiết Tháp tầng 2"),
                    (4, "162", r"\script\trung_nguyen_bac_khu\bien_kinh\thiet_thap_me_cung_3\npc\trenemy05_3\trenemy05_3.lua", r"\script\trung_nguyen_bac_khu\bien_kinh\thiet_thap_me_cung_3\obj\trobj03.lua", "Thiết Tháp tầng 3"),
                ];
                let mask50 = stats.tasks.get(&21).copied().unwrap_or(0) & 0b111;
                let done = mask50.count_ones();
                let Some((_, key_id, mob_s, obj_s, label)) = floors
                    .iter()
                    .find(|(bit, ..)| mask50 & bit == 0)
                    .copied()
                else {
                    return back("báo đã cứu Phụng Hấp Như");
                };
                if has(key_id) {
                    (
                        self.target_or_fallback(cur_world, label, obj_s, label),
                        format!("Dùng chìa khóa mở cơ quan tại {label} ({done}/3)."),
                    )
                } else {
                    (
                        self.target_or_fallback(cur_world, label, mob_s, label),
                        format!("Đánh vệ binh tại {label} lấy chìa khóa mở cơ quan cứu Phụng Hấp Như ({done}/3)."),
                    )
                }
            }
            60 if has("132") => back("giao Thiên Nhẫn Thánh Thư để xuất sư"),
            60 if step >= 70 => {
                if !has("102") {
                    (
                        self.target_or_fallback(cur_world, 
                            "Độc Yết Vương (Thánh Động 2)",
                            r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_thanh_dong_2\npc\trenemy06_5\trenemy06_5.lua",
                            "Thiên Nhẫn Thánh Động 2",
                        ),
                        "Xuống Thánh Động 2 đánh bại Độc Yết Vương lấy chìa khóa rương báu (0/1)."
                            .into(),
                    )
                } else {
                    (
                        self.target_or_fallback(cur_world, 
                            "Rương báu (Thánh Động 2)",
                            r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_thanh_dong_2\obj\trobj04.lua",
                            "Thiên Nhẫn Thánh Động 2",
                        ),
                        "Mở rương báu ở Thánh Động 2 lấy Thiên Nhẫn Thánh Thư (0/1).".into(),
                    )
                }
            }
            60 if step >= 50 => {
                const GUARDS: [(i32, &str); 4] = [
                    (1, r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_thanh_dong_1\npc\trenemy06_1\trenemy06_1.lua"),
                    (2, r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_thanh_dong_1\npc\trenemy06_2\trenemy06_2.lua"),
                    (4, r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_thanh_dong_1\npc\trenemy06_3\trenemy06_3.lua"),
                    (8, r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_thanh_dong_1\npc\trenemy06_4\trenemy06_4.lua"),
                ];
                let mask60 = stats.tasks.get(&28).copied().unwrap_or(0) & 0b1111;
                if mask60 == 15 {
                    (
                        self.target_or_fallback(
                            cur_world,
                            "Cửa vào Thánh Động 2",
                            r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_thanh_dong_2\npc\trenemy06_5\trenemy06_5.lua",
                            "Thiên Nhẫn Thánh Động 2",
                        ),
                        "Đã đủ 4 câu khẩu quyết (4/4)! Qua cửa từ Thánh Động 1 xuống Thiên Nhẫn Thánh Động 2."
                            .into(),
                    )
                } else {
                    let got = mask60.count_ones();
                    let remaining: Vec<&str> = GUARDS
                        .iter()
                        .filter(|(bit, _)| mask60 & bit == 0)
                        .map(|(_, s)| *s)
                        .collect();
                    (
                        self.multi_target_or_fallback(
                            cur_world,
                            "Thánh Động 1",
                            &remaining,
                            "Thiên Nhẫn Thánh Động 1",
                        ),
                        format!("Vào Thiên Nhẫn Thánh Động 1 đánh bại 4 thủ vệ lấy đủ 4 câu khẩu quyết xuống tầng 2 ({got}/4)."),
                    )
                }
            }
            _ => {
                let daggers = [
                    ("127", r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_thiet_tuong_1_doi_thoai.lua", "Khúc Thiết Tượng (Biện Kinh)", "Yểm Nhật"),
                    ("128", r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_12_ton_tu_tai_doi_thoai.lua", "Tôn Tú Tài (Biện Kinh)", "Đoạn Thủy"),
                    ("129", r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_do_do_1_doi_thoai.lua", "Sòng bạc (Biện Kinh)", "Đoản kiếm sòng bạc"),
                    ("130", r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_14_dong_mai_doi_thoai.lua", "Đông Mai (Biện Kinh)", "Khứ Tà"),
                    ("131", r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_16_khat_cai_doi_thoai.lua", "Ăn mày (Tướng Quốc Tự)", "Diệt Hồn"),
                ];
                let got = daggers.iter().filter(|(id, ..)| has(id)).count();
                if got == daggers.len() {
                    back("báo đã đủ 5 đoản kiếm để vào Thánh Động")
                } else {
                    let (id, script, npc, name) =
                        daggers.iter().find(|(id, ..)| !has(id)).copied().unwrap();
                    let progress = stats.tasks.get(&28).copied().unwrap_or(0);
                    if id == "127" && ((progress & 255 == 1 && has("63")) || (progress & 255 == 2 && !has("64"))) {
                        return (
                            self.npc_or_fallback(cur_world, r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_13_truong_qua_phu_doi_thoai.lua", "Trương quả phụ", 37, "Trương quả phụ — Biện Kinh"),
                            "Gặp Trương quả phụ đổi Ngân trâm lấy Hương nang.".into(),
                        );
                    }
                    if id == "130" && (progress >> 16) & 255 == 2 {
                        return (
                            self.npc_or_fallback(cur_world, r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_3_tieu_hai_doi_thoai.lua", "Tiểu Hải", 37, "Tiểu Hải — Biện Kinh"),
                            "Gặp Tiểu Hải theo lời Đông Mai.".into(),
                        );
                    }
                    (
                        self.npc_or_fallback(cur_world, script, npc, 37, npc),
                        format!("Tìm đủ 5 thanh đoản kiếm tại Biện Kinh ({got}/5), thiếu {name}."),
                    )
                }
            }
        }
    }

    /// Next step of Côn Lôn quests (task 9).
    fn kunlun_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        let step = stats.tasks.get(&9).copied().unwrap_or(0) - tier_lv * 256;
        let count = |id: &str| quest_item_total(stats, id);
        let has = |id: &str| count(id) >= 1;
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if ["112", "113", "114", "115", "116"].iter().all(|id| has(id)) => {
                back("giao đủ 5 vị thuốc")
            }
            10 => {
                let got = ["112", "113", "114", "115", "116"]
                    .iter()
                    .filter(|id| has(id))
                    .count();
                (
                    self.target_or_fallback(cur_world, 
                        "Dược Vương Cốc",
                        r"\script\tay_bac_bac_khu\duoc_vuong_coc\duoc_vuong_coc\npc\chien_dau_kll10_dong_vat.lua",
                        "Dược Vương Cốc",
                    ),
                    format!("Đánh quái tại Dược Vương Cốc tìm đủ 5 vị thuốc cho Tiểu Hàn ({got}/5)."),
                )
            }
            20 if has("7") => back("giao xương đầu lạc đà"),
            20 => (
                self.target_or_fallback(cur_world, 
                    "Thổ phỉ (Dược Vương Động 1)",
                    r"\script\tay_bac_bac_khu\duoc_vuong_coc\duoc_vuong_dong_tang_1\npc\chien_dau_kll20_tho_phi.lua",
                    "Dược Vương Động tầng 1",
                ),
                "Vào Dược Vương Động tầng 1 đánh thổ phỉ lấy xương đầu lạc đà (0/1).".into(),
            ),
            30 if count("111") >= 3 => back("giao 3 viên Dạ Minh Châu"),
            30 => (
                self.target_or_fallback(cur_world, 
                    "Tuyết Báo Động tầng 1",
                    r"\script\tay_bac_bac_khu\duoc_vuong_coc\tuyet_bao_dong_tang_1\npc\chien_dau_kll30_tuyet_bao.lua",
                    "Tuyết Báo Động tầng 1",
                ),
                format!(
                    "Vào Tuyết Báo Động tầng 1 đánh tuyết báo lấy 3 viên Dạ Minh Châu ({}/3).",
                    count("111")
                ),
            ),
            40 if has("9") => back("giao Huyết Hồn Thần Kiếm"),
            40 if has("212") => (
                self.target_or_fallback(cur_world, 
                    "Bảo rương (Kiến Tính Phong)",
                    r"\script\tay_bac_bac_khu\con_lon_phai\kien_tinh_phong_son_dong\obj\kiem_thap_kll40_bao_tuong.lua",
                    "Sơn động Kiến Tính Phong",
                ),
                "Đã có chìa khóa! Mở bảo rương trong sơn động Kiến Tính Phong lấy Huyết Hồn Thần Kiếm (0/1)."
                    .into(),
            ),
            40 if step >= 20 => (
                self.target_or_fallback(cur_world, 
                    "Sơn tặc thủ lĩnh (Kiến Tính Phong)",
                    r"\script\tay_bac_bac_khu\con_lon_phai\kien_tinh_phong_son_dong\npc\chien_dau_kll40_son_tac_thu_linh.lua",
                    "Sơn động Kiến Tính Phong",
                ),
                "Đánh bại sơn tặc thủ lĩnh lấy chìa khóa mở bảo rương (0/1).".into(),
            ),
            40 => (
                self.target_or_fallback(cur_world, 
                    "Sơn tặc tiểu đầu mục (Kiến Tính Phong)",
                    r"\script\tay_bac_bac_khu\con_lon_phai\kien_tinh_phong_son_dong\npc\chien_dau_kll40_son_tac_tieu_dau_muc.lua",
                    "Sơn động Kiến Tính Phong",
                ),
                "Vào sơn động Kiến Tính Phong đánh sơn tặc tiểu đầu mục.".into(),
            ),
            50 if has("10") => back("giao nắm tóc Băng Huyệt Quái Nhân"),
            50 if step >= 127 => (
                self.target_or_fallback(cur_world, 
                    "Băng Huyệt Quái Nhân",
                    r"\script\tay_bac_bac_khu\con_lon_phai\bang_huyet_son_dong\npc\chien_dau_kll50_bang_huyet_quai_nhan.lua",
                    "Băng Huyệt Sơn Động",
                ),
                "Đánh bại Băng Huyệt Quái Nhân lấy nắm tóc làm bằng chứng (0/1).".into(),
            ),
            50 => {
                const YETIS: [(i32, &str); 5] = [
                    (1, r"\script\tay_bac_bac_khu\con_lon_phai\bang_huyet_son_dong\npc\chien_dau_kll50_dai_tuyet_quai_01.lua"),
                    (2, r"\script\tay_bac_bac_khu\con_lon_phai\bang_huyet_son_dong\npc\chien_dau_kll50_dai_tuyet_quai_02.lua"),
                    (4, r"\script\tay_bac_bac_khu\con_lon_phai\bang_huyet_son_dong\npc\chien_dau_kll50_dai_tuyet_quai_03.lua"),
                    (8, r"\script\tay_bac_bac_khu\con_lon_phai\bang_huyet_son_dong\npc\chien_dau_kll50_dai_tuyet_quai_04.lua"),
                    (16, r"\script\tay_bac_bac_khu\con_lon_phai\bang_huyet_son_dong\npc\chien_dau_kll50_dai_tuyet_quai_05.lua"),
                ];
                let mask = (step - 64).max(0) & 0b1_1111;
                let killed = mask.count_ones();
                let remaining: Vec<&str> = YETIS
                    .iter()
                    .filter(|(bit, _)| mask & bit == 0)
                    .map(|(_, s)| *s)
                    .collect();
                (
                    self.multi_target_or_fallback(
                        cur_world,
                        "Đại Tuyết Quái (Băng Huyệt)",
                        &remaining,
                        "Băng Huyệt Sơn Động",
                    ),
                    format!("Vào Băng Huyệt Sơn Động đánh đủ 5 Đại Tuyết Quái ({killed}/5) tìm chỗ ẩn náu của quái nhân."),
                )
            }
            60 if has("16") => back("giao Ngũ Sắc Thạch để xuất sư"),
            60 if ["11", "12", "13", "14", "15"].iter().all(|id| has(id)) => (
                self.target_or_fallback(cur_world, 
                    "Bảo rương (Lưu Tiên Động 6)",
                    r"\script\tay_bac_bac_khu\hoang_ha_nguyen_dau\luu_tien_dong_tang_6\obj\kiem_thap_kll60_bao_tuong.lua",
                    "Lưu Tiên Động tầng 6",
                ),
                "Đã đủ 5 chìa khóa! Mở bảo rương ở Lưu Tiên Động tầng 6 lấy Ngũ Sắc Thạch (0/1)."
                    .into(),
            ),
            60 if step >= 20 => {
                let keys = [
                    ("11", r"\script\tay_bac_bac_khu\hoang_ha_nguyen_dau\luu_tien_dong_tang_1\npc\chien_dau_kll60_trung_nguyen_son_tac_thu_linh.lua", "Lưu Tiên Động tầng 1", "Phục Hy tỏa"),
                    ("12", r"\script\tay_bac_bac_khu\hoang_ha_nguyen_dau\luu_tien_dong_tang_2\npc\chien_dau_kll60_tay_nam_son_tac_thu_linh.lua", "Lưu Tiên Động tầng 2", "khóa Viêm Đế"),
                    ("13", r"\script\tay_bac_bac_khu\hoang_ha_nguyen_dau\luu_tien_dong_tang_3\npc\chien_dau_kll60_giang_nam_son_tac_thu_linh.lua", "Lưu Tiên Động tầng 3", "khóa Thiếu Ngô"),
                    ("14", r"\script\tay_bac_bac_khu\hoang_ha_nguyen_dau\luu_tien_dong_tang_4\npc\chien_dau_kll60_tay_bac_son_tac_thu_linh.lua", "Lưu Tiên Động tầng 4", "chìa khóa tầng 4"),
                    ("15", r"\script\tay_bac_bac_khu\hoang_ha_nguyen_dau\luu_tien_dong_tang_5\npc\chien_dau_kll60_son_tac_thu_linh.lua", "Lưu Tiên Động tầng 5", "khóa Chuyên Húc"),
                ];
                let got = keys.iter().filter(|(id, ..)| has(id)).count();
                let (_, script, floor, key_name) =
                    keys.iter().find(|(id, ..)| !has(id)).copied().unwrap();
                (
                    self.target_or_fallback(cur_world, floor, script, floor),
                    format!("Đánh sơn tặc thủ lĩnh tại {floor} lấy {key_name} ({got}/5 chìa khóa)."),
                )
            }
            _ => (
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_bac_bac_khu\hoang_ha_nguyen_dau\hoang_ha_nguyen_dau\npc\lo_nhan_kll60_lao_gia.lua",
                    "Lão giả (Hoàng Hà Nguyên Đầu)",
                    122,
                    "Hoàng Hà Nguyên Đầu",
                ),
                "Đến Hoàng Hà Nguyên Đầu gặp lão giả nghe chỉ dẫn vào Lưu Tiên Động tìm 5 chìa khóa."
                    .into(),
            ),
        }
    }

    /// Next step of the Thúy Yên quest in progress (task 6).
    fn cuiyan_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        const SECT: &str = r"\script\tay_nam_nam_khu\thuy_yen_mon";
        const DALI: &str = r"\script\tay_nam_nam_khu\dai_ly_phu";
        const DIANCANG: &str = r"\script\tay_nam_nam_khu\diem_thuong_son";
        let step = stats.tasks.get(&6).copied().unwrap_or(0) - tier_lv * 256;
        let has = |id: &str| id.parse::<u16>().map(|d| stats.quest_item_count(d)).unwrap_or(0);
        let at = |label: &str, base: &str, rel: &str, fallback: &str| {
            let place = self.format_script_targets(cur_world, &format!("{base}{rel}"), 6);
            format!("{label}: {}", place.unwrap_or_else(|| fallback.to_string()))
        };
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));

        match tier_lv {
            10 if has("0") >= 1 => back("giao Thúy Vũ Trâm"),
            10 => (
                at("Hồng Hồ", SECT, r"\thuy_yen_mon\npc\chien_dau_cyl10_hong_ho.lua", "Thúy Yên môn"),
                "Đánh Hồng Hồ ở khu rừng nhỏ phía đông nam để tìm Thúy Vũ Trâm (0/1).".into(),
            ),
            20 if has("1") >= 10 => back("nộp 10 Hoa Đại Mạn Đà La và giải độc"),
            20 => (
                at("Hoa Đại Mạn Đà La", SECT, r"\thuy_yen_mon\obj\kiem_thap_cyl20_dai_man_da_la_hoa.lua", "Thúy Yên môn"),
                format!(
                    "Hái đủ 10 Hoa Đại Mạn Đà La ({}/10). Hoa có độc: từ bông đầu tiên, quá 2 giờ mà chưa về giải độc thì sẽ chết và mất hết hoa.",
                    has("1")
                ),
            ),
            30 if step < 20 => (
                at("Đoàn Hoa Nông", DALI, r"\dai_ly_phu\npc\lo_nhan_doan_hoa_nong.lua", "Đại Lý"),
                "Đến Đại Lý hỏi Đoàn Hoa Nông cách trồng Vũ Y Nghê Thường.".into(),
            ),
            30 if step < 30 => (
                at("Thổ Phỉ", DIANCANG, r"\tho_phi_me_cung\npc\chien_dau_cyl30_tho_phi.lua", "Thổ Phỉ động"),
                "Từ Đại Lý lên Điểm Thương sơn, vào Thổ Phỉ động đánh Thổ Phỉ cứu cháu gái Đoàn Hoa Nông.".into(),
            ),
            30 if step < 40 => (
                at("Đoàn Hoa Nông", DALI, r"\dai_ly_phu\npc\lo_nhan_doan_hoa_nong.lua", "Đại Lý"),
                "Đã cứu được cháu gái, quay lại Đại Lý gặp Đoàn Hoa Nông hỏi bí quyết trồng hoa.".into(),
            ),
            30 if has("2") < 1 => (
                at("Thuyền Gia", DALI, r"\dai_ly_phu\npc\lo_nhan_thuyen_gia.lua", "Đại Lý"),
                "Mua Cá Ngân Tuyết của Thuyền Gia ở Nhĩ Hải (1000 lượng) (0/1).".into(),
            ),
            30 if has("3") < 1 => (
                at("Bích Thường Phụng Điệp", DALI, r"\dai_ly_phu\obj\kiem_thap_cyl30_bich_thuong_phuong_diep.lua", "Đại Lý"),
                "Bắt Bích Thường Phụng Điệp bên suối Hồ Điệp ở Đại Lý (0/1).".into(),
            ),
            30 if has("4") < 1 => (
                at("Giun đất đỏ", DALI, r"\dai_ly_phu\obj\kiem_thap_cyl30_hong_khau_dan.lua", "Đại Lý"),
                "Tìm giun đất đỏ gần Vân Nông đình ở Đại Lý (0/1).".into(),
            ),
            30 => back("giao Cá Ngân Tuyết, Bích Thường Phụng Điệp và giun đất đỏ"),
            40 if step < 20 => (
                at("Tay chân Ác Bá", DALI, r"\ac_ba_gia_dia_dao\npc\chien_dau_cyl40_ac_ba_da_thu.lua", "Ác Bá địa đạo"),
                "Vào Ác Bá địa đạo trong thành Đại Lý, đánh tay chân Ác Bá để cứu các thiếu nữ.".into(),
            ),
            40 if step >= 30 => back("báo đã cứu các thiếu nữ"),
            40 if has("197") < 1 => (
                at("Bảo tiêu Ác Bá", DIANCANG, r"\diem_thuong_son_dong_tang_1\npc\chien_dau_cyl40_ac_ba_bao_tieu.lua", "Điểm Thương động tầng 1"),
                "Từ Điểm Thương sơn vào Điểm Thương động tầng 1, đánh bảo tiêu lấy Đồng Thược Thi (0/1).".into(),
            ),
            40 if has("196") < 1 => (
                at("Hộ viện Ác Bá", DIANCANG, r"\diem_thuong_son_dong_tang_2\npc\chien_dau_cyl40_ac_ba_ho_vien.lua", "Điểm Thương động tầng 2"),
                "Xuống Điểm Thương động tầng 2, đánh hộ viện lấy Thiết Thược Thi (0/1).".into(),
            ),
            40 if has("198") < 1 => (
                at("Tay chân Ác Bá", DIANCANG, r"\diem_thuong_son_dong_tang_3\npc\chien_dau_cyl40_ac_ba_da_thu.lua", "Điểm Thương động tầng 3"),
                "Xuống Điểm Thương động tầng 3, đánh tay chân Ác Bá lấy Ngân Thược Thi (0/1).".into(),
            ),
            40 => (
                at("Cơ quan", DIANCANG, r"\diem_thuong_son_dong_tang_3\obj\dia_do_cyl40_co_quan.lua", "Điểm Thương động tầng 3"),
                "Đã đủ 3 chìa khóa, mở cơ quan ở Điểm Thương động tầng 3 để cứu các thiếu nữ.".into(),
            ),
            50 if step >= 50 => back("báo đã tìm lại Vũ Đồng Quan Âm"),
            50 if step < 32 || has("5") >= 1 => (
                at("Hư Viên Phương Trượng", DALI, r"\dai_ly_phu\npc\lo_nhan_sung_thanh_tu_hu_vien_phuong_truong.lua", "Đại Lý"),
                if step < 32 {
                    "Đến Sùng Thánh tự ở Đại Lý gặp Hư Viên Phương Trượng.".into()
                } else {
                    "Trả Vũ Đồng Quan Âm cho Hư Viên Phương Trượng ở Sùng Thánh tự.".into()
                },
            ),
            50 => {
                // Bits 1, 2 and 3 of task 6 mark the defeated thief of each floor.
                let left = [(1, "01"), (2, "02"), (4, "03")]
                    .into_iter()
                    .enumerate()
                    .find(|(_, (bit, _))| (step - 32) & bit == 0);
                let (floor, (_, no)) = left.unwrap_or((0, (1, "01")));
                let floor = floor + 1;
                (
                    at(
                        "Đạo Bảo Tặc",
                        DALI,
                        &format!(r"\thien_tam_thap_tang_{floor}\npc\chien_dau_cyl50_dao_bao_tac_{no}.lua"),
                        &format!("Thiên Tầm tháp tầng {floor}"),
                    ),
                    format!("Vào Thiên Tầm tháp ở Đại Lý, đánh Đạo Bảo Tặc ở cả 3 tầng ({}/3).", (step - 32).count_ones()),
                )
            }
            _ if step >= 30 => {
                let master = r"\script\tay_nam_nam_khu\thuy_yen_mon\chu_phong\npc\lo_nhan_doan_ham_yen.lua";
                let loc = self.by_script.get(&norm_script(master));
                (
                    loc.map(|l| self.format_npc_location(154, l, "Môn Chủ Doãn Hàm Yên", Some(154)))
                        .unwrap_or_else(|| "Môn Chủ Doãn Hàm Yên".into()),
                    "Gặp Môn Chủ Doãn Hàm Yên giao thư để xuất sư.".into(),
                )
            }
            _ if step >= 20 => back("kể lại chân tướng"),
            _ if has("237") >= 1 => (
                at("Vô Danh Lão Nhân", SECT, r"\cam_dia_me_cung\npc\lo_nhan_cyl60_vo_danh_lao_gia.lua", "Mê cung cấm địa"),
                "Đã có khăn thêu, gặp Vô Danh Lão Nhân trong Mê cung cấm địa.".into(),
            ),
            _ => (
                at("Thảo Khấu", SECT, r"\cam_dia_me_cung\npc\chien_dau_cyl60_thao_khau.lua", "Mê cung cấm địa"),
                "Vào Mê cung cấm địa gần Ngọc Nữ hồ, đánh Thảo Khấu lấy khăn thêu (0/1). Chưa có khăn thì đừng gặp Vô Danh Lão Nhân: ông sẽ giết bạn.".into(),
            ),
        }
    }

    /// Thúy Yên quests outside task 6 `10*256..70*256`: registered disciple,
    /// return to the sect, and level 90 (task 126).
    fn push_cuiyan_side_quests(&self, cur_world: i32, stats: &CharacterStats, entries: &mut Vec<QuestEntry>) {
        let task = |id: i32| stats.tasks.get(&(id as _)).copied().unwrap_or(0);
        let at = |rel: &str, name: &str| {
            self.by_script
                .get(&norm_script(&format!(r"\script\tay_nam_nam_khu{rel}")))
                .map(|l| self.format_npc_location(cur_world, l, name, Some(154)))
                .unwrap_or_else(|| name.to_string())
        };
        let gate_in = || at(r"\thuy_yen_mon\thuy_yen_mon\npc\lo_nhan_thuy_yen_mon_de_tu_01.lua", "Thúy Yên môn đệ tử (cổng vào Hoa Khôi trận)");
        let master = || at(r"\thuy_yen_mon\chu_phong\npc\lo_nhan_doan_ham_yen.lua", "Môn Chủ Doãn Hàm Yên");
        let duan = || at(r"\dai_ly_phu\dai_ly_phu\npc\lo_nhan_doan_tu_thanh.lua", "Đoàn Tư Thành");
        let li = || at(r"\thuy_yen_mon\thuy_yen_mon\npc\lo_nhan_ly_thu_thuy.lua", "Lệ Thu Thủy");
        let mut push = |status, title: &str, location: String, desc: &str| {
            entries.push(QuestEntry { status, title: title.into(), location, desc: desc.into() });
        };

        let sect = task(6);
        let graduate = sect >= 70 * 256 && sect != 75 * 256;
        let registered = (task(36) >> 8) & 0xff;
        let member = stats.faction == "cuiyan";
        let love = task(126);

        if registered == 10 {
            let title = "Ký danh đệ tử Thúy Yên Môn";
            if stats.quest_item_count(106) >= 1 {
                let loc = at(r"\thuy_yen_mon\thuy_yen_mon\npc\lo_nhan_thuy_yen_mon_de_tu_02.lua", "Thúy Yên môn đệ tử (lối ra Hoa Khôi trận)");
                push("active", title, loc, "Giao Tình Hoa cho đệ tử Thúy Yên môn ở lối ra Hoa Khôi trận.");
            } else {
                push("active", title, gate_in(), "Vào Hoa Khôi trận đánh đệ tử Thúy Yên môn lấy Tình Hoa (0/1).");
            }
        }

        if stats.camp == 4 && stats.level >= 60 && sect == 70 * 256 && love < 10 {
            push("ready", "Trùng phản Thúy Yên Môn", master(), "Gặp Doãn Hàm Yên xin về lại môn phái, cần 5 vạn lượng.");
        } else if stats.camp == 4 && (sect == 70 * 256 + 10 || sect == 70 * 256 + 20) {
            push("active", "Trùng phản Thúy Yên Môn", master(), "Mang 5 vạn lượng đến gặp Doãn Hàm Yên để về lại môn phái.");
        }

        let title = "Nhiệm vụ Thúy Yên Môn cấp 90";
        match love {
            0..=9 if graduate && stats.level >= 90 => {
                if member {
                    push("locked", title, master(), "Đang ở trong môn phái. Gặp Doãn Hàm Yên xin hạ sơn trước khi nhận nhiệm vụ.");
                } else if registered != 127 {
                    push("locked", title, gate_in(), "Cần là Ký danh đệ tử Thúy Yên Môn: vượt Hoa Khôi trận trước.");
                } else if stats.repute() < 240 {
                    push("locked", title, duan(), "Cần danh vọng cấp 5 (240 điểm) để nhận nhiệm vụ.");
                } else {
                    push("ready", title, duan(), "Đến Đại Lý gặp Đoàn Tư Thành nhận nhiệm vụ.");
                }
            }
            10 if stats.quest_item_count(391) < 1 => {
                push("active", title, duan(), "Mất thư: gặp lại Đoàn Tư Thành ở Đại Lý để lấy thư khác.");
            }
            10 => push("active", title, li(), "Giao thư của Đoàn Tư Thành cho Lệ Thu Thủy."),
            20 => push("active", title, master(), "Gặp Doãn Hàm Yên nhờ giúp khuyên Lệ Thu Thủy."),
            30 => push("active", title, li(), "Gặp lại Lệ Thu Thủy."),
            40 => push("active", title, duan(), "Quay về Đại Lý gặp Đoàn Tư Thành. Chuẩn bị chiến đấu."),
            45 => push("active", title, duan(), "Gặp Đoàn Tư Thành và đánh bại kẻ thần bí."),
            50 => push("active", title, duan(), "Đã đánh bại kẻ thần bí, nói chuyện với Đoàn Tư Thành."),
            60 => push("active", title, li(), "Báo cho Lệ Thu Thủy rằng Đoàn Tư Thành bị thương nặng."),
            70 => push("active", title, duan(), "Quay về Đại Lý hỏi thăm Đoàn Tư Thành."),
            80 if member => push("active", title, master(), "Đang ở trong môn phái. Xin hạ sơn rồi gặp lại Doãn Hàm Yên để nhận thưởng."),
            80 => push("active", title, master(), "Gặp Doãn Hàm Yên nhận thưởng Băng Tung Vô Ảnh và Băng Tâm Tiên Tử."),
            _ => {}
        }
    }

    /// Next step of the Võ Đang quest in progress (task 5).
    fn wudang_objective(
        &self,
        cur_world: i32,
        tier_lv: i32,
        npc_vn: &str,
        return_loc: &str,
        stats: &CharacterStats,
    ) -> (String, String) {
        const SECT: &str = r"\script\trung_nguyen_nam_khu\vo_dang_phai";
        const XIANGYANG: &str = r"\script\trung_nguyen_nam_khu\tuong_duong";
        const FUNIU: &str = r"\script\trung_nguyen_nam_khu\phuc_nguu_son";
        let step = stats.tasks.get(&5).copied().unwrap_or(0) - tier_lv * 256;
        let has = |id: &str| id.parse::<u16>().map(|d| stats.quest_item_count(d)).unwrap_or(0);
        let at = |label: &str, base: &str, rel: &str, fallback: &str| {
            let place = self.format_script_targets(cur_world, &format!("{base}{rel}"), 6);
            format!("{label}: {}", place.unwrap_or_else(|| fallback.to_string()))
        };
        let back = |what: &str| (return_loc.to_string(), format!("Quay về gặp {npc_vn} {what}."));
        let grocer = || at("Chủ Tạp hóa", XIANGYANG, r"\tuong_duong\npc\tuong_duong_tap_hoa_diem_lao_ban_doi_thoai.lua", "Tương Dương");
        let zhou = || at("Chu Vân Tuyền", SECT, r"\vo_dang_phai\npc\wdnpc06\wdnpc06.lua", "Võ Đang Sơn");
        let master = || {
            let script = format!(r"{SECT}\tu_tieu_dai_dien\npc\wdnpc02\wdnpc02.lua");
            let name = "Chưởng Môn Đạo Nhất Chân Nhân";
            self.by_script
                .get(&norm_script(&script))
                .map(|l| self.format_npc_location(81, l, name, Some(81)))
                .unwrap_or_else(|| name.into())
        };

        match tier_lv {
            10 if step < 50 => (
                at("Diệp Tiếp Mỹ", SECT, r"\vo_dang_phai\npc\wdnpc03\wdnpc03.lua", "Võ Đang Sơn"),
                "Gặp Diệp Tiếp Mỹ ở hồ Thanh Thủy học Đạo Đức Kinh.".into(),
            ),
            10 => back("trả lời 3 câu hỏi về Đạo Đức Kinh"),
            20 if step < 40 && has("66") >= 1 => back("báo đạo bào đã bị sói cắn rách"),
            20 if step < 40 => (
                at("Sói đỏ", SECT, r"\hoa_lang_dong_me_cung\npc\wdenemy02_1\wdenemy02_1.lua", "Hỏa Lang động"),
                "Vào Hỏa Lang động ở hậu sơn, đánh sói đỏ tìm Thiên Tàm Đạo Bào (0/1).".into(),
            ),
            20 if step < 50 && has("66") < 1 => back("để lấy lại đạo bào rách"),
            20 if step < 50 => (grocer(), "Đem đạo bào rách đến Tương Dương nhờ Chủ Tạp hóa vá.".into()),
            20 if step < 80 && has("67") < 1 => (
                at("Sói hoang", SECT, r"\hoa_lang_dong_me_cung\npc\wdenemy02_2\wdenemy02_2.lua", "Hỏa Lang động"),
                "Trở lại Hỏa Lang động đánh sói hoang, cứu con trai Chủ Tạp hóa và lấy Thiên Tàm (0/1).".into(),
            ),
            20 if step < 80 || has("68") < 1 => (
                grocer(),
                "Gặp Chủ Tạp hóa Tương Dương nhận Thiên Tàm Đạo Bào đã vá.".into(),
            ),
            20 => back("giao Thiên Tàm Đạo Bào đã vá"),
            30 if step >= 50 => back("để nhận lại nhiệm vụ, vì đã hết giờ"),
            30 if has("133") >= 5 => back("nộp 5 cây Họa Mi thảo trước khi hết giờ"),
            30 => (
                at("Quái giữ Họa Mi thảo", FUNIU, r"\phuc_nguu_son_dong\npc\wdenemy03\wdenemy03.lua", "Phục Ngưu Sơn Đông"),
                format!(
                    "Từ Tương Dương sang Phục Ngưu Sơn Đông, đánh quái lấy 5 cây Họa Mi thảo ({}/5). Còn {} phút.",
                    has("133"),
                    stats.timer_rest_frames / (18 * 60)
                ),
            ),
            40 if step < 60 && has("163") < 1 => (zhou(), "Mất thư: gặp lại Chu Vân Tuyền để lấy thư khác.".into()),
            40 if step < 40 => {
                // Bits 1..5 of temporary task 16 mark the defeated tigers.
                let done = stats.task_temps.get(&16).copied().unwrap_or(0);
                let left = (1..=5).find(|i| (done >> (i - 1)) & 1 == 0).unwrap_or(1);
                (
                    at(
                        "Bạch Ngọc Hổ",
                        FUNIU,
                        &format!(r"\ke_quan_dong_me_cung\npc\wdenemy04_{left}\wdenemy04_{left}.lua"),
                        "Kê Quán động",
                    ),
                    format!(
                        "Từ Phục Ngưu Sơn Đông vào Kê Quán động, đánh cả 5 con Bạch Ngọc Hổ của Nhuận Nương ({}/5).",
                        (done & 31).count_ones()
                    ),
                )
            }
            40 if step < 60 => (
                at("Nhuận Nương", FUNIU, r"\ke_quan_dong_me_cung\npc\wdnpc07\wdnpc07.lua", "Kê Quán động"),
                "Đã thắng 5 con Bạch Ngọc Hổ, giao thư của chưởng môn cho Nhuận Nương.".into(),
            ),
            40 if step < 80 && has("164") < 1 => (
                at("Quái Kê Quán động", FUNIU, r"\ke_quan_dong_me_cung\npc\wdenemy04_6\wdenemy04_6.lua", "Kê Quán động"),
                "Đánh quái trong Kê Quán động tìm hồi thư của Nhuận Nương (0/1).".into(),
            ),
            40 if step < 80 => (zhou(), "Mang hồi thư của Nhuận Nương về gặp Chu Vân Tuyền.".into()),
            40 if has("164") < 1 => (zhou(), "Để quên hồi thư: gặp lại Chu Vân Tuyền để lấy.".into()),
            40 => (master(), "Giao hồi thư của Nhuận Nương cho Đạo Nhất Chân Nhân.".into()),
            50 if step < 50 => (
                at("Thổ phỉ Thiết Các", r"\script\trung_nguyen_bac_khu\phuc_nguu_son", r"\thien_tam_dong_me_cung\npc\wdenemy05\wdenemy05.lua", "Thiên Tâm động"),
                "Đi qua Kê Quán động hoặc Phục Ngưu Sơn Tây vào Thiên Tâm động, đánh thổ phỉ lấy lại 1 vạn lượng.".into(),
            ),
            50 if step < 80 => (
                at("Đặng gia tẩu", XIANGYANG, r"\tuong_duong\npc\tuong_duong_lo_nhan_8_dang_gia_tau_tu_doi_thoai.lua", "Tương Dương"),
                "Đem 1 vạn lượng tặng Đặng gia tẩu ở phía bắc thành Tương Dương.".into(),
            ),
            50 => back("báo đã đem bạc cho dân nghèo"),
            _ => self.wudang_graduation(cur_world, stats, master()),
        }
    }

    /// The three chests of the Võ Đang graduation quest. Each one has its own errand,
    /// and its progress is one byte of task 17.
    fn wudang_graduation(&self, cur_world: i32, stats: &CharacterStats, master: String) -> (String, String) {
        const XIANGYANG: &str = r"\script\trung_nguyen_nam_khu\tuong_duong";
        let task17 = stats.tasks.get(&17).copied().unwrap_or(0);
        let has = |id: &str| id.parse::<u16>().is_ok_and(|d| stats.has_quest_item(d));
        let at = |label: &str, script: String, fallback: &str| {
            let place = self.format_script_targets(cur_world, &script, 6);
            format!("{label}: {}", place.unwrap_or_else(|| fallback.to_string()))
        };
        let chest = |n: usize| {
            at(
                &format!("Bảo rương {n}"),
                format!(r"\script\trung_nguyen_nam_khu\vo_dang_phai\vo_dang_phai\obj\wdobj0{n}.lua"),
                "Thái Tử Nham (hậu sơn Võ Đang)",
            )
        };
        let item = |list: &[(&str, &str, &str)], dir: &str, fallback: &str| {
            let done = list.iter().filter(|(id, ..)| has(id)).count();
            list.iter().find(|(id, ..)| !has(id)).map(|(_, name, file)| {
                (at(name, format!(r"{dir}\{file}.lua"), fallback), format!("({done}/{})", list.len()))
            })
        };
        let books = ["69", "70", "71"];
        let Some(n) = books.iter().position(|id| !has(id)) else {
            return (master, "Đem 3 quyển chân kinh về giao cho Đạo Nhất Chân Nhân để xuất sư.".into());
        };
        let state = (task17 >> (8 * n)) & 0xff;
        let found = format!("({}/3 chân kinh)", books.iter().filter(|id| has(id)).count());
        match (n, state) {
            (_, 0) => (chest(n + 1), format!("Lên Thái Tử Nham ở hậu sơn đọc lá bùa trên Bảo rương {} {found}.", n + 1)),
            (0, 2) => (
                at("Chủ Dược điếm", format!(r"{XIANGYANG}\tuong_duong\npc\tuong_duong_duoc_diem_lao_ban_doi_thoai.lua"), "Tương Dương"),
                format!("Hỏi Chủ Dược điếm Tương Dương cách trị bệnh dịch {found}."),
            ),
            (0, 5) => {
                let herbs = [
                    ("107", "Đương Quy", "wdobj04"),
                    ("134", "Hợp Hoan", "wdobj05"),
                    ("135", "Huyền Sâm", "wdobj06"),
                    ("136", "Phòng Kỷ", "wdobj07"),
                    ("137", "Chu Sa", "wdobj08"),
                ];
                match item(&herbs, r"\script\trung_nguyen_nam_khu\phuc_nguu_son\phuc_nguu_son_dong\obj", "Phục Ngưu Sơn Đông") {
                    Some((loc, count)) => (loc, format!("Hái đủ 5 loại dược liệu ở Phục Ngưu Sơn Đông {count}.")),
                    None => (
                        at("Chủ Dược điếm", format!(r"{XIANGYANG}\tuong_duong\npc\tuong_duong_duoc_diem_lao_ban_doi_thoai.lua"), "Tương Dương"),
                        "Giao 5 loại dược liệu cho Chủ Dược điếm Tương Dương.".into(),
                    ),
                }
            }
            (1, 2) => (
                at("Thợ rèn", format!(r"{XIANGYANG}\tuong_duong\npc\tuong_duong_thiet_tuong_doi_thoai.lua"), "Tương Dương"),
                format!("Nhờ Thợ rèn Tương Dương rèn binh khí cho quân Tống {found}."),
            ),
            (1, 5) => {
                let ores = [
                    ("138", "Từ Thiết Khoáng", "wdobj09"),
                    ("118", "Lượng Ngân Khoáng", "wdobj10"),
                    ("121", "Xích Đồng Khoáng", "wdobj11"),
                ];
                match item(&ores, &format!(r"{XIANGYANG}\tuong_duong\obj"), "Tương Dương") {
                    Some((loc, count)) => (loc, format!("Lấy đủ 3 loại khoáng thạch ở rừng tây nam Tương Dương {count}.")),
                    None => (
                        at("Thợ rèn", format!(r"{XIANGYANG}\tuong_duong\npc\tuong_duong_thiet_tuong_doi_thoai.lua"), "Tương Dương"),
                        "Giao 3 loại khoáng thạch cho Thợ rèn Tương Dương.".into(),
                    ),
                }
            }
            (2, 2) => (
                at("Tướng giữ thành", format!(r"{XIANGYANG}\tuong_duong_thanh_nha_mon_bi_dao\npc\wdenemy06\wdenemy06.lua"), "Mật đạo nha môn Tương Dương"),
                format!("Vào mật đạo phía sau nha môn Tương Dương, đánh bại tướng giữ thành {found}."),
            ),
            _ => (chest(n + 1), format!("Việc đã xong, mở Bảo rương {} ở Thái Tử Nham lấy chân kinh {found}.", n + 1)),
        }
    }

    /// Võ Đang quests outside task 5 `10*256..70*256`: registered disciple,
    /// return to the sect, and level 90 (task 129).
    fn push_wudang_side_quests(&self, cur_world: i32, stats: &CharacterStats, entries: &mut Vec<QuestEntry>) {
        let task = |id: i32| stats.tasks.get(&(id as _)).copied().unwrap_or(0);
        let at = |script: &str, name: &str| {
            self.by_script
                .get(&norm_script(script))
                .map(|l| self.format_npc_location(cur_world, l, name, Some(81)))
                .unwrap_or_else(|| name.to_string())
        };
        let qingfeng = || at(r"\script\trung_nguyen_nam_khu\vo_dang_phai\vo_dang_phai\npc\wdnpc01\wdnpc01.lua", "Tiểu đạo sĩ Thanh Phong");
        let master = || at(r"\script\trung_nguyen_nam_khu\vo_dang_phai\tu_tieu_dai_dien\npc\wdnpc02\wdnpc02.lua", "Chưởng Môn Đạo Nhất Chân Nhân");
        let zhou = || at(r"\script\trung_nguyen_nam_khu\vo_dang_phai\vo_dang_phai\npc\wdnpc06\wdnpc06.lua", "Chu Vân Tuyền");
        let li = || at(r"\script\trung_nguyen_nam_khu\vo_dang_phai\vo_dang_phai\npc\lo_nhan_ly_thien_muc.lua", "Lý Thiên Mục");
        let lei = || at(r"\script\trung_nguyen_nam_khu\phuc_nguu_son\chu_van_tuyen_cu_so\npc\chien_dau_loi_quyet.lua", "Lôi Quyết");
        let cave = || {
            let door = self.door_edges.get(&(41, 42)).map(|&(x, y)| record_vl1_coord(41, x, y));
            let name = format!("{}: cửa vào {}", self.world_label(41), self.world_label(42));
            door.map_or(name.clone(), |(x, y)| format!("{name} ({x}, {y})"))
        };
        let mut push = |status, title: &str, location: String, desc: &str| {
            entries.push(QuestEntry { status, title: title.into(), location, desc: desc.into() });
        };

        let sect = task(5);
        let graduate = sect >= 70 * 256 && sect != 75 * 256;
        let registered = task(31) & 0xff;
        let member = stats.faction == "wudang";
        let zhou_quest = task(129);

        if registered == 5 {
            let title = "Ký danh đệ tử Võ Đang";
            if stats.quest_item_count(65) >= 1 {
                push("active", title, qingfeng(), "Trả thùng gỗ cho Tiểu đạo sĩ Thanh Phong.");
            } else {
                let foe = self
                    .format_script_targets(cur_world, r"\script\trung_nguyen_nam_khu\vo_dang_phai\tinh_de_me_cung\npc\wdenemy01\wdenemy01.lua", 6)
                    .unwrap_or_else(|| "đáy giếng Ma Châm".into());
                push("active", title, format!("Quái đáy giếng: {foe}"), "Nhảy xuống giếng Ma Châm cạnh Thanh Phong, đánh quái tìm thùng gỗ (0/1).");
            }
        }

        if stats.camp == 4 && stats.level >= 60 && sect == 70 * 256 {
            push("ready", "Trùng phản Võ Đang", master(), "Gặp Đạo Nhất Chân Nhân xin về lại môn phái, cần 5 vạn lượng.");
        } else if stats.camp == 4 && (sect == 70 * 256 + 10 || sect == 70 * 256 + 20) {
            push("active", "Trùng phản Võ Đang", master(), "Mang 5 vạn lượng đến gặp Đạo Nhất Chân Nhân để về lại môn phái.");
        }

        let title = "Nhiệm vụ Võ Đang cấp 90";
        match zhou_quest {
            0..=9 if graduate && stats.level >= 90 => {
                if member {
                    push("locked", title, master(), "Đang ở trong môn phái. Gặp Đạo Nhất Chân Nhân xin hạ sơn trước khi nhận nhiệm vụ.");
                } else if registered != 127 {
                    push("locked", title, qingfeng(), "Cần là Ký danh đệ tử Võ Đang: giúp Tiểu đạo sĩ Thanh Phong tìm thùng gỗ trước.");
                } else if stats.repute() < 240 {
                    push("locked", title, li(), "Cần danh vọng cấp 5 (240 điểm) để nhận nhiệm vụ.");
                } else {
                    push("ready", title, li(), "Lên Võ Đang gặp Lý Thiên Mục nhận nhiệm vụ.");
                }
            }
            10 => push("active", title, zhou(), "Tìm Chu Vân Tuyền xin thỉnh giáo võ học."),
            20 => push("active", title, li(), "Quay lại gặp Lý Thiên Mục."),
            30 => push("active", title, zhou(), "Gặp lại Chu Vân Tuyền."),
            40 => push("active", title, li(), "Báo cho Lý Thiên Mục rằng Chu Vân Tuyền đã xuống núi."),
            50 => push("active", title, cave(), "Đến Phục Ngưu Sơn Tây, vào cửa Thiên Tâm động và chọn cứu người. Chuẩn bị chiến đấu."),
            55 if cur_world == 232 => push("active", title, lei(), "Đánh bại Lôi Quyết để cứu Chu Vân Tuyền."),
            55 => push("active", title, cave(), "Vào lại cửa Thiên Tâm động ở Phục Ngưu Sơn Tây để đánh Lôi Quyết."),
            60 if member => push("active", title, master(), "Đang ở trong môn phái. Xin hạ sơn rồi gặp Lý Thiên Mục để nhận thưởng."),
            60 => push("active", title, li(), "Gặp Lý Thiên Mục nhận thưởng Thiên Địa Vô Cực và Nhân Kiếm Hợp Nhất."),
            _ => {}
        }
    }

    fn push_tianren_side_quests(&self, cur_world: i32, stats: &CharacterStats, entries: &mut Vec<QuestEntry>) {
        let task = |id| stats.tasks.get(&id).copied().unwrap_or(0);
        let at = |script: &str, name: &str, world: i32| self.npc_or_fallback(cur_world, script, name, world, name);
        let master = || at(r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc09\trnpc09.lua", "Hoàn Nhan Hồng Liệt", 49);
        let recruiter = || at(r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_ngoai\npc\trnpc01\trnpc01.lua", "Trưởng lão Thiên Nhẫn", 45);
        let snow = || at(r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc05\trnpc05.lua", "Hoàn Nhan Tuyết Y", 49);
        let liu = || at(r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_15_luu_vien_ngoai_doi_thoai.lua", "Lưu Viên Ngoại", 37);
        let mut push = |status, title: &str, location: String, desc: &str| {
            entries.push(QuestEntry { status, title: title.into(), location, desc: desc.into() });
        };
        let registered = task(30) & 255;
        if registered == 5 {
            if stats.has_quest_item(50) {
                push("active", "Ký danh đệ tử Thiên Nhẫn", recruiter(), "Trả kiếm Vũ Vương cho người tiếp dẫn Thiên Nhẫn.");
            } else {
                push(
                    "active",
                    "Ký danh đệ tử Thiên Nhẫn",
                    self.target_or_fallback(
                        cur_world,
                        "Tiểu Khôi La (Hoa Sơn)",
                        r"\script\tay_bac_nam_khu\hoa_son\npc\trenemy01_2\trenemy01_2.lua",
                        "Hoa Sơn",
                    ),
                    "Đến Hoa Sơn tìm Tiểu Khôi La lấy kiếm Vũ Vương.",
                );
            }
        }
        let sect = task(4);
        if stats.camp == 4 && stats.last_faction == 7 {
            if sect == 70 * 256 && stats.level >= 60 && stats.series == 3 && task(8) < 5 * 256 {
                push("ready", "Trùng phản Thiên Nhẫn", master(), "Gặp Hoàn Nhan Hồng Liệt xin trở lại môn phái, cần 50.000 lượng.");
            } else if sect == 70 * 256 + 10 || sect == 70 * 256 + 20 {
                push("active", "Trùng phản Thiên Nhẫn", master(), "Giao 50.000 lượng để trở lại môn phái.");
            }
        }
        let title = "Nhiệm vụ Thiên Nhẫn cấp 90";
        let in_tianren = matches!(stats.faction.as_str(), "tianren" | "天忍教");
        match task(127) {
            0..=9 if stats.level >= 90 && (sect == 70 * 256 || registered == 127) => {
                if in_tianren {
                    push("locked", title, master(), "Xin hạ sơn trước khi nhận nhiệm vụ.");
                } else if registered != 127 {
                    push("locked", title, recruiter(), "Cần hoàn thành ký danh Thiên Nhẫn.");
                } else if stats.repute() < 240 {
                    push("locked", title, liu(), "Cần danh vọng cấp 5 (240 điểm).");
                } else if stats.camp == 0 && task(75) < 255 {
                    push("locked", title, liu(), "Cần nhập phái hoặc học Quyền Dã Cầu trước khi nhận nhiệm vụ.");
                } else {
                    push("ready", title, liu(), "Gặp Lưu Viên Ngoại nhận nhiệm vụ.");
                }
            }
            10 if !stats.has_quest_item(374) => push("active", title, liu(), "Gặp Lưu Viên Ngoại lấy lại lệnh bài."),
            10 => push("active", title, snow(), "Giao lệnh bài cho Hoàn Nhan Tuyết Y."),
            30 if stats.has_quest_item(369) => push("active", title, snow(), "Giao Đại điêu cho Hoàn Nhan Tuyết Y."),
            20 | 30 => push(
                "active",
                title,
                self.target_or_fallback(
                    cur_world,
                    "Đại điêu (Kiếm Các Tây Bắc)",
                    r"\script\tay_bac_nam_khu\kiem_cac_tay_bac\kiem_cac_tay_bac\npc\chien_dau_uworld127_dai_dieu.lua",
                    "Kiếm Các Tây Bắc",
                ),
                "Đánh Đại điêu tại Kiếm Các Tây Bắc lấy vật phẩm nhiệm vụ.",
            ),
            100 | 110 => push("active", title, liu(), "Gặp Lưu Viên Ngoại báo cáo nhận thưởng."),
            _ => {}
        }
    }

    fn push_tianwang_side_quests(&self, cur_world: i32, stats: &CharacterStats, entries: &mut Vec<QuestEntry>) {
        let task = |id| stats.tasks.get(&id).copied().unwrap_or(0);
        let at = |script, name, world, fallback| self.npc_or_fallback(cur_world, script, name, world, fallback);
        let master = || {
            at(
                r"\script\luong_ho_khu\thien_vuong_bang\tam_cung\npc\twnpc10\twnpc10.lua",
                "Dương Anh",
                62,
                "Dương Anh — Tẩm Cung",
            )
        };
        let ton = || {
            at(
                r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc01\twnpc01.lua",
                "Tôn Đạo Lĩnh",
                59,
                "Tôn Đạo Lĩnh — Thiên Vương Đảo",
            )
        };
        let wine = || {
            at(
                r"\script\luong_ho_khu\ba_lang_huyen\npc\ba_lang_huyen_tuu_diem_lao_ban_doi_thoai.lua",
                "Chủ quán rượu",
                53,
                "Chủ quán rượu — Ba Lăng Huyện",
            )
        };
        let he = || {
            at(
                r"\script\tay_nam_nam_khu\thuy_yen_mon\bach_hoa_dinh\npc\lo_nhan_ha_mo_tuyet.lua",
                "Hà Mộ Tuyết",
                155,
                "Hà Mộ Tuyết — Bách Hoa Sảnh",
            )
        };
        let yang = || {
            at(
                r"\script\luong_ho_khu\thien_vuong_bang\thien_vuong_bang\npc\twnpc03\twnpc03.lua",
                "Dương Hồ",
                59,
                "Dương Hồ — Thiên Vương Đảo",
            )
        };
        let zhang = || {
            at(
                r"\script\giang_nam_khu\lam_an\lam_an\npc\lo_nhan_truong_tieu_tuyen.lua",
                "Trương Tiểu Tuyền",
                176,
                "Trương Tiểu Tuyền — Lâm An",
            )
        };
        let qiu = || {
            at(
                r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_khau_anh.lua",
                "Khâu Anh",
                131,
                "Khâu Anh — Côn Lôn Sơn",
            )
        };
        let mut push = |status, title: &str, location: String, desc: &str| {
            entries.push(QuestEntry { status, title: title.into(), location, desc: desc.into() });
        };
        let registered = task(38) & 255;
        match registered {
            20 => push("active", "Ký danh đệ tử Thiên Vương", wine(), "Gặp chủ quán rượu Ba Lăng Huyện."),
            40 => push(
                "active",
                "Ký danh đệ tử Thiên Vương",
                self.world_label(70),
                "Hái ba vị thuốc ở Vũ Lăng Sơn rồi giao chủ quán rượu.",
            ),
            60 => {
                let desc = if stats.timer_task_id == 1 {
                    format!(
                        "Chờ đủ một giờ rồi hỏi chủ quán rượu. Còn {} giây.",
                        (stats.timer_rest_frames as u64).div_ceil(18)
                    )
                } else {
                    "Hỏi chủ quán rượu để kiểm tra thời gian ký danh.".into()
                };
                push("active", "Ký danh đệ tử Thiên Vương", wine(), &desc);
            }
            80 => {
                let loc = if stats.quest_item_count(90) > 0 { ton() } else { wine() };
                push("active", "Ký danh đệ tử Thiên Vương", loc, "Nhận Bồng Lai Xuân ở Ba Lăng rồi giao Tôn Đạo Lĩnh.");
            }
            _ => {}
        }
        let sect = task(3);
        if stats.camp == 4 && stats.last_faction == 1 {
            if sect == 70 * 256 && stats.level >= 60 {
                push(
                    "ready",
                    "Trùng phản Thiên Vương",
                    master(),
                    "Gặp Dương Anh xin trở lại môn phái, cần 50.000 lượng.",
                );
            } else if sect == 70 * 256 + 20 {
                push("active", "Trùng phản Thiên Vương", master(), "Giao 50.000 lượng cho Dương Anh.");
            }
        }
        let title = "Nhiệm vụ Thiên Vương cấp 90";
        match task(121) {
            0..=9 if stats.level >= 90 && (sect == 70 * 256 || registered == 127) => {
                if stats.faction == "tianwang" {
                    push("locked", title, master(), "Xin hạ sơn trước khi nhận nhiệm vụ.");
                } else if registered != 127 {
                    push("locked", title, ton(), "Cần ký danh đệ tử Thiên Vương trước.");
                } else if stats.repute() < 240 {
                    push("locked", title, zhang(), "Cần danh vọng cấp 5 (240 điểm).");
                } else {
                    push("ready", title, zhang(), "Gặp Trương Tiểu Tuyền nhận nhiệm vụ.");
                }
            }
            10 if !stats.has_quest_item(373) => push("active", title, zhang(), "Gặp Trương Tiểu Tuyền lấy lại kéo."),
            10 => push("active", title, he(), "Giao kéo cho Hà Mộ Tuyết nhận búi tóc."),
            20 if !stats.has_quest_item(10) => push("active", title, he(), "Gặp Hà Mộ Tuyết lấy lại búi tóc."),
            20 => push("active", title, yang(), "Gặp Dương Hồ giao búi tóc."),
            30 => push("active", title, he(), "Gặp Hà Mộ Tuyết nhận khăn thêu."),
            40 if !stats.has_quest_item(376) => push("active", title, he(), "Gặp Hà Mộ Tuyết lấy lại khăn thêu."),
            40 => push("active", title, qiu(), "Giao khăn thêu cho Khâu Anh."),
            50 => push("active", title, yang(), "Gặp Dương Hồ nhận thưởng."),
            _ => {}
        }
    }

    fn push_kunlun_side_quests(&self, cur_world: i32, stats: &CharacterStats, entries: &mut Vec<QuestEntry>) {
        let task = |id| stats.tasks.get(&id).copied().unwrap_or(0);
        let at = |script, name, world, fallback| self.npc_or_fallback(cur_world, script, name, world, fallback);
        let tong = || {
            at(
                r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_dong_tich_nhan.lua",
                "Đồng Tịch Nhan",
                131,
                "Đồng Tịch Nhan — Côn Lôn Sơn",
            )
        };
        let master = || {
            at(
                r"\script\tay_bac_bac_khu\con_lon_phai\chinh_dien\npc\lo_nhan_tuyen_co_tu.lua",
                "Tuyền Cơ Tử",
                138,
                "Tuyền Cơ Tử — Chính Điện",
            )
        };
        let elder = || {
            at(
                r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_than_tuc_lao_nhan.lua",
                "Thán Tức Lão Nhân",
                131,
                "Thán Tức Lão Nhân — Côn Lôn Sơn",
            )
        };
        let mut push = |status, title: &str, location: String, desc: &str| {
            entries.push(QuestEntry { status, title: title.into(), location, desc: desc.into() });
        };
        let registered = (task(31) >> 8) & 255;
        if registered == 10 {
            let title = "Ký danh đệ tử Côn Lôn";
            if stats.quest_item_count(8) > 0 {
                push("active", title, tong(), "Giao Kim Tơ Hầu cho Đồng Tịch Nhan.");
            } else if stats.quest_item_count(117) > 0 {
                push("active", title, self.target_or_fallback(cur_world, "Kim Tơ Hầu Vương", r"\script\tay_bac_bac_khu\con_lon_phai\khoai_hoat_lam_me_cung\npc\chien_dau_klen_kim_ti_hau_vuong.lua", "Khoái Hoạt Lâm"), "Đánh Kim Tơ Hầu Vương bằng Sơn Lý Hồng (0/1).");
            } else {
                push("active", title, self.target_or_fallback(cur_world, "Sơn Lý Hồng", r"\script\tay_bac_bac_khu\con_lon_phai\khoai_hoat_lam_me_cung\obj\kiem_thap_klen_son_ly_hong.lua", "Khoái Hoạt Lâm"), "Nhặt Sơn Lý Hồng (0/1).");
            }
        } else if registered == 20 {
            push("active", "Ký danh đệ tử Côn Lôn", master(), "Gặp Tuyền Cơ Tử nhận danh phận ký danh.");
        }
        let sect = task(9);
        if stats.camp == 4 && stats.last_faction == 9 {
            if sect == 70 * 256 && stats.level >= 60 {
                push("ready", "Trùng phản Côn Lôn", master(), "Gặp Tuyền Cơ Tử xin trùng phản, cần 50.000 lượng.");
            } else if sect == 70 * 256 + 10 || sect == 70 * 256 + 20 {
                push(
                    "active",
                    "Trùng phản Côn Lôn",
                    master(),
                    "Hoàn tất trùng phản với Tuyền Cơ Tử, cần 50.000 lượng.",
                );
            }
        }
        let title = "Nhiệm vụ Côn Lôn cấp 90";
        match task(130) {
            0..=9 if stats.level >= 90 && (sect == 70 * 256 || registered == 127) => {
                if stats.faction == "kunlun" {
                    push("locked", title, master(), "Xin hạ sơn trước khi nhận nhiệm vụ.");
                } else if registered != 127 {
                    push("locked", title, tong(), "Cần ký danh đệ tử Côn Lôn trước.");
                } else if stats.repute() < 240 {
                    push("locked", title, elder(), "Cần danh vọng cấp 5 (240 điểm).");
                } else {
                    push("ready", title, elder(), "Gặp Thán Tức Lão Nhân nhận nhiệm vụ.");
                }
            }
            10 => push(
                "active",
                title,
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_thieu_ngoc_phi.lua",
                    "Thiếu Ngọc Phi",
                    131,
                    "Thiếu Ngọc Phi — Côn Lôn Sơn",
                ),
                "Nghe lén chuyện hai người trên Hậu sơn rồi báo Thán Tức Lão Nhân.",
            ),
            20 => push("active", title, elder(), "Báo Thán Tức Lão Nhân những điều đã nghe."),
            30 | 33 | 36 if cur_world != 228 => push(
                "active",
                title,
                self.npc_or_fallback(
                    cur_world,
                    r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_phai\npc\lo_nhan_thieu_ngoc_phi.lua",
                    "Thiếu Ngọc Phi",
                    131,
                    "Thiếu Ngọc Phi — Côn Lôn Sơn",
                ),
                "Vào Hậu sơn Côn Lôn để ngăn cuộc giao đấu.",
            ),
            30 | 33 | 36 => {
                let (name, script) = if task(130) == 33 {
                    (
                        "Ngư Tố Trân",
                        r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_hau_son\npc\chien_dau_ngu_to_chan.lua",
                    )
                } else {
                    (
                        "Thiếu Ngọc Phi",
                        r"\script\tay_bac_bac_khu\con_lon_phai\con_lon_hau_son\npc\chien_dau_thieu_ngoc_phi.lua",
                    )
                };
                push(
                    "active",
                    title,
                    self.target_or_fallback(cur_world, name, script, "Hậu sơn Côn Lôn"),
                    "Ngăn cuộc giao đấu trên Hậu sơn.",
                );
            }
            40 => push("active", title, elder(), "Báo Thán Tức Lão Nhân và nhận thưởng."),
            _ => {}
        }
    }
    pub fn build_entries(&self, cur_world: i32, stats: &CharacterStats) -> Vec<QuestEntry> {
        let mut entries = Vec::new();

        // 1. Nhiệm vụ Khinh Công (Võ Sư tại Tân Thủ Thôn)
        if stats.have_magic(210) < 1 {
            let t33 = stats.tasks.get(&33).copied().unwrap_or(0);
            let master_loc = self
                .find_village_npc(cur_world, &["武师"])
                .map(|l| self.format_npc_location(cur_world, l, "Võ Sư", None))
                .unwrap_or_else(|| "Võ Sư — Ba Lăng Huyện (208, 186)".into());
            let (status, loc, desc) = match t33 {
                0 => (
                    "ready",
                    master_loc,
                    "Gặp Võ Sư tại Tân Thủ Thôn, nộp 50 lượng bạc để học Khinh Công (nhấn Space / chuột phải để nhảy).".to_string(),
                ),
                2 => {
                    let c = stats.task_temps.get(&28).copied().unwrap_or(0);
                    let target = self
                        .find_village_npc(cur_world, &["木桩"])
                        .map(|l| self.format_npc_location(cur_world, l, "Mộc Cọc", None))
                        .unwrap_or(master_loc);
                    ("active", target, format!("Đánh Mộc Cọc luyện công ({c}/50), xong quay lại gặp Võ Sư."))
                }
                4 => {
                    let c = stats.task_temps.get(&29).copied().unwrap_or(0);
                    let target = self
                        .find_village_npc(cur_world, &["沙袋"])
                        .map(|l| self.format_npc_location(cur_world, l, "Bao Cát", None))
                        .unwrap_or(master_loc);
                    ("active", target, format!("Đánh Bao Cát luyện công ({c}/50), xong quay lại gặp Võ Sư."))
                }
                6 => {
                    let c = stats.task_temps.get(&30).copied().unwrap_or(0);
                    let target = self
                        .find_village_npc(cur_world, &["木人"])
                        .map(|l| self.format_npc_location(cur_world, l, "Mộc Nhân", None))
                        .unwrap_or(master_loc);
                    ("active", target, format!("Đánh Mộc Nhân luyện công ({c}/50), xong quay lại gặp Võ Sư học Khinh Công."))
                }
                _ => ("active", master_loc, "Quay lại gặp Võ Sư để hoàn thành nhiệm vụ Khinh Công.".to_string()),
            };
            entries.push(QuestEntry {
                status,
                title: "Nhiệm vụ Khinh Công (Võ Sư)".into(),
                location: loc,
                desc,
            });
        }

        // 2. Nhập môn phái (cấp 10) hoặc Chuỗi nhiệm vụ môn phái 10x-60x
        if stats.faction.is_empty() {
            let candidates: &[(&str, &str)] = match (stats.series, stats.sex) {
                (0, _) => &[("Thiếu Lâm", "少林"), ("Thiên Vương Bang", "天王")],
                (1, _) => &[("Đường Môn", "唐门"), ("Ngũ Độc Giáo", "五毒")],
                (2, _) => &[("Nga Mi", "峨嵋"), ("Thúy Yên Môn", "翠烟")],
                (3, _) => &[("Cái Bang", "丐帮"), ("Thiên Nhẫn Giáo", "天忍")],
                _ => &[("Võ Đang", "武当"), ("Côn Lôn", "昆仑")],
            };
            let mut loc_parts = Vec::new();
            for &(label, kw) in candidates {
                if let Some(l) = self.find_village_npc(cur_world, &[kw]) {
                    let (vx, vy) = record_vl1_coord(l.world, l.x, l.y);
                    loc_parts.push(format!(
                        "{label}: {} ({vx}, {vy})",
                        self.world_label(l.world),
                    ));
                }
            }
            let location = if loc_parts.is_empty() {
                "Sứ giả môn phái tại Tân Thủ Thôn".into()
            } else {
                loc_parts.join(" · ")
            };
            let (status, desc) = if stats.level >= 10 {
                (
                    "ready",
                    "Đã đạt cấp 10! Hãy gặp Sứ giả môn phái hợp ngũ hành để bái nhập sư môn và về Tổng đàn.".into(),
                )
            } else {
                (
                    "locked",
                    format!("Đánh quái ngoài thành luyện lên cấp 10 (hiện cấp {}) rồi gặp Sứ giả môn phái nhập môn.", stats.level),
                )
            };
            entries.push(QuestEntry {
                status,
                title: "Nhập môn phái (Cấp 10)".into(),
                location,
                desc,
            });
        }

        // Dã Tẩu (seasonnpc / tasklink)
        self.push_datau_entry(cur_world, stats, &mut entries);

        // Hoàng Kim / Sơ nhập — Long Ngũ (đầy đủ từng bước Uworld1000 + mốc Uworld1001..1003)
        let u1000 = stats.tasks.get(&1000).copied().unwrap_or(0);
        let u1065 = stats.tasks.get(&1065).copied().unwrap_or(0);
        let u1001 = stats.tasks.get(&1001).copied().unwrap_or(0);
        let u1002 = stats.tasks.get(&1002).copied().unwrap_or(0);
        let u1003 = stats.tasks.get(&1003).copied().unwrap_or(0);
        let long_wu_loc = self
            .find_preferred_npc_loc(
                cur_world,
                r"\script\task\newtask\education\lo_nhan_long_ngu.lua",
                53,
            )
            .map(|l| self.format_npc_location(cur_world, l, "Long Ngũ", Some(53)))
            .unwrap_or_else(|| format!("Long Ngũ — {} (202, 198)", self.world_label(53)));
        let wushi_loc = self
            .find_village_npc(cur_world, &["武师"])
            .map(|l| self.format_npc_location(cur_world, l, "Võ Sư", None))
            .unwrap_or_else(|| "Võ Sư — Ba Lăng Huyện (208, 186)".into());
        let yaodian_loc = self
            .find_village_npc(cur_world, &["药店老板"])
            .map(|l| self.format_npc_location(cur_world, l, "Chủ Dược Điếm", None))
            .unwrap_or_else(|| "Chủ Dược Điếm — Tân Thủ Thôn".into());
        let tiejiang_loc = self
            .find_village_npc(cur_world, &["铁匠"])
            .map(|l| self.format_npc_location(cur_world, l, "Thợ Rèn", None))
            .unwrap_or_else(|| "Thợ Rèn — Tân Thủ Thôn".into());
        let zahuodian_loc = self
            .find_village_npc(cur_world, &["杂货店老板"])
            .map(|l| self.format_npc_location(cur_world, l, "Chủ Tiệm Tạp Hóa", None))
            .unwrap_or_else(|| "Chủ Tiệm Tạp Hóa — Tân Thủ Thôn".into());

        let (camp_npc_name, camp_city_world, camp_npc_script, camp_fallback_xy, camp_wlm_xy, camp_smith_xy): (
            Option<&str>,
            Option<i32>,
            Option<&str>,
            (i32, i32),
            (i32, i32),
            (i32, i32),
        ) = match stats.faction.as_str() {
            // Chính phái (NT_Camp_Zheng = 0): Thiếu Lâm, Nga Mi, Cái Bang, Võ Đang -> Ngạo Vân Tông (Phượng Tường)
            "少林派" | "shaolin" | "峨嵋派" | "emei" | "丐帮" | "gaibang" | "武当派" | "wudang" => (
                Some("Ngạo Vân Tông"),
                Some(1),
                Some(r"\script\tay_bac_nam_khu\phuong_tuong\lo_nhan_npc\passerby_aoyunzong.lua"),
                (198, 206),
                (203, 200),
                (202, 199),
            ),
            // Trung lập (NT_Camp_Zhong = 1): Thiên Vương, Đường Môn, Thúy Yên, Côn Lôn -> Liễu Nam Vân (Lâm An)
            "天王帮" | "tianwang" | "唐门" | "tangmen" | "翠烟门" | "cuiyan" | "昆仑派" | "kunlun" => (
                Some("Liễu Nam Vân"),
                Some(176),
                Some(r"\script\giang_nam_khu\lam_an\lam_an\npc\passerby_liunanyun.lua"),
                (171, 190),
                (191, 188),
                (210, 201),
            ),
            // Tà phái (NT_Camp_Xie = 2): Ngũ Độc, Thiên Nhẫn -> Thác Bạt Hoài Xuyên (Biện Kinh)
            "五毒教" | "wudu" | "天忍教" | "tianren" => (
                Some("Thác Bạt Hoài Xuyên"),
                Some(37),
                Some(r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\passerby_tuoba.lua"),
                (209, 190),
                (219, 190),
                (214, 193),
            ),
            _ => (None, None, None, (0, 0), (0, 0), (0, 0)),
        };

        let camp_npc_loc = match (camp_npc_name, camp_city_world, camp_npc_script) {
            (Some(npc_name), Some(wid), Some(script)) => self
                .by_script
                .get(&norm_script(script))
                .map(|l| self.format_npc_location(cur_world, l, npc_name, Some(wid)))
                .unwrap_or_else(|| {
                    format!(
                        "{npc_name} — {} ({}, {})",
                        self.world_label(wid),
                        camp_fallback_xy.0,
                        camp_fallback_xy.1
                    )
                }),
            _ => long_wu_loc.clone(),
        };

        let wlm_loc = {
            let wlm_key = norm_script(r"\script\global\lo_nhan_vo_lam_minh_truyen_nhan.lua");
            let live = self.all_by_script.get(&wlm_key).and_then(|list| {
                list.iter()
                    .find(|l| l.world == cur_world)
                    .or_else(|| camp_city_world.and_then(|w| list.iter().find(|l| l.world == w)))
                    .or_else(|| list.first())
            });
            if let Some(l) = live {
                self.format_npc_location(cur_world, l, "Võ Lâm Minh Truyền Nhân", camp_city_world)
            } else if let Some(wid) = camp_city_world {
                format!(
                    "Võ Lâm Minh Truyền Nhân — {} ({}, {})",
                    self.world_label(wid),
                    camp_wlm_xy.0,
                    camp_wlm_xy.1
                )
            } else {
                "Võ Lâm Minh Truyền Nhân — 7 đại thành thị".into()
            }
        };

        let city_smith_loc = if let Some(wid) = camp_city_world {
            format!(
                "Thợ Rèn thành thị — {} ({}, {})",
                self.world_label(wid),
                camp_smith_xy.0,
                camp_smith_xy.1
            )
        } else {
            "Thợ Rèn — 7 đại thành thị".into()
        };

        let qianzhuang_loc = format!("Chủ Tiền Trang — {} (180, 191)", self.world_label(176));

        if u1000 < 1000 {
            let (status, step_title, location, desc): (&str, &str, String, String) = match u1000 {
                0 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Nhận nhiệm vụ Sơ nhập",
                    long_wu_loc.clone(),
                    "Đối thoại Long Ngũ -> 'Ta đến nhận nhiệm vụ Sơ nhập' để bắt đầu.".into(),
                ),
                10 => (
                    if u1065 >= 3 { "ready" } else { "active" },
                    "Sơ nhập Long Ngũ: Nhặt 3 Thịt tươi giao Võ Sư",
                    wushi_loc.clone(),
                    if u1065 >= 3 {
                        format!(
                            "Đã đủ Thịt tươi ({}/3). Gặp Võ Sư -> 'Ta đang làm nhiệm vụ Sơ nhập' để học Ngũ Hành quyền pháp.",
                            u1065.min(3)
                        )
                    } else {
                        format!(
                            "Đánh quái ngoài thôn nhặt Thịt tươi ({}/3), sau đó mang đến gặp Võ Sư.",
                            u1065.min(3)
                        )
                    },
                ),
                20 | 30 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Học Ngũ Hành quyền pháp tại Võ Sư",
                    wushi_loc.clone(),
                    "Tiếp tục đối thoại Võ Sư -> 'Ta đang làm nhiệm vụ Sơ nhập' để nhận Ngũ Hành quyền pháp.".into(),
                ),
                40 | 50 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Quay về báo cáo Long Ngũ",
                    long_wu_loc.clone(),
                    "Đã học võ tại Võ Sư. Quay về gặp Long Ngũ để nghe giảng thuộc tính và nhận 350 EXP.".into(),
                ),
                60 | 70 => {
                    if stats.level >= 3 {
                        (
                            "ready",
                            "Sơ nhập Long Ngũ (Cấp 3): Quay về gặp Long Ngũ",
                            long_wu_loc.clone(),
                            "Đã đạt cấp 3. Quay về đối thoại Long Ngũ để nhận 350 EXP và mở bước gặp các thương nhân.".into(),
                        )
                    } else {
                        (
                            "locked",
                            "Sơ nhập Long Ngũ (Cấp 3): Luyện đạt cấp 3",
                            long_wu_loc.clone(),
                            format!("Luyện đạt cấp 3 (hiện cấp {}) rồi quay lại đối thoại Long Ngũ.", stats.level),
                        )
                    }
                }
                80 | 90 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Gặp Chủ Dược Điếm",
                    yaodian_loc,
                    "Gặp Chủ Dược Điếm -> 'Ta đến nhận nhiệm vụ Sơ nhập' để nhận 3 Hồng Dược Thủy + 200 EXP.".into(),
                ),
                100 | 110 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Gặp Thợ Rèn",
                    tiejiang_loc,
                    "Gặp Thợ Rèn -> 'Ta đến nhận nhiệm vụ Sơ nhập' để nhận 200 EXP.".into(),
                ),
                120 | 130 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Gặp Chủ Tiệm Tạp Hóa",
                    zahuodian_loc,
                    "Gặp Chủ Tiệm Tạp Hóa -> 'Ta đến nhận nhiệm vụ Sơ nhập' để nhận 1 đôi giày, 2 Thổ Địa Phù + 200 EXP.".into(),
                ),
                140 | 150 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Quay về báo cáo Long Ngũ",
                    long_wu_loc.clone(),
                    "Đã gặp đủ 3 thương nhân. Quay về đối thoại Long Ngũ để nhận bước tiếp theo (mốc cấp 5).".into(),
                ),
                160 | 170 => {
                    if stats.level >= 5 {
                        (
                            "ready",
                            "Sơ nhập Long Ngũ (Cấp 5): Quay về gặp Long Ngũ",
                            long_wu_loc.clone(),
                            "Đã đạt cấp 5. Quay về đối thoại Long Ngũ để nhận 800 EXP và nhiệm vụ đem 5 Thịt tươi gặp Võ Sư.".into(),
                        )
                    } else {
                        (
                            "locked",
                            "Sơ nhập Long Ngũ (Cấp 5): Luyện đạt cấp 5",
                            long_wu_loc.clone(),
                            format!("Luyện đạt cấp 5 (hiện cấp {}) rồi quay lại gặp Long Ngũ.", stats.level),
                        )
                    }
                }
                180 => (
                    if u1065 >= 5 { "ready" } else { "active" },
                    "Sơ nhập Long Ngũ: Nhặt 5 Thịt tươi giao Võ Sư",
                    wushi_loc.clone(),
                    if u1065 >= 5 {
                        format!(
                            "Đã đủ Thịt tươi ({}/5). Gặp Võ Sư -> 'Ta đang làm nhiệm vụ Sơ nhập' để trả nhiệm vụ.",
                            u1065.min(5)
                        )
                    } else {
                        format!(
                            "Đánh quái ngoài thôn nhặt Thịt tươi ({}/5), sau đó mang đến gặp Võ Sư.",
                            u1065.min(5)
                        )
                    },
                ),
                190 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Hoàn tất đối thoại Võ Sư",
                    wushi_loc,
                    "Tiếp tục đối thoại Võ Sư -> 'Ta đang làm nhiệm vụ Sơ nhập' để nhận phần thưởng bước này.".into(),
                ),
                200 | 210 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Quay về báo cáo Long Ngũ",
                    long_wu_loc.clone(),
                    "Quay về gặp Long Ngũ để nhận 400 EXP và mở mốc cấp 10.".into(),
                ),
                220 | 230 => {
                    if stats.level >= 10 {
                        (
                            "ready",
                            "Sơ nhập Long Ngũ (Cấp 10): Tốt nghiệp Sơ nhập",
                            long_wu_loc.clone(),
                            "Đã đạt cấp 10. Quay về gặp Long Ngũ nhận 3000 EXP và hướng dẫn gia nhập Thập đại môn phái.".into(),
                        )
                    } else {
                        (
                            "locked",
                            "Sơ nhập Long Ngũ (Cấp 10): Luyện đạt cấp 10",
                            long_wu_loc.clone(),
                            format!("Luyện đạt cấp 10 (hiện cấp {}) rồi quay lại Long Ngũ.", stats.level),
                        )
                    }
                }
                240..=259 => (
                    "active",
                    "Sơ nhập Long Ngũ: Gia nhập Thập đại môn phái",
                    long_wu_loc.clone(),
                    "Tìm Đệ tử tiếp dẫn trong thôn để gia nhập môn phái, sau đó liên lạc lại Long Ngũ.".into(),
                ),
                260 | 270 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Nghe giảng Nội/Ngoại công",
                    long_wu_loc.clone(),
                    "Đối thoại Long Ngũ nhận 3000 EXP và mở mốc cấp 20.".into(),
                ),
                280 | 290 => {
                    if stats.level >= 20 {
                        let target_hint = match camp_npc_name {
                            Some(npc) => format!("Đã đạt cấp 20. Gặp Long Ngũ nhận 5000 EXP và nhận thư giới thiệu đến gặp {npc}."),
                            None => "Đã đạt cấp 20. Gặp Long Ngũ nhận 5000 EXP và giới thiệu đến thành thị (Phượng Tường/Lâm An/Biện Kinh).".into(),
                        };
                        (
                            "ready",
                            "Sơ nhập Long Ngũ (Cấp 20): Gặp Long Ngũ chuyển tiếp",
                            long_wu_loc.clone(),
                            target_hint,
                        )
                    } else {
                        (
                            "locked",
                            "Sơ nhập Long Ngũ (Cấp 20): Luyện đạt cấp 20",
                            long_wu_loc.clone(),
                            format!("Luyện đạt cấp 20 (hiện cấp {}) rồi quay lại Long Ngũ.", stats.level),
                        )
                    }
                }
                300 | 310 => {
                    let npc = camp_npc_name.unwrap_or("NPC thành thị theo phe");
                    (
                        "ready",
                        "Sơ nhập Long Ngũ: Gặp người của Long Ngũ tại thành thị",
                        camp_npc_loc.clone(),
                        format!("Mang thư tiến dẫn của Long Ngũ đến gặp {npc} để nhận 1000 EXP và hướng dẫn dạo thành."),
                    )
                }
                320 | 330 => {
                    let npc = camp_npc_name.unwrap_or("NPC thành thị theo phe");
                    (
                        "ready",
                        "Sơ nhập Long Ngũ: Báo cáo lại sau khi xem bản đồ thành",
                        camp_npc_loc.clone(),
                        format!("Nhấn Tab xem bản đồ nhỏ trong thành, sau đó đối thoại lại {npc} để nhận 1000 EXP."),
                    )
                }
                340 | 350 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Gặp Võ Lâm Minh Truyền Nhân",
                    wlm_loc.clone(),
                    "Tìm Võ Lâm Minh Truyền Nhân nghe giảng về Phúc duyên để nhận 5000 EXP.".into(),
                ),
                360 | 370 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Gặp Chủ Tiền Trang Lâm An",
                    qianzhuang_loc.clone(),
                    "Đến Lâm An (180, 191) đối thoại Chủ Tiền Trang nghe giảng về Ngân phiếu để nhận 5000 EXP.".into(),
                ),
                380 | 390 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Gặp Thợ Rèn thành thị nhận áo giáp",
                    city_smith_loc.clone(),
                    "Đối thoại Thợ Rèn trong thành để nhận áo giáp rỉ sét và học cách sửa trang bị.".into(),
                ),
                400 | 410 => (
                    "ready",
                    "Sơ nhập Long Ngũ: Báo cáo lại Thợ Rèn thành thị",
                    city_smith_loc.clone(),
                    "Đối thoại lại Thợ Rèn trong thành nghe giảng kích hoạt Ngũ Hành, nhận 2000 EXP và 1 giờ May Mắn.".into(),
                ),
                420 | 430 => {
                    let npc = camp_npc_name.unwrap_or("NPC thành thị theo phe");
                    (
                        "ready",
                        "Sơ nhập Long Ngũ: Quay về nhận Túi thư của Long Ngũ",
                        camp_npc_loc.clone(),
                        format!("Quay về gặp {npc} nhận 20000 EXP và Túi thư của Long Ngũ để mở chuỗi nhiệm vụ Hoàng Kim."),
                    )
                }
                _ => {
                    let npc = camp_npc_name.unwrap_or("NPC thành thị theo phe");
                    (
                        "active",
                        "Sơ nhập Long Ngũ: Mở Túi thư của Long Ngũ",
                        camp_npc_loc.clone(),
                        format!("Mở Túi thư của Long Ngũ trong hành trang (I) để nhận nhiệm vụ Chính tuyến (nếu mất túi thư, quay lại gặp {npc})."),
                    )
                }
            };
            entries.push(QuestEntry {
                status,
                title: step_title.into(),
                location,
                desc,
            });
        }

        // Chính tuyến Tà phái — Hoàng Kim (Uworld1003: 10..420; mốc thưởng 430 xử lý ở khối Hoàng Kim bên dưới)
        if (10..430).contains(&u1003) {
            let lookup_npc = |script: &str, name: &str, fallback_world: i32, fallback_xy: Option<(i32, i32)>| -> String {
                let key = norm_script(script);
                if let Some(l) = self.by_script.get(&key) {
                    return self.format_npc_location(cur_world, l, name, Some(fallback_world));
                }
                if let Some(l) = self.all_by_script.get(&key).and_then(|v| v.first()) {
                    return self.format_npc_location(cur_world, l, name, Some(fallback_world));
                }
                match fallback_xy {
                    Some((fx, fy)) => format!("{name} — {} ({fx}, {fy})", self.world_label(fallback_world)),
                    None => format!("{name} — {}", self.world_label(fallback_world)),
                }
            };

            let (status, title, location, desc): (&str, &str, String, String) = match u1003 {
                10 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 20): Gặp Vân Nhi",
                    lookup_npc(r"\script\trung_nguyen_bac_khu\chu_tien_tran\npc\chu_tien_tran_van_nhi_doi_thoai.lua", "Vân Nhi", 100, Some((215, 198))),
                    "Đối thoại Vân Nhi tại Chu Tiên Trấn để nhận nhiệm vụ đi Lâm An gặp Thái Công Công lấy Thiên Hương Ngọc Chi Cao.".into(),
                ),
                20 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 20): Gặp Thái Công Công",
                    lookup_npc(r"\script\task\newtask\master\xiepai\lo_nhan_thai_cong_cong.lua", "Thái Công Công", 176, Some((203, 200))),
                    "Gặp Thái Công Công tại Lâm An, nhận nhiệm vụ lên Phục Ngưu Sơn diệt Tiểu Kỳ Nhi lấy lại Túc Kim Phật Tượng.".into(),
                ),
                30 => (
                    "active",
                    "Hoàng Kim Tà phái (Cấp 20): Đánh bại Tiểu Kỳ Nhi",
                    lookup_npc(r"\script\task\newtask\master\xiepai\chien_dau_tieu_ky_nhi.lua", "Tiểu Kỳ Nhi", 90, Some((226, 205))),
                    "Đánh bại Tiểu Kỳ Nhi tại Phục Ngưu Sơn Đông để đoạt lại Túc Kim Phật Tượng.".into(),
                ),
                40 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 20): Trả tượng Kim Phật cho Thái Công Công",
                    lookup_npc(r"\script\task\newtask\master\xiepai\lo_nhan_thai_cong_cong.lua", "Thái Công Công", 176, Some((203, 200))),
                    "Quay về Lâm An giao Túc Kim Phật Tượng cho Thái Công Công nhận Thiên Hương Ngọc Chi Cao.".into(),
                ),
                50 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 20): Giao Thiên Hương Ngọc Chi Cao cho Vân Nhi",
                    lookup_npc(r"\script\trung_nguyen_bac_khu\chu_tien_tran\npc\chu_tien_tran_van_nhi_doi_thoai.lua", "Vân Nhi", 100, Some((215, 198))),
                    "Quay về Chu Tiên Trấn giao Thiên Hương Ngọc Chi Cao cho Vân Nhi nhận 30.000 EXP, ngựa cấp 20 và Giày Hoàng Kim.".into(),
                ),
                100 | 108 | 109 => {
                    let loc = lookup_npc(r"\script\task\newtask\master\xiepai\duong_chau_tieu_su.lua", "Tiêu Sư", 80, Some((199, 194)));
                    if stats.level >= 30 {
                        (
                            "ready",
                            "Hoàng Kim Tà phái (Cấp 30): Hỏi Tiêu Sư Dương Châu",
                            loc,
                            "Đến Dương Châu đối thoại Tiêu Sư hỏi tung tích Hạ Hầu Phục và Trấn Minh Chi Liên.".into(),
                        )
                    } else {
                        (
                            "locked",
                            "Hoàng Kim Tà phái (Cấp 30): Luyện đạt cấp 30",
                            loc,
                            format!("Luyện đạt cấp 30 (hiện cấp {}) rồi gặp Tiêu Sư tại Dương Châu.", stats.level),
                        )
                    }
                }
                110 => (
                    "active",
                    "Hoàng Kim Tà phái (Cấp 30): Đánh bại Hạ Hầu Phục",
                    lookup_npc(r"\script\task\newtask\master\xiepai\chien_dau_ha_hau_phuc.lua", "Hạ Hầu Phục", 21, Some((338, 246))),
                    "Lên Thanh Thành Sơn đánh bại Hạ Hầu Phục để hỏi tung tích Trấn Minh Chi Liên.".into(),
                ),
                120 | 130 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 30): Quay về gặp Vân Nhi hỏi Thái Nghê",
                    lookup_npc(r"\script\trung_nguyen_bac_khu\chu_tien_tran\npc\chu_tien_tran_van_nhi_doi_thoai.lua", "Vân Nhi", 100, Some((215, 198))),
                    "Quay về Chu Tiên Trấn gặp Vân Nhi hỏi tung tích Thái Nghê (vợ cũ Hạ Hầu Phục).".into(),
                ),
                140 | 151 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 30): Gặp Phó Lôi Thư (cần 1 vạn lượng)",
                    lookup_npc(r"\script\task\newtask\master\xiepai\lo_nhan_pho_loi_thu.lua", "Phó Lôi Thư", 174, Some((199, 203))),
                    "Đến Long Tuyền Thôn mang theo 1 vạn lượng gặp Phó Lôi Thư hỏi tung tích Thái Nghê.".into(),
                ),
                150 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 30): Gặp Mặc Thù Hương Chủ Tang Châu",
                    lookup_npc(r"\script\giang_nam_khu\ngu_doc_giao\mac_thu_trai\npc\lo_nhan_tang_chau.lua", "Tang Châu", 186, Some((199, 199))),
                    "Vào Mặc Thù Trại (Ngũ Độc Giáo) gặp Tang Châu hỏi tung tích Trấn Minh Chi Liên.".into(),
                ),
                160 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 30): Quay về hỏi Phó Lôi Thư",
                    lookup_npc(r"\script\task\newtask\master\xiepai\lo_nhan_pho_loi_thu.lua", "Phó Lôi Thư", 174, Some((199, 203))),
                    "Quay về Long Tuyền Thôn gặp Phó Lôi Thư hỏi tung tích con của Tang Châu, nhận 80.000 EXP và Mũ Hoàng Kim.".into(),
                ),
                170 | 208 | 209 => {
                    let loc = lookup_npc(r"\script\trung_nguyen_nam_khu\vo_dang_phai\phu_mau_dien\npc\wdnpc04\wdnpc04.lua", "Diêu Thạch Môn", 81, None);
                    if stats.level >= 40 {
                        (
                            "ready",
                            "Hoàng Kim Tà phái (Cấp 40): Gặp Diêu Thạch Môn tại Võ Đang",
                            loc,
                            "Lên Phụ Mẫu Điện (Võ Đang Phái) gặp Diêu Thạch Môn nhận nhiệm vụ truy bắt phản đồ Tiêu Vô Thường.".into(),
                        )
                    } else {
                        (
                            "locked",
                            "Hoàng Kim Tà phái (Cấp 40): Luyện đạt cấp 40",
                            loc,
                            format!("Luyện đạt cấp 40 (hiện cấp {}) rồi gặp Diêu Thạch Môn tại Phụ Mẫu Điện (Võ Đang).", stats.level),
                        )
                    }
                }
                210 => (
                    "active",
                    "Hoàng Kim Tà phái (Cấp 40): Đánh bại Tiêu Vô Thường",
                    lookup_npc(r"\script\task\newtask\master\xiepai\chien_dau_tieu_vo_thuong.lua", "Tiêu Vô Thường", 92, Some((243, 200))),
                    "Lên Thục Cương Sơn đánh bại Tiêu Vô Thường đoạt lại Chiến Lược Đồ.".into(),
                ),
                220 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 40): Trả Chiến Lược Đồ cho Diêu Thạch Môn",
                    lookup_npc(r"\script\trung_nguyen_nam_khu\vo_dang_phai\phu_mau_dien\npc\wdnpc04\wdnpc04.lua", "Diêu Thạch Môn", 81, None),
                    "Quay về Phụ Mẫu Điện (Võ Đang) gặp Diêu Thạch Môn nhận Trấn Minh Chi Liên, 280.000 EXP và tẩy điểm kỹ năng.".into(),
                ),
                230 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 50): Gặp Phó Lôi Thư hỏi Trấn Minh Chi Liên",
                    lookup_npc(r"\script\task\newtask\master\xiepai\lo_nhan_pho_loi_thu.lua", "Phó Lôi Thư", 174, Some((199, 203))),
                    "Quay về Long Tuyền Thôn gặp Phó Lôi Thư hỏi lai lịch Trấn Minh Chi Liên và Thiên Hoàng Long Khí.".into(),
                ),
                300 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 50): Dò tin quân Kim tại Biện Kinh",
                    lookup_npc(r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_ky_nu_1_doi_thoai.lua", "Kỹ Nữ", 37, None),
                    "Đến Biện Kinh dò hỏi tin tức quân Kim để biết manh mối về Trần Tam Bảo.".into(),
                ),
                310 | 328 | 329 => {
                    let loc = lookup_npc(r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_18_tran_tam_bao_doi_thoai.lua", "Trần Tam Bảo", 37, None);
                    if stats.level >= 50 {
                        (
                            "ready",
                            "Hoàng Kim Tà phái (Cấp 50): Gặp Trần Tam Bảo tại Biện Kinh",
                            loc,
                            "Gặp Trần Tam Bảo tại Biện Kinh nhận nhiệm vụ lên Nhạn Đãng Sơn đánh Lục Phi lấy lại bình Lam Hoa.".into(),
                        )
                    } else {
                        (
                            "locked",
                            "Hoàng Kim Tà phái (Cấp 50): Luyện đạt cấp 50",
                            loc,
                            format!("Luyện đạt cấp 50 (hiện cấp {}) rồi gặp Trần Tam Bảo tại Biện Kinh.", stats.level),
                        )
                    }
                }
                330 => (
                    "active",
                    "Hoàng Kim Tà phái (Cấp 50): Đánh bại Lục Phi",
                    lookup_npc(r"\script\task\newtask\master\xiepai\chien_dau_luc_phi.lua", "Lục Phi", 195, Some((74, 191))),
                    "Lên Nhạn Đãng Sơn đánh bại Lục Phi lấy lại bình Lam Hoa.".into(),
                ),
                340 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 50): Trả bình Lam Hoa cho Trần Tam Bảo",
                    lookup_npc(r"\script\trung_nguyen_bac_khu\bien_kinh\bien_kinh\npc\bien_kinh_lo_nhan_18_tran_tam_bao_doi_thoai.lua", "Trần Tam Bảo", 37, None),
                    "Quay về Biện Kinh giao bình Lam Hoa cho Trần Tam Bảo để hỏi tung tích Đồ Đơn Đại Nhân.".into(),
                ),
                350 => (
                    "active",
                    "Hoàng Kim Tà phái (Cấp 50): Đánh bại Đồ Đơn Đại Nhân",
                    lookup_npc(r"\script\task\newtask\master\xiepai\chien_dau_do_don_dai_nhan.lua", "Đồ Đơn Đại Nhân", 40, Some((211, 189))),
                    "Vào Thiết Tháp đánh bại Đồ Đơn Đại Nhân nhận 350.000 EXP và Tiên Thảo Lộ.".into(),
                ),
                360 => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 60): Gặp Đoan Mộc Duệ tại Thiên Nhẫn Giáo",
                    lookup_npc(r"\script\trung_nguyen_bac_khu\thien_nhan_giao\thien_nhan_giao_that_noi_3\npc\trnpc08\trnpc08.lua", "Đoan Mộc Duệ", 45, None),
                    "Đến Thiên Nhẫn Giáo gặp Đoan Mộc Duệ hỏi tung tích Hoàn Nhan Hùng Khang.".into(),
                ),
                400 | 408 | 409 => {
                    let loc = lookup_npc(r"\script\task\newtask\master\xiepai\lo_nhan_doan_moc_thanh.lua", "Đoan Mộc Thanh", 121, Some((252, 280)));
                    if stats.level >= 60 {
                        (
                            "ready",
                            "Hoàng Kim Tà phái (Cấp 60): Gặp Đoan Mộc Thanh tại Long Môn Trấn",
                            loc,
                            "Đến Long Môn Trấn gặp Đoan Mộc Thanh nhận nhiệm vụ vào Linh Cốc Động diệt Liêu Định.".into(),
                        )
                    } else {
                        (
                            "locked",
                            "Hoàng Kim Tà phái (Cấp 60): Luyện đạt cấp 60",
                            loc,
                            format!("Luyện đạt cấp 60 (hiện cấp {}) rồi gặp Đoan Mộc Thanh tại Long Môn Trấn.", stats.level),
                        )
                    }
                }
                410 => (
                    "active",
                    "Hoàng Kim Tà phái (Cấp 60): Đánh bại Liêu Định",
                    lookup_npc(r"\script\task\newtask\master\xiepai\chien_dau_lieu_dinh.lua", "Liêu Định", 94, Some((193, 196))),
                    "Vào Linh Cốc Động đánh bại Liêu Định lấy thủ cấp về giao Đoan Mộc Thanh.".into(),
                ),
                _ => (
                    "ready",
                    "Hoàng Kim Tà phái (Cấp 60): Báo cáo Đoan Mộc Thanh",
                    lookup_npc(r"\script\task\newtask\master\xiepai\lo_nhan_doan_moc_thanh.lua", "Đoan Mộc Thanh", 121, Some((252, 280))),
                    "Quay về Long Môn Trấn giao thủ cấp Liêu Định cho Đoan Mộc Thanh để mở mốc nhận thưởng Hoàng Kim tại Long Ngũ.".into(),
                ),
            };
            entries.push(QuestEntry {
                status,
                title: title.into(),
                location,
                desc,
            });
        }

        // Mốc thưởng & tẩy điểm Hoàng Kim (Uworld1001 / 1002 / 1003)
        if u1001 == 50 || u1001 == 120 || u1001 == 190 || u1001 == 260 || u1001 == 320 || u1002 == 310 || u1003 == 430 {
            let (status, title, desc) = match u1001 {
                50 => (
                    "ready",
                    "Thưởng Hoàng Kim (Uworld1001=50): Giày Kim Phong",
                    "Gọi newtaskprize.prize() để nhận giày tốc độ 20 (ID 184) và chuyển Uworld1001 -> 60.",
                ),
                120 => (
                    "ready",
                    "Thưởng Hoàng Kim (Uworld1001=120): Mũ Hoàng Kim",
                    "Gọi newtaskprize.prize() để nhận mũ (ID 177) và chuyển Uworld1001 -> 130.",
                ),
                190 => (
                    "ready",
                    "Thưởng Hoàng Kim (Uworld1001=190): Tẩy điểm kỹ năng",
                    "Gọi newtaskprize.prize() để ClearMagicPoint / RollbackSkill và chuyển Uworld1001 -> 200.",
                ),
                260 => (
                    "ready",
                    "Thưởng Hoàng Kim (Uworld1001=260): Chuyển mốc 270",
                    "Gọi newtaskprize.prize() để cập nhật Uworld1001 -> 270.",
                ),
                320 => (
                    "ready",
                    "Thưởng Hoàng Kim (Uworld1001=320): Bộ Hoàng Kim 168-176",
                    "Gọi newtaskprize.prize() nhận trang bị Hoàng Kim (168..176) và hoàn tất Uworld1001 = 1000.",
                ),
                _ if u1002 == 310 || u1003 == 430 => (
                    "ready",
                    "Thưởng Hoàng Kim (Nhánh phụ): Bộ Hoàng Kim 168-176",
                    "Gọi newtaskprize.prize() để nhận bộ trang bị Hoàng Kim (168..176).",
                ),
                _ => unreachable!(),
            };
            entries.push(QuestEntry {
                status,
                title: title.into(),
                location: long_wu_loc,
                desc: desc.into(),
            });
        }

        if let Some(line) = SECT_LINES.iter().find(|s| s.id == stats.faction) {
            let val = stats.tasks.get(&line.task_id).copied().unwrap_or(0);
            // Completed full sect quest line (Xuất sư): omit from F12 so only unfinished quests are shown.
            if val < 70 * 256 {
                let tier_lv = if val < 10 * 256 {
                    10
                } else {
                    ((val / 256) / 10 * 10).clamp(10, 60)
                };
                let in_progress = val > tier_lv * 256;
                // `lo_nhan_xuan_huong_ba_ba.lua` and `wdnpc02.lua` give the graduation quest at level 50.
                let need_lv = if matches!(line.id, "cuiyan" | "wudang" | "kunlun" | "tianwang" | "tianren") { tier_lv.min(50) } else { tier_lv };
                if let Some(tier) = line.tiers.iter().find(|t| t.level == tier_lv) {
                    let key = norm_script(tier.script);
                    let return_loc = self
                        .by_script
                        .get(&key)
                        .map(|l| self.format_npc_location(cur_world, l, tier.npc_vn, Some(line.hq_world)))
                        .unwrap_or_else(|| format!("{} — {}", tier.npc_vn, self.world_label(line.hq_world)));
                    let (status, location, desc) = if in_progress {
                        let (loc, d) = self.active_sect_objective(
                            cur_world,
                            line.id,
                            tier_lv,
                            tier.npc_vn,
                            &return_loc,
                            stats,
                        );
                        ("active", loc, d)
                    } else if stats.level >= need_lv {
                        ("ready", return_loc, tier.hint.to_string())
                    } else {
                        (
                            "locked",
                            return_loc,
                            format!("Cần đạt cấp {need_lv} (hiện cấp {}). {}", stats.level, tier.hint),
                        )
                    };
                    entries.push(QuestEntry {
                        status,
                        title: format!("Nhiệm vụ {} cấp {tier_lv}", line.name_vn),
                        location,
                        desc,
                    });
                }
            }
        }

        self.push_cuiyan_side_quests(cur_world, stats, &mut entries);
        self.push_wudang_side_quests(cur_world, stats, &mut entries);
        self.push_kunlun_side_quests(cur_world, stats, &mut entries);
        self.push_tianwang_side_quests(cur_world, stats, &mut entries);
        self.push_tianren_side_quests(cur_world, stats, &mut entries);

        entries
    }

    pub fn protocol_lines(&self, cur_world: i32, stats: &CharacterStats) -> String {
        let mut out = String::new();
        let sanitize = |s: &str| s.replace(['\r', '\n', '|'], " ");
        let entries = self.build_entries(cur_world, stats);
        for q in &entries {
            if q.status == "done" {
                continue;
            }
            out.push_str(&quest_protocol_entry(q, &self.normalized_world_names));
        }
        for note in active_notes(&entries, &stats.notes) {
            out.push_str(&format!("note {}\n", sanitize(note)));
        }
        out.push_str("quests_end\n");
        out
    }

    /// Resolve a safe server-side teleport destination `(world_id, mps_x, mps_y)` for `quest_title`.
    /// Never trusts client coordinates; always redirects indoor targets to an outdoor entrance.
    pub fn resolve_teleport_target(
        &self,
        cur_world: i32,
        stats: &CharacterStats,
        quest_title: &str,
    ) -> Option<(i32, i32, i32)> {
        self.resolve_teleport_target_choice(cur_world, stats, quest_title, 0)
    }

    /// Resolve a specific `" · "`-separated destination option (`choice_idx`) for `quest_title`.
    pub fn resolve_teleport_target_choice(
        &self,
        cur_world: i32,
        stats: &CharacterStats,
        quest_title: &str,
        choice_idx: usize,
    ) -> Option<(i32, i32, i32)> {
        let mut guard = ExactCoordRecorderGuard::new();
        let entries = self.build_entries(cur_world, stats);
        let exact_coords = guard.take();
        drop(guard);
        let entry = entries.iter().find(|e| {
            e.title == quest_title
                && e.status != "done"
                && !(e.status == "locked"
                    && e.title.starts_with("Nhiệm vụ ")
                    && e.desc.starts_with("Cần đạt cấp "))
        })?;

        let segments: Vec<&str> = entry.location.split(" · ").collect();
        let (segment, coord_idx) = if segments.len() >= 2 {
            (
                segments
                    .get(choice_idx % segments.len())
                    .copied()
                    .unwrap_or(&entry.location),
                0,
            )
        } else {
            (
                segments.first().copied().unwrap_or(&entry.location),
                choice_idx,
            )
        };

        let all_coords = self.parse_all_world_coords(segment);
        if !all_coords.is_empty() {
            let (matched_world, hx, hy) = all_coords[coord_idx % all_coords.len()];
            if self.indoor_worlds.contains(&matched_world) && cur_world != matched_world {
                let (src_world, door_x, door_y, _) =
                    self.resolve_outdoor_entrance(cur_world, matched_world)?;
                return Some((src_world, door_x, door_y));
            }
            if let Some(&(ex, ey)) = exact_coords.get(&(matched_world, hx, hy)) {
                return Some((matched_world, ex, ey));
            }
            return Some((matched_world, hx * 256 + 128, hy * 512 + 256));
        }

        let wid = self.parse_first_world_name(segment)?;
        if self.indoor_worlds.contains(&wid) && cur_world != wid {
            let (src_world, door_x, door_y, _) =
                self.resolve_outdoor_entrance(cur_world, wid)?;
            return Some((src_world, door_x, door_y));
        }
        let &(sx, sy) = self.world_spawns.get(&wid)?;
        Some((wid, sx, sy))
    }

    fn parse_first_world_name(&self, location: &str) -> Option<i32> {
        let loc_low = location.to_lowercase();
        let mut names: Vec<(i32, String)> = self
            .world_names
            .iter()
            .filter(|(_, n)| !n.trim().is_empty())
            .map(|(&wid, n)| (wid, n.to_lowercase()))
            .collect();
        names.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));

        let mut best: Option<(usize, usize, i32)> = None;
        for (wid, name_low) in &names {
            if let Some(start) = loc_low.find(name_low.as_str()) {
                let cand = (start, name_low.len(), *wid);
                let replace = match best {
                    None => true,
                    Some(prev) => cand.0 < prev.0 || (cand.0 == prev.0 && cand.1 > prev.1),
                };
                if replace {
                    best = Some(cand);
                }
            }
        }
        best.map(|(_, _, wid)| wid)
    }

    fn parse_all_world_coords(&self, location: &str) -> Vec<(i32, i32, i32)> {
        let loc_low = location.to_lowercase();
        let mut names: Vec<(i32, String)> = self
            .world_names
            .iter()
            .filter(|(_, n)| !n.trim().is_empty())
            .map(|(&wid, n)| (wid, n.to_lowercase()))
            .collect();
        names.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));

        let parse_pair = |inner: &str| -> Option<(i32, i32)> {
            let mut parts = inner.split(['/', ',']);
            if let (Some(xs), Some(ys), None) = (parts.next(), parts.next(), parts.next()) {
                if let (Ok(hx), Ok(hy)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
                    if hx > 0 && hy > 0 {
                        return Some((hx, hy));
                    }
                }
            }
            None
        };

        let mut best: Option<(usize, usize, i32, Vec<(i32, i32)>)> = None;
        for (wid, name_low) in &names {
            let mut from = 0;
            while let Some(rel) = loc_low[from..].find(name_low.as_str()) {
                let start = from + rel;
                let end = start + name_low.len();
                let mut cursor = &loc_low[end..];
                let mut coords = Vec::new();
                // Allow optional non-coord parenthesized map qualifier before the first coord.
                loop {
                    let skipped = cursor.trim_start_matches(|c: char| {
                        c.is_whitespace() || c == ':' || c == '-' || c == '—' || c == '·'
                    });
                    let Some(rest) = skipped.strip_prefix('(') else {
                        break;
                    };
                    let Some(close) = rest.find(')') else {
                        break;
                    };
                    if let Some(pair) = parse_pair(&rest[..close]) {
                        coords.push(pair);
                        cursor = &rest[close + 1..];
                        break;
                    }
                    cursor = &rest[close + 1..];
                }
                if !coords.is_empty() {
                    // Collect subsequent consecutive `(x, y)` pairs separated by whitespace, `,`, or `;`.
                    loop {
                        let skipped = cursor.trim_start_matches(|c: char| {
                            c.is_whitespace() || c == ',' || c == ';'
                        });
                        let Some(rest) = skipped.strip_prefix('(') else {
                            break;
                        };
                        let Some(close) = rest.find(')') else {
                            break;
                        };
                        let Some(pair) = parse_pair(&rest[..close]) else {
                            break;
                        };
                        coords.push(pair);
                        cursor = &rest[close + 1..];
                    }
                    let cand = (start, name_low.len(), *wid, coords);
                    let replace = match &best {
                        None => true,
                        Some(prev) => cand.0 < prev.0 || (cand.0 == prev.0 && cand.1 > prev.1),
                    };
                    if replace {
                        best = Some(cand);
                    }
                    break;
                }
                from = end;
            }
        }
        best.map(|(_, _, wid, pts)| pts.into_iter().map(|(hx, hy)| (wid, hx, hy)).collect())
            .unwrap_or_default()
    }

    #[cfg(test)]
    #[allow(dead_code)]
    fn parse_first_world_coord(&self, location: &str) -> Option<(i32, i32, i32)> {
        self.parse_all_world_coords(location).into_iter().next()
    }
}

/// Maps where Thần Hành Phù is forbidden, matching `data/server/script/item/ib/shenxingfu.lua`
/// plus Tẩy Tủy Đảo (`242..=248`, matching `disabled_use_town_p`).
pub fn is_shenxingfu_forbidden_world(world_id: i32) -> bool {
    (375..=395).contains(&world_id)
        || (416..=511).contains(&world_id)
        || (208..=223).contains(&world_id)
        || matches!(
            world_id,
            44 | 175 | 197 | 242..=248 | 336..=339 | 341 | 342 | 1009
        )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::combat::{build_npcs, NpcTemplateTable};
    use crate::player::PlayerTables;
    use crate::region::load_map;

    #[test]
    fn quest_protocol_metadata_uses_displayed_outdoor_door_and_all_points() {
        let names = jx_legacy_loader::quest_coord::normalize_map_names(&[
            (81, "Võ Đang Phái".into()),
            (84, "Tử Tiêu Đại Điện".into()),
            (90, "Phục Ngưu Sơn Đông".into()),
        ]);
        let mut q = QuestEntry {
            status: "active",
            title: "A|B".into(),
            location: "Cửa vào Tử Tiêu Đại Điện: Võ Đang Phái (210,195)".into(),
            desc: "Gặp NPC\ntrong điện".into(),
        };
        let line = quest_protocol_entry(&q, &names);
        assert_eq!(line,"quest active|A B|Cửa vào Tử Tiêu Đại Điện: Võ Đang Phái (210,195)|Gặp NPC trong điện|81:210,195\n");
        q.location = "Phục Ngưu Sơn Đông (202,207), (227,216)".into();
        assert!(quest_protocol_entry(&q, &names).ends_with("|90:202,207;90:227,216\n"));
        q.location = "Không có tọa độ".into();
        assert!(quest_protocol_entry(&q, &names).ends_with("|\n"));
    }
    use crate::world::load_worlds;

    pub(crate) fn build_index_for_worlds(world_ids: &[i32]) -> Option<(DataRoot, PlayerTables, QuestGuideIndex)> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let root = DataRoot::open(path).ok()?;
        let tables = jx_legacy_loader::load_player_tables(&root);
        let slots = load_worlds(&root);
        let maps: Vec<LoadedMap> = slots
            .iter()
            .filter(|s| world_ids.contains(&s.id))
            .filter_map(|s| load_map(&root, s))
            .collect();
        let npcs = build_npcs(&root, &maps, &NpcTemplateTable::default());
        let mut trap_scripts = HashMap::new();
        for rel in root.list_under("/script") {
            if !rel.to_ascii_lowercase().ends_with(".lua") {
                continue;
            }
            let vpath = format!("\\{}", rel.trim_start_matches('/').replace('/', "\\"));
            let id = jx_pak::file_name_to_id(&jx_data::encode_gbk(&jx_data::ten_file::to_original(&vpath)));
            trap_scripts.entry(id).or_insert(vpath);
        }
        let idx = QuestGuideIndex::build(&root, &maps, &npcs, &trap_scripts, MapNames::of_jx(&root, &maps));
        Some((root, tables, idx))
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudu_lv10_guide_points_to_mozhuzhai_doorway_and_not_indoor_coords() {
        let Some((_root, tables, idx)) =
            build_index_for_worlds(&[53, 183, 184, 185, 186, 187, 188, 189])
        else {
            return;
        };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 10;
        stats.faction = "wudu".into();
        stats.tasks.insert(10, 10 * 256);

        // Player outside in Ngũ Độc Giáo (183): must show the real doorway in VL1 coords (186, 195), never indoor (199, 199)
        let entries_out = idx.build_entries(183, &stats);
        let q10_out = entries_out
            .iter()
            .find(|e| e.title.contains("cấp 10"))
            .expect("wudu Lv.10 entry");
        assert!(
            q10_out.location.contains("Mặc Thù Trại")
                && q10_out.location.contains("Ngũ Độc Giáo (186, 195)"),
            "unexpected outdoor location: {}",
            q10_out.location
        );
        assert!(
            !q10_out.location.contains("(199, 199)"),
            "must not leak indoor coords while outside: {}",
            q10_out.location
        );

        let proto = idx.protocol_lines(183, &stats);
        assert!(
            proto.contains("Mặc Thù Trại")
                && proto.contains("Ngũ Độc Giáo (186, 195)")
                && !proto.contains("(199, 199)"),
            "unexpected protocol lines:\n{proto}"
        );

        // Player standing inside Mặc Thù Trại (186): must show Tang Châu's indoor VL1 coords (199, 199)
        let entries_in = idx.build_entries(186, &stats);
        let q10_in = entries_in
            .iter()
            .find(|e| e.title.contains("cấp 10"))
            .expect("wudu Lv.10 entry inside 186");
        assert!(
            q10_in.location.contains("Mặc Thù Trại (Ngũ Độc) (199, 199)"),
            "unexpected indoor location: {}",
            q10_in.location
        );
        assert!(
            !q10_in.location.contains("Cửa vào"),
            "already inside Mặc Thù Trại, should not say Cửa vào: {}",
            q10_in.location
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn outdoor_npcs_never_get_indoor_exit_doorway() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[59, 60, 103, 104]) else {
            return;
        };

        // Thiên Vương Bang Lv.20 NPC stands outdoors in world 59
        let mut tw = CharacterStats::new_wood(&tables);
        tw.series = 0;
        tw.level = 20;
        tw.faction = "tianwang".into();
        tw.tasks.insert(3, 20 * 256);
        let tw_q20 = idx
            .build_entries(59, &tw)
            .into_iter()
            .find(|e| e.title.contains("cấp 20"))
            .expect("tianwang Lv.20 entry");
        assert!(
            tw_q20.location.contains("Thiên Vương Đảo (218, 198)")
                && !tw_q20.location.contains("Cửa vào"),
            "unexpected tianwang Lv.20 location: {}",
            tw_q20.location
        );

        // Thiếu Lâm Lv.30 NPC stands outdoors in world 103
        let mut sl = CharacterStats::new_wood(&tables);
        sl.series = 0;
        sl.level = 30;
        sl.faction = "shaolin".into();
        sl.tasks.insert(7, 30 * 256);
        let sl_q30 = idx
            .build_entries(103, &sl)
            .into_iter()
            .find(|e| e.title.contains("cấp 30"))
            .expect("shaolin Lv.30 entry");
        assert!(
            sl_q30.location.contains("Thiếu Lâm Tự (220, 193)")
                && !sl_q30.location.contains("Cửa vào"),
            "unexpected shaolin Lv.30 location: {}",
            sl_q30.location
        );
    }

    #[test]
    fn active_notes_caps_to_ten_most_recent_entries() {
        let entries = vec![QuestEntry {
            status: "active",
            title: "Nhiệm vụ test".into(),
            location: "Ba Lăng Huyện".into(),
            desc: "Đang làm".into(),
        }];
        let notes: Vec<String> = (1..=15).map(|i| format!("Ghi chú #{i}")).collect();
        let got = active_notes(&entries, &notes);
        assert_eq!(got.len(), 10);
        assert_eq!(got[0], "Ghi chú #15");
        assert_eq!(got[9], "Ghi chú #6");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudu_lv20_shows_exact_la_tieu_that_quy_coords_and_filters_completed_notes() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[179, 183, 188]) else {
            return;
        };

        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 26;
        stats.faction = "wudu".into();
        stats.tasks.insert(10, 20 * 256 + 10);
        stats.notes = vec![
            "Giúp Tang Châu tìm 10 con nhện và 10 bao Tín thạch.".into(),
            "Mua được 10 bao Tín thạch.".into(),
            "Bạn đã bắt được 10 con nhện độc".into(),
            "Giúp Tang Châu tìm con nhện và Tín thạch. Được phong là Đoạt Hồn Tản Nhân.".into(),
            "Vì Bạch Doanh Doanh, đến La Tiêu sơn đễ giết La Tiêu Thất Quỷ".into(),
        ];

        // While collecting heads (0/7): must show all 7 exact VL1 coords in La Tiêu Sơn
        let entries = idx.build_entries(179, &stats);
        let q20 = entries
            .iter()
            .find(|e| e.title.contains("cấp 20"))
            .expect("wudu Lv.20 entry");
        assert_eq!(q20.status, "active");
        for coord in [
            "(226, 162)",
            "(228, 166)",
            "(231, 159)",
            "(232, 169)",
            "(241, 169)",
            "(244, 166)",
            "(247, 170)",
        ] {
            assert!(
                q20.location.contains(coord),
                "missing La Tiêu Thất Quỷ coord {coord} in: {}",
                q20.location
            );
        }

        // Protocol lines must strip completed Lv.10 notes and keep only active Lv.20 note
        let proto = idx.protocol_lines(179, &stats);
        assert!(
            proto.contains("note Vì Bạch Doanh Doanh, đến La Tiêu sơn đễ giết La Tiêu Thất Quỷ"),
            "missing active Lv.20 note:\n{proto}"
        );
        assert!(
            !proto.contains("Tang Châu") && !proto.contains("Đoạt Hồn Tản Nhân"),
            "completed Lv.10 notes must be filtered out:\n{proto}"
        );

        // Once 7/7 heads collected: switches location back to Bạch Doanh Doanh doorway
        stats.add_test_quest_item(85, 7);
        let q20_done = idx
            .build_entries(183, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 20"))
            .expect("wudu Lv.20 return entry");
        assert!(
            q20_done.location.contains("Ngân Thiềm Trại")
                && q20_done.desc.contains("7"),
            "unexpected return guidance: {} | {}",
            q20_done.location,
            q20_done.desc
        );

        // After Xuất sư (70 * 256): no "done" sect quest entry and no stale notes
        stats.tasks.insert(10, 70 * 256);
        let proto_finished = idx.protocol_lines(183, &stats);
        assert!(
            !proto_finished.contains("quest done|") && !proto_finished.contains("note "),
            "completed quests and notes must not appear:\n{proto_finished}"
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudu_lv30_shows_exact_vu_di_son_coords_for_both_steps() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[183, 184, 193]) else {
            return;
        };

        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 30;
        stats.faction = "wudu".into();
        // Step 1: 30*256 + 10 -> hunt Phản đồ at Vũ Di Sơn for fake Mộc Hương Đỉnh (item 87)
        stats.tasks.insert(10, 30 * 256 + 10);

        let q30_step1 = idx
            .build_entries(193, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 30"))
            .expect("wudu Lv.30 step 1 entry");
        assert_eq!(q30_step1.status, "active");
        for coord in ["(145, 182)", "(145, 183)", "(146, 182)"] {
            assert!(
                q30_step1.location.contains("Vũ Di Sơn") && q30_step1.location.contains(coord),
                "missing Vũ Di Sơn Phản đồ coord {coord} in: {}",
                q30_step1.location
            );
        }

        // Once fake urn (item 87) is obtained -> return to Đồ Dị
        stats.add_test_quest_item(87, 1);
        let q30_return1 = idx
            .build_entries(193, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 30"))
            .expect("wudu Lv.30 return step 1 entry");
        assert!(
            q30_return1.location.contains("Xích Yết Trại") && q30_return1.desc.contains("Đồ Dị"),
            "unexpected return1 guidance: {} | {}",
            q30_return1.location,
            q30_return1.desc
        );

        // Step 2: 30*256 + 20 -> hunt Phản đồ Đầu Mục at Vũ Di Sơn (145, 183) for real urn (item 221)
        stats.bag.retain(|it| it.genre != crate::item::ITEM_GENRE_QUEST);
        stats.tasks.insert(10, 30 * 256 + 20);
        let q30_step2 = idx
            .build_entries(193, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 30"))
            .expect("wudu Lv.30 step 2 entry");
        assert!(
            q30_step2.location.contains("Vũ Di Sơn (145, 183)"),
            "missing Vũ Di Sơn Phản đồ Đầu Mục coord (145, 183) in: {}",
            q30_step2.location
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudu_lv40_shows_next_step_for_snake_and_return_to_van_bat_ta() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[80, 183, 185]) else {
            return;
        };

        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 40;
        stats.faction = "wudu".into();
        stats.tasks.insert(10, 40 * 256 + 10);

        let q40_musk = idx
            .build_entries(183, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 40"))
            .expect("wudu Lv.40 musk entry");
        assert_eq!(q40_musk.status, "active");
        assert!(
            q40_musk.location.contains("Dương Châu")
                && q40_musk.desc.contains("Xạ Hương"),
            "unexpected Lv.40 musk guidance: {} | {}",
            q40_musk.location,
            q40_musk.desc
        );

        stats.add_test_quest_item(142, 1);
        let q40_hunt = idx
            .build_entries(183, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 40"))
            .expect("wudu Lv.40 hunt entry");
        assert_eq!(q40_hunt.status, "active");
        assert!(
            q40_hunt.location.contains("Nhãn Kính Vương Mãng Xà")
                && q40_hunt.desc.contains("Nhãn Kính Vương Mãng Xà"),
            "unexpected Lv.40 hunt guidance: {} | {}",
            q40_hunt.location,
            q40_hunt.desc
        );

        stats.add_test_quest_item(143, 1);
        let q40_return = idx
            .build_entries(183, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 40"))
            .expect("wudu Lv.40 return entry");
        assert!(
            q40_return.location.contains("Kim Xà Trại")
                && q40_return.desc.contains("Vân Bất Tà"),
            "unexpected Lv.40 return guidance: {} | {}",
            q40_return.location,
            q40_return.desc
        );
    }
    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn long_wu_hoang_kim_guide_tracks_full_uworld1000_steps_and_prizes() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[53]) else {
            return;
        };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.faction = "shaolin".into();

        // Step 0: Uworld1000 = 0
        let e0 = idx.build_entries(53, &stats);
        let q0 = e0.iter().find(|e| e.title.contains("Long Ngũ")).unwrap();
        assert_eq!(q0.status, "ready");
        assert!(q0.title.contains("Nhận nhiệm vụ Sơ nhập"));

        // Step 1: Uworld1000 = 10, Uworld1065 = 0 -> active (0/3); Uworld1065 = 3 -> ready (3/3) at Võ Sư
        stats.tasks.insert(1000, 10);
        let e1 = idx.build_entries(53, &stats);
        let q1 = e1.iter().find(|e| e.title.contains("Long Ngũ")).unwrap();
        assert_eq!(q1.status, "active");
        assert!(q1.location.contains("Võ Sư"));
        assert!(q1.desc.contains("Thịt tươi (0/3)") && q1.desc.contains("Võ Sư"));
        stats.tasks.insert(1065, 3);
        let e1_done = idx.build_entries(53, &stats);
        let q1_done = e1_done.iter().find(|e| e.title.contains("Long Ngũ")).unwrap();
        assert_eq!(q1_done.status, "ready");
        assert!(q1_done.desc.contains("Thịt tươi (3/3)"));

        // After Võ Sư deducts 3 meat and sets Uworld1000 = 40: must point back to Long Ngũ, NOT 3 Thịt tươi again
        stats.tasks.insert(1065, 0);
        stats.tasks.insert(1000, 40);
        let e40 = idx.build_entries(53, &stats);
        let q40 = e40.iter().find(|e| e.title.contains("Long Ngũ")).unwrap();
        assert_eq!(q40.status, "ready");
        assert!(q40.location.contains("Long Ngũ"));
        assert!(q40.desc.contains("Long Ngũ") && !q40.desc.contains("Thịt tươi"));

        // Uworld1000 = 60: locked at level 2, ready at level 3
        stats.tasks.insert(1000, 60);
        stats.level = 2;
        let e60_low = idx.build_entries(53, &stats);
        assert_eq!(
            e60_low.iter().find(|e| e.title.contains("Long Ngũ")).unwrap().status,
            "locked"
        );
        stats.level = 3;
        let e60_ok = idx.build_entries(53, &stats);
        let q60_ok = e60_ok.iter().find(|e| e.title.contains("Long Ngũ")).unwrap();
        assert_eq!(q60_ok.status, "ready");
        assert!(q60_ok.desc.contains("350 EXP"));

        // Merchants: 80 -> Chủ Dược Điếm, 100 -> Thợ Rèn, 120 -> Chủ Tiệm Tạp Hóa, 140 -> Long Ngũ
        stats.tasks.insert(1000, 80);
        assert!(idx.build_entries(53, &stats).iter().any(|e| e.title.contains("Chủ Dược Điếm")));
        stats.tasks.insert(1000, 100);
        assert!(idx.build_entries(53, &stats).iter().any(|e| e.title.contains("Thợ Rèn")));
        stats.tasks.insert(1000, 120);
        assert!(idx.build_entries(53, &stats).iter().any(|e| e.title.contains("Tạp Hóa")));
        stats.tasks.insert(1000, 140);
        let q140 = idx.build_entries(53, &stats).into_iter().find(|e| e.title.contains("Long Ngũ")).unwrap();
        assert!(q140.desc.contains("Long Ngũ"));

        // 180 -> 5 Thịt tươi at Võ Sư, 200 -> return to Long Ngũ
        stats.tasks.insert(1000, 180);
        assert!(idx.build_entries(53, &stats).iter().any(|e| e.desc.contains("Thịt tươi (0/5)")));
        stats.tasks.insert(1000, 200);
        let q200 = idx.build_entries(53, &stats).into_iter().find(|e| e.title.contains("Long Ngũ")).unwrap();
        assert!(q200.location.contains("Long Ngũ") && !q200.desc.contains("Thịt tươi"));

        // Reward milestone Uworld1001 = 50
        stats.tasks.insert(1000, 1000);
        stats.tasks.insert(1001, 50);
        let e_prize = idx.build_entries(53, &stats);
        let qp = e_prize.iter().find(|e| e.title.contains("Thưởng Hoàng Kim")).unwrap();
        assert_eq!(qp.status, "ready");
        assert!(qp.desc.contains("184"));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudu_lv10_guide_advances_after_spiders_86_and_arsenic_220() {
        let Some(root) = DataRoot::open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server")).ok() else {
            return;
        };
        let tables = jx_legacy_loader::load_player_tables(&root);
        let slots = crate::world::load_worlds(&root);
        let mut maps = Vec::new();
        for wid in [183i32, 186, 174, 195] {
            if let Some(slot) = slots.iter().find(|s| s.id == wid) {
                if let Some(m) = crate::region::load_map(&root, slot) {
                    maps.push(m);
                }
            }
        }
        let idx = QuestGuideIndex::build(&root, &maps, &[], &HashMap::new(), MapNames::of_jx(&root, &maps));
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 10;
        stats.faction = "wudu".into();
        stats.tasks.insert(10, 10 * 256 + 10);

        // 10 spiders collected, no arsenic (EventItem 220) yet -> guides to Long Tuyền Thôn pharmacy
        stats.add_test_quest_item(86, 10);
        let q_buy = idx
            .build_entries(174, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 10"))
            .expect("wudu Lv.10 entry");
        assert!(
            q_buy.desc.contains("Tín thạch") && q_buy.location.contains("Long Tuyền"),
            "expected pharmacy target before buying EventItem 220, got: {} | {}",
            q_buy.location,
            q_buy.desc
        );

        // After buying 10 bao Tín thạch (EventItem 220) -> switches target back to Tang Châu (Mặc Thù Trại)
        stats.add_test_quest_item(220, 1);
        let q_return = idx
            .build_entries(174, &stats)
            .into_iter()
            .find(|e| e.title.contains("cấp 10"))
            .expect("wudu Lv.10 return entry");
        assert!(
            q_return.desc.contains("Quay về gặp") && q_return.location.contains("Mặc Thù Trại"),
            "expected return to Tang Châu after EventItem 220, got: {} | {}",
            q_return.location,
            q_return.desc
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn uworld1000_city_steps_route_by_faction_camp() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let tables = jx_legacy_loader::load_player_tables(&root);
        let slots = load_worlds(&root);
        let mut maps: Vec<LoadedMap> = slots
            .iter()
            .filter(|s| matches!(s.id, 1 | 37 | 53 | 176))
            .filter_map(|s| load_map(&root, s))
            .collect();
        crate::map_spawns::PlacedNpcs::of_jx().place(&mut maps);
        let npcs = build_npcs(&root, &maps, &NpcTemplateTable::default());
        let idx = QuestGuideIndex::build(&root, &maps, &npcs, &HashMap::new(), MapNames::of_jx(&root, &maps));

        for (faction, expected_npc, expected_coords, expected_wlm, expected_smith) in [
            ("shaolin", "Ngạo Vân Tông", "(198, 206)", "Võ Lâm Minh Truyền Nhân", "(202, 199)"),
            ("tianwang", "Liễu Nam Vân", "(171, 190)", "Võ Lâm Minh Truyền Nhân", "(210, 201)"),
            ("wudu", "Thác Bạt Hoài Xuyên", "(209, 190)", "Võ Lâm Minh Truyền Nhân", "(214, 193)"),
        ] {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.level = 20;
            stats.faction = faction.into();

            // 300, 320, 420, 440 -> camp-specific NPC + coordinates
            for step in [300, 320, 420, 440] {
                stats.tasks.insert(1000, step);
                let q = idx
                    .build_entries(53, &stats)
                    .into_iter()
                    .find(|e| e.title.starts_with("Sơ nhập Long Ngũ"))
                    .expect("Uworld1000 entry");
                assert!(
                    q.location.contains(expected_npc) && q.location.contains(expected_coords),
                    "faction={faction} step={step}: expected {expected_npc} {expected_coords}, got {}",
                    q.location
                );
                assert!(
                    q.desc.contains(expected_npc),
                    "faction={faction} step={step}: desc missing {expected_npc}: {}",
                    q.desc
                );
            }

            // 340 -> Võ Lâm Minh Truyền Nhân
            stats.tasks.insert(1000, 340);
            let q340 = idx
                .build_entries(53, &stats)
                .into_iter()
                .find(|e| e.title.starts_with("Sơ nhập Long Ngũ"))
                .expect("Uworld1000=340 entry");
            assert!(
                q340.location.contains(expected_wlm),
                "faction={faction} step=340: got {}",
                q340.location
            );

            // 360 -> Chủ Tiền Trang Lâm An (180, 191)
            stats.tasks.insert(1000, 360);
            let q360 = idx
                .build_entries(53, &stats)
                .into_iter()
                .find(|e| e.title.starts_with("Sơ nhập Long Ngũ"))
                .expect("Uworld1000=360 entry");
            assert!(
                q360.location.contains("Chủ Tiền Trang") && q360.location.contains("(180, 191)"),
                "faction={faction} step=360: got {}",
                q360.location
            );

            // 380 / 400 -> Thợ Rèn thành thị theo phe
            for step in [380, 400] {
                stats.tasks.insert(1000, step);
                let q = idx
                    .build_entries(53, &stats)
                    .into_iter()
                    .find(|e| e.title.starts_with("Sơ nhập Long Ngũ"))
                    .expect("Uworld1000 smith entry");
                assert!(
                    q.location.contains("Thợ Rèn") && q.location.contains(expected_smith),
                    "faction={faction} step={step}: expected smith {expected_smith}, got {}",
                    q.location
                );
            }
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn uworld1003_xiepai_main_quest_guide_tracks_all_steps_with_coords() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/server");
        let Ok(root) = DataRoot::open(path) else { return };
        let tables = jx_legacy_loader::load_player_tables(&root);
        let slots = load_worlds(&root);
        let mut maps: Vec<LoadedMap> = slots
            .iter()
            .filter(|s| matches!(s.id, 37 | 53 | 80 | 100 | 121 | 174 | 176 | 183 | 186 | 195))
            .filter_map(|s| load_map(&root, s))
            .collect();
        crate::map_spawns::PlacedNpcs::of_jx().place(&mut maps);
        let npcs = build_npcs(&root, &maps, &NpcTemplateTable::default());
        let idx = QuestGuideIndex::build(&root, &maps, &npcs, &HashMap::new(), MapNames::of_jx(&root, &maps));

        let mut stats = CharacterStats::new_wood(&tables);
        stats.faction = "wudu".into();
        stats.tasks.insert(1000, 1000);

        // Step 10 (Lv 20): Vân Nhi at Chu Tiên Trấn (215, 198)
        stats.level = 20;
        stats.tasks.insert(1003, 10);
        let q10 = idx
            .build_entries(37, &stats)
            .into_iter()
            .find(|e| e.title.starts_with("Hoàng Kim Tà phái"))
            .expect("Uworld1003=10 entry");
        assert!(q10.location.contains("Vân Nhi") && q10.location.contains("(215, 198)"), "got {}", q10.location);

        // Step 20: Thái Công Công at Lâm An (203, 200)
        stats.tasks.insert(1003, 20);
        let q20 = idx
            .build_entries(100, &stats)
            .into_iter()
            .find(|e| e.title.starts_with("Hoàng Kim Tà phái"))
            .expect("Uworld1003=20 entry");
        assert!(q20.location.contains("Thái Công Công") && q20.location.contains("(203, 200)"), "got {}", q20.location);

        // Step 100 at Lv 20 -> locked (needs Lv 30), at Lv 30 -> ready
        stats.tasks.insert(1003, 100);
        let q100_low = idx
            .build_entries(100, &stats)
            .into_iter()
            .find(|e| e.title.starts_with("Hoàng Kim Tà phái"))
            .expect("Uworld1003=100 locked");
        assert_eq!(q100_low.status, "locked");
        stats.level = 30;
        let q100_ok = idx
            .build_entries(100, &stats)
            .into_iter()
            .find(|e| e.title.starts_with("Hoàng Kim Tà phái"))
            .expect("Uworld1003=100 ready");
        assert_eq!(q100_ok.status, "ready");
        assert!(q100_ok.location.contains("Tiêu Sư") && q100_ok.location.contains("(199, 194)"), "got {}", q100_ok.location);

        // Step 140 -> Phó Lôi Thư at Long Tuyền Thôn (199, 203)
        stats.tasks.insert(1003, 140);
        let q140 = idx
            .build_entries(100, &stats)
            .into_iter()
            .find(|e| e.title.starts_with("Hoàng Kim Tà phái"))
            .expect("Uworld1003=140");
        assert!(q140.location.contains("Phó Lôi Thư") && q140.location.contains("(199, 203)"), "got {}", q140.location);

        // Step 330 -> Lục Phi at Nhạn Đãng Sơn (74, 191)
        stats.level = 50;
        stats.tasks.insert(1003, 330);
        let q330 = idx
            .build_entries(37, &stats)
            .into_iter()
            .find(|e| e.title.starts_with("Hoàng Kim Tà phái"))
            .expect("Uworld1003=330");
        assert!(q330.location.contains("Lục Phi") && q330.location.contains("(74, 191)"), "got {}", q330.location);

        // Step 400 -> Đoan Mộc Thanh at Long Môn Trấn (252, 280)
        stats.level = 60;
        stats.tasks.insert(1003, 400);
        let q400 = idx
            .build_entries(37, &stats)
            .into_iter()
            .find(|e| e.title.starts_with("Hoàng Kim Tà phái"))
            .expect("Uworld1003=400");
        assert!(q400.location.contains("Đoan Mộc Thanh") && q400.location.contains("(252, 280)"), "got {}", q400.location);

        // Step 430 -> handed off to the Hoàng Kim reward entry (no duplicate)
        stats.tasks.insert(1003, 430);
        let entries430 = idx.build_entries(53, &stats);
        assert!(entries430.iter().all(|e| !e.title.starts_with("Hoàng Kim Tà phái")));
        assert!(entries430.iter().any(|e| e.title.contains("Thưởng Hoàng Kim")));
    }

    /// `None` on a machine without the scripts of the Đại Lý maps, which are not in git.
    fn cuiyan_index(world_ids: &[i32]) -> Option<(DataRoot, PlayerTables, QuestGuideIndex)> {
        build_index_for_worlds(world_ids)
            .filter(|(root, ..)| root.exists(r"\script\tay_nam_nam_khu\diem_thuong_son\tho_phi_me_cung\npc\chien_dau_cyl30_tho_phi.lua"))
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn cuiyan_guide_gives_the_next_target_of_each_step() {
        let worlds: Vec<i32> = [154, 155, 158, 230].into_iter().chain(160..=173).collect();
        let Some((_root, tables, idx)) = cuiyan_index(&worlds) else { return };
        // (tier, step, items, target). Every target must have coordinates.
        let steps: &[(i32, i32, &[(&str, i32)], &str)] = &[
            (10, 10, &[], "Hồng Hồ"),
            (10, 10, &[("0", 1)], "Doãn Hàm Yên"),
            (20, 10, &[], "Hoa Đại Mạn Đà La"),
            (20, 20, &[("1", 9)], "Hoa Đại Mạn Đà La"),
            (20, 20, &[("1", 10)], "Yên Hiểu"),
            (30, 10, &[], "Đoàn Hoa Nông"),
            (30, 20, &[], "Thổ Phỉ"),
            (30, 30, &[], "Đoàn Hoa Nông"),
            (30, 40, &[], "Thuyền Gia"),
            (30, 40, &[("2", 1)], "Bích Thường Phụng Điệp"),
            (30, 40, &[("2", 1), ("3", 1)], "Giun đất đỏ"),
            (30, 40, &[("2", 1), ("3", 1), ("4", 1)], "Hà Mộ Tuyết"),
            (40, 10, &[], "Tay chân Ác Bá"),
            (40, 20, &[], "Bảo tiêu Ác Bá"),
            (40, 20, &[("197", 1)], "Hộ viện Ác Bá"),
            (40, 20, &[("197", 1), ("196", 1)], "Tay chân Ác Bá"),
            (40, 20, &[("197", 1), ("196", 1), ("198", 1)], "Cơ quan"),
            (40, 30, &[], "Yên Hiểu"),
            (50, 10, &[], "Hư Viên Phương Trượng"),
            (50, 32, &[], "Đạo Bảo Tặc"),
            (50, 39, &[("5", 1)], "Hư Viên Phương Trượng"),
            (50, 50, &[], "Doãn Hàm Yên"),
            (60, 10, &[], "Thảo Khấu"),
            (60, 10, &[("237", 1)], "Vô Danh Lão Nhân"),
            (60, 20, &[], "Xuân Hương Bà Bà"),
            (60, 30, &[], "Doãn Hàm Yên"),
        ];
        for &(tier, step, items, target) in steps {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.level = tier;
            stats.faction = "cuiyan".into();
            stats.tasks.insert(6, tier * 256 + step);
            for &(id, n) in items {
                stats.add_test_quest_item(id.parse().unwrap(), n);
            }
            let entries = idx.build_entries(154, &stats);
            let q = entries
                .iter()
                .find(|e| e.title.contains(&format!("cấp {tier}")))
                .unwrap_or_else(|| panic!("no entry for {tier}+{step}"));
            println!("{tier}+{step} {items:?}: {} | {}", q.location, q.desc);
            assert_eq!(q.status, "active");
            assert!(q.location.contains(target), "{tier}+{step}: {}", q.location);
            assert!(q.location.contains('('), "{tier}+{step} has no coordinates: {}", q.location);
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn cuiyan_guide_names_each_tower_floor_and_the_graduation_level() {
        let worlds: Vec<i32> = [154].into_iter().chain(160..=166).collect();
        let Some((_root, tables, idx)) = cuiyan_index(&worlds) else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 50;
        stats.faction = "cuiyan".into();
        let mut seen = Vec::new();
        for bits in [0, 1, 3, 4, 6] {
            stats.tasks.insert(6, 50 * 256 + 32 + bits);
            let entries = idx.build_entries(154, &stats);
            seen.push(entries.iter().find(|e| e.title.contains("cấp 50")).unwrap().location.clone());
        }
        println!("{seen:#?}");
        assert_ne!(seen[0], seen[1]);
        assert_ne!(seen[1], seen[2]);
        assert_eq!(seen[0], seen[3]);
        assert_eq!(seen[0], seen[4]);

        // Xuân Hương Bà Bà gives the graduation quest from level 50.
        stats.tasks.insert(6, 60 * 256);
        for (level, status) in [(49, "locked"), (50, "ready")] {
            stats.level = level;
            let entries = idx.build_entries(154, &stats);
            let q = entries.iter().find(|e| e.title.contains("cấp 60")).unwrap();
            assert_eq!(q.status, status);
            assert!(q.location.contains("Xuân Hương Bà Bà"), "{}", q.location);
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn cuiyan_guide_covers_registration_return_and_level_90() {
        let Some((_root, tables, idx)) = cuiyan_index(&[154, 161, 162, 230]) else { return };
        let find = |stats: &CharacterStats, title: &str| {
            idx.build_entries(154, stats).into_iter().find(|e| e.title.contains(title))
        };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 10;
        assert!(find(&stats, "Thúy Yên").is_none(), "other players must not see it");
        stats.tasks.insert(36, 10 << 8);
        assert!(find(&stats, "Ký danh").unwrap().desc.contains("Tình Hoa (0/1)"));
        stats.add_test_quest_item(106, 2);
        assert!(find(&stats, "Ký danh").unwrap().desc.contains("Giao Tình Hoa"));

        stats.tasks.insert(36, 127 << 8);
        stats.tasks.insert(6, 70 * 256);
        stats.level = 60;
        stats.camp = 4;
        assert_eq!(find(&stats, "Trùng phản").unwrap().status, "ready");
        assert!(find(&stats, "cấp 90").is_none());

        stats.level = 90;
        assert_eq!(find(&stats, "cấp 90").unwrap().status, "locked");
        stats.add_repute(240);
        assert_eq!(find(&stats, "cấp 90").unwrap().status, "ready");
        stats.faction = "cuiyan".into();
        assert_eq!(find(&stats, "cấp 90").unwrap().status, "locked");
        stats.faction = String::new();
        stats.tasks.insert(126, 10);
        assert!(find(&stats, "cấp 90").unwrap().desc.contains("Mất thư"));
        stats.add_test_quest_item(391, 1);
        for (step, name) in [
            (10, "Lệ Thu Thủy"), (20, "Doãn Hàm Yên"), (30, "Lệ Thu Thủy"), (40, "Đoàn Tư Thành"),
            (45, "Đoàn Tư Thành"), (50, "Đoàn Tư Thành"), (60, "Lệ Thu Thủy"), (70, "Đoàn Tư Thành"),
            (80, "Doãn Hàm Yên"),
        ] {
            stats.tasks.insert(126, step);
            let q = find(&stats, "cấp 90").unwrap_or_else(|| panic!("no entry at {step}"));
            assert_eq!(q.status, "active");
            assert!(q.location.contains(name) && q.location.contains('('), "{step}: {}", q.location);
        }
        stats.tasks.insert(126, 255);
        assert!(find(&stats, "cấp 90").is_none());
    }

    const WUDANG_WORLDS: [i32; 14] = [41, 42, 78, 79, 81, 82, 83, 84, 85, 86, 87, 90, 91, 232];

    /// `None` on a machine without the data of `scripts/sync_vo_dang.py`.
    fn wudang_index() -> Option<(DataRoot, PlayerTables, QuestGuideIndex)> {
        build_index_for_worlds(&WUDANG_WORLDS)
            .filter(|(root, ..)| root.exists(r"\script\trung_nguyen_nam_khu\phuc_nguu_son\chu_van_tuyen_cu_so\npc\chien_dau_loi_quyet.lua"))
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudang_guide_gives_the_next_target_of_each_step() {
        let Some((_root, tables, idx)) = wudang_index() else { return };
        // (tier, step, items, task 17, target). Every target must have coordinates.
        let steps: &[(i32, i32, &[(&str, i32)], i32, &str)] = &[
            (10, 20, &[], 0, "Diệp Tiếp Mỹ"),
            (10, 50, &[], 0, "Đạo Nhất"),
            (20, 20, &[], 0, "Sói đỏ"),
            (20, 20, &[("66", 1)], 0, "Diêu Thạch Môn"),
            (20, 40, &[], 0, "Diêu Thạch Môn"),
            (20, 40, &[("66", 1)], 0, "Chủ Tạp hóa"),
            (20, 50, &[], 0, "Sói hoang"),
            (20, 50, &[("67", 1)], 0, "Chủ Tạp hóa"),
            (20, 80, &[], 0, "Chủ Tạp hóa"),
            (20, 80, &[("68", 1)], 0, "Diêu Thạch Môn"),
            (30, 20, &[("133", 4)], 0, "Họa Mi thảo"),
            (30, 20, &[("133", 5)], 0, "Từ Đại Nhạc"),
            (30, 50, &[], 0, "Từ Đại Nhạc"),
            (40, 20, &[], 0, "Chu Vân Tuyền"),
            (40, 20, &[("163", 1)], 0, "Bạch Ngọc Hổ"),
            (40, 40, &[("163", 1)], 0, "Nhuận Nương"),
            (40, 60, &[], 0, "Quái Kê Quán động"),
            (40, 60, &[("164", 1)], 0, "Chu Vân Tuyền"),
            (40, 80, &[], 0, "Chu Vân Tuyền"),
            (40, 80, &[("164", 1)], 0, "Đạo Nhất"),
            (50, 20, &[], 0, "Thiết Các"),
            (50, 50, &[], 0, "Đặng gia tẩu"),
            (50, 80, &[], 0, "Đơn Tư Nam"),
            (60, 20, &[], 0, "Bảo rương 1"),
            (60, 20, &[], 2, "Chủ Dược điếm"),
            (60, 20, &[], 5, "Đương Quy"),
            (60, 20, &[("107", 1), ("134", 2), ("135", 1), ("136", 1)], 5, "Chu Sa"),
            (60, 20, &[("107", 1), ("134", 1), ("135", 1), ("136", 1), ("137", 1)], 5, "Chủ Dược điếm"),
            (60, 20, &[], 8, "Bảo rương 1"),
            (60, 20, &[], 10, "Bảo rương 1"),
            (60, 20, &[("69", 1)], 10, "Bảo rương 2"),
            (60, 20, &[("69", 1)], 10 + (2 << 8), "Thợ rèn"),
            (60, 20, &[("69", 1)], 10 + (5 << 8), "Từ Thiết Khoáng"),
            (60, 20, &[("69", 1), ("138", 1), ("118", 1), ("121", 1)], 10 + (5 << 8), "Thợ rèn"),
            (60, 20, &[("69", 1)], 10 + (8 << 8), "Bảo rương 2"),
            (60, 20, &[("69", 1), ("70", 1)], 10 + (10 << 8), "Bảo rương 3"),
            (60, 20, &[("69", 1), ("70", 1)], 10 + (10 << 8) + (2 << 16), "Tướng giữ thành"),
            (60, 20, &[("69", 1), ("70", 1)], 10 + (10 << 8) + (5 << 16), "Bảo rương 3"),
            (60, 20, &[("69", 1), ("70", 1), ("71", 1)], 10 + (10 << 8) + (10 << 16), "Đạo Nhất"),
        ];
        for &(tier, step, items, task17, target) in steps {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.level = tier;
            stats.faction = "wudang".into();
            stats.tasks.insert(5, tier * 256 + step);
            stats.tasks.insert(17, task17);
            for &(id, n) in items {
                stats.add_test_quest_item(id.parse().unwrap(), n);
            }
            let entries = idx.build_entries(81, &stats);
            let q = entries
                .iter()
                .find(|e| e.title.contains(&format!("cấp {tier}")))
                .unwrap_or_else(|| panic!("no entry for {tier}+{step}"));
            println!("{tier}+{step} {items:?} {task17}: {} | {}", q.location, q.desc);
            assert_eq!(q.status, "active");
            assert!(q.location.contains(target), "{tier}+{step} {task17}: {}", q.location);
            assert!(q.location.contains('('), "{tier}+{step} has no coordinates: {}", q.location);
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudang_guide_names_the_giver_of_each_quest_and_the_next_tiger() {
        let Some((_root, tables, idx)) = wudang_index() else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.faction = "wudang".into();
        for (tier, giver) in [
            (10, "Đạo Nhất"), (20, "Diêu Thạch Môn"), (30, "Từ Đại Nhạc"), (40, "Chu Vân Tuyền"), (50, "Đơn Tư Nam"),
            (60, "Đạo Nhất"),
        ] {
            stats.tasks.insert(5, tier * 256);
            // `wdnpc02.lua` gives the graduation quest from level 50.
            for (level, status) in [(tier.min(50) - 1, "locked"), (tier.min(50), "ready")] {
                stats.level = level;
                let entries = idx.build_entries(81, &stats);
                let q = entries.iter().find(|e| e.title.contains(&format!("cấp {tier}"))).unwrap();
                assert_eq!(q.status, status, "{tier} at {level}");
                assert!(q.location.contains(giver), "{tier}: {}", q.location);
            }
        }

        stats.tasks.insert(5, 40 * 256 + 20);
        stats.add_test_quest_item(163, 1);
        // In Kê Quán động (91), each of the 5 tigers has its own distinct indoor coordinate.
        let mut seen = std::collections::HashSet::new();
        for (bits, count) in [(0, 0), (1, 1), (3, 2), (7, 3), (15, 4)] {
            stats.task_temps.insert(16, bits);
            let q_out = idx
                .build_entries(81, &stats)
                .into_iter()
                .find(|e| e.title.contains("cấp 40"))
                .unwrap();
            assert!(
                q_out.location.contains("Cửa vào ") && q_out.location.contains("Kê Quán động"),
                "expected outdoor doorway from world 81: {}",
                q_out.location
            );
            let entries = idx.build_entries(91, &stats);
            let q = entries.iter().find(|e| e.title.contains("cấp 40")).unwrap();
            assert!(q.desc.contains(&format!("({count}/5)")), "{}", q.desc);
            seen.insert(q.location.clone());
        }
        assert_eq!(seen.len(), 5, "each tiger has its own place: {seen:?}");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn wudang_guide_covers_registration_return_and_level_90() {
        let Some((_root, tables, idx)) = wudang_index() else { return };
        let find_in = |world: i32, stats: &CharacterStats, title: &str| {
            idx.build_entries(world, stats).into_iter().find(|e| e.title.contains(title))
        };
        let find = |stats: &CharacterStats, title: &str| find_in(81, stats, title);
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 10;
        assert!(find(&stats, "Ký danh đệ tử Võ Đang").is_none());
        stats.tasks.insert(31, 5);
        assert!(find(&stats, "Ký danh đệ tử Võ Đang").unwrap().desc.contains("(0/1)"));
        stats.add_test_quest_item(65, 1);
        assert!(find(&stats, "Ký danh đệ tử Võ Đang").unwrap().location.contains("Thanh Phong"));

        stats.tasks.insert(31, 127);
        stats.tasks.insert(5, 70 * 256);
        stats.level = 60;
        stats.camp = 4;
        assert_eq!(find(&stats, "Trùng phản Võ Đang").unwrap().status, "ready");
        assert!(find(&stats, "Võ Đang cấp 90").is_none());

        stats.level = 90;
        assert_eq!(find(&stats, "Võ Đang cấp 90").unwrap().status, "locked");
        stats.add_repute(240);
        assert_eq!(find(&stats, "Võ Đang cấp 90").unwrap().status, "ready");
        stats.faction = "wudang".into();
        assert_eq!(find(&stats, "Võ Đang cấp 90").unwrap().status, "locked");
        stats.faction = String::new();
        for (step, name) in [
            (10, "Chu Vân Tuyền"), (20, "Lý Thiên Mục"), (30, "Chu Vân Tuyền"), (40, "Lý Thiên Mục"),
            (50, "cửa vào"), (55, "cửa vào"), (60, "Lý Thiên Mục"),
        ] {
            stats.tasks.insert(129, step);
            let q = find(&stats, "Võ Đang cấp 90").unwrap_or_else(|| panic!("no entry at {step}"));
            println!("{step}: {} | {}", q.location, q.desc);
            assert_eq!(q.status, "active");
            assert!(q.location.contains(name) && q.location.contains('('), "{step}: {}", q.location);
        }
        stats.tasks.insert(129, 55);
        assert!(find_in(232, &stats, "Võ Đang cấp 90").unwrap().location.contains("Lôi Quyết"));
        stats.tasks.insert(129, 255);
        assert!(find(&stats, "Võ Đang cấp 90").is_none());
    }

    #[test]
    fn shenxingfu_forbidden_world_matches_script_rules() {
        for forbidden in [44, 175, 197, 210, 223, 242, 248, 336, 339, 341, 342, 375, 387, 395, 416, 511, 1009] {
            assert!(is_shenxingfu_forbidden_world(forbidden), "expected forbidden: {forbidden}");
        }
        for allowed in [1, 11, 20, 37, 53, 78, 80, 81, 99, 100, 101, 103, 154, 162, 174, 176, 193] {
            assert!(!is_shenxingfu_forbidden_world(allowed), "expected allowed: {allowed}");
        }
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn resolve_teleport_target_parses_longest_world_name_and_redirects_indoor() {
        let Some((_root, tables, mut idx)) = build_index_for_worlds(&[53, 81, 86]) else { return };
        // Ensure longest-name tie-break works even when a prefix world name exists.
        idx.world_names.insert(9001, "Đỉnh Thử Nghiệm".into());
        idx.world_names.insert(9002, "Đỉnh Thử Nghiệm Tây".into());
        assert_eq!(
            idx.parse_first_world_coord("Đánh quái tại Đỉnh Thử Nghiệm Tây (244, 187)"),
            Some((9002, 244, 187))
        );
        // Real MapList entry also resolves longest match over shorter prefix.
        assert_eq!(
            idx.parse_first_world_coord("Đánh quái tại Phục Ngưu Sơn Tây (244, 187)"),
            Some((41, 244, 187))
        );
        assert_eq!(
            idx.parse_first_world_coord("Gặp NPC — Ba Lăng Huyện (202 / 198)"),
            Some((53, 202, 198))
        );

        // Synthetic indoor map redirects to its outdoor entrance.
        idx.world_names.insert(9003, "Phòng Bí Mật".into());
        idx.indoor_worlds.insert(9003);
        idx.incoming_doors
            .insert(9003, vec![(53, 51840, 101376, true, 12)]);
        let mut indoor_only = QuestGuideIndex {
            by_script: HashMap::new(),
            all_by_script: HashMap::new(),
            by_world_suffix: Vec::new(),
            indoor_worlds: idx.indoor_worlds.clone(),
            door_edges: idx.door_edges.clone(),
            incoming_doors: idx.incoming_doors.clone(),
            world_names: idx.world_names.clone(),
            world_spawns: idx.world_spawns.clone(),
            shop_npcs: HashMap::new(),
            world_monster_spots: HashMap::new(),
            datau_tables: DatauTables::default(),
            normalized_world_names: idx.normalized_world_names.clone(),
        };
        indoor_only.by_script.insert(
            norm_script(r"\script\task\newtask\education\lo_nhan_long_ngu.lua"),
            NpcLoc {
                world: 9003,
                x: 1000,
                y: 2000,
                name: "Long Ngũ".into(),
            },
        );
        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 1;
        // Level-locked sect quest must be rejected by resolve_teleport_target.
        stats.faction = "wudang".into();
        stats.tasks.insert(5, 20 * 256);
        assert_eq!(
            idx.resolve_teleport_target(53, &stats, "Nhiệm vụ Võ Đang cấp 20"),
            None
        );
        // Outdoor ready sect quest resolves to its map coords when level is met.
        stats.level = 20;
        let tp_wudang = idx.resolve_teleport_target(53, &stats, "Nhiệm vụ Võ Đang cấp 20");
        assert!(tp_wudang.is_some(), "expected resolved coords for Võ Đang lv20");
        // Done/non-existent quest title returns None.
        assert_eq!(
            idx.resolve_teleport_target(53, &stats, "Nhiệm vụ không tồn tại"),
            None
        );
        // Indoor quest target redirects to outdoor entrance on map 53.
        assert_eq!(
            indoor_only.resolve_teleport_target(81, &stats, "Nhập môn phái (Cấp 10)"),
            idx.resolve_teleport_target(81, &stats, "Nhập môn phái (Cấp 10)")
        );
        let indoor_dest = indoor_only.parse_first_world_coord("Phòng Bí Mật (10, 20)").unwrap();
        assert_eq!(indoor_dest.0, 9003);
        let redirected = indoor_only.incoming_doors.get(&9003).unwrap()[0];
        assert_eq!((redirected.0, redirected.1, redirected.2), (53, 51840, 101376));

        // When player is OUTSIDE indoor map 9003, resolve_teleport_target redirects to entrance on 53.
        let mut indoor_quest = indoor_only;
        indoor_quest.world_names.insert(9003, "Phòng Bí Mật".into());
        indoor_quest.datau_tables = DatauTables {
            findmaps: DatauTab::parse("TaskID\tMapID\tTaskInfo1\tNum\tMapType\n4001\t9003\tPhòng Bí Mật\t5\t1"),
            ..Default::default()
        };
        let mut dt = CharacterStats::new_wood(&tables);
        dt.tasks.insert(1028, 1);
        dt.tasks.insert(1020, 3);
        dt.tasks.insert(1021, 4);
        dt.tasks.insert(1030, 2);
        dt.tasks.insert(1031, 9003);
        dt.tasks.insert(1032, (5 << 8) | 1);
        dt.tasks.insert(1025, 1);
        let outside_tp = indoor_quest.resolve_teleport_target(53, &dt, "Nhiệm vụ Dã Tẩu (Chuỗi 3)");
        assert_eq!(outside_tp, Some((53, 51840, 101376)));
        // When player is ALREADY INSIDE indoor map 9003, allow direct teleport inside 9003.
        indoor_quest.world_spawns.insert(9003, (12800, 25600));
        let inside_tp = indoor_quest.resolve_teleport_target(9003, &dt, "Nhiệm vụ Dã Tẩu (Chuỗi 3)");
        assert_eq!(inside_tp, Some((9003, 12800, 25600)));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn datau_guide_covers_all_task_types_and_findmaps_teleport() {
        let Some((root, tables, idx)) = build_index_for_worlds(&[1, 53, 78, 193]) else { return };
        let catalog = jx_legacy_loader::load_item_catalog(&root);

        let mut stats = CharacterStats::new_wood(&tables);
        // Not started -> no Dã Tẩu entry
        assert!(
            idx.build_entries(53, &stats)
                .iter()
                .all(|e| !e.title.contains("Dã Tẩu"))
        );

        // Course 2 -> ready to claim reward at Dã Tẩu
        stats.tasks.insert(1028, 2);
        stats.tasks.insert(1020, (1 << 16) | (2 << 8) | 5); // 400 + 40 + 5 = 445
        let ready = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Dã Tẩu (Chuỗi 445)")
            .expect("datau ready entry");
        assert_eq!(ready.status, "ready");
        assert!(ready.location.contains("Dã Tẩu"));
        assert!(idx.resolve_teleport_target(53, &stats, &ready.title).is_some());

        // Type 1: buygoods (row 2 -> Tiệm Thợ rèn Tương Dương, Thanh Phong Kiếm (Kim))
        stats.tasks.insert(1028, 1);
        stats.tasks.insert(1021, 1);
        stats.tasks.insert(1030, 2);
        let t1 = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 1");
        assert_eq!(t1.status, "active");
        assert!(t1.location.contains("Tương Dương"), "t1 loc: {}", t1.location);
        let smith = idx.shop_npcs.get(&(78, "smith")).expect("Tương Dương smith NPC indexed");
        let (sx, sy) = vl1_coord(smith.x, smith.y);
        assert!(
            t1.location.contains(&format!("({sx}, {sy})")),
            "expected live smith coords ({sx}, {sy}) in t1 loc: {}",
            t1.location
        );
        assert_eq!(
            idx.resolve_teleport_target(53, &stats, &t1.title),
            Some((78, smith.x, smith.y))
        );
        // Once the matching item is in the bag, buygoods switches to ready (1/1) and routes to Dã Tẩu.
        let mut sword = catalog
            .make_lua_item(0, 0, 0, 3, 0, 901_001)
            .expect("Thanh Phong Kiếm (0,0,0,lv3,Kim) must exist");
        sword.level = 3;
        sword.series = 0;
        stats.bag.push(sword.clone());
        let t1_ready = idx
            .build_entries(78, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 1 ready");
        assert_eq!(t1_ready.status, "ready");
        assert!(t1_ready.desc.contains("(1/1)"), "t1 ready desc: {}", t1_ready.desc);
        assert!(t1_ready.location.contains("Dã Tẩu"), "t1 ready loc: {}", t1_ready.location);
        assert_eq!(
            idx.resolve_teleport_target(78, &stats, &t1_ready.title).map(|t| t.0),
            Some(78)
        );
        // From a map without Dã Tẩu (193 Vũ Di Sơn), routes to Ba Lăng Huyện (53).
        assert_eq!(
            idx.resolve_teleport_target(193, &stats, &t1_ready.title).map(|t| t.0),
            Some(53)
        );
        stats.bag.clear();

        // Type 2: findgoods
        stats.tasks.insert(1021, 2);
        stats.tasks.insert(1030, 2);
        let t2 = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 2");
        assert!(t2.desc.contains("Tìm vật phẩm:"), "t2 desc: {}", t2.desc);

        // Type 3: showgoods
        stats.tasks.insert(1021, 3);
        stats.tasks.insert(1030, 2);
        let t3 = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 3");
        assert!(t3.desc.contains("tăng sinh lực"), "t3 desc: {}", t3.desc);
        let mut hp_item = sword;
        hp_item.magic.push(crate::item::MagicLine {
            attr_id: 85,
            val: 25,
            param3: 0,
        });
        stats.bag.push(hp_item);
        let t3_ready = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 3 ready");
        assert_eq!(t3_ready.status, "ready");
        assert!(t3_ready.desc.contains("(1/1)"), "t3 ready desc: {}", t3_ready.desc);
        stats.bag.clear();

        // Type 4: findmaps (hunting map 193 Vũ Di Sơn, 1/5 -> warp to 193; 5/5 -> return to Dã Tẩu)
        stats.tasks.insert(1021, 4);
        stats.tasks.insert(1030, 2);
        stats.tasks.insert(1031, 193);
        stats.tasks.insert(1032, (5 << 8) | 1);
        stats.tasks.insert(1025, 1);
        let t4_hunt = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 4 hunt");
        assert_eq!(t4_hunt.status, "active");
        assert!(t4_hunt.desc.contains("(1/5)"), "t4 desc: {}", t4_hunt.desc);
        assert!(
            t4_hunt.location.contains("Bãi quái — "),
            "expected monster spot label in t4 loc: {}",
            t4_hunt.location
        );
        let spot = *idx.world_monster_spots.get(&193).expect("world 193 monster spot");
        let tp_hunt = idx
            .resolve_teleport_target(53, &stats, &t4_hunt.title)
            .expect("findmaps teleport to hunting map");
        assert_eq!(tp_hunt, (193, spot.0, spot.1));

        stats.tasks.insert(1025, 5);
        let t4_done = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 4 done");
        assert_eq!(t4_done.status, "ready");
        assert!(t4_done.location.contains("Dã Tẩu"), "t4 done loc: {}", t4_done.location);
        let tp_ret = idx
            .resolve_teleport_target(193, &stats, &t4_done.title)
            .expect("findmaps return teleport");
        assert_eq!(tp_ret.0, 53);

        // Type 5: upground
        stats.tasks.insert(1021, 5);
        stats.tasks.insert(1030, 2);
        stats.tasks.insert(1033, stats.level);
        stats.tasks.insert(1034, (stats.exp % 100_000) as i32);
        stats.tasks.insert(2574, (stats.exp / 100_000) as i32);
        let t5 = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 5");
        assert!(t5.desc.contains("Kinh nghiệm"), "t5 desc: {}", t5.desc);

        // Type 6: worldmaps
        stats.tasks.insert(1021, 6);
        stats.tasks.insert(1030, 2);
        stats.tasks.insert(1027, 0);
        let t6 = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title.contains("Dã Tẩu"))
            .expect("type 6");
        assert!(t6.desc.contains("Sơn Hà Xã Tắc"), "t6 desc: {}", t6.desc);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn seven_sects_detailed_objectives_resolve_live_targets() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[
            11, 13, 21, 25, 37, 45, 50, 53, 59, 60, 80, 103, 111, 115, 131, 183, 193,
        ]) else {
            return;
        };

        let cases: &[(&str, i32, i32, &str, &str)] = &[
            ("tianwang", 3, 10, "Kê Huyết Thạch", "Thiên Vương Đảo Sơn Động"),
            ("shaolin", 7, 10, "Kim Liên Hoa", "Mộc Nhân Hạng"),
            ("tangmen", 2, 10, "Thục Tú", "Thành Đô"),
            ("emei", 1, 10, "nửa gương đồng", "Nga Mi"),
            ("gaibang", 8, 10, "4 loại rượu", "Dương Châu"),
            ("tianren", 4, 10, "Thất Sát Lệnh Bài", "Thất Sát Động"),
            ("kunlun", 9, 10, "vị thuốc", "Dược Vương Cốc"),
        ];

        for &(faction, task_id, tier, desc_kw, loc_kw) in cases {
            let mut stats = CharacterStats::new_wood(&tables);
            stats.level = tier;
            stats.faction = faction.into();
            stats.tasks.insert(task_id, tier * 256 + 10);
            let entries = idx.build_entries(53, &stats);
            let q = entries
                .iter()
                .find(|e| e.title.contains(&format!("cấp {tier}")) && e.status == "active")
                .unwrap_or_else(|| panic!("missing active {faction} lv{tier}"));
            assert!(
                q.desc.contains(desc_kw),
                "{faction} lv{tier} unexpected desc: {}",
                q.desc
            );
            assert!(
                q.location.contains(loc_kw),
                "{faction} lv{tier} unexpected loc: {}",
                q.location
            );
            assert!(
                !q.desc.contains("Đang thực hiện nhiệm vụ cấp"),
                "{faction} lv{tier} still using generic fallback: {}",
                q.desc
            );
        }

        // Verify live monster coord resolution & teleport on loaded maps (Mộc Nhân Hạng 111 / Thất Sát Động 50 / Dương Châu 80)
        let mut sl = CharacterStats::new_wood(&tables);
        sl.level = 10;
        sl.faction = "shaolin".into();
        sl.tasks.insert(7, 10 * 256 + 10);
        let sl_q = idx
            .build_entries(103, &sl)
            .into_iter()
            .find(|e| e.title.contains("Thiếu Lâm cấp 10"))
            .expect("shaolin lv10");
        assert!(sl_q.location.contains('('), "shaolin lv10 missing live coords: {}", sl_q.location);
        assert!(
            idx.resolve_teleport_target(103, &sl, &sl_q.title).is_some(),
            "shaolin lv10 should resolve teleport target from {}",
            sl_q.location
        );

        let mut gb = CharacterStats::new_wood(&tables);
        gb.level = 10;
        gb.faction = "gaibang".into();
        gb.tasks.insert(8, 10 * 256 + 10);
        let gb_q = idx
            .build_entries(115, &gb)
            .into_iter()
            .find(|e| e.title.contains("Cái Bang cấp 10"))
            .expect("gaibang lv10");
        assert!(gb_q.location.contains("Dương Châu ("), "gaibang lv10 missing live coords: {}", gb_q.location);
        assert_eq!(
            idx.resolve_teleport_target(115, &gb, &gb_q.title).map(|t| t.0),
            Some(80)
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn resolve_teleport_target_choice_distinguishes_metal_sects() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[53]) else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.series = 0; // Hệ Kim: Thiếu Lâm · Thiên Vương Bang
        stats.level = 10;
        stats.faction.clear();

        let entry = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title == "Nhập môn phái (Cấp 10)")
            .expect("join sect entry");
        assert!(
            entry.location.contains("Thiếu Lâm:") && entry.location.contains("Thiên Vương Bang:"),
            "unexpected metal sect location: {}",
            entry.location
        );
        assert!(
            !entry.location.contains("Thiếu Lâm / Thiên Vương"),
            "old combined label should be replaced: {}",
            entry.location
        );
        let tp0 = idx
            .resolve_teleport_target_choice(53, &stats, "Nhập môn phái (Cấp 10)", 0)
            .expect("choice 0 (Thiếu Lâm)");
        let tp1 = idx
            .resolve_teleport_target_choice(53, &stats, "Nhập môn phái (Cấp 10)", 1)
            .expect("choice 1 (Thiên Vương Bang)");
        assert_ne!(tp0, tp1, "Thiếu Lâm and Thiên Vương Sứ giả must resolve to distinct coords");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn resolve_teleport_target_choice_distinguishes_fire_sects() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[53]) else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.series = 3; // Hệ Hỏa: Cái Bang · Thiên Nhẫn Giáo
        stats.level = 10;
        stats.faction.clear();

        let entry = idx
            .build_entries(53, &stats)
            .into_iter()
            .find(|e| e.title == "Nhập môn phái (Cấp 10)")
            .expect("join sect entry");
        assert!(
            entry.location.contains("Cái Bang:") && entry.location.contains("Thiên Nhẫn Giáo:"),
            "unexpected fire sect location: {}",
            entry.location
        );
        let tp0 = idx
            .resolve_teleport_target_choice(53, &stats, "Nhập môn phái (Cấp 10)", 0)
            .expect("choice 0 (Cái Bang)");
        let tp1 = idx
            .resolve_teleport_target_choice(53, &stats, "Nhập môn phái (Cấp 10)", 1)
            .expect("choice 1 (Thiên Nhẫn Giáo)");
        assert_eq!(tp0.0, 53);
        assert_eq!(tp1.0, 53);
        assert_ne!(tp0, tp1, "Cái Bang and Thiên Nhẫn Sứ giả must resolve to distinct coords");
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn indoor_monster_quest_shows_outdoor_doorway_outside_and_monster_coords_inside() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[59, 60, 65]) else { return };
        let mut stats = CharacterStats::new_wood(&tables);
        stats.series = 0;
        stats.level = 10;
        stats.faction = "tianwang".into();
        stats.tasks.insert(3, 10 * 256 + 10);

        let q_out = idx
            .build_entries(59, &stats)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 10")
            .expect("tianwang lv10 outside");
        assert!(
            q_out.location.contains("Cửa vào ") && q_out.location.contains("Thiên Vương Đảo ("),
            "expected outdoor doorway when outside cave 65, got: {}",
            q_out.location
        );
        assert_eq!(
            idx.resolve_teleport_target(59, &stats, &q_out.title).map(|t| t.0),
            Some(59)
        );

        let q_in = idx
            .build_entries(65, &stats)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 10")
            .expect("tianwang lv10 inside");
        assert!(
            !q_in.location.contains("Cửa vào ") && q_in.location.contains('('),
            "expected indoor monster coords when inside cave 65, got: {}",
            q_in.location
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn resolve_teleport_target_choice_cycles_multiple_coords_in_single_location() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[81, 90]) else { return };
        let parsed = idx.parse_all_world_coords(
            "Quái giữ Họa Mi thảo: Phục Ngưu Sơn Đông (202, 207), (217, 191), (217, 198)",
        );
        assert_eq!(
            parsed,
            vec![(90, 202, 207), (90, 217, 191), (90, 217, 198)]
        );

        let mut stats = CharacterStats::new_wood(&tables);
        stats.level = 30;
        stats.faction = "wudang".into();
        stats.tasks.insert(5, 30 * 256 + 10);

        let entry = idx
            .build_entries(90, &stats)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Võ Đang cấp 30")
            .expect("wudang lv30 entry");
        let pts = idx.parse_all_world_coords(&entry.location);
        assert!(
            pts.len() >= 2,
            "expected multiple coords for Võ Đang lv30, got: {}",
            entry.location
        );

        let tp0 = idx
            .resolve_teleport_target_choice(90, &stats, &entry.title, 0)
            .expect("choice 0");
        let tp1 = idx
            .resolve_teleport_target_choice(90, &stats, &entry.title, 1)
            .expect("choice 1");
        let tp2 = idx
            .resolve_teleport_target_choice(90, &stats, &entry.title, 2)
            .expect("choice 2");
        let tp_wrap = idx
            .resolve_teleport_target_choice(90, &stats, &entry.title, pts.len())
            .expect("wrapped choice");
        assert_ne!(tp0, tp1);
        assert_ne!(tp1, tp2);
        assert_eq!(tp0, tp_wrap);
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn tianwang_lv10_and_lv20_track_bag_items_and_three_leaders() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[59, 60, 65, 70, 71]) else {
            return;
        };

        // Lv10: requires 3 Kê Huyết Thạch (item 91) in bag (genre = 4)
        let mut s10 = CharacterStats::new_wood(&tables);
        s10.series = 0;
        s10.level = 10;
        s10.faction = "tianwang".into();
        s10.tasks.insert(3, 10 * 256 + 20);

        let q10_0 = idx
            .build_entries(65, &s10)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 10")
            .expect("tianwang lv10 (0/3)");
        assert!(q10_0.desc.contains("(0/3)"), "desc: {}", q10_0.desc);

        s10.add_test_quest_item(91, 2);
        let q10_2 = idx
            .build_entries(65, &s10)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 10")
            .expect("tianwang lv10 (2/3)");
        assert!(q10_2.desc.contains("(2/3)"), "desc: {}", q10_2.desc);

        s10.add_test_quest_item(91, 3);
        let q10_3 = idx
            .build_entries(65, &s10)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 10")
            .expect("tianwang lv10 done");
        assert!(
            q10_3.desc.contains("Quay về gặp") && q10_3.desc.contains("3 viên Kê Huyết Thạch"),
            "desc: {}",
            q10_3.desc
        );

        // Lv20: defeat 3 bandit leaders in Bạch Thủy Động (world 71) via TaskTemp(10) bits 1..3
        let mut s20 = CharacterStats::new_wood(&tables);
        s20.series = 0;
        s20.level = 20;
        s20.faction = "tianwang".into();
        s20.tasks.insert(3, 20 * 256 + 50);

        let q20_0 = idx
            .build_entries(71, &s20)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 20")
            .expect("tianwang lv20 (0/3)");
        assert!(
            q20_0.desc.contains("3 tên cầm đầu thổ phỉ")
                && q20_0.desc.contains("(0/3)")
                && q20_0.desc.contains("lá cờ Gấm"),
            "desc: {}",
            q20_0.desc
        );
        let pts_0 = idx.parse_all_world_coords(&q20_0.location);
        assert_eq!(
            pts_0.len(),
            3,
            "expected 3 bandit leader coords inside Bạch Thủy Động, got: {}",
            q20_0.location
        );

        // Mark bit 1 killed (twenemy02_1)
        s20.task_temps.insert(10, 1);
        let q20_1 = idx
            .build_entries(71, &s20)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 20")
            .expect("tianwang lv20 (1/3)");
        assert!(q20_1.desc.contains("(1/3)"), "desc: {}", q20_1.desc);
        let pts_1 = idx.parse_all_world_coords(&q20_1.location);
        assert_eq!(
            pts_1.len(),
            2,
            "expected 2 remaining bandit leader coords, got: {}",
            q20_1.location
        );

        // Once item 92 (Một lá cờ Gấm) is in bag -> return to Dương Hồ
        s20.add_test_quest_item(92, 1);
        let q20_done = idx
            .build_entries(71, &s20)
            .into_iter()
            .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 20")
            .expect("tianwang lv20 done");
        assert!(
            q20_done.desc.contains("Quay về gặp") && q20_done.desc.contains("Cẩm Kỳ"),
            "desc: {}",
            q20_done.desc
        );
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn tianwang_lv40_follows_full_sequence_and_recovery() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[53, 59, 61, 70, 73]) else {
            return;
        };
        let get_q = |world: i32, stats: &CharacterStats| {
            idx.build_entries(world, stats)
                .into_iter()
                .find(|e| e.title == "Nhiệm vụ Thiên Vương Bang cấp 40")
                .expect("tianwang lv40 entry")
        };

        let mut s = CharacterStats::new_wood(&tables);
        s.series = 0;
        s.level = 40;
        s.faction = "tianwang".into();

        // 1. After accepting from Lộ Vân Viễn (40*256+20): MUST go to Ngô Thần Y (map 53), NOT Phục Lưu Động.
        s.tasks.insert(3, 40 * 256 + 20);
        s.tasks.insert(14, 0);
        let q = get_q(61, &s);
        assert!(q.location.contains("Ngô Thần Y") && q.location.contains("Ba Lăng"), "step20 loc: {}", q.location);
        assert!(!q.location.contains("Phục Lưu"), "step20 must not point to Phục Lưu Động: {}", q.location);
        assert_eq!(idx.resolve_teleport_target(61, &s, &q.title).map(|t| t.0), Some(53));

        // 2. After talking to Ngô Thần Y (40*256+50), !has(93): Phục Lưu Động (doorway outside, monster coords inside).
        s.tasks.insert(3, 40 * 256 + 50);
        let q_out = get_q(70, &s);
        assert!(q_out.location.contains("Phục Lưu Động") && q_out.location.contains("Cửa vào"), "out loc: {}", q_out.location);
        let q_in = get_q(73, &s);
        assert!(q_in.location.contains("Phục Lưu Động") && q_in.location.contains('(') && !q_in.location.contains("Cửa vào"), "in loc: {}", q_in.location);

        // 3. Has 93, Task(14) = 0 -> Điếu Ngư Ông (59)
        s.add_test_quest_item(93, 1);
        s.tasks.insert(14, 0);
        let q = get_q(73, &s);
        assert!(q.location.contains("Điếu Ngư Ông"), "sub0 loc: {}", q.location);
        assert_eq!(idx.resolve_teleport_target(73, &s, &q.title).map(|t| t.0), Some(59));

        // 4. Task(14) = 1 -> Thủy Sinh (59)
        s.tasks.insert(14, 1);
        let q = get_q(59, &s);
        assert!(q.location.contains("Thủy Sinh"), "sub1 loc: {}", q.location);

        // 5. Task(14) = 3 -> Hà Tẩu (59)
        s.tasks.insert(14, 3);
        let q = get_q(59, &s);
        assert!(q.location.contains("Hà Tẩu"), "sub3 loc: {}", q.location);

        // 6. Task(14) = 5, !has(148) -> Tiệm Tạp Hóa Ba Lăng Huyện (53)
        s.tasks.insert(14, 5);
        let q = get_q(59, &s);
        assert!(q.location.contains("Tiệm Tạp Hóa Ba Lăng Huyện") && q.desc.contains("500 lượng"), "sub5 buy loc={} desc={}", q.location, q.desc);
        assert_eq!(idx.resolve_teleport_target(59, &s, &q.title).map(|t| t.0), Some(53));

        // 7. Task(14) = 5, has(148) -> Hà Tẩu (59)
        s.add_test_quest_item(148, 1);
        let q = get_q(53, &s);
        assert!(q.location.contains("Hà Tẩu") && q.desc.contains("hạt sen"), "sub5 turnin loc={} desc={}", q.location, q.desc);

        // 8. Task(14) = 7, has(149) -> Thủy Sinh; lost 149 -> Hà Tẩu
        s.remove_test_quest_item(148);
        s.add_test_quest_item(149, 1);
        s.tasks.insert(14, 7);
        let q = get_q(59, &s);
        assert!(q.location.contains("Thủy Sinh") && q.desc.contains("trứng gà"), "sub7 loc={} desc={}", q.location, q.desc);
        s.remove_test_quest_item(149);
        let q = get_q(59, &s);
        assert!(q.location.contains("Hà Tẩu") && q.desc.contains("xin lại"), "sub7 lost loc={} desc={}", q.location, q.desc);

        // 9. Task(14) = 9, has(150) -> Điếu Ngư Ông; lost 150 -> Thủy Sinh
        s.add_test_quest_item(150, 1);
        s.tasks.insert(14, 9);
        let q = get_q(59, &s);
        assert!(q.location.contains("Điếu Ngư Ông") && q.desc.contains("giun đất"), "sub9 loc={} desc={}", q.location, q.desc);
        s.remove_test_quest_item(150);
        let q = get_q(59, &s);
        assert!(q.location.contains("Thủy Sinh") && q.desc.contains("xin lại"), "sub9 lost loc={} desc={}", q.location, q.desc);

        // 10. Task(14) = 10, !has(94) -> Điếu Ngư Ông xin lại rùa Lục Mão
        s.tasks.insert(14, 10);
        let q = get_q(59, &s);
        assert!(q.location.contains("Điếu Ngư Ông") && q.desc.contains("xin lại rùa Lục Mão"), "sub10 lost loc={} desc={}", q.location, q.desc);

        // 11. Unexpected Task(14) -> Điếu Ngư Ông reset
        s.tasks.insert(14, 4);
        let q = get_q(59, &s);
        assert!(q.location.contains("Điếu Ngư Ông"), "sub4 reset loc={} desc={}", q.location, q.desc);

        // 12. Both 93 and 94 -> return to Lộ Vân Viễn (map 61; from outdoor 59 points to doorway on 59)
        s.tasks.insert(14, 10);
        s.add_test_quest_item(94, 1);
        let q = get_q(59, &s);
        assert!(q.desc.contains("Quay về gặp Lộ Vân Viễn"), "done desc: {}", q.desc);
        assert_eq!(idx.resolve_teleport_target(59, &s, &q.title).map(|t| t.0), Some(59));
        let q_in = get_q(61, &s);
        assert_eq!(idx.resolve_teleport_target(61, &s, &q_in.title).map(|t| t.0), Some(61));
    }

    #[test]
    #[cfg_attr(no_server_data, ignore = "cần data/server")]
    fn other_six_sects_bag_items_sequences_and_multimob_tracking() {
        let Some((_root, tables, idx)) = build_index_for_worlds(&[
            11, 13, 21, 25, 37, 45, 50, 51, 52, 80, 103, 111, 115, 131, 176, 177, 178,
        ]) else {
            return;
        };
        let get_q = |world: i32, stats: &CharacterStats, title_kw: &str| {
            idx.build_entries(world, stats)
                .into_iter()
                .find(|e| e.title.contains(title_kw) && e.status == "active")
                .unwrap_or_else(|| panic!("missing active quest containing {title_kw}"))
        };

        // 1. Thiếu Lâm: Lv10 bag item 26, Lv20 5 Man Nhân, Lv50 gà nướng 123
        let mut sl = CharacterStats::new_wood(&tables);
        sl.faction = "shaolin".into();
        sl.level = 10;
        sl.tasks.insert(7, 10 * 256 + 10);
        sl.add_test_quest_item(26, 1);
        assert!(get_q(103, &sl, "Thiếu Lâm cấp 10").desc.contains("Quay về gặp"));

        sl.level = 20;
        sl.tasks.insert(7, 20 * 256 + 64);
        let sl20_0 = get_q(103, &sl, "Thiếu Lâm cấp 20");
        assert!(sl20_0.desc.contains("(0/5)"), "{}", sl20_0.desc);
        sl.tasks.insert(7, 20 * 256 + 64 + 3);
        let sl20_2 = get_q(103, &sl, "Thiếu Lâm cấp 20");
        assert!(sl20_2.desc.contains("(2/5)"), "{}", sl20_2.desc);
        sl.tasks.insert(7, 20 * 256 + 128);
        assert!(get_q(103, &sl, "Thiếu Lâm cấp 20").desc.contains("Quay về gặp"));

        sl.level = 50;
        sl.tasks.insert(7, 50 * 256 + 20);
        sl.add_test_quest_item(123, 1);
        let sl50 = get_q(103, &sl, "Thiếu Lâm cấp 50");
        assert!(sl50.desc.contains("Đem gà nướng giao cho Trừng Tâm"), "{}", sl50.desc);

        // 2. Đường Môn: Lv20 mất 41 lúc step 60, Lv40 đủ chuỗi step 20->40->60->80
        let mut tm = CharacterStats::new_wood(&tables);
        tm.faction = "tangmen".into();
        tm.level = 20;
        tm.tasks.insert(2, 20 * 256 + 60);
        assert!(get_q(25, &tm, "Đường Môn cấp 20").location.contains("Bia đá"));

        tm.level = 40;
        tm.tasks.insert(2, 40 * 256 + 20);
        assert!(get_q(21, &tm, "Đường Môn cấp 40").desc.contains("(0/5)"));
        tm.task_temps.insert(4, 31);
        assert!(get_q(21, &tm, "Đường Môn cấp 40").location.contains("Cảnh Tử Kỳ"));
        tm.tasks.insert(2, 40 * 256 + 40);
        assert!(get_q(21, &tm, "Đường Môn cấp 40").desc.contains("Quay về gặp Đường Dã"));
        tm.tasks.insert(2, 40 * 256 + 60);
        for id in [43, 44, 45, 46, 47] {
            tm.add_test_quest_item(id, 1);
        }
        assert!(get_q(21, &tm, "Đường Môn cấp 40").location.contains("Cảnh Tử Kỳ"));
        tm.tasks.insert(2, 40 * 256 + 80);
        assert!(get_q(21, &tm, "Đường Môn cấp 40").desc.contains("Quay về gặp Đường Dã"));

        // 3. Nga Mi: Lv20 (0/3->2/3), Lv40 full sequence, Lv50 item 23 is given upfront!
        let mut em = CharacterStats::new_wood(&tables);
        em.faction = "emei".into();
        em.level = 20;
        em.tasks.insert(1, 20 * 256 + 50);
        assert!(get_q(13, &em, "Nga Mi cấp 20").desc.contains("(0/3)"));
        em.tasks.insert(1, 20 * 256 + 52);
        assert!(get_q(13, &em, "Nga Mi cấp 20").desc.contains("(2/3)"));

        em.level = 40;
        em.tasks.insert(1, 40 * 256 + 20);
        assert!(get_q(13, &em, "Nga Mi cấp 40").location.contains("Cao nhân ẩn cư"));
        em.tasks.insert(1, 40 * 256 + 40);
        assert!(get_q(11, &em, "Nga Mi cấp 40").location.contains("Chủ Tiêu Cục"));
        em.tasks.insert(1, 40 * 256 + 50);
        for id in [166, 167, 168] {
            em.add_test_quest_item(id, 1);
        }
        assert!(get_q(11, &em, "Nga Mi cấp 40").location.contains("Chủ Tiêu Cục"));
        em.tasks.insert(1, 40 * 256 + 60);
        assert!(get_q(11, &em, "Nga Mi cấp 40").desc.contains("xin lại"));
        em.add_test_quest_item(21, 1);
        assert!(get_q(11, &em, "Nga Mi cấp 40").location.contains("Cao nhân ẩn cư"));
        em.tasks.insert(1, 40 * 256 + 80);
        assert!(get_q(11, &em, "Nga Mi cấp 40").desc.contains("xin lại"));
        em.add_test_quest_item(22, 1);
        assert!(get_q(11, &em, "Nga Mi cấp 40").desc.contains("Quay về gặp"));

        em.level = 50;
        em.tasks.insert(1, 50 * 256 + 50);
        assert!(get_q(13, &em, "Nga Mi cấp 50").desc.contains("xin lại Kim Cang Kinh"));
        em.add_test_quest_item(23, 1);
        let em50 = get_q(11, &em, "Nga Mi cấp 50");
        assert!(em50.location.contains("Từ Vân Pháp Sư"), "{}", em50.location);
        em.tasks.insert(1, 50 * 256 + 60);
        assert!(get_q(11, &em, "Nga Mi cấp 50").location.contains("Phản Tăng"));
        em.tasks.insert(1, 50 * 256 + 80);
        assert!(get_q(13, &em, "Nga Mi cấp 50").desc.contains("Quay về gặp"));

        // 4. Cái Bang: Lv40 step 10->20, Lv50 full sequence
        let mut gb = CharacterStats::new_wood(&tables);
        gb.faction = "gaibang".into();
        gb.level = 40;
        gb.tasks.insert(8, 40 * 256 + 10);
        gb.add_test_quest_item(236, 1);
        assert!(get_q(115, &gb, "Cái Bang cấp 40").desc.contains("Quay về gặp Ngụy Liễu Ông"));
        gb.tasks.insert(8, 40 * 256 + 20);
        assert!(get_q(80, &gb, "Cái Bang cấp 40").location.contains("Trương Tuấn"));

        gb.level = 50;
        gb.tasks.insert(8, 50 * 256 + 10);
        gb.add_test_quest_item(199, 1);
        assert!(get_q(176, &gb, "Cái Bang cấp 50").location.contains("Hoàng Cung Vệ Binh"));
        gb.tasks.insert(8, 50 * 256 + 20);
        assert!(get_q(176, &gb, "Cái Bang cấp 50").location.contains("Trương Tuấn"));
        gb.add_test_quest_item(139, 1);
        assert!(get_q(176, &gb, "Cái Bang cấp 50").location.contains("Hoàng Cung Vệ Binh"));
        assert!(get_q(177, &gb, "Cái Bang cấp 50").location.contains("Tào Công Công"));
        gb.tasks.insert(8, 50 * 256 + 30);
        assert!(get_q(176, &gb, "Cái Bang cấp 50").location.contains("Trương Tuấn"));
        gb.tasks.insert(8, 50 * 256 + 40);
        assert!(get_q(176, &gb, "Cái Bang cấp 50").location.contains("Tiểu Thái Giám"));
        assert!(get_q(177, &gb, "Cái Bang cấp 50").location.contains("Vệ sĩ Hoàng cung"));
        gb.tasks.insert(8, 50 * 256 + 50);
        gb.remove_test_quest_item(199);
        assert!(get_q(177, &gb, "Cái Bang cấp 50").location.contains("Tào Công Công"));
        gb.add_test_quest_item(199, 1);
        assert!(get_q(176, &gb, "Cái Bang cấp 50").location.contains("Trương Tuấn"));
        gb.tasks.insert(8, 50 * 256 + 60);
        assert!(get_q(115, &gb, "Cái Bang cấp 50").desc.contains("Quay về gặp"));

        // 5. Thiên Nhẫn: Lv20 trả Ô Hợp Tát, Lv50 Task(21) bit 1..3, Lv60 Task(28) bit 1..4
        let mut tr = CharacterStats::new_wood(&tables);
        tr.faction = "tianren".into();
        tr.level = 20;
        tr.tasks.insert(4, 20 * 256 + 80);
        tr.add_test_quest_item(58, 1);
        assert!(get_q(45, &tr, "Thiên Nhẫn Giáo cấp 20").desc.contains("Ô Hợp Tát"));
        tr.tasks.insert(4, 20 * 256 + 10);
        assert!(get_q(45, &tr, "Thiên Nhẫn Giáo cấp 20").desc.contains("câu đố"));

        tr.level = 50;
        tr.tasks.insert(4, 50 * 256 + 20);
        tr.tasks.insert(21, 0);
        let tr50_0 = get_q(37, &tr, "Thiên Nhẫn Giáo cấp 50");
        assert!(tr50_0.desc.contains("(0/3)") && tr50_0.desc.contains("lấy chìa khóa"));
        tr.add_test_quest_item(160, 1);
        let tr50_k1 = get_q(37, &tr, "Thiên Nhẫn Giáo cấp 50");
        assert!(tr50_k1.desc.contains("mở cơ quan") && tr50_k1.desc.contains("(0/3)"));
        tr.remove_test_quest_item(160);
        tr.tasks.insert(21, 1);
        let tr50_f2 = get_q(37, &tr, "Thiên Nhẫn Giáo cấp 50");
        assert!(tr50_f2.location.contains("tầng 2") && tr50_f2.desc.contains("(1/3)"));
        tr.tasks.insert(21, 3);
        let tr50_f3 = get_q(37, &tr, "Thiên Nhẫn Giáo cấp 50");
        assert!(tr50_f3.location.contains("tầng 3") && tr50_f3.desc.contains("(2/3)"));

        tr.level = 60;
        tr.tasks.insert(4, 60 * 256 + 50);
        tr.tasks.insert(28, 0);
        assert!(get_q(51, &tr, "Thiên Nhẫn Giáo cấp 60").desc.contains("(0/4)"));
        tr.tasks.insert(28, 3);
        assert!(get_q(51, &tr, "Thiên Nhẫn Giáo cấp 60").desc.contains("(2/4)"));
        tr.tasks.insert(28, 15);
        assert!(get_q(51, &tr, "Thiên Nhẫn Giáo cấp 60").location.contains("Thánh Động 2"));

        // 6. Côn Lôn: Lv30 bag item 111 count >= 3, Lv50 5 Đại Tuyết Quái
        let mut kl = CharacterStats::new_wood(&tables);
        kl.faction = "kunlun".into();
        kl.level = 30;
        kl.tasks.insert(9, 30 * 256 + 10);
        kl.add_test_quest_item(111, 3);
        assert!(get_q(131, &kl, "Côn Lôn cấp 30").desc.contains("Quay về gặp"));

        kl.level = 50;
        kl.tasks.insert(9, 50 * 256 + 64);
        assert!(get_q(131, &kl, "Côn Lôn cấp 50").desc.contains("(0/5)"));
        kl.tasks.insert(9, 50 * 256 + 64 + 7);
        assert!(get_q(131, &kl, "Côn Lôn cấp 50").desc.contains("(3/5)"));
    }
}
