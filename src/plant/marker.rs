//! Visual companion to the current station ghost. Placement, billing and the
//! rejection reason stay with the workshop controller and Installations.
use super::{Plant, Preview, hitbox, rotation};
use crate::{Session, motion::Block, valley::Valley};
use bevy::{pbr::NotShadowCaster, prelude::*};
use solfall::placement_mark;

#[derive(Component)]
struct Pointer;

struct Shown {
    verdict: Entity,
    pointer: Entity,
    badge: Transform,
    arrow: Transform,
    facing: bool,
    valid: bool,
}

pub(super) struct Cache {
    meshes: [Handle<Mesh>; 2],
    material: Handle<StandardMaterial>,
    pointer: Handle<Mesh>,
    shown: Option<Shown>,
    obstacles: Vec<Block>,
}

impl FromWorld for Cache {
    fn from_world(world: &mut World) -> Self {
        let meshes = [false, true].map(|valid| {
            world
                .resource_mut::<Assets<Mesh>>()
                .add(placement_mark::facing_verdict(valid))
        });
        let pointer = world
            .resource_mut::<Assets<Mesh>>()
            .add(placement_mark::facing_arrow());
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(placement_mark::material());
        Self {
            meshes,
            pointer,
            material,
            shown: None,
            obstacles: Vec::new(),
        }
    }
}

fn resolve(
    plant: &Plant,
    p: Preview,
    view: &Transform,
    lens: &Projection,
    terrain: &[Block],
) -> Option<Transform> {
    let Projection::Perspective(lens) = lens else {
        return None;
    };
    let eye = view.translation;
    let depth = (p.base - eye).dot(*view.forward());
    if depth < lens.near {
        return None;
    }
    // Keep roughly the same angular size through the player's FOV range.
    let scale = (0.315 * depth * (lens.fov * 0.5).tan()).clamp(0.21, 1.8);
    let b = hitbox(p.kind, p.base, p.turns);
    let occupied = plant
        .stations
        .keys()
        .filter_map(|&id| plant.station(id))
        .map(|s| hitbox(s.kind, s.base, s.turns))
        .chain(terrain.iter().copied())
        .map(|b| (b.min, b.max));
    // At low camera angles lift the symbol to the player's sightline on the
    // machine. Keep the actual station where the controller snapped it.
    let rise = (eye.y - p.base.y + depth * 0.73 * view.forward().y + 0.08 * scale)
        .clamp(0., b.max.y - p.base.y - 0.05);
    let anchor = p.base + Vec3::Y * rise;
    let pose = placement_mark::viewer_side(
        eye,
        anchor,
        rotation(p.turns) * Vec3::Z,
        scale,
        (b.min, b.max),
        occupied,
    )?;
    let nearest = (pose.translation - eye).dot(*view.forward()) - 0.9 * pose.scale.x;
    (nearest > lens.near).then_some(pose)
}

/// A horizontal heading foreshortens differently at each screen position.
/// Differentiate (x / -z, y / -z) at the snapped base in view space. The
/// focal length and inverse squared depth cancel when normalizing in pixels.
fn projected_marks(view: &Transform, base: Vec3, pose: Transform) -> (Transform, Transform) {
    let inverse = view.rotation.inverse();
    let p = inverse * (base - view.translation);
    let d = inverse * (pose.rotation * Vec3::NEG_Z);
    let projected = p.truncate() * d.z - d.truncate() * p.z;
    // A ray exactly through the eye has no projected length.
    let bearing = if projected.length_squared() < 1e-8 {
        if d.z > 0. { std::f32::consts::PI } else { 0. }
    } else {
        (-projected.x).atan2(projected.y)
    };
    // Both meshes stay in the viewer_side volume at every pitch and yaw.
    // These are ordinary depth-tested world meshes, never a screen overlay.
    let badge = Transform {
        translation: pose.translation + Vec3::Y * (0.28 * pose.scale.x),
        rotation: view.rotation,
        scale: pose.scale,
    };
    let arrow = Transform {
        rotation: badge.rotation * Quat::from_rotation_z(bearing),
        ..badge
    };
    (badge, arrow)
}

