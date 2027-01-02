//! Compact dark-green flat Auto-Play settings panel UI (`auto_ui.rs`).
//!
//! Keeps all existing Auto-Play settings and `P0Btn` actions inside a tighter
//! `276x340 px` footprint using shared `ui_kit` primitives (`UiWindow`,
//! `TabBarState`, `wheel_line_delta`).

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use crate::bitmap_font::{Align, BitmapText};
use crate::files::Files;
use crate::hud_ui::SkillCatalog;
use crate::p0_ui::{AutoPlayTab, P0Btn, P0PanelRoot, P0State};
use crate::ui::{load_spr_frame, load_spr_frames, Ini, Rect4};
use crate::ui_kit::{wheel_line_delta, TabBarState, UiWindow};
use crate::ui_manager::{UiLayer, UiLayoutMetrics, UiPointerState, UiSurface, UiSurfaceKind};
use jx_auto::PickupFilter;

/// Compact panel footprint (down from legacy `312x464` sprite panel).
pub const AUTO_PANEL_SIZE: Vec2 = Vec2::new(276.0, 340.0);
const AUTO_SCROLL_STEP_PX: f32 = 24.0;

// Shared compact dark-green translucent flat palette (matches `Công cụ thử`).
pub(crate) const FLAT_PANEL_BG: Color = Color::srgba_u8(12, 22, 18, 232);
pub(crate) const FLAT_HEADER_BG: Color = Color::srgba_u8(18, 34, 28, 240);
pub(crate) const FLAT_BORDER: Color = Color::srgb_u8(54, 88, 72);
pub(crate) const FLAT_DIVIDER: Color = Color::srgba_u8(62, 102, 82, 150);
pub(crate) const FLAT_BTN_BG: Color = Color::srgba_u8(20, 36, 30, 238);
pub(crate) const FLAT_BTN_BORDER: Color = Color::srgb_u8(56, 92, 76);
pub(crate) const FLAT_BTN_ACTIVE: Color = Color::srgb_u8(46, 98, 66);
pub(crate) const FLAT_BTN_ACTIVE_BORDER: Color = Color::srgb_u8(108, 174, 130);
pub(crate) const FLAT_BTN_GOLD: Color = Color::srgb_u8(86, 74, 26);
pub(crate) const FLAT_BTN_DANGER: Color = Color::srgba_u8(94, 34, 30, 238);
pub(crate) const FLAT_TEXT_GOLD: Color = Color::srgb_u8(226, 204, 118);
pub(crate) const FLAT_TEXT_LABEL: Color = Color::srgb_u8(188, 208, 194);
pub(crate) const FLAT_TEXT_MAIN: Color = Color::srgb_u8(232, 244, 236);
pub(crate) const FLAT_TEXT_MUTED: Color = Color::srgb_u8(144, 166, 152);

const TAB_LABELS: [&str; 5] = ["Hồi", "Nhặt", "Đánh", "Khác", "D.Tẩu"];

pub fn auto_is_bare_at(p: Vec2) -> bool {
    if p.x < 0.0 || p.y < 0.0 || p.x >= AUTO_PANEL_SIZE.x || p.y >= AUTO_PANEL_SIZE.y {
        return false;
    }
    let inside = |x: f32, y: f32, w: f32, h: f32| p.x >= x && p.x < x + w && p.y >= y && p.y < y + h;
    // Title bar right close button, tab strip, scrollable body, and footer buttons are interactive.
    !(inside(AUTO_PANEL_SIZE.x - 28.0, 2.0, 26.0, 22.0)
        || inside(6.0, 26.0, AUTO_PANEL_SIZE.x - 12.0, 22.0)
        || inside(4.0, 50.0, AUTO_PANEL_SIZE.x - 8.0, AUTO_PANEL_SIZE.y - 82.0)
        || inside(6.0, AUTO_PANEL_SIZE.y - 28.0, AUTO_PANEL_SIZE.x - 12.0, 24.0))
}

#[derive(Component)]
pub struct AutoSettingsPanelRoot;

#[derive(Component)]
pub struct AutoPageScroll;

#[derive(Clone, Debug)]
pub(crate) struct AutoPlayLayout {
    pub main: Rect4,
    pub main_img: String,
    pub tab_img: String,
    pub tabs: [Rect4; 4],
    pub page: Rect4,
    pub start_rect: Rect4,
    pub start_img: String,
    pub stop_img: String,
    pub hide_rect: Rect4,
    pub hide_img: String,
}

