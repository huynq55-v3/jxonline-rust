//! Keeps the camera and everything that moves in the world on whole screen pixels.
//!
//! Positions are fractional while walking. The world text is sampled with `nearest`, so its
//! pixels jump at another moment than the smoothly filtered sprites under it, and a name
//! shakes over its NPC. Only the `GlobalTransform` changes: the movement keeps its fractions.

use bevy::prelude::*;

/// A root that stays where the map puts it: its neighbours must keep touching.
#[derive(Component)]
pub struct MapRegion;

/// Nearest whole screen pixel. Halves always go up, so that the distance between two objects
/// does not depend on where the origin is (`round` goes away from zero).
fn snap(v: Vec2, scale: f32) -> Vec2 {
    (v * scale + 0.5).floor() / scale
}

/// The middle of an odd viewport is the middle of a pixel, not the edge of one.
fn camera_offset(viewport: UVec2, scale: f32) -> Vec2 {
    (viewport % 2).as_vec2() * 0.5 / scale
}

fn shift(tf: &mut GlobalTransform, by: Vec2) {
    let mut affine = tf.affine();
    affine.translation.x += by.x;
    affine.translation.y += by.y;
    *tf = affine.into();
}

/// Runs after the transform propagation, which starts again from the unsnapped `Transform`.
pub fn snap_world_to_pixels(
    window: Query<&Window>,
    roots: Query<Entity, (With<Transform>, Without<ChildOf>, Without<MapRegion>, Without<Node>)>,
    children: Query<&Children>,
    cameras: Query<&Camera>,
    mut globals: Query<&mut GlobalTransform>,
) {
    let Ok(window) = window.single() else { return };
    let scale = window.scale_factor();
    if scale <= 0.0 {
        return;
    }
    for root in &roots {
        let Ok(tf) = globals.get(root) else { continue };
        let at = tf.translation().truncate();
        let offset = cameras
            .get(root)
            .ok()
            .and_then(Camera::physical_viewport_size)
            .map_or(Vec2::ZERO, |size| camera_offset(size, scale));
        // Without the offset first, as a root that did not move is already snapped.
        let by = snap(at - offset, scale) + offset - at;
        if by == Vec2::ZERO {
            continue;
        }
        // The parts move with their root, so that they never shift against each other.
        for e in std::iter::once(root).chain(children.iter_descendants(root)) {
            if let Ok(mut tf) = globals.get_mut(e) {
                shift(&mut tf, by);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(TransformPlugin)
            .add_systems(PostUpdate, snap_world_to_pixels.after(TransformSystems::Propagate));
        app.world_mut().spawn(Window::default());
        app
    }

    fn at(app: &App, e: Entity) -> Vec2 {
        app.world().get::<GlobalTransform>(e).unwrap().translation().truncate()
    }

    #[test]
    fn a_name_keeps_whole_pixels_from_the_walking_camera() {
        let mut app = app();
        let cam = app.world_mut().spawn((Camera2d, Transform::default())).id();
        let npc = app.world_mut().spawn(Transform::from_xyz(100.0, -50.5, 0.0)).id();
        let name = app.world_mut().spawn((Transform::from_xyz(0.0, 80.0, 1.0), ChildOf(npc))).id();
        for step in 0..60 {
            let pos = Vec2::new(90.0 + step as f32 * 0.37, -40.0 - step as f32 * 0.19);
            app.world_mut().get_mut::<Transform>(cam).unwrap().translation = pos.extend(0.0);
            app.update();
            let gap = at(&app, name) - at(&app, cam);
            assert_eq!(gap, gap.round(), "step {step}");
            assert_eq!(at(&app, name) - at(&app, npc), Vec2::new(0.0, 80.0), "step {step}");
            assert_eq!(app.world().get::<Transform>(cam).unwrap().translation.truncate(), pos);
        }
    }

    #[test]
    fn the_player_stays_in_the_middle_while_walking() {
        let mut app = app();
        let cam = app.world_mut().spawn((Camera2d, Transform::default())).id();
        let player = app.world_mut().spawn(Transform::default()).id();
        for step in 0..60 {
            let pos = Vec3::new(-5.0 + step as f32 * 0.25, 3.0 - step as f32 * 0.125, 0.0);
            for e in [cam, player] {
                app.world_mut().get_mut::<Transform>(e).unwrap().translation = pos;
            }
            app.update();
            assert_eq!(at(&app, player), at(&app, cam), "step {step}");
        }
    }

    #[test]
    fn halves_and_odd_viewports() {
        assert_eq!(snap(Vec2::new(-0.5, 0.5), 1.0), Vec2::new(0.0, 1.0));
        assert_eq!(snap(Vec2::new(0.3, 0.2), 2.0), Vec2::new(0.5, 0.0));
        assert_eq!(camera_offset(UVec2::new(1025, 768), 1.0), Vec2::new(0.5, 0.0));
    }
}
