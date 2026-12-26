//! Persistent terrain and sky, plus independently replaceable 100 m vegetation
//! batches. Only nearby cells include detailed boughs, grass and cast shadows.
mod land;
mod props;

use super::{ACROSS, CHUNK, COUNT, LIMIT, Node, Valley, height, layout::Scatter};
use crate::{backdrop, yard::Yard};
use bevy::prelude::*;
use std::f32::consts::TAU;

pub struct ValleyPlugin;

impl Plugin for ValleyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Valley>().add_systems(PostUpdate, sync);
    }
}

/// Attach to the play camera. Sky colors have their own atmospheric falloff.
pub fn fog() -> DistanceFog {
    DistanceFog {
        color: Color::srgb(0.55, 0.69, 0.81),
        falloff: FogFalloff::Exponential { density: 0.00165 },
        ..default()
    }
}

#[derive(Default)]
struct Batch {
    geometry: Option<Entity>,
    shadows: Option<Entity>,
    revision: u64,
    detailed: bool,
}

#[derive(Default)]
struct Scene {
    generation: u64,
    sky: Option<Entity>,
    ground: Option<Entity>,
    marker: Option<Entity>,
    selected: Option<u32>,
    batches: Vec<Batch>,
    solid: Handle<StandardMaterial>,
    shade: Handle<StandardMaterial>,
}

fn remove(commands: &mut Commands, entity: &mut Option<Entity>) {
    if let Some(e) = entity.take() {
        commands.entity(e).try_despawn();
    }
}

fn sync(
    mut commands: Commands,
    mut scene: Local<Scene>,
    valley: Res<Valley>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    camera: Query<&Transform, With<Camera3d>>,
) {
    let changed = scene.generation != valley.generation;
    if changed {
        remove(&mut commands, &mut scene.sky);
        remove(&mut commands, &mut scene.ground);
        remove(&mut commands, &mut scene.marker);
        for batch in &mut scene.batches {
            remove(&mut commands, &mut batch.geometry);
            remove(&mut commands, &mut batch.shadows);
        }
        *scene = Scene::default();
    }
    if valley.generation == 0 {
        return;
    }
    let material = |fog_enabled, alpha_mode| StandardMaterial {
        unlit: true,
        cull_mode: None,
        fog_enabled,
        alpha_mode,
        ..default()
    };
    let mut spawn =
        |commands: &mut Commands, geo: Yard, mat: &Handle<StandardMaterial>, scale: f32| {
            if geo.points.is_empty() {
                return None;
            }
            Some(
                commands
                    .spawn((
                        Mesh3d(meshes.add(geo.into_mesh())),
                        bevy::pbr::NotShadowCaster,
                        MeshMaterial3d(mat.clone()),
                        Transform::from_scale(Vec3::splat(scale)),
                    ))
                    .id(),
            )
        };
    if changed {
        scene.generation = valley.generation;
        scene.solid = materials.add(material(true, AlphaMode::Opaque));
        scene.shade = materials.add(material(true, AlphaMode::Blend));
        scene.batches = (0..COUNT).map(|_| Batch::default()).collect();
        let mut sky = Yard::default();
        backdrop::panorama(&mut sky, Some(fog().color));
        scene.sky = spawn(
            &mut commands,
            sky,
            &materials.add(material(false, AlphaMode::Opaque)),
            6.75,
        );
        scene.ground = spawn(&mut commands, land::landscape(), &scene.solid, 1.);
    }
    let eye = camera.iter().next().map_or(Vec3::ZERO, |t| t.translation);
    let mut lod_changed = false;
    let scene = &mut *scene;
    for (i, batch) in scene.batches.iter_mut().enumerate() {
        let d = (chunk_corner(i) + Vec2::splat(CHUNK * 0.5)).distance(eye.xz());
        // Hysteresis and at most one detail transition per frame after load.
        let detailed = d < if batch.detailed { 188. } else { 155. };
        let dirty = batch.revision != valley.chunks[i].revision;
        if !changed && !dirty && (lod_changed || detailed == batch.detailed) {
            continue;
        }
        lod_changed |= detailed != batch.detailed;
        let (geometry, shadows) = vegetation(&valley, i, detailed);
        let previous = std::mem::replace(
            batch,
            Batch {
                geometry: spawn(&mut commands, geometry, &scene.solid, 1.),
                shadows: spawn(&mut commands, shadows, &scene.shade, 1.),
                revision: valley.chunks[i].revision,
                detailed,
            },
        );
        for e in [previous.geometry, previous.shadows].into_iter().flatten() {
            commands.entity(e).try_despawn();
        }
    }
    if scene.selected != valley.selected {
        remove(&mut commands, &mut scene.marker);
        scene.selected = valley.selected;
        if let Some(n) = scene.selected.and_then(|id| valley.node(id)) {
            scene.marker = spawn(&mut commands, marker(n), &scene.solid, 1.);
        }
    }
}

fn chunk_corner(i: usize) -> Vec2 {
    Vec2::new((i % ACROSS) as f32, (i / ACROSS) as f32) * CHUNK - Vec2::splat(LIMIT)
}

fn vegetation(valley: &Valley, i: usize, detailed: bool) -> (Yard, Yard) {
    let mut geo = Yard::default();
    let mut shadows = Yard::default();
    for &id in &valley.chunks[i].ids {
        if valley.exposed(id) {
            let node = &valley.nodes[id as usize];
            props::draw(&mut geo, node, detailed);
            if detailed {
                props::shadow(&mut shadows, node);
            }
        }
    }
    if detailed {
        land::meadow(&mut geo, chunk_corner(i), i as u32);
    }
    (geo, shadows)
}

fn marker(n: &Node) -> Yard {
    let mut geo = Yard::default();
    let r = n.radius + 0.16;
    // Broken cream brackets follow the local slope without obscuring the plant.
    for i in 0..24 {
        if i % 6 >= 4 {
            continue;
        }
        let corner = |j: i32, radius: f32| {
            let mut p = n.position + radial(j as f32 * TAU / 24.) * radius;
            p.y = height(p.x, p.z) + 0.038;
            p
        };
        let [a, b, c, d] = [
            corner(i, r),
            corner(i + 1, r),
            corner(i + 1, r + 0.055),
            corner(i, r + 0.055),
        ];
        geo.flat([a, b, c], rgb(0xffe4a0));
        geo.flat([c, d, a], rgb(0xffe4a0));
    }
    geo
}

fn rgb(hex: u32) -> Vec3 {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        std::array::from_fn(|i| LinearRgba::from(Color::srgb_u8(i as u8, 0, 0)).red)
    });
    Vec3::new(
        t[(hex >> 16) as usize],
        t[((hex >> 8) & 255) as usize],
        t[(hex & 255) as usize],
    )
}

fn radial(angle: f32) -> Vec3 {
    Vec3::new(angle.sin(), 0., -angle.cos())
}

trait Paint {
    fn flat(&mut self, p: [Vec3; 3], color: Vec3);
    fn tint(&mut self, p: [Vec3; 3], colors: [Vec3; 3]);
}

impl Paint for Yard {
    fn flat(&mut self, p: [Vec3; 3], color: Vec3) {
        self.tint(p, [color; 3]);
    }
    fn tint(&mut self, p: [Vec3; 3], colors: [Vec3; 3]) {
        self.scenic_tri(p, colors.map(|v| v.extend(1.).to_array()));
    }
}