impl AutoPlayLayout {
    pub fn load(files: &Files) -> Self {
        let ini = Ini::load(files, "UiAutoPlay");
        let rect_or = |sec: &str, def: Rect4| {
            ini.find(sec)
                .map(|s| s.rect())
                .filter(|r| r.w > 0.0 && r.h > 0.0)
                .unwrap_or(def)
        };
        let str_or = |sec: &str, def: &str| {
            ini.find(sec)
                .and_then(|s| s.str("Image"))
                .unwrap_or(def)
                .to_string()
        };
        let main = rect_or("Main", Rect4 { x: 244.0, y: 64.0, w: 320.0, h: 444.0 });
        let main_img = str_or("Main", r"\Spr\Ui\UiAutoPlay\bg.spr");
        let tab_img = str_or("RecoveryBtn", r"\Spr\Ui\UiAutoPlay\tab.spr");
        let tabs = [
            rect_or("RecoveryBtn", Rect4 { x: 9.0, y: 39.0, w: 72.0, h: 24.0 }),
            rect_or("PickBtn", Rect4 { x: 83.0, y: 39.0, w: 72.0, h: 24.0 }),
            rect_or("FightBtn", Rect4 { x: 157.0, y: 39.0, w: 72.0, h: 24.0 }),
            rect_or("OtherBtn", Rect4 { x: 231.0, y: 39.0, w: 72.0, h: 24.0 }),
        ];
        let page = rect_or("Page", Rect4 { x: 8.0, y: 68.0, w: 296.0, h: 358.0 });
        let start_rect = rect_or("UnActiveText", Rect4 { x: 12.0, y: 432.0, w: 130.0, h: 26.0 });
        let start_img = str_or("UnActiveText", r"\Spr\Ui\UiAutoPlay\btn_start.spr");
        let stop_img = str_or("ActiveText", r"\Spr\Ui\UiAutoPlay\btn_stop.spr");
        let hide_rect = rect_or("CloseText", Rect4 { x: 170.0, y: 432.0, w: 130.0, h: 26.0 });
        let hide_img = str_or("CloseText", r"\Spr\Ui\UiAutoPlay\btn_hide.spr");
        Self {
            main,
            main_img,
            tab_img,
            tabs,
            page,
            start_rect,
            start_img,
            stop_img,
            hide_rect,
            hide_img,
        }
    }
}

#[derive(Default)]
pub(crate) struct AutoUiArt {
    pub layout: Option<AutoPlayLayout>,
    pub bg: Option<Handle<Image>>,
    pub tab_frames: Vec<Handle<Image>>,
    pub start: Option<Handle<Image>>,
    pub stop: Option<Handle<Image>>,
    pub hide: Option<Handle<Image>>,
}

impl AutoUiArt {
    pub fn ensure_loaded(&mut self, files: &Files, images: &mut Assets<Image>) {
        if self.layout.is_none() {
            let al = AutoPlayLayout::load(files);
            self.bg = load_spr_frame(files, images, &al.main_img, 0);
            self.tab_frames = load_spr_frames(files, images, &al.tab_img);
            self.start = load_spr_frame(files, images, &al.start_img, 0);
            self.stop = load_spr_frame(files, images, &al.stop_img, 0);
            self.hide = load_spr_frame(files, images, &al.hide_img, 0);
            self.layout = Some(al);
        }
    }
}

/// Convert [`AutoPlayTab`] into a `ui_kit::TabBarState`.
pub fn tab_bar_state(active: AutoPlayTab) -> TabBarState {
    let mut bar = TabBarState::new(AutoPlayTab::ALL.len());
    let idx = AutoPlayTab::ALL
        .iter()
        .position(|(t, _, _)| *t == active)
        .unwrap_or(0);
    bar.select(idx);
    bar
}

/// Scroll the Auto-Play settings page using `ui_kit::wheel_line_delta`.
pub fn scroll_auto_page(
    pointer: Res<UiPointerState>,
    mut wheel: MessageReader<MouseWheel>,
    mut q: Query<&mut ScrollPosition, With<AutoPageScroll>>,
) {
    if !pointer.allows(UiSurfaceKind::AutoSettingsPanel) {
        wheel.clear();
        return;
    }
    let dy = wheel_line_delta(&mut wheel) * AUTO_SCROLL_STEP_PX;
    if dy.abs() > f32::EPSILON {
        for mut sp in &mut q {
            sp.y = (sp.y - dy).max(0.0);
        }
    }
}

fn on_off(b: bool) -> String {
    if b {
        "Bật".to_string()
    } else {
        "Tắt".to_string()
    }
}

