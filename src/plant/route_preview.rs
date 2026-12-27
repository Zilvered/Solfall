//! Direction and validation for the socket run that scene::draw already previews.
//! The ghost and the markers read the same proposed endpoints. The workshop
//! owns the actual connection, price, and reason a route may be blocked.
use super::{LinkKind, LinkPreview, Plant, hitbox};
use crate::Session;
use bevy::{pbr::NotShadowCaster, prelude::*};
use solfall::placement_mark;

// One upright verdict, its direction pointer, and up to two trailing pointers.
const MARKS: usize = 4;
type Poses = [Option<Transform>; MARKS];

#[derive(Clone, Copy, PartialEq)]
struct View {
    link: LinkPreview,
    camera: Transform,
    near: f32,
    fov: f32,
}

impl View {
    fn layout(self, plant: &Plant) -> Option<Poses> {
        let (kind, from, to, _) = self.link;
        let eye = self.camera.translation;
        let inverse = self.camera.rotation.inverse();
        let depth = |p: Vec3| self.camera.forward().dot(p - eye);
        let half = (self.fov * 0.5).tan();
        let screen = |p: Vec3| (inverse * (p - eye)).truncate() / (depth(p) * half);
        // Walking along a line can put the sending socket behind the camera.
        // Clip in world space before projection so the pointer never flips.
        let near = (self.near * 2.).max(0.1);
        if depth(from).max(depth(to)) <= near {
            return None;
        }
        let clip = |a: Vec3, b: Vec3| {
            if depth(a) < near {
                a.lerp(b, (near - depth(a)) / (depth(b) - depth(a)))
            } else {
                a
            }
        };
        let (a, b) = (clip(from, to), clip(to, from));
        let length = a.distance(b);
        if !length.is_finite() || length < 0.001 {
            return None;
        }
        let travel = screen(b) - screen(a);
        let bearing = if travel.length_squared() < 0.0001 {
            // Looking exactly down a run. Up means away, down means incoming.
            if depth(b) > depth(a) {
                0.
            } else {
                std::f32::consts::PI
            }
        } else {
            (-travel.x).atan2(travel.y)
        };
        let turn = self.camera.rotation * Quat::from_rotation_z(bearing);
        // Cover the last few metres, even if the source is across the valley.
        // A close-coupled pair only gets one mark halfway between its ports.
        let span = length.min(4.8);
        let belt = kind == LinkKind::Belt;
        let count = ((span / 1.6).round() as usize).clamp(1, MARKS - 1);
        let mut poses = [None; MARKS];
        let [verdict, pointers @ ..] = &mut poses;
        let mut last: Option<Vec2> = None;
        for (i, pointer) in pointers.iter_mut().take(count).enumerate() {
            let gap = span * (i as f32 + 0.5) / count as f32;
            let point = b.lerp(a, gap / length);
            let pixel = screen(point);
            // Drop foreshortened repeats instead of stacking arrowheads.
            if last.is_some_and(|p| p.distance_squared(pixel) < 0.17_f32.powi(2)) {
                continue;
            }
            let height = depth(point) * half;
            let (small, large) = if belt { (0.28, 0.40) } else { (0.14, 0.28) };
            let scale = (1.6 * length)
                .clamp(small * height, large * height)
                .min(1.6);
            let Some(mark) = self.visible(plant, point, kind, scale) else {
                continue;
            };
            if verdict.is_none() {
                *verdict = Some(mark);
            }
            *pointer = Some(Transform {
                rotation: turn,
                ..mark
            });
            last = Some(pixel);
        }
        poses[0]?;
        Some(poses)
    }

