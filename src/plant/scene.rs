//! The retained scene owns only render entities. Rebuild a model on
//! retrofit or rotation, a run on endpoint changes, and otherwise write
//! only changed transforms, cargo instances and utility indicators.
use super::{
    Activity, Key, LinkPreview, Plant, Preview, geometry, links,
    models::{self, Motion},
    rotation, size,
};
use bevy::{
    ecs::system::SystemParam,
    pbr::NotShadowCaster,
    prelude::*,
    render::{mesh::MeshAabb, primitives::Aabb},
};
use solfall_sim::{Id, Item, LinkKind, StationKind};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Scene {
    library: Library,
    placed: BTreeMap<Id, Placed>,
    links: BTreeMap<Key, Connected>,
    ghost: Option<Placed>,
    ghost_warning: bool,
    preview: Option<(LinkPreview, Connected)>,
}

// Render-only meshes lose their CPU vertices after extraction. Keep the
// local bounds with the handle so later instances still get frustum culling.
struct BoundedMesh {
    handle: Handle<Mesh>,
    bounds: Aabb,
}

type Parts = Vec<(Motion, BoundedMesh)>;

#[derive(Default)]
struct Library {
    meshes: BTreeMap<(StationKind, u8, bool), Parts>,
    parcels: BTreeMap<Item, BoundedMesh>,
    palette: Option<Palette>,
}

struct Palette {
    body: Handle<StandardMaterial>,
    active: Handle<StandardMaterial>,
    supply: Handle<StandardMaterial>,
    allowed: Handle<StandardMaterial>,
    warning: Handle<StandardMaterial>,
    denied: Handle<StandardMaterial>,
    shadow: Handle<StandardMaterial>,
    contact: BoundedMesh,
}

struct Placed {
    pose: Preview,
    supply: bool,
    activity: Activity,
    parts: Vec<(Motion, Entity)>,
    shadow: Option<Entity>,
}

struct Connected {
    path: Vec<Vec3>,
    frame: Entity,
    active: bool,
    supply: bool,
    treads: Vec<(Vec3, Entity)>,
    cargo: Vec<(Item, Entity)>,
}

#[derive(SystemParam)]
pub(super) struct Painter<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    poses: Query<'w, 's, &'static mut Transform>,
}

impl Painter<'_, '_> {
    fn upload(&mut self, mesh: Mesh) -> BoundedMesh {
        let bounds = mesh.compute_aabb().unwrap_or_default();
        BoundedMesh {
            handle: self.meshes.add(mesh),
            bounds,
        }
    }

    fn spawn(
        &mut self,
        mesh: &BoundedMesh,
        material: &Handle<StandardMaterial>,
        t: Transform,
    ) -> EntityCommands<'_> {
        self.commands.spawn((
            Mesh3d(mesh.handle.clone()),
            MeshMaterial3d(material.clone()),
            mesh.bounds,
            t,
        ))
    }

    fn update(&mut self, e: Entity, t: Transform) {
        if let Ok(mut current) = self.poses.get_mut(e) {
            current.set_if_neq(t);
        }
    }

    fn remove(&mut self, e: Entity) {
        self.commands.entity(e).try_despawn();
    }

    fn palette(&mut self) -> Palette {
        let mut mat = |base_color, alpha_mode| {
            self.materials.add(StandardMaterial {
                base_color,
                alpha_mode,
                cull_mode: None,
                unlit: true,
                ..default()
            })
        };
        Palette {
            body: mat(Color::WHITE, AlphaMode::Opaque),
            active: mat(Color::linear_rgb(1.28, 1.38, 1.29), AlphaMode::Opaque),
            supply: mat(Color::linear_rgb(1.35, 2.65, 2.55), AlphaMode::Opaque),
            allowed: mat(Color::srgba(0.38, 0.99, 0.86, 0.35), AlphaMode::Blend),
            warning: mat(Color::srgba(1., 0.68, 0.15, 0.42), AlphaMode::Blend),
            denied: mat(Color::srgba(1., 0.34, 0.22, 0.4), AlphaMode::Blend),
            shadow: mat(Color::WHITE, AlphaMode::Blend),
            contact: self.upload(geometry::shadow()),
        }
    }
}

impl Palette {
    fn select(&self, ghost: Option<bool>) -> &Handle<StandardMaterial> {
        match ghost {
            None => &self.body,
            Some(true) => &self.allowed,
            Some(false) => &self.denied,
        }
    }
}

fn pose(p: Preview) -> Transform {
    Transform::from_translation(p.base).with_rotation(rotation(p.turns))
}

fn contact(p: Preview) -> Transform {
    let offset = Vec3::new(0.092, 0.021, -0.054);
    pose(p)
        .with_translation(p.base + offset)
        .with_scale(size(p.kind).with_y(1.))
}

