//! Reusable SHXT `.spr` button component (`SprButton`) with automatic frame updates,
//! pointer hit-testing via [`UiPointerState`], click sound, and click messages.

use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::files::Files;
use crate::ui::{load_spr_frames, Rect4, Section};
use crate::ui_kit::hit_test;
use crate::ui_manager::{UiPointerState, UiSurfaceKind};
use crate::Form;

/// Frame handles for a 3- or 4-state SHXT button (`Up`, `Down`, `Over`, optional `Disable`).
#[derive(Component, Clone, Debug)]
pub struct SprButtonFrames {
    pub up: Handle<Image>,
    pub down: Handle<Image>,
    pub over: Handle<Image>,
    pub disable: Option<Handle<Image>>,
}

impl SprButtonFrames {
    /// Load button frames from a `.spr` asset using explicit frame indices.
    pub fn from_spr(
        files: &Files,
        images: &mut Assets<Image>,
        vpath: &str,
        up: usize,
        down: usize,
        over: usize,
        disable: Option<usize>,
    ) -> Option<Self> {
        let frames = load_spr_frames(files, images, vpath);
        let pick = |idx: usize| frames.get(idx).or_else(|| frames.first()).cloned();
        let up_h = pick(up)?;
        let down_h = pick(down).unwrap_or_else(|| up_h.clone());
        let over_h = pick(over).unwrap_or_else(|| up_h.clone());
        let disable_h = disable.and_then(|idx| frames.get(idx).cloned());
        Some(Self {
            up: up_h,
            down: down_h,
            over: over_h,
            disable: disable_h,
        })
    }

    /// Load button frames directly from a [`crate::bag_layout::BtnSpec`].
    pub fn from_btn_spec(
        files: &Files,
        images: &mut Assets<Image>,
        spec: &crate::bag_layout::BtnSpec,
    ) -> Option<Self> {
        Self::from_spr(
            files,
            images,
            spec.path,
            spec.up,
            spec.down,
            spec.over.unwrap_or(spec.up),
            spec.disable,
        )
    }

    /// Update `img.image` to match SHXT button state priority (disabled -> checked/pressed -> hovered -> up).
    pub fn apply(&self, img: &mut ImageNode, enabled: bool, checked: bool, hovered: bool, pressed: bool) {
        let want = if !enabled {
            self.disable.as_ref().unwrap_or(&self.up)
        } else if checked || pressed {
            &self.down
        } else if hovered {
            &self.over
        } else {
            &self.up
        };
        if img.image != *want {
            img.image = want.clone();
        }
    }

    /// Spawn a node carrying an initial `ImageNode`, `marker`, and optional [`SprButtonFrames`].
    pub fn spawn_on<M: Bundle>(parent: &mut ChildSpawnerCommands, node: Node, frames: Option<Self>, marker: M) -> Entity {
        let img = frames.as_ref().map(|f| ImageNode::new(f.up.clone())).unwrap_or_default();
        let mut cmd = parent.spawn((node, img, marker));
        if let Some(f) = frames {
            cmd.insert(f);
        }
        cmd.id()
    }

    /// Load button frames directly from a parsed SHXT `.ini` section.
    ///
    /// Reads `Image`, `Up` (default 0), `Down` (default 1), `Over` / `OverFrame`,
    /// `DisableFrame`, and `CheckBox=1` (checkboxes keep `up` on hover).
    pub fn from_section(
        files: &Files,
        images: &mut Assets<Image>,
        sec: &Section,
    ) -> Option<Self> {
        let path = sec.str("Image")?;
        let up = sec.num("Up").unwrap_or(0.0).max(0.0) as usize;
        let down = sec.num("Down").unwrap_or(1.0).max(0.0) as usize;
        let is_checkbox = sec.num("CheckBox") == Some(1.0);
        let over = if is_checkbox {
            up
        } else {
            sec.num("Over")
                .or_else(|| sec.num("OverFrame"))
                .unwrap_or(up as f32)
                .max(0.0) as usize
        };
        let disable = sec.num("DisableFrame").map(|v| v.max(0.0) as usize);
        Self::from_spr(files, images, path, up, down, over, disable)
    }
}

/// Pure frame-index selector matching SHXT `KWndButton` state priority:
/// disabled -> checkbox checked / pressed -> hovered -> up.
pub fn select_button_frame(
    enabled: bool,
    checkbox: bool,
    checked: bool,
    hovered: bool,
    pressed: bool,
    up: usize,
    down: usize,
    over: usize,
    disable: Option<usize>,
) -> usize {
    if !enabled {
        return disable.unwrap_or(up);
    }
    if checkbox {
        return if checked { down } else { up };
    }
    if pressed {
        down
    } else if hovered {
        over
    } else {
        up
    }
}

