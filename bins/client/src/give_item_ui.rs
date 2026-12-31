//! SHXT Give Item window (`KUiGive`, `Ui/ui3/UiGive.ini`) used for Dã Tẩu item submission.
//!
//! Opens side-by-side with the Inventory (`F4`) bag when the server sends
//! `give_item_ui <title>|<prompt>|<cb>|datau`. Players drag items (or right-click items
//! in the bag) into the 6×4 grid and press `Xác định` (`dlg_give <uid1> ...`) or
//! `Hủy bỏ` / `Esc` (`dlg_give_cancel`).

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::bag_layout::{CELL, SCALE};
use crate::bitmap_font::{Align, BitmapText, UiFont};
use crate::files::Files;
use crate::hud_ui::{InGameUiState, PlayerStats};
use crate::inv_ui::{ClientItem, HeldItem, HeldOrigin, InventoryState};
use crate::item_face::{item_back, item_glow, spawn_item_back, spawn_item_ring, ItemFace, GRID_INSET};
use crate::item_hover::{CELL_MOUSE_OVER, CELL_PUT_DOWN, CELL_REFUSED};
use crate::ui::{load_spr_frame, Ini, Rect4};
use crate::ui_kit::{
    hit_test_opt, scaled_node, set_node_visible, sync_window_node, wheel_line_delta, ItemIconCache,
    ScrollListState, SprButtonFrames, UiWindow,
};
use crate::ui_manager::{UiLayer, UiLayoutMetrics, UiPointerState, UiSurface, UiSurfaceKind, INV_PANEL_W, PANEL_GAP};
use crate::{Form, Net};

pub const GIVE_COLS: usize = 6;
pub const GIVE_ROWS: usize = 4;
pub const GIVE_SLOTS: usize = GIVE_COLS * GIVE_ROWS;
pub const GIVE_MAIN_W: f32 = 214.0;
pub const GIVE_MAIN_H: f32 = 367.0;
pub const GIVE_PANEL_SIZE: Vec2 = Vec2::new(GIVE_MAIN_W * SCALE, GIVE_MAIN_H * SCALE);

const SPR_MAIN: &str = r"\Spr\Ui3\cap_du_gioi_dien\cap_du.spr";
const SPR_OK: &str = r"\Spr\Ui3\cap_du_gioi_dien\xac_dinh.spr";
const SPR_CANCEL: &str = r"\Spr\Ui3\cap_du_gioi_dien\thu_tieu.spr";
const SPR_THUMB: &str = r"\Spr\Ui3\cap_du_gioi_dien\du_tieu.spr";

const DEFAULT_TITLE_RECT: Rect4 = Rect4 { x: 0.0, y: 73.0, w: 210.0, h: 17.0 };
const DEFAULT_GRID_RECT: Rect4 = Rect4 { x: 23.0, y: 191.0, w: 168.0, h: 112.0 };
const DEFAULT_LIST_RECT: Rect4 = Rect4 { x: 13.0, y: 96.0, w: 188.0, h: 86.0 };
const DEFAULT_SCROLL_RECT: Rect4 = Rect4 { x: 199.0, y: 94.0, w: 7.0, h: 86.0 };
const DEFAULT_OK_RECT: Rect4 = Rect4 { x: 7.0, y: 307.0, w: 100.0, h: 28.0 };
const DEFAULT_CANCEL_RECT: Rect4 = Rect4 { x: 107.0, y: 307.0, w: 100.0, h: 28.0 };

const COLOR_TITLE: Color = Color::srgb_u8(255, 253, 122);
const COLOR_CONTENT: Color = Color::srgb_u8(255, 217, 78);
const CONTENT_LINE_H: f32 = 14.0;
const CONTENT_VISIBLE_ROWS: usize = 6;

/// One item currently placed in the 6×4 Give grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedGiveItem {
    pub uid: u32,
    pub col: u8,
    pub row: u8,
    pub w: u8,
    pub h: u8,
}

#[derive(Resource, Debug)]
pub struct GiveItemState {
    pub open: bool,
    pub title: String,
    pub prompt: String,
    pub prompt_lines: Vec<String>,
    pub scroll: ScrollListState,
    pub placed: Vec<PlacedGiveItem>,
    pub hovered_uid: Option<u32>,
    pub hovered_cell: Option<(u8, u8)>,
    hovered_btn: Option<GiveBtn>,
    pressed_btn: Option<GiveBtn>,
    pub pending_submit: Option<Vec<u32>>,
    pub pending_cancel: bool,
}

