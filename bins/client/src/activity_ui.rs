//! Bảng HUD "Hướng dẫn hoạt động" chuẩn SHXT (RE từ `huongdan.js`, `lich-hd.js`, `tra-cuu.js`,
//! `trothu.js`, tái dùng khung/nút/sprite có sẵn trong `data/client/spr/ui3/`).
//!
//! 3 Tab:
//! - `Lịch trình hoạt động`: 3 hoạt động theo giờ (Tống Kim, Phong Lăng Độ, Boss Hoàng Kim),
//!   3 hoạt động hằng ngày (Vượt Ải, Nhiệm vụ Sát thủ, Nhiệm vụ Dã Tẩu), chi tiết mục đang chọn,
//!   và danh sách Sắp diễn ra. Không có thanh tiến độ hằng ngày.
//! - `Tra cứu`: 4 nhóm (Hoạt động, Rơi đồ từ quái, Vật phẩm, Chỉ số & thuộc tính), tìm kiếm bỏ dấu.
//! - `Ngũ hành`: Sơ đồ 10 ô trang bị kích dòng ẩn theo hệ vũ khí + danh sách nhóm ô theo hệ.

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::asset::RenderAssetUsages;

use crate::audio::{Audio, UiSound};
use crate::bitmap_font::{Align, BitmapText};
use crate::files::{full_frame_image, Files};
use crate::hud_ui::{PlayerStats, BG_BTN, BG_BTN_HOVER, BG_PANEL, BORDER_GOLD, TEXT_RED};
use crate::inv_ui::{accrued_by, activators, series_name, InventoryState, EQUIP_SLOT_LABELS};
use crate::module::{add_lines, ClientSet, EnterGame, LeaveGame, ModuleLines, ServerLine};
use crate::ui::{load_spr_frames, Rect4};
use crate::ui_kit::{
    hit_test_opt, set_node_visible, sync_window_node, wheel_line_delta, InputOutcome,
    ItemIconCache, KeyboardFocusOwner, SprButtonFrames, TabBarState, TextField, UiKeyboardFocus,
    UiWindow, UiWindowClosed,
};
use crate::ui_manager::{UiLayer, UiPointerState, UiSurface, UiSurfaceKind, MINIMAP_TOP};
use crate::{Form, Net};

pub const ID: &str = "activity-guide";
pub const ACTIVITY_WINDOW_ID: &str = "activity_panel";
const SEARCH_FOCUS_OWNER: KeyboardFocusOwner = KeyboardFocusOwner::Custom("activity_search");
pub const WINDOW_SIZE: Vec2 = Vec2::new(650.0, 450.0);

const PANEL_SPR: &str = r"\Spr\Ui3\vltk_vi\ktc_panel.spr";
const TAB_SPR: &str = r"\Spr\Ui3\vltk_vi\ktc_tab.spr";
const CLOSE_SPR: &str = r"\Spr\Ui3\vltk_vi\rank_close.spr";
const BTN_SPR: &str = r"\Spr\Ui3\vltk_vi\quest_btn.spr";
const EQUIP_MALE_SPR: &str = r"\spr\ui3\状态与装备\看对方装备－男.spr";
const EQUIP_FEMALE_SPR: &str = r"\spr\ui3\状态与装备\看对方装备－女.spr";

const BTN_W: f32 = 28.0;
const BTN_H: f32 = 26.0;
const BTN_RIGHT: f32 = 138.0;
const HEADER_H: f32 = 33.0;
const TAB_Y: f32 = 34.0;
const TAB_H: f32 = 19.0;
const CONTENT_X: f32 = 19.0;
const CONTENT_Y: f32 = 54.0;
const CONTENT_W: f32 = 612.0;
const CONTENT_H: f32 = 373.0;

const POLL_INTERVAL: Duration = Duration::from_secs(60);
const COUNTDOWN_INTERVAL: Duration = Duration::from_secs(15);

// Bảng màu khớp chính xác `game.css` của Võ Lâm Idle (HuyHuyy).
const HD_TITLE: Color = Color::srgb_u8(205, 255, 232);
const HD_CLOCK: Color = Color::srgb_u8(255, 250, 196);
const HD_TAB_ON: Color = Color::srgb_u8(225, 213, 43);
const HD_TAB_OFF: Color = Color::srgb_u8(169, 211, 190);
const HD_SALMON: Color = Color::srgb_u8(240, 127, 80);
const HD_YELLOW: Color = Color::srgb_u8(255, 250, 0);
const HD_GOLD: Color = Color::srgb_u8(255, 217, 78);
const HD_LIME: Color = Color::srgb_u8(218, 255, 165);
const HD_GREEN: Color = Color::srgb_u8(110, 255, 110);
const HD_MINT: Color = Color::srgb_u8(169, 211, 190);
const HD_MUTED: Color = Color::srgb_u8(150, 150, 140);
const HD_ROW_SEL: Color = Color::srgba_u8(110, 110, 90, 145);
const HD_MAROON: Color = Color::srgb_u8(56, 19, 15);
const HD_PANE_STONE: Color = Color::srgba_u8(42, 40, 34, 248);
const HD_DIVIDER: Color = Color::srgb_u8(10, 10, 8);
const HD_BORDER_BRONZE: Color = Color::srgb_u8(106, 90, 53);
const HD_BORDER_BRONZE_HI: Color = Color::srgb_u8(201, 169, 90);
const HD_CARD_DARK: Color = Color::srgb_u8(26, 22, 16);
const HD_CARD_BORDER: Color = Color::srgb_u8(74, 63, 40);
const HD_SLOT_TEXT: Color = Color::srgb_u8(225, 221, 200);
const DOT_ACTIVE: Color = Color::srgb_u8(235, 52, 46);
const HD_EXP_BLUE: Color = Color::srgb_u8(80, 196, 255);
const HD_EXP_BG: Color = Color::srgb_u8(14, 34, 62);
const HD_EXP_BORDER: Color = Color::srgb_u8(118, 96, 54);
const HD_BLACK: Color = Color::srgb_u8(6, 6, 5);
const TAB_LABELS: [&str; 3] = ["Lịch trình hoạt động", "Tra cứu", "Ngũ hành"];
const TAB_WIDTHS: [f32; 3] = [146.0, 104.0, 104.0];

// Vị trí 10 ô trang bị khớp `data/client/ui/ui3/看对方玩家装备.ini`
// theo thứ tự slot server `0..10` (trừ `PAPERDOLL_CROP_Y = 104.0`).
const PAPERDOLL_W: f32 = 205.0;
const PAPERDOLL_H: f32 = 290.0;
const PAPERDOLL_IMG_H: f32 = 448.0;
const PAPERDOLL_CROP_Y: f32 = 104.0;
const PAPERDOLL_SLOTS: [Rect4; 10] = [
    Rect4 { x: 63.0, y: 115.0 - PAPERDOLL_CROP_Y, w: 50.0, h: 50.0 },  // 0 Mũ
    Rect4 { x: 145.0, y: 159.0 - PAPERDOLL_CROP_Y, w: 50.0, h: 24.0 }, // 1 Dây chuyền
    Rect4 { x: 145.0, y: 199.0 - PAPERDOLL_CROP_Y, w: 50.0, h: 102.0 }, // 2 Vũ khí
    Rect4 { x: 63.0, y: 176.0 - PAPERDOLL_CROP_Y, w: 50.0, h: 76.0 },  // 3 Áo
    Rect4 { x: 63.0, y: 263.0 - PAPERDOLL_CROP_Y, w: 50.0, h: 24.0 },  // 4 Đai lưng
    Rect4 { x: 8.0, y: 159.0 - PAPERDOLL_CROP_Y, w: 24.0, h: 50.0 },   // 5 Bao tay
    Rect4 { x: 8.0, y: 217.0 - PAPERDOLL_CROP_Y, w: 24.0, h: 24.0 },   // 6 Nhẫn 1
    Rect4 { x: 8.0, y: 247.0 - PAPERDOLL_CROP_Y, w: 24.0, h: 24.0 },   // 7 Nhẫn 2
    Rect4 { x: 8.0, y: 281.0 - PAPERDOLL_CROP_Y, w: 24.0, h: 50.0 },   // 8 Ngọc bội
    Rect4 { x: 145.0, y: 330.0 - PAPERDOLL_CROP_Y, w: 50.0, h: 50.0 }, // 9 Giày
];

