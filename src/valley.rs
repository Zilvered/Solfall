//! One terrain, three resource layouts. Simulation state is independent of
//! render entities. Save only the layout and sparse changes in HarvestState.
mod geography;
mod layout;
mod render;
#[cfg(test)]
mod tests;
pub(crate) mod tour;

use crate::motion::Block;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(feature = "benchmark")]
pub(crate) use geography::GRID;
pub use geography::{LIMIT, SPAWN, WATER_Y, height, in_bounds, water};
#[cfg(feature = "dev-mcp")]
pub(crate) use render::VegetationStats;
pub use render::{ValleyPlugin, fog};

const ACROSS: usize = 10;
const CHUNK: f32 = LIMIT * 2. / ACROSS as f32;
const COUNT: usize = ACROSS * ACROSS;
// The exposed spire blocks movement. The surrounding ore bed is walkable.
const SPIRE_RADIUS: f32 = 0.46;
const DEEP_DRILL_RADIUS: f32 = 3.0;
// Bump for incompatible changes to live node IDs, positions or yields.
const LEGACY_GENERATOR: u32 = 1;
const GENERATOR: u32 = 2;

impl crate::Player {
    /// Simulation uses the same fixed steps as the yard, including queued jump edges.
    fn walk_ground(
        &mut self,
        dir: Vec3,
        sprint: bool,
        jump: bool,
        blocks: &[Block],
        buildings: Option<&crate::building::Buildings>,
    ) {
        let edge = LIMIT - crate::motion::RADIUS;
        self.prior = self.motion.feet;
        self.motion
            .step_on(crate::STEP, dir, sprint, jump, blocks, |p| {
                let ground = height(p.x.clamp(-edge, edge), p.z.clamp(-edge, edge));
                buildings.map_or(ground, |b| b.walk_height(p, ground))
            });
        let feet = &mut self.motion.feet;
        for (axis, speed) in [
            (&mut feet.x, &mut self.motion.velocity.x),
            (&mut feet.z, &mut self.motion.velocity.z),
        ] {
            if axis.abs() > edge {
                *axis = axis.clamp(-edge, edge);
                *speed = 0.;
            }
        }
    }