    fn visible(self, plant: &Plant, point: Vec3, kind: LinkKind, scale: f32) -> Option<Transform> {
        // Clip the guide against a local section of the ghost and machine
        // casings. Moving and scaling it along the sightline keeps its
        // projection on the real path, including in a narrow socket gap.
        let extent = match kind {
            LinkKind::Belt => Vec3::new(0.30, 0.10, 0.30),
            LinkKind::Steam => Vec3::splat(0.155),
            LinkKind::Water => Vec3::splat(0.125),
            LinkKind::Power => Vec3::splat(0.07),
        };
        let stations = plant.stations.keys().filter_map(|&id| {
            let p = plant.station(id)?;
            let b = hitbox(p.kind, p.base, p.turns);
            Some((b.min, b.max))
        });
        let sleeve = (point - extent, point + extent);
        // The shared marker helper takes the foot of a 0.56 m envelope.
        // Use a point anchor so there is no heading or horizontal offset.
        let foot = point - Vec3::Y * (0.28 * scale);
        let mut pose = placement_mark::viewer_side(
            self.camera.translation,
            foot,
            Vec3::NEG_Z,
            scale,
            (foot, foot),
            std::iter::once(sleeve).chain(stations),
        )?;
        pose.translation += Vec3::Y * (0.28 * pose.scale.x);
        pose.rotation = self.camera.rotation;
        let depth = self
            .camera
            .forward()
            .dot(pose.translation - self.camera.translation);
        (depth > self.near).then_some(pose)
    }
}

pub(super) struct Cache {
    verdicts: [Handle<Mesh>; 2],
    pointer: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    entities: [Option<Entity>; MARKS],
    last: Option<View>,
}

impl FromWorld for Cache {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let verdicts = [false, true].map(|ok| meshes.add(placement_mark::facing_verdict(ok)));
        let pointer = meshes.add(placement_mark::facing_arrow());
        Self {
            verdicts,
            pointer,
            material: world
                .resource_mut::<Assets<StandardMaterial>>()
                .add(placement_mark::material()),
            entities: [None; MARKS],
            last: None,
        }
    }
}