fn spawn_flat_btn(
    parent: &mut ChildSpawnerCommands,
    label: impl Into<String>,
    action: P0Btn,
    active: bool,
    bg_override: Option<Color>,
    font_px: f32,
) {
    let bg = bg_override.unwrap_or(if active { FLAT_BTN_ACTIVE } else { FLAT_BTN_BG });
    let border = if active { FLAT_BTN_ACTIVE_BORDER } else { FLAT_BTN_BORDER };
    parent
        .spawn((
            action,
            Node {
                padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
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
            b.spawn(BitmapText::label(label, font_px, FLAT_TEXT_MAIN));
        });
}

fn section_header(parent: &mut ChildSpawnerCommands, title: &str, top_gap: f32) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            margin: UiRect::top(Val::Px(top_gap)),
            align_items: AlignItems::Center,
            column_gap: Val::Px(5.0),
            ..default()
        })
        .with_children(|h| {
            h.spawn(BitmapText::label(title, 10.5, FLAT_TEXT_GOLD));
            h.spawn((
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(1.0),
                    ..default()
                },
                BackgroundColor(FLAT_DIVIDER),
            ));
        });
}

fn row_item(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    btn_lbl: String,
    act: P0Btn,
    active: bool,
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|r| {
            r.spawn(BitmapText::label(label, 10.5, FLAT_TEXT_LABEL));
            spawn_flat_btn(r, btn_lbl, act, active, None, 10.0);
        });
}

fn compact_row(parent: &mut ChildSpawnerCommands, items: Vec<(&str, String, P0Btn, bool)>) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|r| {
            for (lbl, val, act, active) in items {
                r.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(3.0),
                    ..default()
                })
                .with_children(|cell| {
                    cell.spawn(BitmapText::label(lbl, 10.0, FLAT_TEXT_LABEL));
                    spawn_flat_btn(cell, val, act, active, None, 9.5);
                });
            }
        });
}