impl Placed {
    fn new(
        p: Preview,
        state: Activity,
        ghost: bool,
        lib: &mut Library,
        brush: &mut Painter,
    ) -> Self {
        let palette = lib.palette.as_ref().unwrap();
        let slots = lib
            .meshes
            .entry((p.kind, p.turns % 4, ghost))
            .or_insert_with(|| {
                let sun = rotation(p.turns).inverse() * crate::yard::SUN.normalize();
                models::build(p.kind)
                    .into_iter()
                    .map(|(motion, shape)| (motion, brush.upload(shape.mesh(sun, ghost))))
                    .collect()
            });
        let material = palette.select(ghost.then_some(p.valid));
        let parts = slots
            .iter()
            .map(|(motion, mesh)| {
                let world = pose(p).mul_transform(motion.offset(state));
                let entity = brush
                    .spawn(mesh, material, world)
                    .insert_if(NotShadowCaster, || ghost)
                    .id();
                (*motion, entity)
            })
            .collect();
        let shadow = (!ghost).then(|| {
            brush
                .spawn(&palette.contact, &palette.shadow, contact(p))
                .insert(NotShadowCaster)
                .id()
        });
        Self {
            pose: p,
            supply: false,
            activity: state,
            parts,
            shadow,
        }
    }

    fn update(&mut self, p: Preview, state: Activity, brush: &mut Painter) {
        if self.pose == p && self.activity == state {
            return;
        }
        for &(motion, e) in &self.parts {
            if self.pose != p || !matches!(motion, Motion::Fixed) {
                brush.update(e, pose(p).mul_transform(motion.offset(state)));
            }
        }
        if self.pose != p
            && let Some(e) = self.shadow
        {
            brush.update(e, contact(p));
        }
        self.pose = p;
        self.activity = state;
    }

    fn remove(&self, brush: &mut Painter) {
        for &(_, e) in &self.parts {
            brush.remove(e);
        }
        if let Some(e) = self.shadow {
            brush.remove(e);
        }
    }
}

impl Connected {
    fn new(
        kind: LinkKind,
        path: &[Vec3],
        ghost: Option<bool>,
        palette: &Palette,
        brush: &mut Painter,
    ) -> Self {
        let line = links::build(kind, path);
        let material = palette.select(ghost);
        let mut add = |shape: geometry::Shape| {
            let mesh = brush.upload(shape.mesh(crate::yard::SUN.normalize(), ghost.is_some()));
            brush
                .spawn(&mesh, material, Transform::IDENTITY)
                .insert_if(NotShadowCaster, || ghost.is_some())
                .id()
        };
        let frame = add(line.frame);
        let treads = line
            .treads
            .into_iter()
            .map(|(delta, shape)| (delta, add(shape)))
            .collect();
        Self {
            path: path.to_owned(),
            frame,
            active: false,
            supply: false,
            treads,
            cargo: Vec::new(),
        }
    }

    fn update(&mut self, key: Key, plant: &Plant, lib: &mut Library, brush: &mut Painter) {
        let run = &plant.runs[&key];
        if key.2 != LinkKind::Belt {
            let active = run
                .last_flow
                .is_some_and(|t| plant.ticks.saturating_sub(t) < 3);
            let supply = plant.inspected.is_some()
                && (plant.inspected == Some(key.1) || plant.suppliers.contains(&key.1));
            if self.active != active || self.supply != supply {
                let palette = lib.palette.as_ref().unwrap();
                let material = if supply {
                    &palette.supply
                } else if active {
                    &palette.active
                } else {
                    &palette.body
                };
                brush
                    .commands
                    .entity(self.frame)
                    .insert(MeshMaterial3d(material.clone()));
                self.active = active;
                self.supply = supply;
            }
            return;
        }
        if let Some(last) = run.cargo.last() {
            // Keep traction marks within their segment. Stop at the end
            // of the last delivery if the output buffer is obstructed.
            let phase = (last.arrival.min(plant.ticks) % 5) as f32 * 0.20;
            for &(pitch, e) in &self.treads {
                brush.update(e, Transform::from_translation(pitch * phase));
            }
        }
        let mut drawn = 0;
        if !plant.external_cargo {
            let path = links::Path::Via(&self.path);
            for (item, t) in path.cargo(run, plant.ticks) {
                let slot = self.cargo.get(drawn).copied();
                if let Some((old, e)) = slot
                    && old == item
                {
                    brush.update(e, t);
                } else {
                    let mesh = lib.parcels.entry(item).or_insert_with(|| {
                        brush.upload(links::parcel(item).mesh(crate::yard::SUN.normalize(), false))
                    });
                    let e = brush
                        .spawn(mesh, &lib.palette.as_ref().unwrap().body, t)
                        .id();
                    if let Some((_, prev)) = slot {
                        brush.remove(prev);
                        self.cargo[drawn] = (item, e);
                    } else {
                        self.cargo.push((item, e));
                    }
                }
                drawn += 1;
            }
        }
        for (_, e) in self.cargo.drain(drawn..) {
            brush.remove(e);
        }
    }

