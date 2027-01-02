//! Reusable SHXT window component (`UiWindow`) with automatic `Node::display` sync,
//! `[Main]` + `[Close]` `.ini` spawning, `UiSurface` + `GlobalZIndex`, and unified `Esc` handling.

use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::files::Files;
use crate::ui::{load_spr_frames, Ini, Rect4};
use crate::ui_kit::button::{spawn_spr_button_from_ini, SprButton};
use crate::ui_manager::{UiSurface, UiSurfaceKind};

/// Window shell component managed automatically by [`sync_ui_windows`] and
/// `ui_manager::resolve_ui_pointer` / `ui_manager::handle_escape_key`.
#[derive(Component, Clone, Debug)]
pub struct UiWindow {
    pub id: &'static str,
    pub surface: UiSurfaceKind,
    pub layer: i32,
    pub open: bool,
    pub closable_by_esc: bool,
    pub modal: bool,
}

impl UiWindow {
    pub const fn new(id: &'static str, surface: UiSurfaceKind, layer: i32) -> Self {
        Self {
            id,
            surface,
            layer,
            open: false,
            closable_by_esc: true,
            modal: false,
        }
    }

    pub const fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    pub const fn closable_by_esc(mut self, closable: bool) -> Self {
        self.closable_by_esc = closable;
        self
    }

    pub const fn initially_open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
}

/// Marker placed on a [`SprButton`] that automatically closes its parent [`UiWindow`] on click.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiWindowCloseBtn {
    pub window: Entity,
}

/// Emitted whenever a [`UiWindow`] is closed via `Esc` or its [`UiWindowCloseBtn`].
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiWindowClosed {
    pub entity: Entity,
    pub id: &'static str,
}

/// Positioned absolute [`Node`] scaled from 800×600 SHXT `.ini` coordinates.
pub fn scaled_node((l, t, w, h): (f32, f32, f32, f32), scale: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(l * scale), top: Val::Px(t * scale), width: Val::Px(w * scale), height: Val::Px(h * scale), ..default() }
}

/// Centered absolute [`Node`] scaled from 800×600 SHXT `.ini` coordinates.
pub fn centered_scaled_node(rect: (f32, f32, f32, f32), scale: f32) -> Node {
    Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..scaled_node(rect, scale) }
}

/// Toggle a [`Node`]'s `display` between `Display::Flex` and `Display::None` only on change.
#[inline]
pub fn set_node_visible(node: &mut Node, visible: bool) {
    let want = if visible { Display::Flex } else { Display::None };
    if node.display != want { node.display = want; }
}

/// Keep a [`UiWindow`] and its root [`Node`] synchronized with `open`.
#[inline]
pub fn sync_window_node(win: &mut UiWindow, node: &mut Node, open: bool) {
    if win.open != open { win.open = open; }
    set_node_visible(node, open);
}

/// Standard SHXT window background [`ImageNode`] with a dark fallback panel color.
pub fn shxt_panel_image(image: Option<Handle<Image>>) -> ImageNode {
    image.map(ImageNode::new).unwrap_or_else(|| ImageNode::solid_color(Color::srgba(0.11, 0.11, 0.10, 0.96)))
}

/// Configuration for [`spawn_shxt_window`].
pub struct UiWindowSpec<'a> {
    pub id: &'static str,
    pub surface: UiSurfaceKind,
    pub layer: i32,
    /// Section name for window geometry and background sprite (usually `"Main"`).
    pub main_section: &'a str,
    /// Optional section name for an auto-wired close button (usually `Some("Close")`).
    pub close_section: Option<&'a str>,
    pub fallback_rect: Rect4,
    pub fallback_bg: Color,
    pub closable_by_esc: bool,
    pub modal: bool,
}