impl Default for GiveItemState {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            prompt: String::new(),
            prompt_lines: Vec::new(),
            scroll: ScrollListState::new(CONTENT_VISIBLE_ROWS),
            placed: Vec::new(),
            hovered_uid: None,
            hovered_cell: None,
            hovered_btn: None,
            pressed_btn: None,
            pending_submit: None,
            pending_cancel: false,
        }
    }
}

impl GiveItemState {
    pub fn open_datau(&mut self, title: impl Into<String>, prompt: impl Into<String>) {
        let title = title.into();
        let prompt = prompt.into();
        let cols = (DEFAULT_LIST_RECT.w / 6.0) as usize;
        let prompt_lines = crate::bitmap_font::wrap_words(&prompt, cols.max(12));
        self.scroll = ScrollListState::new(CONTENT_VISIBLE_ROWS);
        self.scroll.set_total(prompt_lines.len());
        self.title = if title.trim().is_empty() { "Giao vật phẩm nhiệm vụ".into() } else { title };
        self.prompt = prompt;
        self.prompt_lines = prompt_lines;
        self.placed.clear();
        self.hovered_uid = None;
        self.hovered_cell = None;
        self.hovered_btn = None;
        self.pressed_btn = None;
        self.pending_submit = None;
        self.pending_cancel = false;
        self.open = true;
    }

    pub fn close_clear(&mut self) {
        self.open = false;
        self.placed.clear();
        self.hovered_uid = None;
        self.hovered_cell = None;
        self.hovered_btn = None;
        self.pressed_btn = None;
    }

    pub fn contains_uid(&self, uid: u32) -> bool {
        self.placed.iter().any(|p| p.uid == uid)
    }

    pub fn can_place(&self, col: usize, row: usize, w: usize, h: usize, ignore_uid: Option<u32>) -> bool {
        let w = w.max(1);
        let h = h.max(1);
        if col + w > GIVE_COLS || row + h > GIVE_ROWS {
            return false;
        }
        !self.placed.iter().any(|p| {
            if Some(p.uid) == ignore_uid {
                return false;
            }
            let (px, py, pw, ph) = (p.col as usize, p.row as usize, p.w.max(1) as usize, p.h.max(1) as usize);
            col < px + pw && col + w > px && row < py + ph && row + h > py
        })
    }

    pub fn first_free_slot(&self, w: usize, h: usize) -> Option<(u8, u8)> {
        let w = w.max(1);
        let h = h.max(1);
        for row in 0..=GIVE_ROWS.saturating_sub(h) {
            for col in 0..=GIVE_COLS.saturating_sub(w) {
                if self.can_place(col, row, w, h, None) {
                    return Some((col as u8, row as u8));
                }
            }
        }
        None
    }

    pub fn place_item(&mut self, item: &ClientItem, col: u8, row: u8) -> bool {
        let w = item.width.clamp(1, GIVE_COLS as u8) as usize;
        let h = item.height.clamp(1, GIVE_ROWS as u8) as usize;
        if !self.can_place(col as usize, row as usize, w, h, Some(item.uid)) {
            return false;
        }
        self.placed.retain(|p| p.uid != item.uid);
        self.placed.push(PlacedGiveItem { uid: item.uid, col, row, w: w as u8, h: h as u8 });
        true
    }

    pub fn try_add_auto(&mut self, item: &ClientItem) -> bool {
        if self.contains_uid(item.uid) {
            return false;
        }
        let Some((col, row)) = self.first_free_slot(item.width as usize, item.height as usize) else {
            return false;
        };
        self.place_item(item, col, row)
    }

    pub fn remove_uid(&mut self, uid: u32) -> bool {
        let before = self.placed.len();
        self.placed.retain(|p| p.uid != uid);
        self.placed.len() != before
    }

    pub fn submit(&mut self) -> Vec<u32> {
        let uids: Vec<u32> = self.placed.iter().map(|p| p.uid).collect();
        self.close_clear();
        self.pending_submit = Some(uids.clone());
        uids
    }

