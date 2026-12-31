//! The original chat frame (`KUiMsgCentrePad`): message list, system messages, inline SHXT
//! emotes, emote picker (`KUiFaceSelector`), quick phrases (`Alt+0`..`Alt+9`), and the input row
//! of the player bar.

use std::collections::VecDeque;

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::bitmap_font::{text_columns, BitmapText, UiFont};
use crate::chat_emotes::{
    load_quick_phrases, ChatEmoteCatalog, ChatLine, ChatSegment, FacePickerConfig,
    QUICK_PHRASE_COUNT, SHXT_EMOTE_COUNT,
};
use crate::dialog_ui::DialogState;
use crate::files::Files;
use crate::rich_text::{self, RichLine, Slider, SliderPart};
use crate::ui::{load_spr_frames, Ini, Rect4, H};
use crate::ui_manager::{UiLayer, UiLayoutMetrics, UiPointerState, UiSurface, UiSurfaceKind};
use crate::{Form, Net};

const FONT: u32 = UiFont::XS;
const LINE_H: f32 = 13.0;
const CHAR_W: f32 = 6.0;
/// Visual size of an inline emote icon (`16 px` + `1 px` margin each side = `18 px` = `3 * CHAR_W`).
const EMOTE_INLINE_PX: f32 = 16.0;
/// Bottom tooltip strip height inside the emote picker window.
const FACE_TIP_H: f32 = 16.0;
/// Animation cadence for multi-frame `.spr` emotes (frames per second).
const EMOTE_ANIM_FPS: f32 = 5.0;
/// Rows that exist; the frame shows as many as its height allows.
const ROWS_MAX: usize = 24;
const HEIGHT_MIN: f32 = 98.0;
const HEIGHT_MAX: f32 = ROWS_MAX as f32 * LINE_H;
/// `MaxMsgCount`
const LINES_MAX: usize = 120;
/// `MaxLen` of `InputEdit`
const DRAFT_MAX: usize = 80;
const MENU_ROW: Vec2 = Vec2::new(134.0, 22.0);
const CHECK_BTN_SIZE: f32 = 16.0;
const TAB_H: f32 = 14.0;
/// Authentic SHXT 2006 `[ChatTab]` bar from `tieu_tuc_tap_hop_dien_ban_ta.ini`.
const CHAT_TABS: [(&str, f32); 5] = [
    ("Tất cả", 46.0),
    ("Mật", 32.0),
    ("Phòng tán gẫu", 88.0),
    ("Bang phái", 64.0),
    ("Khác", 38.0),
];
const TAB_COLOR_ACTIVE: Color = Color::srgb_u8(230, 220, 53);   // SpecialColor
const TAB_COLOR_INACTIVE: Color = Color::srgb_u8(50, 220, 173); // Color
const TAB_COLOR_OVER: Color = Color::srgb_u8(255, 255, 255);    // OverColor
const TAB_BG: Color = Color::srgba(0.0, 0.0, 0.0, 0.45);

fn tab_matches_channel(tab: usize, channel: usize) -> bool {
    match tab {
        0 => true,                               // Tất cả
        1 => channel == 4,                       // Mật
        2 => false,                              // Phòng tán gẫu
        3 => channel == 5,                       // Bang phái
        4 => matches!(channel, 0 | 1 | 2 | 3),   // Khác (Thế giới, Gần, Tổ đội, Phái)
        _ => true,
    }
}
const SHADE: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const DIM: Color = Color::srgb(0.5, 0.5, 0.5);

const QUICK_PHRASE_KEYS: [(KeyCode, KeyCode); QUICK_PHRASE_COUNT] = [
    (KeyCode::Digit0, KeyCode::Numpad0),
    (KeyCode::Digit1, KeyCode::Numpad1),
    (KeyCode::Digit2, KeyCode::Numpad2),
    (KeyCode::Digit3, KeyCode::Numpad3),
    (KeyCode::Digit4, KeyCode::Numpad4),
    (KeyCode::Digit5, KeyCode::Numpad5),
    (KeyCode::Digit6, KeyCode::Numpad6),
    (KeyCode::Digit7, KeyCode::Numpad7),
    (KeyCode::Digit8, KeyCode::Numpad8),
    (KeyCode::Digit9, KeyCode::Numpad9),
];

pub struct Channel {
    /// Name in the `say` command.
    pub key: &'static str,
    label: &'static str,
    /// The label on the button, at most five characters.
    short: &'static str,
    /// Section of `tieu_tuc_tap_hop_dien_ban_ta.ini` with the colours (`CH_*` in VN data).
    ini: &'static str,
    /// Alternate section name in original SHXT 2006 client `.pak` INI (`世界`, `附近玩家`, ...).
    ini_alt: &'static str,
    icon: &'static str,
    /// The server refuses the other ones.
    open: bool,
}

pub const CHANNELS: [Channel; 6] = [
    Channel { key: "world", label: "Thế giới", short: "Công", ini: "CH_WORLD", ini_alt: "世界", icon: "the_gioi", open: true },
    Channel { key: "near", label: "Gần", short: "Gần", ini: "CH_NEARBY", ini_alt: "附近玩家", icon: "phu_can", open: true },
    Channel { key: "team", label: "Tổ đội", short: "Đội", ini: "CH_TEAM", ini_alt: "队伍", icon: "doi_ngu", open: true },
    Channel { key: "faction", label: "Phái", short: "Phái", ini: "CH_FACTION", ini_alt: "同门", icon: "mon_phai", open: true },
    Channel { key: "whisper", label: "Mật", short: "Mật", ini: "CH_WHISPER", ini_alt: "CH_WHISPER", icon: "mat_nhan", open: true },
    Channel { key: "tong", label: "Bang", short: "Bang", ini: "CH_TONG", ini_alt: "同帮", icon: "thanh_thi", open: true },
];

fn channel_colors_from_ini(pad: &Ini, c: &Channel) -> (Color, Color) {
    let sec = pad.find(c.ini).or_else(|| pad.find(c.ini_alt));
    let fg = sec.and_then(|s| s.color("TextColor")).unwrap_or(Color::WHITE);
    let bg = sec.and_then(|s| s.color("TextBorderColor")).unwrap_or(Color::WHITE);
    (fg, bg)
}

/// Color tone for private (`whisper`) lines in `[MSNRoom]` (`KUiMsgCentrePad::MSNMessageArrival`,
/// `0x4363b0..0x436488` in `game_y_unpacked.exe`):
/// - `SelfSent`: outgoing whisper (`TextColorSelf` yellow `(255,226,168)`, border `(204,88,0)`).
/// - `FriendRecv`: incoming whisper from a friend (`TextColorFriend` pink `(255,202,255)`, border `(167,0,146)`).
/// - `StrangerRecv`: incoming whisper from a non-friend (`TextColorUnknown` magenta-pink `(252,151,255)`, border `(80,17,117)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhisperTone {
    #[default]
    None,
    SelfSent,
    FriendRecv,
    StrangerRecv,
}

/// One wrapped row of player chat with optional clickable sender name for quick `/<name> ` whisper.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ChatRow {
    sender: Option<String>,
    prefix_cols: usize,
    whisper_tone: WhisperTone,
    /// Authentic SHXT system notice row in bottom chat (red `!` icon + red text).
    is_sys: bool,
    line: ChatLine,
}

/// Lines of one list, the newest last.
struct Log<T> {
    lines: VecDeque<(usize, T)>,
    /// Lines below the shown ones.
    back: usize,
}

impl<T> Default for Log<T> {
    fn default() -> Self {
        Self { lines: VecDeque::new(), back: 0 }
    }
}

impl<T> Log<T> {
    /// A reader who scrolled up keeps the lines they look at.
    fn push_lines(&mut self, channel: usize, lines: impl IntoIterator<Item = T>) {
        self.push_lines_filtered(channel, lines, true);
    }

    /// Like [`Self::push_lines`], only shifting `back` when the pushed channel is visible in the current tab.
    fn push_lines_filtered(&mut self, channel: usize, lines: impl IntoIterator<Item = T>, visible: bool) {
        for line in lines {
            self.lines.push_back((channel, line));
            if visible && self.back > 0 {
                self.back += 1;
            }
        }
        while self.lines.len() > LINES_MAX {
            self.lines.pop_front();
        }
        self.back = self.back.min(self.lines.len().saturating_sub(1));
    }

    fn max_top(&self, rows: usize) -> usize {
        self.lines.len().saturating_sub(rows)
    }

    fn top(&self, rows: usize) -> usize {
        self.max_top(rows).saturating_sub(self.back)
    }

    #[cfg(test)]
    fn set_top(&mut self, top: usize, rows: usize) {
        self.back = self.max_top(rows).saturating_sub(top);
    }

    fn scroll(&mut self, up: i32, rows: usize) {
        self.back = self.back.saturating_add_signed(up as isize).min(self.max_top(rows));
    }

    /// `TextBottom=1`: a short list is at the bottom.
    fn row(&self, row: usize, rows: usize) -> Option<&(usize, T)> {
        let empty = rows.saturating_sub(self.lines.len());
        self.lines.get(self.top(rows) + row.checked_sub(empty)?)
    }

    fn filtered_len(&self, pred: impl Fn(usize) -> bool) -> usize {
        self.lines.iter().filter(|(ch, _)| pred(*ch)).count()
    }

    fn max_top_filtered(&self, rows: usize, pred: impl Fn(usize) -> bool) -> usize {
        self.filtered_len(pred).saturating_sub(rows)
    }

    fn top_filtered(&self, rows: usize, pred: impl Fn(usize) -> bool) -> usize {
        let max_t = self.max_top_filtered(rows, pred);
        max_t.saturating_sub(self.back.min(max_t))
    }

    fn set_top_filtered(&mut self, top: usize, rows: usize, pred: impl Fn(usize) -> bool) {
        let max_t = self.max_top_filtered(rows, pred);
        self.back = max_t.saturating_sub(top.min(max_t));
    }

    fn scroll_filtered(&mut self, up: i32, rows: usize, pred: impl Fn(usize) -> bool) {
        let max_t = self.max_top_filtered(rows, pred);
        let cur = self.back.min(max_t);
        self.back = cur.saturating_add_signed(up as isize).min(max_t);
    }

    fn row_filtered(&self, row: usize, rows: usize, pred: impl Fn(usize) -> bool) -> Option<&(usize, T)> {
        let total = self.filtered_len(&pred);
        let empty = rows.saturating_sub(total);
        let idx = self.top_filtered(rows, &pred) + row.checked_sub(empty)?;
        self.lines.iter().filter(|(ch, _)| pred(*ch)).nth(idx)
    }
}

