//! Quest Guide & Task Journal window (`F12`), matching JX Online `KUiTaskNote`
//! (`Ui/ui3/任务记事.ini` and its `System`/`Personal` sub-pages).

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::bitmap_font::BitmapText;
use crate::dialog_ui::DialogState;
use crate::files::Files;
use crate::hud_ui::{
    HudActions, UiBlocker, BG_CLOSE, BG_PANEL, BORDER_GOLD, TEXT_GOLD, TEXT_MAIN, TEXT_MUTED,
};
use crate::ui::{load_spr_frame, load_spr_frames, Ini, Rect4};
use crate::ui_manager::{UiLayer, UiPointerState, UiSurface, UiSurfaceKind};
use crate::Form;
use jx_data::quest_coord::{self, Waypoint};
use crate::jx_features::WorldMapState;
use crate::minimap::MinimapState;

const TEXT_JADE: Color = Color::srgb_u8(140, 228, 168);
const TEXT_AMBER: Color = Color::srgb_u8(255, 206, 92);
const TEXT_CYAN: Color = Color::srgb_u8(126, 214, 245);

const INI_MAIN: &str = "任务记事";
const INI_SYSTEM: &str = "任务记事-系统任务分页";
const INI_PERSONAL: &str = "任务记事-个人记事分页";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuestTab {
    Bulletin,
    #[default]
    System,
    Personal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientQuestEntry {
    pub status: String,
    pub title: String,
    pub location: String,
    pub desc: String,
    pub waypoints: Vec<Waypoint>,
}

#[derive(Resource, Default)]
pub struct QuestJournalState {
    pub open: bool,
    pub tab: QuestTab,
    pub scroll_y: f32,
    pub entries: Vec<ClientQuestEntry>,
    pub notes: Vec<String>,
    pub incoming_entries: Vec<ClientQuestEntry>,
    pub incoming_notes: Vec<String>,
    pub dirty: bool,
}

impl QuestJournalState {
    pub fn push_incoming_quest(&mut self, rest: &str) {
        let mut parts = rest.splitn(5, '|');
        let status = parts.next().unwrap_or("ready").trim().to_string();
        let title = parts.next().unwrap_or("").trim().to_string();
        let location = parts.next().unwrap_or("").trim().to_string();
        let desc = parts.next().unwrap_or("").trim().to_string();
        let waypoints = quest_coord::parse_waypoints(parts.next().unwrap_or(""));
        if !title.is_empty() {
            self.incoming_entries.push(ClientQuestEntry {
                status,
                title,
                location,
                desc,
                waypoints,
            });
        }
    }

    pub fn push_incoming_note(&mut self, rest: &str) {
        let s = rest.trim();
        if !s.is_empty() {
            self.incoming_notes.push(s.to_string());
        }
    }

    pub fn commit_incoming(&mut self) {
        let next_entries = std::mem::take(&mut self.incoming_entries);
        let next_notes = std::mem::take(&mut self.incoming_notes);
        if self.entries != next_entries || self.notes != next_notes {
            self.entries = next_entries;
            self.notes = next_notes;
            self.dirty = true;
        }
    }
}

#[derive(Clone, Debug)]
struct BtnSpec {
    rect: Rect4,
    image: String,
    up: usize,
    down: usize,
    over: usize,
}

#[derive(Clone, Debug)]
struct QuestLayout {
    main: Rect4,
    main_img: String,
    close: BtnSpec,
    bulletin: BtnSpec,
    system: BtnSpec,
    personal: BtnSpec,
    page: Rect4,
    page_img: String,
    list: Rect4,
    delete: BtnSpec,
    save: BtnSpec,
}

fn read_btn(ini: &Ini, section: &str, fallback_rect: Rect4, fallback_img: &str, checkbox: bool) -> BtnSpec {
    let sec = ini.find(section);
    let rect = sec
        .map(|s| s.rect())
        .filter(|r| r.w > 0.0 && r.h > 0.0)
        .unwrap_or(fallback_rect);
    let image = sec
        .and_then(|s| s.str("Image"))
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_img)
        .to_string();
    let (def_up, def_down, def_over) = if checkbox { (1, 0, 0) } else { (0, 1, 2) };
    let up = sec.and_then(|s| s.num("Up")).map(|v| v as usize).unwrap_or(def_up);
    let down = sec.and_then(|s| s.num("Down")).map(|v| v as usize).unwrap_or(def_down);
    let over = sec.and_then(|s| s.num("Over")).map(|v| v as usize).unwrap_or(def_over);
    BtnSpec { rect, image, up, down, over }
}

fn rect4(x: f32, y: f32, w: f32, h: f32) -> Rect4 {
    Rect4 { x, y, w, h }
}