    pub fn cancel(&mut self) {
        self.close_clear();
        self.pending_cancel = true;
    }

    pub fn retain_existing_bag_items(&mut self, bag: &[ClientItem]) {
        self.placed.retain(|p| bag.iter().any(|it| it.uid == p.uid));
    }

    pub fn hovered_item<'a>(&self, bag: &'a [ClientItem]) -> Option<&'a ClientItem> {
        let uid = self.hovered_uid?;
        bag.iter().find(|it| it.uid == uid)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiveBtn {
    Ok,
    Cancel,
}

#[derive(Resource, Clone, Debug)]
pub struct GiveItemLayout {
    pub main: Rect4,
    pub title: Rect4,
    pub grid: Rect4,
    pub list: Rect4,
    pub scroll: Rect4,
    pub slide_begin: f32,
    pub slide_end: f32,
    pub ok_rect: Rect4,
    pub cancel_rect: Rect4,
}

impl Default for GiveItemLayout {
    fn default() -> Self {
        Self {
            main: Rect4 { x: 294.0, y: 116.0, w: GIVE_MAIN_W, h: GIVE_MAIN_H },
            title: DEFAULT_TITLE_RECT,
            grid: DEFAULT_GRID_RECT,
            list: DEFAULT_LIST_RECT,
            scroll: DEFAULT_SCROLL_RECT,
            slide_begin: 3.0,
            slide_end: 83.0,
            ok_rect: DEFAULT_OK_RECT,
            cancel_rect: DEFAULT_CANCEL_RECT,
        }
    }
}

impl GiveItemLayout {
    pub fn load(files: &Files) -> Self {
        let ini = Ini::load(files, "UiGive");
        let rect_or = |sec: &str, def: Rect4| {
            ini.find(sec)
                .map(|s| s.rect())
                .filter(|r| r.w > 0.0 && r.h > 0.0)
                .unwrap_or(def)
        };
        let main = rect_or("Main", Self::default().main);
        let ok_raw = rect_or("Assemble", DEFAULT_OK_RECT);
        let cancel_raw = rect_or("Close", DEFAULT_CANCEL_RECT);
        // The extracted `.spr` frames for `Assemble` and `Close` are 100×28 and sit flush
        // at x=7 and x=107 inside the 214px frame; keep button hitboxes at least 100×28 when wide enough.
        let ok_rect = Rect4 { w: ok_raw.w.max(100.0), h: ok_raw.h.max(28.0), ..ok_raw };
        let cancel_rect = Rect4 { w: cancel_raw.w.max(100.0), h: cancel_raw.h.max(28.0), ..cancel_raw };
        let scroll = rect_or("ContentScroll", DEFAULT_SCROLL_RECT);
        let slide_begin = ini.find("ContentScroll").and_then(|s| s.num("SlideBegin")).unwrap_or(3.0);
        let slide_end = ini.find("ContentScroll").and_then(|s| s.num("SlideEnd")).unwrap_or(83.0);
        Self {
            main,
            title: rect_or("Title", DEFAULT_TITLE_RECT),
            grid: rect_or("Items", DEFAULT_GRID_RECT),
            list: rect_or("ContentList", DEFAULT_LIST_RECT),
            scroll,
            slide_begin,
            slide_end,
            ok_rect,
            cancel_rect,
        }
    }
}

pub fn give_item_is_bare_at(p_logical: Vec2) -> bool {
    let p = p_logical / SCALE;
    if p.x < 0.0 || p.y < 0.0 || p.x >= GIVE_MAIN_W || p.y >= GIVE_MAIN_H {
        return false;
    }
    let inside = |r: Rect4| p.x >= r.x && p.x < r.x + r.w && p.y >= r.y && p.y < r.y + r.h;
    !(inside(DEFAULT_GRID_RECT)
        || inside(DEFAULT_LIST_RECT)
        || inside(DEFAULT_SCROLL_RECT)
        || inside(DEFAULT_OK_RECT)
        || inside(DEFAULT_CANCEL_RECT))
}

#[derive(Component)]
pub struct GiveItemPanelRoot;

#[derive(Component)]
pub struct GiveTitleText;

#[derive(Component)]
pub struct GiveContentLine(usize);

