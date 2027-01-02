//! In-game admin `Công cụ thử` (Test Tool) panel extending SHXT dev/testing workflows.
//!
//! Toggle with `Alt + P` or the `GM` button on the top-right HUD quick-bar (`p0_ui.rs`).
//! Access is gated on both sides:
//! - Client only opens the panel and shows the `GM` button after the server sends `admin_flag 1`.
//! - Server validates `JX_ADMIN_CARD_ACCOUNTS` (`is_admin`) on every `test_tool` command.
//!
//! Visual style: classic VLTK window (`524 × 560`) backed by 3-sliced
//! `\spr\ui3\cong_cu_thu\khung_chinh.spr` with an identical-size procedural fallback.
//! Tab Đồ browses the full SHXT 2006 client item catalog (`test_tool_catalog`) in a 10-column
//! `.spr` icon grid using `ui_kit::ItemSlot` + `item_hover` tooltips.
//!
//! SHXT scope: strictly capped at skill 90 (no 120/150+).

use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::bitmap_font::BitmapText;
use crate::files::Files;
use crate::hud_ui::PlayerStats;
use crate::inv_ui::format_magic_line_with_param3;
use crate::minimap::format_scene_pos;
use crate::module::ClientSet;
use crate::test_tool_catalog::{
    fold_vi, CatalogCat, CatalogEntry, ItemSearchMode, TestToolItemCatalog,
};
use crate::ui_kit::{
    hit_test_opt, spawn_item_slot_box, wheel_line_delta, InputOutcome, ItemSlot,
    KeyboardFocusOwner, ModalPromptState, NumberField, ScrollListState, TabBarState, TextField,
    UiKeyboardFocus, UiWindow, UiWindowClosed,
};
use crate::ui_manager::{UiLayer, UiPointerState, UiSurface, UiSurfaceKind};
use crate::{Form, Net, Player};

pub const TEST_TOOL_WINDOW_ID: &str = "test_tool";
pub const TEST_TOOL_FOCUS_KEY: &str = "test_tool";
pub const TEST_TOOL_SIZE: Vec2 = Vec2::new(524.0, 560.0);
/// Draggable crown + crimson title bar height (`y = 0..64`, leaving the 4 main tabs at `y = 66..90`).
pub const HEADER_DRAG_MAX_Y: f32 = 64.0;
/// Draggable header width (`x = 0..486`, leaving `[X]` at the right edge clickable).
pub const HEADER_DRAG_MAX_X: f32 = TEST_TOOL_SIZE.x - 38.0;
const MAX_MAP_BOTS_INPUT: i64 = u32::MAX as i64;

fn new_map_bots_field(n: usize) -> NumberField {
    NumberField::new(0, MAX_MAP_BOTS_INPUT).with_initial((n as i64).min(MAX_MAP_BOTS_INPUT))
}

const PANEL_SPR_PATH: &str = r"\spr\ui3\cong_cu_thu\khung_chinh.spr";
const GRID_COLS: usize = 10;
const GRID_ROWS: usize = 5;
const GRID_CELL_PX: f32 = 46.0;
const GRID_GAP_PX: f32 = 2.0;

// Classic VLTK palette shared across all 4 tabs of `Công cụ thử`.
const TT_BOX_BG: Color = Color::srgba_u8(12, 13, 12, 236);
const TT_BOX_BORDER: Color = Color::srgb_u8(116, 102, 68);
const TT_DIVIDER: Color = Color::srgba_u8(110, 96, 66, 170);
const TT_INPUT_BG: Color = Color::srgba_u8(8, 9, 8, 245);
const TT_TAB_BG: Color = Color::srgba_u8(28, 48, 38, 242);
const TT_TAB_BORDER: Color = Color::srgb_u8(98, 124, 102);
const TT_TAB_ACTIVE_BG: Color = Color::srgb_u8(116, 98, 52);
const TT_TAB_ACTIVE_BORDER: Color = Color::srgb_u8(216, 192, 118);
const TT_BTN_BG: Color = Color::srgba_u8(34, 42, 36, 242);
const TT_BTN_BORDER: Color = Color::srgb_u8(114, 104, 76);
const TT_BTN_ACTIVE: Color = Color::srgb_u8(46, 94, 62);
const TT_BTN_ACTIVE_BORDER: Color = Color::srgb_u8(136, 194, 146);
const TT_BTN_PRIMARY: Color = Color::srgb_u8(146, 44, 28);
const TT_BTN_PRIMARY_BORDER: Color = Color::srgb_u8(218, 114, 86);
const TT_BTN_GOLD: Color = Color::srgb_u8(112, 92, 38);
const TT_BTN_DANGER: Color = Color::srgba_u8(116, 30, 26, 245);
const TT_CLOSE_BG: Color = Color::srgb_u8(112, 36, 26);
const TT_TEXT_GOLD: Color = Color::srgb_u8(242, 220, 140);
const TT_TEXT_LABEL: Color = Color::srgb_u8(204, 196, 168);
const TT_TEXT_MAIN: Color = Color::srgb_u8(242, 238, 226);
const TT_TEXT_MUTED: Color = Color::srgb_u8(162, 156, 138);
const TT_CELL_BG: Color = Color::srgba_u8(9, 10, 9, 248);
const TT_CELL_BORDER: Color = Color::srgb_u8(78, 72, 54);
const TT_CELL_SEL_BORDER: Color = Color::srgb_u8(236, 206, 110);

const SERIES_NAMES: [&str; 5] = ["Kim", "Mộc", "Thủy", "Hỏa", "Thổ"];

/// `0` = Reset về chữ trắng (`faction none`), `1..=10` = faction index `0..=9`.
const FACTION_CHOICES: [(&str, &str); 11] = [
    ("Reset về chữ trắng", "none"),
    ("Thiếu Lâm (Kim)", "0"),
    ("Thiên Vương (Kim)", "1"),
    ("Đường Môn (Mộc)", "2"),
    ("Ngũ Độc (Mộc)", "3"),
    ("Nga Mi (Thủy)", "4"),
    ("Thúy Yên (Thủy)", "5"),
    ("Cái Bang (Hỏa)", "6"),
    ("Thiên Nhẫn (Hỏa)", "7"),
    ("Võ Đang (Thổ)", "8"),
    ("Côn Lôn (Thổ)", "9"),
];

const POINT_KINDS: [(&str, &str); 4] = [
    ("Kỹ năng", "skill"),
    ("Tiềm năng", "attr"),
    ("Danh vọng", "repute"),
    ("Lãnh đạo", "lead"),
];

const MAP_GROUPS: [&str; 6] = [
    "Tất cả",
    "Thành / Thôn",
    "Bãi luyện công",
    "Môn phái",
    "Động / Bãi phụ",
    "Đảo / Khác",
];

const SMALL_GOLD_BOSSES: [(&str, &str); 10] = [
    ("Ngẫu nhiên", "random"),
    ("Đạo Thanh Chân Nhân", "562"),
    ("Gia Luật Tị Ly", "563"),
    ("Hoàn Nhan Tuyết Y", "564"),
    ("Đoan Mộc Duệ", "565"),
    ("Cổ Bách", "566"),
    ("Chung Linh Tú", "567"),
    ("Hà Linh Phiêu", "568"),
    ("Lam Y Y", "582"),
    ("Mạnh Thương Lương", "583"),
];

