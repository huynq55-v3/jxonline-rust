//! World Map UI (`UiWorldMap`) extracted from `jx_features.rs` (#915).
//!
//! Uses `ui_kit::UiWindow` and `ui_kit::hit_test` / `ui_kit::hit_test_opt`.

use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::bitmap_font::{BitmapText, UiFont};
use crate::dialog_ui::DialogState;
use crate::files::Files;
use crate::hud_ui::UiBlocker;
use crate::ui_kit::{hit_test, hit_test_opt};
use crate::ui_manager::{UiLayer, UiPointerState, UiSurface, UiSurfaceKind};
use crate::{Form, Net};

use crate::jx_features::{TEXT_GOLD, TEXT_JADE, TEXT_MAIN, TEXT_MUTED};

// ============================================================================
// 1. UiWorldMap — Physical-Coordinate Pure Rust World Map (`G` or Minimap btn)
// ============================================================================

pub(crate) const WORLD_MAP_CANVAS_W: f32 = 754.0;
pub(crate) const WORLD_MAP_CANVAS_H: f32 = 578.0;
const WORLD_MAP_W: f32 = WORLD_MAP_CANVAS_W;
const WORLD_MAP_H: f32 = WORLD_MAP_CANVAS_H;

const WORLD_MAP_BOX_H: f32 = 20.0;
const WORLD_MAP_BOX_GAP: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorldMapKind {
    City,
    Town,
    Sect,
    Field,
}

#[derive(Clone, Copy, Debug)]
pub struct WorldMapNode {
    pub world_id: i32,
    pub name: &'static str,
    /// Exact physical `(x, y)` from `settings/maplist.ini` (`<id>_MapPos=x,y`).
    pub x: f32,
    pub y: f32,
    pub kind: WorldMapKind,
}