pub fn plugin(app: &mut App) {
    add_lines(
        app,
        ID,
        &[
            "act_now",
            "act_timed",
            "act_daily",
            "act_sched_end",
            "act_cat",
            "act_entry",
            "act_detail",
            "act_block",
            "act_lookup_end",
        ],
    );
    app.init_resource::<ActivityUiState>()
        .init_resource::<ActivityArt>()
        .add_systems(ServerLine, read_line.after(crate::network))
        .add_systems(EnterGame, spawn)
        .add_systems(LeaveGame, |mut state: ResMut<ActivityUiState>| {
            *state = ActivityUiState::default();
        })
        .add_systems(
            Update,
            (
                update_activity_ui
                    .in_set(ClientSet::Input)
                    .after(crate::sysmsg_ui::update_sysmsg_ui)
                    .before(crate::esc_menu::update_esc_menu),
                sync_activity_ui
                    .in_set(ClientSet::Draw)
                    .after(crate::nearby_ui::sync)
                    .before(crate::ui_kit::sync_ui_windows),
            ),
        );
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActivityTab {
    #[default]
    Schedule,
    Lookup,
    Elements,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimedActivity {
    pub id: String,
    pub name: String,
    pub schedule: String,
    pub status: String, // "active" | "upcoming" | "ended"
    pub start_ms: i64,
    pub end_ms: i64,
    pub next_ms: i64,
    pub live_note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DailyActivity {
    pub id: String,
    pub name: String,
    pub npc: String,
    pub done: i32,
    pub max: i32,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LookupCategory {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LookupEntry {
    pub id: String,
    pub cat_id: String,
    pub lich_id: String,
    pub title: String,
    pub summary: String,
    pub keywords: String,
    pub details: Vec<(String, String)>,
    pub blocks: Vec<(String, String)>,
}

#[derive(Resource)]
pub struct ActivityUiState {
    pub open: bool,
    pub tab: ActivityTab,
    pub selected_activity: String,
    pub selected_lookup: String,
    pub search_query: String,
    pub search_focused: bool,
    pub search_consumed_key: bool,
    pub selected_weapon_series: Option<u8>,
    pub server_offset_ms: i64,
    pub tz_offset_min: i32,
    pub timed: Vec<TimedActivity>,
    pub daily: Vec<DailyActivity>,
    pub categories: Vec<LookupCategory>,
    pub entries: Vec<LookupEntry>,
    pub lookup_scroll: usize,
    pub content_scroll: usize,
    pending_timed: Vec<TimedActivity>,
    pending_daily: Vec<DailyActivity>,
    pending_cats: Vec<LookupCategory>,
    pending_entries: Vec<LookupEntry>,
    pub lookup_requested: bool,
    pub schedule_requested: bool,
    last_poll: Option<Instant>,
    last_countdown_tick: Option<Instant>,
    pub dirty: bool,
    pub tooltip_hover: bool,
    pub hovered_btn: bool,
    pub hovered_close: bool,
    pub countdown_bucket: u64,
    auto_tab_applied: bool,
}

impl Default for ActivityUiState {
    fn default() -> Self {
        Self {
            open: false,
            tab: ActivityTab::Schedule,
            selected_activity: "tong_kim".into(),
            selected_lookup: String::new(),
            search_query: String::new(),
            search_focused: false,
            search_consumed_key: false,
            selected_weapon_series: None,
            server_offset_ms: 0,
            tz_offset_min: 7 * 60,
            timed: Vec::new(),
            daily: Vec::new(),
            categories: Vec::new(),
            entries: Vec::new(),
            lookup_scroll: 0,
            content_scroll: 0,
            pending_timed: Vec::new(),
            pending_daily: Vec::new(),
            pending_cats: Vec::new(),
            pending_entries: Vec::new(),
            lookup_requested: false,
            schedule_requested: false,
            last_poll: None,
            last_countdown_tick: None,
            dirty: true,
            tooltip_hover: false,
            hovered_btn: false,
            hovered_close: false,
            countdown_bucket: 0,
            auto_tab_applied: false,
        }
    }
}

impl ActivityUiState {
    pub fn tab_bar(&self) -> TabBarState {
        let mut bar = TabBarState::new(3);
        bar.select(match self.tab {
            ActivityTab::Schedule => 0,
            ActivityTab::Lookup => 1,
            ActivityTab::Elements => 2,
        });
        bar
    }

    pub fn close(&mut self) {
        self.open = false;
        self.search_focused = false;
        self.dirty = true;
    }

    #[allow(dead_code)]
    pub fn blocks_keyboard(&self) -> bool {
        self.open && (self.search_focused || self.search_consumed_key)
    }

    pub fn has_active_event(&self) -> bool {
        self.timed.iter().any(|t| t.status == "active")
    }

    pub fn server_now_ms(&self) -> i64 {
        local_unix_ms() + self.server_offset_ms
    }

    pub fn handle_line(&mut self, line: &str) -> bool {
        if let Some(rest) = line.strip_prefix("act_now ") {
            let mut parts = rest.split('|');
            if let Some(now_ms) = parts.next().and_then(|s| s.parse::<i64>().ok()) {
                self.server_offset_ms = now_ms - local_unix_ms();
            }
            if let Some(tz) = parts.next().and_then(|s| s.parse::<i32>().ok()) {
                self.tz_offset_min = tz;
            }
            self.pending_timed.clear();
            self.pending_daily.clear();
            return true;
        }
        if let Some(rest) = line.strip_prefix("act_timed ") {
            let cols: Vec<&str> = rest.splitn(8, '|').collect();
            if cols.len() >= 8 {
                self.pending_timed.push(TimedActivity {
                    id: cols[0].to_string(),
                    name: cols[1].to_string(),
                    schedule: cols[2].to_string(),
                    status: cols[3].to_string(),
                    start_ms: cols[4].parse().unwrap_or(0),
                    end_ms: cols[5].parse().unwrap_or(0),
                    next_ms: cols[6].parse().unwrap_or(0),
                    live_note: cols[7].to_string(),
                });
            }
            return true;
        }
        if let Some(rest) = line.strip_prefix("act_daily ") {
            let cols: Vec<&str> = rest.splitn(6, '|').collect();
            if cols.len() >= 6 {
                self.pending_daily.push(DailyActivity {
                    id: cols[0].to_string(),
                    name: cols[1].to_string(),
                    npc: cols[2].to_string(),
                    done: cols[3].parse().unwrap_or(0),
                    max: cols[4].parse().unwrap_or(1),
                    note: cols[5].to_string(),
                });
            }
            return true;
        }
        if line == "act_sched_end" {
            self.timed = std::mem::take(&mut self.pending_timed);
            self.daily = std::mem::take(&mut self.pending_daily);
            self.dirty = true;
            return true;
        }
        if let Some(rest) = line.strip_prefix("act_cat ") {
            if let Some((id, name)) = rest.split_once('|') {
                self.pending_cats.push(LookupCategory {
                    id: id.to_string(),
                    name: name.to_string(),
                });
            }
            return true;
        }
        if let Some(rest) = line.strip_prefix("act_entry ") {
            let cols: Vec<&str> = rest.splitn(6, '|').collect();
            if cols.len() >= 6 {
                self.pending_entries.push(LookupEntry {
                    id: cols[0].to_string(),
                    cat_id: cols[1].to_string(),
                    lich_id: cols[2].to_string(),
                    title: cols[3].to_string(),
                    summary: cols[4].to_string(),
                    keywords: cols[5].to_string(),
                    details: Vec::new(),
                    blocks: Vec::new(),
                });
            }
            return true;
        }
        if let Some(rest) = line.strip_prefix("act_detail ") {
            let cols: Vec<&str> = rest.splitn(3, '|').collect();
            if cols.len() >= 3 {
                if let Some(e) = self.pending_entries.iter_mut().find(|e| e.id == cols[0]) {
                    e.details.push((cols[1].to_string(), cols[2].to_string()));
                }
            }
            return true;
        }
        if let Some(rest) = line.strip_prefix("act_block ") {
            let cols: Vec<&str> = rest.splitn(3, '|').collect();
            if cols.len() >= 3 {
                if let Some(e) = self.pending_entries.iter_mut().find(|e| e.id == cols[0]) {
                    e.blocks.push((cols[1].to_string(), cols[2].to_string()));
                }
            }
            return true;
        }
        if line == "act_lookup_end" {
            self.categories = std::mem::take(&mut self.pending_cats);
            self.entries = std::mem::take(&mut self.pending_entries);
            if self.selected_lookup.is_empty() {
                if let Some(first) = self.entries.first() {
                    self.selected_lookup = first.id.clone();
                }
            }
            self.dirty = true;
            return true;
        }
        false
    }

    pub fn lookup_entry_for_activity(&self, lich_id: &str) -> Option<&LookupEntry> {
        self.entries.iter().find(|e| e.lich_id == lich_id)
    }

    pub fn filtered_entries(&self) -> Vec<&LookupEntry> {
        let q = fold_vi(&self.search_query);
        let terms: Vec<&str> = q.split_whitespace().filter(|t| !t.is_empty()).collect();
        self.entries
            .iter()
            .filter(|e| {
                if terms.is_empty() {
                    return true;
                }
                let hay = fold_vi(&format!("{} {} {}", e.title, e.summary, e.keywords));
                terms.iter().all(|t| hay.contains(t))
            })
            .collect()
    }
}

/// Vùng trống kéo cửa sổ (thanh tiêu đề trên `y <= HEADER_H`).
pub fn is_bare_at(p_logical: Vec2) -> bool {
    p_logical.y >= 0.0 && p_logical.y <= HEADER_H
}

fn local_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn label_align(text: impl Into<String>, px: f32, color: Color, align: Align) -> BitmapText {
    BitmapText {
        align,
        ..BitmapText::label(text, px, color)
    }
}

/// Phân tích inline `<y>...</y>`, `<g>...</g>`, `<c>...</c>` sang `BitmapText::spans`.
fn parse_rich_spans(raw: &str, default_color: Color) -> (String, Vec<(usize, Color)>) {
    let mut text = String::with_capacity(raw.len());
    let mut spans = Vec::new();
    let mut stack = vec![default_color];
    let mut rest = raw;

    while let Some(lt) = rest.find('<') {
        text.push_str(&rest[..lt]);
        let after = &rest[lt + 1..];
        let Some(gt) = after.find('>') else {
            text.push('<');
            rest = after;
            continue;
        };
        let tag = &after[..gt];
        let next_color = match tag {
            "y" => Some(HD_YELLOW),
            "g" => Some(HD_GREEN),
            "c" => Some(HD_SALMON),
            "/y" | "/g" | "/c" => {
                if stack.len() > 1 {
                    stack.pop();
                }
                let restore = *stack.last().unwrap_or(&default_color);
                spans.push((text.chars().count(), restore));
                rest = &after[gt + 1..];
                continue;
            }
            _ => None,
        };
        if let Some(col) = next_color {
            stack.push(col);
            spans.push((text.chars().count(), col));
            rest = &after[gt + 1..];
        } else {
            text.push('<');
            text.push_str(tag);
            text.push('>');
            rest = &after[gt + 1..];
        }
    }
    text.push_str(rest);
    (text, spans)
}

fn rich_label(raw: &str, px: f32, default_color: Color, wrap_px: f32) -> BitmapText {
    let (text, spans) = parse_rich_spans(raw, default_color);
    let mut bt = BitmapText::label(text, px, default_color).wrapped(wrap_px);
    bt.spans = spans;
    bt
}

/// Bỏ dấu tiếng Việt để tìm kiếm trong tab `Tra cứu`.
pub fn fold_vi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ' | 'ặ' | 'ẳ' | 'ẵ'
            | 'À' | 'Á' | 'Ạ' | 'Ả' | 'Ã' | 'Â' | 'Ầ' | 'Ấ' | 'Ậ' | 'Ẩ' | 'Ẫ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ặ' | 'Ẳ' | 'Ẵ' => 'a',
            'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ'
            | 'È' | 'É' | 'Ẹ' | 'Ẻ' | 'Ẽ' | 'Ê' | 'Ề' | 'Ế' | 'Ệ' | 'Ể' | 'Ễ' => 'e',
            'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' | 'Ì' | 'Í' | 'Ị' | 'Ỉ' | 'Ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ' | 'ợ' | 'ở' | 'ỡ'
            | 'Ò' | 'Ó' | 'Ọ' | 'Ỏ' | 'Õ' | 'Ô' | 'Ồ' | 'Ố' | 'Ộ' | 'Ổ' | 'Ỗ' | 'Ơ' | 'Ờ' | 'Ớ' | 'Ợ' | 'Ở' | 'Ỡ' => 'o',
            'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ'
            | 'Ù' | 'Ú' | 'Ụ' | 'Ủ' | 'Ũ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ự' | 'Ử' | 'Ữ' => 'u',
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' | 'Ỳ' | 'Ý' | 'Ỵ' | 'Ỷ' | 'Ỹ' => 'y',
            'đ' | 'Đ' => 'd',
            c => c.to_ascii_lowercase(),
        };
        out.push(mapped);
    }
    out
}

pub fn element_color(series: u8) -> Color {
    match series % 5 {
        0 => Color::srgb_u8(255, 216, 74),  // Kim
        1 => Color::srgb_u8(94, 224, 94),   // Mộc
        2 => Color::srgb_u8(79, 182, 255),  // Thủy
        3 => Color::srgb_u8(255, 90, 74),   // Hỏa
        _ => Color::srgb_u8(236, 220, 184), // Thổ
    }
}

/// Tính hệ ngũ hành cần mặc cho 10 ô trang bị (`0..10`) từ hệ vũ khí (`slot = 2`),
/// dùng trực tiếp `inv_ui::activators` và `inv_ui::accrued_by`.
pub fn recommended_slot_series(weapon_series: u8) -> [u8; 10] {
    let mut out = [None; 10];
    let w = weapon_series % 5;
    out[2] = Some(w);
    let mut queue = VecDeque::from([2usize]);
    while let Some(slot) = queue.pop_front() {
        let Some(cur) = out[slot] else { continue };
        let need = accrued_by(cur);
        for act in activators(slot) {
            if act < 10 && out[act].is_none() {
                out[act] = Some(need);
                queue.push_back(act);
            }
        }
    }
    std::array::from_fn(|i| out[i].unwrap_or(0))
}

/// Hệ món đồ được kích thêm 1 dòng ẩn bởi nhân vật hệ `player_series`
/// (tìm `dst` sao cho `accrued_by(dst) == player_series`, khớp `item_hover.rs:311`).
pub fn item_series_activated_by(player_series: u8) -> u8 {
    let p = player_series % 5;
    (0u8..5).find(|&dst| accrued_by(dst) == p).unwrap_or(0)
}

fn format_remaining(ms: i64) -> String {
    let mins = ((ms.max(0)) + 59_999) / 60_000;
    if mins >= 1440 {
        format!("{} ngày", mins / 1440)
    } else if mins >= 60 {
        let h = mins / 60;
        let m = mins % 60;
        if m > 0 {
            format!("{h} giờ {m}")
        } else {
            format!("{h} giờ")
        }
    } else {
        format!("{mins} phút")
    }
}

fn format_server_clock(now_ms: i64, tz_offset_min: i32) -> String {
    let shifted = now_ms + (tz_offset_min as i64) * 60_000;
    let day_ms = 86_400_000i64;
    let days = shifted.div_euclid(day_ms);
    let rem = shifted.rem_euclid(day_ms);
    let hour = (rem / 3_600_000) as u32;
    let minute = ((rem % 3_600_000) / 60_000) as u32;
    let weekday = (days + 4).rem_euclid(7) as usize;
    const THU: [&str; 7] = ["CN", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy"];

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{} {:02}/{:02} · {:02}:{:02}", THU[weekday], d, m, hour, minute)
}

fn format_hm(ms: i64, tz_offset_min: i32) -> String {
    if ms <= 0 {
        return "—".into();
    }
    let shifted = ms + (tz_offset_min as i64) * 60_000;
    let rem = shifted.rem_euclid(86_400_000);
    let hour = (rem / 3_600_000) as u32;
    let minute = ((rem % 3_600_000) / 60_000) as u32;
    format!("{hour:02}:{minute:02}")
}

fn timed_status_label(t: &TimedActivity, now_ms: i64) -> (String, Color) {
    if t.status == "active" {
        ("Đang diễn ra".into(), HD_GREEN)
    } else if t.status == "ended" {
        ("Đã kết thúc".into(), HD_MUTED)
    } else if t.next_ms > now_ms {
        (format!("Còn {}", format_remaining(t.next_ms - now_ms)), HD_GOLD)
    } else {
        ("—".into(), HD_MUTED)
    }
}

// ---------------------------------------------------------------------------
// Components & Spawning
// ---------------------------------------------------------------------------

#[derive(Component)]
struct ActivityHudBtn;

#[derive(Component)]
struct ActivityRedDot;

#[derive(Component)]
struct ActivityTooltip;

#[derive(Component)]
pub struct ActivityPanel;

#[derive(Component)]
struct ActivityClockText;

#[derive(Component)]
struct ActivityTabBtn(ActivityTab, Vec<Handle<Image>>);

#[derive(Component)]
struct ActivityCloseBtn;

#[derive(Component)]
struct ActivityContentRoot;

#[derive(Component)]
struct ActivityAction(UiAction);

#[derive(Clone, Debug)]
enum UiAction {
    SelectActivity(String),
    OpenLookupEntry(String),
    SelectLookup(String),
    FocusSearch,
    ClearSearch,
    SelectWeaponSeries(u8),
}

fn read_line(lines: Res<ModuleLines>, mut state: ResMut<ActivityUiState>) {
    if let Some(line) = lines.of(ID) {
        state.handle_line(line);
    }
}

#[derive(Resource, Default)]
struct ActivityArt {
    floral_bg: Option<Handle<Image>>,
}

#[derive(Component)]
struct ActivityTabLabel(ActivityTab);

fn blit_rect(
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    src: &[u8],
    src_w: usize,
    src_h: usize,
    sx: usize,
    sy: usize,
    sw: usize,
    sh: usize,
    dx: usize,
    dy: usize,
) {
    for y in 0..sh {
        let py = dy + y;
        let qy = sy + y;
        if py >= dst_h || qy >= src_h {
            continue;
        }
        for x in 0..sw {
            let px = dx + x;
            let qx = sx + x;
            if px >= dst_w || qx >= src_w {
                continue;
            }
            let si = (qy * src_w + qx) * 4;
            let di = (py * dst_w + px) * 4;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

fn blit_circle_blend(
    dst: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    src: &[u8],
    src_w: usize,
    src_h: usize,
    scx: f32,
    scy: f32,
    dcx: f32,
    dcy: f32,
    radius: f32,
) {
    let r = radius.ceil() as i32;
    for dy in -r..=r {
        for dx in -r..=r {
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist > radius {
                continue;
            }
            let sx = (scx + dx as f32).round() as i32;
            let sy = (scy + dy as f32).round() as i32;
            let px = (dcx + dx as f32).round() as i32;
            let py = (dcy + dy as f32).round() as i32;
            if sx < 0 || sy < 0 || px < 0 || py < 0 {
                continue;
            }
            let (sx, sy, px, py) = (sx as usize, sy as usize, px as usize, py as usize);
            if sx >= src_w || sy >= src_h || px >= dst_w || py >= dst_h {
                continue;
            }
            let feather = ((radius - dist) * 1.2).clamp(0.0, 1.0);
            let si = (sy * src_w + sx) * 4;
            let di = (py * dst_w + px) * 4;
            let sa = (src[si + 3] as f32 / 255.0) * feather;
            for c in 0..3 {
                let v = src[si + c] as f32 * sa + dst[di + c] as f32 * (1.0 - sa);
                dst[di + c] = v.clamp(0.0, 255.0) as u8;
            }
            dst[di + 3] = 255;
        }
    }
}

fn fill_rect(dst: &mut [u8], dst_w: usize, dst_h: usize, x0: usize, y0: usize, x1: usize, y1: usize, rgba: [u8; 4]) {
    let y_end = y1.min(dst_h);
    let x_end = x1.min(dst_w);
    for y in y0..y_end {
        for x in x0..x_end {
            let i = (y * dst_w + x) * 4;
            dst[i..i + 4].copy_from_slice(&rgba);
        }
    }
}

fn make_rgba_image(w: usize, h: usize, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Ghép khung ngoài `650×450` và nền hoa văn `612×373` trực tiếp từ sprite gốc SHXT
/// `\Spr\Ui3\vltk_vi\ktc_panel.spr` (không sao chép PNG từ bên ngoài).
fn compose_huyhuy_art(files: &Files, images: &mut Assets<Image>) -> (Option<Handle<Image>>, Option<Handle<Image>>) {
    let Some(spr) = files.spr(PANEL_SPR) else {
        return (None, None);
    };
    let Some(full) = full_frame_image(&spr, 0) else {
        return (None, None);
    };
    let (sw, sh) = (full.width() as usize, full.height() as usize);
    let Some(src) = full.data.as_ref() else {
        return (None, None);
    };
    if sw < 579 || sh < 524 {
        return (None, None);
    }

    // 1. Khung ngoài 650×450.
    let (fw, fh) = (WINDOW_SIZE.x as usize, WINDOW_SIZE.y as usize);
    let mut frame = vec![0u8; fw * fh * 4];
    fill_rect(&mut frame, fw, fh, 19, 54, 631, 427, [14, 12, 8, 245]);

    // Thanh tiêu đề trên (x=19..631, y=0..33): mirror-tile hoa văn sạch từ trái, xóa chữ "KỲ TRÂN CÁC".
    let pat_w = 172usize;
    for i in 0..(631 - 19) {
        let mx = i % (pat_w * 2);
        let sx = 19 + if mx < pat_w { mx } else { pat_w * 2 - 1 - mx };
        blit_rect(&mut frame, fw, fh, src, sw, sh, sx, 18, 1, 33, 19 + i, 0);
    }
    // Viền đen trên cùng và hai huy hiệu "壽" hai bên tiêu đề.
    blit_circle_blend(&mut frame, fw, fh, src, sw, sh, 204.0, 36.0, 196.0, 17.5, 11.5);
    blit_circle_blend(&mut frame, fw, fh, src, sw, sh, 374.0, 36.0, 454.0, 17.5, 11.5);
    // Dải tối sau hàng tab (y=33..54).
    fill_rect(&mut frame, fw, fh, 19, 33, 631, 54, [28, 18, 17, 255]);
    fill_rect(&mut frame, fw, fh, 19, 33, 631, 34, [2, 2, 2, 255]);
    fill_rect(&mut frame, fw, fh, 19, 53, 631, 54, [2, 2, 2, 255]);

    // 4 góc hoa văn hồi văn.
    blit_rect(&mut frame, fw, fh, src, sw, sh, 0, 18, 19, 19, 0, 0);
    blit_rect(&mut frame, fw, fh, src, sw, sh, 560, 18, 19, 19, 631, 0);
    blit_rect(&mut frame, fw, fh, src, sw, sh, 0, 500, 19, 23, 0, 427);
    blit_rect(&mut frame, fw, fh, src, sw, sh, 560, 500, 19, 23, 631, 427);

    // 2 cột ngọc bích dọc trái/phải (1:1 sắc nét, không kéo giãn).
    blit_rect(&mut frame, fw, fh, src, sw, sh, 0, 37, 19, 408, 0, 19);
    blit_rect(&mut frame, fw, fh, src, sw, sh, 560, 37, 19, 408, 631, 19);

    // Thanh đáy (y=427..450): mirror-tile hoa văn sạch.
    for i in 0..(631 - 19) {
        let mx = i % (pat_w * 2);
        let sx = 19 + if mx < pat_w { mx } else { pat_w * 2 - 1 - mx };
        blit_rect(&mut frame, fw, fh, src, sw, sh, sx, 500, 1, 23, 19 + i, 427);
    }
    fill_rect(&mut frame, fw, fh, 19, 427, 631, 428, [2, 2, 2, 255]);
    fill_rect(&mut frame, fw, fh, 0, 0, fw, 1, [2, 2, 2, 255]);
    fill_rect(&mut frame, fw, fh, 0, fh - 1, fw, fh, [2, 2, 2, 255]);

    // 2. Nền hoa văn cúc/mẫu đơn tối 612×373 cho Tab 1 & Tab 3 (mirror-tile để không có đường nối).
    let (cw, ch) = (CONTENT_W as usize, CONTENT_H as usize);
    let mut floral = vec![0u8; cw * ch * 4];
    let tile_w = 538usize; // src x = 20..558 (tránh hẳn 2 ô xanh ở y < 100)
    for y in 0..ch {
        let sy = 102 + y;
        for x in 0..cw {
            let mx = x % (tile_w * 2);
            let sx = 20 + if mx < tile_w { mx } else { tile_w * 2 - 1 - mx };
            let si = (sy * sw + sx) * 4;
            let di = (y * cw + x) * 4;
            let sa = (src[si + 3] as f32 / 255.0) * 0.80;
            let base = [14.0f32, 12.0, 8.0];
            for c in 0..3 {
                let v = src[si + c] as f32 * sa + base[c] * (1.0 - sa);
                floral[di + c] = v.clamp(0.0, 255.0) as u8;
            }
            floral[di + 3] = 255;
        }
    }

    (
        Some(images.add(make_rgba_image(fw, fh, frame))),
        Some(images.add(make_rgba_image(cw, ch, floral))),
    )
}

fn spawn(
    mut commands: Commands,
    files: Res<Files>,
    mut images: ResMut<Assets<Image>>,
    mut art: ResMut<ActivityArt>,
) {
    let btn_frames = SprButtonFrames::from_spr(&files, &mut images, BTN_SPR, 0, 1, 2, None);
    let (frame_img, floral_bg) = compose_huyhuy_art(&files, &mut images);
    art.floral_bg = floral_bg;
    let tab_frames = load_spr_frames(&files, &mut images, TAB_SPR);
    let close_frames = SprButtonFrames::from_spr(&files, &mut images, CLOSE_SPR, 0, 1, 2, None);

    // 1. Nút mở ở cạnh trái minimap (không đè minimap & quest tracker).
    let mut btn_entity = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(BTN_RIGHT),
            top: Val::Px(MINIMAP_TOP + 2.0),
            width: Val::Px(BTN_W),
            height: Val::Px(BTN_H),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(BG_BTN),
        BorderColor::all(BORDER_GOLD),
        GlobalZIndex(UiLayer::HUD_MINIMAP),
        UiSurface::new(UiSurfaceKind::ActivityBtn, UiLayer::HUD_MINIMAP),
        ActivityHudBtn,
    ));
    if let Some(frames) = btn_frames {
        let up = frames.up.clone();
        btn_entity.insert((ImageNode::new(up), frames));
    }
    btn_entity.with_children(|b| {
        b.spawn((
            label_align("Lịch", 9.0, HD_GOLD, Align::Center),
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(1.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                ..default()
            },
        ));
        // Chấm đỏ báo có hoạt động đang diễn ra.
        b.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(-2.0),
                top: Val::Px(-2.0),
                width: Val::Px(7.0),
                height: Val::Px(7.0),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(DOT_ACTIVE),
            BorderColor::all(Color::WHITE),
            ActivityRedDot,
        ));
    });

    // Tooltip hover cho nút.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(BTN_RIGHT),
                top: Val::Px(MINIMAP_TOP + BTN_H + 6.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                border: UiRect::all(Val::Px(1.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(BG_PANEL),
            BorderColor::all(BORDER_GOLD),
            GlobalZIndex(UiLayer::TOOLTIP),
            ActivityTooltip,
        ))
        .with_children(|tip| {
            tip.spawn(BitmapText::label(
                "Hướng dẫn hoạt động — lịch, tra cứu & ngũ hành (Alt+H)",
                11.0,
                HD_GOLD,
            ));
        });

    // 2. Cửa sổ chính 650×450 (ghép hoa văn SHXT theo mẫu Võ Lâm Idle - HuyHuyy).
    let mut root = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(187.0),
            top: Val::Px(130.0),
            width: Val::Px(WINDOW_SIZE.x),
            height: Val::Px(WINDOW_SIZE.y),
            display: Display::None,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(if frame_img.is_some() {
            Color::NONE
        } else {
            BG_PANEL
        }),
        GlobalZIndex(UiLayer::DOCK_LEFT),
        UiSurface::new(UiSurfaceKind::ActivityPanel, UiLayer::DOCK_LEFT),
        UiWindow::new(ACTIVITY_WINDOW_ID, UiSurfaceKind::ActivityPanel, UiLayer::DOCK_LEFT),
        ActivityPanel,
    ));
    if let Some(bg) = frame_img {
        root.insert(ImageNode::new(bg));
    }
    root.with_children(|p| {
        // Tiêu đề căn giữa & đồng hồ góc phải đặt thẳng lên dải hoa văn cổ.
        p.spawn((
            label_align("Hướng dẫn hoạt động", 15.0, HD_TITLE, Align::Center),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(7.0),
                ..default()
            },
        ));
        p.spawn((
            label_align("", 11.5, HD_CLOCK, Align::Right),
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                top: Val::Px(10.0),
                width: Val::Px(180.0),
                ..default()
            },
            ActivityClockText,
        ));

        // 3 Tab kiểu hoa văn liền mạch trên dải tối.
        let tabs = [ActivityTab::Schedule, ActivityTab::Lookup, ActivityTab::Elements];
        let mut x = CONTENT_X;
        for (idx, tab) in tabs.into_iter().enumerate() {
            let w = TAB_WIDTHS[idx];
            let selected = idx == 0;
            let mut t_ent = p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(x),
                    top: Val::Px(TAB_Y),
                    width: Val::Px(w),
                    height: Val::Px(TAB_H),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(if selected { BG_BTN_HOVER } else { BG_BTN }),
                BorderColor::all(HD_BLACK),
                ActivityTabBtn(tab, tab_frames.clone()),
            ));
            if let Some(f) = tab_frames.get(usize::from(selected)).cloned() {
                t_ent.insert(ImageNode::new(f));
            }
            t_ent.with_children(|t| {
                t.spawn((
                    BitmapText::label(
                        TAB_LABELS[idx],
                        11.5,
                        if selected { HD_TAB_ON } else { HD_TAB_OFF },
                    ),
                    ActivityTabLabel(tab),
                ));
            });
            x += w + 1.0;
        }

        // Khung nội dung động 612×373 ở (19, 54).
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(CONTENT_X),
                top: Val::Px(CONTENT_Y),
                width: Val::Px(CONTENT_W),
                height: Val::Px(CONTENT_H),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(14, 12, 8, 245)),
            ActivityContentRoot,
        ));

        // Nút Đóng gốc SHXT (`rank_close.spr` 151×19) hòa vào thanh đáy.
        let close_w = 151.0;
        let close_h = 19.0;
        let mut c_ent = p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px((WINDOW_SIZE.x - close_w) * 0.5),
                top: Val::Px(429.0),
                width: Val::Px(close_w),
                height: Val::Px(close_h),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
            ActivityCloseBtn,
        ));
        if let Some(frames) = close_frames {
            let up = frames.up.clone();
            c_ent.insert((ImageNode::new(up), frames));
        } else {
            c_ent.with_children(|c| {
                c.spawn(BitmapText::label("Đóng", 12.0, HD_CLOCK));
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Input handling
// ---------------------------------------------------------------------------

#[derive(bevy::ecs::system::SystemParam)]
struct ActivityInputQueries<'w, 's> {
    btn_q: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<ActivityHudBtn>>,
    panel_q: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<ActivityPanel>>,
    tab_q: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform, &'static ActivityTabBtn)>,
    close_q: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform), With<ActivityCloseBtn>>,
    action_q: Query<'w, 's, (&'static ComputedNode, &'static UiGlobalTransform, &'static ActivityAction)>,
}

#[allow(clippy::too_many_arguments)]
fn update_activity_ui(
    f: Res<Form>,
    net: Res<Net>,
    audio: Res<Audio>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut char_ev: MessageReader<KeyboardInput>,
    mut wheel_ev: MessageReader<MouseWheel>,
    mut win_closed: MessageReader<UiWindowClosed>,
    mut kb_focus: ResMut<UiKeyboardFocus>,
    mut pointer: ResMut<UiPointerState>,
    mut state: ResMut<ActivityUiState>,
    q: ActivityInputQueries,
    mouse: Res<ButtonInput<MouseButton>>,
) {
    let ActivityInputQueries {
        btn_q,
        panel_q,
        tab_q,
        close_q,
        action_q,
    } = q;
    state.search_consumed_key = false;
    for ev in win_closed.read() {
        if ev.id == ACTIVITY_WINDOW_ID {
            state.close();
            kb_focus.release(SEARCH_FOCUS_OWNER);
        }
    }
    if !f.in_game {
        kb_focus.release(SEARCH_FOCUS_OWNER);
        return;
    }

    let now = Instant::now();
    if !state.auto_tab_applied {
        state.auto_tab_applied = true;
        if let Ok(tab_name) = std::env::var("JX_ACTIVITY_TAB") {
            let chosen = match tab_name.trim().to_ascii_lowercase().as_str() {
                "schedule" | "lich" | "0" => Some(ActivityTab::Schedule),
                "lookup" | "tracuu" | "1" => Some(ActivityTab::Lookup),
                "elements" | "nguhanh" | "2" => Some(ActivityTab::Elements),
                _ => None,
            };
            if let Some(tab) = chosen {
                state.open = true;
                state.tab = tab;
                let _ = net.tx.send("activity_schedule".into());
                let _ = net.tx.send("activity_lookup".into());
                state.schedule_requested = true;
                state.lookup_requested = true;
                state.last_poll = Some(now);
                state.dirty = true;
            }
        }
    }
    // Hỏi lịch lần đầu khi vào game và mỗi 60 giây (giữ chấm đỏ sống cả khi đóng bảng).
    let need_poll = !state.schedule_requested
        || state
            .last_poll
            .is_none_or(|t| now.duration_since(t) >= POLL_INTERVAL);
    if need_poll {
        let _ = net.tx.send("activity_schedule".into());
        state.schedule_requested = true;
        state.last_poll = Some(now);
    }

    // Tự đếm ngược mỗi 15 giây khi bảng đang mở.
    if state.open && state.tab == ActivityTab::Schedule {
        if state
            .last_countdown_tick
            .is_none_or(|t| now.duration_since(t) >= COUNTDOWN_INTERVAL)
        {
            state.last_countdown_tick = Some(now);
            state.countdown_bucket = state.countdown_bucket.wrapping_add(1);
            state.dirty = true;
        }
    }

    // Phím tắt Alt+H mở/đóng bảng.
    let alt_down = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if alt_down
        && keys.just_pressed(KeyCode::KeyH)
        && !kb_focus.is_blocked()
        && pointer.active_modal.is_none()
    {
        toggle_open(&mut state, &net, &audio);
    }

    // Nhập chữ ô tìm kiếm Tab Tra cứu qua `ui_kit::TextField` + `UiKeyboardFocus`.
    if state.open && state.tab == ActivityTab::Lookup && state.search_focused {
        kb_focus.claim(SEARCH_FOCUS_OWNER);
        let mut field = TextField::new()
            .with_max_chars(40)
            .with_initial(state.search_query.clone());
        let mut changed = false;
        for ev in char_ev.read() {
            match field.handle_key(ev) {
                InputOutcome::Changed => {
                    state.search_consumed_key = true;
                    changed = true;
                }
                InputOutcome::Submit => {
                    state.search_focused = false;
                    state.search_consumed_key = true;
                    kb_focus.release(SEARCH_FOCUS_OWNER);
                    changed = true;
                }
                InputOutcome::Cancel => {
                    state.search_focused = false;
                    state.search_consumed_key = true;
                    kb_focus.release(SEARCH_FOCUS_OWNER);
                    keys.clear_just_pressed(KeyCode::Escape);
                    changed = true;
                }
                InputOutcome::Unchanged => {}
            }
        }
        if changed {
            state.search_query = field.value;
            state.lookup_scroll = 0;
            state.content_scroll = 0;
            state.dirty = true;
        }
    } else {
        kb_focus.release(SEARCH_FOCUS_OWNER);
        char_ev.clear();
    }

    // Hover & click nút HUD.
    let btn_hit = btn_q
        .single()
        .is_ok_and(|(cn, tf)| hit_test_opt(pointer.cursor_phys, cn, tf));
    state.hovered_btn = pointer.allows(UiSurfaceKind::ActivityBtn) && btn_hit;
    state.tooltip_hover = state.hovered_btn;
    if pointer.allows_left(UiSurfaceKind::ActivityBtn)
        && mouse.just_pressed(MouseButton::Left)
        && btn_hit
    {
        toggle_open(&mut state, &net, &audio);
        if !state.open {
            kb_focus.release(SEARCH_FOCUS_OWNER);
        }
        pointer.consume_left();
    }

    if !state.open {
        wheel_ev.clear();
        return;
    }

    // Cuộn chuột trong tab Tra cứu qua `ui_kit::wheel_line_delta`.
    if state.tab == ActivityTab::Lookup && pointer.allows(UiSurfaceKind::ActivityPanel) {
        let dy = wheel_line_delta(&mut wheel_ev);
        if dy.abs() > 0.1 {
            let step = if dy > 0.0 { -1isize } else { 1isize };
            let local_x = match (pointer.cursor_phys, panel_q.single().ok()) {
                (Some(pt), Some((cn, tf))) if cn.size.x > 0.0 => {
                    let left_px = tf.translation.x - cn.size.x * 0.5;
                    (pt.x - left_px) / cn.size.x * WINDOW_SIZE.x
                }
                _ => WINDOW_SIZE.x,
            };
            if local_x < CONTENT_X + 212.0 {
                let next = (state.lookup_scroll as isize + step).max(0) as usize;
                if next != state.lookup_scroll {
                    state.lookup_scroll = next;
                    state.dirty = true;
                }
            } else {
                let next = (state.content_scroll as isize + step).max(0) as usize;
                if next != state.content_scroll {
                    state.content_scroll = next;
                    state.dirty = true;
                }
            }
        }
    } else {
        wheel_ev.clear();
    }

    let allow_panel = pointer.allows_left(UiSurfaceKind::ActivityPanel);
    let close_hit = close_q
        .single()
        .is_ok_and(|(cn, tf)| hit_test_opt(pointer.cursor_phys, cn, tf));
    state.hovered_close = allow_panel && close_hit;
    if !allow_panel || !mouse.just_pressed(MouseButton::Left) {
        return;
    }

    if close_hit {
        state.close();
        kb_focus.release(SEARCH_FOCUS_OWNER);
        audio.play_ui(UiSound::WndOpenClose);
        pointer.consume_left();
        return;
    }

    for (cn, tf, tab_btn) in &tab_q {
        if hit_test_opt(pointer.cursor_phys, cn, tf) {
            if state.tab != tab_btn.0 {
                state.tab = tab_btn.0;
                state.search_focused = false;
                kb_focus.release(SEARCH_FOCUS_OWNER);
                state.dirty = true;
                if state.tab == ActivityTab::Lookup && !state.lookup_requested {
                    let _ = net.tx.send("activity_lookup".into());
                    state.lookup_requested = true;
                }
                audio.play_ui(UiSound::WndOpenClose);
            }
            pointer.consume_left();
            return;
        }
    }

    // Ưu tiên ClearSearch nếu click vào nút x bên trong ô tìm kiếm.
    let mut picked: Option<UiAction> = None;
    for (cn, tf, act) in &action_q {
        if hit_test_opt(pointer.cursor_phys, cn, tf) {
            if matches!(act.0, UiAction::ClearSearch) {
                picked = Some(act.0.clone());
                break;
            }
            picked = Some(act.0.clone());
        }
    }
    if let Some(act) = picked {
        match act {
            UiAction::SelectActivity(id) => {
                state.selected_activity = id;
                state.dirty = true;
                audio.play_ui(UiSound::WndOpenClose);
            }
            UiAction::OpenLookupEntry(entry_id) => {
                state.tab = ActivityTab::Lookup;
                state.selected_lookup = entry_id;
                state.search_query.clear();
                state.search_focused = false;
                kb_focus.release(SEARCH_FOCUS_OWNER);
                state.content_scroll = 0;
                state.dirty = true;
                if !state.lookup_requested {
                    let _ = net.tx.send("activity_lookup".into());
                    state.lookup_requested = true;
                }
                audio.play_ui(UiSound::WndOpenClose);
            }
            UiAction::SelectLookup(entry_id) => {
                state.selected_lookup = entry_id;
                state.content_scroll = 0;
                state.search_focused = false;
                kb_focus.release(SEARCH_FOCUS_OWNER);
                state.dirty = true;
                audio.play_ui(UiSound::WndOpenClose);
            }
            UiAction::FocusSearch => {
                state.search_focused = true;
                kb_focus.claim(SEARCH_FOCUS_OWNER);
                state.dirty = true;
            }
            UiAction::ClearSearch => {
                state.search_query.clear();
                state.lookup_scroll = 0;
                state.dirty = true;
            }
            UiAction::SelectWeaponSeries(s) => {
                state.selected_weapon_series = Some(s);
                state.dirty = true;
                audio.play_ui(UiSound::WndOpenClose);
            }
        }
        pointer.consume_left();
        return;
    }

    if state.search_focused {
        state.search_focused = false;
        kb_focus.release(SEARCH_FOCUS_OWNER);
        state.dirty = true;
    }
}

fn toggle_open(state: &mut ActivityUiState, net: &Net, audio: &Audio) {
    state.open = !state.open;
    if state.open {
        let _ = net.tx.send("activity_schedule".into());
        state.schedule_requested = true;
        state.last_poll = Some(Instant::now());
        if !state.lookup_requested {
            let _ = net.tx.send("activity_lookup".into());
            state.lookup_requested = true;
        }
        state.dirty = true;
    } else {
        state.search_focused = false;
    }
    audio.play_ui(UiSound::WndOpenClose);
}

// ---------------------------------------------------------------------------
// Drawing / Sync
// ---------------------------------------------------------------------------

#[derive(bevy::ecs::system::SystemParam)]
#[allow(clippy::type_complexity)]
struct ActivitySyncQueries<'w, 's> {
    btn_q: Query<
        'w,
        's,
        (&'static mut Node, Option<&'static SprButtonFrames>, Option<&'static mut ImageNode>),
        (
            With<ActivityHudBtn>,
            Without<ActivityPanel>,
            Without<ActivityTooltip>,
            Without<ActivityRedDot>,
            Without<ActivityTabBtn>,
            Without<ActivityCloseBtn>,
        ),
    >,
    dot_q: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<ActivityRedDot>,
            Without<ActivityHudBtn>,
            Without<ActivityPanel>,
            Without<ActivityTooltip>,
        ),
    >,
    tip_q: Query<
        'w,
        's,
        &'static mut Node,
        (
            With<ActivityTooltip>,
            Without<ActivityHudBtn>,
            Without<ActivityPanel>,
            Without<ActivityRedDot>,
        ),
    >,
    panel_q: Query<
        'w,
        's,
        (&'static mut UiWindow, &'static mut Node),
        (
            With<ActivityPanel>,
            Without<ActivityHudBtn>,
            Without<ActivityTooltip>,
            Without<ActivityRedDot>,
        ),
    >,
    clock_q: Query<'w, 's, &'static mut BitmapText, (With<ActivityClockText>, Without<ActivityTabLabel>)>,
    tab_q: Query<
        'w,
        's,
        (&'static ActivityTabBtn, &'static mut BackgroundColor, Option<&'static mut ImageNode>),
        (Without<ActivityHudBtn>, Without<ActivityCloseBtn>),
    >,
    tab_label_q: Query<'w, 's, (&'static ActivityTabLabel, &'static mut BitmapText), Without<ActivityClockText>>,
    close_q: Query<
        'w,
        's,
        (Option<&'static SprButtonFrames>, Option<&'static mut ImageNode>),
        (With<ActivityCloseBtn>, Without<ActivityHudBtn>, Without<ActivityTabBtn>),
    >,
    content_q: Query<'w, 's, Entity, With<ActivityContentRoot>>,
}

#[allow(clippy::too_many_arguments)]
fn sync_activity_ui(
    mut commands: Commands,
    f: Res<Form>,
    files: Res<Files>,
    mut images: ResMut<Assets<Image>>,
    mut icon_cache: ResMut<ItemIconCache>,
    art: Res<ActivityArt>,
    stats: Res<PlayerStats>,
    inv: Res<InventoryState>,
    mut state: ResMut<ActivityUiState>,
    mut q: ActivitySyncQueries,
) {
    let show_btn = f.in_game;
    if let Ok((mut node, frames_opt, img_opt)) = q.btn_q.single_mut() {
        set_node_visible(&mut node, show_btn);
        if let (Some(frames), Some(mut img)) = (frames_opt, img_opt) {
            frames.apply(&mut img, true, state.open, state.hovered_btn, false);
        }
    }
    if let Ok(mut dot) = q.dot_q.single_mut() {
        set_node_visible(&mut dot, show_btn && state.has_active_event());
    }
    if let Ok(mut tip) = q.tip_q.single_mut() {
        set_node_visible(&mut tip, show_btn && state.tooltip_hover && !state.open);
    }
    if let Ok((mut win, mut panel)) = q.panel_q.single_mut() {
        sync_window_node(&mut win, &mut panel, f.in_game && state.open);
    }
    if !f.in_game || !state.open {
        return;
    }

    if let Ok(mut clock) = q.clock_q.single_mut() {
        clock.text = format_server_clock(state.server_now_ms(), state.tz_offset_min);
    }

    let active_tab = state.tab_bar().active;
    for (tab_btn, mut bg, img_opt) in &mut q.tab_q {
        let idx = match tab_btn.0 {
            ActivityTab::Schedule => 0,
            ActivityTab::Lookup => 1,
            ActivityTab::Elements => 2,
        };
        let selected = idx == active_tab;
        *bg = BackgroundColor(if selected { BG_BTN_HOVER } else { BG_BTN });
        if let (Some(mut img), Some(h)) = (img_opt, tab_btn.1.get(usize::from(selected))) {
            img.image = h.clone();
        }
    }
    for (tab_lbl, mut txt) in &mut q.tab_label_q {
        txt.color = if tab_lbl.0 == state.tab {
            HD_TAB_ON
        } else {
            HD_TAB_OFF
        };
    }

    if let Ok((frames_opt, img_opt)) = q.close_q.single_mut() {
        if let (Some(frames), Some(mut img)) = (frames_opt, img_opt) {
            frames.apply(&mut img, true, false, state.hovered_close, false);
        }
    }

    if !state.dirty {
        return;
    }
    let Ok(root_entity) = q.content_q.single() else {
        return;
    };
    state.dirty = false;
    commands.entity(root_entity).despawn_related::<Children>();

    match state.tab {
        ActivityTab::Schedule => build_schedule_tab(&mut commands, root_entity, &state, art.floral_bg.clone()),
        ActivityTab::Lookup => build_lookup_tab(&mut commands, root_entity, &state),
        ActivityTab::Elements => {
            let equip_spr = if stats.sex == 1 {
                EQUIP_FEMALE_SPR
            } else {
                EQUIP_MALE_SPR
            };
            let bg_handle = icon_cache.get_or_load(&files, &mut images, equip_spr);
            build_elements_tab(
                &mut commands,
                root_entity,
                &state,
                &stats,
                &inv,
                bg_handle,
                art.floral_bg.clone(),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Tab 1: Lịch trình hoạt động (theo mẫu HuyHuyy, KHÔNG có thanh tiến độ)
// ---------------------------------------------------------------------------

fn build_schedule_tab(
    commands: &mut Commands,
    root: Entity,
    state: &ActivityUiState,
    floral_bg: Option<Handle<Image>>,
) {
    let now_ms = state.server_now_ms();
    let left_w = 388.0;
    let gutter_x = left_w;
    let gutter_w = 16.0;
    let right_x = gutter_x + gutter_w;
    let right_w = CONTENT_W - right_x; // 208.0

    commands.entity(root).with_children(|r| {
        if let Some(bg) = floral_bg {
            r.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(CONTENT_W),
                    height: Val::Px(CONTENT_H),
                    ..default()
                },
                ImageNode::new(bg),
            ));
        }

        // --- Cột trái trên: Hoạt động theo giờ ---
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(left_w),
                height: Val::Px(186.0),
                border: UiRect::bottom(Val::Px(2.0)),
                flex_direction: FlexDirection::Column,
                padding: UiRect::new(Val::Px(6.0), Val::Px(4.0), Val::Px(6.0), Val::Px(4.0)),
                row_gap: Val::Px(3.0),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(HD_BLACK),
        ))
        .with_children(|box_el| {
            box_el.spawn(label_align("Hoạt động theo giờ", 12.5, HD_SALMON, Align::Center));
            spawn_table_header(box_el, "Tên hoạt động", "Giờ", "Trạng thái", 150.0, 114.0, 112.0);
            if state.timed.is_empty() {
                box_el.spawn(BitmapText::label(
                    "Đang tải lịch hoạt động...",
                    11.0,
                    HD_MUTED,
                ));
            } else {
                for t in &state.timed {
                    let (st_text, st_color) = timed_status_label(t, now_ms);
                    let selected = state.selected_activity == t.id;
                    let row_bg = if selected { HD_ROW_SEL } else { Color::NONE };
                    let time_col = if t.status == "active" && t.start_ms > 0 {
                        format_hm(t.start_ms, state.tz_offset_min)
                    } else if t.id == "phong_lang_do" {
                        "Giờ chẵn".into()
                    } else if t.next_ms > 0 {
                        format_hm(t.next_ms, state.tz_offset_min)
                    } else {
                        t.schedule.clone()
                    };
                    spawn_table_row(
                        box_el,
                        row_bg,
                        &t.name,
                        &time_col,
                        &st_text,
                        if selected { HD_SALMON } else { HD_LIME },
                        HD_GOLD,
                        st_color,
                        150.0,
                        114.0,
                        112.0,
                        UiAction::SelectActivity(t.id.clone()),
                    );
                }
            }
        });

        // --- Cột trái dưới: Hoạt động hằng ngày ---
        r.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(188.0),
            width: Val::Px(left_w),
            height: Val::Px(185.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::new(Val::Px(6.0), Val::Px(4.0), Val::Px(6.0), Val::Px(4.0)),
            row_gap: Val::Px(3.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|box_el| {
            box_el.spawn(label_align("Hoạt động hằng ngày", 12.5, HD_SALMON, Align::Center));
            spawn_table_header(box_el, "Tên hoạt động", "NPC đối thoại", "Hôm nay", 150.0, 128.0, 98.0);
            if state.daily.is_empty() {
                box_el.spawn(BitmapText::label(
                    "Đang tải tiến độ hôm nay...",
                    11.0,
                    HD_MUTED,
                ));
            } else {
                for d in &state.daily {
                    let selected = state.selected_activity == d.id;
                    let row_bg = if selected { HD_ROW_SEL } else { Color::NONE };
                    let count_text = format!("{}/{}", d.done, d.max);
                    let count_color = if d.done >= d.max && d.max > 0 {
                        HD_MUTED
                    } else {
                        HD_MINT
                    };
                    spawn_table_row(
                        box_el,
                        row_bg,
                        &d.name,
                        &d.npc,
                        &count_text,
                        if selected { HD_SALMON } else { HD_LIME },
                        if selected { HD_SALMON } else { HD_LIME },
                        count_color,
                        150.0,
                        128.0,
                        98.0,
                        UiAction::SelectActivity(d.id.clone()),
                    );
                }
            }
        });

        // Rãnh chia dọc giữa trái và phải.
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(gutter_x),
                top: Val::Px(0.0),
                width: Val::Px(gutter_w),
                height: Val::Px(CONTENT_H),
                border: UiRect::horizontal(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(12, 11, 9, 175)),
            BorderColor::all(HD_BLACK),
        ));

        // --- Cột phải trên: Chi tiết hoạt động đang chọn ---
        let timed_sel = state.timed.iter().find(|t| t.id == state.selected_activity);
        let daily_sel = state.daily.iter().find(|d| d.id == state.selected_activity);
        let lookup_sel = state.lookup_entry_for_activity(&state.selected_activity);
        let title = timed_sel
            .map(|t| t.name.as_str())
            .or_else(|| daily_sel.map(|d| d.name.as_str()))
            .or_else(|| lookup_sel.map(|e| e.title.as_str()))
            .unwrap_or("Chi tiết hoạt động");

        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(right_x),
                top: Val::Px(0.0),
                width: Val::Px(right_w),
                height: Val::Px(22.0),
                padding: UiRect::horizontal(Val::Px(6.0)),
                align_items: AlignItems::Center,
                border: UiRect::bottom(Val::Px(1.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(HD_MAROON),
            BorderColor::all(HD_BLACK),
        ))
        .with_children(|hdr| {
            hdr.spawn(BitmapText::label(shorten_label(title, 26), 12.0, HD_SALMON));
        });

        r.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(right_x),
            top: Val::Px(22.0),
            width: Val::Px(right_w),
            height: Val::Px(200.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(Val::Px(6.0), Val::Px(5.0)),
            row_gap: Val::Px(3.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|det| {
            let wrap = right_w - 14.0;
            if let Some(t) = timed_sel {
                let (st_text, _) = timed_status_label(t, now_ms);
                det.spawn(rich_label(
                    &format!("<y>Lịch:</y> {}", t.schedule),
                    10.5,
                    HD_MINT,
                    wrap,
                ));
                let tag = if t.status == "active" { "g" } else { "c" };
                let now_val = if !t.live_note.is_empty() {
                    t.live_note.as_str()
                } else {
                    st_text.as_str()
                };
                det.spawn(rich_label(
                    &format!("<y>Bây giờ:</y> <{tag}>{now_val}</{tag}>"),
                    10.5,
                    HD_MINT,
                    wrap,
                ));
            } else if let Some(d) = daily_sel {
                det.spawn(rich_label(
                    &format!("<y>NPC:</y> {}", d.npc),
                    10.5,
                    HD_MINT,
                    wrap,
                ));
                let done_tag = if d.done >= d.max && d.max > 0 { "g" } else { "c" };
                det.spawn(rich_label(
                    &format!("<y>Hôm nay:</y> <{done_tag}>{}/{}</{done_tag}>", d.done, d.max),
                    10.5,
                    HD_MINT,
                    wrap,
                ));
                if !d.note.is_empty() {
                    det.spawn(rich_label(&format!("<g>{}</g>", d.note), 10.5, HD_MINT, wrap));
                }
            }

            if let Some(entry) = lookup_sel {
                for (k, v) in entry.details.iter().take(4) {
                    det.spawn(rich_label(
                        &format!("<y>{k}:</y> {v}"),
                        10.5,
                        HD_MINT,
                        wrap,
                    ));
                }
                det.spawn((
                    Node {
                        margin: UiRect::top(Val::Px(2.0)),
                        ..default()
                    },
                    ActivityAction(UiAction::OpenLookupEntry(entry.id.clone())),
                ))
                .with_children(|lnk| {
                    lnk.spawn(BitmapText::label(
                        "› Xem đầy đủ trong Tra cứu",
                        10.5,
                        HD_GOLD,
                    ));
                });
            }
        });

        // --- Cột phải dưới: Sắp diễn ra ---
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(right_x),
                top: Val::Px(222.0),
                width: Val::Px(right_w),
                height: Val::Px(22.0),
                padding: UiRect::horizontal(Val::Px(6.0)),
                align_items: AlignItems::Center,
                border: UiRect::vertical(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(HD_MAROON),
            BorderColor::all(HD_BLACK),
        ))
        .with_children(|hdr| {
            hdr.spawn(BitmapText::label("Sắp diễn ra", 12.0, HD_SALMON));
        });

        r.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(right_x),
            top: Val::Px(244.0),
            width: Val::Px(right_w),
            height: Val::Px(129.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            padding: UiRect::top(Val::Px(2.0)),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|up| {
            let mut sorted: Vec<&TimedActivity> = state.timed.iter().collect();
            sorted.sort_by_key(|t| {
                if t.status == "active" {
                    (0u8, t.end_ms)
                } else if t.next_ms > now_ms {
                    (1u8, t.next_ms)
                } else {
                    (2u8, i64::MAX)
                }
            });
            for t in sorted.into_iter().take(3) {
                let is_active = t.status == "active";
                let hm = if is_active {
                    format_hm(t.start_ms, state.tz_offset_min)
                } else {
                    format_hm(t.next_ms, state.tz_offset_min)
                };
                let sub = if is_active {
                    format!("đang diễn ra — còn {}", format_remaining(t.end_ms - now_ms))
                } else if t.next_ms > now_ms {
                    format!("còn {}", format_remaining(t.next_ms - now_ms))
                } else {
                    "chưa rõ".into()
                };
                up.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(39.0),
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                        border: UiRect::bottom(Val::Px(1.0)),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(7.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(10, 10, 8, 178)),
                    BorderColor::all(HD_BLACK),
                    ActivityAction(UiAction::SelectActivity(t.id.clone())),
                ))
                .with_children(|card| {
                    // Huy hiệu EXP viền đồng cổ (thay thế ảnh ngoài `hd_kn.png`).
                    card.spawn((
                        Node {
                            width: Val::Px(26.0),
                            height: Val::Px(26.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(1.0)),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(HD_EXP_BG),
                        BorderColor::all(HD_EXP_BORDER),
                    ))
                    .with_children(|badge| {
                        badge.spawn(label_align("EXP", 9.0, HD_EXP_BLUE, Align::Center));
                    });
                    card.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(1.0),
                        overflow: Overflow::clip(),
                        ..default()
                    })
                    .with_children(|txt| {
                        txt.spawn(BitmapText::label(
                            format!("{hm} {}", t.name),
                            11.5,
                            HD_CLOCK,
                        ));
                        txt.spawn(BitmapText::label(
                            sub,
                            10.0,
                            if is_active { HD_GREEN } else { HD_GOLD },
                        ));
                    });
                });
            }
        });
    });
}