impl Log<RichLine> {
    fn push(&mut self, channel: usize, chars: &[(char, Color)], columns: usize) {
        self.push_lines(channel, rich_text::wrap(chars, columns));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    /// Distance from the cursor to the top left of the frame.
    Move(Vec2),
    /// Distance from the cursor to the top of the frame.
    Size(f32),
    Scroll,
}

#[derive(Resource)]
pub struct ChatState {
    pub typing: bool,
    pub draft: String,
    pub tong_toggle: bool,
    pub trade_open_toggle: bool,
    draft_items: Vec<(u32, String)>,
    /// Last message sent, restored if the server rejects it for cooldown.
    last_sent_draft: String,
    last_sent_items: Vec<(u32, String)>,
    /// Active recipient when the `whisper` channel is selected without a leading `/<name>`.
    whisper_target: String,
    channel: usize,
    /// Active `[ChatTab]` index (`0`=Tất cả, `1`=Mật, `2`=Phòng tán gẫu, `3`=Bang phái, `4`=Khác).
    active_tab: usize,
    /// Whether each channel in `CHANNELS` is enabled for receiving (`CheckOnImage`/`CheckOffImage`).
    enabled_channels: [bool; CHANNELS.len()],
    menu: bool,
    face_picker: bool,
    face_expanded: bool,
    emotes: ChatEmoteCatalog,
    emotes_synced: bool,
    chat: Log<ChatRow>,
    system: Log<RichLine>,
    system_open: bool,
    shade: bool,
    height: f32,
    /// How far the frame was moved from its place in the ini.
    moved: Vec2,
    drag: Option<Drag>,
    /// Cooldown timestamp (seconds) for `[CH_SYSTEM]` `sound_i021.wav`.
    last_sys_sound_at: f64,
}

impl Default for ChatState {
    fn default() -> Self {
        Self::welcome("Võ Lâm Truyền Kỳ")
    }
}

/// Classifies whether a system notice belongs to the lower `CH_SYSTEM` channel (`ChatRoom`,
/// tab `Tất cả`, red `!` icon) rather than the upper `SysRoom` box, matching SHXT 2006:
/// - `SysRoom` (returns `false`): personal warnings/quests/skills/Địa Đồ chí, and server-wide
///   events/maintenance/lottery/announcements.
/// - `CH_SYSTEM` (returns `true`): EXP gain/loss, silver gain, item pickup, level-up, stat/skill
///   points, trade, team, bag/inventory, PK, tong, quickbar, horse, chat-ban, death.
pub fn is_ch_system_notice(msg: &str) -> bool {
    let lower_vi = msg.trim().to_lowercase();
    let s = lower_vi.as_str();
    if s.is_empty() {
        return false;
    }

    // Explicit SysRoom categories: server events/announcements, quests, Địa Đồ chí, usage warnings.
    if [
        "chào mừng đến với",
        "công bố:",
        "địa đồ chí",
        "thần bí đồ chí",
        "thần bí lộ chí",
        "mật chí",
        "mảnh bản đồ sơn hà xã tắc",
        "sự kiện",
        "bảo trì",
        "xổ số",
        "hoa đăng",
        "tống kim",
        "thất thành đại chiến",
        "nhiệm vụ",
        "dã tẩu",
        "bạn cần có ",
        "không thể dùng ",
        "không thể sử dụng ",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        return false;
    }

    // Horse notices always go to CH_SYSTEM even if phrased as a skill-cast warning.
    if ["lên ngựa", "xuống ngựa", "chiến mã", "thú cưỡi", "trên ngựa", "cưỡi ngựa", " ngựa"]
        .iter()
        .any(|k| s.contains(k))
    {
        return true;
    }

    // 14 authentic CH_SYSTEM categories.
    [
        // EXP gain/loss
        "điểm kinh nghiệm",
        "tổn thất",
        // Silver/money
        "lượng bạc",
        "ngân lượng",
        "vạn lượng",
        "đồng tiền",
        // Item pickup
        "bạn nhận được",
        "nhặt được",
        // Level-up & points
        "đẳng cấp đạt",
        "lên cấp",
        "điểm tiềm năng",
        "điểm kỹ năng",
        // Trade
        "giao dịch",
        "mở khóa trước khi",
        // Team
        "đội ngũ",
        "tổ đội",
        "lời mời vào nhóm",
        "xin vào nhóm",
        "đội trưởng",
        "trục xuất khỏi đội",
        // Bag / inventory / storage
        "hành trang",
        "túi đồ",
        "rương",
        "số lượng tách",
        "xếp chồng",
        "không đủ chỗ",
        "sửa chữa",
        "độ bền",
        // PK
        "điểm pk",
        "chế độ pk",
        "đồ sát",
        "sát khí",
        "trị pk",
        "cừu sát",
        "luyện công",
        // Tong / guild
        "bang hội",
        "bang chủ",
        "bang chúng",
        "trưởng lão",
        "đường chủ",
        // Quickbar
        "phím tắt",
        "đã gán phím",
        "ô phím",
        // Chat ban / mute
        "cấm chat",
        "tắt nhận kênh",
        "cấm nói",
        "khóa chat",
        // Death
        "trọng thương",
        "tử vong",
        "đã chết",
        "bị hạ gục",
        "hồi sinh",
        "đánh bại",
    ]
    .iter()
    .any(|k| s.contains(k))
        || s.contains(" exp")
}

impl ChatState {
    /// An empty chat with a greeting in the name of the game.
    pub fn welcome(game: &str) -> Self {
        let mut state = Self {
            typing: false,
            draft: String::new(),
            tong_toggle: false,
            trade_open_toggle: false,
            draft_items: Vec::new(),
            last_sent_draft: String::new(),
            last_sent_items: Vec::new(),
            whisper_target: String::new(),
            channel: 0,
            active_tab: 0,
            enabled_channels: [true; CHANNELS.len()],
            menu: false,
            face_picker: false,
            face_expanded: false,
            emotes: ChatEmoteCatalog::default(),
            emotes_synced: false,
            chat: Log::default(),
            system: Log::default(),
            system_open: true,
            shade: false,
            height: 140.0,
            moved: Vec2::ZERO,
            drag: None,
            last_sys_sound_at: -10.0,
        };
        state.push_sys(&format!("Chào mừng đến với {game}!"));
        state
    }
}

/// Authentic SHXT `[CH_SYSTEM]` red (`255,0,0`) and red `!` channel sprite.
const SYSTEM_COLOR: Color = Color::srgb_u8(255, 0, 0);
const SPR_SYS_ICON: &str = r"\Spr\Ui3\chu_gioi_dien\lieu_thien_tan_dao_do_thi-gm_tan_dao.spr";
const SYS_ICON_PX: f32 = 14.0;
const LIST_COLUMNS: usize = (280.0 / CHAR_W) as usize;
const SYS_LIST_COLUMNS: usize = ((280.0 - SYS_ICON_PX - 2.0) / CHAR_W) as usize;

impl ChatState {
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Releases keyboard focus from the chat input and closes channel/emote popups while
    /// keeping `draft` intact so the player can resume typing later.
    pub fn unfocus_keep_draft(&mut self) {
        self.typing = false;
        self.menu = false;
        self.face_picker = false;
    }