/// Loaded maps placed at their exact physical `(x, y)` coordinates from `maplist.ini`
/// (`*_MapPos`), scaled onto a clean pure-Rust canvas with automatic overlap separation.
pub const WORLD_MAP_NODES: &[WorldMapNode] = &[
    // Tây Bắc
    WorldMapNode { world_id: 131, name: "Côn Lôn Phái", x: 50.0, y: 164.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 121, name: "Long Môn Trấn", x: 145.0, y: 233.0, kind: WorldMapKind::Town },
    WorldMapNode { world_id: 7, name: "Tần Lăng", x: 233.0, y: 244.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 1, name: "Phượng Tường", x: 169.0, y: 287.0, kind: WorldMapKind::City },
    WorldMapNode { world_id: 2, name: "Hoa Sơn", x: 242.0, y: 291.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 99, name: "Vĩnh Lạc Trấn", x: 194.0, y: 322.0, kind: WorldMapKind::Town },
    // Trung Nguyên
    WorldMapNode { world_id: 49, name: "Thiên Nhẫn Giáo", x: 503.0, y: 214.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 103, name: "Thiếu Lâm Phái", x: 370.0, y: 259.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 37, name: "Biện Kinh", x: 424.0, y: 252.0, kind: WorldMapKind::City },
    WorldMapNode { world_id: 115, name: "Cái Bang", x: 528.0, y: 263.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 90, name: "Phục Ngưu Sơn", x: 303.0, y: 286.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 100, name: "Chu Tiên Trấn", x: 437.0, y: 285.0, kind: WorldMapKind::Town },
    WorldMapNode { world_id: 92, name: "Thục Cương Sơn", x: 493.0, y: 282.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 80, name: "Dương Châu", x: 555.0, y: 293.0, kind: WorldMapKind::City },
    WorldMapNode { world_id: 81, name: "Võ Đang Phái", x: 377.0, y: 335.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 101, name: "Đạo Hương Thôn", x: 501.0, y: 328.0, kind: WorldMapKind::Town },
    WorldMapNode { world_id: 78, name: "Tương Dương", x: 421.0, y: 342.0, kind: WorldMapKind::City },
    // Tây Nam
    WorldMapNode { world_id: 21, name: "Thanh Thành Sơn", x: 85.0, y: 381.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 11, name: "Thành Đô", x: 145.0, y: 387.0, kind: WorldMapKind::City },
    WorldMapNode { world_id: 13, name: "Nga Mi Phái", x: 35.0, y: 410.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 20, name: "Giang Tân Thôn", x: 195.0, y: 416.0, kind: WorldMapKind::Town },
    WorldMapNode { world_id: 25, name: "Đường Môn", x: 159.0, y: 452.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 162, name: "Đại Lý Phủ", x: 190.0, y: 476.0, kind: WorldMapKind::City },
    WorldMapNode { world_id: 154, name: "Thúy Yên Môn", x: 260.0, y: 507.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 153, name: "Thạch Cổ Trấn", x: 198.0, y: 513.0, kind: WorldMapKind::Town },
    // Lưỡng Hồ
    WorldMapNode { world_id: 53, name: "Ba Lăng Huyện", x: 351.0, y: 391.0, kind: WorldMapKind::Town },
    WorldMapNode { world_id: 59, name: "Thiên Vương Bang", x: 427.0, y: 402.0, kind: WorldMapKind::Sect },
    WorldMapNode { world_id: 55, name: "Đào Hoa Nguyên", x: 260.0, y: 446.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 70, name: "Vũ Lăng Sơn", x: 324.0, y: 428.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 68, name: "Thanh Loa Đảo", x: 400.0, y: 405.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 56, name: "Hành Sơn Phái", x: 426.0, y: 446.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 74, name: "Thần Nông Giá", x: 342.0, y: 498.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 54, name: "Nam Nhạc Trấn", x: 399.0, y: 486.0, kind: WorldMapKind::Town },
    // Giang Nam
    WorldMapNode { world_id: 176, name: "Lâm An Phủ", x: 545.0, y: 342.0, kind: WorldMapKind::City },
    WorldMapNode { world_id: 179, name: "La Tiêu Sơn", x: 543.0, y: 376.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 195, name: "Nhạn Đãng Sơn", x: 596.0, y: 367.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 193, name: "Vũ Di Sơn", x: 560.0, y: 414.0, kind: WorldMapKind::Field },
    WorldMapNode { world_id: 174, name: "Long Tuyền Thôn", x: 489.0, y: 431.0, kind: WorldMapKind::Town },
    WorldMapNode { world_id: 183, name: "Ngũ Độc Giáo", x: 553.0, y: 463.0, kind: WorldMapKind::Sect },
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlacedWorldMapBox {
    pub(crate) node: WorldMapNode,
    pub(crate) cx: f32,
    pub(crate) cy: f32,
    anchor_x: f32,
    anchor_y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

fn project_world_map_pos(mx: f32, my: f32) -> (f32, f32) {
    (
        mx.clamp(36.0, WORLD_MAP_CANVAS_W - 36.0),
        my.clamp(18.0, WORLD_MAP_CANVAS_H - 38.0),
    )
}

/// Place each landmark box at its projected physical `(x, y)` coordinate and run a
/// lightweight deterministic AABB separation pass so nearby boxes never overlap while
/// preserving true geographic distances and relative directions.
pub(crate) fn resolve_world_map_layout(nodes: &[WorldMapNode]) -> Vec<PlacedWorldMapBox> {
    let mut boxes: Vec<PlacedWorldMapBox> = nodes
        .iter()
        .map(|&node| {
            let (ax, ay) = project_world_map_pos(node.x, node.y);
            let w = (node.name.chars().count() as f32 * 6.4 + 14.0).max(58.0);
            PlacedWorldMapBox {
                node,
                cx: ax,
                cy: ay,
                anchor_x: ax,
                anchor_y: ay,
                w,
                h: WORLD_MAP_BOX_H,
            }
        })
        .collect();

    for _ in 0..80 {
        let mut moved = false;
        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                let dx = boxes[j].cx - boxes[i].cx;
                let dy = boxes[j].cy - boxes[i].cy;
                let ox = (boxes[i].w + boxes[j].w) * 0.5 + WORLD_MAP_BOX_GAP - dx.abs();
                let oy = (boxes[i].h + boxes[j].h) * 0.5 + WORLD_MAP_BOX_GAP - dy.abs();
                if ox > 0.0 && oy > 0.0 {
                    moved = true;
                    if ox < oy {
                        let push = ox * 0.52 * if dx >= 0.0 { 1.0 } else { -1.0 };
                        boxes[i].cx -= push;
                        boxes[j].cx += push;
                    } else {
                        let push = oy * 0.52 * if dy >= 0.0 { 1.0 } else { -1.0 };
                        boxes[i].cy -= push;
                        boxes[j].cy += push;
                    }
                }
            }
        }
        for b in &mut boxes {
            b.cx += (b.anchor_x - b.cx) * 0.04;
            b.cy += (b.anchor_y - b.cy) * 0.04;
            let hw = b.w * 0.5;
            let hh = b.h * 0.5;
            b.cx = b.cx.clamp(hw + 4.0, WORLD_MAP_CANVAS_W - hw - 4.0);
            b.cy = b.cy.clamp(hh + 4.0, WORLD_MAP_CANVAS_H - hh - 4.0);
        }
        if !moved {
            break;
        }
    }
    boxes
}

