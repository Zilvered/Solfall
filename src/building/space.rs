//! Contact geometry is generated from the same local axes and dimensions as
//! the meshes. Interactions and collision share the frame of an open door.
use super::*;
use crate::motion::{Block, HEIGHT, RADIUS};

const CONTACT: f32 = 0.0001;
const STEP_UP: f32 = 0.30;
pub(super) const CORNERS: [(f32, f32); 4] =
    [(-0.76, -0.76), (0.76, -0.76), (0.76, 0.76), (-0.76, 0.76)];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub id: Id,
    pub distance: f32,
    pub point: Vec3,
    pub normal: Vec3,
}

pub(crate) fn overlaps(a: Block, b: Block) -> bool {
    (a.max.min(b.max) - a.min.max(b.min)).min_element() > CONTACT
}

fn under_foot(b: Block, feet: Vec3) -> bool {
    let p = feet.xz();
    p.distance_squared(p.clamp(b.min.xz(), b.max.xz())) < (RADIUS - CONTACT).powi(2)
}

pub fn hits_player(b: Block, feet: Vec3) -> bool {
    feet.y < b.max.y - CONTACT && feet.y + HEIGHT > b.min.y + CONTACT && under_foot(b, feet)
}

/// Probe edges, corners and center. The visible planks have a thin wear surface
/// above the logical deck to sit flush with flat (integer-height) mill pads.
pub fn foundation_level(
    x: i32,
    z: i32,
    ground: impl Fn(f32, f32) -> f32,
) -> Result<i32, BuildError> {
    if x.unsigned_abs() > LIMIT as u32 || z.unsigned_abs() > LIMIT as u32 {
        return Err(BuildError::OutOfBounds);
    }
    let mut high = f32::NEG_INFINITY;
    let samples = [-1., 0., 1.]
        .into_iter()
        .flat_map(|dx| [-1., 0., 1.].map(|dz| (dx, dz)));
    for (dx, dz) in samples.chain(CORNERS) {
        let h = ground(x as f32 * BAY + dx, z as f32 * BAY + dz);
        if !(-2.0..=256.0).contains(&h) {
            return Err(BuildError::OutOfBounds);
        }
        high = high.max(h);
    }
    Ok((high - CONTACT).ceil() as i32)
}

impl Plan {
    /// Map a point in the unrotated local bay to world space.
    pub(super) fn point(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.center() + self.right() * x + Vec3::Y * y - self.forward() * z
    }

    fn block(&self, center: Vec3, size: Vec3) -> Block {
        let extents = if self.turn % 2 == 0 { size } else { size.zyx() };
        Block::new(self.point(center.x, center.y, center.z), extents)
    }

    /// Flat surfaces that can receive a machine, wall or another story.
    pub fn deck_level(&self) -> Option<i32> {
        match self.shape {
            Shape::Foundation | Shape::Floor => Some(self.y),
            Shape::FlatRoof => Some(self.y.saturating_add(STORY)),
            _ => None,
        }
    }

    pub(super) fn fit(&self, ground: impl Fn(f32, f32) -> f32) -> Result<[f32; 4], BuildError> {
        self.validate()?;
        if !matches!(self.shape, Shape::Foundation | Shape::Floor | Shape::Stair) {
            return Ok([0.; 4]);
        }
        if self.shape == Shape::Stair {
            // A stair may lie on a bank rising from one deck to the next.
            // Check the actual rise instead of requiring a level excavation.
            for i in 0..=RISERS {
                let rise = i as f32 / RISERS as f32;
                for x in [-1., 0., 1.] {
                    let v = self.point(x, rise, 1. - BAY * rise);
                    let h = ground(v.x, v.z);
                    if !(-2.0..=256.0).contains(&h) {
                        return Err(BuildError::OutOfBounds);
                    }
                    if h > v.y + CONTACT {
                        return Err(BuildError::Buried);
                    }
                }
            }
            return Ok([0.; 4]);
        }
        if self.y < foundation_level(self.x, self.z, &ground)? {
            return Err(BuildError::Buried);
        }
        let mut piers = [0.; 4];
        if self.shape == Shape::Foundation {
            for (depth, (x, z)) in piers.iter_mut().zip(CORNERS) {
                let point = self.point(x, 0., z);
                let d = point.y - ground(point.x, point.z);
                if !d.is_finite() || d > MAX_PIER {
                    return Err(BuildError::TooHigh);
                }
                if d < -CONTACT {
                    return Err(BuildError::Buried);
                }
                *depth = d.max(0.);
            }
        }
        Ok(piers)
    }
}

