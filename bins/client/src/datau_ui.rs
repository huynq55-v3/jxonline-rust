//! Dã Tẩu quest panel UI extracted from `p0_ui.rs` (#917).
//!
//! Preserves exact SHXT `UiDaTau.ini` coordinates, 3-choice Prise reward sprites,
//! and legacy 5-reward fallback while using `ui_kit::UiWindow`.
//!
//! Prise reward mode shows only the heading line in `[Notice]` and the 3 icon buttons
//! (no yellow summary lines, no labels below icons); hovering an icon displays its
//! short `Tip=` text from `UiDaTau.ini`.

use bevy::prelude::*;

use crate::bitmap_font::{Align, BitmapText, UiFont};
use crate::files::Files;
use crate::p0_ui::{
    spawn_btn, P0Btn, P0PanelRoot, P0State, BTN_ACTIVE, BTN_DANGER, BTN_GOLD, PANEL_BG,
    PANEL_BORDER, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED,
};
use crate::ui::{load_spr_frame, Ini, Rect4};
use crate::ui_kit::{hit_test_opt, UiWindow};
use crate::ui_manager::{
    place_tooltip_near_cursor, UiLayer, UiLayoutMetrics, UiPointerState, UiSurface, UiSurfaceKind,
};
use crate::Form;

pub const DATAU_PANEL_SIZE: Vec2 = Vec2::new(433.0, 286.0);

pub fn datau_is_bare_at(p: Vec2) -> bool {
    if p.x < 0.0 || p.y < 0.0 || p.x >= DATAU_PANEL_SIZE.x || p.y >= DATAU_PANEL_SIZE.y {
        return false;
    }
    let inside = |x: f32, y: f32, w: f32, h: f32| p.x >= x && p.x < x + w && p.y >= y && p.y < y + h;
    !(inside(30.0, 40.0, 373.0, 140.0) || inside(20.0, 185.0, 393.0, 92.0))
}

#[derive(Component)]
pub struct DaTauPanelRoot;

/// Tooltip text attached to each Dã Tẩu reward slot (`Tip=` from `UiDaTau.ini`).
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct DaTauRewardTip(pub String);

/// Floating tooltip node shown when hovering a Dã Tẩu reward icon.
#[derive(Component)]
pub struct DaTauRewardTooltipRoot;

#[derive(Component)]
pub struct DaTauRewardTooltipText;

#[derive(Clone, Debug)]
pub(crate) struct DaTauLayout {
    pub main: Rect4,
    pub main_img: String,
    pub notice: Rect4,
    pub notice_color: Color,
    pub reward_imgs: [String; 6],
    pub reward_tips: [String; 6],
    pub slot_rects: [Rect4; 3],
}

impl DaTauLayout {
    pub fn load(files: &Files) -> Self {
        let ini = Ini::load(files, "UiDaTau");
        Self::from_ini(&ini)
    }

