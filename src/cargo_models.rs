//! One render system calls cargo.sync() once per frame with the complete
//! live belt snapshot. Supply world transforms at deck height. Local +X
//! spans the belt, +Y is the deck normal, +Z follows the run. Scale uniformly
//! in metres. An empty snapshot hides all cargo, including after a load.

#[path = "cargo_shapes.rs"]
mod cargo_shapes;
pub(crate) use cargo_shapes::cargo;

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    render::{render_asset::RenderAssetUsages, render_resource::PrimitiveTopology},
};
use solfall_sim::Item;
use std::collections::BTreeMap;

/// Read the real catalog ID from visible entities for inspection and MCP.
/// Hidden spare instances do not represent inventory.
#[derive(Component)]
pub struct CargoModel(pub Item);

struct Batch {
    mesh: Handle<Mesh>,
    instances: Vec<Entity>,
    used: usize,
}

#[derive(Default)]
struct Cache {
    material: Option<Handle<StandardMaterial>>,
    batches: BTreeMap<Item, Batch>,
}

/// Keep the same mesh and material handles on equal items so Bevy can
/// instance them. The render cache belongs to the calling system.
#[derive(SystemParam)]
pub struct CargoModels<'w, 's> {
    cache: Local<'s, Cache>,
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    slots: Query<
        'w,
        's,
        (
            &'static CargoModel,
            &'static mut Transform,
            &'static mut Visibility,
        ),
        Without<Camera3d>,
    >,
}