/// Spawn the compact dark-green flat Auto-Play settings panel (`276x340 px`).
pub(crate) fn spawn_auto_panel(
    commands: &mut Commands,
    p0: &P0State,
    catalog: &SkillCatalog,
    layout: &UiLayoutMetrics,
    _art: &AutoUiArt,
) {
    let a = p0.auto.clone();
    let active_tab = p0.auto_tab;
    let tab_bar = tab_bar_state(active_tab);
    let body_w = AUTO_PANEL_SIZE.x - 16.0;

    commands
        .spawn((
            P0PanelRoot,
            AutoSettingsPanelRoot,
            UiWindow::new("auto_settings", UiSurfaceKind::AutoSettingsPanel, UiLayer::DOCK_LEFT)
                .initially_open(true),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(layout.left_dock_top),
                left: Val::Px(layout.left_dock_left),
                width: Val::Px(AUTO_PANEL_SIZE.x),
                min_width: Val::Px(AUTO_PANEL_SIZE.x),
                max_width: Val::Px(AUTO_PANEL_SIZE.x),
                height: Val::Px(AUTO_PANEL_SIZE.y),
                min_height: Val::Px(AUTO_PANEL_SIZE.y),
                max_height: Val::Px(AUTO_PANEL_SIZE.y),
                overflow: Overflow::clip(),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(FLAT_PANEL_BG),
            BorderColor::all(FLAT_BORDER),
            GlobalZIndex(UiLayer::DOCK_LEFT),
            UiSurface::new(UiSurfaceKind::AutoSettingsPanel, UiLayer::DOCK_LEFT),
        ))
        .with_children(|col| {
            // Compact header bar (24px)
            col.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(24.0),
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(0.0)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::bottom(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(FLAT_HEADER_BG),
                BorderColor::all(FLAT_DIVIDER),
            ))
            .with_children(|hdr| {
                hdr.spawn(BitmapText::label("Tự động luyện công [Z]", 11.0, FLAT_TEXT_GOLD));
                spawn_flat_btn(hdr, "X", P0Btn::CloseModals, false, Some(FLAT_BTN_DANGER), 10.0);
            });

            // Single-row compact tab strip (24px)
            col.spawn(Node {
                width: Val::Percent(100.0),
                height: Val::Px(24.0),
                padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                column_gap: Val::Px(4.0),
                align_items: AlignItems::Center,
                border: UiRect::bottom(Val::Px(1.0)),
                ..default()
            })
            .insert(BorderColor::all(FLAT_DIVIDER))
            .with_children(|strip| {
                for (idx, (tab, _, _)) in AutoPlayTab::ALL.into_iter().enumerate() {
                    let is_active = tab_bar.active == idx;
                    let fg = if is_active { FLAT_TEXT_MAIN } else { FLAT_TEXT_LABEL };
                    strip
                        .spawn((
                            Node {
                                flex_grow: 1.0,
                                height: Val::Px(19.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(if is_active { FLAT_BTN_ACTIVE } else { FLAT_BTN_BG }),
                            BorderColor::all(if is_active {
                                FLAT_BTN_ACTIVE_BORDER
                            } else {
                                FLAT_BTN_BORDER
                            }),
                            P0Btn::AutoTab(tab),
                        ))
                        .with_children(|c| {
                            c.spawn(BitmapText {
                                align: Align::Center,
                                ..BitmapText::label(TAB_LABELS[idx], 9.5, fg)
                            });
                        });
                }
            });

            // Scrollable body
            col.spawn((
                AutoPageScroll,
                Node {
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                ScrollPosition::default(),
            ))
            .with_children(|page| {
                match active_tab {
                    AutoPlayTab::Recovery => {
                        section_header(page, "Dược phẩm (% / ms)", 0.0);
                        compact_row(
                            page,
                            vec![
                                ("SL", on_off(a.config.life_enabled), P0Btn::AutoToggleLife, a.config.life_enabled),
                                ("%", format!("{}%", a.config.hp_pct), P0Btn::AutoCycleHpPct, a.config.life_enabled),
                                ("cd", format!("{}ms", a.config.life_cd_ms), P0Btn::AutoCycleLifeCd, a.config.life_enabled),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("NL", on_off(a.config.mana_enabled), P0Btn::AutoToggleMana, a.config.mana_enabled),
                                ("%", format!("{}%", a.config.mp_pct), P0Btn::AutoCycleMpPct, a.config.mana_enabled),
                                ("cd", format!("{}ms", a.config.mana_cd_ms), P0Btn::AutoCycleManaCd, a.config.mana_enabled),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("3 ô", on_off(a.config.combo_life_enabled), P0Btn::AutoToggleComboLife, a.config.combo_life_enabled),
                                ("dừng", format!("{}%", a.config.combo_life_stop_pct), P0Btn::AutoCycleComboStop, a.config.combo_life_enabled),
                                ("gap", format!("{}ms", a.config.combo_life_gap_ms), P0Btn::AutoCycleComboGap, a.config.combo_life_enabled),
                            ],
                        );

                        section_header(page, "Thổ Địa Phù", 4.0);
                        compact_row(
                            page,
                            vec![
                                ("SL<", if a.config.tp_life_less { format!("{}", a.config.tp_life_val) } else { "Tắt".into() }, P0Btn::AutoToggleTpLife, a.config.tp_life_less),
                                ("NL<", if a.config.tp_mana_less { format!("{}", a.config.tp_mana_val) } else { "Tắt".into() }, P0Btn::AutoToggleTpMana, a.config.tp_mana_less),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Hết SL", on_off(a.config.tp_no_blood), P0Btn::AutoToggleTpNoBlood, a.config.tp_no_blood),
                                ("Hết NL", on_off(a.config.tp_no_mana), P0Btn::AutoToggleTpNoMana, a.config.tp_no_mana),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Tiền>", if a.config.tp_high_money { format!("{}v", a.config.tp_high_money_van) } else { "Tắt".into() }, P0Btn::AutoToggleTpHighMoney, a.config.tp_high_money),
                                ("Hư<", if a.config.tp_damage_equip { format!("{}", a.config.tp_damage_dur) } else { "Tắt".into() }, P0Btn::AutoToggleTpDamageEquip, a.config.tp_damage_equip),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Đầy túi", on_off(a.config.tp_bag_full), P0Btn::AutoToggleTpBagFull, a.config.tp_bag_full),
                                ("<18%", on_off(a.config.auto_portal), P0Btn::AutoTogglePortal, a.config.auto_portal),
                            ],
                        );

                        section_header(page, "Tự động", 4.0);
                        compact_row(
                            page,
                            vec![
                                ("Độc", on_off(a.config.anti_poison), P0Btn::AutoToggleAntiPoison, a.config.anti_poison),
                                ("Trở lại", on_off(a.config.return_from_portal), P0Btn::AutoToggleReturnPortal, a.config.return_from_portal),
                                ("chờ", format!("{}s", a.config.return_from_portal_secs), P0Btn::AutoCycleReturnPortalSecs, a.config.return_from_portal),
                            ],
                        );
                    }
                    AutoPlayTab::Pick => {
                        const FILTER_ATTRS: &[(u16, &str)] = &[
                            (85, "Sinh lực"),
                            (89, "Nội lực"),
                            (97, "Sức mạnh"),
                            (98, "Thân pháp"),
                            (99, "Sinh khí"),
                            (100, "Nội công"),
                            (101, "Kháng độc"),
                            (102, "Kháng hỏa"),
                            (103, "Kháng lôi"),
                            (104, "Phòng thủ"),
                            (105, "Kháng băng"),
                            (111, "Tốc chạy"),
                            (115, "Tốc đánh"),
                        ];
                        let (_, cur_attr_lbl) = FILTER_ATTRS[a.filter_attr_idx % FILTER_ATTRS.len()];

                        section_header(page, "Nhặt đồ", 0.0);
                        compact_row(
                            page,
                            vec![
                                ("Nhặt", a.config.pickup.label().into(), P0Btn::AutoCyclePickup, a.config.pickup != PickupFilter::Off),
                                ("Loại", a.config.pick_kind.label().into(), P0Btn::AutoCyclePickKind, a.config.pick_equip),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Thành", on_off(a.config.pick_fight_none), P0Btn::AutoTogglePickFightNone, a.config.pick_fight_none),
                                ("Bạc", on_off(a.config.pick_money), P0Btn::AutoTogglePickMoney, a.config.pick_money),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Dược/VP", on_off(a.config.pick_not_equip), P0Btn::AutoTogglePickNotEquip, a.config.pick_not_equip),
                                ("Chạy nhặt", on_off(a.config.follow_pick), P0Btn::AutoToggleFollowPick, a.config.follow_pick),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Trang bị", on_off(a.config.pick_equip), P0Btn::AutoTogglePickEquip, a.config.pick_equip),
                                ("Giữ TS", on_off(a.config.save_jewelry), P0Btn::AutoToggleSaveJewelry, a.config.save_jewelry),
                            ],
                        );

                        section_header(page, "Lọc thuộc tính", 4.0);
                        compact_row(
                            page,
                            vec![
                                ("Lọc", on_off(a.config.filter_equip_enabled), P0Btn::AutoToggleFilterEquip, a.config.filter_equip_enabled),
                                (cur_attr_lbl, format!(">={}", a.filter_min_val), P0Btn::AutoCycleFilterMin, a.config.filter_equip_enabled),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("TT", cur_attr_lbl.into(), P0Btn::AutoCycleFilterAttr, true),
                                ("", "+".into(), P0Btn::AutoFilterAdd, true),
                                ("", "-".into(), P0Btn::AutoFilterDel, !a.config.filter_magic.is_empty()),
                                ("", "×".into(), P0Btn::AutoFilterDelAll, !a.config.filter_magic.is_empty()),
                            ],
                        );
                        let rules_text = if a.config.filter_magic.is_empty() {
                            "(Trống - luôn nhặt Hoàng Kim)".to_string()
                        } else {
                            a.config
                                .filter_magic
                                .iter()
                                .map(|r| {
                                    let name = FILTER_ATTRS
                                        .iter()
                                        .find(|(id, _)| *id == r.attrib_id)
                                        .map(|(_, n)| *n)
                                        .unwrap_or("TT");
                                    format!("{name}>={}", r.min_value)
                                })
                                .collect::<Vec<_>>()
                                .join(", ")
                        };
                        page.spawn(BitmapText::label(rules_text, 9.5, Color::srgb_u8(186, 232, 162)).wrapped(body_w));
                    }
                    AutoPlayTab::Fight => {
                        let skill_lbl = |sid: u16| -> String {
                            if sid == 0 {
                                "Trống".to_string()
                            } else if let Some(m) = catalog.0.get(&sid) {
                                m.name.clone()
                            } else {
                                format!("#{sid}")
                            }
                        };

                        section_header(page, "Chiến đấu", 0.0);
                        compact_row(
                            page,
                            vec![
                                ("Đánh", on_off(a.config.kill_npc), P0Btn::AutoToggleKillNpc, a.config.kill_npc),
                                ("Gần", if a.config.fight_near { format!("{}px", a.config.fight_near_dist as i32) } else { "Tắt".into() }, P0Btn::AutoToggleFightNear, a.config.fight_near),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Đuổi", on_off(a.config.follow_target), P0Btn::AutoToggleFollowTarget, a.config.follow_target),
                                ("PV", format!("{}px", a.config.radius as i32), P0Btn::AutoCycleRadius, true),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Bỏ bận", on_off(a.config.over_target), P0Btn::AutoToggleOverTarget, a.config.over_target),
                                ("Tâm", on_off(a.config.anchor_radius_enabled), P0Btn::AutoToggleAnchorRadius, a.config.anchor_radius_enabled),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("KC", if a.config.keep_distance > 0.0 { format!("{}px", a.config.keep_distance as i32) } else { "Tắt".into() }, P0Btn::AutoCycleKeepDistance, a.config.keep_distance > 0.0),
                                ("Buff", on_off(a.config.auto_buff), P0Btn::AutoToggleBuff, a.config.auto_buff),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Tiếp", format!("{}px", a.config.fight_near_dist as i32), P0Btn::AutoCycleFightNearDist, a.config.fight_near),
                                ("Auto", if a.state.enabled { "CHẠY".into() } else { "Tắt".into() }, P0Btn::ToggleAuto, a.state.enabled),
                            ],
                        );
                        compact_row(
                            page,
                            vec![
                                ("Chế độ", a.config.buff_mode.label().into(), P0Btn::AutoCycleBuffMode, a.config.buff_mode == jx_auto::BuffMode::BuffOnly),
                                ("Mở", skill_lbl(a.config.opener_skill), P0Btn::AutoCycleOpenerSkill, a.config.opener_skill != 0),
                                ("Boss", skill_lbl(a.config.boss_skill), P0Btn::AutoCycleBossSkill, a.config.boss_skill != 0),
                            ],
                        );
                        for i in 0..5 {
                            let sid = a.config.combat_skills[i];
                            row_item(page, &format!("Chiêu {}:", i + 1), skill_lbl(sid), P0Btn::AutoCycleCombatSkill(i as u8), sid != 0);
                        }
                        section_header(page, "Hỗ trợ & Hào quang (giây)", 4.0);
                        for i in 0..3 {
                            compact_row(
                                page,
                                vec![
                                    ("HT", skill_lbl(a.config.support_skills[i]), P0Btn::AutoCycleSupportSkill(i as u8), a.config.support_skills[i] != 0),
                                    ("lặp", format!("{}s", a.config.support_repeat_ms[i] / 1000), P0Btn::AutoCycleSupportRepeat(i as u8), a.config.support_skills[i] != 0),
                                ],
                            );
                        }
                        for i in 0..3 {
                            compact_row(
                                page,
                                vec![
                                    ("HQ", skill_lbl(a.config.aura_skills[i]), P0Btn::AutoCycleAuraSkill(i as u8), a.config.aura_skills[i] != 0),
                                    ("lặp", format!("{}s", a.config.aura_repeat_ms[i] / 1000), P0Btn::AutoCycleAuraRepeat(i as u8), a.config.aura_skills[i] != 0),
                                ],
                            );
                        }
                        compact_row(
                            page,
                            vec![
                                ("Hồi ĐĐ", if a.config.life_rep_enabled { format!("<{}%", a.config.life_rep_pct) } else { "Tắt".into() }, P0Btn::AutoToggleLifeRep, a.config.life_rep_enabled),
                                ("%", format!("{}%", a.config.life_rep_pct), P0Btn::AutoCycleLifeRepPct, a.config.life_rep_enabled),
                                ("K", if a.config.life_rep_skill == 0 { "Auto".into() } else { format!("#{}", a.config.life_rep_skill) }, P0Btn::AutoCycleLifeRepSkill, a.config.life_rep_enabled),
                            ],
                        );
                    }
                    AutoPlayTab::Other => {
                        section_header(page, "Hành trang & Rương", 0.0);
                        row_item(page, "Về tâm bãi:", on_off(a.config.return_to_anchor), P0Btn::AutoToggleReturn, a.config.return_to_anchor);
                        row_item(page, "Cất đồ rương:", on_off(a.config.stash_items), P0Btn::AutoToggleStashItems, a.config.stash_items);
                        row_item(page, "Cất bạc (giữ 5v):", on_off(a.config.stash_money), P0Btn::AutoToggleStashMoney, a.config.stash_money);
                        row_item(page, "Rút bạc (<2v):", on_off(a.config.withdraw_money), P0Btn::AutoToggleWithdrawMoney, a.config.withdraw_money);
                        row_item(page, "Xếp túi:", if a.config.sort_bag { format!("{}s", a.config.sort_bag_interval_secs) } else { "Tắt".into() }, P0Btn::AutoToggleSortBag, a.config.sort_bag);

                        section_header(page, "Theo sau & Tọa độ", 4.0);
                        row_item(page, "Theo sau:", if a.config.follow_enabled { format!("{}px", a.config.follow_radius as i32) } else { "Tắt".into() }, P0Btn::AutoToggleFollow, a.config.follow_enabled);
                        row_item(page, "PV theo sau:", format!("{}px", a.config.follow_radius as i32), P0Btn::AutoCycleFollowRadius, a.config.follow_enabled);
                        row_item(page, "Đi tọa độ:", if a.config.move_waypoints_enabled { format!("{} điểm", a.config.move_waypoints.len()) } else { "Tắt".into() }, P0Btn::AutoToggleMoveWaypoints, a.config.move_waypoints_enabled);
                        page.spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|r| {
                            spawn_flat_btn(r, "Thêm tọa độ", P0Btn::AutoWaypointAdd, true, None, 9.5);
                            spawn_flat_btn(r, "Xóa hết", P0Btn::AutoWaypointDelAll, false, Some(FLAT_BTN_DANGER), 9.5);
                        });

                        section_header(page, "Tổ đội & Ngựa", 4.0);
                        row_item(page, "Tổ đội:", if a.config.party_enabled { a.config.party_kind.label().into() } else { "Tắt".into() }, P0Btn::AutoToggleParty, a.config.party_enabled);
                        row_item(page, "Chế độ:", a.config.party_kind.label().into(), P0Btn::AutoCyclePartyKind, a.config.party_enabled);
                        row_item(page, "Lên/xuống ngựa:", on_off(a.config.auto_horse), P0Btn::AutoToggleAutoHorse, a.config.auto_horse);

                        section_header(page, "Sửa / Bán / Mua thuốc", 4.0);
                        row_item(page, "Sửa đồ:", on_off(a.config.auto_repair), P0Btn::AutoToggleRepair, a.config.auto_repair);
                        row_item(page, "Bán rác:", on_off(a.config.sell_trash), P0Btn::AutoToggleSellTrash, a.config.sell_trash);
                        row_item(page, "Giữ giá >:", if a.config.save_trash_price > 0 { format!("{}l", a.config.save_trash_price) } else { "Tắt".into() }, P0Btn::AutoCycleSaveTrashPrice, a.config.save_trash_price > 0);
                        row_item(page, "Mua SL:", if a.config.buy_hp_enabled { format!("Giữ {}", a.config.buy_hp_target) } else { "Tắt".into() }, P0Btn::AutoToggleBuyHp, a.config.buy_hp_enabled);
                        row_item(page, "SL giữ:", format!("{}", a.config.buy_hp_target), P0Btn::AutoCycleBuyHpTarget, a.config.buy_hp_enabled);
                        row_item(page, "Mua NL:", if a.config.buy_mp_enabled { format!("Giữ {}", a.config.buy_mp_target) } else { "Tắt".into() }, P0Btn::AutoToggleBuyMp, a.config.buy_mp_enabled);
                        row_item(page, "NL giữ:", format!("{}", a.config.buy_mp_target), P0Btn::AutoCycleBuyMpTarget, a.config.buy_mp_enabled);

                        section_header(page, "Cấu hình", 4.0);
                        let preset_display = if a.preset_editing {
                            format!("{}|", a.preset_name)
                        } else if a.preset_name.is_empty() {
                            "(tên)".to_string()
                        } else {
                            a.preset_name.clone()
                        };
                        row_item(page, "Tên file:", preset_display, P0Btn::AutoFocusPresetInput, a.preset_editing);
                        page.spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|r| {
                            spawn_flat_btn(r, "Xuất", P0Btn::AutoExportConfig, false, Some(FLAT_BTN_GOLD), 9.5);
                            spawn_flat_btn(r, "Nhập", P0Btn::AutoImportConfig, true, None, 9.5);
                            spawn_flat_btn(r, "Reset", P0Btn::AutoResetConfig, false, Some(FLAT_BTN_DANGER), 9.5);
                        });
                        if !a.last_notice.is_empty() {
                            page.spawn(BitmapText::label(a.last_notice.clone(), 9.5, FLAT_TEXT_GOLD).wrapped(body_w));
                        }
                    }
                    AutoPlayTab::DaTau => {
                        let dt_cfg = &a.config.datau;
                        let dt = &p0.datau;
                        section_header(page, "Auto Dã Tẩu", 0.0);
                        compact_row(
                            page,
                            vec![
                                ("Chạy", if dt_cfg.enabled { "Bật".into() } else { "Tắt".into() }, P0Btn::AutoDatauToggle, dt_cfg.enabled),
                                ("", "Tới Dã Tẩu".into(), P0Btn::AutoDatauGoto, true),
                            ],
                        );
                        row_item(
                            page,
                            "Tiền tối đa:",
                            format!("{} vạn", dt_cfg.budget_van),
                            P0Btn::AutoDatauCycleBudget,
                            dt_cfg.budget_van > 0,
                        );
                        compact_row(
                            page,
                            vec![
                                ("Về bãi", on_off(dt_cfg.fallback_train), P0Btn::AutoDatauToggleFallback, dt_cfg.fallback_train),
                                ("", "Lưu bãi".into(), P0Btn::AutoDatauSaveFallback, dt_cfg.fallback_spot.is_some()),
                            ],
                        );
                        let spot_txt = match dt_cfg.fallback_spot {
                            Some((w, x, y)) => format!("Bãi dự phòng: map {w} ({}, {})", x / 256, y / 512),
                            None => "Bãi dự phòng: chưa lưu (bấm Lưu bãi).".to_string(),
                        };
                        page.spawn(BitmapText::label(spot_txt, 9.0, FLAT_TEXT_MUTED).wrapped(body_w));
                        row_item(
                            page,
                            "Tự hủy (mất chuỗi):",
                            on_off(dt_cfg.auto_cancel),
                            P0Btn::AutoDatauToggleAutoCancel,
                            dt_cfg.auto_cancel,
                        );

                        section_header(page, "Ưu tiên 6 phần thưởng (bấm ↑)", 4.0);
                        for (idx, rk) in dt_cfg.reward_priority.iter().enumerate() {
                            row_item(
                                page,
                                &format!("{}. {}", idx + 1, rk.label()),
                                if idx == 0 { "Cao nhất".into() } else { "Đẩy ↑".into() },
                                P0Btn::AutoDatauMoveRewardUp(idx as u8),
                                idx == 0,
                            );
                        }

                        section_header(page, "Trạng thái hiện tại", 4.0);
                        page.spawn(
                            BitmapText::label(
                                format!(
                                    "Ngày: {}/{} · Chuỗi: {} · Hủy còn: {}",
                                    dt.daily_done,
                                    jx_auto::datau::DATAU_DAILY_LIMIT,
                                    dt.streak,
                                    dt.done,
                                ),
                                9.5,
                                FLAT_TEXT_LABEL,
                            )
                            .wrapped(body_w),
                        );
                        let obj_txt = if dt.reward_ready {
                            "Đã xong! Chờ chọn phần thưởng.".to_string()
                        } else if dt.kind == 1 && !dt.task_summary.is_empty() {
                            let price_note = if dt.shop_price > 0 {
                                format!(" (~{}l)", dt.shop_price)
                            } else {
                                String::new()
                            };
                            format!("{}{price_note}", dt.task_summary)
                        } else if dt.kind == 0 || dt.kind == 3 {
                            "Chưa có nhiệm vụ đang chạy.".to_string()
                        } else {
                            format!("Đang làm nhiệm vụ loại {}.", dt.task_kind)
                        };
                        page.spawn(BitmapText::label(obj_txt, 9.5, FLAT_TEXT_GOLD).wrapped(body_w));
                        if !dt.auto_status.is_empty() {
                            page.spawn(
                                BitmapText::label(
                                    format!("Auto: {}", dt.auto_status),
                                    9.5,
                                    Color::srgb_u8(186, 232, 162),
                                )
                                .wrapped(body_w),
                            );
                        }
                    }
                }
                page.spawn(
                    BitmapText::label("Mẹo: F2-F8/chuột phải để gán chiêu, [Z] bật/tắt ngoài thành.", 9.5, FLAT_TEXT_MUTED)
                        .wrapped(body_w),
                );
            });

            // Compact footer bar (26px)
            col.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(26.0),
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    border: UiRect::top(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(FLAT_HEADER_BG),
                BorderColor::all(FLAT_DIVIDER),
            ))
            .with_children(|foot| {
                spawn_flat_btn(
                    foot,
                    if a.state.enabled { "Dừng Auto" } else { "Bắt đầu" },
                    P0Btn::ToggleAuto,
                    !a.state.enabled,
                    Some(if a.state.enabled { FLAT_BTN_DANGER } else { FLAT_BTN_ACTIVE }),
                    10.5,
                );
                spawn_flat_btn(foot, "Ẩn", P0Btn::CloseModals, false, None, 10.5);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_is_bare_at_distinguishes_frame_and_interactive_zones() {
        assert!(!auto_is_bare_at(Vec2::new(-1.0, 10.0)));
        assert!(!auto_is_bare_at(Vec2::new(AUTO_PANEL_SIZE.x, 10.0)));
        // Title bar text area is draggable
        assert!(auto_is_bare_at(Vec2::new(100.0, 10.0)));
        // Close button, tab strip, page body, and footer are interactive
        assert!(!auto_is_bare_at(Vec2::new(AUTO_PANEL_SIZE.x - 12.0, 10.0)));
        assert!(!auto_is_bare_at(Vec2::new(40.0, 36.0)));
        assert!(!auto_is_bare_at(Vec2::new(50.0, 120.0)));
        assert!(!auto_is_bare_at(Vec2::new(50.0, AUTO_PANEL_SIZE.y - 12.0)));
    }

    #[test]
    fn tab_bar_state_tracks_active_auto_tab() {
        assert_eq!(tab_bar_state(AutoPlayTab::Recovery).active, 0);
        assert_eq!(tab_bar_state(AutoPlayTab::Pick).active, 1);
        assert_eq!(tab_bar_state(AutoPlayTab::Fight).active, 2);
        assert_eq!(tab_bar_state(AutoPlayTab::Other).active, 3);
        assert_eq!(tab_bar_state(AutoPlayTab::DaTau).active, 4);
    }
}
