//! Người chơi gần đó, từ `Ui/ui3/tuyen_trach_phu_can_ngoan_gia.ini` của client SHXT 2006.
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::bitmap_font::BitmapText;
use crate::files::Files;
use crate::module::ModulesOn;
use crate::team_ui::TeamState;
use crate::ui::{load_spr_frame, Ini, Rect4};
use crate::ui_kit::{
    hit_test_opt, spawn_spr_button_from_ini, wheel_line_delta, ScrollListState, UiButtonClicked,
    UiWindow, UiWindowCloseBtn, UiWindowClosed,
};
use crate::ui_manager::{UiLayer, UiPointerState, UiSurface, UiSurfaceKind};
use crate::{Form, Net};

pub const NEARBY_WINDOW_ID: &str = "nearby";
const REFRESH_BTN_TAG: &str = "nearby_refresh";

const ROWS: usize = 9;
const COLUMNS: usize = 3;
const CELLS: usize = ROWS * COLUMNS;

pub(crate) fn scroll_offset(current: usize, count: usize, delta: f32) -> usize {
    let mut list = ScrollListState::new(ROWS);
    list.offset = current;
    list.set_total(count.div_ceil(COLUMNS));
    if delta != 0.0 {
        list.scroll_wheel(delta);
    }
    list.offset
}

#[derive(Component)]
pub struct NearbyRoot;
#[derive(Component)]
pub struct NearbyRow(usize);
#[derive(Component)]
pub struct NearbyButton {
    action: i32,
}

#[derive(Resource)]
pub struct NearbyLayout {
    ini: Ini,
}

fn node(r: Rect4) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(r.x),
        top: Val::Px(r.y),
        width: Val::Px(r.w),
        height: Val::Px(r.h),
        ..default()
    }
}

fn command(action: i32, target: Option<u32>, can_invite: bool) -> Option<String> {
    let id = target?;
    match action {
        TRADE => Some(format!("trade {id}")),
        4 if can_invite => Some(format!("team_invite {id}")),
        9 => Some(format!("pk_revenge {id}")),
        _ => None, // Chỉ mở các hành động server đã hỗ trợ.
    }
}

/// `Id` of the trade button in the ini.
const TRADE: i32 = 2;