impl CargoModels<'_, '_> {
    /// One placement per unit in a Belt link's cargo queue. The caller owns
    /// interpolation and blocked-port spacing. Never use last_item here.
    pub fn sync(&mut self, placements: impl IntoIterator<Item = (Item, Transform)>) {
        let cache = &mut *self.cache;
        for batch in cache.batches.values_mut() {
            batch.used = 0;
        }
        for (item, pose) in placements {
            if item == Item::Water
                || !pose.is_finite()
                || !pose.rotation.is_normalized()
                || pose.scale.min_element() <= 0.
            {
                continue;
            }
            let material = cache.material.get_or_insert_with(|| {
                self.materials.add(StandardMaterial {
                    unlit: true,
                    ..default()
                })
            });
            let batch = cache.batches.entry(item).or_insert_with(|| Batch {
                mesh: self.meshes.add(model(item)),
                instances: Vec::new(),
                used: 0,
            });
            let i = batch.used;
            batch.used += 1;
            if let Some(&id) = batch.instances.get(i)
                && let Ok((model, mut transform, mut visibility)) = self.slots.get_mut(id)
            {
                debug_assert_eq!(model.0, item);
                transform.set_if_neq(pose);
                visibility.set_if_neq(Visibility::Inherited);
                continue;
            }
            let id = self
                .commands
                .spawn((
                    CargoModel(item),
                    Mesh3d(batch.mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    pose,
                ))
                .id();
            if i == batch.instances.len() {
                batch.instances.push(id);
            } else {
                // A world reload may have removed the instance outside this cache.
                batch.instances[i] = id;
            }
        }
        for batch in cache.batches.values_mut() {
            // Keep one idle slot for intermittent deliveries, bounded even
            // when a large loaded factory is replaced by an empty one.
            if let Some(&spare) = batch.instances.get(batch.used) {
                if let Ok((_, _, mut visibility)) = self.slots.get_mut(spare) {
                    visibility.set_if_neq(Visibility::Hidden);
                }
                for id in batch.instances.drain(batch.used + 1..) {
                    self.commands.entity(id).try_despawn();
                }
            }
        }
    }
}

pub fn model(item: Item) -> Mesh {
    let sun = crate::palette::SUN.normalize();
    let warm = Vec3::new(0.97, 0.80, 0.64);
    let cool = Vec3::new(0.45, 0.53, 0.62);
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    cargo(item, |a, b, c, hex| {
        let [p, q, r] = [a, b, c].map(Vec3::from);
        let normal = (q - p).cross(r - p).normalize();
        let base = LinearRgba::from(Color::srgb_u8(
            (hex >> 16) as u8,
            (hex >> 8) as u8,
            hex as u8,
        ));
        // Use the plant's linear-light palette. Local light stays attached to
        // each load, avoiding texture drift as the belt moves.
        let key = normal.dot(sun).max(0.);
        let sky = 0.86 + 0.14 * normal.y;
        let rgb = Vec3::new(base.red, base.green, base.blue) * (cool * sky + warm * key);
        let tint = rgb.extend(1.).to_array();
        positions.extend([a, b, c]);
        normals.extend([normal.to_array(); 3]);
        colors.extend([tint; 3]);
    });
    Mesh::new(
        PrimitiveTopology::TriangleList,
        // Later instances need the shared mesh on the CPU to compute visibility bounds.
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[derive(Resource, Default)]
    struct Frame(Vec<(Item, Transform)>);

    fn scene() -> App {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Frame>()
            .add_systems(Update, |mut models: CargoModels, frame: Res<Frame>| {
                models.sync(frame.0.iter().copied());
            });
        app
    }

    fn step(app: &mut App, placements: &[(Item, Transform)]) -> Vec<(Entity, Item, Transform)> {
        app.world_mut().resource_mut::<Frame>().0 = placements.to_vec();
        app.update();
        let world = app.world_mut();
        world
            .query::<(Entity, &CargoModel, &Transform, &Visibility)>()
            .iter(world)
            .filter(|(_, _, _, v)| **v != Visibility::Hidden)
            .map(|(id, model, t, _)| (id, model.0, *t))
            .collect()
    }

    #[test]
    fn all_physical_items_fit_the_deck_and_have_finite_opaque_faces() {
        for &item in Item::ALL {
            if item == Item::Water {
                continue;
            }
            let mesh = model(item);
            assert!(mesh.asset_usage.contains(RenderAssetUsages::MAIN_WORLD));
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing positions")
            };
            let Some(VertexAttributeValues::Float32x3(normals)) =
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!("missing normals")
            };
            let Some(VertexAttributeValues::Float32x4(colors)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!("missing colors")
            };
            assert!(
                !positions.is_empty() && positions.len().is_multiple_of(3),
                "{item:?}"
            );
            assert_eq!(positions.len(), normals.len());
            assert_eq!(positions.len(), colors.len());
            assert!(
                positions.iter().any(|p| p[1].abs() < 1e-5),
                "{item:?} floats"
            );
            for &[x, y, z] in positions {
                assert!(
                    x.abs() <= 0.5 && z.abs() <= 0.5 && (-1e-5..=1.).contains(&y),
                    "{item:?}"
                );
            }
            assert!(
                normals.iter().all(|n| Vec3::from(*n).is_normalized()),
                "{item:?}"
            );
            assert!(
                colors
                    .iter()
                    .all(|c| c[3] == 1. && c.iter().all(|v| v.is_finite())),
                "{item:?}"
            );
        }
    }