fn spawn_table_header(
    parent: &mut ChildSpawnerCommands,
    c1: &str,
    c2: &str,
    c3: &str,
    w1: f32,
    w2: f32,
    w3: f32,
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(2.0), Val::Px(2.0)),
            flex_direction: FlexDirection::Row,
            ..default()
        })
        .with_children(|row| {
            row.spawn(Node {
                width: Val::Px(w1),
                ..default()
            })
            .with_children(|c| {
                c.spawn(BitmapText::label(c1, 11.5, HD_YELLOW));
            });
            row.spawn(Node {
                width: Val::Px(w2),
                ..default()
            })
            .with_children(|c| {
                c.spawn(BitmapText::label(c2, 11.5, HD_YELLOW));
            });
            row.spawn(Node {
                width: Val::Px(w3),
                ..default()
            })
            .with_children(|c| {
                c.spawn(BitmapText::label(c3, 11.5, HD_YELLOW));
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn spawn_table_row(
    parent: &mut ChildSpawnerCommands,
    bg: Color,
    c1: &str,
    c2: &str,
    c3: &str,
    col1: Color,
    col2: Color,
    col3: Color,
    w1: f32,
    w2: f32,
    w3: f32,
    action: UiAction,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(20.0),
                padding: UiRect::horizontal(Val::Px(2.0)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(bg),
            ActivityAction(action),
        ))
        .with_children(|row| {
            row.spawn(Node {
                width: Val::Px(w1),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|c| {
                c.spawn(BitmapText::label(c1, 11.0, col1));
            });
            row.spawn(Node {
                width: Val::Px(w2),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|c| {
                c.spawn(BitmapText::label(c2, 11.0, col2));
            });
            row.spawn(Node {
                width: Val::Px(w3),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|c| {
                c.spawn(BitmapText::label(c3, 11.0, col3));
            });
        });
}

// ---------------------------------------------------------------------------
// Tab 2: Tra cứu SHXT (bố cục hai cột nền đá ô-liu `.hd-t1` của HuyHuyy)
// ---------------------------------------------------------------------------

fn shorten_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(3)).collect();
        out.push_str("...");
        out
    }
}

fn build_lookup_tab(commands: &mut Commands, root: Entity, state: &ActivityUiState) {
    let idx_w = 210.0;
    let div_x = idx_w;
    let div_w = 4.0;
    let body_x = div_x + div_w;
    let body_w = CONTENT_W - body_x;
    let filtered = state.filtered_entries();
    let active_entry = filtered
        .iter()
        .copied()
        .find(|e| e.id == state.selected_lookup)
        .or_else(|| filtered.first().copied());

    commands.entity(root).with_children(|r| {
        // Nền đá ô-liu trái/phải và thanh chia dọc đen 4px.
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(idx_w),
                height: Val::Px(CONTENT_H),
                ..default()
            },
            BackgroundColor(HD_PANE_STONE),
        ));
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(div_x),
                top: Val::Px(0.0),
                width: Val::Px(div_w),
                height: Val::Px(CONTENT_H),
                ..default()
            },
            BackgroundColor(HD_DIVIDER),
        ));
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(body_x),
                top: Val::Px(0.0),
                width: Val::Px(body_w),
                height: Val::Px(CONTENT_H),
                ..default()
            },
            BackgroundColor(HD_PANE_STONE),
        ));

        // Thanh đầu: nhãn "Tra cứu" + ô tìm kiếm.
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(CONTENT_W),
                height: Val::Px(34.0),
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(HD_BLACK),
        ))
        .with_children(|top| {
            top.spawn((
                BitmapText::label("Tra cứu", 12.5, HD_SALMON),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(10.0),
                    top: Val::Px(9.0),
                    ..default()
                },
            ));
            top.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(86.0),
                    top: Val::Px(6.0),
                    width: Val::Px(306.0),
                    height: Val::Px(22.0),
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb_u8(14, 12, 8)),
                BorderColor::all(if state.search_focused {
                    HD_BORDER_BRONZE_HI
                } else {
                    HD_BORDER_BRONZE
                }),
                ActivityAction(UiAction::FocusSearch),
            ))
            .with_children(|s| {
                let txt = if state.search_query.is_empty() {
                    if state.search_focused {
                        "|".into()
                    } else {
                        "Tìm hoạt động, vật phẩm...".into()
                    }
                } else if state.search_focused {
                    format!("{}|", state.search_query)
                } else {
                    state.search_query.clone()
                };
                let col = if state.search_query.is_empty() && !state.search_focused {
                    HD_MUTED
                } else {
                    Color::WHITE
                };
                s.spawn(BitmapText::label(txt, 11.0, col));
                if !state.search_query.is_empty() {
                    s.spawn((
                        Node {
                            padding: UiRect::horizontal(Val::Px(3.0)),
                            ..default()
                        },
                        ActivityAction(UiAction::ClearSearch),
                    ))
                    .with_children(|x| {
                        x.spawn(BitmapText::label("x", 10.5, TEXT_RED));
                    });
                }
            });
        });

        // Cột danh sách mục bên trái.
        r.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(36.0),
            width: Val::Px(idx_w),
            height: Val::Px(335.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
            row_gap: Val::Px(2.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|list| {
            if state.categories.is_empty() {
                list.spawn(BitmapText::label(
                    "Đang tải dữ liệu Tra cứu...",
                    11.0,
                    HD_MUTED,
                ));
                return;
            }
            let mut lines: Vec<(Option<String>, String, bool)> = Vec::new();
            for cat in &state.categories {
                let items: Vec<&&LookupEntry> =
                    filtered.iter().filter(|e| e.cat_id == cat.id).collect();
                if items.is_empty() {
                    continue;
                }
                lines.push((None, cat.name.clone(), false));
                for e in items {
                    let sel = active_entry.is_some_and(|a| a.id == e.id);
                    lines.push((Some(e.id.clone()), format!("· {}", e.title), sel));
                }
            }
            if lines.is_empty() {
                list.spawn(BitmapText::label(
                    "Không tìm thấy mục phù hợp.",
                    10.5,
                    HD_MUTED,
                ));
                return;
            }
            let max_visible = 17usize;
            let skip = state
                .lookup_scroll
                .min(lines.len().saturating_sub(max_visible));
            for (entry_id, label, sel) in lines.into_iter().skip(skip).take(max_visible) {
                if let Some(id) = entry_id {
                    list.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(4.0), Val::Px(2.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(if sel { HD_ROW_SEL } else { Color::NONE }),
                        ActivityAction(UiAction::SelectLookup(id)),
                    ))
                    .with_children(|row| {
                        row.spawn(BitmapText::label(
                            shorten_label(&label, 28),
                            11.0,
                            if sel { HD_SALMON } else { HD_LIME },
                        ));
                    });
                } else {
                    list.spawn(Node {
                        margin: UiRect::top(Val::Px(3.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(BitmapText::label(label, 11.5, HD_YELLOW));
                    });
                }
            }
        });

        // Cột nội dung bên phải.
        r.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(body_x + 4.0),
            top: Val::Px(36.0),
            width: Val::Px(body_w - 8.0),
            height: Val::Px(335.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
            row_gap: Val::Px(4.0),
            overflow: Overflow::clip(),
            ..default()
        })
        .with_children(|body| {
            let wrap = body_w - 28.0;
            let Some(entry) = active_entry else {
                body.spawn(BitmapText::label(
                    "Chọn một mục ở danh sách bên trái.",
                    11.0,
                    HD_MUTED,
                ));
                return;
            };
            body.spawn(BitmapText::label(&entry.title, 13.5, HD_SALMON).wrapped(wrap));
            if !entry.summary.is_empty() {
                body.spawn(BitmapText::label(&entry.summary, 11.0, HD_MUTED).wrapped(wrap));
            }
            let skip = state
                .content_scroll
                .min(entry.blocks.len().saturating_sub(1));
            for (kind, text) in entry.blocks.iter().skip(skip) {
                match kind.as_str() {
                    "h" => {
                        body.spawn(Node {
                            margin: UiRect::top(Val::Px(4.0)),
                            ..default()
                        })
                        .with_children(|h| {
                            h.spawn(rich_label(text, 12.0, HD_GOLD, wrap));
                        });
                    }
                    "li" => {
                        body.spawn(rich_label(&format!("• {text}"), 11.0, HD_MINT, wrap));
                    }
                    _ => {
                        body.spawn(rich_label(text, 11.0, HD_MINT, wrap));
                    }
                }
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Tab 3: Ngũ hành (10 ô trang bị kích dòng ẩn chuẩn SHXT — mẫu `.hd-nh` HuyHuyy)
// ---------------------------------------------------------------------------

fn build_elements_tab(
    commands: &mut Commands,
    root: Entity,
    state: &ActivityUiState,
    stats: &PlayerStats,
    inv: &InventoryState,
    paperdoll_img: Option<Handle<Image>>,
    floral_bg: Option<Handle<Image>>,
) {
    let default_weapon = inv
        .equipped_in_slot(2)
        .map(|it| it.series)
        .unwrap_or(stats.series);
    let weapon_series = state.selected_weapon_series.unwrap_or(default_weapon) % 5;
    let slot_series = recommended_slot_series(weapon_series);
    let player_bonus = item_series_activated_by(stats.series);

    commands.entity(root).with_children(|r| {
        if let Some(bg) = floral_bg {
            r.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(CONTENT_W),
                    height: Val::Px(CONTENT_H),
                    ..default()
                },
                ImageNode::new(bg),
            ));
            r.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(CONTENT_W),
                    height: Val::Px(CONTENT_H),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(14, 12, 8, 120)),
            ));
        }

        // Hàng nút chọn hệ vũ khí căn giữa nửa trái.
        r.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(10.0),
            width: Val::Px(348.0),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: Val::Px(5.0),
            ..default()
        })
        .with_children(|bar| {
            bar.spawn(BitmapText::label("Hệ vũ khí:", 11.5, HD_MINT));
            for s in 0u8..5 {
                let selected = s == weapon_series;
                bar.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(9.0), Val::Px(3.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(if selected { BG_BTN_HOVER } else { HD_CARD_DARK }),
                    BorderColor::all(if selected {
                        element_color(s)
                    } else {
                        HD_CARD_BORDER
                    }),
                    ActivityAction(UiAction::SelectWeaponSeries(s)),
                ))
                .with_children(|btn| {
                    btn.spawn(BitmapText::label(series_name(s), 11.5, element_color(s)));
                });
            }
        });

        // Nửa trái: Khung trang bị SHXT 2006 + che sạch chữ góc PK / Xếp hạng / Danh vọng.
        r.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(68.0),
                top: Val::Px(44.0),
                width: Val::Px(PAPERDOLL_W),
                height: Val::Px(PAPERDOLL_H),
                border: UiRect::all(Val::Px(1.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(HD_CARD_DARK),
            BorderColor::all(HD_CARD_BORDER),
        ))
        .with_children(|pd| {
            if let Some(img) = paperdoll_img {
                pd.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(-PAPERDOLL_CROP_Y),
                        width: Val::Px(PAPERDOLL_W),
                        height: Val::Px(PAPERDOLL_IMG_H),
                        ..default()
                    },
                    ImageNode::new(img),
                ));
            }
            // Che kín 100% chữ góc baked trên `khan_doi_phuong_trang_bi-*.spr`.
            pd.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(4.0),
                    top: Val::Px(6.0),
                    width: Val::Px(57.0),
                    height: Val::Px(32.0),
                    ..default()
                },
                BackgroundColor(Color::srgb_u8(20, 18, 14)),
                ZIndex(2),
            ));
            pd.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(116.0),
                    top: Val::Px(6.0),
                    width: Val::Px(86.0),
                    height: Val::Px(48.0),
                    ..default()
                },
                BackgroundColor(Color::srgb_u8(20, 18, 14)),
                ZIndex(2),
            ));
            for slot in 0..10 {
                let rect = PAPERDOLL_SLOTS[slot];
                let need = slot_series[slot];
                let col = element_color(need);
                let worn_ok = inv
                    .equipped_in_slot(slot)
                    .map(|it| it.series % 5 == need);
                let label = match worn_ok {
                    Some(true) => format!("{} OK", series_name(need)),
                    Some(false) => format!("{}!", series_name(need)),
                    None => series_name(need).to_string(),
                };
                pd.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(rect.x),
                        top: Val::Px(rect.y),
                        width: Val::Px(rect.w),
                        height: Val::Px(rect.h),
                        border: UiRect::all(Val::Px(1.5)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.04, 0.04, 0.74)),
                    BorderColor::all(col),
                ))
                .with_children(|b| {
                    b.spawn(label_align(label, 9.5, col, Align::Center));
                });
            }
        });

        // Chú thích trạng thái dưới khung trang bị.
        r.spawn((
            label_align(
                "OK = đang mặc đúng hệ   ! = khác hệ gợi ý",
                10.0,
                HD_MUTED,
                Align::Center,
            ),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(342.0),
                width: Val::Px(348.0),
                ..default()
            },
        ));

        // Nửa phải: Danh sách nhóm ô theo hệ ngũ hành.
        r.spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(364.0),
            top: Val::Px(10.0),
            width: Val::Px(236.0),
            height: Val::Px(350.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(7.0),
            ..default()
        })
        .with_children(|list| {
            list.spawn((
                Node {
                    width: Val::Percent(100.0),
                    padding: UiRect::bottom(Val::Px(4.0)),
                    border: UiRect::bottom(Val::Px(1.0)),
                    ..default()
                },
                BorderColor::all(HD_BORDER_BRONZE),
            ))
            .with_children(|hdr| {
                hdr.spawn(BitmapText::label("Mặc đồ theo hệ", 13.0, HD_GOLD));
            });
            for s in 0u8..5 {
                let slots_for_s: Vec<&str> = (0..10)
                    .filter(|&i| slot_series[i] == s)
                    .map(|i| EQUIP_SLOT_LABELS[i])
                    .collect();
                if slots_for_s.is_empty() {
                    continue;
                }
                let col = element_color(s);
                list.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                        border: UiRect {
                            left: Val::Px(3.0),
                            right: Val::Px(1.0),
                            top: Val::Px(1.0),
                            bottom: Val::Px(1.0),
                        },
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(2.0),
                        ..default()
                    },
                    BackgroundColor(HD_CARD_DARK),
                    BorderColor {
                        left: col,
                        right: HD_CARD_BORDER,
                        top: HD_CARD_BORDER,
                        bottom: HD_CARD_BORDER,
                    },
                ))
                .with_children(|card| {
                    card.spawn(BitmapText::label(
                        series_name(s).to_uppercase(),
                        12.5,
                        col,
                    ));
                    card.spawn(BitmapText::label(
                        slots_for_s.join(" · "),
                        11.5,
                        HD_SLOT_TEXT,
                    ));
                });
            }
            list.spawn(Node {
                margin: UiRect::top(Val::Px(4.0)),
                ..default()
            })
            .with_children(|note| {
                note.spawn(
                    BitmapText::label(
                        format!(
                            "Nhân vật hệ {}: món hệ {} kích thêm 1 dòng ẩn",
                            series_name(stats.series),
                            series_name(player_bonus)
                        ),
                        11.5,
                        HD_GOLD,
                    )
                    .wrapped(232.0),
                );
            });
        });
    });
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommended_slot_series_satisfies_every_activator_for_all_elements() {
        for weapon in 0u8..5 {
            let s = recommended_slot_series(weapon);
            assert_eq!(s[2], weapon);
            for slot in 0..10 {
                let need = accrued_by(s[slot]);
                for act in activators(slot) {
                    assert_eq!(
                        s[act], need,
                        "weapon={weapon}, slot={slot} ({}) cần activator {act} ({}) hệ {need}, nhận {}",
                        EQUIP_SLOT_LABELS[slot], EQUIP_SLOT_LABELS[act], s[act]
                    );
                }
            }
        }
    }

    #[test]
    fn character_bonus_matches_item_hover_rule() {
        for player_series in 0u8..5 {
            let bonus_item = item_series_activated_by(player_series);
            assert_eq!(accrued_by(bonus_item), player_series);
        }
    }

    #[test]
    fn fold_vi_removes_diacritics_and_handles_d_stroke() {
        assert_eq!(fold_vi("Phong Lăng Độ"), "phong lang do");
        assert_eq!(fold_vi("Nhiệm vụ Sát thủ"), "nhiem vu sat thu");
        assert_eq!(fold_vi("Dã Tẩu"), "da tau");
        assert_eq!(fold_vi("Đồ Hoàng Kim"), "do hoang kim");
    }

    #[test]
    fn parse_rich_spans_handles_color_tags() {
        let (text, spans) = parse_rich_spans("Mở <y>Tống Kim</y> và <g>PLD</g>", HD_MINT);
        assert_eq!(text, "Mở Tống Kim và PLD");
        assert_eq!(spans.len(), 4);
        assert_eq!(spans[0], (3, HD_YELLOW));
        assert_eq!(spans[1], (11, HD_MINT));
        assert_eq!(spans[2], (15, HD_GREEN));
        assert_eq!(spans[3], (18, HD_MINT));
    }

    #[test]
    fn parse_schedule_and_lookup_protocol_roundtrip() {
        let mut st = ActivityUiState::default();
        assert!(st.handle_line("act_now 1798537800000|420"));
        assert!(st.handle_line(
            "act_timed tong_kim|Tống Kim|10:50, 12:50, 16:50, 22:00|active|100|200|300|Đang chiến đấu"
        ));
        assert!(st.handle_line("act_daily vuot_ai|Vượt Ải|Nhiếp Thí Trần|1|2|1 phòng đang báo danh"));
        assert!(st.handle_line("act_sched_end"));
        assert_eq!(st.timed.len(), 1);
        assert!(st.has_active_event());
        assert_eq!(st.daily[0].done, 1);
        assert_eq!(st.daily[0].max, 2);

        assert!(st.handle_line("act_cat hd|Hoạt động"));
        assert!(st.handle_line("act_entry hd_tong_kim|hd|tong_kim|Tống Kim|Chiến trường SHXT|tong kim"));
        assert!(st.handle_line("act_detail hd_tong_kim|Thời gian|10:50, 12:50"));
        assert!(st.handle_line("act_block hd_tong_kim|p|<y>Tống Kim</y> mở 4 trận"));
        assert!(st.handle_line("act_lookup_end"));
        assert_eq!(st.categories.len(), 1);
        assert_eq!(st.lookup_entry_for_activity("tong_kim").unwrap().title, "Tống Kim");

        st.search_query = "tong kim".into();
        assert_eq!(st.filtered_entries().len(), 1);
        st.search_query = "khong co".into();
        assert_eq!(st.filtered_entries().len(), 0);
    }
}
