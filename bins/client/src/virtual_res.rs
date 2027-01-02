//! Virtual world resolution (`render-to-texture`).
//!
//! The world camera renders into an offscreen image sized to the chosen resolution (e.g.
//! `800x600`, `1024x768`, `1280x720`) so that every sprite and `WorldText` stays strictly
//! 1:1 in virtual pixels regardless of the physical window or monitor size. That image is
//! then presented inside a centered, aspect-preserving UI node behind the crisp native HUD.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PrimaryWindow;

/// Marker on the world camera that renders the game scene into the virtual framebuffer.
#[derive(Component)]
pub struct WorldCamera;

/// Marker on the display/UI camera that renders the scaled world image and crisp native UI.
#[derive(Component)]
pub struct UiDisplayCamera;

/// Marker on the `ImageNode` presenting the offscreen world framebuffer.
#[derive(Component)]
pub struct DisplayImage;

/// Active virtual world resolution and its centered screen rectangle (in window logical pixels).
#[derive(Resource, Debug, Clone)]
pub struct VirtualRes {
    pub size: (u32, u32),
    /// Temporary override from `JX_WINDOW`, never persisted to `options.ini`.
    pub override_size: Option<(u32, u32)>,
    pub image: Option<Handle<Image>>,
    pub display_rect: Rect,
    /// Active camera zoom factor (`1.0`, `1.5`, or `2.0`; active only at `1920x1080`).
    pub zoom_factor: f32,
}

impl Default for VirtualRes {
    fn default() -> Self {
        Self {
            size: (1920, 1080),
            override_size: None,
            image: None,
            display_rect: Rect::new(0.0, 0.0, 1920.0, 1080.0),
            zoom_factor: 1.0,
        }
    }
}

/// Camera zoom state & temporary toast banner (`Ctrl + wheel` or `Numpad +/-` at `1920x1080`).
#[derive(Resource, Debug, Clone, Default)]
pub struct CameraZoomState {
    pub toast_timer: f32,
    pub toast_pct: u16,
}

#[derive(Component)]
pub struct ZoomToastRoot;

#[derive(Component)]
pub struct ZoomToastText;

impl VirtualRes {
    pub fn view_size(&self) -> (f32, f32) {
        (self.size.0 as f32, self.size.1 as f32)
    }

    pub fn effective_size(&self, configured: (u32, u32)) -> (u32, u32) {
        let s = self.override_size.unwrap_or(configured);
        (s.0.max(1), s.1.max(1))
    }

    /// Maps a logical cursor position in the window into centered virtual world screen offset
    /// (`x` right, `y` down, matching Bevy `Window::cursor_position()` coordinates relative to
    /// the center of the world viewport). Returns `None` when the cursor is on a letterbox bar.
    pub fn cursor_offset(&self, cursor: Vec2) -> Option<Vec2> {
        let r = self.display_rect;
        if cursor.x < r.min.x || cursor.x > r.max.x || cursor.y < r.min.y || cursor.y > r.max.y {
            return None;
        }
        let rw = r.width().max(1.0);
        let rh = r.height().max(1.0);
        let u = (cursor.x - r.min.x) / rw;
        let v = (cursor.y - r.min.y) / rh;
        let z = self.zoom_factor.max(0.01);
        Some(Vec2::new(
            (u - 0.5) * self.size.0 as f32 / z,
            (v - 0.5) * self.size.1 as f32 / z,
        ))
    }
}

/// Largest centered rectangle inside `win` that preserves `virt`'s aspect ratio.
pub fn fit_rect(win: Vec2, virt: Vec2) -> Rect {
    if win.x <= 0.0 || win.y <= 0.0 || virt.x <= 0.0 || virt.y <= 0.0 {
        return Rect::from_corners(Vec2::ZERO, win.max(Vec2::ONE));
    }
    let scale = (win.x / virt.x).min(win.y / virt.y);
    let size = virt * scale;
    let min = (win - size) * 0.5;
    Rect::from_corners(min, min + size)
}

fn is_integer_scale(win: Vec2, virt: (u32, u32)) -> bool {
    let sx = win.x / virt.0.max(1) as f32;
    let sy = win.y / virt.1.max(1) as f32;
    let near_int = |v: f32| v >= 1.0 && (v - v.round()).abs() < 1e-3;
    near_int(sx) && near_int(sy) && (sx - sy).abs() < 1e-3
}

fn target_sampler(win: Vec2, virt: (u32, u32)) -> ImageSampler {
    if is_integer_scale(win, virt) {
        ImageSampler::nearest()
    } else {
        ImageSampler::linear()
    }
}

