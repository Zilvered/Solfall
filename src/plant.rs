//! Presentation of the simulation. The player controller owns snapped poses
//! and optional routed paths. Factory remains the sole owner of every item.
mod geometry;
mod links;
mod marker;
mod models;
mod route_preview;
mod scene;
#[cfg(test)]
mod tests;

use bevy::prelude::*;
use solfall_sim::{Cargo, Factory, Id, Item, LinkKind, StationKind};
use std::collections::BTreeMap;

pub struct PlantPlugin;

impl Plugin for PlantPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Plant>().add_systems(
            PostUpdate,
            (scene::draw, marker::draw, route_preview::draw)
                .before(bevy::transform::TransformSystem::TransformPropagate),
        );
    }
}

/// Base is the bottom center in world metres. Turns advance clockwise on
/// the building grid through -Z, +X, +Z, -X. Models use +Z internally.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub kind: StationKind,
    pub base: Vec3,
    pub turns: u8,
    pub valid: bool,
}

fn rotation(turns: u8) -> Quat {
    Quat::from_rotation_y((2. - f32::from(turns % 4)) * std::f32::consts::FRAC_PI_2)
}

/// Inventory-sized view of the actual model, with the movable parts at rest.
pub(crate) fn icon(kind: StationKind) -> Image {
    solfall::pictograms::model_icon(models::build(kind).into_iter().flat_map(|(_, shape)| {
        shape
            .triangles
            .into_iter()
            .map(|(points, color)| (points.map(|p| p.to_array()), color))
    }))
}

/// Full physical envelope in metres before any rotation.
pub fn size(kind: StationKind) -> Vec3 {
    use StationKind::*;
    match kind {
        Workbench => Vec3::new(1.88, 1.73, 1.30),
        ResearchBench => Vec3::new(1.88, 1.82, 1.40),
        Hearth => Vec3::new(1.72, 1.72, 1.64),
        Boiler => Vec3::new(1.88, 2.94, 1.88),
        Crusher => Vec3::new(1.86, 2.18, 1.84),
        ForgeHammer => Vec3::new(1.76, 2.86, 1.74),
        Wiremill => Vec3::new(1.92, 1.65, 1.66),
        FirebrickFurnace => Vec3::new(1.88, 2.85, 1.84),
        Turbine => Vec3::new(1.86, 2.07, 1.84),
        Bender => Vec3::new(1.84, 2.12, 1.76),
        Drill => Vec3::new(1.88, 2.98, 1.88),
        Assembler => Vec3::new(1.92, 2.09, 1.82),
        Intake => Vec3::new(1.74, 1.46, 1.74),
        Crate => Vec3::new(1.64, 1.31, 1.38),
        Splitter | Merger => Vec3::new(1.62, 1.09, 1.62),
    }
}

pub fn hitbox(kind: StationKind, base: Vec3, turns: u8) -> crate::motion::Block {
    let s = size(kind);
    let extent = if turns % 2 == 1 { s.zyx() } else { s };
    crate::motion::Block::new(base + Vec3::Y * s.y * 0.5, extent)
}

/// The opening workshop has upright flues and one low rear exhaust.
/// Keep these spaces separate from collision so the player can cover
/// a vent, see the problem, and correct it without losing the batch.
pub(crate) fn exhaust(kind: StationKind, base: Vec3, turns: u8) -> Option<crate::motion::Block> {
    use crate::motion::Block;
    use StationKind::*;
    match kind {
        Hearth | Boiler | FirebrickFurnace => Some(Block::new(
            base + Vec3::Y * (size(kind).y + 0.5),
            Vec3::new(0.44, 1., 0.44),
        )),
        Crusher => {
            let back = rotation(turns) * Vec3::NEG_Z;
            let span = Vec3::new(0.56, 0.34, 0.22);
            Some(Block::new(
                base + Vec3::Y * 0.94 + back * 1.03,
                if turns % 2 == 1 { span.zyx() } else { span },
            ))
        }
        _ => None,
    }
}

/// Shared by the renderer and placement clearance checks.
pub fn endpoints(a: Preview, b: Preview, kind: LinkKind) -> (Vec3, Vec3) {
    sockets(a, b, kind, kind == LinkKind::Belt)
}