    #[test]
    fn reuses_active_instances_and_one_spare_per_item() {
        let mut app = scene();
        let a = Transform::from_xyz(1., 0.72, 3.).with_scale(Vec3::splat(0.4));
        let b = Transform::from_xyz(2., 1.22, 3.)
            .with_rotation(Quat::from_rotation_x(-0.46))
            .with_scale(Vec3::splat(0.4));
        let first = step(&mut app, &[(Item::CopperWire, a), (Item::Water, b)]);
        assert_eq!(first.len(), 1);
        let id = first[0].0;
        assert_eq!(
            step(&mut app, &[(Item::CopperWire, b)]),
            [(id, Item::CopperWire, b)]
        );
        assert!(step(&mut app, &[]).is_empty());
        assert_eq!(
            step(&mut app, &[(Item::CopperWire, a)]),
            [(id, Item::CopperWire, a)]
        );
        let many = step(
            &mut app,
            &[
                (Item::CopperWire, a),
                (Item::CopperWire, b),
                (Item::Coil, a),
            ],
        );
        assert_eq!(many.len(), 3);
        let world = app.world_mut();
        assert_eq!(world.resource::<Assets<Mesh>>().len(), 2);
        assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), 1);
        assert!(step(&mut app, &[]).is_empty());
        let world = app.world_mut();
        assert_eq!(world.query::<&CargoModel>().iter(world).count(), 2);
        world.despawn(id);
        let next = step(&mut app, &[(Item::CopperWire, b)]);
        assert_eq!(next.len(), 1);
        assert_ne!(next[0].0, id);
        assert_eq!(next[0].1, Item::CopperWire);
    }

    #[test]
    fn invalid_poses_do_not_create_ghost_items() {
        let mut app = scene();
        assert!(
            step(
                &mut app,
                &[
                    (Item::Water, Transform::IDENTITY),
                    (Item::Coal, Transform::from_xyz(f32::NAN, 1., 1.)),
                    (Item::SteelPlate, Transform::from_scale(Vec3::ZERO)),
                    (
                        Item::RawIron,
                        Transform::from_rotation(Quat::from_xyzw(0., 0., 0., 0.))
                    ),
                ]
            )
            .is_empty()
        );
        assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 0);
    }

    #[test]
    fn delivered_and_disconnected_stock_leave_no_models() {
        use solfall_sim::{Factory, HZ, LinkKind, StationKind, Study, Tile};
        let mut app = scene();
        let mut factory = Factory::default();
        factory.progress.studies.insert(Study::MaterialHandling);
        factory.inventory.add(Item::Plank, 8);
        factory.inventory.add(Item::Belt, 12);
        factory.inventory.add(Item::SteelPlate, 2);
        let from = factory
            .place(StationKind::IndustrialCrate, Tile::new(0, 0, 0))
            .unwrap();
        let to = factory
            .place(StationKind::IndustrialCrate, Tile::new(8, 0, 0))
            .unwrap();
        factory.connect(from, to, LinkKind::Belt).unwrap();
        let feed = |f: &mut Factory, item| {
            f.inventory.add(item, 1);
            f.insert(from, item, 1).unwrap();
        };
        feed(&mut factory, Item::RawCopper);
        feed(&mut factory, Item::SteelPlate);
        let draw = |app: &mut App, f: &Factory| {
            let placements: Vec<_> = f
                .links
                .iter()
                .flat_map(|l| &l.cargo)
                .enumerate()
                .map(|(i, c)| (c.item, Transform::from_xyz(i as f32, 0.74, 0.)))
                .collect();
            let mut items: Vec<_> = step(app, &placements)
                .into_iter()
                .map(|(_, item, _)| item)
                .collect();
            items.sort();
            items
        };
        for _ in 0..4 * HZ {
            factory.tick();
        }
        assert_eq!(
            draw(&mut app, &factory),
            [Item::RawCopper, Item::SteelPlate]
        );
        factory.set_paused(to, true).unwrap();
        for _ in 0..6 * HZ {
            factory.tick();
        }
        assert_eq!(
            draw(&mut app, &factory),
            [Item::RawCopper, Item::SteelPlate]
        );
        factory.set_paused(to, false).unwrap();
        for _ in 0..HZ {
            factory.tick();
        }
        assert!(factory.links[0].last_item.is_some());
        assert!(draw(&mut app, &factory).is_empty());
        feed(&mut factory, Item::CopperWire);
        for _ in 0..2 * HZ {
            factory.tick();
        }
        assert_eq!(draw(&mut app, &factory), [Item::CopperWire]);
        factory.disconnect(from, to, LinkKind::Belt).unwrap();
        assert!(draw(&mut app, &factory).is_empty());
        assert_eq!(factory.inventory.get(Item::CopperWire), 1);
    }
}