    pub fn moved(&self) -> Vec2 {
        self.moved
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn apply_saved(&mut self, moved: Option<Vec2>, height: Option<f32>) {
        if let Some(m) = moved {
            self.moved = m;
        }
        if let Some(h) = height {
            self.height = h.clamp(HEIGHT_MIN, HEIGHT_MAX);
        }
    }

    /// Closes open chat popups (emote picker, channel menu). Returns `true` if any was open.
    pub fn link_popup_open(&self) -> bool {
        self.menu || self.face_picker
    }

    pub fn close_popups(&mut self) -> bool {
        let was_open = self.face_picker || self.menu;
        self.face_picker = false;
        self.menu = false;
        was_open
    }

    fn insert_item(&mut self, item: &crate::inv_ui::ClientItem) {
        if self.draft.is_empty() { self.draft_items.clear(); }
        let idx = self.draft_items.iter().position(|(uid, _)| *uid == item.uid)
            .unwrap_or(self.draft_items.len());
        if idx >= 16 || self.draft.chars().count() >= DRAFT_MAX
            || self.draft.chars().filter(|c| (0xe000..=0xe00f).contains(&(*c as u32))).count() >= 16
        { return; }
        if idx == self.draft_items.len() { self.draft_items.push((item.uid, item.name.clone())); }
        self.draft.push(char::from_u32(0xe000 + idx as u32).unwrap());
        self.typing = true;
    }

    fn wire_draft(&self, draft: &str) -> (String, bool) {
        let mut chunks = Vec::new();
        let mut text = String::new();
        let mut linked = false;
        for c in draft.chars() {
            if let Some((uid, _)) = (c as u32).checked_sub(0xe000)
                .and_then(|i| self.draft_items.get(i as usize)) {
                chunks.push(jx_data::chat_link::hex_encode(&text));
                chunks.push(uid.to_string());
                text.clear();
                linked = true;
            } else { text.push(c); }
        }
        let out = if linked {
            chunks.push(jx_data::chat_link::hex_encode(&text));
            chunks.join(".")
        } else { text };
        (out, linked)
    }

    /// Inserts an emote shortcut into the draft and focuses the input box.
    fn insert_emote(&mut self, code: &str) -> bool {
        if code.is_empty() {
            return false;
        }
        if self.draft.chars().count() + code.chars().count() > DRAFT_MAX {
            return false;
        }
        self.draft.push_str(code);
        self.typing = true;
        true
    }

    /// Authentic SHXT 2006 `KUiPlayerBar::InputNameMsg` (`0x417960` in `game_y_unpacked.exe`):
    /// prefills `/<target> ` into the chat input box (replacing any existing `/<old> ` prefix while
    /// preserving the trailing draft text) and focuses the input.
    pub fn prefill_whisper(&mut self, target_name: &str) {
        let target = target_name.trim().trim_start_matches("->").trim();
        if target.is_empty() {
            return;
        }
        let target_tok = target.replace(' ', "_");
        let existing_body = if let Some(rest) = self.draft.strip_prefix('/') {
            rest.split_once(' ').map(|(_, tail)| tail).unwrap_or("")
        } else {
            self.draft.as_str()
        };
        let next = if existing_body.is_empty() {
            format!("/{target_tok} ")
        } else {
            format!("/{target_tok} {existing_body}")
        };
        self.draft = next.chars().take(DRAFT_MAX).collect();
        self.whisper_target = target_tok;
        self.typing = true;
    }

    pub fn clear_last_draft(&mut self) {
        self.last_sent_draft.clear();
        self.last_sent_items.clear();
    }

    /// Checks whether the currently selected channel is enabled for receiving; if not, warns the player.
    fn ensure_channel_enabled(&mut self) -> bool {
        if !self.enabled_channels[self.channel] {
            self.push_sys(format!("Bạn đang tắt nhận kênh {}!", CHANNELS[self.channel].label));
            return false;
        }
        true
    }

    /// Restores the last submitted chat message when rejected by a server cooldown.
    pub fn restore_last_draft(&mut self) {
        let bare_whisper = !self.whisper_target.is_empty()
            && self.draft == format!("/{} ", self.whisper_target);
        if (self.draft.is_empty() || bare_whisper) && !self.last_sent_draft.is_empty() {
            self.draft = std::mem::take(&mut self.last_sent_draft);
            self.draft_items = std::mem::take(&mut self.last_sent_items);
            self.typing = true;
        }
    }

    /// What a player said. Colour tags in their text do nothing; SHXT emote shortcuts become icons.
    pub fn push(&mut self, key: &str, sender: &str, body: &str) {
        self.push_with_friend(key, sender, body, false);
    }

    /// Like [`Self::push`], additionally tagging incoming whispers with whether `sender` is a friend
    /// so `[MSNRoom]` applies authentic SHXT 2006 colors (`SelfSent` yellow, `FriendRecv` / `StrangerRecv` pink).
    pub fn push_with_friend(&mut self, key: &str, sender: &str, body: &str, is_friend: bool) {
        let key = if key == "all" { "world" } else { key };
        let channel = CHANNELS.iter().position(|c| c.key == key).unwrap_or(0);
        if !self.enabled_channels[channel] {
            return;
        }
        let tag = format!("[{}] ", CHANNELS[channel].label);
        let (prefix, click_sender, whisper_tone) = if channel == 4 {
            if let Some(peer) = sender.strip_prefix("->") {
                let peer_disp = peer.replace('_', " ");
                (
                    format!("{tag}Gửi tới {peer_disp}: "),
                    (!peer.is_empty()).then(|| peer.to_string()),
                    WhisperTone::SelfSent,
                )
            } else {
                let disp = sender.replace('_', " ");
                let tone = if is_friend {
                    WhisperTone::FriendRecv
                } else {
                    WhisperTone::StrangerRecv
                };
                (format!("{tag}{disp}: "), (!sender.is_empty()).then(|| sender.to_string()), tone)
            }
        } else {
            let disp = sender.replace('_', " ");
            (format!("{tag}{disp}: "), (!sender.is_empty()).then(|| sender.to_string()), WhisperTone::None)
        };
        let prefix_cols = text_columns(&prefix);
        let lines = self.emotes.wrap_player_message(&prefix, body, LIST_COLUMNS);
        let rows: Vec<ChatRow> = lines
            .into_iter()
            .enumerate()
            .map(|(idx, line)| ChatRow {
                sender: (idx == 0).then(|| click_sender.clone()).flatten(),
                prefix_cols: if idx == 0 { prefix_cols } else { 0 },
                whisper_tone,
                is_sys: false,
                line,
            })
            .collect();
        let visible = tab_matches_channel(self.active_tab, channel);
        self.chat.push_lines_filtered(channel, rows, visible);
    }

    pub fn push_linked(&mut self, key: &str, sender: &str, payload: &str) {
        self.push_linked_with_friend(key, sender, payload, false);
    }

    pub fn push_linked_with_friend(&mut self, key: &str, sender: &str, payload: &str, is_friend: bool) {
        let key = if key == "all" { "world" } else { key };
        let Some(channel) = CHANNELS.iter().position(|c| c.key == key) else { return };
        if !self.enabled_channels[channel] { return; }
        let tag = format!("[{}] ", CHANNELS[channel].label);
        let (prefix, click_sender, whisper_tone) = if channel == 4 {
            if let Some(peer) = sender.strip_prefix("->") {
                let peer_disp = peer.replace('_', " ");
                (
                    format!("{tag}Gửi tới {peer_disp}: "),
                    (!peer.is_empty()).then(|| peer.to_string()),
                    WhisperTone::SelfSent,
                )
            } else {
                let disp = sender.replace('_', " ");
                let tone = if is_friend {
                    WhisperTone::FriendRecv
                } else {
                    WhisperTone::StrangerRecv
                };
                (format!("{tag}{disp}: "), (!sender.is_empty()).then(|| sender.to_string()), tone)
            }
        } else {
            let disp = sender.replace('_', " ");
            (format!("{tag}{disp}: "), (!sender.is_empty()).then(|| sender.to_string()), WhisperTone::None)
        };
        let prefix_cols = text_columns(&prefix);
        if let Some(lines) = self.emotes.wrap_linked_message(&prefix, payload, LIST_COLUMNS) {
            let rows: Vec<ChatRow> = lines
                .into_iter()
                .enumerate()
                .map(|(idx, line)| ChatRow {
                    sender: (idx == 0).then(|| click_sender.clone()).flatten(),
                    prefix_cols: if idx == 0 { prefix_cols } else { 0 },
                    whisper_tone,
                    is_sys: false,
                    line,
                })
                .collect();
            let visible = tab_matches_channel(self.active_tab, channel);
            self.chat.push_lines_filtered(channel, rows, visible);
        }
    }

    /// Routes a system message to its authentic SHXT box:
    /// - 14 `CH_SYSTEM` categories (`is_ch_system_notice`) -> lower box (`self.system`, below tabs, red `!` icon).
    /// - Warnings / quests / skills / Địa Đồ chí & server events/maintenance/lottery -> upper box (`self.chat`, above tabs, NO red `!` icon).
    pub fn push_sys(&mut self, msg: impl AsRef<str>) {
        let raw = msg.as_ref().trim();
        if raw.is_empty() {
            return;
        }
        if is_ch_system_notice(raw) {
            self.push_chat_sys(raw);
            return;
        }
        self.push_sys_room_only(raw);
    }

    /// Forces a server/event/warning/quest message into the upper box (`self.chat`, above tabs,
    /// red `!` icon + `Công bố: ` prefix on the first line, red text).
    pub fn push_sys_room_only(&mut self, msg: impl AsRef<str>) {
        let raw = msg.as_ref().trim();
        let prefixed = if raw.to_lowercase().starts_with("công bố:") {
            raw.to_string()
        } else {
            format!("Công bố: {raw}")
        };
        let chars = rich_text::parse(&prefixed, SYSTEM_COLOR);
        if chars.iter().all(|c| c.0.is_whitespace()) {
            return;
        }
        let wrapped = rich_text::wrap(&chars, SYS_LIST_COLUMNS.max(12));
        let rows: Vec<ChatRow> = wrapped
            .into_iter()
            .enumerate()
            .map(|(idx, line)| ChatRow {
                sender: None,
                // `prefix_cols == 1` marks the first wrapped line of a system announcement (draws `!` icon).
                prefix_cols: usize::from(idx == 0),
                whisper_tone: WhisperTone::None,
                is_sys: true,
                line: ChatLine {
                    segments: vec![ChatSegment::Text(line.label(FONT, None).text)],
                },
            })
            .collect();
        let visible = tab_matches_channel(self.active_tab, 0);
        self.chat.push_lines_filtered(0, rows, visible);
    }

    /// Pushes a `CH_SYSTEM` notification (EXP, silver, pickup, level-up, points, trade, team, bag,
    /// PK, tong, quickbar, horse, chat-ban, death) into the lower box (`self.system`, below tabs,
    /// with red `!` icon and red text).
    pub fn push_chat_sys(&mut self, msg: impl AsRef<str>) {
        let chars = rich_text::parse(msg.as_ref().trim(), SYSTEM_COLOR);
        if chars.iter().all(|c| c.0.is_whitespace()) {
            return;
        }
        let wrapped = rich_text::wrap(&chars, SYS_LIST_COLUMNS.max(12));
        for (idx, line) in wrapped.into_iter().enumerate() {
            let tag = usize::from(idx > 0);
            self.system.push_lines_filtered(tag, [line], true);
        }
    }

    /// Returns `true` and advances the cooldown if `[CH_SYSTEM]` sound (`sound_i021.wav`) may play.
    pub fn can_play_sys_sound(&mut self, now_s: f64) -> bool {
        if now_s - self.last_sys_sound_at >= 1.5 {
            self.last_sys_sound_at = now_s;
            true
        } else {
            false
        }
    }

    /// Last visible message text in the upper announcement box (used to avoid duplicate news mirrors).
    pub fn last_sys_text(&self) -> Option<String> {
        self.chat.lines.back().and_then(|(_, row)| {
            row.is_sys.then(|| {
                row.line
                    .segments
                    .iter()
                    .filter_map(|s| match s {
                        ChatSegment::Text(t) => Some(t.as_str()),
                        _ => None,
                    })
                    .collect::<String>()
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn sys_text(&self) -> String {
        self.system
            .lines
            .iter()
            .map(|(_, line)| line.text())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn rows(&self) -> usize {
        ((self.height / LINE_H) as usize).min(ROWS_MAX)
    }

    /// The end of the draft that fits in the input box.
    fn draft_tail(&self, columns: usize) -> String {
        let mut visible = String::new();
        for c in self.draft.chars().rev() {
            let part = match (c as u32).checked_sub(0xe000).and_then(|i| self.draft_items.get(i as usize)) {
                Some((_, name)) => format!("[{name}]"),
                None => c.to_string(),
            };
            let candidate = format!("{part}{visible}");
            if text_columns(&candidate) > columns { break; }
            visible = candidate;
        }
        visible
    }
}

/// `tieu_tuc_tap_hop_dien_ban_ta.ini`, `Ui/ui3/bieu_tinh_phu_hieu_tuyen_trach_song_khau.ini`, `Ui/autoexec.lua`, and the input row of
/// `UiPlayerBar.ini`, for a window of 800×600.
#[derive(Resource, Clone)]
pub struct ChatLayout {
    main: Rect4,
    list: Rect4,
    scroll: Rect4,
    scroll_begin: f32,
    /// From `SlideEnd` to the end of the bar, kept when the frame grows.
    scroll_below: f32,
    thumb: Rect4,
    size_btn: Rect4,
    shade_btn: Rect4,
    move_btn: Rect4,
    system: Rect4,
    system_list: Rect4,
    system_up: Rect4,
    system_down: Rect4,
    system_open: Rect4,
    channel_btn: Rect4,
    input: Rect4,
    face_btn: Rect4,
    send: Rect4,
    input_color: Color,
    focus_color: Color,
    channel_colors: Vec<(Color, Color)>,
    /// Authentic SHXT 2006 `[MSNRoom]` colors from `tieu_tuc_tap_hop_dien_ban_ta.ini` (`0x4363b0..0x436488`):
    /// self-sent (yellow), incoming friend (pink), incoming stranger (magenta-pink).
    msn_self_color: (Color, Color),
    msn_friend_color: (Color, Color),
    msn_unknown_color: (Color, Color),
    picker: FacePickerConfig,
    emotes: ChatEmoteCatalog,
    emote_frames: Vec<Vec<Handle<Image>>>,
    sys_icon: Option<Handle<Image>>,
    phrases: [String; QUICK_PHRASE_COUNT],
}

impl ChatLayout {
    fn load(files: &Files, images: &mut Assets<Image>) -> Self {
        let mut layout = Self::load_geometry(files);
        layout.emote_frames = layout
            .emotes
            .entries
            .iter()
            .map(|e| load_spr_frames(files, images, &e.spr))
            .collect();
        layout.sys_icon = load_spr_frames(files, images, SPR_SYS_ICON).into_iter().next();
        layout
    }

    fn load_geometry(files: &Files) -> Self {
        let pad = Ini::load(files, "tieu_tuc_tap_hop_dien_ban_ta");
        let bar = Ini::load(files, "UiPlayerBar");
        let mut main = pad.rect("Main");
        let mut system = pad.rect("SysRoom");
        let input = bar.rect("InputEdit");
        // The ini puts the system messages over the input row. Both lists go up to clear it.
        // Lift the chat room an extra `TAB_H` to leave room for the `[ChatTab]` bar above `SysRoom`.
        let up = (system.y + system.h - (input.y - 3.0)).max(0.0);
        main.y -= up + TAB_H;
        system.y -= up;
        let scroll = pad.rect("ChatRoom_Scroll");
        let room = pad.rect("ChatRoom");
        let mut face_btn = bar.rect("Face");
        if face_btn.w <= 0.0 || face_btn.h <= 0.0 {
            face_btn = Rect4 { x: 281.0, y: 520.0, w: 20.0, h: 20.0 };
        }
        let msn_color = |key: &str, border_key: &str, fb_fg: Color, fb_bg: Color| -> (Color, Color) {
            let sec = pad.find("MSNRoom");
            let fg = sec.and_then(|s| s.color(key)).unwrap_or(fb_fg);
            let bg = sec.and_then(|s| s.color(border_key)).unwrap_or(fb_bg);
            (fg, bg)
        };
        let msn_self_color = msn_color(
            "TextColorSelf",
            "TextBorderColorSelf",
            Color::srgb_u8(255, 226, 168),
            Color::srgb_u8(204, 88, 0),
        );
        let msn_friend_color = msn_color(
            "TextColorFriend",
            "TextBorderColorFriend",
            Color::srgb_u8(255, 202, 255),
            Color::srgb_u8(167, 0, 146),
        );
        let msn_unknown_color = msn_color(
            "TextColorUnknown",
            "TextBorderColorUnknown",
            Color::srgb_u8(252, 151, 255),
            Color::srgb_u8(80, 17, 117),
        );
        Self {
            main,
            list: Rect4 { x: room.x, ..pad.rect("ChatRoom_List") },
            scroll: Rect4 { x: room.x + scroll.x, ..scroll },
            scroll_begin: pad.num("ChatRoom_Scroll", "SlideBegin"),
            scroll_below: scroll.h - pad.num("ChatRoom_Scroll", "SlideEnd"),
            thumb: pad.rect("ChatRoom_Scroll_Btn"),
            size_btn: pad.rect("SizeBtn"),
            shade_btn: pad.rect("ShadowBtn"),
            move_btn: pad.rect("MoveImg"),
            system,
            system_list: pad.rect("SysRoom_List"),
            system_up: pad.rect("SysRoom_Up"),
            system_down: pad.rect("SysRoom_Down"),
            system_open: pad.rect("SysRoom_Open"),
            channel_btn: bar.rect("ChannelBtn"),
            input,
            face_btn,
            send: bar.rect("SendBtn"),
            input_color: bar.color("InputEdit", "Color"),
            focus_color: bar.color("InputEdit", "FocusBKColor").with_alpha(0.7),
            channel_colors: CHANNELS
                .iter()
                .map(|c| {
                    if c.key == "whisper" {
                        msn_friend_color
                    } else {
                        channel_colors_from_ini(&pad, c)
                    }
                })
                .collect(),
            msn_self_color,
            msn_friend_color,
            msn_unknown_color,
            picker: FacePickerConfig::load(files),
            emotes: ChatEmoteCatalog::load(files),
            emote_frames: Vec::new(),
            sys_icon: None,
            phrases: load_quick_phrases(files),
        }
    }

    fn row_colors(&self, channel: usize, tone: WhisperTone) -> (Color, Color) {
        match tone {
            WhisperTone::SelfSent => self.msn_self_color,
            WhisperTone::FriendRecv => self.msn_friend_color,
            WhisperTone::StrangerRecv => self.msn_unknown_color,
            WhisperTone::None => self
                .channel_colors
                .get(channel)
                .copied()
                .unwrap_or((Color::WHITE, Color::BLACK)),
        }
    }

    fn emote_frame(&self, idx: usize, anim_tick: usize) -> Option<Handle<Image>> {
        let frames = self.emote_frames.get(idx)?;
        if frames.is_empty() {
            return None;
        }
        Some(frames[anim_tick % frames.len()].clone())
    }

    /// Where the 800×600 ini frame is in the window: at the left, on the bottom.
    fn origin(win: Vec2) -> Vec2 {
        Vec2::new(0.0, (win.y - H).max(0.0).floor())
    }

    /// The parts for the place and height of the frame, in window pixels.
    fn parts(&self, state: &ChatState, win: Vec2) -> Parts {
        let origin = Self::origin(win);
        let grown = state.height - self.list.h;
        // The bottom of the frame stays when the height changes.
        let top = origin + Vec2::new(self.main.x, self.main.y) + state.moved - Vec2::new(0.0, grown);
        let at = |r: Rect4, by: Vec2| Rect4 { x: r.x + by.x, y: r.y + by.y, ..r };
        let low = top + Vec2::new(0.0, grown);
        let scroll = Rect4 { h: self.scroll.h + grown, ..at(self.scroll, top) };
        let sys = origin + Vec2::new(self.system.x, self.system.y);
        let channel = at(self.channel_btn, origin);
        let face = at(self.face_btn, origin);

        let cols = if state.face_expanded { self.picker.cols_large } else { self.picker.cols_small };
        let rows = self.picker.rows;
        let picker_w = cols as f32 * self.picker.btn_w;
        let grid_h = rows as f32 * self.picker.btn_h;
        let picker_h = grid_h + FACE_TIP_H;
        let picker_x = face.x.clamp(0.0, (win.x - picker_w).max(0.0));
        let picker_y = (face.y - picker_h - 2.0).max(0.0);
        let face_picker = Rect4 { x: picker_x, y: picker_y, w: picker_w, h: picker_h };
        let capacity = cols.saturating_mul(rows).saturating_sub(1);
        let total = self.emotes.len();
        let face_visible = total.min(capacity);
        let cell_at = |slot: usize| Rect4 {
            x: face_picker.x + (slot % cols) as f32 * self.picker.btn_w,
            y: face_picker.y + (slot / cols) as f32 * self.picker.btn_h,
            w: self.picker.btn_w,
            h: self.picker.btn_h,
        };
        let face_more = (!state.face_expanded && total > face_visible).then(|| cell_at(capacity));
        let face_less = state.face_expanded.then(|| {
            // Matches `[BtnLess]` (`Left=209, Top=131`, col 8 row 5 on the 10×6 grid).
            let slot = (cols * rows).saturating_sub(2).max(face_visible);
            cell_at(slot.min(cols * rows - 1))
        });
        let face_tip = Rect4 {
            x: face_picker.x + 4.0,
            y: face_picker.y + grid_h + 1.0,
            w: (face_picker.w - 8.0).max(0.0),
            h: LINE_H,
        };

        Parts {
            list: Rect4 { h: state.height, ..at(self.list, top) },
            tab_bar: Rect4 { x: self.list.x + low.x, y: self.list.y + low.y + self.list.h, w: self.list.w, h: TAB_H },
            size_btn: at(self.size_btn, top),
            shade_btn: at(self.shade_btn, low),
            move_btn: at(self.move_btn, low),
            slider: Slider {
                bar: scroll,
                begin: self.scroll_begin,
                end: scroll.h - self.scroll_below,
                thumb: Vec2::new(self.thumb.w, self.thumb.h),
            },
            system_list: at(self.system_list, sys),
            system_up: at(self.system_up, sys),
            system_down: at(self.system_down, sys),
            system_open: at(self.system_open, sys),
            input: at(self.input, origin),
            face,
            send: at(self.send, origin),
            menu: Rect4 {
                x: channel.x,
                y: channel.y - (CHANNELS.len() + 1) as f32 * MENU_ROW.y,
                w: MENU_ROW.x,
                h: (CHANNELS.len() + 1) as f32 * MENU_ROW.y,
            },
            channel,
            face_picker,
            face_cols: cols,
            face_visible,
            face_btn_w: self.picker.btn_w,
            face_btn_h: self.picker.btn_h,
            face_indent_h: self.picker.indent_h,
            face_indent_v: self.picker.indent_v,
            face_more,
            face_less,
            face_tip,
            top,
        }
    }

    /// Keeps the whole frame in the window.
    fn clamp(&self, state: &mut ChatState, win: Vec2) {
        let base = Self::origin(win) + Vec2::new(self.main.x, self.main.y);
        let bottom = base.y + self.list.h;
        state.height = state.height.clamp(HEIGHT_MIN, HEIGHT_MAX.min(win.y).max(HEIGHT_MIN));
        let room = (win.x - self.list.x - self.list.w).max(0.0);
        state.moved.x = state.moved.x.clamp(-base.x, room - base.x);
        state.moved.y = state.moved.y.clamp((state.height - bottom).min(0.0), 0.0);
    }
}

/// Rectangles in window pixels.
#[derive(Clone, Copy)]
struct Parts {
    top: Vec2,
    list: Rect4,
    tab_bar: Rect4,
    size_btn: Rect4,
    shade_btn: Rect4,
    move_btn: Rect4,
    slider: Slider,
    system_list: Rect4,
    system_up: Rect4,
    system_down: Rect4,
    system_open: Rect4,
    channel: Rect4,
    input: Rect4,
    face: Rect4,
    send: Rect4,
    menu: Rect4,
    face_picker: Rect4,
    face_cols: usize,
    face_visible: usize,
    face_btn_w: f32,
    face_btn_h: f32,
    face_indent_h: f32,
    face_indent_v: f32,
    face_more: Option<Rect4>,
    face_less: Option<Rect4>,
    face_tip: Rect4,
}

impl Parts {
    fn tab_rect(&self, i: usize) -> Rect4 {
        let mut x = self.tab_bar.x + 2.0;
        for (idx, &(_, w)) in CHAT_TABS.iter().enumerate() {
            if idx == i {
                return Rect4 { x, y: self.tab_bar.y, w, h: self.tab_bar.h };
            }
            x += w + 2.0;
        }
        self.tab_bar
    }

    fn menu_row(&self, i: usize) -> Rect4 {
        Rect4 { y: self.menu.y + i as f32 * MENU_ROW.y, h: MENU_ROW.y, ..self.menu }
    }

    fn face_cell(&self, i: usize) -> Option<Rect4> {
        if i >= self.face_visible || self.face_cols == 0 {
            return None;
        }
        let col = i % self.face_cols;
        let row = i / self.face_cols;
        Some(Rect4 {
            x: self.face_picker.x + col as f32 * self.face_btn_w,
            y: self.face_picker.y + row as f32 * self.face_btn_h,
            w: self.face_btn_w,
            h: self.face_btn_h,
        })
    }

    fn face_icon(&self, i: usize) -> Option<Rect4> {
        let cell = self.face_cell(i)?;
        Some(Rect4 {
            x: cell.x + self.face_indent_h,
            y: cell.y + self.face_indent_v,
            w: (cell.w - self.face_indent_h * 2.0).max(1.0),
            h: (cell.h - self.face_indent_v * 2.0).max(1.0),
        })
    }

    fn face_at(&self, p: Vec2) -> Option<usize> {
        (0..self.face_visible).find(|&i| self.face_cell(i).is_some_and(|r| r.contains(p)))
    }
}

/// A node of the frame; `sync_chat_ui` places all of them.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum ChatPart {
    /// Takes the clicks on the buttons at the left of the list.
    Handles,
    List,
    Line(usize),
    Size,
    Bar,
    Thumb,
    Shade,
    Move,
    /// Takes the clicks on the buttons of the system messages.
    SystemHandles,
    SystemList,
    SystemLine(usize),
    SystemUp,
    SystemDown,
    SystemOpen,
    /// The dark bar behind the input row, which has no art.
    InputRow,
    Channel,
    Input,
    Face,
    Send,
    Menu,
    MenuRow(usize),
    MenuIcon(usize),
    MenuLabel(usize),
    MenuCheck(usize),
    TabBar,
    Tab(usize),
    FacePicker,
    FaceCell(usize),
    FaceIcon(usize),
    FaceMore,
    FaceLess,
    FaceTip,
}

/// Frames of a button: normal, pressed or on, under the cursor.
#[derive(Component)]
pub struct ChatFrames(Vec<Handle<Image>>);

/// Tracks what `ChatPart::Line(i)` currently displays so children are only rebuilt on change.
#[derive(Component, Default)]
pub struct ChatLineView {
    shown: Option<(usize, ChatRow)>,
}

/// Tracks what `ChatPart::SystemLine(i)` currently displays so its red `!` icon + text rebuild only on change.
#[derive(Component, Default)]
pub struct ChatSysLineView {
    shown: Option<(usize, RichLine)>,
}

#[derive(Component, Clone)]
pub struct ChatItemLink(pub crate::chat_emotes::ChatLinkedItem);

/// Dynamically spawned inline emote icon inside a chat line (animated in `sync_chat_ui`).
#[derive(Component, Clone, Copy)]
pub struct ChatInlineIcon(usize);

pub fn spawn_chat_ui(commands: &mut Commands, files: &Files, images: &mut Assets<Image>) {
    let layout = ChatLayout::load(files, images);
    let node = || Node { position_type: PositionType::Absolute, ..default() };
    let z = |by: i32| GlobalZIndex(UiLayer::HUD_CHAT + by);
    for part in [ChatPart::List, ChatPart::SystemList] {
        commands.spawn((node(), BackgroundColor(Color::NONE), z(0), part));
    }
    for part in [ChatPart::Handles, ChatPart::SystemHandles, ChatPart::TabBar, ChatPart::InputRow, ChatPart::Menu] {
        // Only these take the pointer: a click on a message goes to the game world.
        let above = if part == ChatPart::Menu { 30 } else { 0 };
        let back = match part {
            ChatPart::InputRow => Color::srgba(0.0, 0.0, 0.0, 0.45),
            ChatPart::TabBar => TAB_BG,
            // `MenuBkColor`
            ChatPart::Menu => Color::srgb_u8(32, 32, 32),
            _ => Color::NONE,
        };
        commands.spawn((
            node(),
            BackgroundColor(back),
            z(above),
            UiSurface::new(UiSurfaceKind::Chat, UiLayer::HUD_CHAT + above),
            part,
        ));
    }
    // Emote picker popup surface (`Ui/ui3/bieu_tinh_phu_hieu_tuyen_trach_song_khau.ini`).
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(layout.picker.bg_color),
        BorderColor::all(layout.picker.border_color),
        z(30),
        UiSurface::new(UiSurfaceKind::Chat, UiLayer::HUD_CHAT + 30),
        ChatPart::FacePicker,
    ));
    for i in 0..ROWS_MAX {
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
            z(1),
            ChatLineView::default(),
            ChatPart::Line(i),
        ));
    }
    let system = (0..(layout.system_list.h / LINE_H) as usize).map(ChatPart::SystemLine);
    for part in system {
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
            z(1),
            ChatSysLineView::default(),
            part,
        ));
    }
    for part in [ChatPart::Input, ChatPart::Channel] {
        commands.spawn((node(), BitmapText::default(), BackgroundColor(Color::NONE), z(1), part));
    }
    commands.spawn((node(), BitmapText::default(), BackgroundColor(Color::NONE), z(32), ChatPart::FaceTip));
    let mut art = |part: ChatPart, path: String, above: i32| {
        let frames = load_spr_frames(files, images, &path);
        let image = frames.first().cloned().unwrap_or_default();
        let mode = if part == ChatPart::Bar {
            NodeImageMode::Tiled { tile_x: false, tile_y: true, stretch_value: 1.0 }
        } else {
            NodeImageMode::Auto
        };
        commands.spawn((
            node(),
            ImageNode { image, image_mode: mode, ..default() },
            ChatFrames(frames),
            z(above),
            part,
        ));
    };
    for (part, name) in [
        (ChatPart::Bar, "lieu_thien_dieu_trung_bo_cai"),
        (ChatPart::Size, "lieu_thien_dieu_de_bo_cai"),
        (ChatPart::Shade, "lieu_thien_dieu_am_anh_nut"),
        (ChatPart::Move, "lieu_thien_dieu_dinh_bo_cai"),
        (ChatPart::SystemUp, "de_thi_tin_tuc_song-thuong"),
        (ChatPart::SystemDown, "de_thi_tin_tuc_song-ha"),
        (ChatPart::SystemOpen, "de_thi_tin_tuc_song-khai_quan"),
    ] {
        art(part, format!(r"\Spr\Ui3\lieu_thien_dieu\{name}.spr"), if part == ChatPart::Bar { 1 } else { 2 });
    }
    art(ChatPart::Thumb, r"\Spr\Ui3\hao_huu_qq\thong_dung_tha_dong_dieu.spr".into(), 3);
    art(ChatPart::Face, r"\Spr\Ui3\bieu_tinh\01.spr".into(), 1);
    art(ChatPart::Send, r"\Spr\Ui3\chu_gioi_dien\chu_gioi_dien_nut-lieu_thien_phat_tong.spr".into(), 1);
    for (i, channel) in CHANNELS.iter().enumerate() {
        let path = format!(r"\Spr\Ui3\chu_gioi_dien\chu_gioi_dien_nut-{}_tan_dao_tuyen_trach.spr", channel.icon);
        art(ChatPart::MenuIcon(i), path, 32);
    }
    art(ChatPart::FaceMore, layout.picker.more_img.clone(), 32);
    art(ChatPart::FaceLess, layout.picker.less_img.clone(), 32);
    for i in 0..CHAT_TABS.len() {
        commands.spawn((node(), BitmapText::default(), BackgroundColor(Color::NONE), z(2), ChatPart::Tab(i)));
    }
    for i in 0..=CHANNELS.len() {
        commands.spawn((node(), BackgroundColor(Color::NONE), z(31), ChatPart::MenuRow(i)));
        commands.spawn((node(), BitmapText::default(), z(32), ChatPart::MenuLabel(i)));
    }
    let check_on = load_spr_frames(files, images, r"\Spr\Ui3\chu_gioi_dien\tan_dao_khai_du_quan_a.spr")
        .into_iter()
        .next()
        .unwrap_or_default();
    let check_off = load_spr_frames(files, images, r"\Spr\Ui3\chu_gioi_dien\tan_dao_khai_du_quan_b.spr")
        .into_iter()
        .next()
        .unwrap_or_default();
    for i in 0..CHANNELS.len() {
        commands.spawn((
            node(),
            ImageNode { image: check_on.clone(), ..default() },
            ChatFrames(vec![check_on.clone(), check_off.clone()]),
            z(32),
            ChatPart::MenuCheck(i),
        ));
    }
    let emote_count = layout.emotes.len().min(SHXT_EMOTE_COUNT);
    for i in 0..emote_count {
        commands.spawn((node(), BackgroundColor(Color::NONE), z(31), ChatPart::FaceCell(i)));
        let image = layout.emote_frame(i, 0).unwrap_or_default();
        commands.spawn((node(), ImageNode { image, ..default() }, z(32), ChatPart::FaceIcon(i)));
    }
    commands.insert_resource(layout);
}

/// Returns `0..10` when `Alt+0`..`Alt+9` (digit or numpad) was pressed this frame.
pub fn pressed_quick_phrase(keys: &ButtonInput<KeyCode>) -> Option<usize> {
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if !alt || ctrl {
        return None;
    }
    QUICK_PHRASE_KEYS
        .iter()
        .position(|&(d, n)| keys.just_pressed(d) || keys.just_pressed(n))
}

/// Formats the `say` command for quick phrase `idx` on the currently selected channel.
fn quick_phrase_command(chat: &ChatState, phrases: &[String; QUICK_PHRASE_COUNT], idx: usize) -> Option<String> {
    let phrase = phrases.get(idx)?.trim();
    if phrase.is_empty() {
        return None;
    }
    let ch = CHANNELS[chat.channel].key;
    if ch == "whisper" {
        if chat.whisper_target.is_empty() {
            return None;
        }
        return Some(format!("say whisper {} {phrase}", chat.whisper_target));
    }
    Some(format!("say {ch} {phrase}"))
}

/// Sends the draft using the active channel or authentic SHXT `/<name> <msg>` whisper syntax.
fn submit(chat: &mut ChatState, net: &Net) {
    submit_with_tx(chat, &net.tx);
}

/// Parses an authentic SHXT 2006 `/<target> <message>` whisper command (`KUiPlayerBar` `0x416571`).
pub fn parse_whisper_slash(input: &str) -> Option<(String, String)> {
    let rest = input.trim().strip_prefix('/')?;
    let mut parts = rest.splitn(2, char::is_whitespace);
    let target = parts.next()?.trim();
    let body = parts.next()?.trim();
    if target.is_empty() || body.is_empty() {
        return None;
    }
    Some((target.to_string(), body.to_string()))
}

fn submit_with_tx(chat: &mut ChatState, tx: &std::sync::mpsc::Sender<String>) {
    let msg = chat.draft.trim().to_string();
    chat.typing = false;
    chat.face_picker = false;
    if msg.is_empty() {
        chat.draft.clear();
        return;
    }
    if msg.starts_with('/') {
        if msg.eq_ignore_ascii_case("/bang") {
            chat.draft.clear();
            chat.tong_toggle = true;
            return;
        }
        if msg.eq_ignore_ascii_case("/giaodich") {
            chat.draft.clear();
            chat.trade_open_toggle = true;
            return;
        }
        if let Some(rest) = msg
            .strip_prefix("/giaodich ")
            .or_else(|| msg.strip_prefix("/GIAODICH "))
        {
            chat.draft.clear();
            let banner = crate::menu_state_ui::truncate_banner(rest);
            let cmd = if banner.is_empty() {
                "trade_open".to_string()
            } else {
                format!("trade_open {banner}")
            };
            let _ = tx.send(cmd);
            return;
        }
        let Some((target, body)) = parse_whisper_slash(&msg) else {
            let target_only = msg.trim_start_matches('/').trim();
            if target_only.is_empty() {
                chat.push_sys("Dùng: /<tên nhân vật> <nội dung> để gửi mật ngữ.");
            } else {
                chat.draft = format!("/{target_only} ");
            }
            return;
        };
        if !chat.enabled_channels[4] {
            chat.push_sys("Bạn đang tắt nhận kênh Mật!");
            return;
        }
        // Authentic SHXT 2006 `KUiPlayerBar` (`0x416898..0x4168a2`):
        // clear only the message body and keep `/<target> ` ready for the next line.
        let (wire, linked) = chat.wire_draft(&body);
        chat.draft = format!("/{target} ");
        chat.chat.back = 0;
        chat.whisper_target = target.clone();
        chat.last_sent_draft = msg;
        chat.last_sent_items = std::mem::take(&mut chat.draft_items);
        let verb = if linked { "saylinks" } else { "say" };
        let _ = tx.send(format!("{verb} whisper {target} {wire}"));
        return;
    }
    if !chat.ensure_channel_enabled() {
        return;
    }
    let ch = CHANNELS[chat.channel].key;
    if ch == "whisper" {
        if chat.whisper_target.is_empty() {
            chat.push_sys("Hãy gõ /<tên nhân vật> <nội dung> hoặc chọn bạn trong Hảo hữu (F6) để mật ngữ.");
            return;
        }
        let (wire, linked) = chat.wire_draft(&msg);
        chat.draft.clear();
        chat.chat.back = 0;
        chat.last_sent_draft = msg;
        chat.last_sent_items = std::mem::take(&mut chat.draft_items);
        let verb = if linked { "saylinks" } else { "say" };
        let _ = tx.send(format!("{verb} whisper {} {wire}", chat.whisper_target));
        return;
    }
    let (wire, linked) = chat.wire_draft(&msg);
    chat.draft.clear();
    chat.chat.back = 0;
    chat.last_sent_draft = msg;
    chat.last_sent_items = std::mem::take(&mut chat.draft_items);
    let verb = if linked { "saylinks" } else { "say" };
    let _ = tx.send(format!("{verb} {ch} {wire}"));
}

fn select_channel(chat: &mut ChatState, i: usize) {
    if CHANNELS[i].open {
        chat.channel = i;
        if i != 4 && chat.draft.trim_start().starts_with('/') && parse_whisper_slash(&chat.draft).is_none() {
            chat.draft.clear();
        }
    } else {
        chat.push_sys(format!("Kênh {} chưa mở!", CHANNELS[i].label));
    }
}

fn menu_check_rect(row: Rect4) -> Rect4 {
    Rect4 {
        x: row.x + row.w - CHECK_BTN_SIZE - 4.0,
        y: row.y + (row.h - CHECK_BTN_SIZE) * 0.5,
        w: CHECK_BTN_SIZE,
        h: CHECK_BTN_SIZE,
    }
}

fn toggle_channel_filter(chat: &mut ChatState, i: usize) -> Option<String> {
    let ch = CHANNELS.get(i)?;
    if !ch.open {
        return None;
    }
    chat.enabled_channels[i] = !chat.enabled_channels[i];
    let flag = if chat.enabled_channels[i] { 1 } else { 0 };
    Some(format!("chat_filter {} {flag}", ch.key))
}

fn select_menu(chat: &mut ChatState, team: &mut crate::team_ui::TeamState, i: usize) -> Option<&'static str> {
    if i == CHANNELS.len() {
        team.nearby_open = true;
        team.panel_open = false;
        team.nearby_scroll = 0;
        Some("team_nearby")
    } else {
        if i < CHANNELS.len() { select_channel(chat, i); }
        None
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct ChatUiRes<'w> {
    layout: Res<'w, ChatLayout>,
    metrics: Res<'w, UiLayoutMetrics>,
    windows: Res<'w, crate::window_drag::MovedWindows>,
    keys: Res<'w, ButtonInput<KeyCode>>,
}

#[allow(clippy::too_many_arguments)]
pub fn update_chat_ui(
    f: Res<Form>,
    mut kb: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    mouse: Res<ButtonInput<MouseButton>>,
    dialog: Res<DialogState>,
    minimap: Res<crate::minimap::MinimapState>,
    p0: Res<crate::p0_ui::P0State>,
    net: Res<Net>,
    audio: Res<Audio>,
    res: ChatUiRes,
    mut chat: ResMut<ChatState>,
    mut ui_pointer: ResMut<UiPointerState>,
    kb_focus: Option<Res<crate::ui_kit::UiKeyboardFocus>>,
    mut inv: ResMut<crate::inv_ui::InventoryState>,
    mut team: ResMut<crate::team_ui::TeamState>,
) {
    let pending_link = inv.pending_chat_link.take();
    let ChatUiRes { layout, metrics, windows, keys } = res;
    let ctrl_held = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let notches: f32 = if ctrl_held {
        wheel.clear();
        0.0
    } else {
        wheel.read().map(|w| if w.unit == MouseScrollUnit::Line { w.y } else { w.y / 20.0 }).sum()
    };
    if !f.in_game {
        kb.clear();
        chat.drag = None;
        chat.menu = false;
        chat.face_picker = false;
        return;
    }
    let chat = &mut *chat;
    if !chat.emotes_synced {
        chat.emotes = layout.emotes.clone();
        chat.emotes_synced = true;
    }
    let win = Vec2::new(metrics.win_w, metrics.win_h);
    layout.clamp(chat, win);
    let parts = layout.parts(chat, win);
    let rows = chat.rows();
    let system_rows = (parts.system_list.h / LINE_H) as usize;
    let cursor = ui_pointer.cursor_logical.filter(|_| ui_pointer.active_modal.is_none());

    let tab = chat.active_tab;
    let in_tab = |ch: usize| tab_matches_channel(tab, ch);

    // The wheel works over the messages, where the clicks go to the game world.
    if let Some(p) = cursor.filter(|_| notches != 0.0 && !ui_pointer.covers_chat()) {
        let up = if notches > 0.0 { 1 } else { -1 };
        if parts.list.contains(p) || parts.slider.bar.contains(p) {
            chat.chat.scroll_filtered(up, rows, in_tab);
        } else if chat.system_open && parts.system_list.contains(p) {
            chat.system.scroll(up, system_rows);
        }
    }

    let pressed = mouse.just_pressed(MouseButton::Left);
    if !mouse.pressed(MouseButton::Left) {
        if matches!(chat.drag, Some(Drag::Move(_) | Drag::Size(_))) {
            windows.save_layout(chat.moved, chat.height);
        }
        chat.drag = None;
    }
    if let Some(p) = cursor.filter(|_| pressed && ui_pointer.allows_left(UiSurfaceKind::Chat)) {
        if chat.face_picker && parts.face_picker.contains(p) {
            if parts.face_more.is_some_and(|r| r.contains(p)) {
                chat.face_expanded = true;
            } else if parts.face_less.is_some_and(|r| r.contains(p)) {
                chat.face_expanded = false;
            } else if let Some(idx) = parts.face_at(p) {
                if let Some(emote) = layout.emotes.get(idx) {
                    chat.insert_emote(&emote.code);
                    chat.face_picker = false;
                }
            }
            audio.play_ui(UiSound::OverOutgameBtn);
        } else {
            let menu_check = (0..CHANNELS.len()).find(|&i| {
                chat.menu && CHANNELS[i].open && menu_check_rect(parts.menu_row(i)).contains(p)
            });
            if let Some(i) = menu_check {
                if let Some(cmd) = toggle_channel_filter(chat, i) {
                    let _ = net.tx.send(cmd);
                }
                audio.play_ui(UiSound::OverOutgameBtn);
                ui_pointer.consume_left();
                return;
            }
            let menu_row = (0..=CHANNELS.len()).find(|&i| chat.menu && parts.menu_row(i).contains(p));
            if menu_row.is_none() {
                if let Some(i) = (0..CHAT_TABS.len()).find(|&i| parts.tab_rect(i).contains(p)) {
                    chat.menu = false;
                    chat.face_picker = false;
                    chat.active_tab = i;
                    chat.chat.back = 0;
                    audio.play_ui(UiSound::OverOutgameBtn);
                    ui_pointer.consume_left();
                    return;
                }
            }
            let was_menu_open = std::mem::take(&mut chat.menu);
            let was_face_open = std::mem::take(&mut chat.face_picker);
            if let Some(i) = menu_row {
                if let Some(command) = select_menu(chat, &mut team, i) { let _ = net.tx.send(command.into()); }
            } else if parts.channel.contains(p) {
                chat.menu = !was_menu_open;
            } else if parts.face.contains(p) {
                chat.face_picker = !was_face_open;
            } else if parts.send.contains(p) {
                submit(chat, &net);
            } else if parts.input.contains(p) {
                chat.typing = true;
            } else if parts.size_btn.contains(p) {
                chat.drag = Some(Drag::Size(p.y - parts.top.y));
            } else if parts.move_btn.contains(p) {
                chat.drag = Some(Drag::Move(p - chat.moved));
            } else if parts.shade_btn.contains(p) {
                chat.shade = !chat.shade;
            } else if parts.system_open.contains(p) {
                chat.system_open = !chat.system_open;
            } else if parts.system_up.contains(p) {
                chat.system.scroll(1, system_rows);
            } else if parts.system_down.contains(p) {
                chat.system.scroll(-1, system_rows);
            } else {
                match parts.slider.part_at(p) {
                    Some(SliderPart::Up) => chat.chat.scroll_filtered(1, rows, in_tab),
                    Some(SliderPart::Down) => chat.chat.scroll_filtered(-1, rows, in_tab),
                    Some(SliderPart::Track) => chat.drag = Some(Drag::Scroll),
                    None => {}
                }
            }
            audio.play_ui(UiSound::OverOutgameBtn);
        }
    } else if pressed {
        chat.menu = false;
        chat.face_picker = false;
        // Clicking a player's name prefix in the chat list prefills `/<name> ` for quick whisper,
        // while clicks on empty space or message body still pass through to the game world.
        if let Some(p) = cursor.filter(|_| !ui_pointer.covers_chat() && !ui_pointer.left_consumed) {
            if parts.list.contains(p) {
                let row = ((p.y - parts.list.y) / LINE_H).floor() as usize;
                let clicked_sender = chat
                    .chat
                    .row_filtered(row, rows, in_tab)
                    .filter(|_| row < rows)
                    .and_then(|(_, r)| {
                        let name = r.sender.as_ref()?;
                        let hit_w = (r.prefix_cols as f32) * CHAR_W;
                        (p.x <= parts.list.x + hit_w).then(|| name.clone())
                    });
                if let Some(name) = clicked_sender {
                    chat.prefill_whisper(&name);
                    ui_pointer.consume_left();
                    audio.play_ui(UiSound::OverOutgameBtn);
                }
            }
        }
    }
    if ui_pointer.allows(UiSurfaceKind::Chat) || chat.drag.is_some() {
        ui_pointer.consume_left();
    }
    if let (Some(p), Some(drag)) = (ui_pointer.cursor_logical, chat.drag) {
        match drag {
            Drag::Move(grab) => chat.moved = (p - grab).round(),
            Drag::Size(grab) => chat.height = (chat.height + parts.top.y - (p.y - grab)).round(),
            Drag::Scroll => {
                let top = parts.slider.top_at(p.y, chat.chat.max_top_filtered(rows, in_tab));
                chat.chat.set_top_filtered(top, rows, in_tab);
            }
        }
        layout.clamp(chat, win);
    }

    // Enter opens the input and Alt+0..9 send quick phrases; skip while another window takes the keyboard.
    if dialog.open
        || minimap.blocks_keyboard()
        || p0.blocks_keyboard()
        || kb_focus.as_deref().is_some_and(|k| k.owner().is_some())
        || ui_pointer.active_modal.is_some()
    {
        kb.clear();
        return;
    }
    if let Some(idx) = pressed_quick_phrase(&keys) {
        if let Some(cmd) = quick_phrase_command(chat, &layout.phrases, idx) {
            if chat.ensure_channel_enabled() {
                chat.clear_last_draft();
                chat.chat.back = 0;
                let _ = net.tx.send(cmd);
            }
        }
    }
    if let Some(item) = pending_link {
        chat.insert_item(&item);
    }
    let alt_held = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    for ev in kb.read().filter(|ev| ev.state.is_pressed()) {
        match &ev.logical_key {
            Key::Enter if chat.typing => submit(chat, &net),
            Key::Enter => chat.typing = true,
            Key::Backspace if chat.typing => {
                chat.draft.pop();
            }
            _ if chat.typing && !alt_held => {
                for ch in ev.text.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control() && !(0xe000..=0xe00f).contains(&(*c as u32))) {
                    if chat.draft.chars().count() < DRAFT_MAX {
                        chat.draft.push(ch);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The parts exist only while the game world is shown, as the rest of the HUD.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync_chat_ui(
    mut commands: Commands,
    f: Res<Form>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<UiPointerState>,
    layout: Res<ChatLayout>,
    metrics: Res<UiLayoutMetrics>,
    chat: Res<ChatState>,
    opts: Option<Res<crate::options::Options>>,
    children_q: Query<&Children>,
    mut inline_icons: Query<(&ChatInlineIcon, &mut ImageNode), Without<ChatPart>>,
    mut q: Query<(
        Entity,
        &ChatPart,
        &mut Node,
        Option<&mut BitmapText>,
        Option<&mut BackgroundColor>,
        Option<(&mut ImageNode, Option<&ChatFrames>)>,
        Option<&mut ChatLineView>,
        Option<&mut ChatSysLineView>,
    )>,
) {
    let parts = layout.parts(&chat, Vec2::new(metrics.win_w, metrics.win_h));
    let font_pct = opts.as_deref().map_or(100, |o| o.active_profile().font_scale_pct);
    let msg_line_h = (LINE_H * font_pct.clamp(100, 120) as f32 / 100.0).ceil();
    let rows = ((chat.height / msg_line_h) as usize).min(chat.rows());
    let cursor = pointer.cursor_logical.filter(|_| pointer.allows(UiSurfaceKind::Chat));
    let msg_row_of = |r: Rect4, i: usize| Rect4 { y: r.y + i as f32 * msg_line_h, h: msg_line_h, ..r };
    let shade = if chat.shade { SHADE } else { Color::NONE };
    let anim_tick = (time.elapsed_secs() * EMOTE_ANIM_FPS) as usize;
    let hovered_face = chat
        .face_picker
        .then(|| cursor.and_then(|p| parts.face_at(p)))
        .flatten();
    for (entity, part, mut node, label, back, art, line_view, sys_line_view) in &mut q {
        let mut on = false;
        let mut text = None;
        let mut fill = None;
        let mut custom_image: Option<Handle<Image>> = None;
        let rect = match *part {
            ChatPart::Handles => {
                let top = parts.size_btn.y;
                Some(Rect4 { h: parts.move_btn.y + parts.move_btn.h - top, ..parts.size_btn })
            }
            ChatPart::List => {
                fill = Some(shade);
                Some(parts.list)
            }
            ChatPart::Line(i) => {
                let tab = chat.active_tab;
                let line = chat
                    .chat
                    .row_filtered(i, rows, |ch| tab_matches_channel(tab, ch))
                    .filter(|_| i < rows && f.in_game);
                if let Some(mut view) = line_view {
                    if view.shown.as_ref() != line {
                        if let Ok(children) = children_q.get(entity) {
                            for child in children.iter() {
                                commands.entity(child).despawn();
                            }
                        }
                        view.shown = line.cloned();
                        if let Some((channel, chat_row)) = line {
                            let (body_color, border_color) = if chat_row.is_sys {
                                (SYSTEM_COLOR, Color::BLACK)
                            } else {
                                layout.row_colors(*channel, chat_row.whisper_tone)
                            };
                            if chat_row.is_sys {
                                if chat_row.prefix_cols > 0 {
                                    if let Some(icon_h) = layout.sys_icon.clone() {
                                        commands.spawn((
                                            Node {
                                                width: Val::Px(SYS_ICON_PX),
                                                height: Val::Px(SYS_ICON_PX),
                                                margin: UiRect::right(Val::Px(2.0)),
                                                flex_shrink: 0.0,
                                                ..default()
                                            },
                                            ImageNode::new(icon_h),
                                            ChildOf(entity),
                                        ));
                                    } else {
                                        commands.spawn((
                                            Node { flex_shrink: 0.0, margin: UiRect::right(Val::Px(2.0)), ..default() },
                                            BitmapText { text: "!".into(), size: FONT, color: SYSTEM_COLOR, border: Color::BLACK, ..default() },
                                            ChildOf(entity),
                                        ));
                                    }
                                } else {
                                    commands.spawn((
                                        Node { width: Val::Px(SYS_ICON_PX + 2.0), flex_shrink: 0.0, ..default() },
                                        ChildOf(entity),
                                    ));
                                }
                            }
                            for seg in &chat_row.line.segments {
                                match seg {
                                    ChatSegment::Text(s) => {
                                        if chat_row.is_sys && chat_row.prefix_cols > 0 {
                                            if let Some((pfx, rest)) = s.strip_prefix("Công bố:").map(|r| ("Công bố:", r)) {
                                                commands.spawn((
                                                    Node { flex_shrink: 0.0, ..default() },
                                                    BitmapText {
                                                        text: pfx.to_string(),
                                                        size: FONT,
                                                        color: Color::WHITE,
                                                        border: Color::BLACK,
                                                        ..default()
                                                    }
                                                    .with_font_scale(),
                                                    ChildOf(entity),
                                                ));
                                                if !rest.is_empty() {
                                                    commands.spawn((
                                                        Node { flex_shrink: 0.0, ..default() },
                                                        BitmapText {
                                                            text: rest.to_string(),
                                                            size: FONT,
                                                            color: body_color,
                                                            border: border_color,
                                                            ..default()
                                                        }
                                                        .with_font_scale(),
                                                        ChildOf(entity),
                                                    ));
                                                }
                                                continue;
                                            }
                                        }
                                        commands.spawn((
                                            Node {
                                                flex_shrink: 0.0,
                                                ..default()
                                            },
                                            BitmapText {
                                                text: s.clone(),
                                                size: FONT,
                                                color: body_color,
                                                border: border_color,
                                                ..default()
                                            }
                                            .with_font_scale(),
                                            ChildOf(entity),
                                        ));
                                    }
                                    ChatSegment::Item(item) => {
                                        let color = crate::item_hover::chat_item_color(&item.item);
                                        commands.spawn((
                                            Node { flex_shrink: 0.0, ..default() },
                                            BitmapText { text: format!("[{}]", item.item.name), size: FONT, color, border: border_color, ..default() }.with_font_scale(),
                                            ChatItemLink(item.clone()),
                                            ChildOf(entity),
                                        ));
                                    }
                                    ChatSegment::Emote(idx) => {
                                        let image = layout.emote_frame(*idx, anim_tick).unwrap_or_default();
                                        commands.spawn((
                                            Node {
                                                width: Val::Px(EMOTE_INLINE_PX),
                                                height: Val::Px(EMOTE_INLINE_PX),
                                                margin: UiRect::horizontal(Val::Px(1.0)),
                                                flex_shrink: 0.0,
                                                ..default()
                                            },
                                            ImageNode { image, ..default() },
                                            ChatInlineIcon(*idx),
                                            ChildOf(entity),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
                line.map(|_| msg_row_of(parts.list, i))
            }
            ChatPart::Size => Some(parts.size_btn),
            ChatPart::Bar => {
                let top = parts.size_btn.y + parts.size_btn.h - 1.0;
                Some(Rect4 { x: parts.size_btn.x, y: top, w: parts.size_btn.w, h: parts.shade_btn.y - top })
            }
            ChatPart::Thumb => {
                let tab = chat.active_tab;
                let in_tab = |ch: usize| tab_matches_channel(tab, ch);
                Some(Rect4 {
                    x: parts.slider.bar.x + layout.thumb.x,
                    y: parts.slider.thumb_y(
                        chat.chat.top_filtered(rows, in_tab),
                        chat.chat.max_top_filtered(rows, in_tab),
                    ),
                    ..layout.thumb
                })
            }
            ChatPart::Shade => Some(parts.shade_btn),
            ChatPart::Move => Some(parts.move_btn),
            ChatPart::SystemHandles => {
                let h = parts.system_open.y + parts.system_open.h - parts.system_up.y;
                Some(Rect4 { h, ..parts.system_up })
            }
            ChatPart::SystemList => {
                fill = Some(shade);
                chat.system_open.then_some(parts.system_list)
            }
            ChatPart::SystemLine(i) => {
                let sys_rows = (parts.system_list.h / msg_line_h) as usize;
                let line = chat.system.row(i, sys_rows).filter(|_| i < sys_rows && chat.system_open);
                if let Some(mut sview) = sys_line_view {
                    if sview.shown.as_ref() != line {
                        if let Ok(children) = children_q.get(entity) {
                            for child in children.iter() {
                                commands.entity(child).despawn();
                            }
                        }
                        sview.shown = line.cloned();
                        if let Some((tag, rich_line)) = line {
                            if *tag == 0 {
                                if let Some(icon_h) = layout.sys_icon.clone() {
                                    commands.spawn((
                                        Node {
                                            width: Val::Px(SYS_ICON_PX),
                                            height: Val::Px(SYS_ICON_PX),
                                            margin: UiRect::right(Val::Px(2.0)),
                                            flex_shrink: 0.0,
                                            ..default()
                                        },
                                        ImageNode::new(icon_h),
                                        ChildOf(entity),
                                    ));
                                } else {
                                    commands.spawn((
                                        Node { flex_shrink: 0.0, margin: UiRect::right(Val::Px(2.0)), ..default() },
                                        BitmapText { text: "!".into(), size: FONT, color: SYSTEM_COLOR, border: Color::BLACK, ..default() },
                                        ChildOf(entity),
                                    ));
                                }
                            } else {
                                commands.spawn((
                                    Node { width: Val::Px(SYS_ICON_PX + 2.0), flex_shrink: 0.0, ..default() },
                                    ChildOf(entity),
                                ));
                            }
                            commands.spawn((
                                Node { flex_shrink: 0.0, ..default() },
                                rich_line.label(FONT, None).with_font_scale(),
                                ChildOf(entity),
                            ));
                        }
                    }
                }
                line.map(|_| msg_row_of(parts.system_list, i))
            }
            ChatPart::SystemUp => Some(parts.system_up),
            ChatPart::SystemDown => Some(parts.system_down),
            ChatPart::SystemOpen => {
                on = !chat.system_open;
                Some(parts.system_open)
            }
            ChatPart::InputRow => {
                let left = parts.channel.x - 4.0;
                let right = parts.send.x + parts.send.w + 2.0;
                Some(Rect4 { x: left, y: parts.send.y, w: right - left, h: parts.send.h })
            }
            ChatPart::Channel => {
                let color = layout.channel_colors.get(chat.channel).map_or(Color::WHITE, |c| c.0);
                let label = CHANNELS[chat.channel].short;
                text = Some(BitmapText { text: label.into(), size: FONT, color, ..default() });
                Some(Rect4 { x: parts.channel.x - 3.0, y: parts.input.y + 1.0, h: LINE_H, ..parts.channel })
            }
            ChatPart::Input => {
                fill = Some(if chat.typing { layout.focus_color } else { Color::NONE });
                let columns = ((parts.input.w / CHAR_W) as usize).saturating_sub(1);
                let (line, color) = if chat.typing {
                    (format!("{}_", chat.draft_tail(columns)), layout.input_color)
                } else if chat.draft.is_empty() {
                    ("Nhấn Enter để trò chuyện".into(), DIM)
                } else {
                    (chat.draft_tail(columns), DIM)
                };
                text = Some(BitmapText { text: line, size: FONT, color, ..default() });
                Some(parts.input)
            }
            ChatPart::Face => {
                on = chat.face_picker;
                Some(parts.face)
            }
            ChatPart::Send => Some(parts.send),
            ChatPart::Menu => chat.menu.then_some(parts.menu),
            ChatPart::MenuRow(i) => {
                let row = parts.menu_row(i);
                let hot = CHANNELS.get(i).is_none_or(|c| c.open) && cursor.is_some_and(|p| row.contains(p));
                fill = Some(if hot { Color::srgba(1.0, 1.0, 1.0, 0.15) } else { Color::NONE });
                chat.menu.then_some(row)
            }
            ChatPart::MenuIcon(i) => {
                let row = parts.menu_row(i);
                chat.menu.then_some(Rect4 { x: row.x + 1.0, y: row.y + 1.0, w: 20.0, h: 20.0 })
            }
            ChatPart::MenuLabel(i) => {
                let color = if CHANNELS.get(i).is_some_and(|c| !c.open) {
                    DIM
                } else {
                    layout.channel_colors.get(i).map_or(Color::WHITE, |c| c.0)
                };
                text = Some(BitmapText { text: CHANNELS.get(i).map_or("Người gần đó", |c| c.label).into(), size: FONT, color, ..default() });
                let row = parts.menu_row(i);
                chat.menu.then_some(Rect4 { x: row.x + 26.0, y: row.y + 5.0, w: row.w - 48.0, h: LINE_H })
            }
            ChatPart::TabBar => Some(parts.tab_bar),
            ChatPart::Tab(i) => {
                let r = parts.tab_rect(i);
                let (label, _) = CHAT_TABS[i];
                let color = if chat.active_tab == i {
                    TAB_COLOR_ACTIVE
                } else if cursor.is_some_and(|p| r.contains(p)) {
                    TAB_COLOR_OVER
                } else {
                    TAB_COLOR_INACTIVE
                };
                text = Some(BitmapText { text: label.into(), size: FONT, color, ..default() });
                Some(Rect4 { y: r.y + 1.0, h: LINE_H, ..r })
            }
            ChatPart::MenuCheck(i) => {
                on = !chat.enabled_channels.get(i).copied().unwrap_or(true);
                (chat.menu && CHANNELS.get(i).is_some_and(|c| c.open))
                    .then(|| menu_check_rect(parts.menu_row(i)))
            }
            ChatPart::FacePicker => chat.face_picker.then_some(parts.face_picker),
            ChatPart::FaceCell(i) => {
                let hot = hovered_face == Some(i);
                fill = Some(if hot { layout.picker.bg_over } else { Color::NONE });
                chat.face_picker.then(|| parts.face_cell(i)).flatten()
            }
            ChatPart::FaceIcon(i) => {
                if chat.face_picker {
                    custom_image = layout.emote_frame(i, anim_tick);
                }
                chat.face_picker.then(|| parts.face_icon(i)).flatten()
            }
            ChatPart::FaceMore => chat.face_picker.then_some(parts.face_more).flatten(),
            ChatPart::FaceLess => chat.face_picker.then_some(parts.face_less).flatten(),
            ChatPart::FaceTip => {
                if chat.face_picker {
                    let tip_str = if let Some(idx) = hovered_face {
                        layout
                            .emotes
                            .get(idx)
                            .map(|e| format!("{} {}", e.tip, e.code))
                            .unwrap_or_default()
                    } else if parts.face_more.is_some_and(|r| cursor.is_some_and(|p| r.contains(p))) {
                        layout.picker.more_tip.clone()
                    } else if parts.face_less.is_some_and(|r| cursor.is_some_and(|p| r.contains(p))) {
                        layout.picker.less_tip.clone()
                    } else {
                        "Chọn biểu cảm".into()
                    };
                    text = Some(BitmapText { text: tip_str, size: FONT, color: layout.input_color, ..default() });
                }
                chat.face_picker.then_some(parts.face_tip)
            }
        };
        let Some(r) = rect.filter(|_| f.in_game) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let want = Node {
            position_type: PositionType::Absolute,
            display: Display::Flex,
            left: Val::Px(r.x),
            top: Val::Px(r.y),
            width: Val::Px(r.w),
            height: Val::Px(r.h),
            border: node.border,
            flex_direction: node.flex_direction,
            align_items: node.align_items,
            // `sync_bitmap_texts` owns it.
            justify_content: node.justify_content,
            ..default()
        };
        node.set_if_neq(want);
        if let Some((mut label, text)) = label.zip(text) {
            label.set_if_neq(text);
        }
        if let Some((mut back, fill)) = back.zip(fill) {
            back.set_if_neq(BackgroundColor(fill));
        }
        if let Some((mut image, frames)) = art {
            if let Some(shown) = custom_image {
                if image.image != shown {
                    image.image = shown;
                }
            } else if let Some(frames) = frames {
                let hot = cursor.is_some_and(|p| r.contains(p));
                let frame = match (on || hot && mouse.pressed(MouseButton::Left), hot) {
                    (true, _) => 1,
                    (_, true) => 2,
                    _ => 0,
                };
                let shown = frames.0.get(frame).or(frames.0.first());
                if let Some(shown) = shown.filter(|h| **h != image.image) {
                    image.image = shown.clone();
                }
                let dim = matches!(part, ChatPart::MenuIcon(i) if !CHANNELS[*i].open);
                let tint = if dim { DIM } else { Color::WHITE };
                if image.color != tint {
                    image.color = tint;
                }
            }
        }
    }
    if f.in_game {
        for (icon, mut image) in &mut inline_icons {
            if let Some(shown) = layout.emote_frame(icon.0, anim_tick) {
                if image.image != shown {
                    image.image = shown;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> ChatLayout {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        ChatLayout::load_geometry(&Files::scan_with_pak(&root, None))
    }

    const SMALL: Vec2 = Vec2::new(800.0, 600.0);

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn the_parts_do_not_cover_each_other_at_800x600() {
        let (l, state) = (layout(), ChatState::default());
        let p = l.parts(&state, SMALL);
        assert_eq!((p.list.x, p.list.w, p.list.h), (15.0, 280.0, 140.0));
        assert!(p.list.y + p.list.h <= p.tab_bar.y);
        assert!(p.tab_bar.y + p.tab_bar.h <= p.system_list.y + 2.0, "the ini lets them touch by 2 px");
        assert!(p.system_list.y + p.system_list.h <= p.send.y);
        // The quick slots of the bar start at 545, and `[Face]` fits between InputEdit and SendBtn.
        assert!(p.send.y + p.send.h <= 545.0 && p.input.x + p.input.w < p.face.x && p.face.x + p.face.w < p.send.x);
        assert_eq!(l.channel_colors[0].0, Color::srgb_u8(146, 255, 143)); // CH_WORLD
        assert_eq!(l.channel_colors[1].0, Color::srgb_u8(255, 255, 255)); // CH_NEARBY
        assert_eq!(l.channel_colors[2].0, Color::srgb_u8(64, 190, 255));  // CH_TEAM
        // The same distance from the bottom in a larger window.
        assert_eq!(l.parts(&state, Vec2::new(1920.0, 1080.0)).input.y, p.input.y + 480.0);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn face_picker_fits_above_input_and_expands_to_all_58_shxt_emotes() {
        let (l, mut state) = (layout(), ChatState::default());
        let compact = l.parts(&state, SMALL);
        assert_eq!(compact.face_cols, 5);
        assert_eq!(compact.face_visible, 29);
        assert!(compact.face_more.is_some() && compact.face_less.is_none());
        assert!(compact.face_picker.y + compact.face_picker.h <= compact.face.y);

        state.face_expanded = true;
        let expanded = l.parts(&state, SMALL);
        assert_eq!(expanded.face_cols, 10);
        assert_eq!(expanded.face_visible, SHXT_EMOTE_COUNT);
        assert!(expanded.face_more.is_none() && expanded.face_less.is_some());
        assert!(expanded.face_picker.x + expanded.face_picker.w <= SMALL.x);
        assert!(expanded.face_picker.y + expanded.face_picker.h <= expanded.face.y);

        // Clicking a cell hits the exact emote index, and Esc closes the popup.
        let last_cell = expanded.face_cell(SHXT_EMOTE_COUNT - 1).unwrap();
        let center = Vec2::new(last_cell.x + last_cell.w * 0.5, last_cell.y + last_cell.h * 0.5);
        assert_eq!(expanded.face_at(center), Some(SHXT_EMOTE_COUNT - 1));
        state.face_picker = true;
        assert!(state.close_popups());
        assert!(!state.face_picker);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn the_frame_grows_upwards_and_stays_in_the_window() {
        let (l, mut state) = (layout(), ChatState::default());
        let before = l.parts(&state, SMALL);
        state.height = 200.0;
        let after = l.parts(&state, SMALL);
        assert_eq!(after.list.y + after.list.h, before.list.y + before.list.h);
        assert_eq!(after.move_btn.y, before.move_btn.y);
        assert!(after.slider.bar.h == before.slider.bar.h + 60.0);
        for (moved, height) in [(Vec2::splat(-5000.0), 5000.0), (Vec2::splat(5000.0), 0.0)] {
            (state.moved, state.height) = (moved, height);
            l.clamp(&mut state, SMALL);
            let p = l.parts(&state, SMALL);
            assert!(p.size_btn.x >= 0.0 && p.top.y >= 0.0 && p.list.x + p.list.w <= 800.0, "{moved}");
            // The ini lets the last handle go 4 px over the tab bar.
            assert!(p.move_btn.y + p.move_btn.h <= p.tab_bar.y + 4.0, "{moved}");
        }
    }

    #[test]
    fn chat_tabs_filter_messages_by_group() {
        let mut state = ChatState::default();
        state.chat.lines.clear();
        state.push("world", "A", "msg_world");
        state.push("near", "B", "msg_near");
        state.push("whisper", "C", "msg_whisper");
        state.push("tong", "D", "msg_tong");

        let count = |tab: usize| {
            state.chat.filtered_len(|ch| tab_matches_channel(tab, ch))
        };
        assert_eq!(count(0), 4); // Tất cả
        assert_eq!(count(1), 1); // Mật
        assert_eq!(count(2), 0); // Phòng tán gẫu
        assert_eq!(count(3), 1); // Bang phái
        assert_eq!(count(4), 2); // Khác (Thế giới + Gần)
    }

    #[test]
    fn a_reader_who_scrolled_up_keeps_the_lines() {
        let mut log = Log::<RichLine>::default();
        let say = |log: &mut Log<RichLine>, n: usize| log.push(0, &rich_text::parse(&format!("dòng {n}"), Color::WHITE), 40);
        (0..3).for_each(|n| say(&mut log, n));
        assert!(log.row(0, 5).is_none() && log.row(4, 5).unwrap().1.text() == "dòng 2", "at the bottom");
        (3..20).for_each(|n| say(&mut log, n));
        assert_eq!(log.row(4, 5).unwrap().1.text(), "dòng 19");
        log.scroll(3, 5);
        assert_eq!(log.row(4, 5).unwrap().1.text(), "dòng 16");
        say(&mut log, 20);
        assert_eq!(log.row(4, 5).unwrap().1.text(), "dòng 16");
        log.set_top(0, 5);
        assert_eq!(log.row(0, 5).unwrap().1.text(), "dòng 0");
        (0..500).for_each(|n| say(&mut log, n));
        assert_eq!(log.lines.len(), LINES_MAX);
        assert!(log.row(0, 5).is_some());
    }

    #[test]
    fn players_cannot_colour_their_text_and_closed_channels_cannot_be_selected() {
        let mut state = ChatState::default();
        state.push("team", "A", "<color=red>x");
        let (channel, row) = state.chat.lines.back().unwrap();
        assert_eq!((*channel, row.line.text().as_str()), (2, "[Tổ đội] A: <color=red>x"));
        assert!(!row.line.has_emotes());
        for (i, channel) in CHANNELS.iter().enumerate() {
            state.channel = 0;
            select_channel(&mut state, i);
            assert_eq!(state.channel, if channel.open { i } else { 0 });
        }
    }

    #[test]
    fn player_emotes_render_for_sender_and_receiver_without_enabling_colour_tags() {
        let mut state = ChatState::default();
        state.push("all", "NguoiGui", "<color=red>Chào :) :D");
        let (ch, row) = state.chat.lines.back().unwrap();
        assert_eq!(*ch, 0);
        assert!(row.line.has_emotes());
        assert_eq!(row.line.text(), "[Thế giới] NguoiGui: <color=red>Chào  ");
        assert_eq!(row.line.emote_indices(), vec![0, 1]);
    }

    #[test]
    fn channel_filter_hides_muted_channel_and_draft_restores_on_cooldown() {
        let mut state = ChatState::default();
        assert_eq!(toggle_channel_filter(&mut state, 1), Some("chat_filter near 0".into()));
        let before = state.chat.lines.len();
        state.push("near", "B", "bi_an");
        assert_eq!(state.chat.lines.len(), before);
        assert_eq!(toggle_channel_filter(&mut state, 1), Some("chat_filter near 1".into()));
        state.push("near", "B", "hien_lai");
        assert_eq!(state.chat.lines.len(), before + 1);
        assert_eq!(state.chat.lines.back().unwrap().1.line.text(), "[Gần] B: hien_lai");

        // Whisper (4) and Tong (5) channels are open and filterable.
        assert_eq!(toggle_channel_filter(&mut state, 4), Some("chat_filter whisper 0".into()));
        assert_eq!(toggle_channel_filter(&mut state, 4), Some("chat_filter whisper 1".into()));
        assert_eq!(toggle_channel_filter(&mut state, 5), Some("chat_filter tong 0".into()));
        assert_eq!(toggle_channel_filter(&mut state, 5), Some("chat_filter tong 1".into()));

        // `/bang` toggles the guild window without interfering with `/<target> <msg>` whispers.
        let (tx, rx) = std::sync::mpsc::channel();
        state.draft = "/bang".into();
        submit_with_tx(&mut state, &tx);
        assert!(state.tong_toggle);
        assert!(state.draft.is_empty());
        assert!(rx.try_recv().is_err());

        // `/giaodich` toggles trade-open banner prompt; `/giaodich <banner>` sends `trade_open <banner>`.
        state.draft = "/giaodich".into();
        submit_with_tx(&mut state, &tx);
        assert!(state.trade_open_toggle);
        assert!(state.draft.is_empty());
        assert!(rx.try_recv().is_err());

        state.draft = "/giaodich Ban do HKMP".into();
        submit_with_tx(&mut state, &tx);
        assert!(state.draft.is_empty());
        assert_eq!(rx.try_recv().unwrap(), "trade_open Ban do HKMP");

        // Cooldown rejection restores draft; clearing after `ok say` prevents stale restores.
        state.last_sent_draft = "xin chao".into();
        state.draft.clear();
        state.restore_last_draft();
        assert_eq!(state.draft, "xin chao");
        assert!(state.typing);
        state.last_sent_draft = "da gui xong".into();
        state.draft.clear();
        state.typing = false;
        state.clear_last_draft();
        state.restore_last_draft();
        assert!(state.draft.is_empty());
        assert!(!state.typing);
    }

    #[test]
    fn muted_channel_blocks_submit_and_quick_phrase_and_keeps_draft() {
        let mut state = ChatState::default();
        state.enabled_channels[0] = false; // world muted
        state.draft = "tin chua gui".into();
        let (tx, rx) = std::sync::mpsc::channel();

        submit_with_tx(&mut state, &tx);
        assert!(rx.try_recv().is_err(), "submit must not send on muted channel");
        assert_eq!(state.draft, "tin chua gui", "draft must be preserved when channel is muted");
        assert!(!state.ensure_channel_enabled(), "quick phrases must also be blocked on muted channel");
    }

    #[test]
    fn whisper_slash_syntax_and_prefill_follow_shxt_729() {
        let mut state = ChatState::default();
        let (tx, rx) = std::sync::mpsc::channel();

        // `/huy hello huy` must send whisper and retain `/huy ` prefix (`KUiPlayerBar` 0x416898..0x4168a2).
        state.draft = "/huy hello huy".into();
        submit_with_tx(&mut state, &tx);
        assert_eq!(rx.recv().unwrap(), "say whisper huy hello huy");
        assert_eq!(state.whisper_target, "huy");
        assert_eq!(state.draft, "/huy ");

        // Cooldown rejection restores full `/huy hello huy` even while `/huy ` prefix is kept.
        state.restore_last_draft();
        assert_eq!(state.draft, "/huy hello huy");
        state.draft = "/huy ".into();

        // Submitting bare `/huy ` closes typing quietly without sending or pushing an error.
        let sys_before = state.system.lines.len();
        submit_with_tx(&mut state, &tx);
        assert!(rx.try_recv().is_err());
        assert_eq!(state.system.lines.len(), sys_before);
        assert_eq!(state.draft, "/huy ");

        // Switching to a non-whisper channel clears the bare `/huy ` prefix.
        select_channel(&mut state, 0);
        assert!(state.draft.is_empty());

        // Switching to `whisper` channel reuses `whisper_target` for plain messages.
        select_channel(&mut state, 4);
        assert_eq!(state.channel, 4);
        state.draft = "tiep tuc".into();
        submit_with_tx(&mut state, &tx);
        assert_eq!(rx.recv().unwrap(), "say whisper huy tiep tuc");

        // `prefill_whisper` (`InputNameMsg` 0x417960) replaces target while preserving message text.
        state.draft = "/huy dang go do".into();
        state.prefill_whisper("Bob");
        assert_eq!(state.draft, "/Bob dang go do");
        assert!(state.typing);

        // Outgoing & incoming whisper formatting + clickable peer extraction.
        state.push("whisper", "->Bob", "chao Bob");
        let (ch_out, row_out) = state.chat.lines.back().unwrap();
        assert_eq!(*ch_out, 4);
        assert_eq!(row_out.line.text(), "[Mật] Gửi tới Bob: chao Bob");
        assert_eq!(row_out.sender.as_deref(), Some("Bob"));

        state.push("whisper", "Alice", "chao lai");
        let (ch_in, row_in) = state.chat.lines.back().unwrap();
        assert_eq!(*ch_in, 4);
        assert_eq!(row_in.line.text(), "[Mật] Alice: chao lai");
        assert_eq!(row_in.sender.as_deref(), Some("Alice"));
    }

    #[test]
    fn filtered_scroll_clamps_to_active_tab_and_ignores_hidden_tab_pushes() {
        let mut log: Log<String> = Log::default();
        let in_tong = |ch: usize| tab_matches_channel(3, ch); // tab 3 = Bang phái (channel 5 = tong)
        for i in 0..10 {
            log.push_lines_filtered(0, [format!("world {i}")], false);
        }
        for i in 0..4 {
            log.push_lines_filtered(5, [format!("tong {i}")], true);
        }
        assert_eq!(log.filtered_len(in_tong), 4);
        assert_eq!(log.max_top_filtered(2, in_tab_tong()), 2);

        log.scroll_filtered(10, 2, in_tong);
        assert_eq!(log.back, 2, "scroll must clamp to filtered max_top");
        assert_eq!(log.top_filtered(2, in_tong), 0);

        // New message on a hidden channel must NOT shift scroll position in the current tab.
        log.push_lines_filtered(0, ["world hidden".into()], false);
        assert_eq!(log.back, 2);

        // New message on the visible channel shifts `back` so the reader stays on the same lines.
        log.push_lines_filtered(5, ["tong 4".into()], true);
        assert_eq!(log.back, 3);
        assert_eq!(log.top_filtered(2, in_tong), 0);

        fn in_tab_tong() -> impl Fn(usize) -> bool {
            |ch| tab_matches_channel(3, ch)
        }
    }

    #[test]
    fn picking_emote_appends_shortcut_to_draft_and_respects_max_len() {
        let mut state = ChatState::default();
        assert!(state.insert_emote(":)"));
        assert!(state.typing);
        assert_eq!(state.draft, ":)");
        state.draft = "a".repeat(DRAFT_MAX - 1);
        assert!(!state.insert_emote(":)"));
        assert_eq!(state.draft.len(), DRAFT_MAX - 1);
    }

    #[test]
    fn alt_digits_trigger_quick_phrases_on_active_channel_without_drinking_potions() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::AltLeft);
        keys.press(KeyCode::Digit5);
        assert_eq!(pressed_quick_phrase(&keys), Some(5));
        assert_eq!(crate::hud_ui::pressed_quick_slot(&keys), None);

        let mut state = ChatState::default();
        select_channel(&mut state, 2); // team
        let phrases = crate::chat_emotes::default_quick_phrases();
        let cmd = quick_phrase_command(&state, &phrases, 5).unwrap();
        assert_eq!(cmd, format!("say team {}", phrases[5]));
    }

    #[test]
    fn the_input_shows_the_end_of_a_long_draft() {
        let state = ChatState { draft: "một hai ba".into(), ..default() };
        assert_eq!(state.draft_tail(6), "hai ba");
        assert_eq!(state.draft_tail(50), "một hai ba");
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn whisper_msnroom_colors_distinguish_self_yellow_and_peer_pink_754() {
        let l = layout();
        // Exact SHXT 2006 `[MSNRoom]` values in `tieu_tuc_tap_hop_dien_ban_ta.ini` (`0x4363b0..0x436488`).
        assert_eq!(
            l.row_colors(4, WhisperTone::SelfSent),
            (Color::srgb_u8(255, 226, 168), Color::srgb_u8(204, 88, 0))
        );
        assert_eq!(
            l.row_colors(4, WhisperTone::FriendRecv),
            (Color::srgb_u8(255, 202, 255), Color::srgb_u8(167, 0, 146))
        );
        assert_eq!(
            l.row_colors(4, WhisperTone::StrangerRecv),
            (Color::srgb_u8(252, 151, 255), Color::srgb_u8(80, 17, 117))
        );

        let mut chat = ChatState::default();
        chat.chat.lines.clear();
        chat.push_with_friend("whisper", "->Bob", "Chao Bob", true);
        chat.push_with_friend("whisper", "Bob", "Chao lai", true);
        chat.push_with_friend("whisper", "NguoiLa", "Alo", false);
        assert_eq!(chat.chat.lines[0].1.whisper_tone, WhisperTone::SelfSent);
        assert_eq!(chat.chat.lines[1].1.whisper_tone, WhisperTone::FriendRecv);
        assert_eq!(chat.chat.lines[2].1.whisper_tone, WhisperTone::StrangerRecv);
    }
}

#[cfg(test)]
mod nearby_menu_tests {
    use super::*;
    #[test]
    fn nearby_menu_opens_window_and_requests_snapshot_without_changing_channel() {
        let mut chat = ChatState::default();
        chat.channel = 1;
        let mut team = crate::team_ui::TeamState::default();
        team.panel_open = true;
        team.nearby_scroll = 5;
        assert_eq!(select_menu(&mut chat, &mut team, CHANNELS.len()), Some("team_nearby"));
        assert!(team.nearby_open && !team.panel_open);
        assert_eq!(team.nearby_scroll, 0);
        assert_eq!(chat.channel, 1);
        assert_eq!(select_menu(&mut chat, &mut team, 0), None);
        assert_eq!(chat.channel, 0);
    }
}

#[cfg(test)]
mod item_link_draft_tests {
    use super::*;

    #[test]
    fn chat_popups_suppress_link_hover() {
        let mut chat = ChatState::default();
        assert!(!chat.link_popup_open());
        chat.menu = true;
        assert!(chat.link_popup_open());
        chat.menu = false;
        chat.face_picker = true;
        assert!(chat.link_popup_open());
    }

    #[test]
    fn rejected_link_restores_original_item_mapping() {
        let mut chat = ChatState::default();
        let first = crate::inv_ui::ClientItem { uid: 42, name: "Kiếm".into(), ..default() };
        let second = crate::inv_ui::ClientItem { uid: 99, name: "Đao".into(), ..default() };
        chat.insert_item(&first);
        chat.last_sent_draft = std::mem::take(&mut chat.draft);
        chat.last_sent_items = chat.draft_items.clone();
        chat.insert_item(&second);
        chat.draft.clear();
        chat.restore_last_draft();
        let (wire, linked) = chat.wire_draft(&chat.draft);
        assert!(linked);
        assert_eq!(jx_data::chat_link::split_draft(&wire).unwrap()[0].1, Some(42));
    }

    #[test]
    fn inserting_and_removing_items_keeps_text_separate_from_ids() {
        let mut chat = ChatState::default();
        chat.draft.push_str("Xem [giả] ");
        let item = crate::inv_ui::ClientItem { uid: 42, name: "Kiếm".into(), ..default() };
        chat.insert_item(&item);
        assert!(chat.typing);
        assert_eq!(chat.draft_tail(100), "Xem [giả] [Kiếm]");
        let (wire, linked) = chat.wire_draft(&chat.draft);
        assert!(linked);
        assert_eq!(jx_data::chat_link::split_draft(&wire).unwrap(),
            vec![("Xem [giả] ".into(), Some(42)), ("".into(), None)]);
        chat.draft.pop();
        assert!(!chat.wire_draft(&chat.draft).1);
        for _ in 0..20 { chat.insert_item(&item); }
        assert_eq!(chat.draft.chars().filter(|c| (0xe000..=0xe00f).contains(&(*c as u32))).count(), 16);
        assert!(chat.draft_tail(3).chars().count() <= 3);
    }

    #[test]
    fn sending_more_than_16_text_prefixed_links_clears_draft_items_and_supports_whisper() {
        let mut chat = ChatState::default();
        let (tx, rx) = std::sync::mpsc::channel();
        for uid in 1..=20u32 {
            chat.draft = format!("bán {uid} ");
            chat.insert_item(&crate::inv_ui::ClientItem { uid, name: format!("Đồ {uid}"), ..default() });
            submit_with_tx(&mut chat, &tx);
            let sent = rx.try_recv().unwrap();
            assert!(sent.starts_with("saylinks world "), "sent={sent}");
            let parts = jx_data::chat_link::split_draft(sent.strip_prefix("saylinks world ").unwrap()).unwrap();
            assert_eq!(parts[0].1, Some(uid), "must still insert link #{uid} after previous sends");
        }
        // Whisper slash with linked item keeps `/Bob ` prefix and sends `saylinks whisper Bob ...`.
        chat.draft = "/Bob xem ".into();
        chat.insert_item(&crate::inv_ui::ClientItem { uid: 77, name: "Kiếm".into(), ..default() });
        submit_with_tx(&mut chat, &tx);
        let sent = rx.try_recv().unwrap();
        assert!(sent.starts_with("saylinks whisper Bob "), "sent={sent}");
        assert_eq!(chat.draft, "/Bob ");
        chat.restore_last_draft();
        assert!(chat.draft.starts_with("/Bob xem "));
        let (_, body) = parse_whisper_slash(&chat.draft).unwrap();
        let (wire, linked) = chat.wire_draft(&body);
        assert!(linked);
        assert_eq!(jx_data::chat_link::split_draft(&wire).unwrap()[0].1, Some(77));
    }

    #[test]
    fn channel_colors_support_both_ch_and_shxt_2006_ini_sections() {
        let ch_ini = Ini::from_text(
            "[CH_WORLD]\nTextColor=146,255,143\nTextBorderColor=0,45,0\n\
             [CH_NEARBY]\nTextColor=255,255,255\nTextBorderColor=49,21,0\n\
             [CH_TEAM]\nTextColor=64,190,255\nTextBorderColor=11,0,134\n\
             [CH_FACTION]\nTextColor=255,244,0\nTextBorderColor=73,0,0\n\
             [CH_TONG]\nTextColor=255,244,0\nTextBorderColor=73,0,0\n",
        );
        let shxt_ini = Ini::from_text(
            "[世界]\nTextColor=146,255,143\nTextBorderColor=0,45,0\n\
             [附近玩家]\nTextColor=255,255,255\nTextBorderColor=49,21,0\n\
             [队伍]\nTextColor=64,190,255\nTextBorderColor=11,0,134\n\
             [同门]\nTextColor=255,244,0\nTextBorderColor=73,0,0\n\
             [同帮]\nTextColor=255,244,0\nTextBorderColor=73,0,0\n",
        );
        for pad in [&ch_ini, &shxt_ini] {
            assert_eq!(
                channel_colors_from_ini(pad, &CHANNELS[0]),
                (Color::srgb_u8(146, 255, 143), Color::srgb_u8(0, 45, 0))
            );
            assert_eq!(
                channel_colors_from_ini(pad, &CHANNELS[1]),
                (Color::srgb_u8(255, 255, 255), Color::srgb_u8(49, 21, 0))
            );
            assert_eq!(
                channel_colors_from_ini(pad, &CHANNELS[2]),
                (Color::srgb_u8(64, 190, 255), Color::srgb_u8(11, 0, 134))
            );
            assert_eq!(
                channel_colors_from_ini(pad, &CHANNELS[3]),
                (Color::srgb_u8(255, 244, 0), Color::srgb_u8(73, 0, 0))
            );
            assert_eq!(
                channel_colors_from_ini(pad, &CHANNELS[5]),
                (Color::srgb_u8(255, 244, 0), Color::srgb_u8(73, 0, 0))
            );
        }
    }

    #[test]
    fn routes_sysroom_and_ch_system_per_shxt_rules() {
        // SysRoom: cảnh báo / nhiệm vụ / kỹ năng / Địa Đồ chí cá nhân, sự kiện / bảo trì / xổ số toàn server.
        for sys in [
            "Công bố: Bạn nhận được một tấm Địa Đồ chí! Hiện tại bạn có tổng cộng 3 tấm.",
            "Công bố: Bạn nhận được một mảnh bản đồ Sơn Hà Xã Tắc!",
            "Bảo trì máy chủ sau 5 phút.",
            "Sự kiện Hoa Đăng đã bắt đầu!",
            "Kết quả xổ số hôm nay: 12345.",
            "Kỹ năng đang hồi chiêu.",
            "Nhiệm vụ Dã Tẩu đã cập nhật.",
            "Bạn cần có Thần Hành Phù trong hành trang để dịch chuyển!",
            "Không thể sử dụng Thổ Địa Phù ngoài khu vực chiến đấu!",
            "Chào mừng đến với Võ Lâm Truyền Kỳ!",
        ] {
            assert!(!is_ch_system_notice(sys), "expected SysRoom for: {sys}");
        }

        // CH_SYSTEM: 14 nhóm chuẩn SHXT.
        for ch in [
            "Bạn nhận được <color=green>650 <color>điểm kinh nghiệm",
            "Bạn tổn thất <color=green>120 <color>điểm kinh nghiệm",
            "Bạn nhận được <color=yellow>500 <color>lượng bạc",
            "Bạn nhận được một cái <color=blue>Kim Sáng Dược<color>",
            "Đẳng cấp đạt 10 cấp",
            "Bạn có 5 điểm tiềm năng",
            "Bạn có 1 điểm kỹ năng",
            "Giao dịch thành công!",
            "[An] đã gia nhập đội ngũ.",
            "Hành trang đã đầy, không đủ chỗ trống!",
            "Điểm PK hiện tại của bạn là 1.",
            "Bạn đã rời khỏi bang hội.",
            "Đã gán phím [1] cho Thần Hành Phù.",
            "Không thể thi triển khi đang cưỡi ngựa!",
            "Bạn đang tắt nhận kênh Mật!",
            "Bạn đã trọng thương, bấm để về thành hồi sinh.",
        ] {
            assert!(is_ch_system_notice(ch), "expected CH_SYSTEM for: {ch}");
        }

        let mut chat = ChatState::welcome("VLTK");
        let sys_box_before = chat.system.lines.len();
        let top_box_before = chat.chat.lines.len();
        // EXP belongs to the LOWER box (`self.system`, below tabs, with red `!` icon).
        chat.push_sys("Bạn nhận được <color=green>100 <color>điểm kinh nghiệm");
        assert!(chat.system.lines.len() > sys_box_before, "EXP must appear in lower box");
        assert_eq!(chat.chat.lines.len(), top_box_before, "EXP must not appear in upper box");
        // Maintenance belongs to the UPPER box (`self.chat`, above tabs, red `!` icon + `Công bố: `).
        chat.push_sys("Bảo trì máy chủ sau 5 phút.");
        assert!(chat.chat.lines.len() > top_box_before, "maintenance must appear in upper box");
        assert!(chat.chat.lines.back().is_some_and(|(_, r)| r.is_sys && r.prefix_cols == 1));
        assert_eq!(chat.last_sys_text().as_deref(), Some("Công bố: Bảo trì máy chủ sau 5 phút."));
        // Forced upper-box push for `news` bypasses CH_SYSTEM heuristic even if text mentions "đánh bại".
        let before_news = chat.chat.lines.len();
        chat.push_sys_room_only("Đại hiệp A đã đánh bại Boss B!");
        assert!(chat.chat.lines.len() > before_news);
        assert_eq!(chat.last_sys_text().as_deref(), Some("Công bố: Đại hiệp A đã đánh bại Boss B!"));
        // Avoid double "Công bố:" prefix if already present.
        chat.push_sys_room_only("Công bố: Đã có sẵn tiền tố.");
        assert_eq!(chat.last_sys_text().as_deref(), Some("Công bố: Đã có sẵn tiền tố."));
    }
}