fn world_map_tile_colors(kind: WorldMapKind, is_cur: bool, hot: bool) -> (Color, Color, Color) {
    if is_cur {
        return (
            if hot {
                Color::srgb(0.14, 0.36, 0.24)
            } else {
                Color::srgb(0.10, 0.28, 0.19)
            },
            TEXT_JADE,
            Color::srgb(0.76, 1.0, 0.84),
        );
    }
    let (bg, border, text) = match kind {
        WorldMapKind::City => (
            Color::srgb(0.24, 0.17, 0.09),
            Color::srgb(0.76, 0.58, 0.26),
            TEXT_GOLD,
        ),
        WorldMapKind::Sect => (
            Color::srgb(0.11, 0.19, 0.27),
            Color::srgb(0.36, 0.62, 0.78),
            Color::srgb(0.80, 0.93, 1.0),
        ),
        WorldMapKind::Town => (
            Color::srgb(0.14, 0.21, 0.15),
            Color::srgb(0.42, 0.62, 0.44),
            Color::srgb(0.86, 0.95, 0.84),
        ),
        WorldMapKind::Field => (
            Color::srgb(0.18, 0.15, 0.12),
            Color::srgb(0.46, 0.40, 0.32),
            TEXT_MAIN,
        ),
    };
    if hot {
        (Color::srgb(0.32, 0.24, 0.13), Color::srgb(1.0, 0.86, 0.42), Color::WHITE)
    } else {
        (bg, border, text)
    }
}

#[derive(Resource, Default)]
pub struct WorldMapState {
    pub open: bool,
    /// Show the cave map (`cave_map.rs`) instead of the world map.
    pub cave: bool,
    pub current_world: i32,
}

#[derive(Component)]
pub struct WorldMapOverlay;

#[derive(Component)]
pub struct WorldMapCanvas;

#[derive(Component)]
pub struct WorldMapBtn {
    pub world_id: i32,
    pub name: &'static str,
    pub kind: WorldMapKind,
}

#[derive(Component)]
pub struct WorldMapBtnLabel {
    pub world_id: i32,
}

#[derive(Component)]
pub struct WorldMapStatusText;

#[derive(Component)]
pub struct WorldMapCloseBtn;

#[derive(Component)]
pub struct WorldMapSign;