#[derive(Component)]
pub struct GiveScrollThumb;

#[derive(Component)]
pub struct GiveGridCell(u8, u8);

#[derive(Component)]
pub struct GiveGridTile(usize);

#[derive(Component)]
pub struct GiveGridIcon(usize);

#[derive(Component)]
pub struct GiveGridCount(usize);

#[derive(Component)]
pub struct GiveActionBtn {
    kind: GiveBtn,
    frames: Option<SprButtonFrames>,
}

pub fn setup_give_item_ui(
    commands: &mut Commands,
    files: &Files,
    images: &mut Assets<Image>,
) {
    let gl = GiveItemLayout::load(files);
    let bg = load_spr_frame(files, images, SPR_MAIN, 0);
    let ok_frames = SprButtonFrames::from_spr(files, images, SPR_OK, 0, 1, 2, None);
    let cancel_frames = SprButtonFrames::from_spr(files, images, SPR_CANCEL, 0, 1, 2, None);
    let thumb = load_spr_frame(files, images, SPR_THUMB, 0);
    let rect_node = |r: Rect4| scaled_node((r.x, r.y, r.w, r.h), SCALE);

    let mut root = commands.spawn((
        GiveItemPanelRoot,
        UiWindow::new("give_item", UiSurfaceKind::GiveItemPanel, UiLayer::DOCK_LEFT),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(gl.main.x),
            top: Val::Px(gl.main.y),
            width: Val::Px(gl.main.w * SCALE),
            height: Val::Px(gl.main.h * SCALE),
            display: Display::None,
            ..default()
        },
        GlobalZIndex(UiLayer::DOCK_LEFT),
        UiSurface::new(UiSurfaceKind::GiveItemPanel, UiLayer::DOCK_LEFT),
    ));
    if let Some(bg_h) = bg {
        root.insert(ImageNode::new(bg_h));
    } else {
        root.insert((
            BackgroundColor(Color::srgba(0.11, 0.10, 0.08, 0.96)),
            BorderColor::all(Color::srgb_u8(168, 138, 78)),
        ));
    }

    root.with_children(|panel| {
        // Title bar
        panel.spawn((
            GiveTitleText,
            Node {
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..rect_node(gl.title)
            },
            BitmapText {
                align: Align::Center,
                ..BitmapText::label("Giao vật phẩm nhiệm vụ", UiFont::XS_F32 * SCALE, COLOR_TITLE)
            },
        ));

        // Scrollable prompt text box
        for row in 0..CONTENT_VISIBLE_ROWS {
            let line_r = Rect4 {
                x: gl.list.x,
                y: gl.list.y + row as f32 * CONTENT_LINE_H,
                w: gl.list.w,
                h: CONTENT_LINE_H,
            };
            panel.spawn((
                GiveContentLine(row),
                rect_node(line_r),
                BitmapText::label("", UiFont::XS_F32 * SCALE, COLOR_CONTENT),
            ));
        }

        // Scrollbar thumb
        let mut thumb_node = panel.spawn((
            GiveScrollThumb,
            scaled_node((gl.scroll.x + 1.0, gl.scroll.y + gl.slide_begin, 4.0, 10.0), SCALE),
        ));
        if let Some(th) = thumb {
            thumb_node.insert(ImageNode::new(th));
        } else {
            thumb_node.insert(BackgroundColor(Color::srgb_u8(186, 149, 86)));
        }

        // 6×4 item grid cells (hover & placement preview)
        for gy in 0..GIVE_ROWS {
            for gx in 0..GIVE_COLS {
                panel.spawn((
                    GiveGridCell(gx as u8, gy as u8),
                    scaled_node(
                        (
                            gl.grid.x + gx as f32 * CELL + GRID_INSET,
                            gl.grid.y + gy as f32 * CELL + GRID_INSET,
                            CELL - GRID_INSET * 2.0,
                            CELL - GRID_INSET * 2.0,
                        ),
                        SCALE,
                    ),
                    BackgroundColor(Color::NONE),
                ));
            }
        }

        // Pooled placed item tiles (up to 24 1×1 items)
        for i in 0..GIVE_SLOTS {
            panel
                .spawn((
                    GiveGridTile(i),
                    Node {
                        position_type: PositionType::Absolute,
                        display: Display::None,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    ItemFace::default(),
                ))
                .with_children(|tile| {
                    spawn_item_back(tile, GRID_INSET);
                    tile.spawn((
                        GiveGridIcon(i),
                        Node { width: Val::Px(24.0 * SCALE), height: Val::Px(24.0 * SCALE), ..default() },
                        ImageNode::default(),
                        Visibility::Hidden,
                    ));
                    spawn_item_ring(tile, GRID_INSET);
                    tile.spawn((
                        GiveGridCount(i),
                        Node {
                            position_type: PositionType::Absolute,
                            right: Val::Px(2.0),
                            bottom: Val::Px(1.0),
                            ..default()
                        },
                        BitmapText::label("", 9.0 * SCALE, Color::WHITE),
                        Visibility::Hidden,
                    ));
                });
        }

        // Action buttons: Xác định / Hủy bỏ
        for (kind, rect, frames, fallback_label) in [
            (GiveBtn::Ok, gl.ok_rect, ok_frames, "Xác định"),
            (GiveBtn::Cancel, gl.cancel_rect, cancel_frames, "Hủy bỏ"),
        ] {
            let mut btn = panel.spawn((
                GiveActionBtn { kind, frames: frames.clone() },
                Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..rect_node(rect)
                },
            ));
            if let Some(ref f) = frames {
                btn.insert(ImageNode::new(f.up.clone()));
            } else {
                btn.insert((
                    BackgroundColor(Color::srgb_u8(62, 50, 34)),
                    BorderColor::all(Color::srgb_u8(186, 149, 86)),
                ));
                btn.with_children(|b| {
                    b.spawn(BitmapText {
                        align: Align::Center,
                        ..BitmapText::label(fallback_label, UiFont::XS_F32 * SCALE, Color::WHITE)
                    });
                });
            }
        }
    });

    commands.insert_resource(gl);
}