/// Spawns a standard SHXT window root with `GlobalZIndex`, `UiSurface`, `UiWindow`,
/// optional `[Main]` `.spr` background, and optional `[Close]` [`SprButton`].
///
/// Returns `(window_entity, optional_close_button_entity)`.
pub fn spawn_shxt_window(
    commands: &mut Commands,
    files: &Files,
    images: &mut Assets<Image>,
    ini: &Ini,
    spec: UiWindowSpec<'_>,
    build_children: impl FnOnce(&mut ChildSpawnerCommands),
) -> (Entity, Option<Entity>) {
    let main_sec = ini.find(spec.main_section);
    let rect = main_sec
        .map(|s| s.rect())
        .filter(|r| r.w > 0.0 && r.h > 0.0)
        .unwrap_or(spec.fallback_rect);
    let bg_img = main_sec
        .and_then(|s| s.str("Image"))
        .and_then(|p| load_spr_frames(files, images, p).into_iter().next());

    let mut close_ent = None;
    let win_ent = commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Px(rect.x),
                top: Val::Px(rect.y),
                width: Val::Px(rect.w),
                height: Val::Px(rect.h),
                ..default()
            },
            GlobalZIndex(spec.layer),
            UiSurface::new(spec.surface, spec.layer),
            BackgroundColor(if bg_img.is_some() { Color::NONE } else { spec.fallback_bg }),
            UiWindow::new(spec.id, spec.surface, spec.layer)
                .modal(spec.modal)
                .closable_by_esc(spec.closable_by_esc),
        ))
        .id();

    commands.entity(win_ent).with_children(|root| {
        if let Some(bg) = bg_img {
            root.spawn((
                ImageNode::new(bg),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(rect.w),
                    height: Val::Px(rect.h),
                    ..default()
                },
            ));
        }
        build_children(root);
        if let Some(close_sec_name) = spec.close_section {
            let close_sec = ini.find(close_sec_name);
            let btn_id = spawn_spr_button_from_ini(
                root,
                files,
                images,
                close_sec,
                Rect4 {
                    x: (rect.w - 60.0).max(0.0),
                    y: (rect.h - 28.0).max(0.0),
                    w: 54.0,
                    h: 24.0,
                },
                "close",
                spec.surface,
            );
            root.commands()
                .entity(btn_id)
                .insert(UiWindowCloseBtn { window: win_ent });
            close_ent = Some(btn_id);
        }
    });

    (win_ent, close_ent)
}

/// Close the top modal or all Esc-closable windows and notify their owners.
pub fn close_esc_windows(
    windows: &mut Query<(Entity, &mut UiWindow)>,
    mut messages: Option<&mut Messages<UiWindowClosed>>,
    modal_only: bool,
) -> bool {
    let top = modal_only.then(|| {
        windows.iter().filter(|(_, w)| w.open && w.closable_by_esc && w.modal)
            .max_by_key(|(_, w)| w.layer).map(|(entity, _)| entity)
    }).flatten();
    if modal_only && top.is_none() {
        return false;
    }
    let mut closed = false;
    for (entity, mut window) in windows.iter_mut() {
        if !window.open || !window.closable_by_esc || (modal_only && Some(entity) != top) {
            continue;
        }
        window.open = false;
        closed = true;
        if let Some(messages) = messages.as_deref_mut() {
            messages.write(UiWindowClosed { entity, id: window.id });
        }
    }
    closed
}

/// Synchronizes `UiWindow.open` with `Node.display` and closes any window whose
/// [`UiWindowCloseBtn`] was clicked on this frame.
pub fn sync_ui_windows(
    audio: Option<Res<Audio>>,
    mut closed_msgs: Option<ResMut<Messages<UiWindowClosed>>>,
    close_btns: Query<(&UiWindowCloseBtn, &SprButton)>,
    mut windows: Query<(Entity, &mut UiWindow, &mut Node)>,
) {
    for (close_btn, btn) in &close_btns {
        if btn.just_clicked {
            if let Ok((ent, mut win, _)) = windows.get_mut(close_btn.window) {
                if win.open {
                    win.open = false;
                    if let Some(audio) = audio.as_deref() {
                        if !btn.play_sound {
                            audio.play_ui(UiSound::WndOpenClose);
                        }
                    }
                    if let Some(msgs) = &mut closed_msgs {
                        msgs.write(UiWindowClosed {
                            entity: ent,
                            id: win.id,
                        });
                    }
                }
            }
        }
    }

    for (_, win, mut node) in &mut windows {
        let want = if win.open { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_manager::UiLayer;

    #[test]
    fn sync_ui_windows_updates_display_and_handles_close_button_click() {
        let mut world = World::new();
        world.insert_resource(Audio::silent());
        world.init_resource::<Messages<UiWindowClosed>>();

        let win_ent = world
            .spawn((
                UiWindow::new("sample", UiSurfaceKind::KitWindow, UiLayer::POPUP).initially_open(true),
                Node { display: Display::None, ..default() },
            ))
            .id();
        let mut close_btn = SprButton::new("close", UiSurfaceKind::KitWindow, None);
        close_btn.just_clicked = false;
        let btn_ent = world
            .spawn((UiWindowCloseBtn { window: win_ent }, close_btn))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems(sync_ui_windows);

        // Open -> Display::Flex
        schedule.run(&mut world);
        assert_eq!(world.get::<Node>(win_ent).unwrap().display, Display::Flex);

        // Simulate close button click -> closes window, sets Display::None, emits UiWindowClosed
        world.get_mut::<SprButton>(btn_ent).unwrap().just_clicked = true;
        schedule.run(&mut world);
        assert!(!world.get::<UiWindow>(win_ent).unwrap().open);
        assert_eq!(world.get::<Node>(win_ent).unwrap().display, Display::None);

        let msgs = world.resource::<Messages<UiWindowClosed>>();
        let mut reader = msgs.get_cursor();
        let events: Vec<_> = reader.read(msgs).copied().collect();
        assert_eq!(events, vec![UiWindowClosed { entity: win_ent, id: "sample" }]);
    }
}