impl Piece {
    /// Visit the occupied volumes without allocating. Open doorways expose a
    /// 1.52 × 2.44 m portal to both the player and utility routing.
    pub fn blocks(&self, mut emit: impl FnMut(Block)) {
        let p = &self.plan;
        let mut at = |x, y, z, w, h, d| emit(p.block(Vec3::new(x, y, z), Vec3::new(w, h, d)));
        let wall = STORY as f32 - SLAB;
        match p.shape {
            Shape::Foundation | Shape::Floor | Shape::FlatRoof => {
                let top = if p.shape == Shape::FlatRoof {
                    STORY as f32
                } else {
                    0.
                };
                at(0., top - SLAB / 2., 0., BAY, SLAB, BAY);
                if p.shape == Shape::Foundation {
                    for (depth, (x, z)) in self.piers.into_iter().zip(CORNERS) {
                        if depth > SLAB {
                            at(x, -(SLAB + depth) / 2., z, 0.35, depth - SLAB, 0.35);
                        }
                    }
                }
            }
            Shape::Doorway if self.open => {
                let jamb = (BAY - DOOR_WIDTH) / 2.;
                for side in [-1., 1.] {
                    at(
                        side * (1. - jamb / 2.),
                        DOOR_HEIGHT / 2.,
                        -1.,
                        jamb,
                        DOOR_HEIGHT,
                        0.18,
                    );
                }
                at(
                    0.,
                    (DOOR_HEIGHT + wall) / 2.,
                    -1.,
                    BAY,
                    wall - DOOR_HEIGHT,
                    0.18,
                );
            }
            Shape::Wall | Shape::Window | Shape::Doorway => at(0., wall / 2., -1., BAY, wall, 0.18),
            Shape::Railing => at(0., 0.55, -1., BAY, 1.1, 0.12),
            Shape::Column => at(-1., wall / 2., -1., 0.24, wall, 0.24),
            Shape::Sign => at(0., 3.35, -1.135, 1.58, 0.5, 0.09),
            Shape::Lamp => at(-0.60, 2.86, -1.265, 0.28, 0.42, 0.35),
            Shape::Stair => {
                for i in 0..RISERS {
                    let tread = BAY / RISERS as f32;
                    let y = (i + 1) as f32 / RISERS as f32;
                    at(0., y / 2., 1. - (i as f32 + 0.5) * tread, BAY, y, tread);
                }
            }
            Shape::PitchedRoof => {
                // Eight strips preserve clearance under the pitched surface.
                for i in 0..8 {
                    let x = (i as f32 + 0.5) / 4. - 1.;
                    let y = STORY as f32 + (1. - x.abs()) * RIDGE;
                    at(x, y - SLAB / 2., 0., 0.25, SLAB + RIDGE / 4., BAY);
                }
            }
        }
    }

    pub fn footprint(&self) -> Block {
        let mut result = Block {
            min: Vec3::splat(f32::INFINITY),
            max: Vec3::splat(f32::NEG_INFINITY),
        };
        self.blocks(|b| {
            result.min = result.min.min(b.min);
            result.max = result.max.max(b.max);
        });
        result
    }

    pub fn intersects(&self, bounds: Block) -> bool {
        let mut hit = false;
        self.blocks(|b| hit |= overlaps(b, bounds));
        hit
    }
}

impl Buildings {
    /// Keep a cleared doorway free even while its shutter is raised.
    pub(crate) fn covers_growth(&self, p: Vec3) -> bool {
        let volume = Block::new(p + Vec3::Y * 9., Vec3::new(1.5, 19., 1.5));
        self.near(volume.min, volume.max)
            .any(|(_, piece)| overlaps(piece.footprint(), volume))
    }

    /// Use the full body and the same circular footprint as the controller.
    /// Unlike walkable step sampling, this includes every stair riser.
    pub fn occupies_player(&self, feet: Vec3) -> bool {
        self.near(feet, feet).any(|(_, piece)| {
            let mut hit = false;
            piece.blocks(|b| hit |= hits_player(b, feet));
            hit
        })
    }

    // Keep a riser solid if stepping onto it would push the player's head
    // into an overhead slab. Vertical walls remain the slide solver's job.
    fn room_to_step(&self, feet: Vec3, tread: Block, advance: f32) -> bool {
        // Check the player's circle, including the part still on the approach
        // side. The pre-slide query allows one bounded horizontal substep.
        !self.near(feet, feet).any(|(_, piece)| {
            let mut overhead = false;
            piece.blocks(|ceiling| {
                let closest = feet.xz().clamp(ceiling.min.xz(), ceiling.max.xz());
                overhead |= ceiling.min.y >= feet.y + HEIGHT - CONTACT
                    && ceiling.min.y < tread.max.y + HEIGHT - CONTACT
                    && feet.xz().distance_squared(closest) < (RADIUS + advance - CONTACT).powi(2);
            });
            overhead
        })
    }

