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
}

impl Default for VirtualRes {
    fn default() -> Self {
        Self {
            size: (1280, 720),
            override_size: None,
            image: None,
            display_rect: Rect::new(0.0, 0.0, 1280.0, 720.0),
        }
    }
}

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
        Some(Vec2::new((u - 0.5) * self.size.0 as f32, (v - 0.5) * self.size.1 as f32))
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

fn make_target_image(size: (u32, u32), win: Vec2) -> Image {
    let mut img = Image::new_target_texture(
        size.0.max(1),
        size.1.max(1),
        TextureFormat::Bgra8UnormSrgb,
        None,
    );
    img.sampler = target_sampler(win, size);
    img
}

/// Spawns the world camera (rendering to the offscreen target), the display/UI camera,
/// and the full-screen letterboxed backdrop holding the scaled world image.
pub fn setup(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    vres: &mut VirtualRes,
    initial_size: (u32, u32),
    win_size: Vec2,
) {
    let size = vres.effective_size(initial_size);
    let rect = fit_rect(win_size, Vec2::new(size.0 as f32, size.1 as f32));
    let img = images.add(make_target_image(size, win_size));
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
    mut world_cam: Query<&mut RenderTarget, With<WorldCamera>>,
    mut display: Query<(&mut Node, &mut ImageNode), With<DisplayImage>>,
) {
    let Ok(w) = win.single() else { return };
    let win_size = Vec2::new(w.width().max(1.0), w.height().max(1.0));
    let want = vres.effective_size(opts.virtual_size);
    let new_rect = fit_rect(win_size, Vec2::new(want.0 as f32, want.1 as f32));

    let resized = vres.size != want || vres.image.is_none();
    if resized {
        let new_img = images.add(make_target_image(want, win_size));
        if let Some(old) = vres.image.replace(new_img.clone()) {
            images.remove(&old);
        }
        vres.size = want;
        for mut rt in &mut world_cam {
            *rt = RenderTarget::Image(new_img.clone().into());
        }
        for (_, mut img_node) in &mut display {
            img_node.image = new_img.clone();
        }
    } else if let Some(handle) = vres.image.as_ref() {
        let want_sampler = target_sampler(win_size, want);
        if let Some(mut img) = images.get_mut(handle) {
            if img.sampler != want_sampler {
                img.sampler = want_sampler;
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
}