    fn remove(&self, brush: &mut Painter) {
        brush.remove(self.frame);
        for &(_, e) in &self.treads {
            brush.remove(e);
        }
        for &(_, e) in &self.cargo {
            brush.remove(e);
        }
    }
}

pub(super) fn draw(plant: Res<Plant>, mut state: Local<Scene>, mut brush: Painter) {
    if !plant.is_changed() {
        return;
    }
    let scene = &mut *state;
    let lib = &mut scene.library;
    let palette = lib.palette.get_or_insert_with(|| brush.palette());
    let preview = plant.preview_path();
    if scene.preview.as_ref().map(|x| x.0) != plant.proposed
        || scene
            .preview
            .as_ref()
            .is_some_and(|(_, old)| preview.is_some_and(|path| path.points() != old.path))
    {
        if let Some((_, old)) = scene.preview.take() {
            old.remove(&mut brush);
        }
        if let Some(spec @ (kind, _, _, valid)) = plant.proposed
            && let Some(path) = preview
        {
            scene.preview = Some((
                spec,
                Connected::new(kind, path.points(), Some(valid), palette, &mut brush),
            ));
        }
    }
    // An in-place turn would draw two machines on the exact same surfaces.
    // Show only the ghost for a legal turn. On rejection the real machine
    // stays visible with the red marker, ready to cancel or aim elsewhere.
    let overlaps = |p: Preview| {
        plant
            .candidate
            .filter(|g| g.base == p.base && g.kind == p.kind)
    };
    let visible = |id| {
        plant
            .station(id)
            .filter(|&p| !overlaps(p).is_some_and(|g| g.valid))
    };
    scene.placed.retain(|&id, old| {
        let keep =
            visible(id).is_some_and(|p| p.kind == old.pose.kind && p.turns == old.pose.turns);
        if !keep {
            old.remove(&mut brush);
        }
        keep
    });
    let mut candidate = plant.candidate;
    for (&id, s) in &plant.stations {
        let Some(p) = visible(id) else { continue };
        if overlaps(p).is_some() {
            candidate = None;
        }
        let model = scene
            .placed
            .entry(id)
            .or_insert_with(|| Placed::new(p, s.activity, false, lib, &mut brush));
        let supply = plant.suppliers.contains(&id);
        if model.supply != supply {
            let palette = lib.palette.as_ref().unwrap();
            let material = if supply {
                &palette.supply
            } else {
                &palette.body
            };
            for &(_, entity) in &model.parts {
                brush
                    .commands
                    .entity(entity)
                    .insert(MeshMaterial3d(material.clone()));
            }
            model.supply = supply;
        }
        model.update(p, s.activity, &mut brush);
    }
    if let Some(old) = &scene.ghost
        && candidate.is_none_or(|p| {
            p.kind != old.pose.kind || p.turns != old.pose.turns || p.valid != old.pose.valid
        })
    {
        scene.ghost_warning = false;
        old.remove(&mut brush);
        scene.ghost = None;
    }
    if let Some(p) = candidate {
        let ghost = scene
            .ghost
            .get_or_insert_with(|| Placed::new(p, Activity::default(), true, lib, &mut brush));
        if scene.ghost_warning != plant.preview_warning {
            let palette = lib.palette.as_ref().unwrap();
            let material = if plant.preview_warning {
                &palette.warning
            } else {
                &palette.allowed
            };
            for &(_, entity) in &ghost.parts {
                brush
                    .commands
                    .entity(entity)
                    .insert(MeshMaterial3d(material.clone()));
            }
            scene.ghost_warning = plant.preview_warning;
        }
        ghost.update(p, Activity::default(), &mut brush);
    }
    scene.links.retain(|&key, old| {
        let keep = plant.runs.contains_key(&key)
            && plant.path(key).is_some_and(|p| p.points() == old.path);
        if !keep {
            old.remove(&mut brush);
        }
        keep
    });
    for &key in plant.runs.keys() {
        let Some(path) = plant.path(key) else {
            continue;
        };
        let line = scene.links.entry(key).or_insert_with(|| {
            Connected::new(
                key.2,
                path.points(),
                None,
                lib.palette.as_ref().unwrap(),
                &mut brush,
            )
        });
        line.update(key, &plant, lib, &mut brush);
    }
}