    pub(crate) fn walk_valley(
        &mut self,
        dt: f32,
        dir: Vec3,
        sprint: bool,
        jump: bool,
        blocks: &mut Vec<Block>,
        buildings: Option<&crate::building::Buildings>,
    ) {
        self.accumulator += dt.min(0.1);
        self.jump |= jump;
        while self.accumulator >= crate::STEP {
            let jump = std::mem::take(&mut self.jump);
            let fixed = blocks.len();
            if let Some(b) = buildings {
                b.nearby_blocks(self.motion.feet, blocks);
            }
            self.walk_ground(dir, sprint, jump, blocks, buildings);
            blocks.truncate(fixed);
            self.accumulator -= crate::STEP;
            if !self.motion.feet.is_finite() {
                *self = Self::in_valley();
                break;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ResourceKind {
    Wood,
    Fiber,
    Resin,
    Stone,
    Clay,
    Sand,
    Coal,
    Copper,
    Tin,
    Iron,
    Water,
}

impl ResourceKind {
    /// An exposed seam yields raw ore. Both the pick and the LV drill use this mapping.
    pub const fn item(self) -> solfall_sim::Item {
        use solfall_sim::Item;
        match self {
            Self::Wood => Item::Wood,
            Self::Fiber => Item::Fiber,
            Self::Resin => Item::Resin,
            Self::Stone => Item::Stone,
            Self::Clay => Item::Clay,
            Self::Sand => Item::Sand,
            Self::Coal => Item::Coal,
            Self::Copper => Item::RawCopper,
            Self::Tin => Item::RawTin,
            Self::Iron => Item::RawIron,
            Self::Water => Item::Water,
        }
    }

    pub fn drillable(self) -> bool {
        matches!(self, Self::Copper | Self::Iron | Self::Tin | Self::Coal)
    }

    fn renewal(self) -> Option<u64> {
        match self {
            Self::Fiber => Some(120),
            Self::Resin => Some(300),
            Self::Wood => Some(600),
            _ => None,
        }
    }
}

/// An ore deposit, loose rock, plant or tree. Radius is the trunk radius for a tree.
#[derive(Debug, Clone, Copy)]
pub struct Node {
    pub id: u32,
    pub position: Vec3,
    pub kind: ResourceKind,
    pub capacity: u32,
    pub radius: f32,
    pub height: f32,
    deep: bool,
}

impl Node {
    pub fn requires_drill(&self) -> bool {
        self.deep
    }

    /// Both new placements and restored claims use the snapped drill center.
    pub(crate) fn supports_drill_at(&self, center: Vec2) -> bool {
        let radius = if self.deep { DEEP_DRILL_RADIUS } else { 1.5 };
        self.kind.drillable() && self.position.xz().distance_squared(center) <= radius * radius
    }

    fn solid(&self) -> bool {
        (self.height > 1. && matches!(self.kind, ResourceKind::Wood | ResourceKind::Resin))
            || self.kind.drillable()
            || (self.kind == ResourceKind::Stone && self.height > 0.5)
    }

    pub(crate) fn block(&self) -> Block {
        let r = self.radius * 0.82;
        Block {
            min: self.position - Vec3::new(r, 0.4, r),
            max: self.position + Vec3::new(r, self.height, r),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Change {
    remaining: u32,
    returns_at: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestState {
    generator: u32,
    layout: u8,
    changes: BTreeMap<u32, Change>,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: u32,
    pub distance: f32,
}

#[derive(Default)]
struct Chunk {
    ids: Vec<u32>,
    revision: u64,
}

/// Default is inactive. Replace this resource to start, load or close a game.
#[derive(Resource, Default)]
pub struct Valley {
    resources: layout::Layout,
    chunks: Vec<Chunk>,
    drilled: Vec<bool>,
    selected: Option<u32>,
    state: HarvestState,
    generation: u64,
}

fn cell(x: f32) -> usize {
    (((x + LIMIT) / CHUNK) as usize).min(ACROSS - 1)
}

fn index(p: Vec3) -> usize {
    cell(p.x) + ACROSS * cell(p.z)
}

impl Valley {
    /// Deterministic layouts 0, 1 and 2. An invalid new-game choice starts layout 0.
    pub fn new(layout: u8) -> Self {
        Self::generate(if layout < 3 { layout } else { 0 }, GENERATOR)
    }

    fn generate(layout: u8, generator: u32) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        // Render cache key only. Saves never depend on the creation order.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mut resources = layout::generate(layout);
        if generator == GENERATOR {
            resources.split_deposits();
        }
        let mut chunks: Vec<_> = (0..COUNT).map(|_| Chunk::default()).collect();
        for n in &resources.nodes {
            chunks[index(n.position)].ids.push(n.id);
        }
        Self {
            drilled: vec![false; resources.slots()],
            resources,
            chunks,
            state: HarvestState {
                generator,
                layout,
                ..default()
            },
            generation: NEXT.fetch_add(1, Ordering::Relaxed),
            selected: None,
        }
    }

    /// Validate all persisted deltas before replacing the live world.
    /// Reapply drill claims from saved machine associations after restore.
    pub fn restore(layout: u8, mut state: HarvestState) -> Result<Self, &'static str> {
        if layout > 2
            || state.layout != layout
            || !matches!(state.generator, LEGACY_GENERATOR | GENERATOR)
        {
            return Err("Incompatible valley layout or generator");
        }
        // Preserve the old terrain state, including cleared spires under
        // existing buildings or the player's feet.
        let mut v = Self::generate(layout, state.generator);
        // Remove only known retired IDs. Out-of-range IDs still fail validation.
        state.changes.retain(|&id, _| !v.resources.retired(id));
        for (&id, change) in &state.changes {
            let n = v.node(id).ok_or("Unknown resource id")?;
            let renewable = change.remaining == 0 && n.kind.renewal().is_some();
            if change.remaining >= n.capacity || renewable != change.returns_at.is_some() {
                return Err("Invalid resource reserve or regrowth time");
            }
        }
        v.state = state;
        Ok(v)
    }

    pub fn state(&self) -> &HarvestState {
        &self.state
    }

    /// Includes spent and drilled locations. Use node(id) for persistent IDs,
    /// which can differ from the offsets in this slice.
    pub fn nodes(&self) -> &[Node] {
        &self.resources.nodes
    }

    pub fn node(&self, id: u32) -> Option<&Node> {
        self.resources.get(id)
    }

    fn stock(&self, node: &Node) -> u32 {
        self.state
            .changes
            .get(&node.id)
            .map_or(node.capacity, |c| c.remaining)
    }

    /// Physical surface stock. Older saves may have already cleared a spire.
    pub fn remaining(&self, id: u32) -> u32 {
        self.node(id).map_or(0, |n| self.stock(n))
    }

    /// A deep bed keeps supplying its drill even under a previously cleared spire.
    pub(crate) fn drill_reserve(&self, id: u32) -> u32 {
        match self.node(id) {
            Some(n) if n.requires_drill() => solfall_sim::INFINITE_RESERVE,
            Some(n) => self.stock(n),
            None => 0,
        }
    }

    fn exposed(&self, id: u32) -> Option<&Node> {
        let n = self.node(id)?;
        (!self.drilled[id as usize] && self.stock(n) > 0).then_some(n)
    }

    fn changed(&mut self, n: Node) {
        self.chunks[index(n.position)].revision += 1;
        if self.selected == Some(n.id) {
            self.selected = None;
        }
    }

    /// A stale target must not let a tool withdraw from a claimed or deep seam.
    pub fn harvest_by_hand(&mut self, id: u32, quantity: u32, now: u64) -> u32 {
        if self.exposed(id).is_none_or(Node::requires_drill) {
            return 0;
        }
        self.harvest(id, quantity, now)
    }

    /// Surface withdrawal. Limit the request to inventory or output space
    /// before calling. Charge only the returned amount. Time is elapsed
    /// unpaused whole seconds, preserved across save and load.
    pub fn harvest(&mut self, id: u32, quantity: u32, now: u64) -> u32 {
        let Some(&n) = self.node(id) else { return 0 };
        if n.requires_drill() {
            return 0;
        }
        self.withdraw(n, quantity, now)
    }

    // The offline stress fixture needs a bare deck, including the spires.
    #[cfg(feature = "benchmark")]
    pub(crate) fn clear_for_benchmark(&mut self, id: u32) {
        if let Some(&n) = self.node(id) {
            self.withdraw(n, u32::MAX, 0);
        }
    }

    fn withdraw(&mut self, n: Node, quantity: u32, now: u64) -> u32 {
        let available = self.stock(&n);
        let take = quantity.min(available);
        if take == 0 {
            return 0;
        }
        let remaining = available - take;
        let mut returns_at = None;
        if remaining == 0 {
            self.changed(n);
            returns_at = n.kind.renewal().map(|delay| now.saturating_add(delay));
        }
        self.state.changes.insert(
            n.id,
            Change {
                remaining,
                returns_at,
            },
        );
        take
    }

    /// Call once per game second. Defer covered plants until the footprint
    /// is clear of buildings and the player. Minerals never regrow.
    pub fn regrow(&mut self, now: u64, mut blocked: impl FnMut(Vec3) -> bool) {
        self.state.changes.retain(|&id, change| {
            if change.returns_at.is_none_or(|at| now < at) {
                return true;
            }
            let Some(node) = self.resources.get(id) else {
                return false;
            };
            let pos = node.position;
            if blocked(pos) {
                return true;
            }
            self.chunks[index(pos)].revision += 1;
            false
        });
    }

    /// Find the closest free bed or unspent surface seam from a snapped drill center.
    pub fn drill_site(&self, x: f32, z: f32) -> Option<&Node> {
        let p = Vec2::new(x, z);
        self.unclaimed_nearby(p, DEEP_DRILL_RADIUS)
            .filter(|n| n.supports_drill_at(p) && (n.requires_drill() || self.stock(n) > 0))
            .min_by(|a, b| {
                a.position
                    .xz()
                    .distance_squared(p)
                    .total_cmp(&b.position.xz().distance_squared(p))
            })
    }

    /// Claim exactly once, removing hand interaction, collision and rock
    /// geometry. Also accepts exhausted seams to restore existing drills.
    /// For *new* placements, obtain the id from drill_site first.
    pub fn set_drilled(&mut self, id: u32, active: bool) -> bool {
        let Some(&n) = self.node(id) else {
            return false;
        };
        if !n.kind.drillable() || self.drilled[id as usize] == active {
            return false;
        }
        self.drilled[id as usize] = active;
        self.changed(n);
        true
    }

    /// Nearest available point by horizontal distance. Water uses water(x,z).
    pub fn nearest(&self, kind: ResourceKind, origin: Vec3) -> Option<&Node> {
        self.nearest_matching(kind, origin, |_| true)
    }

    pub fn nearest_matching(
        &self,
        kind: ResourceKind,
        origin: Vec3,
        accept: impl Fn(&Node) -> bool,
    ) -> Option<&Node> {
        self.nodes()
            .iter()
            .filter(|n| n.kind == kind && accept(n) && self.exposed(n.id).is_some())
            .min_by(|a, b| {
                a.position
                    .xz()
                    .distance_squared(origin.xz())
                    .total_cmp(&b.position.xz().distance_squared(origin.xz()))
            })
    }

    fn unclaimed_nearby(&self, p: Vec2, radius: f32) -> impl Iterator<Item = &Node> {
        (cell(p.y - radius)..=cell(p.y + radius))
            .flat_map(move |z| {
                (cell(p.x - radius)..=cell(p.x + radius)).map(move |x| z * ACROSS + x)
            })
            .filter_map(|i| self.chunks.get(i))
            .flat_map(|c| c.ids.iter().copied())
            .filter(|&id| !self.drilled[id as usize])
            .filter_map(|id| self.node(id))
    }

    fn nearby(&self, p: Vec2, radius: f32) -> impl Iterator<Item = &Node> {
        self.unclaimed_nearby(p, radius)
            .filter(|n| self.stock(n) > 0)
    }

    /// Append local trunk and rock obstacles. The caller owns boundary
    /// clamping and ground collision via height(x,z).
    pub fn blocks(&self, position: Vec3, radius: f32, out: &mut Vec<Block>) {
        for n in self.nearby(position.xz(), radius + 2.) {
            let r = radius + n.radius * 1.5;
            if n.solid() && position.xz().distance_squared(n.position.xz()) <= r * r {
                out.push(n.block());
            }
        }
    }

    /// Ray cast against visible nodes, checking occlusion by terrain.
    /// Limit reach to the nearest building or prop hit before calling.
    pub fn pick(&self, origin: Vec3, dir: Vec3, reach: f32) -> Option<Hit> {
        if reach <= 0. || !reach.is_finite() || !origin.is_finite() {
            return None;
        }
        let dir = dir.try_normalize()?;
        let hit = self
            .nearby(origin.xz(), reach + 2.)
            .filter_map(|n| {
                let distance = ray_distance(origin, dir, n)?;
                (distance <= reach).then_some(Hit { id: n.id, distance })
            })
            .min_by(|a, b| a.distance.total_cmp(&b.distance))?;
        let mut t = 0.;
        while t < hit.distance {
            let v = origin + dir * t;
            if v.y + 0.025 < height(v.x, v.z) {
                return None;
            }
            t += 0.16;
        }
        Some(hit)
    }

    /// Select one exposed target. Passing None clears the marker.
    pub fn highlight(&mut self, id: Option<u32>) {
        self.selected = id.filter(|&i| self.exposed(i).is_some());
    }
}

// Intersect a vertical cylinder. Its radius includes a small interaction margin
// so slender trunks and stems are forgiving from standing height.
fn ray_distance(origin: Vec3, dir: Vec3, n: &Node) -> Option<f32> {
    let o = origin - n.position;
    let r = n.radius + 0.075;
    let d = dir.xz();
    let a = d.length_squared();
    let b = o.xz().dot(d);
    let c = o.xz().length_squared() - r * r;
    let mut low = 0_f32;
    let mut high = f32::INFINITY;
    if a < 1e-8 {
        if c > 0. {
            return None;
        }
    } else {
        let root = (b * b - a * c).sqrt();
        if !root.is_finite() {
            return None;
        }
        low = low.max((-b - root) / a);
        high = high.min((-b + root) / a);
    }
    let top = n.height.max(0.24);
    if dir.y.abs() > 1e-6 {
        let y0 = (-0.035 - o.y) / dir.y;
        let y1 = (top - o.y) / dir.y;
        low = low.max(y0.min(y1));
        high = high.min(y0.max(y1));
    } else if !(0.0..=top).contains(&o.y) {
        return None;
    }
    (low <= high).then_some(low)
}