impl QuestLayout {
    fn load(files: &Files) -> Self {
        let main_ini = Ini::load(files, INI_MAIN);
        let sys_ini = Ini::load(files, INI_SYSTEM);
        let per_ini = Ini::load(files, INI_PERSONAL);

        let main = main_ini
            .find("Main")
            .map(|s| s.rect())
            .filter(|r| r.w > 0.0 && r.h > 0.0)
            .unwrap_or_else(|| rect4(182.0, 100.0, 433.0, 300.0));
        let main_img = main_ini
            .find("Main")
            .and_then(|s| s.str("Image"))
            .unwrap_or(r"\Spr\Ui3\任务记事\任务记事.spr")
            .to_string();

        let page = sys_ini
            .find("Main")
            .map(|s| s.rect())
            .filter(|r| r.w > 0.0 && r.h > 0.0)
            .unwrap_or_else(|| rect4(18.0, 42.0, 397.0, 255.0));
        let page_img = sys_ini
            .find("Main")
            .and_then(|s| s.str("Image"))
            .unwrap_or(r"\Spr\Ui3\任务记事\任务记事－分页.spr")
            .to_string();

        let list_outer = sys_ini.find("List").map(|s| s.rect()).unwrap_or_else(|| rect4(2.0, 2.0, 395.0, 233.0));
        let list_inner = sys_ini.find("List_List").map(|s| s.rect()).filter(|r| r.w > 0.0 && r.h > 0.0).unwrap_or_else(|| rect4(2.0, 0.0, 382.0, 233.0));
        let list = rect4(
            list_outer.x + list_inner.x,
            list_outer.y + list_inner.y,
            list_inner.w,
            list_inner.h,
        );

        Self {
            main,
            main_img,
            close: read_btn(&main_ini, "CloseBtn", rect4(209.0, 277.0, 205.0, 19.0), r"\spr\Ui3\任务记事\任务记事－关闭.spr", false),
            bulletin: read_btn(&main_ini, "BulletinBtn", rect4(19.0, 24.0, 133.0, 18.0), r"\spr\Ui3\任务记事\游戏更新历史.spr", true),
            system: read_btn(&main_ini, "SystemBtn", rect4(152.0, 24.0, 129.0, 18.0), r"\spr\Ui3\任务记事\游戏任务记录.spr", true),
            personal: read_btn(&main_ini, "PersonalBtn", rect4(281.0, 24.0, 129.0, 18.0), r"\spr\Ui3\任务记事\个人游戏记事.spr", true),
            page,
            page_img,
            list,
            delete: read_btn(&sys_ini, "DeleteBtn", rect4(1.0, 235.0, 191.0, 19.0), r"\spr\Ui3\任务记事\任务记事－删除.spr", false),
            save: read_btn(&per_ini, "SaveBtn", rect4(1.0, 235.0, 191.0, 19.0), r"\spr\Ui3\任务记事\任务记事－保存.spr", false),
        }
    }
}

pub const WINDOW_SIZE: Vec2 = Vec2::new(433.0, 300.0);

/// Returns true when `p` (local to the Quest panel) lies on a draggable bare frame area.
pub fn is_bare_at(p: Vec2) -> bool {
    let inside = |x: f32, y: f32, w: f32, h: f32| p.x >= x && p.x < x + w && p.y >= y && p.y < y + h;
    if p.x < 0.0 || p.y < 0.0 || p.x >= WINDOW_SIZE.x || p.y >= WINDOW_SIZE.y {
        return false;
    }
    let on_tabs = inside(19.0, 24.0, 391.0, 18.0);
    let on_page = inside(18.0, 42.0, 397.0, 233.0);
    let on_bottom_btns = inside(18.0, 275.0, 397.0, 22.0);
    !(on_tabs || on_page || on_bottom_btns)
}

#[derive(Component)]
pub struct QuestPanel;

#[derive(Component)]
pub struct QuestBodyViewport;

#[derive(Component)]
pub struct QuestBody;

#[derive(Component)]
pub struct QuestCoordButton {
    coord: (i32, i32),
    world: Option<i32>,
    map_name: String,
    was_hot: bool,
    pressed_here: bool,
}

#[derive(Clone)]
struct CoordContext {
    world: i32,
    names: Vec<(i32, String)>,
    bounds: Option<(f32, f32, f32, f32)>,
}

fn inside_bounds(x: i32, y: i32, bounds: Option<(f32, f32, f32, f32)>) -> bool {
    bounds.is_some_and(|(left, top, right, bottom)| {
        let (x, y) = (x as f32 * 256.0 + 128.0, y as f32 * 512.0 + 256.0);
        x >= left && x < right && y >= top && y < bottom
    })
}

fn map_names(files: &Files) -> Vec<(i32, String)> {
    let mut names = Vec::new();
    if let Some(text) = files.text("settings/MapList.ini") {
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let id = key.strip_suffix("_name").unwrap_or(&key).parse::<i32>();
            let Ok(id) = id else { continue };
            let raw = value.trim().rsplit(['\\', '/']).next().unwrap_or("");
            for name in [
                raw.to_string(),
                crate::minimap::display_map_name_str(raw),
                crate::vi::map_name(raw),
            ] {
                if !name.is_empty() {
                    names.push((id, name));
                }
            }
        }
    }
    names
}