fn make_target_image(size: (u32, u32), phys_size: Vec2) -> Image {
    let mut img = Image::new_target_texture(
        size.0.max(1),
        size.1.max(1),
        TextureFormat::Bgra8UnormSrgb,
        None,
    );
    img.sampler = target_sampler(phys_size, size);
    img
}

/// Spawns the world camera (rendering to the offscreen target), the display/UI camera,
/// and the full-screen letterboxed backdrop holding the scaled world image.
/// `win_size` is in logical pixels (for `display_rect` / cursor mapping); `phys_size` is in
/// physical pixels (for choosing `nearest` vs `linear` sampler).
pub fn setup(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    vres: &mut VirtualRes,
    initial_size: (u32, u32),
    win_size: Vec2,
    phys_size: Vec2,
) {
    let size = vres.effective_size(initial_size);
    let rect = fit_rect(win_size, Vec2::new(size.0 as f32, size.1 as f32));
    let img = images.add(make_target_image(size, phys_size));
    vres.size = size;
    vres.image = Some(img.clone());
    vres.display_rect = rect;

    commands.spawn((
        Camera2d,
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        RenderTarget::Image(img.clone().into()),
        WorldCamera,
    ));

    commands.spawn((
        Camera2d,
        Camera {
            order: 0,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        IsDefaultUiCamera,
        RenderLayers::none(),
        UiDisplayCamera,
    ));

    let wp = (rect.width() / win_size.x.max(1.0)) * 100.0;
    let hp = (rect.height() / win_size.y.max(1.0)) * 100.0;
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
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(-1000),
        ))
        .with_children(|parent| {
            parent.spawn((
                Node {
                    width: Val::Percent(wp),
                    height: Val::Percent(hp),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(img),
                DisplayImage,
            ));
        });
}

/// Keeps the offscreen render target, world camera target, and display rect in sync with
/// `Options::size` and the current window size.
pub fn sync(
    opts: Res<crate::options::Options>,
    mut vres: ResMut<VirtualRes>,
    mut images: ResMut<Assets<Image>>,
    win: Query<&Window, With<PrimaryWindow>>,
    mut world_cam: Query<(&mut RenderTarget, Option<&mut Projection>), With<WorldCamera>>,
    mut display: Query<(&mut Node, &mut ImageNode), With<DisplayImage>>,
) {
    let Ok(w) = win.single() else { return };
    let win_size = Vec2::new(w.width().max(1.0), w.height().max(1.0));
    let phys_size = Vec2::new(w.physical_width().max(1) as f32, w.physical_height().max(1) as f32);
    let want = vres.effective_size(opts.virtual_size);
    let active_zoom_pct = if want == (1920, 1080) { opts.zoom_1080_pct } else { 100 };
    let zoom_factor = (active_zoom_pct as f32) / 100.0;
    vres.zoom_factor = zoom_factor;
    let new_rect = fit_rect(win_size, Vec2::new(want.0 as f32, want.1 as f32));

    let resized = vres.size != want || vres.image.is_none();
    if resized {
        let new_img = images.add(make_target_image(want, phys_size));
        if let Some(old) = vres.image.replace(new_img.clone()) {
            images.remove(&old);
        }
        vres.size = want;
        for (mut rt, _) in &mut world_cam {
            *rt = RenderTarget::Image(new_img.clone().into());
        }
        for (_, mut img_node) in &mut display {
            img_node.image = new_img.clone();
        }
    } else if let Some(handle) = vres.image.as_ref() {
        let want_sampler = target_sampler(phys_size, want);
        if let Some(mut img) = images.get_mut(handle) {
            if img.sampler != want_sampler {
                img.sampler = want_sampler;
            }
        }
    }

    let proj_scale = 1.0 / zoom_factor.max(0.01);
    for (_, proj_opt) in &mut world_cam {
        if let Some(mut proj) = proj_opt {
            if let Projection::Orthographic(ref mut ortho) = *proj {
                if (ortho.scale - proj_scale).abs() > 1e-4 {
                    ortho.scale = proj_scale;
                }
            }
        }
    }

    if (new_rect.min - vres.display_rect.min).length_squared() > 0.01
        || (new_rect.max - vres.display_rect.max).length_squared() > 0.01
    {
        vres.display_rect = new_rect;
        let wp = Val::Percent((new_rect.width() / win_size.x) * 100.0);
        let hp = Val::Percent((new_rect.height() / win_size.y) * 100.0);
        for (mut node, _) in &mut display {
            node.width = wp;
            node.height = hp;
        }
    }
}

