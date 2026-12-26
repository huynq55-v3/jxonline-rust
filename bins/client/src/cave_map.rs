//! `KUiCaveMap` — "Phân bố các mê cung sơn động", opened by `[CaveMapBtn]` under the minimap.
//!
//! One fixed picture (`小地图_山洞地图版.ini`) with an animated arrow on the current map. The arrow
//! position is a pixel of the picture, read from `settings\cavelist.ini` (`<map id>_MapPos=x,y`);
//! nothing is computed from world coordinates. As in the original window, any click or key closes it.
//!
//! It shares [`WorldMapState`] with the world map: only one of the two is open at a time, and the
//! modal, Esc and window-exclusivity rules of the world map apply to both.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::files::Files;
use crate::jx_features::WorldMapState;
use crate::ui::{load_spr_frame, load_spr_frames, parse_ini, Ini};
use crate::ui_manager::{UiLayer, UiPointerState, UiSurface, UiSurfaceKind};

const LAYOUT: &str = "小地图_山洞地图版";
const DEFAULT_IMAGE: &str = r"\Spr\Ui3\小地图\打怪向导山洞图.spr";
const DEFAULT_SIGN: &str = r"\Spr\Ui3\小地图\arrow.spr";

#[derive(Component)]
pub struct CaveMapOverlay;

#[derive(Component)]
pub struct CaveMapSign {
    frames: Vec<Handle<Image>>,
    interval_ms: u128,
    size: Vec2,
    /// Map id -> pixel of the picture.
    positions: HashMap<i32, Vec2>,
}

/// `<map id>_MapPos=x,y` of `cavelist.ini`. `x = -1` means that the map is not on the picture.
fn parse_positions(text: &str) -> HashMap<i32, Vec2> {
    parse_ini(text)
        .iter()
        .filter(|s| s.name.eq_ignore_ascii_case("List"))
        .flat_map(|s| &s.keys)
        .filter_map(|(key, value)| {
            let id = key.strip_suffix("_mappos")?.parse().ok()?;
            let (x, y) = value.split_once(',')?;
            let pos = Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?);
            (pos.x != -1.0).then_some((id, pos))
        })
        .collect()
}

/// Top-left corner of the arrow: centred on the point and above it.
fn sign_top_left(pos: Vec2, size: Vec2) -> Vec2 {
    Vec2::new(pos.x - (size.x / 2.0).floor(), pos.y - size.y - 10.0)
}

fn image_path(ini: &Ini, section: &str, default: &str) -> String {
    ini.find(section).and_then(|s| s.str("Image")).unwrap_or(default).to_string()
}

/// `false` when the data tree has no picture for this window.
pub fn available(files: &Files) -> bool {
    files.exists(&image_path(&Ini::load(files, LAYOUT), "CaveMap", DEFAULT_IMAGE))
}

/// Spawns the hidden window. Without its picture there is nothing to show, so nothing is spawned.
pub fn spawn_cave_map_ui(commands: &mut Commands, files: &Files, images: &mut Assets<Image>) {
    let ini = Ini::load(files, LAYOUT);
    let Some(picture) = load_spr_frame(files, images, &image_path(&ini, "CaveMap", DEFAULT_IMAGE), 0) else {
        return;
    };
    let size = |section: &str, default: Vec2| {
        let r = ini.rect(section);
        if r.w > 0.0 && r.h > 0.0 { Vec2::new(r.w, r.h) } else { default }
    };
    let window = size("CaveMap", Vec2::new(754.0, 578.0));
    let sign_path = image_path(&ini, "Sign", DEFAULT_SIGN);
    let sign = CaveMapSign {
        frames: load_spr_frames(files, images, &sign_path),
        interval_ms: files.spr(&sign_path).map_or(1, |s| s.interval.max(1)).into(),
        size: size("Sign", Vec2::splat(10.0)),
        positions: files
            .text(r"\settings\cavelist.ini")
            .map(|t| parse_positions(&t))
            .unwrap_or_default(),
    };
    if sign.positions.is_empty() {
        warn!("no settings/cavelist.ini: the cave map cannot show the current map");
    }

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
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
            CaveMapOverlay,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(window.x),
                    height: Val::Px(window.y),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(picture),
            ))
            .with_children(|map| {
                map.spawn((
                    Node { position_type: PositionType::Absolute, ..default() },
                    ImageNode::default(),
                    Visibility::Hidden,
                    sign,
                ));
            });
        });
}