fn coord_targets(text: &str, waypoints: &[Waypoint], ctx: &CoordContext) -> Vec<QuestCoordButton> {
    quest_coord::mapped_coordinates(text, &ctx.names)
        .into_iter()
        .map(|(point, inferred)| {
            let mut candidates: Vec<_> = waypoints
                .iter()
                .filter(|p| p.x == point.x && p.y == point.y)
                .map(|p| p.world)
                .collect();
            candidates.sort_unstable();
            candidates.dedup();
            let explicit = match candidates.as_slice() {
                [world] => Some(*world),
                [] => None,
                _ => inferred.filter(|world| candidates.contains(world)),
            };
            let prefix = quest_coord::normalize_map(&text[..point.range.start]);
            let named = ctx.names.iter().any(|(_, name)| {
                let name = quest_coord::normalize_map(name);
                !name.is_empty() && format!(" {prefix} ").contains(&format!(" {name} "))
            });
            let unnamed =
                candidates.is_empty() && inferred.is_none() && !named && !prefix.contains("ban do");
            // No named map: accept only coordinates inside the current map's bounds.
            let world = explicit.or(inferred).or_else(|| {
                (unnamed && inside_bounds(point.x, point.y, ctx.bounds)).then_some(ctx.world)
            });
            let map_name = world
                .and_then(|id| {
                    ctx.names
                        .iter()
                        .find(|(wid, _)| *wid == id)
                        .map(|(_, n)| crate::minimap::display_map_name_str(n))
                })
                .unwrap_or_else(|| {
                    world.map_or("không xác định".into(), |w| format!("Bản đồ {w}"))
                });
            QuestCoordButton {
                coord: (point.x, point.y),
                world,
                map_name,
                was_hot: false,
                pressed_here: false,
            }
        })
        .collect()
}

fn spawn_coord_buttons(
    parent: &mut ChildSpawnerCommands,
    text: &str,
    waypoints: &[Waypoint],
    ctx: &CoordContext,
) {
    let targets = coord_targets(text, waypoints, ctx);
    if targets.is_empty() {
        return;
    }
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(4.0),
            row_gap: Val::Px(2.0),
            ..default()
        })
        .with_children(|row| {
            for target in targets {
                let same = target.world == Some(ctx.world);
                row.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(4.0), Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(if same {
                        Color::srgb(0.12, 0.25, 0.20)
                    } else {
                        Color::srgb(0.12, 0.12, 0.12)
                    }),
                ))
                .with_children(|button| {
                    button.spawn(BitmapText::label(
                        format!("({}, {})", target.coord.0, target.coord.1),
                        11.5,
                        if same { TEXT_CYAN } else { TEXT_MUTED },
                    ));
                })
                .insert(target);
            }
        });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QuestBtnKind {
    Close,
    Tab(QuestTab),
    Delete,
    Save,
}

#[derive(Component)]
pub struct QuestBtn {
    kind: QuestBtnKind,
    frames: Vec<Handle<Image>>,
    up: usize,
    down: usize,
    over: usize,
    was_hot: bool,
}

fn abs_node(r: Rect4) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(r.x),
        top: Val::Px(r.y),
        width: Val::Px(r.w),
        height: Val::Px(r.h),
        ..default()
    }
}

fn spawn_spr_btn(
    parent: &mut ChildSpawnerCommands,
    files: &Files,
    images: &mut Assets<Image>,
    spec: &BtnSpec,
    kind: QuestBtnKind,
    initial_frame: usize,
) {
    let frames = load_spr_frames(files, images, &spec.image);
    let img_node = frames
        .get(initial_frame)
        .or_else(|| frames.first())
        .cloned()
        .map(ImageNode::new)
        .unwrap_or_else(|| ImageNode::solid_color(BG_CLOSE));
    parent.spawn((
        abs_node(spec.rect),
        img_node,
        QuestBtn {
            kind,
            frames,
            up: spec.up,
            down: spec.down,
            over: spec.over,
            was_hot: false,
        },
    ));
}