    /// Append collision boxes within a one-bay halo. Refresh before a movement
    /// step, resolve walk_height after sliding, and leave tall risers solid.
    pub fn nearby_blocks(&self, feet: Vec3, out: &mut Vec<Block>) {
        for (_, piece) in self.near(feet, feet) {
            piece.blocks(|b| {
                if piece.plan.shape == Shape::Stair
                    && b.max.y > feet.y
                    && b.max.y <= feet.y + STEP_UP
                    && self.room_to_step(feet, b, RADIUS * 0.5)
                {
                    return;
                }
                out.push(b);
            });
        }
    }

    /// Station supports are point samples. Only a structural deck directly
    /// beneath the probe carries a load, even beside a walkable stair.
    pub fn support_height(&self, p: Vec3, ground: f32) -> f32 {
        let mut height = ground;
        for (_, piece) in self.near(p, p) {
            let plan = &piece.plan;
            if let Some(level) = plan.deck_level() {
                let y = level as f32;
                if y > height
                    && y <= p.y + CONTACT
                    && (plan.center().xz() - p.xz()).abs().max_element() <= BAY * 0.5 + CONTACT
                {
                    height = y;
                }
            }
        }
        height
    }

    /// Sample the highest floor under this player's footprint without snapping
    /// onto walls, roofs overhead or an entire staircase in one tick.
    pub fn walk_height(&self, feet: Vec3, ground: f32) -> f32 {
        let mut height = ground;
        for (_, piece) in self.near(feet, feet) {
            piece.blocks(|b| {
                let rise = if piece.plan.shape == Shape::Stair {
                    STEP_UP
                } else {
                    CONTACT
                };
                if b.max.y > height
                    && b.max.y <= feet.y + rise
                    && under_foot(b, feet)
                    && (b.max.y <= feet.y + CONTACT || self.room_to_step(feet, b, 0.))
                {
                    height = b.max.y;
                }
            });
        }
        height
    }

    pub fn intersects(&self, bounds: Block) -> bool {
        self.near(bounds.min, bounds.max)
            .any(|(_, piece)| piece.intersects(bounds))
    }

    /// An open door still has a reachable control in its empty opening.
    /// Call only after limiting reach to nearer solid targets.
    pub(crate) fn open_portal(&self, eye: Vec3, direction: Vec3, reach: f32) -> Option<Id> {
        let dir = direction.try_normalize()?;
        let end = eye + dir * reach;
        self.near(eye.min(end), eye.max(end))
            .filter(|(_, piece)| piece.open && piece.plan.shape == Shape::Doorway)
            .filter_map(|(id, piece)| {
                let (distance, _) = ray_box(eye, dir, piece.footprint())?;
                (distance <= reach).then_some((id, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0)
    }

    /// Direction need not be normalized. The distance is always in metres.
    pub fn raycast(&self, origin: Vec3, direction: Vec3, reach: f32) -> Option<Hit> {
        if !origin.is_finite() || !reach.is_finite() || reach <= 0. {
            return None;
        }
        let dir = direction.try_normalize()?;
        let end = origin + dir * reach;
        let mut best: Option<Hit> = None;
        for (id, piece) in self.near(origin.min(end), origin.max(end)) {
            piece.blocks(|b| {
                let Some((distance, normal)) = ray_box(origin, dir, b) else {
                    return;
                };
                if distance <= reach
                    && best.is_none_or(|hit| (distance, id) < (hit.distance, hit.id))
                {
                    best = Some(Hit {
                        id,
                        distance,
                        normal,
                        point: origin + dir * distance,
                    });
                }
            });
        }
        best
    }
}

/// A parallel ray on a face must still select its edge without a 0/0.
fn ray_box(origin: Vec3, dir: Vec3, b: Block) -> Option<(f32, Vec3)> {
    let mut entry = (f32::NEG_INFINITY, Vec3::ZERO);
    let mut exit = (f32::INFINITY, Vec3::ZERO);
    for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        let velocity = dir[i];
        if velocity.abs() < f32::EPSILON {
            if origin[i] < b.min[i] || origin[i] > b.max[i] {
                return None;
            }
            continue;
        }
        let a = (b.min[i] - origin[i]) / velocity;
        let c = (b.max[i] - origin[i]) / velocity;
        if a.min(c) > entry.0 {
            entry = (a.min(c), -axis * velocity.signum());
        }
        if a.max(c) < exit.0 {
            exit = (a.max(c), axis * velocity.signum());
        }
    }
    if exit.0 < entry.0 || exit.0 < 0. {
        None
    } else if entry.0 >= 0. {
        Some(entry)
    } else {
        Some(exit)
    }
}