pub fn update_cave_map(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    audio: Res<Audio>,
    mut wm: ResMut<WorldMapState>,
    mut pointer: ResMut<UiPointerState>,
    mut overlay: Query<&mut Node, (With<CaveMapOverlay>, Without<CaveMapSign>)>,
    mut signs: Query<(&CaveMapSign, &mut Node, &mut ImageNode, &mut Visibility)>,
) {
    // `active_modal` is set before the UI systems run, so the click that opens the map cannot close
    // it in the same frame. A dialog on top of the map keeps its own clicks.
    if wm.open && wm.cave && pointer.active_modal == Some(UiSurfaceKind::WorldMapModal) {
        let clicked = mouse.any_just_released([MouseButton::Left, MouseButton::Right]);
        // Esc belongs to `ui_manager::handle_escape_key`, which closes all windows.
        let key = keys.get_just_pressed().any(|k| *k != KeyCode::Escape);
        if clicked || key {
            wm.open = false;
            pointer.consume_left();
            pointer.consume_right();
            audio.play_ui(UiSound::WndOpenClose);
        }
    }

    let shown = wm.open && wm.cave;
    let display = if shown { Display::Flex } else { Display::None };
    for mut node in &mut overlay {
        if node.display != display {
            node.display = display;
        }
    }
    if !shown {
        return;
    }
    for (sign, mut node, mut image, mut visibility) in &mut signs {
        let pos = sign.positions.get(&wm.current_world).filter(|_| !sign.frames.is_empty());
        let Some(&pos) = pos else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let at = sign_top_left(pos, sign.size);
        node.left = Val::Px(at.x);
        node.top = Val::Px(at.y);
        let frame = (time.elapsed().as_millis() / sign.interval_ms) as usize % sign.frames.len();
        if image.image != sign.frames[frame] {
            image.image = sign.frames[frame].clone();
        }
        *visibility = Visibility::Inherited;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_skip_other_keys_and_maps_that_are_not_on_the_picture() {
        let p = parse_positions("[List]\n1=a\\b\n1_name=X\n1_MapPos=195,314\n2_MapPos=-1,-1\n[Other]\n3_MapPos=1,2\n");
        assert_eq!(p, HashMap::from([(1, Vec2::new(195.0, 314.0))]));
    }

    #[test]
    fn arrow_stands_above_its_point() {
        assert_eq!(sign_top_left(Vec2::new(195.0, 314.0), Vec2::splat(10.0)), Vec2::new(190.0, 294.0));
    }

    fn map_world() -> (World, Schedule) {
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<ButtonInput<KeyCode>>();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.insert_resource(Audio::silent());
        world.insert_resource(WorldMapState { open: true, cave: true, current_world: 1 });
        world.insert_resource(UiPointerState {
            active_modal: Some(UiSurfaceKind::WorldMapModal),
            ..default()
        });
        world.spawn((Node { display: Display::None, ..default() }, CaveMapOverlay));
        world.spawn((
            Node::default(),
            ImageNode::default(),
            Visibility::Hidden,
            CaveMapSign {
                frames: vec![Handle::default()],
                interval_ms: 65,
                size: Vec2::splat(10.0),
                positions: HashMap::from([(1, Vec2::new(195.0, 314.0))]),
            },
        ));
        let mut schedule = Schedule::default();
        schedule.add_systems(update_cave_map);
        (world, schedule)
    }

    fn overlay_display(world: &mut World) -> Display {
        world.query_filtered::<&Node, With<CaveMapOverlay>>().single(world).unwrap().display
    }

    #[test]
    fn shows_the_arrow_only_on_a_map_of_the_list() {
        let (mut world, mut schedule) = map_world();
        schedule.run(&mut world);
        assert_eq!(overlay_display(&mut world), Display::Flex);
        let (node, vis) = world.query_filtered::<(&Node, &Visibility), With<CaveMapSign>>().single(&world).unwrap();
        assert_eq!((node.left, node.top, *vis), (Val::Px(190.0), Val::Px(294.0), Visibility::Inherited));

        world.resource_mut::<WorldMapState>().current_world = 999;
        schedule.run(&mut world);
        let vis = world.query_filtered::<&Visibility, With<CaveMapSign>>().single(&world).unwrap();
        assert_eq!(*vis, Visibility::Hidden);
    }

    #[test]
    fn any_click_or_key_closes_but_not_the_click_that_opened_it() {
        for button in [MouseButton::Left, MouseButton::Right] {
            let (mut world, mut schedule) = map_world();
            let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(button);
            mouse.release(button);
            // The frame that opens the map: the pointer state was computed before.
            world.resource_mut::<UiPointerState>().active_modal = None;
            schedule.run(&mut world);
            assert!(world.resource::<WorldMapState>().open);

            world.resource_mut::<UiPointerState>().active_modal = Some(UiSurfaceKind::WorldMapModal);
            schedule.run(&mut world);
            assert!(!world.resource::<WorldMapState>().open);
            assert_eq!(overlay_display(&mut world), Display::None);
        }
        for (key, open) in [(KeyCode::KeyG, false), (KeyCode::Escape, true)] {
            let (mut world, mut schedule) = map_world();
            world.resource_mut::<ButtonInput<KeyCode>>().press(key);
            schedule.run(&mut world);
            assert_eq!(world.resource::<WorldMapState>().open, open, "{key:?}");
        }
    }

    #[test]
    fn leaves_the_world_map_alone() {
        let (mut world, mut schedule) = map_world();
        world.resource_mut::<WorldMapState>().cave = false;
        world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyA);
        schedule.run(&mut world);
        assert!(world.resource::<WorldMapState>().open);
        assert_eq!(overlay_display(&mut world), Display::None);
    }

    /// The three files are optional in a data tree made before this window.
    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn client_data_has_the_picture_and_the_positions() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let files = Files::scan_with_pak(&root, None);
        if !files.exists(DEFAULT_IMAGE) {
            return;
        }
        let ini = Ini::load(&files, LAYOUT);
        assert_eq!(ini.find("CaveMap").and_then(|s| s.str("Image")), Some(DEFAULT_IMAGE));
        let r = ini.rect("CaveMap");
        assert_eq!((r.w, r.h), (754.0, 578.0));
        assert!(files.spr(DEFAULT_IMAGE).is_some());
        assert_eq!(files.spr(DEFAULT_SIGN).unwrap().frames.len(), 6);
        let positions = parse_positions(&files.text(r"\settings\cavelist.ini").expect("cavelist.ini"));
        assert_eq!(positions[&1], Vec2::new(195.0, 314.0));
        for (id, p) in &positions {
            assert!(p.x < r.w && p.y < r.h, "map {id} at {p} is outside of the picture");
        }
    }
}