/// Interactive button component updated automatically by [`update_spr_buttons`].
#[derive(Component, Clone, Debug)]
pub struct SprButton {
    pub tag: &'static str,
    pub surface: UiSurfaceKind,
    pub checkbox: bool,
    pub checked: bool,
    pub enabled: bool,
    pub hovered: bool,
    pub pressed: bool,
    /// Set to `true` on the exact frame the button is released while hovered & enabled.
    pub just_clicked: bool,
    pub play_sound: bool,
    pub frames: Option<SprButtonFrames>,
}

impl SprButton {
    pub fn new(tag: &'static str, surface: UiSurfaceKind, frames: Option<SprButtonFrames>) -> Self {
        Self {
            tag,
            surface,
            checkbox: false,
            checked: false,
            enabled: true,
            hovered: false,
            pressed: false,
            just_clicked: false,
            play_sound: true,
            frames,
        }
    }

    pub fn with_checkbox(mut self, checkbox: bool) -> Self {
        self.checkbox = checkbox;
        self
    }

    pub fn with_sound(mut self, play_sound: bool) -> Self {
        self.play_sound = play_sound;
        self
    }

    /// Resolve the active image handle for the button's current visual state.
    pub fn current_handle(&self) -> Option<Handle<Image>> {
        let f = self.frames.as_ref()?;
        if !self.enabled {
            return Some(f.disable.clone().unwrap_or_else(|| f.up.clone()));
        }
        if self.checkbox {
            return Some(if self.checked { f.down.clone() } else { f.up.clone() });
        }
        if self.pressed {
            Some(f.down.clone())
        } else if self.hovered {
            Some(f.over.clone())
        } else {
            Some(f.up.clone())
        }
    }
}

/// Emitted whenever an enabled [`SprButton`] is clicked.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UiButtonClicked {
    pub entity: Entity,
    pub tag: &'static str,
}

/// Spawn a positioned [`SprButton`] child from an `.ini` section (with optional fallback rect).
pub fn spawn_spr_button_from_ini(
    parent: &mut ChildSpawnerCommands,
    files: &Files,
    images: &mut Assets<Image>,
    sec: Option<&Section>,
    fallback_rect: Rect4,
    tag: &'static str,
    surface: UiSurfaceKind,
) -> Entity {
    let rect = sec
        .map(Section::rect)
        .filter(|r| r.w > 0.0 && r.h > 0.0)
        .unwrap_or(fallback_rect);
    let checkbox = sec.is_some_and(|s| s.num("CheckBox") == Some(1.0));
    let frames = sec.and_then(|s| SprButtonFrames::from_section(files, images, s));
    let initial_img = frames.as_ref().map(|f| f.up.clone());
    let btn = SprButton::new(tag, surface, frames).with_checkbox(checkbox);
    let mut cmd = parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(rect.x),
            top: Val::Px(rect.y),
            width: Val::Px(rect.w.max(16.0)),
            height: Val::Px(rect.h.max(16.0)),
            ..default()
        },
        btn,
    ));
    if let Some(img) = initial_img {
        cmd.insert(ImageNode::new(img));
    }
    cmd.id()
}