pub(super) fn draw(
    mut commands: Commands,
    plant: Res<Plant>,
    session: Option<Res<Session>>,
    valley: Option<Res<Valley>>,
    camera: Query<(&Transform, &Projection), With<Camera3d>>,
    mut cache: Local<Cache>,
) {
    let next = plant
        .candidate
        // A post has no facing of its own. On a span the route renderer
        // already draws a verdict and the actual direction of travel.
        .filter(|p| p.kind != super::StationKind::BeltPost || plant.proposed.is_none())
        .filter(|_| session.is_some_and(|s| !s.paused && !s.pack))
        .and_then(|p| {
            let (view, lens) = camera.single().ok()?;
            cache.obstacles.clear();
            if let Some(world) = valley {
                world.blocks(view.translation, 8., &mut cache.obstacles);
            }
            let pose = resolve(&plant, p, view, lens, &cache.obstacles)?;
            Some((
                projected_marks(view, p.base, pose),
                p.valid,
                p.kind != super::StationKind::BeltPost,
            ))
        });
    let Some(((badge, arrow), valid, facing)) = next else {
        if let Some(old) = cache.shown.take() {
            commands.entity(old.verdict).try_despawn();
            commands.entity(old.pointer).try_despawn();
        }
        return;
    };
    let pointer_visibility = if facing {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Some(old) = cache.shown.as_mut() {
        if old.facing != facing {
            commands.entity(old.pointer).insert(pointer_visibility);
            old.facing = facing;
        }
        if old.badge != badge {
            commands.entity(old.verdict).insert(badge);
            old.badge = badge;
        }
        if old.arrow != arrow {
            commands.entity(old.pointer).insert(arrow);
            old.arrow = arrow;
        }
        if old.valid == valid {
            return;
        }
        old.valid = valid;
        let id = old.verdict;
        commands
            .entity(id)
            .insert(Mesh3d(cache.meshes[usize::from(valid)].clone()));
        return;
    }
    let material = MeshMaterial3d(cache.material.clone());
    let verdict = commands
        .spawn((
            Mesh3d(cache.meshes[usize::from(valid)].clone()),
            material.clone(),
            badge,
            NotShadowCaster,
        ))
        .id();
    let pointer = commands
        .spawn((
            Pointer,
            Mesh3d(cache.pointer.clone()),
            material,
            arrow,
            pointer_visibility,
            NotShadowCaster,
        ))
        .id();
    cache.shown = Some(Shown {
        verdict,
        pointer,
        badge,
        arrow,
        facing,
        valid,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::StationKind;

    #[test]
    fn arrow_points_at_the_projected_front_for_all_turns_and_zoom_levels() {
        let plant = Plant::default();
        let eye = Vec3::Y * 1.65;
        // Actual west workshop and oblique hearth, a reverse view, and a low sightline.
        for (base, yaw, pitch) in [
            (Vec3::new(-4., 0., 0.), 84_f32, -25.2_f32),
            (Vec3::new(-4., 0., 2.), 116.565, -20.25),
            (Vec3::new(2., 0., 4.), 206.565, -16.5),
            (Vec3::new(0., 0., -4.), 6., -3.),
        ] {
            let view = Transform::from_translation(eye).with_rotation(
                Quat::from_rotation_y(yaw.to_radians()) * Quat::from_rotation_x(pitch.to_radians()),
            );
            for degrees in [50_f32, 70., 95.] {
                let lens = PerspectiveProjection {
                    fov: degrees.to_radians(),
                    near: 0.035,
                    ..default()
                };
                let focal = 250. / (lens.fov * 0.5).tan();
                let screen = |point: Vec3| {
                    let ray = point - eye;
                    let depth = ray.dot(*view.forward());
                    assert!(depth > 0.035);
                    Vec2::new(ray.dot(*view.right()), ray.dot(*view.up())) * (focal / depth)
                };
                let projection = Projection::Perspective(lens);
                for (turn, front) in [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X]
                    .into_iter()
                    .enumerate()
                {
                    let p = Preview {
                        kind: StationKind::Hearth,
                        base,
                        turns: turn as u8,
                        valid: true,
                    };
                    let pose = resolve(&plant, p, &view, &projection, &[]).expect("visible site");
                    let (badge, arrow) = projected_marks(&view, base, pose);
                    let actual =
                        screen(arrow.transform_point(Vec3::Y * 0.276)) - screen(badge.translation);
                    let expected = screen(base + front * 0.4) - screen(base);
                    assert!(actual.normalize().dot(expected.normalize()) > 0.9999);
                    assert!(actual.length() > 12.);
                    assert_eq!(badge.rotation, view.rotation);
                    assert!((arrow.rotation * Vec3::Z).dot(view.rotation * Vec3::Z) > 0.9999);
                }
            }
        }
    }

    #[test]
    fn one_tip_and_upright_verdict_fit_the_clipped_world_volume() {
        use bevy::render::mesh::VertexAttributeValues;
        for mesh in [
            placement_mark::facing_arrow(),
            placement_mark::facing_verdict(false),
            placement_mark::facing_verdict(true),
        ] {
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing marker geometry");
            };
            // Arbitrary billboard rotation preserves length. Center is y=0.28.
            assert!(points.iter().all(|p| Vec3::from_array(*p).length() < 0.28));
            for tri in points.as_chunks::<3>().0 {
                let [a, b, c] = (*tri).map(Vec3::from_array);
                assert!((b - a).cross(c - a).z > 0.);
            }
        }
    }

    #[test]
    fn changes_verdict_without_replacing_the_marker_and_clears_on_exit() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Session>()
            .init_resource::<Plant>()
            .add_systems(PostUpdate, draw);
        let camera = Transform::from_xyz(0., 1.65, 0.).looking_at(Vec3::new(0., 0., -4.), Vec3::Y);
        app.world_mut().spawn((Camera3d::default(), camera));
        let mut p = Preview {
            kind: StationKind::Workbench,
            base: Vec3::new(0., 0., -4.),
            turns: 0,
            valid: true,
        };
        let mark = |app: &mut App| {
            let w = app.world_mut();
            w.query_filtered::<(Entity, &Mesh3d, &Transform), (With<NotShadowCaster>, Without<Pointer>)>()
                .single(w)
                .ok()
                .map(|(id, m, t)| (id, m.id(), *t))
        };
        app.world_mut().resource_mut::<Plant>().preview(Some(p));
        app.update();
        let first = mark(&mut app).unwrap();
        p.valid = false;
        app.world_mut().resource_mut::<Plant>().preview(Some(p));
        app.update();
        let denied = mark(&mut app).unwrap();
        assert_eq!(denied.0, first.0);
        assert_ne!(denied.1, first.1);
        assert_eq!(denied.2, first.2);
        app.world_mut().resource_mut::<Session>().paused = true;
        app.update();
        assert!(mark(&mut app).is_none());
        app.world_mut().resource_mut::<Session>().paused = false;
        app.update();
        assert_eq!(mark(&mut app).unwrap().1, denied.1);
        p.kind = StationKind::BeltPost;
        app.world_mut().resource_mut::<Plant>().preview(Some(p));
        app.update();
        assert!(mark(&mut app).is_some());
        let w = app.world_mut();
        assert_eq!(
            w.query_filtered::<&Visibility, With<Pointer>>()
                .single(w)
                .unwrap(),
            &Visibility::Hidden
        );
        w.resource_mut::<Plant>()
            .preview_belt(p.base + Vec3::X * 3., p.base, true, false);
        app.update();
        assert!(mark(&mut app).is_none(), "the route owns the only verdict");
        app.world_mut().resource_mut::<Plant>().clear();
        app.update();
        assert!(mark(&mut app).is_none());
        assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 3);
        let w = app.world_mut();
        assert_eq!(w.query::<&Pointer>().iter(w).count(), 0);
    }
}
