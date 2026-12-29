//! Persistent terrain and sky, plus independently replaceable 100 m vegetation
//! batches. Only nearby cells include detailed boughs, grass and cast shadows.
mod ground;
mod land;
mod props;

use super::{
    ACROSS, CHUNK, COUNT, DEEP_DRILL_RADIUS, LIMIT, Node, Valley, height, layout::Scatter,
};
use crate::{Graphics, backdrop, yard::Yard};
use bevy::prelude::*;
use std::f32::consts::TAU;

pub struct ValleyPlugin;

impl Plugin for ValleyPlugin {
    fn build(&self, app: &mut App) {
        ground::install(app);
        app.init_resource::<Valley>()
            .init_resource::<Graphics>()
            .add_systems(PostUpdate, sync);
        #[cfg(any(test, feature = "dev-mcp"))]
        app.init_resource::<VegetationStats>();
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

#[cfg(any(test, feature = "dev-mcp"))]
#[derive(Resource, Default, serde::Serialize)]
pub(crate) struct VegetationStats {
    pub detailed: usize,
    pub grass: usize,
    pub shadows: usize,
    pub pending: usize,
}

#[derive(Default)]
struct Batch {
    geometry: Option<Entity>,
    meadow: Option<Entity>,
    shadows: Option<Entity>,
    revision: u64,
    detail: u32,
    grass: u32,
    shadowed: bool,
}

// Cache the radius that enabled a layer, or zero if absent. Motion gets a
// 33 m exit margin (155 -> 188 by default). A new setting takes effect at
// its exact radius, so returning from Ultra restores the original view.
fn active_radius(distance: f32, requested: u32, previous: u32) -> u32 {
    let margin = if requested == previous { 33. } else { 0. };
    if distance < requested as f32 + margin {
        requested
    } else {
        0
    }
}

#[derive(Default)]
struct Scene {
    generation: u64,
    sky: Option<Entity>,
    ground: Option<Entity>,
    marker: Option<Entity>,
    selected: Option<u32>,
    batches: Vec<Batch>,
    deposits: Vec<Vec2>,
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
    graphics: Res<Graphics>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    #[cfg(any(test, feature = "dev-mcp"))] mut stats: ResMut<VegetationStats>,
    camera: Query<&Transform, With<Camera3d>>,
) {
    #[cfg(any(test, feature = "dev-mcp"))]
    {
        *stats = VegetationStats::default();
    }
    let changed = scene.generation != valley.generation;
    if changed {
        remove(&mut commands, &mut scene.sky);
        remove(&mut commands, &mut scene.ground);
        remove(&mut commands, &mut scene.marker);
        for batch in &mut scene.batches {
            remove(&mut commands, &mut batch.geometry);
            remove(&mut commands, &mut batch.meadow);
            remove(&mut commands, &mut batch.shadows);
        }
        *scene = Scene::default();
    }
    if valley.generation == 0 {
        return;
    }
    if changed {
        scene.ground = Some(
            commands
                .spawn((
                    Mesh3d(meshes.add(land::landscape().into_mesh())),
                    MeshMaterial3d::<ground::Landscape>::default(),
                    bevy::pbr::NotShadowCaster,
                ))
                .id(),
        );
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
        scene.deposits = valley
            .nodes()
            .iter()
            .filter(|n| n.requires_drill())
            .map(|n| n.position.xz())
            .collect();
        let mut sky = Yard::default();
        backdrop::panorama(&mut sky, Some(fog().color));
        scene.sky = spawn(
            &mut commands,
            sky,
            &materials.add(material(false, AlphaMode::Opaque)),
            6.75,
        );
    }
    let eye = camera.iter().next().map_or(Vec3::ZERO, |t| t.translation);
    let video = &graphics.active;
    let mut transitioned = false;
    let scene = &mut *scene;
    for (i, batch) in scene.batches.iter_mut().enumerate() {
        let corner = chunk_corner(i);
        let distance = (corner + Vec2::splat(CHUNK * 0.5)).distance(eye.xz());
        let requested = active_radius(distance, video.detail_distance, batch.detail);
        // At load, build the usual near field and stream any extra detail
        // over subsequent frames. Always draw every exposed resource.
        let detail = if changed && distance >= 155. {
            0
        } else {
            requested
        };
        let grass = active_radius(distance, video.grass_distance, batch.grass);
        let shadowed = detail != 0 && video.vegetation_shadows;
        let revision = valley.chunks[i].revision;
        let dirty = changed || revision != batch.revision;
        let props_changed = (batch.detail != 0) != (detail != 0);
        let meadow_changed = (batch.grass != 0) != (grass != 0);
        let shadows_changed = batch.shadowed != shadowed;
        let transition = props_changed || meadow_changed || shadows_changed;
        // Harvest and regrowth revisions bypass the one-cell visual budget.
        if transition && transitioned && !dirty {
            #[cfg(any(test, feature = "dev-mcp"))]
            {
                stats.pending += 1;
            }
            continue;
        }
        transitioned |= transition;
        batch.revision = revision;
        batch.detail = detail;
        batch.grass = grass;
        batch.shadowed = shadowed;
        #[cfg(any(test, feature = "dev-mcp"))]
        if detail != requested {
            stats.pending += 1;
        }
        if dirty || props_changed {
            remove(&mut commands, &mut batch.geometry);
            let mut geo = Yard::default();
            for &id in &valley.chunks[i].ids {
                draw_resource(&mut geo, &valley, id, detail != 0);
            }
            batch.geometry = spawn(&mut commands, geo, &scene.solid, 1.);
        }
        if meadow_changed {
            remove(&mut commands, &mut batch.meadow);
            if grass != 0 {
                let mut meadow = Yard::default();
                land::meadow(&mut meadow, corner, i as u32, &scene.deposits);
                batch.meadow = spawn(&mut commands, meadow, &scene.solid, 1.);
            }
        }
        if dirty || shadows_changed {
            remove(&mut commands, &mut batch.shadows);
            if shadowed {
                let mut shadows = Yard::default();
                for n in exposed(&valley, i) {
                    props::shadow(&mut shadows, n);
                }
                batch.shadows = spawn(&mut commands, shadows, &scene.shade, 1.);
            }
        }
    }
    #[cfg(any(test, feature = "dev-mcp"))]
    for batch in &scene.batches {
        stats.detailed += usize::from(batch.detail != 0 && batch.geometry.is_some());
        stats.grass += usize::from(batch.meadow.is_some());
        stats.shadows += usize::from(batch.shadows.is_some());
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

fn exposed(valley: &Valley, i: usize) -> impl Iterator<Item = &Node> {
    valley.chunks[i]
        .ids
        .iter()
        .copied()
        .filter_map(|id| valley.exposed(id))
}

// A drill replaces the spire but leaves the mineral bed under its feet.
fn draw_resource(geo: &mut Yard, valley: &Valley, id: u32, detailed: bool) {
    let Some(n) = valley.node(id) else { return };
    let claimed = valley.drilled[id as usize];
    if n.requires_drill() {
        props::deposit(geo, n, claimed || valley.stock(n) == 0);
    } else if !claimed && valley.stock(n) > 0 {
        props::draw(geo, n, detailed);
    }
}

fn marker(n: &Node) -> Yard {
    let mut geo = Yard::default();
    let (r, lift) = if n.requires_drill() {
        (DEEP_DRILL_RADIUS, 0.115)
    } else {
        (n.radius + 0.16, 0.038)
    };
    // Broken cream brackets follow the local slope without obscuring the plant.
    for i in 0..24 {
        if i % 6 >= 4 {
            continue;
        }
        let corner = |j: i32, radius: f32| {
            let mut p = n.position + radial(j as f32 * TAU / 24.) * radius;
            p.y = height(p.x, p.z) + lift;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_a_drill_bed_does_not_reroll_the_meadow() {
        let mut original = Yard::default();
        let mut cleared = Yard::default();
        let corner = Vec2::splat(-CHUNK);
        land::meadow(&mut original, corner, 44, &[]);
        let bed = Vec3::from(original.points[0]).xz();
        land::meadow(&mut cleared, corner, 44, &[bed]);
        assert!(!cleared.points.is_empty() && cleared.points.len() < original.points.len());
        let mut before = original.points.into_iter();
        for p in cleared.points {
            assert!(Vec3::from(p).xz().distance(bed) > DEEP_DRILL_RADIUS);
            assert!(before.any(|old| old == p));
        }
    }

    #[test]
    fn drilling_hides_only_the_spire_and_legacy_cleared_beds_stay_flat() {
        let mut valley = Valley::new(0);
        let n = *valley.drill_site(-42., -14.).unwrap();
        assert!(n.requires_drill());
        let geometry = |valley: &Valley, detailed| {
            let mut y = Yard::default();
            draw_resource(&mut y, valley, n.id, detailed);
            y.points.into_iter().map(Vec3::from).collect::<Vec<_>>()
        };
        let raised = geometry(&valley, true);
        assert_eq!(raised, geometry(&valley, false));
        assert!(raised.iter().any(|v| v.y >= n.position.y + n.height));
        assert!(valley.set_drilled(n.id, true));
        let bed = geometry(&valley, true);
        assert!(
            bed.iter()
                .any(|v| v.xz().distance(n.position.xz()) > DEEP_DRILL_RADIUS)
        );
        for v in &bed {
            let on_rim = v.xz().distance(n.position.xz()) > DEEP_DRILL_RADIUS;
            assert!(v.y - height(v.x, v.z) < if on_rim { 0.2 } else { 0.1 });
        }
        assert!(raised.starts_with(&bed));
        assert!(
            raised[bed.len()..]
                .iter()
                .all(|v| v.xz().distance(n.position.xz()) <= n.radius + 0.001)
        );
        assert!(valley.set_drilled(n.id, false));
        assert_eq!(raised, geometry(&valley, true));
        valley.state.changes.insert(
            n.id,
            super::super::Change {
                remaining: 0,
                returns_at: None,
            },
        );
        assert_eq!(bed, geometry(&valley, true));
        assert_eq!(valley.drill_site(-42., -14.).unwrap().id, n.id);
    }

    #[test]
    fn motion_keeps_nearby_cells_but_a_new_distance_resets_the_margin() {
        assert_eq!(active_radius(154., 155, 0), 155);
        assert_eq!(active_radius(155., 155, 0), 0);
        assert_eq!(active_radius(187., 155, 155), 155);
        assert_eq!(active_radius(188., 155, 155), 0);
        assert_eq!(active_radius(158., 155, 250), 0);
        assert_eq!(active_radius(0., 0, 155), 0);
    }

    #[test]
    fn live_layers_are_bounded_and_leave_harvestables_intact() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_plugins(ValleyPlugin)
            .insert_resource(Valley::new(0));
        let layers = |app: &App| {
            let s = app.world().resource::<VegetationStats>();
            [s.detailed, s.grass, s.shadows, s.pending]
        };
        app.update();
        assert_eq!(layers(&app), [4, 4, 4, 0]);

        // At spawn four 100 m cells meet at the camera. Sixteen centers
        // are inside 250 m. Only one cell may transition on each update.
        {
            let mut graphics = app.world_mut().resource_mut::<Graphics>();
            graphics.active.detail_distance = 250;
            graphics.active.grass_distance = 0;
            graphics.active.vegetation_shadows = false;
        }
        app.update();
        assert_eq!(layers(&app)[3], 15);
        for _ in 0..15 {
            app.update();
        }
        assert_eq!(layers(&app), [16, 0, 0, 0]);
        let valley = app.world().resource::<Valley>();
        let fiber = valley
            .nearest(crate::valley::ResourceKind::Fiber, Vec3::ZERO)
            .unwrap();
        assert!(
            exposed(valley, super::super::index(fiber.position)).any(|node| node.id == fiber.id)
        );

        app.world_mut().resource_mut::<Graphics>().active = default();
        for _ in 0..16 {
            app.update();
        }
        assert_eq!(layers(&app), [4, 4, 4, 0]);
        app.insert_resource(Valley::default());
        app.update();
        assert_eq!(layers(&app), [0; 4]);
    }
}