const BIG_GOLD_BOSSES: [(&str, &str); 11] = [
    ("Ngẫu nhiên", "random"),
    ("Vương Tá", "739"),
    ("Huyền Giác Đại Sư", "740"),
    ("Đường Bất Nhiễm", "741"),
    ("Bạch Doanh Doanh", "742"),
    ("Thanh Tuyệt Sư Thái", "743"),
    ("Yên Hiểu Trái", "744"),
    ("Hà Nhân Ngã", "745"),
    ("Đơn Tư Nam", "746"),
    ("Tuyền Cơ Tử", "747"),
    ("Hàn Mông", "748"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TestToolTab {
    #[default]
    Character,
    Item,
    Map,
    Monster,
}

impl TestToolTab {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Character, "Nhân vật"),
        (Self::Item, "Đồ"),
        (Self::Map, "Bản đồ"),
        (Self::Monster, "Quái"),
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|(t, _)| *t == self).unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemViewMode {
    #[default]
    Grid,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropdownId {
    PointKind,
    Faction,
    ItemSearchMode,
    MobSeries,
    BossHk,
    CustomAttr(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputId {
    Level,
    Exp,
    Silver,
    Points,
    ItemQuery,
    ItemQty,
    CustomVal(usize),
    MapQuery,
    MapBots,
    TpX,
    TpY,
    MobQuery,
    MobLevel,
    MobCount,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct MagicOpt {
    pub attr_id: u16,
    pub req_level: i32,
    pub min_val: i32,
    pub max_val: i32,
    pub min_val3: i32,
    pub max_val3: i32,
}

#[derive(Clone, Debug)]
pub struct CustomLineChoice {
    pub attr_id: u16,
    pub req_level: i32,
    pub val: NumberField,
}

#[derive(Clone, Debug)]
pub struct MapRow {
    pub world_id: i32,
    pub group: String,
    pub name: String,
    pub min_lv: i32,
    pub max_lv: i32,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct MobRow {
    pub template_id: i32,
    pub here: bool,
    pub series: i32,
    pub kind: i32,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DevFlagsState {
    pub god: bool,
    pub one_hit: bool,
    pub no_mana: bool,
    pub no_cd: bool,
    pub no_spawn: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarId {
    ItemGrid,
    ItemList,
    MapList,
    MobList,
    Dropdown,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollTrack(pub ScrollbarId);

#[derive(Resource, Default)]
struct TestToolAssets {
    panel_bg: Option<Handle<Image>>,
}

#[derive(Resource, Clone, Debug)]
pub struct TestToolState {
    pub is_admin: bool,
    pub open: bool,
    pub tab: TestToolTab,
    pub dirty: bool,
    pub status: String,
    pub focused: Option<InputId>,
    pub open_dropdown: Option<DropdownId>,
    pub dropdown_scroll: ScrollListState,
    pub dragging_scrollbar: Option<ScrollbarId>,
    pub flags: DevFlagsState,

    // Character tab
    pub level_in: NumberField,
    pub exp_in: NumberField,
    pub silver_in: NumberField,
    pub points_kind: usize,
    pub points_in: NumberField,
    pub faction_idx: usize,

    // Item tab (client-side catalog + 10-col .spr grid)
    pub item_cat: CatalogCat,
    pub item_search_mode: ItemSearchMode,
    pub item_view_mode: ItemViewMode,
    pub item_query: TextField,
    pub item_qty: NumberField,
    pub item_filtered: Vec<usize>,
    pub item_filter_ready: bool,
    pub item_grid_row_offset: usize,
    pub item_list_scroll: ScrollListState,
    pub item_selected: Option<String>,
    pub custom_open: bool,
    pub custom_series: u8,
    pub custom_opts: [Vec<MagicOpt>; 6],
    pub custom_opts_building: Option<(usize, Vec<MagicOpt>)>,
    pub custom_lines: [Option<CustomLineChoice>; 6],

    // Map tab
    pub map_query: TextField,
    pub map_group: usize,
    pub map_rows: Vec<MapRow>,
    pub map_building: Vec<MapRow>,
    pub map_scroll: ScrollListState,
    pub map_loaded: bool,
    pub map_bots_n: usize,
    pub map_bots_input: NumberField,
    pub map_bots_active: usize,
    pub map_bots_queried: bool,
    pub tp_x: NumberField,
    pub tp_y: NumberField,
    pub click_tp: bool,

    // Monster tab
    pub mob_query: TextField,
    pub mob_rows: Vec<MobRow>,
    pub mob_building: Vec<MobRow>,
    pub mob_scroll: ScrollListState,
    pub mob_selected: Option<i32>,
    pub mob_loaded: bool,
    pub mob_level: NumberField,
    pub mob_count: NumberField,
    pub mob_series: i32, // -1 = random, 0..=4 = element
    pub mob_boss: bool,
    pub mob_aggro: bool,
    pub mob_alive: usize,
    pub mob_boss_count: usize,
    pub boss_hk_big: bool,
    pub boss_hk_idx: usize,

    // Live refresh signatures
    last_stats_sig: (i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, u8),
    last_pos_sig: (i32, i32, i32),
}

impl Default for TestToolState {
    fn default() -> Self {
        Self {
            is_admin: false,
            open: false,
            tab: TestToolTab::Character,
            dirty: true,
            status: String::new(),
            focused: None,
            open_dropdown: None,
            dropdown_scroll: ScrollListState::new(9),
            dragging_scrollbar: None,
            flags: DevFlagsState::default(),

            level_in: NumberField::new(1, 200).with_initial(90).with_max_digits(3),
            exp_in: NumberField::new(1, 2_000_000_000).with_initial(100_000).with_max_digits(10),
            silver_in: NumberField::new(1, 2_000_000_000).with_initial(100_000).with_max_digits(10),
            points_kind: 0,
            points_in: NumberField::new(1, 100_000).with_initial(100).with_max_digits(9),
            faction_idx: 0,

            item_cat: CatalogCat::MagicScript,
            item_search_mode: ItemSearchMode::Name,
            item_view_mode: ItemViewMode::Grid,
            item_query: TextField::new().with_max_bytes(64).with_allow_spaces(true),
            item_qty: NumberField::new(1, 99).with_initial(1).with_max_digits(2),
            item_filtered: Vec::new(),
            item_filter_ready: false,
            item_grid_row_offset: 0,
            item_list_scroll: ScrollListState::new(9),
            item_selected: None,
            custom_open: false,
            custom_series: 0,
            custom_opts: Default::default(),
            custom_opts_building: None,
            custom_lines: Default::default(),

            map_query: TextField::new().with_max_bytes(64).with_allow_spaces(true),
            map_group: 0,
            map_rows: Vec::new(),
            map_building: Vec::new(),
            map_scroll: ScrollListState::new(9),
            map_loaded: false,
            map_bots_n: 0,
            map_bots_input: new_map_bots_field(0),
            map_bots_active: 0,
            map_bots_queried: false,
            tp_x: NumberField::new(0, 9999).with_initial(200).with_max_digits(4),
            tp_y: NumberField::new(0, 9999).with_initial(200).with_max_digits(4),
            click_tp: false,

            mob_query: TextField::new().with_max_bytes(64).with_allow_spaces(true),
            mob_rows: Vec::new(),
            mob_building: Vec::new(),
            mob_scroll: ScrollListState::new(8),
            mob_selected: None,
            mob_loaded: false,
            mob_level: NumberField::new(0, 200).with_initial(0).with_max_digits(3),
            mob_count: NumberField::new(1, 50).with_initial(5).with_max_digits(2),
            mob_series: -1,
            mob_boss: false,
            mob_aggro: false,
            mob_alive: 0,
            mob_boss_count: 0,
            boss_hk_big: false,
            boss_hk_idx: 0,

            last_stats_sig: (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0),
            last_pos_sig: (0, 0, 0),
        }
    }
}

impl TestToolState {
    pub fn tab_bar(&self) -> TabBarState {
        let mut bar = TabBarState::new(TestToolTab::ALL.len());
        bar.select(self.tab.index());
        bar
    }

    pub fn toggle(&mut self) {
        if !self.is_admin {
            return;
        }
        self.open = !self.open;
        if self.open {
            self.map_bots_queried = false;
        } else {
            if self.focused == Some(InputId::MapBots) {
                self.map_bots_input = new_map_bots_field(self.map_bots_n);
            }
            self.focused = None;
            self.open_dropdown = None;
            self.dragging_scrollbar = None;
        }
        self.dirty = true;
    }

    pub fn close(&mut self) {
        if self.open || self.focused.is_some() || self.open_dropdown.is_some() || self.dragging_scrollbar.is_some() {
            if self.focused == Some(InputId::MapBots) {
                self.map_bots_input = new_map_bots_field(self.map_bots_n);
            }
            self.open = false;
            self.focused = None;
            self.open_dropdown = None;
            self.dragging_scrollbar = None;
            self.dirty = true;
        }
    }

    pub fn reset_session(&mut self) {
        *self = Self::default();
    }

    pub fn current_map_name(&self, world_id: i32) -> String {
        self.map_rows
            .iter()
            .find(|m| m.world_id == world_id)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| format!("Bản đồ {world_id}"))
    }

    pub fn selected_catalog_entry<'a>(&self, catalog: &'a TestToolItemCatalog) -> Option<&'a CatalogEntry> {
        let key = self.item_selected.as_deref()?;
        catalog.by_key(key)
    }

    pub fn refresh_item_filter(&mut self, catalog: &TestToolItemCatalog) {
        self.item_filtered = catalog.filter(self.item_cat, self.item_search_mode, self.item_query.trimmed());
        self.item_filter_ready = true;
        self.item_grid_row_offset = 0;
        self.item_list_scroll.set_total(self.item_filtered.len());
        self.item_list_scroll.offset = 0;
        let still_present = self.item_selected.as_deref().is_some_and(|sel_key| {
            self.item_filtered
                .iter()
                .any(|&idx| catalog.entries.get(idx).is_some_and(|e| e.key == sel_key))
        });
        if !still_present {
            self.item_selected = self
                .item_filtered
                .first()
                .and_then(|&idx| catalog.entries.get(idx))
                .map(|e| e.key.clone());
            self.custom_open = false;
            self.custom_lines = Default::default();
        }
        self.dirty = true;
    }

    pub fn grid_total_rows(&self) -> usize {
        self.item_filtered.len().div_ceil(GRID_COLS)
    }

    pub fn grid_max_row_offset(&self) -> usize {
        self.grid_total_rows().saturating_sub(GRID_ROWS)
    }

    pub fn scroll_item_grid(&mut self, delta_rows: isize) -> bool {
        let max_off = self.grid_max_row_offset();
        let next = (self.item_grid_row_offset as isize + delta_rows).clamp(0, max_off as isize) as usize;
        if next != self.item_grid_row_offset {
            self.item_grid_row_offset = next;
            true
        } else {
            false
        }
    }

    pub fn selected_mob(&self) -> Option<&MobRow> {
        let id = self.mob_selected?;
        self.mob_rows.iter().find(|r| r.template_id == id)
    }

    pub fn filtered_maps(&self) -> Vec<&MapRow> {
        let group_filter = MAP_GROUPS.get(self.map_group).copied().unwrap_or("Tất cả");
        let tokens = query_tokens(self.map_query.trimmed());
        self.map_rows
            .iter()
            .filter(|m| {
                (group_filter == "Tất cả" || m.group == group_filter)
                    && (tokens.is_empty() || {
                        let hay = fold_vi(&format!("{} {}", m.name, m.world_id));
                        tokens.iter().all(|t| hay.contains(t.as_str()))
                    })
            })
            .collect()
    }

    /// Parses server protocol lines (`admin_flag ...`, `admin_access ...`, `ok test_tool map_bots ...`, and `tt_*`).
    /// Returns `true` if consumed.
    pub fn handle_line(&mut self, line: &str) -> bool {
        if let Some(rest) = line
            .strip_prefix("admin_flag ")
            .or_else(|| line.strip_prefix("admin_access "))
        {
            let on = rest.trim() == "1";
            self.is_admin = on;
            self.flags = DevFlagsState::default();
            self.click_tp = false;
            if !on {
                self.open = false;
                self.focused = None;
                self.open_dropdown = None;
            }
            self.dirty = true;
            return true;
        }
        if let Some(rest) = line.strip_prefix("ok test_tool map_bots ") {
            let mut parts = rest.split_whitespace();
            if let Some(n) = parts.next().and_then(|s| s.parse::<usize>().ok()) {
                self.map_bots_n = n;
                if self.focused != Some(InputId::MapBots) {
                    self.map_bots_input = new_map_bots_field(n);
                }
                if let Some(active) = parts
                    .next()
                    .and_then(|s| s.strip_prefix("active="))
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    self.map_bots_active = active;
                }
                self.map_bots_queried = true;
                self.dirty = true;
            }
            return true;
        }
        if let Some(rest) = line.strip_prefix("tt_flags ") {
            let nums: Vec<bool> = rest.split_whitespace().map(|v| v == "1").collect();
            if nums.len() >= 5 {
                self.flags = DevFlagsState {
                    god: nums[0],
                    one_hit: nums[1],
                    no_mana: nums[2],
                    no_cd: nums[3],
                    no_spawn: nums[4],
                };
                self.dirty = true;
            }
            return true;
        }
        // Still consume legacy `tt_item*` lines silently if received from server.
        if line.starts_with("tt_item_list_begin ")
            || line.starts_with("tt_item ")
            || line == "tt_item_list_end"
        {
            return true;
        }
        if let Some(rest) = line.strip_prefix("tt_magic_opts_begin ") {
            let slot = rest.trim().parse::<usize>().unwrap_or(0).min(5);
            self.custom_opts_building = Some((slot, Vec::new()));
            return true;
        }
        if let Some(rest) = line.strip_prefix("tt_magic_opt ") {
            let cols: Vec<&str> = rest.split('|').collect();
            if cols.len() >= 6 {
                if let Some((_, list)) = self.custom_opts_building.as_mut() {
                    list.push(MagicOpt {
                        attr_id: cols[0].parse().unwrap_or(0),
                        req_level: cols[1].parse().unwrap_or(1),
                        min_val: cols[2].parse().unwrap_or(0),
                        max_val: cols[3].parse().unwrap_or(0),
                        min_val3: cols[4].parse().unwrap_or(0),
                        max_val3: cols[5].parse().unwrap_or(0),
                    });
                }
            }
            return true;
        }
        if line == "tt_magic_opts_end" {
            if let Some((slot, list)) = self.custom_opts_building.take() {
                self.custom_opts[slot] = list;
                self.dirty = true;
            }
            return true;
        }
        if line == "tt_map_list_begin" {
            self.map_building.clear();
            return true;
        }
        if let Some(rest) = line.strip_prefix("tt_map ") {
            let cols: Vec<&str> = rest.splitn(5, '|').collect();
            if cols.len() == 5 {
                self.map_building.push(MapRow {
                    world_id: cols[0].parse().unwrap_or(0),
                    group: cols[1].to_string(),
                    name: cols[2].to_string(),
                    min_lv: cols[3].parse().unwrap_or(0),
                    max_lv: cols[4].parse().unwrap_or(0),
                });
            }
            return true;
        }
        if line == "tt_map_list_end" {
            self.map_rows = std::mem::take(&mut self.map_building);
            self.map_loaded = true;
            self.map_scroll.set_total(self.filtered_maps().len());
            self.map_scroll.offset = 0;
            self.dirty = true;
            return true;
        }
        if let Some(rest) = line.strip_prefix("tt_mob_status ") {
            let nums: Vec<usize> = rest.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            if nums.len() >= 3 {
                self.mob_alive = nums[0];
                self.mob_boss_count = nums[1];
                self.flags.no_spawn = nums[2] == 1;
                self.dirty = true;
            }
            return true;
        }
        if line == "tt_mob_list_begin" {
            self.mob_building.clear();
            return true;
        }
        if let Some(rest) = line.strip_prefix("tt_mob ") {
            let cols: Vec<&str> = rest.splitn(5, '|').collect();
            if cols.len() == 5 {
                self.mob_building.push(MobRow {
                    template_id: cols[0].parse().unwrap_or(0),
                    here: cols[1] == "1",
                    series: cols[2].parse().unwrap_or(0),
                    kind: cols[3].parse().unwrap_or(0),
                    name: cols[4].to_string(),
                });
            }
            return true;
        }
        if line == "tt_mob_list_end" {
            self.mob_rows = std::mem::take(&mut self.mob_building);
            self.mob_loaded = true;
            self.mob_scroll.set_total(self.mob_rows.len());
            self.mob_scroll.offset = 0;
            if self
                .mob_selected
                .is_none_or(|id| !self.mob_rows.iter().any(|r| r.template_id == id))
            {
                self.mob_selected = self.mob_rows.first().map(|r| r.template_id);
            }
            self.dirty = true;
            return true;
        }
        false
    }
}

pub fn format_van_luong(cash: i32) -> String {
    let neg = cash < 0;
    let abs = cash.unsigned_abs();
    let van = abs / 10_000;
    let luong = abs % 10_000;
    let sign = if neg { "-" } else { "" };
    if van > 0 && luong > 0 {
        format!("{sign}{van} vạn {luong} lượng")
    } else if van > 0 {
        format!("{sign}{van} vạn")
    } else {
        format!("{sign}{luong} lượng")
    }
}

pub fn format_thousands_vi(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let mut out: String = s.chars().take(keep).collect();
    out.push('…');
    out
}

fn query_tokens(query: &str) -> Vec<String> {
    fold_vi(query.trim())
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn magic_attr_label(attr_id: u16) -> String {
    let raw = format_magic_line_with_param3(attr_id, 0, 0);
    raw.replace("+0", "").replace("0%", "").trim().to_string()
}

fn unique_attrs_for_slot(opts: &[MagicOpt], used: &[u16], keep: Option<u16>) -> Vec<u16> {
    let mut ids = Vec::new();
    for o in opts {
        if ids.contains(&o.attr_id) {
            continue;
        }
        if used.contains(&o.attr_id) && keep != Some(o.attr_id) {
            continue;
        }
        ids.push(o.attr_id);
    }
    ids
}

fn levels_for_attr(opts: &[MagicOpt], attr_id: u16) -> Vec<&MagicOpt> {
    let mut rows: Vec<&MagicOpt> = opts.iter().filter(|o| o.attr_id == attr_id).collect();
    rows.sort_by_key(|o| o.req_level);
    rows
}

fn opt_range(opt: &MagicOpt) -> (i32, i32) {
    (opt.min_val.min(opt.max_val), opt.min_val.max(opt.max_val))
}

#[derive(Component)]
pub struct TestToolRoot;

/// Vertically 3-slices a source RGBA panel (`src_w × src_h`) to `(src_w × dst_h)`, preserving
/// `top_cap` rows (crown + crimson header) and `bot_cap` rows (rounded bottom border) without
/// distortion while cleanly extending the uniform dark charcoal middle band.
pub fn vertical_3slice_rgba(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_h: u32,
    top_cap: u32,
    bot_cap: u32,
) -> Option<Image> {
    let row_bytes = (src_w as usize).checked_mul(4)?;
    if src_w == 0
        || src_h <= top_cap + bot_cap
        || dst_h <= top_cap + bot_cap
        || src.len() < row_bytes * (src_h as usize)
    {
        return None;
    }
    let mut out = vec![0u8; row_bytes * (dst_h as usize)];
    let src_mid_h = src_h - top_cap - bot_cap;
    let dst_mid_h = dst_h - top_cap - bot_cap;
    for y in 0..dst_h {
        let src_y = if y < top_cap {
            y
        } else if y >= dst_h - bot_cap {
            src_h - bot_cap + (y - (dst_h - bot_cap))
        } else {
            let rel = y - top_cap;
            top_cap + ((u64::from(rel) * u64::from(src_mid_h)) / u64::from(dst_mid_h)) as u32
        };
        let s0 = (src_y as usize) * row_bytes;
        let d0 = (y as usize) * row_bytes;
        out[d0..d0 + row_bytes].copy_from_slice(&src[s0..s0 + row_bytes]);
    }
    Some(Image::new(
        Extent3d {
            width: src_w,
            height: dst_h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        out,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    ))
}

/// Procedural fallback backdrop matching the `524 × 560` crimson-header + gold-border VLTK frame
/// when `\spr\ui3\cong_cu_thu\khung_chinh.spr` is not present (e.g. CI or un-synced data).
pub fn build_procedural_panel_backdrop(w: u32, h: u32) -> Image {
    let mut data = vec![0u8; (w as usize) * (h as usize) * 4];
    let cx = w as f32 * 0.5;
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            if y < 32 {
                // Subtle gold/crimson crest at top center so layout matches `khung_chinh.spr`.
                let dx = (x as f32 - cx).abs();
                let crest_half_w = (y as f32 * 1.45).min(48.0);
                if y >= 6 && dx <= crest_half_w {
                    let is_edge = (crest_half_w - dx) < 2.0 || y == 6;
                    let is_gem = dx < 7.0 && (y as f32 - 20.0).abs() < 7.0;
                    let (r, g, b) = if is_gem {
                        (182, 28, 28)
                    } else if is_edge {
                        (196, 174, 114)
                    } else {
                        (118, 86, 46)
                    };
                    data[idx] = r;
                    data[idx + 1] = g;
                    data[idx + 2] = b;
                    data[idx + 3] = 248;
                }
                continue;
            }
            if y >= h.saturating_sub(2) {
                continue;
            }
            let on_border = x == 0 || x + 1 == w || y == 32 || y + 3 == h;
            let on_inner = x == 1 || x + 2 == w || y == 33 || y + 4 == h;
            if on_border {
                data[idx] = 192;
                data[idx + 1] = 176;
                data[idx + 2] = 122;
                data[idx + 3] = 250;
            } else if on_inner {
                data[idx] = 56;
                data[idx + 1] = 48;
                data[idx + 2] = 34;
                data[idx + 3] = 245;
            } else if y < 64 {
                // Crimson header gradient (`y = 34..63`)
                let t = (y - 34) as f32 / 30.0;
                data[idx] = (114.0 - t * 62.0) as u8;
                data[idx + 1] = (26.0 - t * 10.0) as u8;
                data[idx + 2] = (24.0 - t * 10.0) as u8;
                data[idx + 3] = 244;
            } else if y == 64 {
                data[idx] = 120;
                data[idx + 1] = 104;
                data[idx + 2] = 70;
                data[idx + 3] = 225;
            } else {
                // Translucent dark charcoal body
                data[idx] = 23;
                data[idx + 1] = 23;
                data[idx + 2] = 21;
                data[idx + 3] = 228;
            }
        }
    }
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        default(),
    )
}

fn ensure_panel_backdrop(
    files: Option<&Files>,
    images: &mut Assets<Image>,
    assets: &mut TestToolAssets,
) -> Handle<Image> {
    if let Some(h) = &assets.panel_bg {
        return h.clone();
    }
    let target_w = TEST_TOOL_SIZE.x as u32;
    let target_h = TEST_TOOL_SIZE.y as u32;
    let img = files
        .and_then(|f| crate::ui::load_spr_frame(f, images, PANEL_SPR_PATH, 0))
        .and_then(|raw_handle| {
            let sliced = images.get(&raw_handle).and_then(|im| {
                let sz = im.texture_descriptor.size;
                im.data
                    .as_deref()
                    .and_then(|bytes| vertical_3slice_rgba(bytes, sz.width, sz.height, target_h, 76, 28))
            });
            images.remove(&raw_handle);
            sliced
        })
        .unwrap_or_else(|| build_procedural_panel_backdrop(target_w, target_h));
    let handle = images.add(img);
    assets.panel_bg = Some(handle.clone());
    handle
}

pub fn is_toggle_hotkey_pressed(keys: &ButtonInput<KeyCode>) -> bool {
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    alt && !ctrl && keys.just_pressed(KeyCode::KeyP)
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropdownBtn {
    Close,
    Scroll(isize),
    Select(DropdownId, usize),
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestToolBtn {
    Close,
    Tab(TestToolTab),
    Focus(InputId),
    OpenDropdown(DropdownId),

    // Character tab
    LevelSetInput,
    LevelDelta(i32),
    ExpPct(i32),
    ExpAddInput,
    SilverVan(i32),
    SilverAddInput,
    PointsAddInput,
    Heal,
    ToggleFlag(&'static str),
    Durability(&'static str),
    SwitchFaction,
    SkillsLearnBasic,
    SkillsMax,
    SkillsReset,
    Skills90Learn,
    Skills90Remove,

    // Item tab
    ItemCat(CatalogCat),
    ItemViewMode(ItemViewMode),
    ItemGridScroll(isize),
    ItemListScroll(isize),
    ItemPick(usize),
    ItemAddSelected,
    ItemCreateRandom,
    BagClearConfirm,
    CustomToggle,
    CustomSeries(u8),
    CustomClearLine(usize),
    CustomStepLv(usize, isize),
    CustomMaxAll,
    CustomCreate,

    // Map tab
    MapGroup(usize),
    MapScroll(isize),
    MapWarp(i32),
    MapBotsApply,
    TpClient,
    ToggleClickTp,

    // Monster tab
    MobSearch,
    MobScroll(isize),
    MobPick(usize),
    ToggleMobBoss,
    ToggleMobAggro,
    MobSpawn,
    MobDummy,
    MobBossZone,
    ToggleBossHkTier,
    BossHkSpawn,
    MobKillAll,
    MobClearAll,
    ToggleNoSpawn,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<TestToolState>()
        .init_resource::<TestToolItemCatalog>()
        .init_resource::<TestToolAssets>()
        .add_systems(
            Update,
            (
                handle_test_tool_input
                    .in_set(ClientSet::Input)
                    .before(crate::ui_manager::handle_escape_key),
                rebuild_test_tool_ui
                    .in_set(ClientSet::Draw)
                    .before(crate::ui_kit::sync_ui_windows),
            ),
        );
}

fn send_cmd(net: Option<&Net>, state: &mut TestToolState, cmd: impl Into<String>) {
    let cmd = cmd.into();
    if let Some(net) = net {
        let _ = net.tx.send(cmd.clone());
    }
    state.status = format!("Gửi: {cmd}");
    state.dirty = true;
}

fn request_magic_opts_for_item(
    net: Option<&Net>,
    state: &mut TestToolState,
    catalog: &TestToolItemCatalog,
) {
    let Some(item) = state.selected_catalog_entry(catalog) else {
        return;
    };
    let series = item.fixed_series.unwrap_or(state.custom_series).min(4);
    let detail = item.detail;
    state.custom_series = series;
    for slot in 0..6 {
        state.custom_opts[slot].clear();
        if let Some(net) = net {
            let _ = net.tx.send(format!("test_tool item_magic_opts {detail} {slot} {series}"));
        }
    }
}

fn dropdown_options(state: &TestToolState, id: DropdownId) -> (String, Vec<String>, Option<usize>) {
    match id {
        DropdownId::PointKind => (
            "Chọn loại điểm".to_string(),
            POINT_KINDS.iter().map(|(l, _)| (*l).to_string()).collect(),
            Some(state.points_kind % POINT_KINDS.len()),
        ),
        DropdownId::Faction => (
            "Chọn môn phái".to_string(),
            FACTION_CHOICES.iter().map(|(l, _)| (*l).to_string()).collect(),
            Some(state.faction_idx % FACTION_CHOICES.len()),
        ),
        DropdownId::ItemSearchMode => (
            "Kiểu tìm kiếm".to_string(),
            ItemSearchMode::ALL.iter().map(|(_, l)| (*l).to_string()).collect(),
            Some(match state.item_search_mode {
                ItemSearchMode::Name => 0,
                ItemSearchMode::Id => 1,
            }),
        ),
        DropdownId::MobSeries => {
            let mut opts = vec!["Ngẫu nhiên".to_string()];
            opts.extend(SERIES_NAMES.iter().map(|s| (*s).to_string()));
            let cur = if state.mob_series < 0 { 0 } else { (state.mob_series + 1) as usize };
            ("Chọn ngũ hành".to_string(), opts, Some(cur))
        }
        DropdownId::BossHk => {
            let opts: Vec<String> = if state.boss_hk_big {
                BIG_GOLD_BOSSES.iter().map(|(n, _)| (*n).to_string()).collect()
            } else {
                SMALL_GOLD_BOSSES.iter().map(|(n, _)| (*n).to_string()).collect()
            };
            let len = opts.len();
            (
                if state.boss_hk_big { "Chọn Boss Đại HK" } else { "Chọn Boss Tiểu HK" }.to_string(),
                opts,
                Some(state.boss_hk_idx % len),
            )
        }
        DropdownId::CustomAttr(slot) => {
            let used: Vec<u16> = state
                .custom_lines
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != slot)
                .filter_map(|(_, l)| l.as_ref().map(|c| c.attr_id))
                .collect();
            let keep = state.custom_lines[slot].as_ref().map(|c| c.attr_id);
            let ids = unique_attrs_for_slot(&state.custom_opts[slot], &used, keep);
            let cur = keep.and_then(|k| ids.iter().position(|&id| id == k));
            let opts = ids.into_iter().map(magic_attr_label).collect();
            (format!("Chọn thuộc tính dòng {}", slot + 1), opts, cur)
        }
    }
}

fn format_btn_cmd(btn: TestToolBtn, state: &TestToolState, current_level: i32) -> Option<String> {
    match btn {
        TestToolBtn::LevelDelta(d) => Some(format!("test_tool level {}", (current_level + d).clamp(1, 200))),
        TestToolBtn::LevelSetInput => Some(format!("test_tool level {}", state.level_in.value().clamp(1, 200))),
        TestToolBtn::ExpPct(pct) => Some(format!("test_tool exp_pct {}", pct.clamp(1, 100))),
        TestToolBtn::ExpAddInput => Some(format!("test_tool exp {}", state.exp_in.value().max(1))),
        TestToolBtn::SilverVan(van) => Some(format!("test_tool silver_van {van}")),
        TestToolBtn::SilverAddInput => Some(format!("test_tool silver {}", state.silver_in.value().max(1))),
        TestToolBtn::PointsAddInput => {
            let (_, kind) = POINT_KINDS[state.points_kind % POINT_KINDS.len()];
            Some(format!("test_tool points {kind} {}", state.points_in.value().max(1)))
        }
        TestToolBtn::Heal => Some("test_tool heal".to_string()),
        TestToolBtn::Durability(mode) => Some(format!("test_tool durability {mode}")),
        TestToolBtn::SwitchFaction => {
            let (_, arg) = FACTION_CHOICES[state.faction_idx % FACTION_CHOICES.len()];
            Some(format!("test_tool faction {arg}"))
        }
        TestToolBtn::SkillsLearnBasic => Some("test_tool skills_learn_basic".to_string()),
        TestToolBtn::SkillsMax => Some("test_tool skills_max".to_string()),
        TestToolBtn::SkillsReset => Some("test_tool skills_reset".to_string()),
        TestToolBtn::Skills90Learn => Some("test_tool skills_90_learn".to_string()),
        TestToolBtn::Skills90Remove => Some("test_tool skills_90_remove".to_string()),
        TestToolBtn::MapWarp(wid) => Some(format!("test_tool map {wid}")),
        TestToolBtn::TpClient => Some(format!("test_tool tp_client {} {}", state.tp_x.value(), state.tp_y.value())),
        TestToolBtn::MobDummy => Some("test_tool mob_dummy".to_string()),
        TestToolBtn::MobBossZone => Some("test_tool mob_boss_zone".to_string()),
        TestToolBtn::MobKillAll => Some("test_tool mob_kill_all".to_string()),
        TestToolBtn::MobClearAll => Some("test_tool mob_clear_all".to_string()),
        TestToolBtn::BossHkSpawn => {
            let (tier, tpl) = if state.boss_hk_big {
                ("big", BIG_GOLD_BOSSES[state.boss_hk_idx % BIG_GOLD_BOSSES.len()].1)
            } else {
                ("small", SMALL_GOLD_BOSSES[state.boss_hk_idx % SMALL_GOLD_BOSSES.len()].1)
            };
            Some(format!("test_tool boss_hk {tier} {tpl}"))
        }
        TestToolBtn::MobSpawn => {
            let mob = state.selected_mob()?;
            Some(format!(
                "test_tool mob_spawn {} {} {} {} {} {}",
                mob.template_id,
                state.mob_level.value(),
                state.mob_count.value().clamp(1, 50),
                state.mob_series,
                u8::from(state.mob_boss),
                u8::from(state.mob_aggro),
            ))
        }
        _ => None,
    }
}

fn ensure_tab_loaded(
    tab: TestToolTab,
    state: &mut TestToolState,
    net: Option<&Net>,
    files: Option<&Files>,
    catalog: &mut TestToolItemCatalog,
) {
    match tab {
        TestToolTab::Character => {
            if let Some(net) = net {
                let _ = net.tx.send("test_tool status".to_string());
            }
        }
        TestToolTab::Item => {
            if let Some(files) = files {
                catalog.ensure_loaded(files);
            }
            if !state.item_filter_ready {
                state.refresh_item_filter(catalog);
            }
        }
        TestToolTab::Map => {
            if !state.map_loaded {
                send_cmd(net, state, "test_tool map_list");
            }
            if !state.map_bots_queried {
                if let Some(net) = net {
                    let _ = net.tx.send("test_tool map_bots_status".to_string());
                }
                state.map_bots_queried = true;
            }
        }
        TestToolTab::Monster => {
            if !state.mob_loaded {
                send_cmd(net, state, format!("test_tool mob_search {}", state.mob_query.trimmed()));
            } else if let Some(net) = net {
                let _ = net.tx.send("test_tool mob_status".to_string());
            }
        }
    }
}

fn build_custom_create_cmd(state: &TestToolState, catalog: &TestToolItemCatalog) -> Option<String> {
    let item = state.selected_catalog_entry(catalog)?;
    let mut parts = item.key.split(':');
    if parts.next()? != "eq" {
        return None;
    }
    let detail = parts.next()?.parse::<u8>().ok()?;
    let particular = parts.next()?.parse::<u8>().ok()?;
    let level = parts.next()?.parse::<i32>().ok()?;
    let series = item.fixed_series.unwrap_or(state.custom_series).min(4);
    let mut cmd = format!("test_tool item_create_custom {detail} {particular} {level} {series}");
    for slot in 0..6 {
        let Some(choice) = state.custom_lines[slot].as_ref() else {
            break;
        };
        cmd.push_str(&format!(" {}:{}:{}", choice.attr_id, choice.req_level, choice.val.value()));
    }
    Some(cmd)
}

fn scrollbar_thumb_metrics(track_h: f32, visible: usize, total: usize) -> (f32, usize) {
    let max_off = total.saturating_sub(visible);
    let thumb_h = if total <= visible || visible == 0 {
        track_h
    } else {
        ((visible as f32 / total as f32) * track_h).clamp(18.0, track_h)
    };
    (thumb_h, max_off)
}

fn scrollbar_offset_from_cursor(
    cursor_y: f32,
    track_top: f32,
    track_h: f32,
    thumb_h: f32,
    max_off: usize,
) -> usize {
    if max_off == 0 {
        return 0;
    }
    let usable = (track_h - thumb_h).max(1.0);
    let ratio = ((cursor_y - track_top - thumb_h * 0.5) / usable).clamp(0.0, 1.0);
    (ratio * (max_off as f32)).round() as usize
}

fn apply_scrollbar_drag(
    state: &mut TestToolState,
    id: ScrollbarId,
    cursor_y: f32,
    track_top: f32,
    track_h: f32,
) -> bool {
    let (visible, total, cur_off) = match id {
        ScrollbarId::ItemGrid => (
            GRID_ROWS,
            state.grid_total_rows(),
            state.item_grid_row_offset,
        ),
        ScrollbarId::ItemList => (
            state.item_list_scroll.visible_rows,
            state.item_filtered.len(),
            state.item_list_scroll.offset,
        ),
        ScrollbarId::MapList => (
            state.map_scroll.visible_rows,
            state.filtered_maps().len(),
            state.map_scroll.offset,
        ),
        ScrollbarId::MobList => (
            state.mob_scroll.visible_rows,
            state.mob_rows.len(),
            state.mob_scroll.offset,
        ),
        ScrollbarId::Dropdown => (
            state.dropdown_scroll.visible_rows,
            state.dropdown_scroll.total_items,
            state.dropdown_scroll.offset,
        ),
    };
    let (thumb_h, max_off) = scrollbar_thumb_metrics(track_h, visible, total);
    let next = scrollbar_offset_from_cursor(cursor_y, track_top, track_h, thumb_h, max_off);
    if next == cur_off {
        return false;
    }
    match id {
        ScrollbarId::ItemGrid => state.item_grid_row_offset = next,
        ScrollbarId::ItemList => state.item_list_scroll.offset = next,
        ScrollbarId::MapList => state.map_scroll.offset = next,
        ScrollbarId::MobList => state.mob_scroll.offset = next,
        ScrollbarId::Dropdown => state.dropdown_scroll.offset = next,
    }
    true
}

#[derive(SystemParam)]
struct TestToolQueries<'w, 's> {
    dd_btn_q: Query<'w, 's, (&'static DropdownBtn, &'static ComputedNode, &'static UiGlobalTransform)>,
    track_q: Query<'w, 's, (&'static ScrollTrack, &'static ComputedNode, &'static UiGlobalTransform)>,
    btn_q: Query<'w, 's, (&'static TestToolBtn, &'static ComputedNode, &'static UiGlobalTransform)>,
}

#[derive(SystemParam)]
struct TestToolLayoutRes<'w> {
    moved_windows: Option<Res<'w, crate::window_drag::MovedWindows>>,
    layout: Option<Res<'w, crate::ui_manager::UiLayoutMetrics>>,
}

#[allow(clippy::too_many_arguments)]
fn handle_test_tool_input(
    form: Res<Form>,
    keys: Res<ButtonInput<KeyCode>>,
    mut kb_events: MessageReader<KeyboardInput>,
    mut wheel_events: MessageReader<MouseWheel>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pointer: ResMut<UiPointerState>,
    mut focus: Option<ResMut<UiKeyboardFocus>>,
    mut modal_prompt: Option<ResMut<ModalPromptState>>,
    files: Option<Res<Files>>,
    stats: Res<PlayerStats>,
    net: Option<Res<Net>>,
    mut catalog: ResMut<TestToolItemCatalog>,
    mut state: ResMut<TestToolState>,
    mut win_closed: MessageReader<UiWindowClosed>,
    queries: TestToolQueries,
) {
    let focus_owner = KeyboardFocusOwner::Custom(TEST_TOOL_FOCUS_KEY);
    for ev in win_closed.read() {
        if ev.id == TEST_TOOL_WINDOW_ID {
            state.close();
            if let Some(f) = focus.as_deref_mut() {
                f.release(focus_owner);
            }
        }
    }
    if !form.in_game {
        if state.open || state.is_admin || state.click_tp {
            state.reset_session();
            if let Some(f) = focus.as_deref_mut() {
                f.release(focus_owner);
            }
        }
        kb_events.clear();
        wheel_events.clear();
        return;
    }

    // Handle active text/number input inside Công cụ thử
    if state.open && state.focused.is_some() {
        let active_id = state.focused.unwrap();
        let mut submit = false;
        let mut cancel = false;
        for ev in kb_events.read() {
            let outcome = match active_id {
                InputId::Level => state.level_in.handle_key(ev),
                InputId::Exp => state.exp_in.handle_key(ev),
                InputId::Silver => state.silver_in.handle_key(ev),
                InputId::Points => state.points_in.handle_key(ev),
                InputId::ItemQuery => state.item_query.handle_key(ev),
                InputId::ItemQty => state.item_qty.handle_key(ev),
                InputId::MapQuery => state.map_query.handle_key(ev),
                InputId::TpX => state.tp_x.handle_key(ev),
                InputId::TpY => state.tp_y.handle_key(ev),
                InputId::MobQuery => state.mob_query.handle_key(ev),
                InputId::MobLevel => state.mob_level.handle_key(ev),
                InputId::MobCount => state.mob_count.handle_key(ev),
                InputId::MapBots => state.map_bots_input.handle_key(ev),
                InputId::CustomVal(slot) => {
                    if let Some(line) = state.custom_lines[slot].as_mut() {
                        line.val.handle_key(ev)
                    } else {
                        InputOutcome::Unchanged
                    }
                }
            };
            match outcome {
                InputOutcome::Changed => {
                    state.dirty = true;
                    if active_id == InputId::ItemQuery {
                        if let Some(files) = files.as_deref() {
                            catalog.ensure_loaded(files);
                        }
                        state.refresh_item_filter(&catalog);
                    } else if active_id == InputId::MapQuery {
                        let total = state.filtered_maps().len();
                        state.map_scroll.set_total(total);
                        state.map_scroll.offset = 0;
                    }
                }
                InputOutcome::Submit => submit = true,
                InputOutcome::Cancel => cancel = true,
                InputOutcome::Unchanged => {}
            }
        }
        if submit {
            state.focused = None;
            if let Some(f) = focus.as_deref_mut() {
                f.release(focus_owner);
            }
            match active_id {
                InputId::ItemQuery => {
                    if let Some(files) = files.as_deref() {
                        catalog.ensure_loaded(files);
                    }
                    state.refresh_item_filter(&catalog);
                }
                InputId::ItemQty => {
                    if let Some(item) = state.selected_catalog_entry(&catalog) {
                        let qty = state.item_qty.value().clamp(1, 99);
                        let key = item.key.clone();
                        send_cmd(net.as_deref(), &mut state, format!("test_tool item_add {key} {qty}"));
                    }
                }
                InputId::MobQuery => {
                    let cmd = format!("test_tool mob_search {}", state.mob_query.trimmed());
                    send_cmd(net.as_deref(), &mut state, cmd);
                }
                InputId::Level => {
                    let cmd = format!("test_tool level {}", state.level_in.value().clamp(1, 200));
                    send_cmd(net.as_deref(), &mut state, cmd);
                }
                InputId::TpX | InputId::TpY => {
                    let cmd = format!("test_tool tp_client {} {}", state.tp_x.value(), state.tp_y.value());
                    send_cmd(net.as_deref(), &mut state, cmd);
                }
                InputId::MapBots => {
                    let n = state.map_bots_input.value().max(0) as usize;
                    state.map_bots_n = n;
                    state.map_bots_input = new_map_bots_field(n);
                    send_cmd(net.as_deref(), &mut state, format!("test_tool map_bots {n}"));
                }
                _ => state.dirty = true,
            }
        } else if cancel {
            if active_id == InputId::MapBots {
                state.map_bots_input = new_map_bots_field(state.map_bots_n);
            }
            state.focused = None;
            if let Some(f) = focus.as_deref_mut() {
                f.release(focus_owner);
            }
            state.dirty = true;
        }
    } else {
        kb_events.clear();
        let kb_busy = focus.as_deref().is_some_and(|f| f.is_blocked());
        if !kb_busy && state.is_admin && is_toggle_hotkey_pressed(&keys) {
            state.toggle();
            if state.open {
                let tab = state.tab;
                ensure_tab_loaded(tab, &mut state, net.as_deref(), files.as_deref(), &mut catalog);
            }
        }
    }

    // Wheel scrolling when pointer is over the panel
    if state.open && pointer.allows(UiSurfaceKind::TestToolPanel) {
        let dy = wheel_line_delta(&mut wheel_events);
        if dy.abs() > 0.0 {
            let changed = if state.open_dropdown.is_some() {
                state.dropdown_scroll.scroll_wheel(dy)
            } else {
                match state.tab {
                    TestToolTab::Item => {
                        if state.custom_open {
                            false
                        } else {
                            match state.item_view_mode {
                                ItemViewMode::Grid => {
                                    let step = if dy > 0.0 { -1 } else { 1 };
                                    state.scroll_item_grid(step)
                                }
                                ItemViewMode::List => state.item_list_scroll.scroll_wheel(dy),
                            }
                        }
                    }
                    TestToolTab::Map => state.map_scroll.scroll_wheel(dy),
                    TestToolTab::Monster => state.mob_scroll.scroll_wheel(dy),
                    TestToolTab::Character => false,
                }
            };
            if changed {
                state.dirty = true;
            }
        }
    } else {
        wheel_events.clear();
    }

    // Scrollbar click-and-drag handling (left press starts drag, hold updates offset smoothly).
    if state.open {
        if mouse.just_pressed(MouseButton::Left)
            && pointer.allows_left(UiSurfaceKind::TestToolPanel)
        {
            if let Some(cur) = pointer.cursor_phys {
                let dd_open = state.open_dropdown.is_some();
                for (track, cn, tf) in &queries.track_q {
                    if dd_open && track.0 != ScrollbarId::Dropdown {
                        continue;
                    }
                    if hit_test_opt(Some(cur), cn, tf) && cn.size.y > 0.0 {
                        pointer.consume_left();
                        state.dragging_scrollbar = Some(track.0);
                        let top = tf.translation.y - cn.size.y * 0.5;
                        if apply_scrollbar_drag(&mut state, track.0, cur.y, top, cn.size.y) {
                            state.dirty = true;
                        }
                        return;
                    }
                }
            }
        }
        if let Some(sb_id) = state.dragging_scrollbar {
            if mouse.pressed(MouseButton::Left) {
                pointer.consume_left();
                if let Some(cur) = pointer.cursor_phys {
                    for (track, cn, tf) in &queries.track_q {
                        if track.0 == sb_id && cn.size.y > 0.0 {
                            let top = tf.translation.y - cn.size.y * 0.5;
                            if apply_scrollbar_drag(&mut state, sb_id, cur.y, top, cn.size.y) {
                                state.dirty = true;
                            }
                            break;
                        }
                    }
                }
                return;
            }
            // Releasing a scrollbar drag clears it and consumes release so no row underneath fires.
            state.dragging_scrollbar = None;
            pointer.consume_left();
            return;
        }
    } else if state.dragging_scrollbar.is_some() {
        state.dragging_scrollbar = None;
    }

    if !state.open || !mouse.just_released(MouseButton::Left) {
        return;
    }
    if !pointer.allows_left(UiSurfaceKind::TestToolPanel) {
        if state.focused.is_some() || state.open_dropdown.is_some() {
            state.focused = None;
            state.open_dropdown = None;
            if let Some(f) = focus.as_deref_mut() {
                f.release(focus_owner);
            }
            state.dirty = true;
        }
        return;
    }

    // Handle active dropdown overlay clicks FIRST so clicks never leak to widgets behind it.
    if state.open_dropdown.is_some() {
        let mut handled_dd = false;
        for (dbtn, cn, tf) in &queries.dd_btn_q {
            if !hit_test_opt(pointer.cursor_phys, cn, tf) {
                continue;
            }
            pointer.consume_left();
            handled_dd = true;
            match *dbtn {
                DropdownBtn::Close => {
                    state.open_dropdown = None;
                    state.dirty = true;
                }
                DropdownBtn::Scroll(d) => {
                    if state.dropdown_scroll.scroll_by(d) {
                        state.dirty = true;
                    }
                }
                DropdownBtn::Select(id, idx) => {
                    match id {
                        DropdownId::PointKind => {
                            state.points_kind = idx % POINT_KINDS.len();
                        }
                        DropdownId::Faction => {
                            state.faction_idx = idx % FACTION_CHOICES.len();
                        }
                        DropdownId::ItemSearchMode => {
                            state.item_search_mode = if idx == 1 {
                                ItemSearchMode::Id
                            } else {
                                ItemSearchMode::Name
                            };
                            if let Some(files) = files.as_deref() {
                                catalog.ensure_loaded(files);
                            }
                            state.refresh_item_filter(&catalog);
                        }
                        DropdownId::MobSeries => {
                            state.mob_series = if idx == 0 { -1 } else { (idx - 1).min(4) as i32 };
                        }
                        DropdownId::BossHk => {
                            let len = if state.boss_hk_big {
                                BIG_GOLD_BOSSES.len()
                            } else {
                                SMALL_GOLD_BOSSES.len()
                            };
                            state.boss_hk_idx = idx % len;
                        }
                        DropdownId::CustomAttr(slot) => {
                            let used: Vec<u16> = state
                                .custom_lines
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| *i != slot)
                                .filter_map(|(_, l)| l.as_ref().map(|c| c.attr_id))
                                .collect();
                            let keep = state.custom_lines[slot].as_ref().map(|c| c.attr_id);
                            let ids = unique_attrs_for_slot(&state.custom_opts[slot], &used, keep);
                            if let Some(&attr_id) = ids.get(idx) {
                                let lvs = levels_for_attr(&state.custom_opts[slot], attr_id);
                                if let Some(opt) = lvs.last() {
                                    let (lo, hi) = opt_range(opt);
                                    state.custom_lines[slot] = Some(CustomLineChoice {
                                        attr_id,
                                        req_level: opt.req_level,
                                        val: NumberField::new(i64::from(lo), i64::from(hi))
                                            .with_initial(i64::from(hi))
                                            .with_max_digits(5),
                                    });
                                }
                            }
                        }
                    }
                    state.open_dropdown = None;
                    state.dirty = true;
                }
            }
            break;
        }
        if handled_dd {
            return;
        }
        state.open_dropdown = None;
        state.dirty = true;
        return;
    }

    let mut hit_any_focus = false;
    for (btn, cn, tf) in &queries.btn_q {
        if !hit_test_opt(pointer.cursor_phys, cn, tf) {
            continue;
        }
        pointer.consume_left();
        if let TestToolBtn::Focus(id) = *btn {
            hit_any_focus = true;
            if state.focused == Some(InputId::MapBots) && id != InputId::MapBots {
                state.map_bots_input = new_map_bots_field(state.map_bots_n);
            }
            if id == InputId::MapBots && state.focused != Some(InputId::MapBots) {
                state.map_bots_input = new_map_bots_field(state.map_bots_n);
            }
            state.focused = Some(id);
            if let Some(f) = focus.as_deref_mut() {
                f.claim(focus_owner);
            }
            state.dirty = true;
            break;
        }

        if state.focused.is_some() {
            if state.focused == Some(InputId::MapBots) && !matches!(*btn, TestToolBtn::MapBotsApply) {
                state.map_bots_input = new_map_bots_field(state.map_bots_n);
            }
            state.focused = None;
            if let Some(f) = focus.as_deref_mut() {
                f.release(focus_owner);
            }
            state.dirty = true;
        }

        match *btn {
            TestToolBtn::Close => state.close(),
            TestToolBtn::Tab(t) => {
                if state.tab != t {
                    state.tab = t;
                    state.open_dropdown = None;
                    if t == TestToolTab::Map {
                        state.map_bots_queried = false;
                    }
                    state.dirty = true;
                    ensure_tab_loaded(t, &mut state, net.as_deref(), files.as_deref(), &mut catalog);
                }
            }
            TestToolBtn::OpenDropdown(id) => {
                let (_, opts, _) = dropdown_options(&state, id);
                state.dropdown_scroll.set_total(opts.len());
                state.dropdown_scroll.offset = 0;
                state.open_dropdown = if state.open_dropdown == Some(id) { None } else { Some(id) };
                state.dirty = true;
            }
            TestToolBtn::ToggleFlag(flag_name) => {
                let next = match flag_name {
                    "god" => {
                        state.flags.god = !state.flags.god;
                        state.flags.god
                    }
                    "one_hit" => {
                        state.flags.one_hit = !state.flags.one_hit;
                        state.flags.one_hit
                    }
                    "no_mana" => {
                        state.flags.no_mana = !state.flags.no_mana;
                        state.flags.no_mana
                    }
                    "no_cd" => {
                        state.flags.no_cd = !state.flags.no_cd;
                        state.flags.no_cd
                    }
                    _ => false,
                };
                send_cmd(net.as_deref(), &mut state, format!("test_tool flag {flag_name} {}", u8::from(next)));
            }
            TestToolBtn::ItemCat(cat) => {
                if state.item_cat != cat || !state.item_filter_ready {
                    state.item_cat = cat;
                    state.custom_open = false;
                    if let Some(files) = files.as_deref() {
                        catalog.ensure_loaded(files);
                    }
                    state.refresh_item_filter(&catalog);
                }
            }
            TestToolBtn::ItemViewMode(mode) => {
                if state.item_view_mode != mode {
                    state.item_view_mode = mode;
                    state.dirty = true;
                }
            }
            TestToolBtn::ItemGridScroll(delta) => {
                if state.scroll_item_grid(delta) {
                    state.dirty = true;
                }
            }
            TestToolBtn::ItemListScroll(delta) => {
                if state.item_list_scroll.scroll_by(delta) {
                    state.dirty = true;
                }
            }
            TestToolBtn::ItemPick(entry_idx) => {
                if let Some(entry) = catalog.entries.get(entry_idx) {
                    let key = entry.key.clone();
                    if state.item_selected.as_deref() != Some(key.as_str()) {
                        state.item_selected = Some(key);
                        state.custom_open = false;
                        state.custom_lines = Default::default();
                        state.dirty = true;
                    }
                }
            }
            TestToolBtn::ItemAddSelected => {
                if let Some(item) = state.selected_catalog_entry(&catalog) {
                    let qty = state.item_qty.value().clamp(1, 99);
                    let key = item.key.clone();
                    send_cmd(net.as_deref(), &mut state, format!("test_tool item_add {key} {qty}"));
                }
            }
            TestToolBtn::ItemCreateRandom => {
                if let Some(item) = state.selected_catalog_entry(&catalog) {
                    let key = item.key.clone();
                    send_cmd(net.as_deref(), &mut state, format!("test_tool item_create_random {key}"));
                }
            }
            TestToolBtn::BagClearConfirm => {
                if let Some(mp) = modal_prompt.as_deref_mut() {
                    let prompt = mp.open_confirm(
                        "test_tool_bag_clear",
                        "Xóa hành trang",
                        "Xóa toàn bộ vật phẩm trong Hành trang F4? Không thể hoàn tác!",
                    );
                    prompt.confirm_label = "Xóa hết".into();
                    prompt.wire_template = Some("test_tool bag_clear".into());
                }
            }
            TestToolBtn::CustomToggle => {
                state.custom_open = !state.custom_open;
                if state.custom_open {
                    state.custom_lines = Default::default();
                    request_magic_opts_for_item(net.as_deref(), &mut state, &catalog);
                }
                state.dirty = true;
            }
            TestToolBtn::CustomSeries(s) => {
                state.custom_series = s.min(4);
                state.custom_lines = Default::default();
                request_magic_opts_for_item(net.as_deref(), &mut state, &catalog);
                state.dirty = true;
            }
            TestToolBtn::CustomClearLine(slot) => {
                for s in slot..6 {
                    state.custom_lines[s] = None;
                }
                state.dirty = true;
            }
            TestToolBtn::CustomStepLv(slot, delta) => {
                if let Some(attr_id) = state.custom_lines[slot].as_ref().map(|c| c.attr_id) {
                    let lvs = levels_for_attr(&state.custom_opts[slot], attr_id);
                    if !lvs.is_empty() {
                        let cur_lv = state.custom_lines[slot].as_ref().unwrap().req_level;
                        let pos = lvs.iter().position(|o| o.req_level == cur_lv).unwrap_or(0);
                        let next_pos = (pos as isize + delta).clamp(0, lvs.len() as isize - 1) as usize;
                        let opt = lvs[next_pos];
                        let (lo, hi) = opt_range(opt);
                        state.custom_lines[slot] = Some(CustomLineChoice {
                            attr_id,
                            req_level: opt.req_level,
                            val: NumberField::new(i64::from(lo), i64::from(hi))
                                .with_initial(i64::from(hi))
                                .with_max_digits(5),
                        });
                        state.dirty = true;
                    }
                }
            }
            TestToolBtn::CustomMaxAll => {
                for slot in 0..6 {
                    if let Some(line) = state.custom_lines[slot].as_mut() {
                        let _ = line.val.set_max();
                    }
                }
                state.dirty = true;
            }
            TestToolBtn::CustomCreate => {
                if let Some(cmd) = build_custom_create_cmd(&state, &catalog) {
                    send_cmd(net.as_deref(), &mut state, cmd);
                }
            }
            TestToolBtn::MapGroup(idx) => {
                state.map_group = idx % MAP_GROUPS.len();
                let total = state.filtered_maps().len();
                state.map_scroll.set_total(total);
                state.map_scroll.offset = 0;
                state.dirty = true;
            }
            TestToolBtn::MapScroll(d) => {
                if state.map_scroll.scroll_by(d) {
                    state.dirty = true;
                }
            }
            TestToolBtn::MapBotsApply => {
                let n = state.map_bots_input.value().max(0) as usize;
                state.map_bots_n = n;
                state.map_bots_input = new_map_bots_field(n);
                send_cmd(net.as_deref(), &mut state, format!("test_tool map_bots {n}"));
            }
            TestToolBtn::ToggleClickTp => {
                state.click_tp = !state.click_tp;
                state.status = format!(
                    "Bấm đất = dịch chuyển: {}",
                    if state.click_tp { "Bật" } else { "Tắt" }
                );
                state.dirty = true;
            }
            TestToolBtn::MobSearch => {
                let cmd = format!("test_tool mob_search {}", state.mob_query.trimmed());
                send_cmd(net.as_deref(), &mut state, cmd);
            }
            TestToolBtn::MobScroll(d) => {
                if state.mob_scroll.scroll_by(d) {
                    state.dirty = true;
                }
            }
            TestToolBtn::MobPick(idx) => {
                if let Some(row) = state.mob_rows.get(idx) {
                    state.mob_selected = Some(row.template_id);
                    state.dirty = true;
                }
            }
            TestToolBtn::ToggleMobBoss => {
                state.mob_boss = !state.mob_boss;
                state.dirty = true;
            }
            TestToolBtn::ToggleMobAggro => {
                state.mob_aggro = !state.mob_aggro;
                state.dirty = true;
            }
            TestToolBtn::ToggleBossHkTier => {
                state.boss_hk_big = !state.boss_hk_big;
                state.boss_hk_idx = 0;
                state.dirty = true;
            }
            TestToolBtn::ToggleNoSpawn => {
                let next = !state.flags.no_spawn;
                send_cmd(net.as_deref(), &mut state, format!("test_tool mob_no_spawn {}", u8::from(next)));
            }
            other => {
                if let Some(cmd) = format_btn_cmd(other, &state, stats.level) {
                    send_cmd(net.as_deref(), &mut state, cmd);
                }
            }
        }
        break;
    }

    if !hit_any_focus && state.focused.is_some() && !pointer.left_consumed {
        if state.focused == Some(InputId::MapBots) {
            state.map_bots_input = new_map_bots_field(state.map_bots_n);
        }
        state.focused = None;
        if let Some(f) = focus.as_deref_mut() {
            f.release(focus_owner);
        }
        state.dirty = true;
    }
}

fn spawn_btn(
    parent: &mut ChildSpawnerCommands,
    label: impl Into<String>,
    action: TestToolBtn,
    bg: Color,
    border: Color,
) {
    parent
        .spawn((
            action,
            Node {
                padding: UiRect::axes(Val::Px(7.0), Val::Px(2.5)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(2.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border),
        ))
        .with_children(|b| {
            b.spawn(BitmapText::label(label, 9.5, TT_TEXT_MAIN));
        });
}

fn spawn_flex_tab(
    parent: &mut ChildSpawnerCommands,
    label: impl Into<String>,
    action: TestToolBtn,
    active: bool,
    font_px: f32,
) {
    parent
        .spawn((
            action,
            Node {
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                height: Val::Px(22.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(2.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(if active { TT_TAB_ACTIVE_BG } else { TT_TAB_BG }),
            BorderColor::all(if active { TT_TAB_ACTIVE_BORDER } else { TT_TAB_BORDER }),
        ))
        .with_children(|b| {
            b.spawn(BitmapText::label(
                label,
                font_px,
                if active { TT_TEXT_GOLD } else { TT_TEXT_MAIN },
            ));
        });
}

fn spawn_input_box(
    parent: &mut ChildSpawnerCommands,
    id: InputId,
    text: String,
    placeholder: Option<&str>,
    width: f32,
    focused: bool,
) {
    let is_placeholder = !focused && text.is_empty() && placeholder.is_some();
    let shown = if is_placeholder {
        placeholder.unwrap_or_default().to_string()
    } else {
        text
    };
    parent
        .spawn((
            TestToolBtn::Focus(id),
            Node {
                width: Val::Px(width),
                height: Val::Px(21.0),
                padding: UiRect::axes(Val::Px(5.0), Val::Px(2.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(2.0)),
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(TT_INPUT_BG),
            BorderColor::all(if focused { TT_TAB_ACTIVE_BORDER } else { TT_BOX_BORDER }),
        ))
        .with_children(|b| {
            b.spawn(BitmapText::label(
                shown,
                9.5,
                if is_placeholder { TT_TEXT_MUTED } else { TT_TEXT_MAIN },
            ));
        });
}

fn spawn_chk(parent: &mut ChildSpawnerCommands, label: &str, on: bool, action: TestToolBtn) {
    spawn_btn(
        parent,
        format!("{} {label}", if on { "[x]" } else { "[ ]" }),
        action,
        if on { TT_BTN_ACTIVE } else { TT_BTN_BG },
        if on { TT_BTN_ACTIVE_BORDER } else { TT_BTN_BORDER },
    );
}

fn spawn_row(parent: &mut ChildSpawnerCommands, label: &str, build: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            align_items: AlignItems::Center,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|r| {
            r.spawn(Node {
                width: Val::Px(74.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|l| {
                l.spawn(BitmapText::label(label, 9.5, TT_TEXT_LABEL));
            });
            r.spawn(Node {
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(build);
        });
}

#[allow(clippy::too_many_arguments)]
fn rebuild_test_tool_ui(
    mut commands: Commands,
    form: Res<Form>,
    stats: Res<PlayerStats>,
    files: Option<Res<Files>>,
    mut images: ResMut<Assets<Image>>,
    mut assets: ResMut<TestToolAssets>,
    mut catalog: ResMut<TestToolItemCatalog>,
    win_layout: TestToolLayoutRes,
    player_q: Query<&Player>,
    mut state: ResMut<TestToolState>,
    existing: Query<Entity, With<TestToolRoot>>,
) {
    if !form.in_game {
        for e in &existing {
            commands.entity(e).despawn();
        }
        return;
    }

    let stats_sig = (
        stats.level,
        stats.hp,
        stats.hp_max,
        stats.mp,
        stats.mp_max,
        stats.exp,
        stats.next_exp,
        stats.cash,
        stats.skill_pts,
        stats.attr_pts,
        stats.series,
    );
    let world_id = form.spawn.map(|s| s.0).unwrap_or(0);
    let p_pos = player_q.iter().next().map(|p| p.pos).unwrap_or(Vec2::ZERO);
    let pos_sig = (world_id, p_pos.x as i32 / 256, p_pos.y as i32 / 512);

    if state.open {
        if state.tab == TestToolTab::Character && stats_sig != state.last_stats_sig {
            state.last_stats_sig = stats_sig;
            state.dirty = true;
        }
        if state.tab == TestToolTab::Map && pos_sig != state.last_pos_sig {
            state.last_pos_sig = pos_sig;
            state.dirty = true;
        }
        if state.tab == TestToolTab::Item {
            if let Some(files) = files.as_deref() {
                catalog.ensure_loaded(files);
            }
            if !state.item_filter_ready {
                state.refresh_item_filter(&catalog);
            }
        }
    }

    if !state.dirty {
        return;
    }
    state.dirty = false;
    for e in &existing {
        commands.entity(e).despawn();
    }
    if !state.open || !state.is_admin {
        return;
    }

    let panel_bg = ensure_panel_backdrop(files.as_deref(), &mut images, &mut assets);
    let tab_bar = state.tab_bar();
    let series_label = SERIES_NAMES.get(stats.series as usize).copied().unwrap_or("?");
    let panel_pos = win_layout
        .moved_windows
        .as_deref()
        .zip(win_layout.layout.as_deref())
        .map(|(mw, lm)| mw.place(crate::window_drag::MovableWindow::TestTool, lm))
        .unwrap_or(Vec2::new(24.0, 44.0));
    let panel_layer = win_layout
        .moved_windows
        .as_deref()
        .map(|mw| mw.layer(crate::window_drag::MovableWindow::TestTool))
        .unwrap_or(UiLayer::POPUP);

    commands
        .spawn((
            TestToolRoot,
            UiWindow::new(TEST_TOOL_WINDOW_ID, UiSurfaceKind::TestToolPanel, panel_layer)
                .initially_open(true),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(panel_pos.x),
                top: Val::Px(panel_pos.y),
                width: Val::Px(TEST_TOOL_SIZE.x),
                min_width: Val::Px(TEST_TOOL_SIZE.x),
                max_width: Val::Px(TEST_TOOL_SIZE.x),
                height: Val::Px(TEST_TOOL_SIZE.y),
                min_height: Val::Px(TEST_TOOL_SIZE.y),
                max_height: Val::Px(TEST_TOOL_SIZE.y),
                overflow: Overflow::clip(),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(Color::NONE),
            GlobalZIndex(panel_layer),
            UiSurface::new(UiSurfaceKind::TestToolPanel, panel_layer),
        ))
        .with_children(|root| {
            // Full 3-sliced VLTK backdrop (`diemdanh/panel.spr` or procedural fallback)
            root.spawn((
                ImageNode::new(panel_bg),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(TEST_TOOL_SIZE.x),
                    height: Val::Px(TEST_TOOL_SIZE.y),
                    ..default()
                },
            ));

            // Top crown spacer (`y = 0..32`, draggable)
            root.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(32.0),
                flex_shrink: 0.0,
                ..default()
            });

            // Crimson title bar (`y = 32..62`): centered title + square `[X]` on top right
            root.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(30.0),
                flex_shrink: 0.0,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            })
            .with_children(|hdr| {
                let title_txt = match state.tab {
                    TestToolTab::Character => "Công cụ thử — Nhân vật",
                    TestToolTab::Item => "Kho Vật Phẩm",
                    TestToolTab::Map => "Công cụ thử — Bản đồ",
                    TestToolTab::Monster => "Công cụ thử — Quái vật",
                };
                hdr.spawn(BitmapText::label(title_txt, 12.0, TT_TEXT_GOLD));
                hdr.spawn((
                    TestToolBtn::Close,
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(12.0),
                        top: Val::Px(4.0),
                        width: Val::Px(22.0),
                        height: Val::Px(22.0),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(2.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(TT_CLOSE_BG),
                    BorderColor::all(TT_TAB_ACTIVE_BORDER),
                ))
                .with_children(|x| {
                    x.spawn(BitmapText::label("X", 10.5, TT_TEXT_MAIN));
                });
            });

            // Main 4-tab strip (`y = 64..88`)
            root.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(26.0),
                flex_shrink: 0.0,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)),
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|strip| {
                for (idx, (tab, label)) in TestToolTab::ALL.into_iter().enumerate() {
                    spawn_flex_tab(strip, label, TestToolBtn::Tab(tab), tab_bar.active == idx, 10.0);
                }
            });

            // Main tab body (`y = 90..538`)
            root.spawn(Node {
                flex_grow: 1.0,
                min_height: Val::Px(0.0),
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|body| match state.tab {
                TestToolTab::Character => build_tab_char(body, &form, &stats, series_label, &state),
                TestToolTab::Item => build_tab_item(body, &state, &catalog),
                TestToolTab::Map => build_tab_map(body, world_id, p_pos, &state),
                TestToolTab::Monster => build_tab_mob(body, &state),
            });

            // Bottom status bar (`y = 538..556`)
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(18.0),
                    flex_shrink: 0.0,
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(1.0)),
                    align_items: AlignItems::Center,
                    border: UiRect::top(Val::Px(1.0)),
                    ..default()
                },
                BorderColor::all(TT_DIVIDER),
            ))
            .with_children(|st| {
                let txt = if state.status.is_empty() {
                    "Alt + P hoặc nút GM để bật/tắt · Esc để đóng".to_string()
                } else {
                    truncate_chars(&state.status, 76)
                };
                st.spawn(BitmapText::label(
                    txt,
                    8.5,
                    if state.status.is_empty() { TT_TEXT_MUTED } else { TT_TEXT_GOLD },
                ));
            });

            // Dropdown overlay popup rendered above body content
            if let Some(dd_id) = state.open_dropdown {
                let (title, opts, selected_idx) = dropdown_options(&state, dd_id);
                let vis = state.dropdown_scroll.visible_range();
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(32.0),
                        right: Val::Px(32.0),
                        top: Val::Px(96.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(3.0),
                        padding: UiRect::all(Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(3.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(14, 14, 13, 252)),
                    BorderColor::all(TT_TAB_ACTIVE_BORDER),
                    ZIndex(20),
                ))
                .with_children(|dd| {
                    dd.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            padding: UiRect::bottom(Val::Px(4.0)),
                            border: UiRect::bottom(Val::Px(1.0)),
                            ..default()
                        },
                        BorderColor::all(TT_DIVIDER),
                    ))
                    .with_children(|hdr| {
                        hdr.spawn(BitmapText::label(title, 10.0, TT_TEXT_GOLD));
                        hdr.spawn((
                            DropdownBtn::Close,
                            Node {
                                padding: UiRect::axes(Val::Px(7.0), Val::Px(2.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(TT_BTN_DANGER),
                            BorderColor::all(TT_BTN_BORDER),
                        ))
                        .with_children(|b| {
                            b.spawn(BitmapText::label("Đóng", 9.0, TT_TEXT_MAIN));
                        });
                    });

                    let total_opts = opts.len();
                    let need_scroll = total_opts > state.dropdown_scroll.visible_rows;
                    dd.spawn(Node {
                        width: Val::Percent(100.0),
                        column_gap: Val::Px(4.0),
                        align_items: AlignItems::Stretch,
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(Node {
                            flex_grow: 1.0,
                            min_width: Val::Px(0.0),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(3.0),
                            ..default()
                        })
                        .with_children(|list| {
                            if opts.is_empty() {
                                list.spawn(BitmapText::label("Không có lựa chọn.", 9.5, TT_TEXT_MUTED));
                            } else {
                                for idx in vis {
                                    let is_sel = selected_idx == Some(idx);
                                    list.spawn((
                                        DropdownBtn::Select(dd_id, idx),
                                        Node {
                                            width: Val::Percent(100.0),
                                            padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(2.0)),
                                            ..default()
                                        },
                                        BackgroundColor(if is_sel { TT_TAB_ACTIVE_BG } else { TT_BTN_BG }),
                                        BorderColor::all(if is_sel { TT_TAB_ACTIVE_BORDER } else { TT_DIVIDER }),
                                    ))
                                    .with_children(|b| {
                                        b.spawn(BitmapText::label(
                                            opts[idx].clone(),
                                            9.5,
                                            if is_sel { TT_TEXT_GOLD } else { TT_TEXT_MAIN },
                                        ));
                                    });
                                }
                            }
                        });
                        if need_scroll {
                            spawn_vscrollbar(
                                row,
                                ScrollbarId::Dropdown,
                                186.0,
                                state.dropdown_scroll.offset,
                                state.dropdown_scroll.visible_rows,
                                total_opts,
                                DropdownBtn::Scroll(-5),
                                DropdownBtn::Scroll(5),
                            );
                        }
                    });
                });
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn spawn_vscrollbar<B: Component>(
    parent: &mut ChildSpawnerCommands,
    id: ScrollbarId,
    track_h: f32,
    offset: usize,
    visible: usize,
    total: usize,
    up_btn: B,
    down_btn: B,
) {
    let (thumb_h, max_off) = scrollbar_thumb_metrics(track_h, visible, total);
    let clamped_off = offset.min(max_off);
    let thumb_top = if max_off == 0 {
        0.0
    } else {
        (clamped_off as f32 / max_off as f32) * (track_h - thumb_h)
    };
    parent
        .spawn((
            Node {
                width: Val::Px(16.0),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(TT_BOX_BG),
            BorderColor::all(TT_BOX_BORDER),
        ))
        .with_children(|sb| {
            sb.spawn((
                up_btn,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(18.0),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::bottom(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(TT_BTN_BG),
                BorderColor::all(TT_DIVIDER),
            ))
            .with_children(|b| {
                b.spawn(BitmapText::label("▲", 8.0, TT_TEXT_GOLD));
            });

            sb.spawn((
                ScrollTrack(id),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(track_h),
                    flex_shrink: 0.0,
                    ..default()
                },
            ))
            .with_children(|track| {
                track.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(2.0),
                        right: Val::Px(2.0),
                        top: Val::Px(thumb_top),
                        height: Val::Px(thumb_h),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(TT_TAB_ACTIVE_BG),
                    BorderColor::all(TT_TAB_ACTIVE_BORDER),
                ));
            });

            sb.spawn((
                down_btn,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(18.0),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::top(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(TT_BTN_BG),
                BorderColor::all(TT_DIVIDER),
            ))
            .with_children(|b| {
                b.spawn(BitmapText::label("▼", 8.0, TT_TEXT_GOLD));
            });
        });
}

fn build_tab_char(
    body: &mut ChildSpawnerCommands,
    form: &Form,
    stats: &PlayerStats,
    series_label: &str,
    state: &TestToolState,
) {
    // Live character summary card
    body.spawn((
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(3.0),
            padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(TT_BOX_BG),
        BorderColor::all(TT_BOX_BORDER),
    ))
    .with_children(|card| {
        spawn_row(card, "Nhân vật", |r| {
            r.spawn(BitmapText::label(
                format!(
                    "{} · cấp {} · hệ {} · HP {}/{} · MP {}/{}",
                    form.role, stats.level, series_label, stats.hp, stats.hp_max, stats.mp, stats.mp_max
                ),
                9.5,
                TT_TEXT_MAIN,
            ));
        });
        spawn_row(card, "Kinh nghiệm", |r| {
            r.spawn(BitmapText::label(
                format!("{} / {}", stats.exp, stats.next_exp),
                9.5,
                TT_TEXT_MAIN,
            ));
        });
        spawn_row(card, "Ngân lượng", |r| {
            r.spawn(BitmapText::label(
                format!(
                    "{} · KN {} · TN {} · DV {}",
                    format_van_luong(stats.cash),
                    stats.skill_pts,
                    stats.attr_pts,
                    stats.repute
                ),
                9.5,
                TT_TEXT_GOLD,
            ));
        });
    });

    spawn_row(body, "Cấp", |r| {
        spawn_input_box(
            r,
            InputId::Level,
            state.level_in.display_with_caret(state.focused == Some(InputId::Level)),
            None,
            46.0,
            state.focused == Some(InputId::Level),
        );
        spawn_btn(r, "Đặt", TestToolBtn::LevelSetInput, TT_BTN_PRIMARY, TT_BTN_PRIMARY_BORDER);
        spawn_btn(r, "-1", TestToolBtn::LevelDelta(-1), TT_BTN_BG, TT_BTN_BORDER);
        spawn_btn(r, "+1", TestToolBtn::LevelDelta(1), TT_BTN_BG, TT_BTN_BORDER);
        spawn_btn(r, "+10", TestToolBtn::LevelDelta(10), TT_BTN_BG, TT_BTN_BORDER);
    });
    spawn_row(body, "Thêm EXP", |r| {
        spawn_btn(r, "10% cấp", TestToolBtn::ExpPct(10), TT_BTN_BG, TT_BTN_BORDER);
        spawn_btn(r, "50% cấp", TestToolBtn::ExpPct(50), TT_BTN_BG, TT_BTN_BORDER);
        spawn_input_box(
            r,
            InputId::Exp,
            state.exp_in.display_with_caret(state.focused == Some(InputId::Exp)),
            None,
            92.0,
            state.focused == Some(InputId::Exp),
        );
        spawn_btn(r, "Thêm", TestToolBtn::ExpAddInput, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
    });
    spawn_row(body, "Thêm Vàng", |r| {
        spawn_btn(r, "10 vạn", TestToolBtn::SilverVan(10), TT_BTN_BG, TT_BTN_BORDER);
        spawn_btn(r, "1.000 vạn", TestToolBtn::SilverVan(1_000), TT_BTN_BG, TT_BTN_BORDER);
        spawn_input_box(
            r,
            InputId::Silver,
            state.silver_in.display_with_caret(state.focused == Some(InputId::Silver)),
            None,
            92.0,
            state.focused == Some(InputId::Silver),
        );
        spawn_btn(r, "Thêm", TestToolBtn::SilverAddInput, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
    });
    spawn_row(body, "Điểm", |r| {
        let (pk_label, _) = POINT_KINDS[state.points_kind % POINT_KINDS.len()];
        spawn_btn(r, format!("{pk_label} [V]"), TestToolBtn::OpenDropdown(DropdownId::PointKind), TT_BTN_BG, TT_BTN_BORDER);
        spawn_input_box(
            r,
            InputId::Points,
            state.points_in.display_with_caret(state.focused == Some(InputId::Points)),
            None,
            82.0,
            state.focused == Some(InputId::Points),
        );
        spawn_btn(r, "Thêm", TestToolBtn::PointsAddInput, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
    });
    spawn_row(body, "Cheat", |r| {
        spawn_btn(r, "Hồi đầy", TestToolBtn::Heal, TT_BTN_ACTIVE, TT_BTN_ACTIVE_BORDER);
        spawn_chk(r, "Bất tử", state.flags.god, TestToolBtn::ToggleFlag("god"));
        spawn_chk(r, "1 đòn chết", state.flags.one_hit, TestToolBtn::ToggleFlag("one_hit"));
        spawn_chk(r, "0 nội lực", state.flags.no_mana, TestToolBtn::ToggleFlag("no_mana"));
        spawn_chk(r, "0 hồi chiêu", state.flags.no_cd, TestToolBtn::ToggleFlag("no_cd"));
    });
    spawn_row(body, "Độ bền", |r| {
        spawn_btn(r, "Còn 1", TestToolBtn::Durability("1"), TT_BTN_BG, TT_BTN_BORDER);
        spawn_btn(r, "Hỏng hết", TestToolBtn::Durability("0"), TT_BTN_DANGER, TT_BTN_PRIMARY_BORDER);
        spawn_btn(r, "Đầy hết", TestToolBtn::Durability("full"), TT_BTN_ACTIVE, TT_BTN_ACTIVE_BORDER);
    });
    spawn_row(body, "Môn phái", |r| {
        let (fac_label, _) = FACTION_CHOICES[state.faction_idx % FACTION_CHOICES.len()];
        spawn_btn(r, format!("{fac_label} [V]"), TestToolBtn::OpenDropdown(DropdownId::Faction), TT_BTN_BG, TT_BTN_BORDER);
        spawn_btn(
            r,
            "Đổi",
            TestToolBtn::SwitchFaction,
            if state.faction_idx == 0 { TT_BTN_DANGER } else { TT_BTN_PRIMARY },
            TT_BTN_PRIMARY_BORDER,
        );
    });
    spawn_row(body, "Võ công", |r| {
        spawn_btn(r, "Học chiêu (10x-6x)", TestToolBtn::SkillsLearnBasic, TT_TAB_BG, TT_TAB_BORDER);
        spawn_btn(r, "Max skill", TestToolBtn::SkillsMax, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
        spawn_btn(r, "Reset skill", TestToolBtn::SkillsReset, TT_BTN_DANGER, TT_BTN_PRIMARY_BORDER);
        spawn_btn(r, "Học chiêu 90", TestToolBtn::Skills90Learn, TT_BTN_ACTIVE, TT_BTN_ACTIVE_BORDER);
        spawn_btn(r, "Xóa chiêu 90", TestToolBtn::Skills90Remove, TT_BTN_DANGER, TT_BTN_PRIMARY_BORDER);
    });
    body.spawn(
        BitmapText::label(
            "Chuẩn SHXT: giới hạn chiêu 90 (không 120/150). Đổi phái không tự cộng sẵn skill.",
            9.0,
            TT_TEXT_MUTED,
        )
        .wrapped(TEST_TOOL_SIZE.x - 28.0),
    );
}

fn build_tab_item(
    body: &mut ChildSpawnerCommands,
    state: &TestToolState,
    catalog: &TestToolItemCatalog,
) {
    let selected_entry = state.selected_catalog_entry(catalog);
    let editing_custom = state.custom_open && selected_entry.is_some_and(|e| e.customizable);

    // Row 1: 6 classic category sub-tabs (`MagicScript | QuestKey | Hoàng Kim | Trang Bị | Thuốc | Khoáng`)
    body.spawn(Node {
        width: Val::Percent(100.0),
        column_gap: Val::Px(3.0),
        ..default()
    })
    .with_children(|row| {
        for (cat, label) in CatalogCat::ALL {
            spawn_flex_tab(row, label, TestToolBtn::ItemCat(cat), state.item_cat == cat, 9.0);
        }
    });

    if !editing_custom {
        // Row 2: Total count + [Lưới] [Danh sách] [Xóa túi]
        body.spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn(BitmapText::label(
                format!("{} vật phẩm", format_thousands_vi(state.item_filtered.len())),
                9.5,
                TT_TEXT_LABEL,
            ));
            row.spawn(Node {
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|right| {
                let grid_on = state.item_view_mode == ItemViewMode::Grid;
                spawn_btn(
                    right,
                    "Lưới",
                    TestToolBtn::ItemViewMode(ItemViewMode::Grid),
                    if grid_on { TT_TAB_ACTIVE_BG } else { TT_BTN_BG },
                    if grid_on { TT_TAB_ACTIVE_BORDER } else { TT_BTN_BORDER },
                );
                spawn_btn(
                    right,
                    "Danh sách",
                    TestToolBtn::ItemViewMode(ItemViewMode::List),
                    if !grid_on { TT_TAB_ACTIVE_BG } else { TT_BTN_BG },
                    if !grid_on { TT_TAB_ACTIVE_BORDER } else { TT_BTN_BORDER },
                );
                spawn_btn(right, "Xóa túi", TestToolBtn::BagClearConfirm, TT_BTN_DANGER, TT_BTN_PRIMARY_BORDER);
            });
        });

        // Row 3: [Tên/ID ▾] [Search input]  Số lượng [1]  [Lấy]
        body.spawn(Node {
            width: Val::Percent(100.0),
            align_items: AlignItems::Center,
            column_gap: Val::Px(5.0),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                TestToolBtn::OpenDropdown(DropdownId::ItemSearchMode),
                Node {
                    width: Val::Px(56.0),
                    height: Val::Px(21.0),
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(2.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                BackgroundColor(TT_BTN_BG),
                BorderColor::all(TT_BOX_BORDER),
            ))
            .with_children(|b| {
                b.spawn(BitmapText::label(state.item_search_mode.label(), 9.5, TT_TEXT_GOLD));
                b.spawn(BitmapText::label("[V]", 8.5, TT_TEXT_LABEL));
            });

            spawn_input_box(
                row,
                InputId::ItemQuery,
                state.item_query.display_with_caret(state.focused == Some(InputId::ItemQuery)),
                Some(state.item_search_mode.placeholder()),
                222.0,
                state.focused == Some(InputId::ItemQuery),
            );

            row.spawn(BitmapText::label("Số lượng", 9.5, TT_TEXT_LABEL));
            spawn_input_box(
                row,
                InputId::ItemQty,
                state.item_qty.display_with_caret(state.focused == Some(InputId::ItemQty)),
                None,
                40.0,
                state.focused == Some(InputId::ItemQty),
            );

            row.spawn((
                TestToolBtn::ItemAddSelected,
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(21.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(2.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(TT_BTN_PRIMARY),
                BorderColor::all(TT_BTN_PRIMARY_BORDER),
            ))
            .with_children(|b| {
                b.spawn(BitmapText::label("Lấy", 10.0, TT_TEXT_MAIN));
            });
        });

        // Row 4: Helper hint line
        body.spawn(BitmapText::label(
            "Bấm vào một món để chọn, rê chuột lên hình để xem kỹ.",
            8.5,
            TT_TEXT_MUTED,
        ));
    }

    // Row 5: Preview Box (large `.spr` ItemSlot + Tên/ID/Chồng/Script/Spr + equip craft actions)
    body.spawn((
        Node {
            width: Val::Percent(100.0),
            min_height: Val::Px(78.0),
            padding: UiRect::all(Val::Px(6.0)),
            column_gap: Val::Px(8.0),
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(TT_BOX_BG),
        BorderColor::all(TT_BOX_BORDER),
    ))
    .with_children(|prev| {
        let mut preview_slot = ItemSlot::new(UiSurfaceKind::TestToolPanel, 52.0, 52.0)
            .with_quality_frame(false)
            .with_missing_mark(true)
            .with_stack_count(true);
        if let Some(entry) = selected_entry {
            let mut it = entry.preview_item.clone();
            it.count = state.item_qty.value().clamp(1, 99) as u16;
            preview_slot.item = Some(it);
        }
        spawn_item_slot_box(
            prev,
            64.0,
            64.0,
            TT_CELL_BG,
            TT_BOX_BORDER,
            1.0,
            preview_slot,
        );

        prev.spawn(Node {
            flex_grow: 1.0,
            min_width: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(1.5),
            ..default()
        })
        .with_children(|meta| {
            if let Some(entry) = selected_entry {
                let name_color = match entry.quality {
                    2 => TT_TEXT_GOLD,
                    1 => Color::srgb_u8(120, 185, 255),
                    _ => TT_TEXT_MAIN,
                };
                spawn_meta_line(meta, "Tên:", truncate_chars(&entry.name, 46), name_color);
                spawn_meta_line(
                    meta,
                    "ID:",
                    format!("{}   Stacks max: {}", entry.display_id, entry.stack_max),
                    TT_TEXT_MAIN,
                );
                let script_txt = if entry.script.is_empty() {
                    "-".to_string()
                } else {
                    truncate_chars(&entry.script, 48)
                };
                spawn_meta_line(meta, "Script:", script_txt, TT_TEXT_LABEL);
                let spr_txt = if entry.spr.is_empty() {
                    "-".to_string()
                } else {
                    truncate_chars(&entry.spr, 48)
                };
                spawn_meta_line(meta, "Spr:", spr_txt, TT_TEXT_MUTED);

                if entry.customizable {
                    meta.spawn(Node {
                        margin: UiRect::top(Val::Px(2.0)),
                        column_gap: Val::Px(5.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|acts| {
                        if editing_custom {
                            spawn_btn(acts, "< Quay lại lưới", TestToolBtn::CustomToggle, TT_BTN_BG, TT_BTN_BORDER);
                        } else {
                            spawn_btn(acts, "Tạo theo dòng…", TestToolBtn::CustomToggle, TT_TAB_BG, TT_TAB_ACTIVE_BORDER);
                        }
                        spawn_btn(acts, "Tạo ngẫu nhiên", TestToolBtn::ItemCreateRandom, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
                    });
                }
            } else {
                meta.spawn(BitmapText::label("Không có vật phẩm khớp bộ lọc.", 9.5, TT_TEXT_MUTED));
            }
        });
    });

    // Row 6: Either Custom 6-Line Blue Equip Editor OR 10×5 `.spr` Grid OR List
    if editing_custom {
        if let Some(sel) = selected_entry {
            build_custom_blue_editor(body, state, sel);
        }
        return;
    }

    match state.item_view_mode {
        ItemViewMode::Grid => build_item_spr_grid(body, state, catalog),
        ItemViewMode::List => build_item_list_view(body, state, catalog),
    }
}

fn spawn_meta_line(parent: &mut ChildSpawnerCommands, k: &str, v: String, v_color: Color) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            column_gap: Val::Px(4.0),
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|r| {
            r.spawn(Node {
                width: Val::Px(42.0),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|lk| {
                lk.spawn(BitmapText::label(k, 8.5, TT_TEXT_GOLD));
            });
            r.spawn(BitmapText::label(v, 8.5, v_color));
        });
}

fn build_item_spr_grid(
    body: &mut ChildSpawnerCommands,
    state: &TestToolState,
    catalog: &TestToolItemCatalog,
) {
    let total_rows = state.grid_total_rows();
    let max_off = state.grid_max_row_offset();
    let row_off = state.item_grid_row_offset.min(max_off);
    let start_idx = row_off * GRID_COLS;

    body.spawn(Node {
        width: Val::Percent(100.0),
        column_gap: Val::Px(4.0),
        align_items: AlignItems::Stretch,
        ..default()
    })
    .with_children(|wrap| {
        // 10×5 grid container (`478 × 238 px`)
        wrap.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(GRID_GAP_PX),
                padding: UiRect::all(Val::Px(2.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(6, 7, 6, 240)),
            BorderColor::all(TT_BOX_BORDER),
        ))
        .with_children(|grid| {
            for r in 0..GRID_ROWS {
                grid.spawn(Node {
                    column_gap: Val::Px(GRID_GAP_PX),
                    ..default()
                })
                .with_children(|row_node| {
                    for c in 0..GRID_COLS {
                        let filtered_pos = start_idx + r * GRID_COLS + c;
                        let entry_idx = state.item_filtered.get(filtered_pos).copied();
                        let entry = entry_idx.and_then(|i| catalog.entries.get(i));
                        let is_selected = entry.is_some_and(|e| {
                            state.item_selected.as_deref() == Some(e.key.as_str())
                        });
                        let mut slot = ItemSlot::new(UiSurfaceKind::TestToolPanel, 38.0, 38.0)
                            .with_quality_frame(false)
                            .with_stack_count(false)
                            .with_missing_mark(true);
                        if let Some(e) = entry {
                            slot.item = Some(e.preview_item.clone());
                        }
                        let cell_ent = spawn_item_slot_box(
                            row_node,
                            GRID_CELL_PX,
                            GRID_CELL_PX,
                            TT_CELL_BG,
                            if is_selected { TT_CELL_SEL_BORDER } else { TT_CELL_BORDER },
                            if is_selected { 2.0 } else { 1.0 },
                            slot,
                        );
                        if let Some(eidx) = entry_idx {
                            row_node.commands().entity(cell_ent).insert(TestToolBtn::ItemPick(eidx));
                        }
                    }
                });
            }
        });

        spawn_vscrollbar(
            wrap,
            ScrollbarId::ItemGrid,
            200.0,
            row_off,
            GRID_ROWS,
            total_rows,
            TestToolBtn::ItemGridScroll(-3),
            TestToolBtn::ItemGridScroll(3),
        );
    });
}

fn build_item_list_view(
    body: &mut ChildSpawnerCommands,
    state: &TestToolState,
    catalog: &TestToolItemCatalog,
) {
    let vis = state.item_list_scroll.visible_range();
    body.spawn(Node {
        width: Val::Percent(100.0),
        column_gap: Val::Px(4.0),
        align_items: AlignItems::Stretch,
        ..default()
    })
    .with_children(|wrap| {
        wrap.spawn((
            Node {
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::all(Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(TT_BOX_BG),
            BorderColor::all(TT_BOX_BORDER),
        ))
        .with_children(|list| {
            if vis.is_empty() {
                list.spawn(BitmapText::label("Không có vật phẩm khớp.", 9.5, TT_TEXT_MUTED));
            } else {
                for pos in vis {
                    let Some(&eidx) = state.item_filtered.get(pos) else {
                        break;
                    };
                    let Some(entry) = catalog.entries.get(eidx) else {
                        continue;
                    };
                    let selected = state.item_selected.as_deref() == Some(entry.key.as_str());
                    let name_color = match entry.quality {
                        2 => TT_TEXT_GOLD,
                        1 => Color::srgb_u8(120, 185, 255),
                        _ => TT_TEXT_MAIN,
                    };
                    list.spawn((
                        TestToolBtn::ItemPick(eidx),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(22.0),
                            padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.0),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(if selected { TT_TAB_ACTIVE_BG } else { Color::NONE }),
                        BorderColor::all(if selected { TT_TAB_ACTIVE_BORDER } else { Color::NONE }),
                    ))
                    .with_children(|row| {
                        row.spawn(Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|left| {
                            let mut mini = ItemSlot::new(UiSurfaceKind::TestToolPanel, 18.0, 18.0)
                                .with_quality_frame(false)
                                .with_stack_count(false)
                                .with_missing_mark(true);
                            mini.item = Some(entry.preview_item.clone());
                            spawn_item_slot_box(left, 20.0, 20.0, TT_CELL_BG, TT_CELL_BORDER, 1.0, mini);
                            left.spawn(BitmapText::label(
                                format!("[{}] {}", entry.display_id, truncate_chars(&entry.name, 38)),
                                9.0,
                                name_color,
                            ));
                        });
                        row.spawn(BitmapText::label(
                            format!("Stacks max: {}", entry.stack_max),
                            8.5,
                            TT_TEXT_MUTED,
                        ));
                    });
                }
            }
        });
        spawn_vscrollbar(
            wrap,
            ScrollbarId::ItemList,
            188.0,
            state.item_list_scroll.offset,
            state.item_list_scroll.visible_rows,
            state.item_filtered.len(),
            TestToolBtn::ItemListScroll(-5),
            TestToolBtn::ItemListScroll(5),
        );
    });
}

fn build_custom_blue_editor(
    body: &mut ChildSpawnerCommands,
    state: &TestToolState,
    sel: &CatalogEntry,
) {
    body.spawn((
        Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.0),
            padding: UiRect::all(Val::Px(7.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(TT_BOX_BG),
        BorderColor::all(TT_TAB_ACTIVE_BORDER),
    ))
    .with_children(|box_node| {
        spawn_row(box_node, "Ngũ hành", |r| {
            if let Some(fixed) = sel.fixed_series {
                r.spawn(BitmapText::label(
                    format!("{} (cố định)", SERIES_NAMES[fixed.min(4) as usize]),
                    9.5,
                    TT_TEXT_GOLD,
                ));
            } else {
                for (s, label) in SERIES_NAMES.iter().enumerate() {
                    let active = state.custom_series == s as u8;
                    spawn_btn(
                        r,
                        *label,
                        TestToolBtn::CustomSeries(s as u8),
                        if active { TT_TAB_ACTIVE_BG } else { TT_BTN_BG },
                        if active { TT_TAB_ACTIVE_BORDER } else { TT_BTN_BORDER },
                    );
                }
            }
        });

        for slot in 0..6 {
            if slot > 0 && state.custom_lines[slot - 1].is_none() {
                break;
            }
            let tag = if slot % 2 == 0 { "tiền" } else { "ẩn" };
            let label = format!("Dòng {} ({tag})", slot + 1);
            let line = state.custom_lines[slot].as_ref();
            spawn_row(box_node, &label, |r| {
                let attr_txt = line
                    .map(|c| magic_attr_label(c.attr_id))
                    .unwrap_or_else(|| "— chọn thuộc tính —".to_string());
                spawn_btn(
                    r,
                    format!("{} [V]", truncate_chars(&attr_txt, 22)),
                    TestToolBtn::OpenDropdown(DropdownId::CustomAttr(slot)),
                    TT_BTN_BG,
                    TT_BTN_BORDER,
                );
                if let Some(c) = line {
                    spawn_btn(r, "<", TestToolBtn::CustomStepLv(slot, -1), TT_BTN_BG, TT_BTN_BORDER);
                    r.spawn(BitmapText::label(format!("C{}", c.req_level), 9.0, TT_TEXT_MAIN));
                    spawn_btn(r, ">", TestToolBtn::CustomStepLv(slot, 1), TT_BTN_BG, TT_BTN_BORDER);
                    let fid = InputId::CustomVal(slot);
                    spawn_input_box(
                        r,
                        fid,
                        c.val.display_with_caret(state.focused == Some(fid)),
                        None,
                        48.0,
                        state.focused == Some(fid),
                    );
                    r.spawn(BitmapText::label(
                        format!("[{}–{}]", c.val.min, c.val.max),
                        8.5,
                        TT_TEXT_MUTED,
                    ));
                    spawn_btn(r, "×", TestToolBtn::CustomClearLine(slot), TT_BTN_DANGER, TT_BTN_PRIMARY_BORDER);
                }
            });
        }

        spawn_row(box_node, "Hoàn tất", |r| {
            spawn_btn(r, "Tạo vào túi", TestToolBtn::CustomCreate, TT_BTN_PRIMARY, TT_BTN_PRIMARY_BORDER);
            spawn_btn(r, "Mọi dòng số cao nhất", TestToolBtn::CustomMaxAll, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
        });
    });
}

fn build_tab_map(body: &mut ChildSpawnerCommands, world_id: i32, p_pos: Vec2, state: &TestToolState) {
    let cur_name = state.current_map_name(world_id);
    spawn_row(body, "Tọa độ", |r| {
        r.spawn(BitmapText::label(
            format!("{} — {cur_name} (#{world_id})", format_scene_pos(p_pos.x, p_pos.y)),
            9.5,
            TT_TEXT_GOLD,
        ));
    });
    spawn_row(body, "Dịch chuyển", |r| {
        r.spawn(BitmapText::label("X", 9.5, TT_TEXT_LABEL));
        spawn_input_box(r, InputId::TpX, state.tp_x.display_with_caret(state.focused == Some(InputId::TpX)), None, 48.0, state.focused == Some(InputId::TpX));
        r.spawn(BitmapText::label("Y", 9.5, TT_TEXT_LABEL));
        spawn_input_box(r, InputId::TpY, state.tp_y.display_with_caret(state.focused == Some(InputId::TpY)), None, 48.0, state.focused == Some(InputId::TpY));
        spawn_btn(r, "Đi", TestToolBtn::TpClient, TT_BTN_PRIMARY, TT_BTN_PRIMARY_BORDER);
        spawn_chk(r, "Bấm đất = dịch chuyển", state.click_tp, TestToolBtn::ToggleClickTp);
    });
    spawn_row(body, "Bot luyện", |r| {
        let bots_focused = state.focused == Some(InputId::MapBots);
        let bots_txt = if bots_focused {
            state.map_bots_input.display_with_caret(true)
        } else {
            state.map_bots_n.to_string()
        };
        spawn_input_box(r, InputId::MapBots, bots_txt, None, 62.0, bots_focused);
        spawn_btn(r, "Áp dụng", TestToolBtn::MapBotsApply, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
        let active_txt = if state.map_bots_active > 0 {
            format!("Đang chạy: {} bot (0 = tắt)", state.map_bots_active)
        } else {
            "Đang tắt (0 = tắt)".to_string()
        };
        r.spawn(BitmapText::label(active_txt, 8.5, TT_TEXT_MUTED));
    });
    spawn_row(body, "Tìm map", |r| {
        spawn_input_box(
            r,
            InputId::MapQuery,
            state.map_query.display_with_caret(state.focused == Some(InputId::MapQuery)),
            Some("Nhập tên map hoặc ID..."),
            310.0,
            state.focused == Some(InputId::MapQuery),
        );
    });
    spawn_row(body, "Nhóm", |r| {
        for (idx, label) in MAP_GROUPS.iter().enumerate() {
            let active = state.map_group == idx;
            spawn_btn(
                r,
                *label,
                TestToolBtn::MapGroup(idx),
                if active { TT_TAB_ACTIVE_BG } else { TT_TAB_BG },
                if active { TT_TAB_ACTIVE_BORDER } else { TT_TAB_BORDER },
            );
        }
    });

    let filtered = state.filtered_maps();
    let vis = state.map_scroll.visible_range();
    body.spawn(Node {
        width: Val::Percent(100.0),
        column_gap: Val::Px(4.0),
        align_items: AlignItems::Stretch,
        ..default()
    })
    .with_children(|wrap| {
        wrap.spawn((
            Node {
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::all(Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(TT_BOX_BG),
            BorderColor::all(TT_BOX_BORDER),
        ))
        .with_children(|list| {
            if filtered.is_empty() {
                list.spawn(BitmapText::label("Không có bản đồ khớp.", 9.0, TT_TEXT_MUTED));
            } else {
                for idx in vis {
                    let Some(m) = filtered.get(idx) else { break };
                    let is_here = m.world_id == world_id;
                    let lv_txt = if m.max_lv > 0 {
                        format!(" ({}-{})", m.min_lv, m.max_lv)
                    } else {
                        String::new()
                    };
                    list.spawn(Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(4.0), Val::Px(2.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|r| {
                        r.spawn(BitmapText::label(
                            format!("[{}] {}{lv_txt} — {}", m.world_id, m.name, m.group),
                            9.0,
                            if is_here { TT_TEXT_GOLD } else { TT_TEXT_MAIN },
                        ));
                        spawn_btn(
                            r,
                            if is_here { "Đang ở" } else { "Đi" },
                            TestToolBtn::MapWarp(m.world_id),
                            if is_here { TT_TAB_ACTIVE_BG } else { TT_BTN_BG },
                            if is_here { TT_TAB_ACTIVE_BORDER } else { TT_BTN_BORDER },
                        );
                    });
                }
            }
        });
        spawn_vscrollbar(
            wrap,
            ScrollbarId::MapList,
            194.0,
            state.map_scroll.offset,
            state.map_scroll.visible_rows,
            filtered.len(),
            TestToolBtn::MapScroll(-5),
            TestToolBtn::MapScroll(5),
        );
    });
}

fn build_tab_mob(body: &mut ChildSpawnerCommands, state: &TestToolState) {
    spawn_row(body, "Tìm quái", |r| {
        spawn_input_box(
            r,
            InputId::MobQuery,
            state.mob_query.display_with_caret(state.focused == Some(InputId::MobQuery)),
            Some("Nhập tên quái hoặc ID..."),
            320.0,
            state.focused == Some(InputId::MobQuery),
        );
        spawn_btn(r, "Tìm", TestToolBtn::MobSearch, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
    });

    let vis = state.mob_scroll.visible_range();
    body.spawn(Node {
        width: Val::Percent(100.0),
        column_gap: Val::Px(4.0),
        align_items: AlignItems::Stretch,
        ..default()
    })
    .with_children(|wrap| {
        wrap.spawn((
            Node {
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::all(Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(TT_BOX_BG),
            BorderColor::all(TT_BOX_BORDER),
        ))
        .with_children(|list| {
            if vis.is_empty() {
                list.spawn(BitmapText::label("Chưa có quái khớp.", 9.0, TT_TEXT_MUTED));
            } else {
                for idx in vis {
                    let row = &state.mob_rows[idx];
                    let selected = state.mob_selected == Some(row.template_id);
                    let mark = if row.here { "★ " } else { "" };
                    let ser = SERIES_NAMES.get(row.series as usize).copied().unwrap_or("?");
                    list.spawn((
                        TestToolBtn::MobPick(idx),
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(4.0), Val::Px(2.0)),
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(if selected { TT_TAB_ACTIVE_BG } else { Color::NONE }),
                    ))
                    .with_children(|r| {
                        r.spawn(BitmapText::label(
                            format!("{mark}{} (#{})", row.name, row.template_id),
                            9.0,
                            if selected { TT_TEXT_GOLD } else { TT_TEXT_MAIN },
                        ));
                        r.spawn(BitmapText::label(format!("Hệ {ser}"), 8.5, TT_TEXT_MUTED));
                    });
                }
            }
        });
        spawn_vscrollbar(
            wrap,
            ScrollbarId::MobList,
            176.0,
            state.mob_scroll.offset,
            state.mob_scroll.visible_rows,
            state.mob_rows.len(),
            TestToolBtn::MobScroll(-4),
            TestToolBtn::MobScroll(4),
        );
    });

    spawn_row(body, "Tham số", |r| {
        r.spawn(BitmapText::label("Cấp", 9.0, TT_TEXT_LABEL));
        spawn_input_box(r, InputId::MobLevel, state.mob_level.display_with_caret(state.focused == Some(InputId::MobLevel)), None, 40.0, state.focused == Some(InputId::MobLevel));
        r.spawn(BitmapText::label("Số", 9.0, TT_TEXT_LABEL));
        spawn_input_box(r, InputId::MobCount, state.mob_count.display_with_caret(state.focused == Some(InputId::MobCount)), None, 36.0, state.focused == Some(InputId::MobCount));
        let ser_txt = if state.mob_series < 0 {
            "Hệ: NN"
        } else {
            SERIES_NAMES.get(state.mob_series as usize).copied().unwrap_or("?")
        };
        spawn_btn(r, format!("{ser_txt} [V]"), TestToolBtn::OpenDropdown(DropdownId::MobSeries), TT_BTN_BG, TT_BTN_BORDER);
        spawn_chk(r, "Trùm", state.mob_boss, TestToolBtn::ToggleMobBoss);
        spawn_chk(r, "Lao vào đánh", state.mob_aggro, TestToolBtn::ToggleMobAggro);
    });
    spawn_row(body, "Sinh quái", |r| {
        spawn_btn(r, "Sinh cạnh nhân vật", TestToolBtn::MobSpawn, TT_BTN_PRIMARY, TT_BTN_PRIMARY_BORDER);
        spawn_btn(r, "Cọc gỗ (5M HP)", TestToolBtn::MobDummy, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
        spawn_btn(r, "Gọi trùm bãi", TestToolBtn::MobBossZone, TT_BTN_BG, TT_BTN_BORDER);
    });
    spawn_row(body, "Boss HK", |r| {
        spawn_btn(
            r,
            if state.boss_hk_big { "Đại HK" } else { "Tiểu HK" },
            TestToolBtn::ToggleBossHkTier,
            TT_TAB_BG,
            TT_TAB_BORDER,
        );
        let boss_name = if state.boss_hk_big {
            BIG_GOLD_BOSSES[state.boss_hk_idx % BIG_GOLD_BOSSES.len()].0
        } else {
            SMALL_GOLD_BOSSES[state.boss_hk_idx % SMALL_GOLD_BOSSES.len()].0
        };
        spawn_btn(r, format!("{boss_name} [V]"), TestToolBtn::OpenDropdown(DropdownId::BossHk), TT_BTN_BG, TT_BTN_BORDER);
        spawn_btn(r, "Triệu hồi", TestToolBtn::BossHkSpawn, TT_BTN_GOLD, TT_TAB_ACTIVE_BORDER);
    });
    spawn_row(body, "Dọn map", |r| {
        spawn_btn(r, "Giết hết", TestToolBtn::MobKillAll, TT_BTN_DANGER, TT_BTN_PRIMARY_BORDER);
        spawn_btn(r, "Xóa hết quái", TestToolBtn::MobClearAll, TT_BTN_DANGER, TT_BTN_PRIMARY_BORDER);
        spawn_chk(r, "Dừng sinh quái", state.flags.no_spawn, TestToolBtn::ToggleNoSpawn);
    });
    spawn_row(body, "Trong bãi", |r| {
        r.spawn(BitmapText::label(
            format!("{} quái sống ({} trùm)", state.mob_alive, state.mob_boss_count),
            9.5,
            TT_TEXT_GOLD,
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inv_ui::ClientItem;

    #[test]
    fn test_tool_commands_stay_within_shxt_scope() {
        let mut s = TestToolState::default();
        assert_eq!(format_btn_cmd(TestToolBtn::LevelDelta(10), &s, 50), Some("test_tool level 60".into()));
        assert_eq!(format_van_luong(0), "0 lượng");
        assert_eq!(format_van_luong(500), "500 lượng");
        assert_eq!(format_van_luong(10_000), "1 vạn");
        assert_eq!(format_van_luong(125_430), "12 vạn 5430 lượng");
        assert_eq!(format_thousands_vi(1620), "1.620");
        assert_eq!(format_thousands_vi(40), "40");
        assert_eq!(format_btn_cmd(TestToolBtn::SkillsLearnBasic, &s, 50), Some("test_tool skills_learn_basic".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::SkillsMax, &s, 90), Some("test_tool skills_max".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::SkillsReset, &s, 90), Some("test_tool skills_reset".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::Skills90Learn, &s, 90), Some("test_tool skills_90_learn".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::Skills90Remove, &s, 90), Some("test_tool skills_90_remove".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::SilverVan(1000), &s, 1), Some("test_tool silver_van 1000".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::Heal, &s, 1), Some("test_tool heal".into()));
        s.faction_idx = 0;
        assert_eq!(format_btn_cmd(TestToolBtn::SwitchFaction, &s, 1), Some("test_tool faction none".into()));
        s.faction_idx = 3;
        assert_eq!(format_btn_cmd(TestToolBtn::SwitchFaction, &s, 1), Some("test_tool faction 2".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::MapWarp(53), &s, 1), Some("test_tool map 53".into()));
        assert_eq!(format_btn_cmd(TestToolBtn::TpClient, &s, 1), Some("test_tool tp_client 200 200".into()));
    }

    #[test]
    fn test_tool_tab_order_and_access_gate() {
        let mut s = TestToolState::default();
        assert_eq!(TestToolTab::ALL.map(|(_, l)| l), ["Nhân vật", "Đồ", "Bản đồ", "Quái"]);
        s.toggle();
        assert!(!s.open, "non-admin must not open panel");
        assert!(s.handle_line("admin_flag 1"));
        assert!(s.is_admin);
        s.toggle();
        assert!(s.open, "admin must open panel");
        assert!(s.handle_line("admin_flag 0"));
        assert!(!s.open, "revoking admin access must close panel");
        assert!(s.handle_line("admin_access 1"));
        assert!(s.is_admin, "legacy admin_access line must also work");
    }

    #[test]
    fn map_bots_line_and_number_field_support_unlimited_input_and_cancel() {
        use bevy::input::keyboard::{Key, KeyboardInput};
        use bevy::input::ButtonState;

        let mut s = TestToolState::default();
        assert!(s.handle_line("ok test_tool map_bots 0 active=0"));
        assert_eq!(s.map_bots_n, 0);
        assert_eq!(s.map_bots_active, 0);

        s.focused = Some(InputId::MapBots);
        s.map_bots_input = new_map_bots_field(s.map_bots_n);
        for (kc, ch) in [
            (KeyCode::Backspace, None),
            (KeyCode::Digit2, Some("2")),
            (KeyCode::Digit5, Some("5")),
            (KeyCode::Digit0, Some("0")),
        ] {
            let ev = KeyboardInput {
                key_code: kc,
                logical_key: match ch {
                    Some(c) => Key::Character(c.into()),
                    None => Key::Backspace,
                },
                state: ButtonState::Pressed,
                text: ch.map(Into::into),
                repeat: false,
                window: Entity::PLACEHOLDER,
            };
            assert_eq!(s.map_bots_input.handle_key(&ev), InputOutcome::Changed);
        }
        assert_eq!(s.map_bots_input.value(), 250);

        // Enter submits -> updates map_bots_n
        let enter = KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        assert_eq!(s.map_bots_input.handle_key(&enter), InputOutcome::Submit);
        s.map_bots_n = s.map_bots_input.value() as usize;
        assert_eq!(s.map_bots_n, 250);

        // Editing again then pressing Esc returns Cancel
        let digit9 = KeyboardInput {
            key_code: KeyCode::Digit9,
            logical_key: Key::Character("9".into()),
            state: ButtonState::Pressed,
            text: Some("9".into()),
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        assert_eq!(s.map_bots_input.handle_key(&digit9), InputOutcome::Changed);
        let esc = KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        assert_eq!(s.map_bots_input.handle_key(&esc), InputOutcome::Cancel);
        assert!(s.handle_line("ok test_tool map_bots 250 active=12"));
        assert_eq!(s.map_bots_active, 12);
    }

    #[test]
    fn test_tool_map_filter_supports_vietnamese_without_accents() {
        let mut s = TestToolState::default();
        assert!(s.handle_line("tt_map_list_begin"));
        assert!(s.handle_line("tt_map 53|Thành / Thôn|Ba Lăng Huyện|0|0"));
        assert!(s.handle_line("tt_map 37|Thành / Thôn|Biện Kinh|0|0"));
        assert!(s.handle_line("tt_map 10|Động / Bãi phụ|Nhạn Thạch Động|30|40"));
        assert!(s.handle_line("tt_map_list_end"));
        s.map_query = TextField::new().with_initial("ba lang");
        assert_eq!(s.filtered_maps().len(), 1);
        assert_eq!(s.filtered_maps()[0].world_id, 53);
    }

    #[test]
    fn test_tool_custom_blue_cmd_encoding_and_grid_scroll_bounds() {
        let cat = TestToolItemCatalog {
            loaded: true,
            entries: (0..65)
                .map(|i| CatalogEntry {
                    key: format!("eq:0:{i}:10"),
                    cat: CatalogCat::Equip,
                    display_id: format!("0:{i}:10"),
                    name: format!("Kiếm {i}"),
                    folded_name: format!("kiem {i}"),
                    stack_max: 1,
                    script: String::new(),
                    spr: r"\spr\item\test.spr".into(),
                    detail: 0,
                    particular: i as u16,
                    level: 10,
                    quality: 0,
                    customizable: true,
                    fixed_series: None,
                    preview_item: ClientItem::default(),
                })
                .collect(),
        };
        let mut s = TestToolState::default();
        s.item_cat = CatalogCat::Equip;
        s.refresh_item_filter(&cat);
        assert_eq!(s.item_filtered.len(), 65);
        assert_eq!(s.grid_total_rows(), 7);
        assert_eq!(s.grid_max_row_offset(), 2);
        assert!(s.scroll_item_grid(5));
        assert_eq!(s.item_grid_row_offset, 2, "clamped at max row offset");
        assert!(!s.scroll_item_grid(1));

        s.item_selected = Some("eq:0:1:10".into());
        s.custom_series = 2;
        s.custom_lines[0] = Some(CustomLineChoice {
            attr_id: 126,
            req_level: 10,
            val: NumberField::new(10, 50).with_initial(50),
        });
        assert_eq!(
            build_custom_create_cmd(&s, &cat),
            Some("test_tool item_create_custom 0 1 10 2 126:10:50".into())
        );
    }

    #[test]
    fn test_tool_backdrop_3slice_and_procedural_fallback_match_panel_size() {
        let w = TEST_TOOL_SIZE.x as u32;
        let h = TEST_TOOL_SIZE.y as u32;
        let proc_bg = build_procedural_panel_backdrop(w, h);
        assert_eq!(proc_bg.texture_descriptor.size.width, w);
        assert_eq!(proc_bg.texture_descriptor.size.height, h);
        assert_eq!(proc_bg.data.as_ref().unwrap().len(), (w * h * 4) as usize);

        let src_h = 463u32;
        let mut src = vec![0u8; (w * src_h * 4) as usize];
        // Mark row 5 (top cap), row 200 (middle), row 460 (bottom cap)
        src[(5 * w as usize) * 4] = 111;
        src[(200 * w as usize) * 4] = 222;
        src[(460 * w as usize) * 4] = 77;
        let sliced = vertical_3slice_rgba(&src, w, src_h, h, 76, 28).expect("3slice ok");
        assert_eq!(sliced.texture_descriptor.size.width, w);
        assert_eq!(sliced.texture_descriptor.size.height, h);
        let bytes = sliced.data.unwrap();
        assert_eq!(bytes[(5 * w as usize) * 4], 111, "top cap preserved");
        assert_eq!(bytes[((h - 3) * w) as usize * 4], 77, "bottom cap preserved");
    }

    #[test]
    fn test_tool_hotkey_is_alt_p() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::Backquote);
        assert!(!is_toggle_hotkey_pressed(&keys), "backquote must no longer toggle");

        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyP);
        assert!(!is_toggle_hotkey_pressed(&keys), "bare P is Team hotkey");

        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::KeyP);
        assert!(!is_toggle_hotkey_pressed(&keys), "Ctrl+P is Tong hotkey");

        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::AltLeft);
        keys.press(KeyCode::KeyP);
        assert!(is_toggle_hotkey_pressed(&keys), "Alt+P must toggle test tool");

        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::AltRight);
        keys.press(KeyCode::KeyP);
        assert!(is_toggle_hotkey_pressed(&keys), "Right Alt+P must toggle test tool");

        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::AltLeft);
        keys.press(KeyCode::KeyP);
        assert!(!is_toggle_hotkey_pressed(&keys), "Ctrl+Alt+P must not toggle test tool");
    }

    #[test]
    fn scrollbar_drag_maps_cursor_to_clamped_offsets() {
        let (thumb_h, max_off) = scrollbar_thumb_metrics(200.0, 5, 25);
        assert_eq!(max_off, 20);
        assert!((thumb_h - 40.0).abs() < 1e-3);

        assert_eq!(scrollbar_offset_from_cursor(0.0, 100.0, 200.0, thumb_h, max_off), 0);
        assert_eq!(scrollbar_offset_from_cursor(120.0, 100.0, 200.0, thumb_h, max_off), 0);
        assert_eq!(scrollbar_offset_from_cursor(200.0, 100.0, 200.0, thumb_h, max_off), 10);
        assert_eq!(scrollbar_offset_from_cursor(280.0, 100.0, 200.0, thumb_h, max_off), 20);
        assert_eq!(scrollbar_offset_from_cursor(999.0, 100.0, 200.0, thumb_h, max_off), 20);

        let mut s = TestToolState::default();
        s.item_filtered = (0..100).collect(); // 10 rows total, 5 visible -> max_off = 5
        assert!(apply_scrollbar_drag(&mut s, ScrollbarId::ItemGrid, 300.0, 100.0, 200.0));
        assert_eq!(s.item_grid_row_offset, 5);
        assert!(!apply_scrollbar_drag(&mut s, ScrollbarId::ItemGrid, 300.0, 100.0, 200.0));
    }
}