pub fn update_give_item_ui(
    f: Res<Form>,
    audio: Res<Audio>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut give: ResMut<GiveItemState>,
    mut inv: ResMut<InventoryState>,
    mut ui_pointer: ResMut<UiPointerState>,
    cells: Query<(&GiveGridCell, &ComputedNode, &UiGlobalTransform)>,
    tiles: Query<(&GiveGridTile, &ComputedNode, &UiGlobalTransform)>,
    btns: Query<(&GiveActionBtn, &ComputedNode, &UiGlobalTransform)>,
) {
    if !f.in_game || !give.open {
        give.hovered_uid = None;
        give.hovered_cell = None;
        give.hovered_btn = None;
        give.pressed_btn = None;
        return;
    }
    give.retain_existing_bag_items(&inv.bag);

    let on_give = ui_pointer.allows(UiSurfaceKind::GiveItemPanel);
    if !on_give {
        give.hovered_uid = None;
        give.hovered_cell = None;
        give.hovered_btn = None;
        if mouse.just_released(MouseButton::Left) {
            give.pressed_btn = None;
        }
        return;
    }

    let delta = wheel_line_delta(&mut wheel);
    if delta != 0.0 {
        let dir = if delta > 0.0 { -1 } else { 1 };
        give.scroll.scroll_by(dir);
    }

    give.hovered_btn = btns
        .iter()
        .find(|(_, cn, tf)| hit_test_opt(ui_pointer.cursor_phys, cn, tf))
        .map(|(b, _, _)| b.kind);
    give.hovered_cell = cells
        .iter()
        .find(|(_, cn, tf)| hit_test_opt(ui_pointer.cursor_phys, cn, tf))
        .map(|(c, _, _)| (c.0, c.1));
    give.hovered_uid = tiles
        .iter()
        .find(|(_, cn, tf)| hit_test_opt(ui_pointer.cursor_phys, cn, tf))
        .and_then(|(t, _, _)| give.placed.get(t.0).map(|p| p.uid));

    if mouse.just_pressed(MouseButton::Left) && give.hovered_btn.is_some() {
        give.pressed_btn = give.hovered_btn;
        ui_pointer.consume_left();
        return;
    }

    if mouse.just_released(MouseButton::Left) && !ui_pointer.left_consumed {
        if let Some(btn) = give.pressed_btn.take().filter(|&b| give.hovered_btn == Some(b)) {
            ui_pointer.consume_left();
            audio.play_ui(UiSound::WndOpenClose);
            match btn {
                GiveBtn::Ok => {
                    give.submit();
                }
                GiveBtn::Cancel => {
                    give.cancel();
                }
            }
            return;
        }

        if let Some(held) = inv.held {
            if let Some((col, row)) = give.hovered_cell {
                let placed = inv
                    .bag
                    .iter()
                    .find(|it| it.uid == held.uid)
                    .is_some_and(|it| give.place_item(it, col, row));
                if placed {
                    inv.held = None;
                    audio.play_ui(UiSound::PickPutItem);
                }
                ui_pointer.consume_left();
            } else if held.origin == HeldOrigin::GiveItem {
                // Clicking empty non-grid space returns item to bag.
                give.remove_uid(held.uid);
                inv.held = None;
                ui_pointer.consume_left();
                audio.play_ui(UiSound::PickPutItem);
            }
        } else if let Some(uid) = give.hovered_uid {
            inv.held = Some(HeldItem { origin: HeldOrigin::GiveItem, uid });
            ui_pointer.consume_left();
            audio.play_ui(UiSound::PickPutItem);
        }
    }

    if mouse.just_released(MouseButton::Right) && !ui_pointer.right_consumed {
        if let Some(held) = inv.held {
            if held.origin == HeldOrigin::GiveItem {
                give.remove_uid(held.uid);
            }
            inv.held = None;
            ui_pointer.consume_right();
            audio.play_ui(UiSound::PickPutItem);
        } else if let Some(uid) = give.hovered_uid {
            give.remove_uid(uid);
            ui_pointer.consume_right();
            audio.play_ui(UiSound::PickPutItem);
        }
    }
}