    pub(crate) fn from_ini(ini: &Ini) -> Self {
        let rect_or = |sec: &str, def: Rect4| {
            ini.find(sec)
                .map(|s| s.rect())
                .filter(|r| r.w > 0.0 && r.h > 0.0)
                .unwrap_or(def)
        };
        let main = rect_or("Main", Rect4 { x: 200.0, y: 150.0, w: 400.0, h: 400.0 });
        let main_img = ini
            .find("Main")
            .and_then(|s| s.str("Image"))
            .unwrap_or(r"\Spr\Ui\Custom\DaTau\Main.spr")
            .to_string();
        let notice = rect_or("Notice", Rect4 { x: 30.0, y: 40.0, w: 373.0, h: 140.0 });
        let notice_color = ini
            .find("Notice")
            .and_then(|s| s.color("Color"))
            .unwrap_or(Color::srgb_u8(255, 250, 196));
        let str_or = |sec: &str, key: &str, def: &str| {
            ini.find(sec)
                .and_then(|s| s.str(key))
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .unwrap_or(def)
                .to_string()
        };
        Self {
            main,
            main_img,
            notice,
            notice_color,
            reward_imgs: [
                str_or("ExpBtn", "Image", r"\Spr\Ui\Custom\DaTau\ExpBtn.spr"),
                str_or("MoneyBtn", "Image", r"\Spr\Ui\Custom\DaTau\Money.spr"),
                str_or("ItemBtn", "Image", r"\Spr\Ui\Custom\DaTau\Item.spr"),
                str_or("PointBtn", "Image", r"\Spr\Ui\Custom\DaTau\PointBtn.spr"),
                str_or("LuckyBtn", "Image", r"\Spr\Ui\Custom\DaTau\Lucky.spr"),
                str_or("RandomBtn", "Image", r"\Spr\Ui\Custom\DaTau\Random.spr"),
            ],
            reward_tips: [
                str_or("ExpBtn", "Tip", "Kinh nghiệm"),
                str_or("MoneyBtn", "Tip", "Tiền"),
                str_or("ItemBtn", "Tip", "Vật phẩm"),
                str_or("PointBtn", "Tip", "Nhận được điểm Danh vọng/ Phúc duyên"),
                str_or("LuckyBtn", "Tip", "Nhận được khoáng thạch / ngẫu nhiên"),
                str_or("RandomBtn", "Tip", "Ngẫu nhiên"),
            ],
            slot_rects: [
                rect_or("ExpBtn", Rect4 { x: 68.0, y: 192.0, w: 50.0, h: 50.0 }),
                rect_or("PointBtn", Rect4 { x: 188.0, y: 192.0, w: 50.0, h: 50.0 }),
                rect_or("LuckyBtn", Rect4 { x: 316.0, y: 192.0, w: 50.0, h: 50.0 }),
            ],
        }
    }
}

/// Maps server reward icon ID to `(reward_imgs/reward_tips index)`.
pub(crate) fn reward_spr_index(icon_id: u8) -> usize {
    match icon_id {
        3 => 1, // MoneyBtn
        4 => 0, // ExpBtn
        5 => 2, // ItemBtn
        6 => 5, // RandomBtn
        7 => 3, // PointBtn
        _ => 4, // LuckyBtn
    }
}

#[derive(Default)]
pub(crate) struct DaTauUiArt {
    pub layout: Option<DaTauLayout>,
    pub bg: Option<Handle<Image>>,
    pub reward_icons: [Option<Handle<Image>>; 6],
}

impl DaTauUiArt {
    pub fn ensure_loaded(&mut self, files: &Files, images: &mut Assets<Image>) {
        if self.layout.is_none() {
            let dt = DaTauLayout::load(files);
            self.bg = load_spr_frame(files, images, &dt.main_img, 0);
            for (i, p) in dt.reward_imgs.iter().enumerate() {
                self.reward_icons[i] = load_spr_frame(files, images, p, 0);
            }
            self.layout = Some(dt);
        }
    }
}

