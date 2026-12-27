//! Construction changes infrequently, so static pieces share a mesh per
//! 16 metre square. A moved cursor never rebuilds a room or rasterizes text.
use super::{Piece, Site, SitePreview};
use crate::building::{MeshBatch, ghost_material, glass_material, letter_material, solid_material};
use bevy::{ecs::system::SystemParam, prelude::*, render::view::VisibilitySystems};
use std::collections::{BTreeMap, BTreeSet};

pub struct SitePlugin;

impl Plugin for SitePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Site>()
            .init_resource::<Ghost>()
            .init_resource::<Palette>()
            .add_systems(PostUpdate, draw.before(VisibilitySystems::CalculateBounds));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tint {
    Clear,
    Warning,
    Invalid,
}

#[derive(Resource, Default)]
pub struct Ghost {
    target: Option<(Piece, Tint)>,
    generation: u64,
}

impl Ghost {
    pub fn show(&mut self, preview: &SitePreview, warning: bool) {
        let tint = match (preview.result.is_ok(), warning) {
            (false, _) => Tint::Invalid,
            (true, true) => Tint::Warning,
            (true, false) => Tint::Clear,
        };
        self.generation = preview.generation;
        if !self
            .target
            .as_ref()
            .is_some_and(|(p, old)| *p == preview.piece && *old == tint)
        {
            self.target = Some((preview.piece.clone(), tint));
        }
    }

    pub fn clear(&mut self) {
        self.target = None;
    }
}

#[derive(Resource)]
struct Palette {
    solid: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    valid: Handle<StandardMaterial>,
    warning: Handle<StandardMaterial>,
    invalid: Handle<StandardMaterial>,
}

impl FromWorld for Palette {
    fn from_world(world: &mut World) -> Self {
        let mut assets = world.resource_mut::<Assets<StandardMaterial>>();
        Self {
            solid: assets.add(solid_material()),
            glass: assets.add(glass_material()),
            valid: assets.add(ghost_material(true)),
            warning: assets.add(StandardMaterial {
                base_color: Color::srgba(1., 0.68, 0.12, 0.56),
                ..ghost_material(true)
            }),
            invalid: assets.add(ghost_material(false)),
        }
    }
}

type Chunk = (i32, i32);
const SIDE: i32 = 8;
fn chunk(x: i32, z: i32) -> Chunk {
    (x.div_euclid(SIDE), z.div_euclid(SIDE))
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Layer {
    Structure(Chunk),
    Glass(Chunk),
    Letters,
    Preview,
}

#[derive(Default)]
struct Cache {
    generation: u64,
    chunks: BTreeMap<Chunk, Vec<Entity>>,
    labels: u64,
    lettering: Option<Entity>,
    ghost: Option<(Entity, Piece, Tint)>,
}

#[derive(SystemParam)]
struct Painter<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    images: ResMut<'w, Assets<Image>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    palette: Res<'w, Palette>,
}

impl Painter<'_, '_> {
    fn spawn(&mut self, layer: Layer, mesh: Mesh, material: Handle<StandardMaterial>) -> Entity {
        self.commands
            .spawn((
                layer,
                Mesh3d(self.meshes.add(mesh)),
                MeshMaterial3d(material),
            ))
            .insert_if(bevy::pbr::NotShadowCaster, || {
                !matches!(layer, Layer::Structure(_))
            })
            .id()
    }

    fn chunk(&mut self, cache: &mut Cache, site: &Site, key: Chunk) {
        if let Some(old) = cache.chunks.remove(&key) {
            for entity in old {
                self.commands.entity(entity).try_despawn();
            }
        }
        let (x, z) = (key.0 * SIDE, key.1 * SIDE);
        let pieces = (x..x + SIDE)
            .flat_map(|x| (z..z + SIDE).flat_map(move |z| site.buildings.at(x, z).map(|(_, p)| p)));
        let batch = MeshBatch::surfaces(pieces);
        if batch.solid.count_vertices() == 0 {
            return;
        }
        let mut entities = vec![self.spawn(
            Layer::Structure(key),
            batch.solid,
            self.palette.solid.clone(),
        )];
        if let Some(glass) = batch.glass {
            entities.push(self.spawn(Layer::Glass(key), glass, self.palette.glass.clone()));
        }
        cache.chunks.insert(key, entities);
    }

    fn labels(&mut self, cache: &mut Cache, site: &Site) {
        if let Some(old) = cache.lettering.take() {
            self.commands.entity(old).try_despawn();
        }
        if let Some((mesh, atlas)) = MeshBatch::labels(site.buildings.iter().map(|(_, p)| p)) {
            let material = self.materials.add(letter_material(self.images.add(atlas)));
            cache.lettering = Some(self.spawn(Layer::Letters, mesh, material));
        }
        cache.labels = site.changes.labels;
    }

    fn preview(&mut self, cache: &mut Cache, target: Option<&(Piece, Tint)>) {
        let Some((piece, state)) = target else {
            if let Some((entity, ..)) = cache.ghost.take() {
                self.commands.entity(entity).try_despawn();
            }
            return;
        };
        let tint = match state {
            Tint::Clear => &self.palette.valid,
            Tint::Warning => &self.palette.warning,
            Tint::Invalid => &self.palette.invalid,
        };
        if let Some((entity, old, previous)) = &mut cache.ghost
            && old == piece
        {
            if *previous != *state {
                self.commands
                    .entity(*entity)
                    .insert(MeshMaterial3d(tint.clone()));
                *previous = *state;
            }
            return;
        }
        if let Some((entity, ..)) = cache.ghost.take() {
            self.commands.entity(entity).try_despawn();
        }
        let entity = self.spawn(Layer::Preview, piece.ghost(), tint.clone());
        cache.ghost = Some((entity, piece.clone(), *state));
    }
}

fn draw(site: Res<Site>, ghost: Res<Ghost>, mut cache: Local<Cache>, mut painter: Painter) {
    if cache.generation != site.generation() {
        if cache.generation != 0 && cache.generation == site.changes.previous {
            if let Some((x, z)) = site.changes.bay {
                painter.chunk(&mut cache, &site, chunk(x, z));
            }
        } else {
            // Loading, undo, or several edits in one frame. Include old keys
            // so empty chunks disappear even when the next site has no pieces.
            let mut keys: BTreeSet<_> = cache.chunks.keys().copied().collect();
            keys.extend(
                site.buildings
                    .iter()
                    .map(|(_, p)| chunk(p.plan.x, p.plan.z)),
            );
            for key in keys {
                painter.chunk(&mut cache, &site, key);
            }
        }
        if cache.labels != site.changes.labels {
            painter.labels(&mut cache, &site);
        }
        cache.generation = site.generation();
    }
    let target = ghost
        .target
        .as_ref()
        .filter(|_| ghost.generation == site.generation());
    painter.preview(&mut cache, target);
}