pub fn handle_give_item_closed(
    mut closed: MessageReader<crate::ui_kit::UiWindowClosed>,
    mut give: ResMut<GiveItemState>,
) {
    for ev in closed.read() {
        if ev.id == "give_item" && give.open {
            give.cancel();
        }
    }
}

/// Sends queued `dlg_give` / `dlg_give_cancel` commands to the server.
pub fn flush_give_item_net(net: Res<Net>, mut give: ResMut<GiveItemState>) {
    if let Some(uids) = give.pending_submit.take() {
        let mut cmd = String::from("dlg_give");
        for uid in uids {
            cmd.push(' ');
            cmd.push_str(&uid.to_string());
        }
        let _ = net.tx.send(cmd);
    }
    if std::mem::take(&mut give.pending_cancel) {
        let _ = net.tx.send("dlg_give_cancel".into());
    }
}

/// Default top-left position for the Give window immediately to the left of the right-docked bag.
pub fn default_give_pos(layout: &UiLayoutMetrics) -> Vec2 {
    let bag_left = layout.win_w - layout.right_dock_right - INV_PANEL_W;
    let x = (bag_left - GIVE_PANEL_SIZE.x - PANEL_GAP).max(8.0).floor();
    let y = layout.right_dock_top.floor();
    Vec2::new(x, y)
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct GiveSyncRes<'w> {
    f: Res<'w, Form>,
    give: Res<'w, GiveItemState>,
    gl: Res<'w, GiveItemLayout>,
    layout: Res<'w, UiLayoutMetrics>,
    inv: Res<'w, InventoryState>,
    stats: Res<'w, PlayerStats>,
    _ui_state: Res<'w, InGameUiState>,
    files: Res<'w, Files>,
}