/// Spawn the Dã Tẩu quest/reward panel using `UiDaTau.ini` coordinates and `ui_kit::UiWindow`.
pub(crate) fn spawn_datau_panel(
    commands: &mut Commands,
    p0: &P0State,
    cash: i32,
    layout: &UiLayoutMetrics,
    art: &DaTauUiArt,
) {
    let dt = p0.datau.clone();
    let can_complete = dt.is_completable(cash);
    let dt_layout = art.layout.as_ref().expect("datau_layout loaded");
    let has_bg = art.bg.is_some();
    let spare_x = ((layout.win_w - crate::ui::W) * 0.5).max(0.0);
    let spare_y = ((layout.win_h - crate::ui::H) * 0.5).max(0.0);
    let left_px = (dt_layout.main.x + spare_x).floor();
    let top_px = (dt_layout.main.y + spare_y).floor();

    let mut root = commands.spawn((
        P0PanelRoot,
        DaTauPanelRoot,
        UiWindow::new("datau", UiSurfaceKind::DaTauPanel, UiLayer::DOCK_LEFT).initially_open(true),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(top_px),
            left: Val::Px(left_px),
            width: Val::Px(dt_layout.main.w),
            height: Val::Px(dt_layout.main.h),
            border: if has_bg { UiRect::ZERO } else { UiRect::all(Val::Px(1.5)) },
            border_radius: if has_bg { BorderRadius::ZERO } else { BorderRadius::all(Val::Px(6.0)) },
            ..default()
        },
        GlobalZIndex(UiLayer::DOCK_LEFT),
        UiSurface::new(UiSurfaceKind::DaTauPanel, UiLayer::DOCK_LEFT),
    ));
    if let Some(bg) = art.bg.clone() {
        root.insert(ImageNode::new(bg));
    } else {
        root.insert((BackgroundColor(PANEL_BG), BorderColor::all(PANEL_BORDER)));
    }

    root.with_children(|col| {
        if !dt.prise_options.is_empty() {
            // [Notice] area (30, 40, 373x140, HAlign=1): only the heading prompt,
            // no 3 yellow description lines.
            col.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(dt_layout.notice.x),
                top: Val::Px(dt_layout.notice.y),
                width: Val::Px(dt_layout.notice.w),
                height: Val::Px(dt_layout.notice.h),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|notice| {
                let heading = if !dt.prise_title.is_empty() {
                    dt.prise_title.clone()
                } else {
                    dt.quest_desc()
                };
                notice.spawn(
                    BitmapText {
                        align: Align::Center,
                        ..BitmapText::label(heading, UiFont::SM_F32, dt_layout.notice_color)
                    }
                    .wrapped(dt_layout.notice.w),
                );
            });

            // 3 Prise reward buttons at exact UiDaTau.ini coordinates: no labels beneath icons;
            // short Tip text from UiDaTau.ini is shown on hover via `update_datau_reward_tooltip`.
            for (idx, (lbl, icon_id)) in dt.prise_options.iter().take(3).enumerate() {
                let r = dt_layout.slot_rects[idx];
                let spr_idx = reward_spr_index(*icon_id);
                let tip = dt_layout.reward_tips[spr_idx].clone();
                let mut btn = col.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(r.x),
                        top: Val::Px(r.y),
                        width: Val::Px(r.w),
                        height: Val::Px(r.h),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    P0Btn::DaTauReward(idx as u8),
                    DaTauRewardTip(tip),
                ));
                if let Some(icon) = art.reward_icons[spr_idx].clone() {
                    btn.insert(ImageNode::new(icon));
                } else {
                    btn.insert(BackgroundColor(BTN_GOLD));
                    btn.with_children(|c| {
                        c.spawn(BitmapText {
                            align: Align::Center,
                            ..BitmapText::label(lbl.as_str(), 11.0, TEXT_MAIN)
                        });
                    });
                }
            }
        } else {
            // Title centered at top + close button at top-right (legacy flow before #407)
            col.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(28.0),
                top: Val::Px(8.0),
                width: Val::Px(dt_layout.main.w - 56.0),
                height: Val::Px(20.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|h| {
                h.spawn(BitmapText {
                    align: Align::Center,
                    ..BitmapText::label(format!("Dã Tẩu - Chuỗi {}", dt.streak), UiFont::SM_F32, TEXT_GOLD)
                });
            });

            col.spawn(Node {
                position_type: PositionType::Absolute,
                right: Val::Px(8.0),
                top: Val::Px(8.0),
                ..default()
            })
            .with_children(|h| {
                spawn_btn(h, "X", P0Btn::CloseModals, BTN_DANGER, TEXT_MAIN, UiFont::XS_F32);
            });

            // [Notice] area: quest description + streak note
            col.spawn(Node {
                position_type: PositionType::Absolute,
                left: Val::Px(dt_layout.notice.x),
                top: Val::Px(dt_layout.notice.y),
                width: Val::Px(dt_layout.notice.w),
                height: Val::Px(dt_layout.notice.h),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|notice| {
                notice.spawn(
                    BitmapText::label(dt.quest_desc(), UiFont::SM_F32, dt_layout.notice_color)
                        .wrapped(dt_layout.notice.w),
                );
                if dt.reward_ready {
                    notice.spawn(
                        BitmapText::label(
                            "Hoàn thành nhiệm vụ! Hãy chọn 1 trong 5 phần thưởng bên dưới:",
                            UiFont::SM_F32,
                            TEXT_GOLD,
                        )
                        .wrapped(dt_layout.notice.w),
                    );
                } else {
                    notice.spawn(
                        BitmapText::label(
                            "Mốc chuỗi 5, 10, 15... chắc chắn thưởng Trang bị Hoàng Kim ở ô Trang bị.",
                            UiFont::XS_F32,
                            TEXT_MUTED,
                        )
                        .wrapped(dt_layout.notice.w),
                    );
                }
            });

            // Bottom action/reward area (y=192)
            if dt.reward_ready {
                let labels = ["Kinh nghiệm", "Ngân lượng", "Trang bị", "Tiềm năng", "May mắn"];
                let xs = [34.0, 112.0, 190.0, 268.0, 346.0];
                for idx in 0..5 {
                    let x = xs[idx];
                    let mut btn = col.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(x),
                            top: Val::Px(192.0),
                            width: Val::Px(50.0),
                            height: Val::Px(50.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        P0Btn::DaTauReward(idx as u8),
                        DaTauRewardTip(dt_layout.reward_tips[idx].clone()),
                    ));
                    if let Some(icon) = art.reward_icons[idx].clone() {
                        btn.insert(ImageNode::new(icon));
                    } else {
                        btn.insert(BackgroundColor(BTN_GOLD));
                        btn.with_children(|c| {
                            c.spawn(BitmapText {
                                align: Align::Center,
                                ..BitmapText::label(format!("{}", idx + 1), 13.0, TEXT_MAIN)
                            });
                        });
                    }
                    col.spawn(Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(x - 10.0),
                        top: Val::Px(246.0),
                        width: Val::Px(70.0),
                        height: Val::Px(16.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_children(|l| {
                        l.spawn(BitmapText {
                            align: Align::Center,
                            ..BitmapText::label(labels[idx], 10.5, TEXT_MAIN)
                        });
                    });
                }
            } else {
                col.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(dt_layout.notice.x),
                    top: Val::Px(204.0),
                    width: Val::Px(dt_layout.notice.w),
                    justify_content: JustifyContent::Center,
                    column_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|r| {
                    if dt.kind == 0 {
                        spawn_btn(r, "Nhận Nhiệm Vụ Mới", P0Btn::DaTauAccept, BTN_ACTIVE, TEXT_MAIN, 12.5);
                    } else {
                        if can_complete {
                            spawn_btn(
                                r,
                                "Hoàn Thành & Nhận Thưởng",
                                P0Btn::DaTauComplete,
                                BTN_GOLD,
                                TEXT_MAIN,
                                12.5,
                            );
                        }
                        spawn_btn(r, "Hủy Nhiệm Vụ", P0Btn::DaTauCancel, BTN_DANGER, TEXT_MAIN, 12.0);
                    }
                });
            }
        }
    });
}