pub fn spawn(commands: &mut Commands, files: &Files, images: &mut Assets<Image>, modules: &ModulesOn) {
    let ini = Ini::load(files, "tuyen_trach_phu_can_ngoan_gia");
    let main = ini.rect("Main");
    let bg = ini
        .find("Main")
        .and_then(|s| s.str("Image"))
        .and_then(|p| load_spr_frame(files, images, p, 0));
    let close_rect = ini.rect("Close");
    let refresh_rect = ini.rect("Refresh");
    // Main=300 nhưng nút cuối đến y=310 và sprite cao 314: vùng nhận chuột
    // phải chứa cả nút, không chỉ phần Main trong ini.
    let h = [close_rect, refresh_rect]
        .iter()
        .fold(main.h, |h, r| h.max(r.y + r.h));
    let win_ent = commands
        .spawn((
            Node {
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                width: Val::Px(main.w),
                height: Val::Px(h),
                margin: UiRect {
                    left: Val::Px(-main.w / 2.0),
                    top: Val::Px(-h / 2.0),
                    ..default()
                },
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            GlobalZIndex(UiLayer::POPUP - 1),
            UiSurface::new(UiSurfaceKind::NearbyPanel, UiLayer::POPUP - 1),
            UiWindow::new(NEARBY_WINDOW_ID, UiSurfaceKind::NearbyPanel, UiLayer::POPUP - 1),
            NearbyRoot,
        ))
        .id();
    commands.entity(win_ent).with_children(|panel| {
        if let Some(bg) = bg {
            panel.spawn((
                node(Rect4 {
                    x: 0.0,
                    y: 0.0,
                    w: main.w,
                    h: 314.0,
                }),
                ImageNode::new(bg),
            ));
        }
        let list = ini.rect("PlayerList");
        for i in 0..CELLS {
            panel.spawn((
                node(Rect4 {
                    x: list.x + (i % COLUMNS) as f32 * list.w / COLUMNS as f32,
                    y: list.y + (i / COLUMNS) as f32 * list.h / ROWS as f32,
                    w: list.w / COLUMNS as f32,
                    h: list.h / ROWS as f32,
                }),
                BitmapText::label("", 12.0, ini.color("PlayerList", "Color")),
                BackgroundColor(Color::NONE),
                NearbyRow(i),
            ));
        }
        let close_btn = spawn_spr_button_from_ini(
            panel,
            files,
            images,
            ini.find("Close"),
            close_rect,
            "nearby_close",
            UiSurfaceKind::NearbyPanel,
        );
        panel
            .commands()
            .entity(close_btn)
            .insert(UiWindowCloseBtn { window: win_ent });
        spawn_spr_button_from_ini(
            panel,
            files,
            images,
            ini.find("Refresh"),
            refresh_rect,
            REFRESH_BTN_TAG,
            UiSurfaceKind::NearbyPanel,
        );
        let actions = ini.find("InterPlayerAction");
        for i in 0..ini.num("InterPlayerAction", "Count") as usize {
            let id = actions
                .and_then(|s| s.num(&format!("{i}_Id")))
                .unwrap_or(0.0) as i32;
            if id == TRADE && !modules.has(crate::trade_ui::ID) {
                continue;
            }
            let label = actions
                .and_then(|s| s.str(&format!("{i}_Name")))
                .unwrap_or("");
            let section = format!("ActionBtn_{i}");
            panel.spawn((
                node(ini.rect(&section)),
                BitmapText::label(label.trim(), 14.0, Color::WHITE),
                BackgroundColor(Color::NONE),
                NearbyButton { action: id },
            ));
        }
    });
    commands.insert_resource(NearbyLayout { ini });
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    f: Res<Form>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut btn_clicks: MessageReader<UiButtonClicked>,
    mut win_closed: MessageReader<UiWindowClosed>,
    mut team: ResMut<TeamState>,
    mut pointer: ResMut<UiPointerState>,
    net: Res<Net>,
    audio: Res<Audio>,
    buttons: Query<(&NearbyButton, &ComputedNode, &UiGlobalTransform)>,
    rows: Query<(&NearbyRow, &ComputedNode, &UiGlobalTransform)>,
) {
    let scroll = wheel_line_delta(&mut wheel);
    if !f.in_game {
        team.nearby_open = false;
        btn_clicks.clear();
        win_closed.clear();
        return;
    }
    for ev in win_closed.read() {
        if ev.id == NEARBY_WINDOW_ID {
            team.nearby_open = false;
        }
    }
    for ev in btn_clicks.read() {
        if ev.tag == REFRESH_BTN_TAG && team.nearby_open {
            let _ = net.tx.send("team_nearby".into());
        }
    }
    if !team.nearby_open || !pointer.allows(UiSurfaceKind::NearbyPanel) {
        return;
    }
    team.nearby_scroll = scroll_offset(team.nearby_scroll, team.nearby.len(), scroll);
    if !mouse.just_released(MouseButton::Left) || !pointer.allows_left(UiSurfaceKind::NearbyPanel) {
        return;
    }
    for (row, cn, tf) in &rows {
        if hit_test_opt(pointer.cursor_phys, cn, tf) {
            team.near_selected = team
                .nearby
                .get(team.nearby_scroll * COLUMNS + row.0)
                .map(|p| p.id);
            pointer.consume_left();
            return;
        }
    }
    let action = buttons
        .iter()
        .find_map(|(b, cn, tf)| hit_test_opt(pointer.cursor_phys, cn, tf).then_some(b.action));
    if let Some(action) = action {
        if let Some(cmd) = command(action, team.near_selected, team.can_invite(&f.role)) {
            let _ = net.tx.send(cmd);
        }
        pointer.consume_left();
        audio.play_ui(UiSound::WndOpenClose);
    }
}

pub fn sync(
    team: Res<TeamState>,
    layout: Res<NearbyLayout>,
    f: Res<Form>,
    pointer: Res<UiPointerState>,
    mut roots: Query<(&mut UiWindow, &mut Node), With<NearbyRoot>>,
    mut rows: Query<(&NearbyRow, &mut BitmapText, &mut BackgroundColor), Without<NearbyButton>>,
    mut buttons: Query<
        (
            &NearbyButton,
            &ComputedNode,
            &UiGlobalTransform,
            &mut BitmapText,
            &mut BackgroundColor,
        ),
        Without<NearbyRow>,
    >,
) {
    let open = team.nearby_open && f.in_game;
    let display = if open { Display::Flex } else { Display::None };
    for (mut win, mut n) in &mut roots {
        if win.open != open {
            win.open = open;
        }
        if n.display != display {
            n.display = display;
        }
    }
    for (row, mut text, mut bg) in &mut rows {
        let person = team.nearby.get(team.nearby_scroll * COLUMNS + row.0);
        let label = person.map(|p| p.row_label()).unwrap_or_default();
        if text.text != label {
            text.text = label;
        }
        let selected = person.is_some_and(|p| team.near_selected == Some(p.id));
        let color = layout
            .ini
            .color("PlayerList", if selected { "SelColor" } else { "Color" });
        if text.color != color {
            text.color = color;
        }
        let color = if selected {
            layout.ini.color("PlayerList", "SelItemBgColor")
        } else {
            Color::NONE
        };
        if bg.0 != color {
            bg.0 = color;
        }
    }
    for (button, cn, tf, mut text, mut bg) in &mut buttons {
        let enabled =
            command(button.action, team.near_selected, team.can_invite(&f.role)).is_some();
        let hot = enabled
            && pointer.allows(UiSurfaceKind::NearbyPanel)
            && hit_test_opt(pointer.cursor_phys, cn, tf);
        let color = if !enabled {
            Color::srgb_u8(115, 115, 115)
        } else if hot {
            Color::srgb_u8(255, 247, 112)
        } else {
            Color::srgb_u8(202, 230, 171)
        };
        if text.color != color {
            text.color = color;
        }
        let color = if hot {
            Color::srgba(0.6, 0.5, 0.3, 0.3)
        } else {
            Color::NONE
        };
        if bg.0 != color {
            bg.0 = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrolling_stays_put_without_wheel_and_clamps_after_refresh() {
        assert_eq!(scroll_offset(2, 40, 0.0), 2);
        assert_eq!(scroll_offset(2, 40, 1.0), 1);
        assert_eq!(scroll_offset(2, 40, -1.0), 3);
        assert_eq!(scroll_offset(9, 40, 0.0), 5);
        assert_eq!(scroll_offset(2, 5, 0.0), 0);
    }
    #[test]
    fn actions_require_selection_and_keep_unsupported_features_closed() {
        assert_eq!(command(2, Some(7), false).as_deref(), Some("trade 7"));
        assert_eq!(command(4, Some(7), true).as_deref(), Some("team_invite 7"));
        assert_eq!(command(9, Some(7), false).as_deref(), Some("pk_revenge 7"));
        assert_eq!(command(4, Some(7), false), None);
        for action in [1, 2, 3, 4, 5, 6, 8, 9] {
            assert_eq!(command(action, None, true), None);
        }
        for action in [1, 3, 5, 6, 8] {
            assert_eq!(command(action, Some(7), true), None);
        }
    }
    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn original_layout_and_sprites_are_available() {
        let files = Files::scan(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client"),
        );
        let ini = Ini::load(&files, "tuyen_trach_phu_can_ngoan_gia");
        let main = ini.rect("Main");
        assert_eq!((main.w, main.h), (433.0, 300.0));
        assert_eq!(ini.num("PlayerList", "NumColumn"), COLUMNS as f32);
        for section in ["Main", "Refresh", "Close"] {
            let path = ini.find(section).unwrap().str("Image").unwrap();
            assert!(files.spr(path).is_some(), "{path}");
        }
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.insert_resource(files);
        world.init_resource::<Assets<Image>>();
        world.init_resource::<TeamState>();
        world.insert_resource(Form {
            in_game: true,
            ..Default::default()
        });
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<UiPointerState>();
        world
            .run_system_once(
                |mut commands: Commands, files: Res<Files>, mut images: ResMut<Assets<Image>>| {
                    spawn(&mut commands, &files, &mut images, &ModulesOn::of(&["trade"]));
                },
            )
            .unwrap();
        {
            let mut team = world.resource_mut::<TeamState>();
            for line in [
                "team_near_begin",
                "team_near 7 12 Nguoi_Thu",
                "team_near_end",
            ] {
                assert!(team.handle_line(line));
            }
            team.nearby_open = true;
        }
        world.run_system_once(sync).unwrap();
        assert!(world
            .query::<(&NearbyRow, &BitmapText)>()
            .iter(&world)
            .any(|(row, text)| row.0 == 0 && text.text == "Nguoi Thu (12)"));
        assert_eq!(
            world
                .query_filtered::<&Node, With<NearbyRoot>>()
                .single(&world)
                .unwrap()
                .display,
            Display::Flex
        );
        let trade_buttons = |world: &mut World| world.query::<&NearbyButton>().iter(world).filter(|b| b.action == TRADE).count();
        assert_eq!(trade_buttons(&mut world), 1);
        world
            .run_system_once(|mut commands: Commands, files: Res<Files>, mut images: ResMut<Assets<Image>>| {
                spawn(&mut commands, &files, &mut images, &ModulesOn::default());
            })
            .unwrap();
        assert_eq!(trade_buttons(&mut world), 1, "a second window without the module has no trade button");
        let second = world.query_filtered::<Entity, With<NearbyRoot>>().iter(&world).max().unwrap();
        world.entity_mut(second).despawn();
        world.resource_mut::<TeamState>().nearby_open = false;
        world.run_system_once(sync).unwrap();
        assert_eq!(
            world
                .query_filtered::<&Node, With<NearbyRoot>>()
                .single(&world)
                .unwrap()
                .display,
            Display::None
        );
    }
}