/// Centralized system updating hover/press/click state and `.spr` frames for all [`SprButton`]s.
pub fn update_spr_buttons(
    form: Res<Form>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pointer: ResMut<UiPointerState>,
    audio: Option<Res<Audio>>,
    mut clicked: Option<ResMut<Messages<UiButtonClicked>>>,
    mut buttons: Query<(
        Entity,
        &mut SprButton,
        &ComputedNode,
        &UiGlobalTransform,
        Option<&InheritedVisibility>,
        Option<&mut ImageNode>,
    )>,
) {
    let pressed_now = mouse.pressed(MouseButton::Left);
    let released_now = mouse.just_released(MouseButton::Left);

    for (ent, mut btn, cn, tf, vis, mut img) in &mut buttons {
        btn.just_clicked = false;
        let visible = form.in_game && vis.is_none_or(|v| v.get());
        if !visible {
            btn.hovered = false;
            btn.pressed = false;
            continue;
        }
        let allowed = pointer.allows(btn.surface);
        let over = allowed
            && pointer
                .cursor_phys
                .is_some_and(|pt| hit_test(cn, tf, pt));
        btn.hovered = over;
        btn.pressed = over && btn.enabled && pressed_now;

        if over && btn.enabled && released_now && pointer.allows_left(btn.surface) {
            pointer.consume_left();
            if btn.checkbox {
                btn.checked = !btn.checked;
            }
            btn.just_clicked = true;
            if btn.play_sound {
                if let Some(audio) = audio.as_deref() {
                    audio.play_ui(UiSound::WndOpenClose);
                }
            }
            if let Some(msgs) = &mut clicked {
                msgs.write(UiButtonClicked {
                    entity: ent,
                    tag: btn.tag,
                });
            }
        }

        if let (Some(img), Some(want)) = (img.as_mut(), btn.current_handle()) {
            if img.image != want {
                img.image = want;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_button_frame_matches_shxt_states() {
        // Normal 4-frame button: Up=0, Down=1, Over=2, Disable=3
        assert_eq!(select_button_frame(true, false, false, false, false, 0, 1, 2, Some(3)), 0);
        assert_eq!(select_button_frame(true, false, false, true, false, 0, 1, 2, Some(3)), 2);
        assert_eq!(select_button_frame(true, false, false, true, true, 0, 1, 2, Some(3)), 1);
        assert_eq!(select_button_frame(false, false, false, true, true, 0, 1, 2, Some(3)), 3);
        assert_eq!(select_button_frame(false, false, false, true, false, 0, 1, 2, None), 0);

        // CheckBox ignores hover and toggles Up/Down via `checked`
        assert_eq!(select_button_frame(true, true, false, true, false, 0, 2, 0, Some(1)), 0);
        assert_eq!(select_button_frame(true, true, true, false, false, 0, 2, 0, Some(1)), 2);
        assert_eq!(select_button_frame(false, true, true, false, false, 0, 2, 0, Some(1)), 1);
    }

    #[test]
    fn update_spr_buttons_tracks_hover_click_checkbox_and_emits_message() {
        let mut world = World::new();
        world.insert_resource(Form { in_game: true, ..Default::default() });
        world.init_resource::<ButtonInput<MouseButton>>();
        world.insert_resource(UiPointerState {
            cursor_phys: Some(Vec2::new(50.0, 50.0)),
            top_surface: Some(UiSurfaceKind::KitWindow),
            pointer_over_ui: true,
            ..Default::default()
        });
        world.insert_resource(Audio::silent());
        world.init_resource::<Messages<UiButtonClicked>>();

        let mut cn = ComputedNode::default();
        cn.size = Vec2::new(40.0, 20.0);
        let tf = UiGlobalTransform::from(bevy::math::Affine2::from_translation(Vec2::new(50.0, 50.0)));
        let btn_ent = world
            .spawn((
                SprButton::new("toggle", UiSurfaceKind::KitWindow, None).with_checkbox(true),
                cn,
                tf,
                InheritedVisibility::VISIBLE,
            ))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems(update_spr_buttons);

        // Frame 1: hovering only
        schedule.run(&mut world);
        let b = world.get::<SprButton>(btn_ent).unwrap();
        assert!(b.hovered && !b.pressed && !b.just_clicked && !b.checked);

        // Frame 2: left button pressed
        world.resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        schedule.run(&mut world);
        let b = world.get::<SprButton>(btn_ent).unwrap();
        assert!(b.hovered && b.pressed && !b.just_clicked);

        // Frame 3: left button released -> click fires, checkbox toggles, message emitted
        {
            let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear_just_pressed(MouseButton::Left);
            mouse.release(MouseButton::Left);
        }
        schedule.run(&mut world);
        let b = world.get::<SprButton>(btn_ent).unwrap();
        assert!(b.just_clicked && b.checked);
        assert!(world.resource::<UiPointerState>().left_consumed);

        let msgs = world.resource::<Messages<UiButtonClicked>>();
        let mut reader = msgs.get_cursor();
        let events: Vec<_> = reader.read(msgs).copied().collect();
        assert_eq!(events, vec![UiButtonClicked { entity: btn_ent, tag: "toggle" }]);
    }

    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    #[test]
    fn loads_shxt_close_button_frames_from_ini_section() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let files = Files::scan(&root);
        let ini = crate::ui::Ini::load(&files, "看对方玩家装备");
        let sec = ini.find("Close").expect("Close section in SHXT ini");
        let mut images = Assets::<Image>::default();
        let frames = SprButtonFrames::from_section(&files, &mut images, sec)
            .expect("SHXT Close button spr frames");
        assert_ne!(frames.up, frames.down);
        assert_ne!(frames.up, frames.over);
    }
}