pub(super) fn draw(
    mut commands: Commands,
    plant: Res<Plant>,
    session: Option<Res<Session>>,
    camera: Query<(&Transform, &Projection), With<Camera3d>>,
    mut guides: Query<(&mut Transform, &mut Mesh3d, &mut Visibility), Without<Camera3d>>,
    mut cache: Local<Cache>,
) {
    let next = plant
        .proposed
        .filter(|_| session.is_some_and(|s| !s.paused && !s.pack))
        .and_then(|link| {
            let (camera, Projection::Perspective(lens)) = camera.single().ok()? else {
                return None;
            };
            Some(View {
                link,
                camera: *camera,
                fov: lens.fov,
                near: lens.near,
            })
        });
    if cache.last == next {
        return;
    }
    cache.last = next;
    let Some(view) = next else {
        for slot in &mut cache.entities {
            if let Some(id) = slot.take() {
                commands.entity(id).try_despawn();
            }
        }
        return;
    };
    let poses = view.layout(&plant).unwrap_or([None; MARKS]);
    for (index, pose) in poses.into_iter().enumerate() {
        let mesh = if index == 0 {
            &cache.verdicts[usize::from(view.link.3)]
        } else {
            &cache.pointer
        };
        if let Some(id) = cache.entities[index]
            && let Ok((mut current, mut shape, mut visibility)) = guides.get_mut(id)
        {
            if let Some(transform) = pose {
                current.set_if_neq(transform);
                if shape.id() != mesh.id() {
                    *shape = Mesh3d(mesh.clone());
                }
                visibility.set_if_neq(Visibility::Inherited);
            } else {
                visibility.set_if_neq(Visibility::Hidden);
            }
        } else if let Some(transform) = pose {
            let id = commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(cache.material.clone()),
                    transform,
                    NotShadowCaster,
                ))
                .id();
            cache.entities[index] = Some(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(kind: LinkKind, a: Vec3, b: Vec3) -> View {
        View {
            link: (kind, a, b, true),
            camera: Transform::from_xyz(0., 1.65, 0.),
            near: 0.035,
            fov: 70_f32.to_radians(),
        }
    }

    #[test]
    fn arrow_follows_the_projected_route_in_both_directions() {
        let plant = Plant::default();
        let from = Vec3::new(-2., 0.4, -3.);
        let to = Vec3::new(1.5, 2., -5.);
        for kind in [
            LinkKind::Belt,
            LinkKind::Steam,
            LinkKind::Water,
            LinkKind::Power,
        ] {
            for (a, b) in [(from, to), (to, from)] {
                let mut v = view(kind, a, b);
                v.camera.look_at((a + b) * 0.5, Vec3::Y);
                let screen = |p: Vec3| {
                    let ray = p - v.camera.translation;
                    Vec2::new(v.camera.right().dot(ray), v.camera.up().dot(ray))
                        / v.camera.forward().dot(ray)
                };
                let travel = (screen(b) - screen(a)).normalize();
                let poses = v.layout(&plant).unwrap();
                assert_eq!(poses[0].unwrap().rotation, v.camera.rotation);
                assert_eq!(poses[0].unwrap().translation, poses[1].unwrap().translation);
                for arrow in poses[1..].iter().flatten() {
                    let center = screen(arrow.translation);
                    let tip = screen(arrow.transform_point(Vec3::Y * 0.276));
                    assert!((tip - center).normalize().dot(travel) > 0.9999);
                    assert!((center - screen(a)).perp_dot(travel).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn short_and_axial_spans_have_only_one_pointer_and_clip_at_the_eye() {
        let plant = Plant::default();
        let a = Vec3::new(-0.15, 1.39, -4.);
        let b = a + Vec3::X * 0.30;
        let short = view(LinkKind::Steam, a, b).layout(&plant).unwrap();
        assert_eq!(short.iter().flatten().count(), 2);
        assert!(short[1].unwrap().scale.x * 0.276 < a.distance(b) * 0.5);

        let back = Vec3::new(0., 1.65, 1.);
        let front = Vec3::new(0., 1.65, -4.);
        for (a, b, up) in [(back, front, Vec3::Y), (front, back, Vec3::NEG_Y)] {
            let poses = view(LinkKind::Power, a, b).layout(&plant).unwrap();
            assert_eq!(poses.iter().flatten().count(), 2);
            let arrow = poses[1].unwrap();
            assert!(arrow.translation.z < -0.035);
            assert!((arrow.rotation * Vec3::Y).dot(up) > 0.9999);
        }
        assert!(
            view(LinkKind::Steam, back, back + Vec3::X)
                .layout(&plant)
                .is_none()
        );
    }

    #[test]
    fn verdict_changes_in_place_and_clears_on_pause_pack_and_reset() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Session>()
            .init_resource::<Plant>()
            .add_systems(PostUpdate, draw);
        let mut v = view(
            LinkKind::Steam,
            Vec3::new(-0.7, 1.39, -4.),
            Vec3::new(0.7, 1.39, -4.),
        );
        app.world_mut().spawn((Camera3d::default(), v.camera));
        let marks = |app: &mut App| {
            let w = app.world_mut();
            w.query_filtered::<(Entity, &Mesh3d, &Transform), With<NotShadowCaster>>()
                .iter(w)
                .map(|(id, m, t)| (id, (m.id(), *t)))
                .collect::<std::collections::HashMap<_, _>>()
        };
        app.world_mut()
            .resource_mut::<Plant>()
            .preview_link(Some(v.link));
        app.update();
        let ready = marks(&mut app);
        assert_eq!(ready.len(), 2);
        app.update();
        assert_eq!(marks(&mut app), ready);
        v.link.3 = false;
        app.world_mut()
            .resource_mut::<Plant>()
            .preview_link(Some(v.link));
        app.update();
        let blocked = marks(&mut app);
        assert_eq!(blocked.len(), ready.len());
        let mut changed = 0;
        for (id, (mesh, pose)) in ready {
            let (current, now) = blocked[&id];
            assert_eq!(pose, now);
            changed += usize::from(mesh != current);
        }
        assert_eq!(changed, 1);
        app.world_mut().resource_mut::<Session>().paused = true;
        app.update();
        assert!(marks(&mut app).is_empty());
        app.world_mut().resource_mut::<Session>().paused = false;
        app.world_mut().resource_mut::<Session>().pack = true;
        app.update();
        assert!(marks(&mut app).is_empty());
        app.world_mut().resource_mut::<Session>().pack = false;
        app.update();
        assert_eq!(marks(&mut app).len(), 2);
        app.world_mut().resource_mut::<Plant>().clear();
        app.update();
        assert!(marks(&mut app).is_empty());
        assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 3);
    }
}