pub fn spawn_quest_panel(
    commands: &mut Commands,
    files: &Files,
    images: &mut Assets<Image>,
) {
    let layout = QuestLayout::load(files);
    let main_bg = load_spr_frame(files, images, &layout.main_img, 0);
    let page_bg = load_spr_frame(files, images, &layout.page_img, 0);

    let mut root = commands.spawn((
        Node {
            display: Display::None,
            ..abs_node(layout.main)
        },
        GlobalZIndex(UiLayer::DOCK_LEFT),
        UiBlocker,
        UiSurface::new(UiSurfaceKind::QuestPanel, UiLayer::DOCK_LEFT),
        QuestPanel,
    ));
    if let Some(bg) = main_bg {
        root.insert(ImageNode::new(bg));
    } else {
        root.insert((BackgroundColor(BG_PANEL), BorderColor::all(BORDER_GOLD)));
    }

    root.with_children(|w| {
        spawn_spr_btn(w, files, images, &layout.bulletin, QuestBtnKind::Tab(QuestTab::Bulletin), layout.bulletin.up);
        spawn_spr_btn(w, files, images, &layout.system, QuestBtnKind::Tab(QuestTab::System), layout.system.down);
        spawn_spr_btn(w, files, images, &layout.personal, QuestBtnKind::Tab(QuestTab::Personal), layout.personal.up);

        let mut page = w.spawn(abs_node(layout.page));
        if let Some(bg) = page_bg {
            page.insert(ImageNode::new(bg));
        }
        page.with_children(|p| {
            p.spawn((
                Node {
                    overflow: Overflow::clip(),
                    ..abs_node(layout.list)
                },
                QuestBodyViewport,
            ))
            .with_children(|vp| {
                vp.spawn((
                    Node {
                        width: Val::Px(layout.list.w),
                        padding: UiRect::all(Val::Px(6.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    },
                    QuestBody,
                ));
            });

            spawn_spr_btn(p, files, images, &layout.delete, QuestBtnKind::Delete, layout.delete.up);
            spawn_spr_btn(p, files, images, &layout.save, QuestBtnKind::Save, layout.save.up);
        });

        // Spawn CloseBtn after the sub-page so it sits on top at (209, 277).
        spawn_spr_btn(w, files, images, &layout.close, QuestBtnKind::Close, layout.close.up);
    });
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct QuestCoordInput<'w, 's> {
    world: Res<'w, WorldMapState>,
    ui: Res<'w, crate::hud_ui::InGameUiState>,
    buttons: Query<
        'w,
        's,
        (
            &'static mut QuestCoordButton,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static mut BackgroundColor,
        ),
    >,
}

fn activate_coord(
    target: &QuestCoordButton,
    world: i32,
    current_name: &str,
    minimap: &mut MinimapState,
    chat: &mut crate::chat_ui::ChatState,
) {
    if target.world == Some(world) {
        minimap.pending_move_coord = Some(target.coord);
    } else {
        chat.push_sys(format!(
            "Không thể đi tới {}: bạn đang ở {}. Tọa độ ({}, {}).",
            target.map_name,
            crate::minimap::display_map_name_str(current_name),
            target.coord.0,
            target.coord.1
        ));
    }
}

pub fn update_quest_input(
    hotkeys: crate::hotkeys::Hotkeys,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    f: Res<Form>,
    dialog: Res<DialogState>,
    mut minimap: ResMut<MinimapState>,
    mut chat: ResMut<crate::chat_ui::ChatState>,
    mut actions: ResMut<HudActions>,
    mut state: ResMut<QuestJournalState>,
    mut ui_pointer: ResMut<UiPointerState>,
    audio: Res<Audio>,
    mut btn_q: Query<(&mut QuestBtn, &ComputedNode, &UiGlobalTransform, &mut ImageNode, &mut Node)>,
    vp_q: Query<(&ComputedNode, &UiGlobalTransform), With<QuestBodyViewport>>,
    body_q: Query<&ComputedNode, With<QuestBody>>,
    mut coords: QuestCoordInput,
) {
    if !f.in_game || dialog.open || dialog.dead {
        for (mut target, ..) in &mut coords.buttons {
            target.pressed_here = false;
            target.was_hot = false;
        }
        return;
    }

    let allow_keys = !chat.typing && !minimap.blocks_keyboard() && ui_pointer.active_modal.is_none();
    if (allow_keys && hotkeys.pressed(crate::hotkeys::HotkeyAction::ToggleQuests)) || std::mem::take(&mut actions.toggle_quests) {
        state.open = !state.open;
        if state.open {
            state.dirty = true;
        }
        audio.play_ui(UiSound::WndOpenClose);
    }

    if !state.open {
        for (mut target, ..) in &mut coords.buttons {
            target.pressed_here = false;
            target.was_hot = false;
        }
        return;
    }

    let phys_cursor = if ui_pointer.allows(UiSurfaceKind::QuestPanel) {
        ui_pointer.cursor_phys
    } else {
        None
    };

    // Scroll quest body with mouse wheel when hovering over the list viewport.
    if let Some(pt) = phys_cursor {
        let over_vp = vp_q
            .iter()
            .any(|(cn, tf)| cn.size.x > 0.0 && cn.contains_point(*tf, pt));
        if over_vp {
            let vp_h = vp_q.iter().next().map(|(cn, _)| cn.size.y).unwrap_or(233.0);
            let body_h = body_q.iter().next().map(|cn| cn.size.y).unwrap_or(0.0);
            let max_scroll = (body_h - vp_h).max(0.0);
            for ev in wheel.read() {
                let dy = match ev.unit {
                    MouseScrollUnit::Line => ev.y * 24.0,
                    MouseScrollUnit::Pixel => ev.y,
                };
                state.scroll_y = (state.scroll_y - dy).clamp(0.0, max_scroll);
            }
        }
    }

    let pressed = mouse.pressed(MouseButton::Left) && ui_pointer.allows_left(UiSurfaceKind::QuestPanel);
    let released = mouse.just_released(MouseButton::Left) && ui_pointer.allows_left(UiSurfaceKind::QuestPanel);

    let start_press = mouse.just_pressed(MouseButton::Left);
    let allow_press = start_press && ui_pointer.allows_left(UiSurfaceKind::QuestPanel);
    let release_anywhere = mouse.just_released(MouseButton::Left);
    let over_viewport =
        phys_cursor.is_some_and(|pt| vp_q.iter().any(|(cn, tf)| cn.contains_point(*tf, pt)));
    for (mut target, cn, tf, mut bg) in &mut coords.buttons {
        let hot = over_viewport
            && cn.size.x > 0.0
            && phys_cursor.is_some_and(|pt| cn.contains_point(*tf, pt));
        let same = target.world == Some(coords.world.current_world);
        if hot && !target.was_hot {
            audio.play_ui(UiSound::OverOutgameBtn);
        }
        target.was_hot = hot;
        bg.0 = if hot {
            Color::srgb(0.25, 0.31, 0.28)
        } else if same {
            Color::srgb(0.12, 0.25, 0.20)
        } else {
            Color::srgb(0.12, 0.12, 0.12)
        };
        if start_press {
            target.pressed_here = hot && allow_press;
        }
        if hot && allow_press {
            ui_pointer.consume_left();
        }
        let clicked = hot && released && target.pressed_here;
        if release_anywhere || (!mouse.pressed(MouseButton::Left) && !start_press) {
            target.pressed_here = false;
        }
        if clicked {
            ui_pointer.consume_left();
            activate_coord(
                &target,
                coords.world.current_world,
                &coords.ui.map_name,
                &mut minimap,
                &mut chat,
            );
            break;
        }
    }

    for (mut btn, cn, tf, mut img, mut node) in &mut btn_q {
        let visible = match btn.kind {
            QuestBtnKind::Delete => state.tab == QuestTab::System,
            QuestBtnKind::Save => state.tab == QuestTab::Personal,
            _ => true,
        };
        let want_disp = if visible { Display::Flex } else { Display::None };
        if node.display != want_disp {
            node.display = want_disp;
        }
        if !visible {
            btn.was_hot = false;
            continue;
        }

        let hot = cn.size.x > 0.0 && phys_cursor.is_some_and(|pt| cn.contains_point(*tf, pt));
        if hot && !btn.was_hot {
            audio.play_ui(UiSound::OverOutgameBtn);
        }
        btn.was_hot = hot;

        let frame = match btn.kind {
            QuestBtnKind::Tab(tab) => {
                if state.tab == tab || (hot && pressed) {
                    btn.down
                } else {
                    btn.up
                }
            }
            _ => {
                if hot && pressed {
                    btn.down
                } else if hot {
                    btn.over
                } else {
                    btn.up
                }
            }
        };
        if let Some(h) = btn.frames.get(frame).or_else(|| btn.frames.first()) {
            if img.image != *h {
                img.image = h.clone();
            }
        }

        if hot && released {
            ui_pointer.consume_left();
            match btn.kind {
                QuestBtnKind::Close => {
                    state.open = false;
                    audio.play_ui(UiSound::WndOpenClose);
                }
                QuestBtnKind::Tab(tab) => {
                    if state.tab != tab {
                        state.tab = tab;
                        state.scroll_y = 0.0;
                        state.dirty = true;
                        audio.play_ui(UiSound::OverOutgameBtn);
                    }
                }
                QuestBtnKind::Delete | QuestBtnKind::Save => {
                    audio.play_ui(UiSound::OverOutgameBtn);
                }
            }
        }
    }
}

fn status_badge(status: &str) -> (&'static str, Color) {
    match status {
        "active" => ("[Đang làm]", TEXT_AMBER),
        "ready" => ("[Có thể nhận]", TEXT_JADE),
        "done" => ("[Hoàn thành]", TEXT_CYAN),
        _ => ("[Chưa đủ cấp]", TEXT_MUTED),
    }
}

pub fn sync_quest_ui(
    mut commands: Commands,
    f: Res<Form>,
    mut state: ResMut<QuestJournalState>,
    files: Res<Files>,
    minimap: Res<MinimapState>,
    world: Res<WorldMapState>,
    ui: Res<crate::hud_ui::InGameUiState>,
    mut cached_names: Local<Option<Vec<(i32, String)>>>,
    mut last_map: Local<Option<(i32, String, Option<(f32, f32, f32, f32)>)>>,
    mut panel_q: Query<&mut Node, With<QuestPanel>>,
    mut body_q: Query<(Entity, Option<&Children>, &mut Node), (With<QuestBody>, Without<QuestPanel>)>,
) {
    if !f.in_game {
        return;
    }
    let key = (world.current_world, ui.map_name.clone(), minimap.world_bounds);
    if last_map.as_ref() != Some(&key) {
        state.dirty = true;
        *last_map = Some(key);
    }
    let want_disp = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut panel_q {
        if node.display != want_disp {
            node.display = want_disp;
        }
    }
    if !state.open {
        return;
    }

    let Ok((body_entity, children, mut body_node)) = body_q.single_mut() else {
        return;
    };
    let want_top = Val::Px(-state.scroll_y);
    if body_node.top != want_top {
        body_node.top = want_top;
    }

    if !state.dirty {
        return;
    }
    state.dirty = false;

    if let Some(ch) = children {
        for child in ch.iter() {
            commands.entity(child).despawn();
        }
    }

    let mut names = cached_names
        .get_or_insert_with(|| map_names(&files))
        .clone();
    let current_label = crate::minimap::display_map_name_str(&ui.map_name);
    names.push((world.current_world, current_label));
    names.push((world.current_world, ui.map_name.clone()));
    let ctx = CoordContext {
        world: world.current_world,
        names,
        bounds: minimap.world_bounds,
    };

    let wrap_w = 370.0;
    let list_green = Color::srgb_u8(218, 255, 165);
    commands.entity(body_entity).with_children(|body| match state.tab {
        QuestTab::System => {
            let active_entries: Vec<&ClientQuestEntry> = state
                .entries
                .iter()
                .filter(|q| q.status != "done")
                .collect();

            if active_entries.is_empty() {
                body.spawn((
                    BitmapText::label("Hiện không có nhiệm vụ nào chưa hoàn thành.", 12.0, list_green)
                        .wrapped(wrap_w),
                ));
            } else {
                for q in active_entries {
                    let (badge, badge_color) = status_badge(&q.status);
                    body.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::bottom(Val::Px(6.0)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(2.0),
                            ..default()
                        },
                    ))
                    .with_children(|card| {
                        card.spawn((
                            BitmapText::label(format!("{badge} {}", q.title), 12.0, badge_color)
                                .wrapped(wrap_w),
                        ));
                        if !q.location.is_empty() {
                            card.spawn((
                                BitmapText::label(format!("Vị trí: {}", q.location), 11.5, TEXT_GOLD)
                                    .wrapped(wrap_w),
                            ));
                        }
                        spawn_coord_buttons(card, &q.location, &q.waypoints, &ctx);
                        if !q.desc.is_empty() {
                            card.spawn((
                                BitmapText::label(q.desc.clone(), 11.5, list_green)
                                    .wrapped(wrap_w),
                            ));
                            spawn_coord_buttons(card, &q.desc, &[], &ctx);
                        }
                    });
                }
            }
        }
        QuestTab::Personal => {
            if state.notes.is_empty() {
                body.spawn((
                    BitmapText::label("Chưa có ghi chú cá nhân nào.", 12.0, list_green)
                        .wrapped(wrap_w),
                ));
            } else {
                for note in &state.notes {
                    body.spawn((
                        BitmapText::label(note.clone(), 12.0, list_green)
                            .wrapped(wrap_w),
                    ));
                    spawn_coord_buttons(body, note, &[], &ctx);
                }
            }
        }
        QuestTab::Bulletin => {
            let done_entries: Vec<&ClientQuestEntry> = state
                .entries
                .iter()
                .filter(|q| q.status == "done")
                .collect();
            if done_entries.is_empty() {
                body.spawn((
                    BitmapText::label("Chưa có nhiệm vụ nào hoàn thành.", 12.0, list_green)
                        .wrapped(wrap_w),
                ));
            } else {
                for q in done_entries {
                    body.spawn((
                        BitmapText::label(format!("[Hoàn thành] {}", q.title), 12.0, TEXT_CYAN)
                            .wrapped(wrap_w),
                    ));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn context() -> CoordContext {
        CoordContext {
            world: 81,
            names: vec![
                (81, "Võ Đang Phái".into()),
                (84, "Tử Tiêu Đại Điện".into()),
                (90, "Phục Ngưu Sơn Đông".into()),
            ],
            bounds: Some((180.0 * 256.0, 170.0 * 512.0, 250.0 * 256.0, 230.0 * 512.0)),
        }
    }

    #[test]
    fn quest_protocol_accepts_legacy_and_optional_waypoints() {
        let mut state = QuestJournalState::default();
        state.push_incoming_quest("active|A|Võ Đang Phái (210,195)|Đi tới cổng");
        state.push_incoming_quest(
            "active|A|Cửa vào Tử Tiêu Đại Điện (210,195)|Đi tới cổng|81:210,195;bad;90:227,216",
        );
        state.commit_incoming();
        assert!(state.entries[0].waypoints.is_empty());
        assert_eq!(state.entries[0].desc, "Đi tới cổng");
        assert_eq!(
            state.entries[1].waypoints,
            vec![
                Waypoint {
                    world: 81,
                    x: 210,
                    y: 195
                },
                Waypoint {
                    world: 90,
                    x: 227,
                    y: 216
                }
            ]
        );
        let buttons = coord_targets(
            &state.entries[1].location,
            &state.entries[1].waypoints,
            &context(),
        );
        assert_eq!(buttons[0].world, Some(81)); // metadata overrides indoor name
    }

    #[test]
    fn identical_coordinates_on_different_maps_remain_distinct() {
        let points=vec![Waypoint {world:81,x:210,y:195},Waypoint {world:84,x:210,y:195}];
        let targets=coord_targets("Võ Đang Phái (210,195); Tử Tiêu Đại Điện (210,195)",&points,&context());
        assert_eq!(targets.iter().map(|b|b.world).collect::<Vec<_>>(),[Some(81),Some(84)]);
        assert_eq!(coord_targets("(210,195)",&points,&context())[0].world,None);
    }

    #[test]
    fn quest_coordinate_maps_and_unnamed_bounds() {
        let ctx = context();
        let targets = coord_targets(
            "Cửa vào Tử Tiêu Đại Điện: Võ Đang Phái (210,195), (212,196)",
            &[],
            &ctx,
        );
        assert_eq!(
            targets.iter().map(|b| b.world).collect::<Vec<_>>(),
            [Some(81), Some(81)]
        );
        assert_eq!(
            coord_targets("Phục Ngưu Sơn Đông (227,216)", &[], &ctx)[0].world,
            Some(90)
        );
        assert_eq!(
            coord_targets("Ghi chú: đi tới (210,195)", &[], &ctx)[0].world,
            Some(81)
        );
        assert_eq!(coord_targets("(900,900)", &[], &ctx)[0].world, None);
        let unknown_door="Cửa vào Tử Tiêu Đại Điện: Ngoại thành chưa có tên (210,195)";
        assert_eq!(coord_targets(unknown_door,&[],&ctx)[0].world,None);
        assert_eq!(coord_targets(unknown_door,&[Waypoint {world:81,x:210,y:195}],&ctx)[0].world,Some(81));
        let mut no_bounds = ctx.clone();
        no_bounds.bounds = None;
        assert_eq!(coord_targets("(210,195)", &[], &no_bounds)[0].world, None);
        let mut other = ctx;
        other.world = 84;
        assert_ne!(targets[0].world, Some(other.world));
        assert!(coord_targets("0/5 3/10 10/20 168-176", &[], &other).is_empty());
    }

    #[test]
    fn quest_coordinate_click_queues_only_same_map() {
        let mut minimap = MinimapState::default();
        let mut chat = crate::chat_ui::ChatState::default();
        let target = coord_targets("Võ Đang Phái (210,195)", &[], &context()).remove(0);
        activate_coord(&target, 81, "武当派", &mut minimap, &mut chat);
        assert_eq!(minimap.pending_move_coord.take(), Some((210, 195)));
        activate_coord(&target, 84, "紫霄大殿", &mut minimap, &mut chat);
        assert_eq!(minimap.pending_move_coord, None);
    }
    fn quest_input_world(
        cursor: Vec2,
        surface: UiSurfaceKind,
        current_world: i32,
        button_center: Vec2,
    ) -> (World, Schedule) {
        use bevy::math::Affine2;
        let mut world = World::new();
        world.insert_resource(Form {
            in_game: true,
            ..default()
        });
        world.insert_resource(Audio::silent());
        world.init_resource::<ButtonInput<KeyCode>>();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<Messages<MouseWheel>>();
        world.init_resource::<DialogState>();
        world.init_resource::<MinimapState>();
        world.init_resource::<crate::chat_ui::ChatState>();
        world.init_resource::<HudActions>();
        world.insert_resource(QuestJournalState {
            open: true,
            ..default()
        });
        world.insert_resource(WorldMapState {
            current_world,
            ..default()
        });
        world.init_resource::<crate::hud_ui::InGameUiState>();
        world.insert_resource(UiPointerState {
            cursor_phys: Some(cursor),
            top_surface: Some(surface),
            ..default()
        });
        world.spawn((
            QuestBodyViewport,
            ComputedNode {
                size: Vec2::splat(100.0),
                ..default()
            },
            UiGlobalTransform::default(),
        ));
        world.spawn((QuestBody, ComputedNode::default()));
        let button = coord_targets("Võ Đang Phái (210,195)", &[], &context()).remove(0);
        world.spawn((
            button,
            ComputedNode {
                size: Vec2::splat(20.0),
                ..default()
            },
            UiGlobalTransform::from(Affine2::from_translation(button_center)),
            BackgroundColor::default(),
        ));
        let mut schedule = Schedule::default();
        schedule.add_systems(update_quest_input);
        (world, schedule)
    }

    #[test]
    fn quest_input_consumes_visible_click_and_rejects_clipped_or_covered_targets() {
        for (cursor, surface, current_world, expected, consumed) in [
            (
                Vec2::ZERO,
                UiSurfaceKind::QuestPanel,
                81,
                Some((210, 195)),
                true,
            ),
            (
                Vec2::new(0.0, 70.0),
                UiSurfaceKind::QuestPanel,
                81,
                None,
                false,
            ),
            (Vec2::ZERO, UiSurfaceKind::QuestPanel, 84, None, true),
            (Vec2::ZERO, UiSurfaceKind::InventoryPanel, 81, None, false),
        ] {
            let (mut world, mut schedule) =
                quest_input_world(cursor, surface, current_world, cursor);
            world
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
            world
                .resource_mut::<ButtonInput<MouseButton>>()
                .release(MouseButton::Left);
            schedule.run(&mut world);
            assert_eq!(
                world.resource::<MinimapState>().pending_move_coord,
                expected
            );
            assert_eq!(world.resource::<UiPointerState>().left_consumed, consumed);
        }
    }

    #[test]
    fn dragging_release_onto_coordinate_does_not_activate_it() {
        let (mut world, mut schedule) = quest_input_world(
            Vec2::new(0.0, 70.0),
            UiSurfaceKind::QuestPanel,
            81,
            Vec2::ZERO,
        );
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        schedule.run(&mut world);
        world.resource_mut::<UiPointerState>().cursor_phys = Some(Vec2::ZERO);
        {
            let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear();
            mouse.release(MouseButton::Left);
        }
        schedule.run(&mut world);
        assert_eq!(world.resource::<MinimapState>().pending_move_coord, None);
    }

    #[test]
    fn coordinate_requires_press_and_release_on_same_button_and_cancels_for_modal() {
        for modal in [false, true] {
            let (mut world, mut schedule) =
                quest_input_world(Vec2::ZERO, UiSurfaceKind::QuestPanel, 81, Vec2::ZERO);
            world
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
            schedule.run(&mut world);
            assert_eq!(world.resource::<MinimapState>().pending_move_coord, None);
            assert!(world.resource::<UiPointerState>().left_consumed);
            world.resource_mut::<ButtonInput<MouseButton>>().clear();
            if modal {
                world.resource_mut::<DialogState>().open = true;
                schedule.run(&mut world);
                world.resource_mut::<DialogState>().open = false;
            }
            world.resource_mut::<UiPointerState>().left_consumed = false;
            world
                .resource_mut::<ButtonInput<MouseButton>>()
                .release(MouseButton::Left);
            schedule.run(&mut world);
            assert_eq!(
                world.resource::<MinimapState>().pending_move_coord,
                if modal { None } else { Some((210, 195)) }
            );
        }
    }
    #[test]
    fn changing_world_refreshes_journal_even_when_closed() {
        let mut world = World::new();
        world.insert_resource(Form {
            in_game: true,
            ..default()
        });
        world.insert_resource(Files::scan(std::path::Path::new(
            "/tmp/jx593-no-client-fixture",
        )));
        world.init_resource::<QuestJournalState>();
        world.init_resource::<MinimapState>();
        world.init_resource::<WorldMapState>();
        world.init_resource::<crate::hud_ui::InGameUiState>();
        let mut schedule = Schedule::default();
        schedule.add_systems(sync_quest_ui);
        schedule.run(&mut world);
        world.resource_mut::<QuestJournalState>().dirty = false;
        world.resource_mut::<WorldMapState>().current_world = 84;
        schedule.run(&mut world);
        assert!(world.resource::<QuestJournalState>().dirty);
    }

    #[test]
    fn system_and_personal_tabs_spawn_each_coordinate_button() {
        let mut world = World::new();
        world.insert_resource(Form {
            in_game: true,
            ..default()
        });
        world.insert_resource(Files::scan(std::path::Path::new(
            "/tmp/jx593-no-client-fixture",
        )));
        let mut state = QuestJournalState {
            open: true,
            dirty: true,
            ..default()
        };
        state.push_incoming_quest("active|A|Võ Đang Phái (210,195), (212,196); Phục Ngưu Sơn Đông (227,216)|Đi tới (215,195), tiến độ 0/5|81:210,195;81:212,196;90:227,216");
        state.push_incoming_note("Võ Đang Phái (219,192), (213,189). Bộ đếm 3/10");
        state.commit_incoming();
        world.insert_resource(state);
        let mut minimap = MinimapState::default();
        minimap.world_bounds = context().bounds;
        world.insert_resource(minimap);
        world.insert_resource(WorldMapState {
            current_world: 81,
            ..default()
        });
        world.insert_resource(crate::hud_ui::InGameUiState {
            map_name: "Võ Đang Phái".into(),
            ..default()
        });
        world.spawn((QuestPanel, Node::default()));
        world.spawn((QuestBody, Node::default()));
        let mut schedule = Schedule::default();
        schedule.add_systems(sync_quest_ui);
        schedule.run(&mut world);
        assert_eq!(world.query::<&QuestCoordButton>().iter(&world).count(), 4);
        assert!(world.query::<&BitmapText>().iter(&world).any(|t|t.text=="(227, 216)" && t.color==TEXT_MUTED));
        assert!(world.query::<&BitmapText>().iter(&world).any(|t|t.text=="(210, 195)" && t.color==TEXT_CYAN));
        {
            let mut state = world.resource_mut::<QuestJournalState>();
            state.tab = QuestTab::Personal;
            state.dirty = true;
        }
        schedule.run(&mut world);
        assert_eq!(world.query::<&QuestCoordButton>().iter(&world).count(), 2);
        assert!(world
            .query::<&QuestCoordButton>()
            .iter(&world)
            .all(|b| b.world == Some(81)));
        assert_eq!(WINDOW_SIZE, Vec2::new(433.0, 300.0));
    }
    #[test]
    fn quest_state_commit_incoming_marks_dirty() {
        let mut st = QuestJournalState::default();
        st.push_incoming_quest("active|Nhiệm vụ A|Ba Lăng|Nói chuyện với Dã Tẩu");
        st.push_incoming_note("Ghi chú 1");
        st.commit_incoming();
        assert!(st.dirty);
        assert_eq!(st.entries.len(), 1);
        assert_eq!(st.notes, vec!["Ghi chú 1"]);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn quest_layout_matches_shxt_2006_ini() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let files = Files::scan(&root);
        let layout = QuestLayout::load(&files);
        assert_eq!((layout.main.w, layout.main.h), (433.0, 300.0));
        assert_eq!((layout.page.w, layout.page.h), (397.0, 255.0));
        assert_eq!((layout.close.rect.x, layout.close.rect.y, layout.close.rect.w, layout.close.rect.h), (209.0, 277.0, 205.0, 19.0));
        assert_eq!((layout.bulletin.rect.x, layout.bulletin.rect.w), (19.0, 133.0));
        assert_eq!((layout.system.rect.x, layout.system.rect.w), (152.0, 129.0));
        assert_eq!((layout.personal.rect.x, layout.personal.rect.w), (281.0, 129.0));
        assert_eq!((layout.delete.rect.x, layout.delete.rect.y, layout.delete.rect.w), (1.0, 235.0, 191.0));
        assert_eq!((layout.save.rect.x, layout.save.rect.y, layout.save.rect.w), (1.0, 235.0, 191.0));
    }
}