/// Shows/hides the short `Tip=` label tooltip while hovering any Dã Tẩu reward icon.
pub fn update_datau_reward_tooltip(
    mut commands: Commands,
    f: Res<Form>,
    p0: Res<P0State>,
    pointer: Res<UiPointerState>,
    layout: Res<UiLayoutMetrics>,
    slots: Query<(&DaTauRewardTip, &ComputedNode, &UiGlobalTransform)>,
    mut tip_roots: Query<(Entity, &mut Node), With<DaTauRewardTooltipRoot>>,
    mut tip_texts: Query<&mut BitmapText, With<DaTauRewardTooltipText>>,
) {
    let hovered_tip = if f.in_game && p0.datau.open && pointer.allows(UiSurfaceKind::DaTauPanel) {
        slots
            .iter()
            .find(|(_, cn, tf)| hit_test_opt(pointer.cursor_phys, cn, tf))
            .map(|(tip, _, _)| tip.0.as_str())
    } else {
        None
    };

    let Some(text) = hovered_tip.filter(|s| !s.is_empty()) else {
        for (e, _) in &tip_roots {
            commands.entity(e).despawn();
        }
        return;
    };

    let approx_w = (text.chars().count() as f32 * 7.5 + 14.0).clamp(56.0, 260.0);
    let approx_h = 24.0;
    let pos = pointer
        .cursor_logical
        .map(|c| {
            place_tooltip_near_cursor(
                c + Vec2::new(approx_w + 26.0, 32.0),
                Vec2::new(approx_w, approx_h),
                Vec2::new(layout.win_w, layout.win_h),
            )
        })
        .unwrap_or(Vec2::new(0.0, 0.0));

    if let Some((_, mut node)) = tip_roots.iter_mut().next() {
        node.left = Val::Px(pos.x);
        node.top = Val::Px(pos.y);
        for mut bt in &mut tip_texts {
            if bt.text != text {
                bt.text = text.to_string();
            }
        }
    } else {
        commands
            .spawn((
                DaTauRewardTooltipRoot,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(pos.x),
                    top: Val::Px(pos.y),
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 30.0 / 255.0, 19.0 / 255.0, 0.88)),
                BorderColor::all(PANEL_BORDER),
                GlobalZIndex(UiLayer::TOOLTIP),
            ))
            .with_children(|p| {
                p.spawn((
                    DaTauRewardTooltipText,
                    BitmapText::label(text, UiFont::SM_F32, TEXT_MAIN),
                ));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datau_is_bare_at_distinguishes_frame_and_interactive_zones() {
        assert!(!datau_is_bare_at(Vec2::new(-1.0, 10.0)));
        assert!(!datau_is_bare_at(Vec2::new(DATAU_PANEL_SIZE.x, 10.0)));
        // Title bar is bare/draggable
        assert!(datau_is_bare_at(Vec2::new(100.0, 12.0)));
        // Notice and reward areas are interactive
        assert!(!datau_is_bare_at(Vec2::new(100.0, 80.0)));
        assert!(!datau_is_bare_at(Vec2::new(100.0, 210.0)));
    }

    #[test]
    fn reward_tips_load_from_ini_and_map_by_icon_id() {
        let ini = Ini::from_text(
            "[ExpBtn]\nTip=Kinh nghiệm\n\
             [MoneyBtn]\nTip=Tiền\n\
             [ItemBtn]\nTip=Vật phẩm\n\
             [PointBtn]\nTip=Danh vọng\n\
             [LuckyBtn]\nTip=May mắn\n\
             [RandomBtn]\nTip=Ngẫu nhiên\n",
        );
        let layout = DaTauLayout::from_ini(&ini);
        assert_eq!(layout.reward_tips[reward_spr_index(4)], "Kinh nghiệm");
        assert_eq!(layout.reward_tips[reward_spr_index(3)], "Tiền");
        assert_eq!(layout.reward_tips[reward_spr_index(5)], "Vật phẩm");
        assert_eq!(layout.reward_tips[reward_spr_index(7)], "Danh vọng");
        assert_eq!(layout.reward_tips[reward_spr_index(0)], "May mắn");
        assert_eq!(layout.reward_tips[reward_spr_index(6)], "Ngẫu nhiên");
    }

    #[test]
    fn prise_panel_omits_gold_lines_and_slot_labels_and_attaches_tip() {
        let mut app = App::new();
        let mut p0 = P0State::default();
        p0.datau.open = true;
        p0.datau.prise_title = "Xin mời chọn phần thưởng!".into();
        p0.datau.prise_options = vec![
            ("5000 điểm kinh nghiệm".into(), 4),
            ("1 vật phẩm".into(), 5),
            ("3000 lượng".into(), 3),
        ];
        let art = DaTauUiArt {
            layout: Some(DaTauLayout::from_ini(&Ini::from_text(
                "[ExpBtn]\nTip=Kinh nghiệm\n[MoneyBtn]\nTip=Tiền\n[ItemBtn]\nTip=Vật phẩm\n",
            ))),
            ..default()
        };
        let layout = UiLayoutMetrics::default();
        let mut commands = app.world_mut().commands();
        spawn_datau_panel(&mut commands, &p0, 0, &layout, &art);
        app.world_mut().flush();

        let texts: Vec<String> = app
            .world_mut()
            .query::<&BitmapText>()
            .iter(app.world())
            .map(|t| t.text.clone())
            .collect();
        // No 3 numbered gold summary lines
        assert!(!texts.iter().any(|t| t.starts_with("1. ") || t.starts_with("2. ") || t.starts_with("3. ")), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Xin mời chọn phần thưởng!"), "{texts:?}");

        let tips: Vec<String> = app
            .world_mut()
            .query::<&DaTauRewardTip>()
            .iter(app.world())
            .map(|t| t.0.clone())
            .collect();
        assert_eq!(tips, vec!["Kinh nghiệm", "Vật phẩm", "Tiền"]);
    }
}