/// Handles `Ctrl + MouseWheel` and `Numpad +` / `Numpad -` camera zoom at `1920x1080`
/// (`100% <-> 150% <-> 200%`), saving to `options.ini` and displaying a 1.5s toast.
pub fn update_camera_zoom(
    mut commands: Commands,
    time: Res<Time>,
    f: Res<crate::Form>,
    keys: Res<ButtonInput<KeyCode>>,
    kb_focus: Res<crate::ui_kit::UiKeyboardFocus>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut opts: ResMut<crate::options::Options>,
    mut zoom_state: ResMut<CameraZoomState>,
    mut toast_roots: Query<Entity, With<ZoomToastRoot>>,
    mut toast_texts: Query<&mut crate::bitmap_font::BitmapText, With<ZoomToastText>>,
) {
    if zoom_state.toast_timer > 0.0 {
        zoom_state.toast_timer = (zoom_state.toast_timer - time.delta_secs()).max(0.0);
        if zoom_state.toast_timer <= 0.0 {
            for e in &mut toast_roots {
                commands.entity(e).despawn();
            }
        }
    }
    if !f.in_game || opts.virtual_size != (1920, 1080) {
        return;
    }

    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let mut step_dir: i32 = 0;
    if ctrl {
        for ev in wheel.read() {
            if ev.y > 0.0 {
                step_dir = 1;
            } else if ev.y < 0.0 {
                step_dir = -1;
            }
        }
    }
    if !kb_focus.is_blocked() {
        if keys.just_pressed(KeyCode::NumpadAdd) {
            step_dir = 1;
        } else if keys.just_pressed(KeyCode::NumpadSubtract) {
            step_dir = -1;
        }
    }
    if step_dir == 0 {
        return;
    }

    let next = crate::options::step_choice(opts.zoom_1080_pct, crate::options::ZOOM_LEVELS, step_dir > 0);
    if next != opts.zoom_1080_pct {
        opts.zoom_1080_pct = next;
        opts.save();
    }
    zoom_state.toast_pct = opts.zoom_1080_pct;
    zoom_state.toast_timer = 1.5;
    let label = format!("Thu phóng: {}%", zoom_state.toast_pct);
    if toast_roots.is_empty() {
        commands
            .spawn((
                ZoomToastRoot,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(56.0),
                    left: Val::Percent(50.0),
                    margin: UiRect::left(Val::Px(-64.0)),
                    width: Val::Px(128.0),
                    height: Val::Px(24.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 24.0 / 255.0, 16.0 / 255.0, 0.85)),
                BorderColor::all(Color::srgb_u8(186, 149, 86)),
                GlobalZIndex(crate::ui_manager::UiLayer::TOOLTIP),
            ))
            .with_children(|p| {
                p.spawn((
                    ZoomToastText,
                    crate::bitmap_font::BitmapText::label(
                        label,
                        crate::bitmap_font::UiFont::SM_F32,
                        Color::srgb_u8(255, 244, 178),
                    ),
                ));
            });
    } else {
        for mut bt in &mut toast_texts {
            bt.text = label.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_rect_preserves_aspect_and_centers() {
        let r = fit_rect(Vec2::new(1920.0, 1080.0), Vec2::new(800.0, 600.0));
        assert!((r.width() - 1440.0).abs() < 0.01);
        assert!((r.height() - 1080.0).abs() < 0.01);
        assert!((r.min.x - 240.0).abs() < 0.01);
        assert!(r.min.y.abs() < 0.01);

        let full = fit_rect(Vec2::new(1920.0, 1080.0), Vec2::new(1280.0, 720.0));
        assert!((full.width() - 1920.0).abs() < 0.01);
        assert!((full.height() - 1080.0).abs() < 0.01);
        assert!(full.min.abs_diff_eq(Vec2::ZERO, 0.01));
    }

    #[test]
    fn cursor_offset_maps_letterboxed_screen_to_virtual_world() {
        let vres = VirtualRes {
            size: (800, 600),
            override_size: None,
            image: None,
            display_rect: fit_rect(Vec2::new(1920.0, 1080.0), Vec2::new(800.0, 600.0)),
            zoom_factor: 1.0,
        };
        assert!(vres.cursor_offset(Vec2::new(960.0, 540.0)).unwrap().abs_diff_eq(Vec2::ZERO, 0.01));
        assert!(vres.cursor_offset(Vec2::new(240.0, 0.0)).unwrap().abs_diff_eq(Vec2::new(-400.0, -300.0), 0.01));
        assert!(vres.cursor_offset(Vec2::new(1680.0, 1080.0)).unwrap().abs_diff_eq(Vec2::new(400.0, 300.0), 0.01));
        // Clicks on the left/right pillarbox bars or outside the viewport are ignored.
        assert_eq!(vres.cursor_offset(Vec2::new(100.0, 540.0)), None);
        assert_eq!(vres.cursor_offset(Vec2::new(239.9, 540.0)), None);
        assert_eq!(vres.cursor_offset(Vec2::new(1680.1, 540.0)), None);
        assert_eq!(vres.cursor_offset(Vec2::new(960.0, -1.0)), None);
    }

    #[test]
    fn cursor_offset_scales_by_zoom_factor_at_1920x1080() {
        let mut vres = VirtualRes {
            size: (1920, 1080),
            override_size: None,
            image: None,
            display_rect: Rect::new(0.0, 0.0, 1920.0, 1080.0),
            zoom_factor: 1.0,
        };
        let pt = Vec2::new(1260.0, 540.0); // +300px right of center
        assert!(vres.cursor_offset(pt).unwrap().abs_diff_eq(Vec2::new(300.0, 0.0), 0.01));
        vres.zoom_factor = 1.5;
        assert!(vres.cursor_offset(pt).unwrap().abs_diff_eq(Vec2::new(200.0, 0.0), 0.01));
        vres.zoom_factor = 2.0;
        assert!(vres.cursor_offset(pt).unwrap().abs_diff_eq(Vec2::new(150.0, 0.0), 0.01));
    }

    #[test]
    fn effective_size_prefers_jx_window_override() {
        let mut vres = VirtualRes::default();
        assert_eq!(vres.effective_size((1280, 720)), (1280, 720));
        vres.override_size = Some((800, 600));
        assert_eq!(vres.effective_size((1280, 720)), (800, 600));
    }

    #[test]
    fn sampler_is_nearest_for_integer_scales_and_linear_otherwise() {
        assert_eq!(target_sampler(Vec2::new(1920.0, 1080.0), (1920, 1080)), ImageSampler::nearest());
        assert_eq!(target_sampler(Vec2::new(2560.0, 1440.0), (1280, 720)), ImageSampler::nearest());
        assert_eq!(target_sampler(Vec2::new(1920.0, 1080.0), (1280, 720)), ImageSampler::linear());
        assert_eq!(target_sampler(Vec2::new(1920.0, 1080.0), (800, 600)), ImageSampler::linear());
    }

    #[test]
    fn sync_chooses_sampler_from_physical_window_size_693() {
        use bevy::window::WindowResolution;

        let cases = [
            ((1920, 1080), 1.0_f32, (1920, 1080), ImageSampler::nearest()),
            ((1920, 1080), 1.5_f32, (1280, 720), ImageSampler::linear()),
            ((2560, 1440), 1.0_f32, (1280, 720), ImageSampler::nearest()),
            ((2560, 1440), 2.0_f32, (1280, 720), ImageSampler::nearest()),
        ];

        for ((pw, ph), scale, virt, expected) in cases {
            let mut app = App::new();
            let mut opts = crate::options::Options::default();
            opts.virtual_size = virt;
            app.insert_resource(opts);
            app.insert_resource(VirtualRes::default());
            app.insert_resource(Assets::<Image>::default());
            app.add_systems(Update, sync);

            let mut win = Window {
                resolution: WindowResolution::new(pw, ph).with_scale_factor_override(scale),
                ..default()
            };
            win.resolution.set_physical_resolution(pw, ph);
            app.world_mut().spawn((win, PrimaryWindow));
            app.update();

            let vres = app.world().resource::<VirtualRes>();
            let img_handle = vres.image.as_ref().expect("target image created");
            let img = app.world().resource::<Assets<Image>>().get(img_handle).expect("image asset");
            assert_eq!(
                img.sampler, expected,
                "phys={pw}x{ph} scale={scale} virt={virt:?}"
            );
            // display_rect stays in logical pixels so Window::cursor_position() maps cleanly.
            let expected_lw = pw as f32 / scale;
            let expected_lh = ph as f32 / scale;
            assert!((vres.display_rect.width() - expected_lw).abs() < 0.5);
            assert!((vres.display_rect.height() - expected_lh).abs() < 0.5);
        }
    }
}