// Inset sockets also describe the spans recorded before external fittings.
// Restore can check those exact positions when a support has since moved.
pub(crate) fn sockets(a: Preview, b: Preview, kind: LinkKind, inset: bool) -> (Vec3, Vec3) {
    let dir = (b.base - a.base).with_y(0.).normalize_or_zero();
    let socket = |station: Preview, dir: Vec3| {
        let h = links::port_height(kind);
        let d = rotation(station.turns).inverse() * dir;
        let half = size(station.kind).xz() * 0.5;
        let facing = d.xz().abs();
        let radius = if inset {
            if station.kind == StationKind::Boiler {
                0.709
            } else {
                (half / facing).min_element().min(0.93) - 0.08
            }
        } else {
            // A tangent plane beyond the furthest corner keeps the entire
            // fitting clear of the casing, even on diagonal approaches.
            half.dot(facing) + 0.025
        };
        station.base + dir * radius + Vec3::Y * h
    };
    (socket(a, dir), socket(b, -dir))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Activity {
    ticks: u64,
    running: bool,
    fraction: f32,
    samples: [bool; 2],
}

#[derive(Clone, Copy)]
struct StationView {
    kind: StationKind,
    base: Vec3,
    activity: Activity,
}

type Key = (Id, Id, LinkKind);
type LinkPreview = (LinkKind, Vec3, Vec3, bool);

#[derive(Default)]
struct Run {
    cargo: Vec<Cargo>,
    last_flow: Option<u64>,
}

/// Render snapshot. Clear between saves before applying new overrides,
/// then sync on every simulation step and after placement or dismantling.
#[derive(Resource, Default)]
pub struct Plant {
    stations: BTreeMap<Id, StationView>,
    poses: BTreeMap<Id, (Vec3, u8)>,
    runs: BTreeMap<Key, Run>,
    routes: BTreeMap<Key, Vec<Vec3>>,
    candidate: Option<Preview>,
    preview_warning: bool,
    proposed: Option<LinkPreview>,
    ticks: u64,
    external_cargo: bool,
}

impl Plant {
    pub fn clear(&mut self) {
        *self = Self {
            external_cargo: self.external_cargo,
            ..default()
        };
    }

    pub fn sync(&mut self, f: &Factory) {
        self.ticks = f.ticks;
        self.stations.retain(|id, _| f.stations.contains_key(id));
        self.poses.retain(|id, _| f.stations.contains_key(id));
        for (&id, s) in &f.stations {
            self.stations.insert(
                id,
                StationView {
                    kind: s.kind,
                    base: Vec3::new(2. * s.tile.x as f32, s.tile.y as f32, 2. * s.tile.z as f32),
                    activity: Activity {
                        ticks: s.steps_running,
                        running: s.running && !s.paused,
                        fraction: match s.kind {
                            // Neither station has a recipe progress clock. The needle
                            // indicates through-flow while its mechanism is turning.
                            StationKind::Turbine | StationKind::Intake
                                if s.running && !s.paused =>
                            {
                                0.77
                            }
                            _ => s.fraction(),
                        },
                        samples: [Item::RedSample, Item::GreenSample].map(|i| s.input.get(i) > 0),
                    },
                },
            );
        }
        // Keep route and cargo allocations while a link exists, regardless
        // of its index in the simulation's mutable list.
        if f.links.len() != self.runs.len()
            || f.links
                .iter()
                .any(|l| !self.runs.contains_key(&(l.from, l.to, l.kind)))
        {
            let keys: std::collections::BTreeSet<_> =
                f.links.iter().map(|l| (l.from, l.to, l.kind)).collect();
            self.runs.retain(|k, _| keys.contains(k));
            self.routes.retain(|k, _| keys.contains(k));
        }
        for l in &f.links {
            let run = self.runs.entry((l.from, l.to, l.kind)).or_default();
            run.cargo.clear();
            run.cargo.extend(l.cargo.iter().copied());
            run.last_flow = (l.transfers > 0).then_some(l.last_tick);
        }
    }

    /// Override the tile-derived base, for example on elevated foundations.
    pub fn pose(&mut self, id: Id, base: Vec3, turns: u8) {
        if base.is_finite() {
            self.poses.insert(id, (base, turns % 4));
        }
    }

    fn station(&self, id: Id) -> Option<Preview> {
        let station = self.stations.get(&id)?;
        let (base, turns) = self.poses.get(&id).copied().unwrap_or((station.base, 0));
        Some(Preview {
            kind: station.kind,
            base,
            turns,
            valid: true,
        })
    }

    /// Position for a floating readout, safely above moving parts.
    pub fn marker(&self, id: Id) -> Option<Vec3> {
        let station = self.station(id)?;
        Some(station.base + Vec3::Y * (size(station.kind).y + 0.17))
    }

    pub fn preview(&mut self, candidate: Option<Preview>) {
        self.candidate = candidate.filter(|p| p.base.is_finite());
        self.preview_warning = false;
    }

    /// Warn about a legal but obstructed position without marking it invalid.
    pub(crate) fn warn_preview(&mut self) {
        self.preview_warning = self.candidate.is_some_and(|p| p.valid);
    }

    pub(crate) fn candidate(&self) -> Option<Preview> {
        self.candidate
    }

    /// World-space connection points. For belts the point lies on the deck.
    pub fn endpoints(&self, from: Id, to: Id, kind: LinkKind) -> Option<(Vec3, Vec3)> {
        let a = self.station(from)?;
        let b = self.station(to)?;
        Some(endpoints(a, b, kind))
    }

    /// Override a direct connection with a polyline including both ports.
    /// Passing an empty vector returns to automatic sockets.
    pub fn route(&mut self, from: Id, to: Id, kind: LinkKind, mut points: Vec<Vec3>) {
        let key = (from, to, kind);
        points.dedup_by(|a, b| a.distance_squared(*b) < 1e-6);
        if points.len() >= 2 && points.iter().all(|p| p.is_finite()) {
            self.routes.insert(key, points);
        } else {
            self.routes.remove(&key);
        }
    }

    pub fn preview_link(&mut self, link: Option<LinkPreview>) {
        self.proposed = link
            .filter(|(_, a, b, _)| a.is_finite() && b.is_finite() && a.distance_squared(*b) > 1e-6);
    }

    fn path(&self, key: Key) -> Option<links::Path<'_>> {
        if let Some(route) = self.routes.get(&key) {
            return Some(links::Path::Via(route));
        }
        let (a, b) = self.endpoints(key.0, key.1, key.2)?;
        Some(links::Path::Direct([a, b]))
    }

    /// Disable when an external cargo renderer consumes cargo_poses().
    pub fn placeholders(&mut self, enabled: bool) {
        self.external_cargo = !enabled;
    }

    /// Origin is on the belt surface. +Z follows travel, +Y is the surface
    /// normal, +X spans the belt. Scale is 31 cm for a unit-width item.
    pub fn cargo_poses(&self) -> impl Iterator<Item = (Item, Transform)> + '_ {
        self.runs
            .iter()
            .filter_map(|(&key, run)| Some((self.path(key)?, run)))
            .flat_map(move |(path, run)| path.cargo(run, self.ticks))
    }
}