#[allow(clippy::too_many_arguments)]
pub fn sync_give_item_ui(
    res: GiveSyncRes,
    mut images: ResMut<Assets<Image>>,
    mut icon_cache: ResMut<ItemIconCache>,
    mut roots: Query<(&mut UiWindow, &mut Node), With<GiveItemPanelRoot>>,
    mut title_q: Query<&mut BitmapText, (With<GiveTitleText>, Without<GiveContentLine>, Without<GiveGridCount>)>,
    mut line_q: Query<(&GiveContentLine, &mut BitmapText), (Without<GiveTitleText>, Without<GiveGridCount>)>,
    mut thumb_q: Query<&mut Node, (With<GiveScrollThumb>, Without<GiveItemPanelRoot>, Without<GiveGridTile>, Without<GiveGridIcon>)>,
    mut cell_q: Query<(&GiveGridCell, &mut BackgroundColor)>,
    mut tile_q: Query<(&GiveGridTile, &mut Node, &mut ItemFace), (Without<GiveItemPanelRoot>, Without<GiveScrollThumb>, Without<GiveGridIcon>)>,
    mut icon_q: Query<(&GiveGridIcon, &mut Node, &mut ImageNode, &mut Visibility), (Without<GiveItemPanelRoot>, Without<GiveScrollThumb>, Without<GiveGridTile>, Without<GiveGridCount>)>,
    mut count_q: Query<(&GiveGridCount, &mut BitmapText, &mut Visibility), (Without<GiveTitleText>, Without<GiveContentLine>, Without<GiveGridIcon>)>,
    mut btn_q: Query<(&GiveActionBtn, &mut ImageNode), Without<GiveGridIcon>>,
) {
    let GiveSyncRes { f, give, gl, layout, inv, stats, files, .. } = res;
    let open = f.in_game && give.open;
    for (mut win, mut node) in &mut roots {
        let was_open = win.open;
        sync_window_node(&mut win, &mut node, open);
        if open && !was_open {
            let pos = default_give_pos(&layout);
            node.left = Val::Px(pos.x);
            node.top = Val::Px(pos.y);
        }
    }
    if !open {
        return;
    }

    for mut t in &mut title_q {
        if t.text != give.title {
            t.text = give.title.clone();
        }
    }
    for (l, mut t) in &mut line_q {
        let idx = give.scroll.offset + l.0;
        let text = give.prompt_lines.get(idx).map(String::as_str).unwrap_or("");
        if t.text != text {
            t.text = text.to_string();
        }
    }
    let (start_frac, _) = give.scroll.thumb_ratio();
    let thumb_y = gl.scroll.y + gl.slide_begin + (gl.slide_end - gl.slide_begin - 10.0).max(0.0) * start_frac;
    for mut node in &mut thumb_q {
        node.top = Val::Px(thumb_y * SCALE);
    }

    let held_item = inv.held.and_then(|h| inv.bag.iter().find(|it| it.uid == h.uid));
    let preview = held_item.zip(give.hovered_cell).map(|(it, (col, row))| {
        let ok = give.can_place(col as usize, row as usize, it.width as usize, it.height as usize, Some(it.uid));
        (col as usize, row as usize, it.width.max(1) as usize, it.height.max(1) as usize, ok)
    });
    for (cell, mut bg) in &mut cell_q {
        let (cx, cy) = (cell.0 as usize, cell.1 as usize);
        bg.0 = match preview {
            Some((px, py, pw, ph, ok)) if cx >= px && cx < px + pw && cy >= py && cy < py + ph => {
                if ok { CELL_PUT_DOWN } else { CELL_REFUSED }
            }
            _ => Color::NONE,
        };
    }

    for (tile, mut node, mut face) in &mut tile_q {
        let Some(p) = give.placed.get(tile.0) else {
            set_node_visible(&mut node, false);
            continue;
        };
        let Some(it) = inv.bag.iter().find(|i| i.uid == p.uid) else {
            set_node_visible(&mut node, false);
            continue;
        };
        if inv.held == Some(HeldItem { origin: HeldOrigin::GiveItem, uid: p.uid }) {
            set_node_visible(&mut node, false);
            continue;
        }
        node.left = Val::Px((gl.grid.x + p.col as f32 * CELL) * SCALE);
        node.top = Val::Px((gl.grid.y + p.row as f32 * CELL) * SCALE);
        node.width = Val::Px((p.w as f32 * CELL) * SCALE);
        node.height = Val::Px((p.h as f32 * CELL) * SCALE);
        set_node_visible(&mut node, true);
        let hot = give.hovered_uid == Some(p.uid);
        let back = if hot && inv.held.is_none() { CELL_MOUSE_OVER } else { item_back(it, &stats, hot) };
        face.set_if_neq(ItemFace { back, glow: item_glow(it) });
    }

    for (icon, mut node, mut img, mut vis) in &mut icon_q {
        let item = give.placed.get(icon.0).and_then(|p| {
            if inv.held == Some(HeldItem { origin: HeldOrigin::GiveItem, uid: p.uid }) {
                return None;
            }
            inv.bag.iter().find(|i| i.uid == p.uid)
        });
        crate::inv_ui::sync_item_icon(item, &files, &mut images, &mut icon_cache, &mut node, &mut img, &mut vis);
    }

    for (cnt, mut bt, mut vis) in &mut count_q {
        let item = give.placed.get(cnt.0).and_then(|p| inv.bag.iter().find(|i| i.uid == p.uid));
        if let Some(it) = item.filter(|i| i.count > 1) {
            let s = it.count.to_string();
            if bt.text != s {
                bt.text = s;
            }
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }

    for (btn, mut img) in &mut btn_q {
        if let Some(ref f) = btn.frames {
            let h = if give.pressed_btn == Some(btn.kind) && give.hovered_btn == Some(btn.kind) {
                &f.down
            } else if give.hovered_btn == Some(btn.kind) {
                &f.over
            } else {
                &f.up
            };
            if img.image != *h {
                img.image = h.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_item(uid: u32, w: u8, h: u8) -> ClientItem {
        ClientItem {
            uid,
            width: w,
            height: h,
            ..Default::default()
        }
    }

    #[test]
    fn give_grid_places_prevents_overlap_removes_and_submits() {
        let mut st = GiveItemState::default();
        st.open_datau("Giao", "Nộp vật phẩm");
        let a = mk_item(10, 2, 2);
        let b = mk_item(20, 2, 1);
        let c = mk_item(30, 1, 1);

        assert!(st.place_item(&a, 0, 0));
        // Overlaps (0..2, 0..2)
        assert!(!st.place_item(&b, 1, 1));
        // Out of bounds
        assert!(!st.place_item(&b, 5, 0));
        assert!(st.try_add_auto(&b));
        assert!(st.contains_uid(20));
        assert_eq!(st.placed[1].col, 2);
        assert_eq!(st.placed[1].row, 0);
        // Duplicate uid rejected by auto add
        assert!(!st.try_add_auto(&a));
        assert!(st.try_add_auto(&c));

        assert!(st.remove_uid(20));
        assert!(!st.contains_uid(20));

        let submitted = st.submit();
        assert_eq!(submitted, vec![10, 30]);
        assert!(!st.open);
        assert!(st.placed.is_empty());
        assert_eq!(st.pending_submit, Some(vec![10, 30]));
    }

    #[test]
    fn give_grid_cancel_clears_and_queues_cancel() {
        let mut st = GiveItemState::default();
        st.open_datau("Giao", "Nộp vật phẩm");
        assert!(st.try_add_auto(&mk_item(1, 1, 1)));
        st.cancel();
        assert!(!st.open);
        assert!(st.placed.is_empty());
        assert!(st.pending_cancel);
    }

    #[test]
    fn sync_give_item_ui_system_has_no_bevy_query_conflicts() {
        let mut app = App::new();
        app.insert_resource(Form::default());
        app.insert_resource(GiveItemState::default());
        app.insert_resource(GiveItemLayout::default());
        app.insert_resource(UiLayoutMetrics::default());
        app.insert_resource(InventoryState::default());
        app.insert_resource(PlayerStats::default());
        app.insert_resource(InGameUiState::default());
        let empty = std::env::temp_dir().join("jx-empty-give-test");
        let _ = std::fs::create_dir_all(&empty);
        app.insert_resource(Files::scan(&empty));
        app.insert_resource(Assets::<Image>::default());
        app.insert_resource(ItemIconCache::default());
        app.add_systems(Update, sync_give_item_ui);
        app.update();
    }

    #[test]
    fn give_item_bare_area_distinguishes_frame_and_controls() {
        assert!(!give_item_is_bare_at(Vec2::new(-1.0, 10.0)));
        assert!(give_item_is_bare_at(Vec2::new(50.0, 20.0) * SCALE));
        assert!(!give_item_is_bare_at(Vec2::new(40.0, 210.0) * SCALE));
        assert!(!give_item_is_bare_at(Vec2::new(40.0, 120.0) * SCALE));
        assert!(!give_item_is_bare_at(Vec2::new(40.0, 315.0) * SCALE));
    }
}