pub fn spawn_world_map_ui(
    commands: &mut Commands,
    files: &Files,
    images: &mut Assets<Image>,
    _wm: &mut WorldMapState,
) {
    let placed = resolve_world_map_layout(WORLD_MAP_NODES);
    let wm_ini = files
        .text(r"\Ui\ui3\tieu_dia_do_the_gioi_dia_do_ban.ini")
        .or_else(|| files.text(r"\Ui\ui3\UiWorldMap.ini"))
        .unwrap_or_default();
    let wm_secs = crate::ui::parse_ini(&wm_ini);
    let wm_sec = |name: &str| wm_secs.iter().find(|s| s.name.eq_ignore_ascii_case(name));
    let bg_path = wm_sec("WorldMap")
        .and_then(|s| s.str("Image"))
        .unwrap_or(r"\Spr\Ui3\tieu_dia_do\kiem_hiep_dai_dia_do_2.spr");
    let sign_path = wm_sec("Sign")
        .and_then(|s| s.str("Image"))
        .unwrap_or(r"\Spr\Ui3\tieu_dia_do\arrow.spr");
    let close_path = wm_sec("CloseBtn")
        .and_then(|s| s.str("Image"))
        .unwrap_or(r"\spr\Ui3\nhiem_vu_ky_su\nhiem_vu_ky_su-quan_be.spr");
    let bg_img = crate::ui::load_spr_frame(files, images, bg_path, 0);
    let sign_img = crate::ui::load_spr_frame(files, images, sign_path, 0);
    let close_img = crate::ui::load_spr_frame(files, images, close_path, 0);
    let close_rect = wm_sec("CloseBtn").map(|s| s.rect()).unwrap_or(crate::ui::Rect4 {
        x: 289.0,
        y: 553.0,
        w: 191.0,
        h: 19.0,
    });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
            GlobalZIndex(UiLayer::MODAL_MAP),
            UiSurface::new(UiSurfaceKind::WorldMapModal, UiLayer::MODAL_MAP),
            WorldMapOverlay,
        ))
        .with_children(|root| {
            let mut canvas_ent = root.spawn((
                Node {
                    width: Val::Px(WORLD_MAP_W),
                    height: Val::Px(WORLD_MAP_H),
                    position_type: PositionType::Relative,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(if bg_img.is_some() {
                    Color::NONE
                } else {
                    Color::srgba(0.08, 0.07, 0.05, 0.96)
                }),
                UiBlocker,
                WorldMapCanvas,
            ));
            if let Some(bg) = bg_img {
                canvas_ent.insert(ImageNode::new(bg));
            }
            canvas_ent.with_children(|area| {
                // Compact status bar at top-left
                area.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(10.0),
                        top: Val::Px(6.0),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.05, 0.04, 0.78)),
                ))
                .with_children(|st| {
                    st.spawn((
                        BitmapText::label("Nhấp vào ô địa danh để dịch chuyển nhanh", UiFont::SM_F32, TEXT_MUTED),
                        WorldMapStatusText,
                    ));
                });

                // Landmark boxes at physical coordinates on kiem_hiep_dai_dia_do_2.spr
                for b in &placed {
                    let (bg, border, text_col) = world_map_tile_colors(b.node.kind, false, false);
                    area.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(b.cx - b.w * 0.5),
                            top: Val::Px(b.cy - b.h * 0.5),
                            width: Val::Px(b.w),
                            height: Val::Px(b.h),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(bg),
                        BorderColor::all(border),
                        WorldMapBtn {
                            world_id: b.node.world_id,
                            name: b.node.name,
                            kind: b.node.kind,
                        },
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            BitmapText::label(b.node.name, UiFont::XS_F32, text_col),
                            WorldMapBtnLabel {
                                world_id: b.node.world_id,
                            },
                        ));
                    });
                }

                // Current-location arrow marker (`[Sign]` arrow.spr)
                let mut sign_ent = area.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(10.0),
                        height: Val::Px(10.0),
                        ..default()
                    },
                    Visibility::Hidden,
                    WorldMapSign,
                ));
                if let Some(s) = sign_img {
                    sign_ent.insert(ImageNode::new(s));
                } else {
                    sign_ent.insert(BackgroundColor(TEXT_JADE));
                }

                // Close button from `[CloseBtn]`
                let mut close_ent = area.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(close_rect.x),
                        top: Val::Px(close_rect.y),
                        width: Val::Px(close_rect.w),
                        height: Val::Px(close_rect.h),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(if close_img.is_some() {
                        Color::NONE
                    } else {
                        Color::srgb(0.34, 0.13, 0.09)
                    }),
                    WorldMapCloseBtn,
                ));
                if let Some(c) = close_img {
                    close_ent.insert(ImageNode::new(c));
                } else {
                    close_ent.with_children(|b| {
                        b.spawn(BitmapText::label("Đóng [G / Esc]", UiFont::SM_F32, TEXT_GOLD));
                    });
                }
            });
        });
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct WorldMapQueries<'w, 's> {
    overlay_q: Query<'w, 's, &'static mut Node, (With<WorldMapOverlay>, Without<WorldMapSign>)>,
    canvas_q: Query<
        'w,
        's,
        (&'static ComputedNode, &'static UiGlobalTransform),
        (With<WorldMapCanvas>, Without<WorldMapCloseBtn>),
    >,
    close_q: Query<
        'w,
        's,
        (
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static mut BackgroundColor,
        ),
        (With<WorldMapCloseBtn>, Without<WorldMapBtn>),
    >,
    btns_q: Query<
        'w,
        's,
        (
            &'static WorldMapBtn,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        Without<WorldMapCloseBtn>,
    >,
    labels_q: Query<
        'w,
        's,
        (&'static WorldMapBtnLabel, &'static mut BitmapText),
        Without<WorldMapStatusText>,
    >,
    status_q: Query<
        'w,
        's,
        &'static mut BitmapText,
        (With<WorldMapStatusText>, Without<WorldMapBtnLabel>),
    >,
    sign_q: Query<
        'w,
        's,
        (&'static mut Node, &'static mut Visibility),
        (With<WorldMapSign>, Without<WorldMapOverlay>, Without<WorldMapCanvas>, Without<WorldMapCloseBtn>),
    >,
}

#[allow(clippy::too_many_arguments)]
pub fn update_world_map(
    f: Res<Form>,
    hotkeys: crate::hotkeys::Hotkeys,
    mouse: Res<ButtonInput<MouseButton>>,
    dialog: Res<DialogState>,
    kb_focus: Option<Res<crate::ui_kit::UiKeyboardFocus>>,
    net: Res<Net>,
    audio: Res<Audio>,
    mut wm: ResMut<WorldMapState>,
    mut ui_pointer: ResMut<UiPointerState>,
    mut q: WorldMapQueries,
) {
    if !f.in_game {
        return;
    }
    if let Some((wid, _, _)) = f.spawn {
        wm.current_world = wid;
    }
    if !kb_focus.as_deref().is_some_and(|k| k.is_blocked())
        && !dialog.open
        && ui_pointer.active_modal.is_none()
    {
        if hotkeys.pressed(crate::hotkeys::HotkeyAction::ToggleWorldMap) {
            wm.open = !wm.open;
            wm.cave = false;
            audio.play_ui(UiSound::WndOpenClose);
        }
    }

    for mut n in &mut q.overlay_q {
        n.display = if wm.open && !wm.cave { Display::Flex } else { Display::None };
    }
    if !wm.open || wm.cave {
        return;
    }

    let allow_ptr = ui_pointer.allows(UiSurfaceKind::WorldMapModal);
    let cursor = if allow_ptr { ui_pointer.cursor_phys } else { None };
    let released = mouse.just_released(MouseButton::Left) && ui_pointer.allows_left(UiSurfaceKind::WorldMapModal);

    // Close if user clicks outside the modal panel
    if released {
        if let Some(pt) = cursor {
            let in_canvas = q
                .canvas_q
                .iter()
                .any(|(cn, tf)| hit_test(cn, tf, pt));
            if !in_canvas {
                wm.open = false;
                ui_pointer.consume_left();
                audio.play_ui(UiSound::WndOpenClose);
                return;
            }
        }
    }

    // Update current-location arrow (`[Sign]` arrow.spr)
    let cur_node = WORLD_MAP_NODES.iter().find(|n| n.world_id == wm.current_world);
    for (mut sn, mut sv) in &mut q.sign_q {
        if let Some(n) = cur_node {
            let (sx, sy) = project_world_map_pos(n.x, n.y);
            sn.left = Val::Px(sx - 5.0);
            sn.top = Val::Px(sy - 14.0);
            *sv = Visibility::Inherited;
        } else {
            *sv = Visibility::Hidden;
        }
    }

    // Close button hover & click
    for (cn, tf, mut bg) in &mut q.close_q {
        let hot = hit_test_opt(cursor, cn, tf);
        bg.0 = if hot {
            Color::srgb(0.50, 0.19, 0.13)
        } else {
            Color::srgb(0.34, 0.13, 0.09)
        };
        if hot && released {
            wm.open = false;
            ui_pointer.consume_left();
            audio.play_ui(UiSound::WndOpenClose);
            return;
        }
    }

    // Landmark box hover, highlight current location, and exact click-to-warp
    let mut hovered: Option<(i32, &'static str, bool)> = None;
    for (btn, cn, tf, mut bg, mut border) in &mut q.btns_q {
        let hot = hit_test_opt(cursor, cn, tf);
        let is_cur = btn.world_id == wm.current_world;
        let (tile_bg, tile_border, _) = world_map_tile_colors(btn.kind, is_cur, hot);
        bg.0 = tile_bg;
        *border = BorderColor::all(tile_border);
        if hot {
            hovered = Some((btn.world_id, btn.name, is_cur));
            // Direct warp from world map (G) disabled (task `asdi`); use Thần Hành Phù instead.
            let _ = released;
            let _ = &net;
        }
    }

    let hovered_wid = hovered.map(|(wid, _, _)| wid);
    for (lbl, mut tc) in &mut q.labels_q {
        let is_cur = lbl.world_id == wm.current_world;
        let hot = hovered_wid == Some(lbl.world_id);
        let kind = WORLD_MAP_NODES
            .iter()
            .find(|n| n.world_id == lbl.world_id)
            .map(|n| n.kind)
            .unwrap_or(WorldMapKind::Field);
        let (_, _, text_col) = world_map_tile_colors(kind, is_cur, hot);
        tc.color = text_col;
    }

    for mut txt in &mut q.status_q {
        if let Some((wid, name, is_cur)) = hovered {
            let (label, col) = if is_cur {
                (format!("{name} (ID {wid}) · Vị trí hiện tại"), TEXT_JADE)
            } else {
                (format!("{name} (ID {wid}) · Dùng Thần Hành Phù để dịch chuyển"), TEXT_GOLD)
            };
            if txt.text != label {
                txt.text = label;
            }
            txt.color = col;
        } else {
            let cur_name = WORLD_MAP_NODES
                .iter()
                .find(|n| n.world_id == wm.current_world)
                .map(|n| n.name);
            let label = match cur_name {
                Some(n) => format!("Đang đứng tại: {n} · Nhấp vào ô địa danh để dịch chuyển"),
                None => "Nhấp vào ô địa danh để dịch chuyển nhanh".to_string(),
            };
            if txt.text != label {
                txt.text = label;
            }
            txt.color = TEXT_MUTED;
        }
    }
}

// ============================================================================
// 2. UiShop — NPC Shop (`Sale()` in Lua or `B`)
// ============================================================================
