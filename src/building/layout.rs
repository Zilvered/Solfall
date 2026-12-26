//! The spatial index is transient. Stable IDs survive regrouping for drawing,
//! save/load and dismantling, and support is checked against the live neighbors.
use super::space::hits_player;
use super::*;
use crate::motion::Block;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub piece: Piece,
    pub result: Result<(), BuildError>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Saved")]
pub struct Buildings {
    next_id: Id,
    pieces: BTreeMap<Id, Piece>,
    #[serde(skip)]
    cells: HashMap<(i32, i32), Vec<Id>>,
}

#[derive(Deserialize)]
struct Saved {
    next_id: Id,
    pieces: BTreeMap<Id, Piece>,
}

impl Default for Buildings {
    fn default() -> Self {
        Self {
            next_id: 1,
            pieces: BTreeMap::new(),
            cells: HashMap::new(),
        }
    }
}

impl TryFrom<Saved> for Buildings {
    type Error = BuildError;
    fn try_from(saved: Saved) -> Result<Self, Self::Error> {
        let mut world = Buildings {
            next_id: saved.next_id,
            ..Default::default()
        };
        if world.next_id == 0 {
            return Err(BuildError::InvalidSave);
        }
        for (id, piece) in saved.pieces {
            piece.plan.validate()?;
            let pier_limit = if piece.plan.shape == Shape::Foundation {
                MAX_PIER
            } else {
                0.
            };
            if id == 0
                || id >= world.next_id
                || (piece.open && piece.plan.shape != Shape::Doorway)
                || piece
                    .piers
                    .iter()
                    .any(|depth| !(0.0..=pier_limit).contains(depth))
            {
                return Err(BuildError::InvalidSave);
            }
            world.check_space(&piece)?;
            world.insert(id, piece);
        }
        // A floor may now rest on a column built after the original pier was removed.
        // Test the complete graph, not the order of IDs in the save file.
        if world.disconnected(None).is_some() {
            return Err(BuildError::InvalidSave);
        }
        Ok(world)
    }
}

impl Buildings {
    pub fn get(&self, id: Id) -> Option<&Piece> {
        self.pieces.get(&id)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (Id, &Piece)> {
        self.pieces.iter().map(|(&id, piece)| (id, piece))
    }

    pub fn at(&self, x: i32, z: i32) -> impl Iterator<Item = (Id, &Piece)> {
        self.cells
            .get(&(x, z))
            .into_iter()
            .flatten()
            .map(|&id| (id, &self.pieces[&id]))
    }

    /// Center buckets plus one bay account for shared edges and wall fixtures.
    pub(super) fn near(&self, lo: Vec3, hi: Vec3) -> impl Iterator<Item = (Id, &Piece)> {
        let cell = |v: f32| ((v / BAY).round() as i32).clamp(-LIMIT, LIMIT);
        let x = (cell(lo.x) - 1)..=(cell(hi.x) + 1);
        let z = (cell(lo.z) - 1)..=(cell(hi.z) + 1);
        x.flat_map(move |x| z.clone().flat_map(move |z| self.at(x, z)))
    }

    fn neighbors(&self, p: &Plan) -> impl Iterator<Item = (Id, &Piece)> {
        self.near(p.center(), p.center())
    }

    /// Position a template from a ray hit or terrain sample. Quarter turns
    /// select the edge on a bare deck, and fixtures follow the wall face hit.
    pub fn snap(
        &self,
        template: &Plan,
        point: Vec3,
        hit: Option<Hit>,
        ground: impl Fn(f32, f32) -> f32,
    ) -> Plan {
        let mut p = template.clone();
        p.x = (point.x / BAY).round() as i32;
        p.z = (point.z / BAY).round() as i32;
        p.y = point.y.round() as i32;
        if p.shape == Shape::Foundation
            && let Ok(level) = foundation_level(p.x, p.z, ground)
        {
            p.y = level;
        }
        let Some((hit, base)) = hit.and_then(|h| self.get(h.id).map(|piece| (h, &piece.plan)))
        else {
            return p;
        };
        if p.shape.mount() == Mount::WallFace
            && (base.shape.wall() || base.shape.mount() == Mount::WallFace)
        {
            p.x = base.x;
            p.y = base.y;
            p.z = base.z;
            p.turn = base.turn;
            if hit.normal.dot(base.forward()) < 0. {
                p.x += base.forward().x as i32;
                p.z += base.forward().z as i32;
                p.turn = (p.turn + 2) % 4;
            }
        } else if p.shape.roof() && base.shape.roof() {
            // A flat roof is also a deck. Extending either roof keeps the
            // original story, whereas building a wall on top uses its deck.
            p.y = base.y;
            p.x = base.x;
            p.z = base.z;
            let across = (hit.point - base.center()).xz();
            if hit.normal.y == 0. {
                p.x += hit.normal.x as i32;
                p.z += hit.normal.z as i32;
            } else if across.abs().max_element() >= 0.66 {
                if across.x.abs() > across.y.abs() {
                    p.x += across.x.signum() as i32;
                } else {
                    p.z += across.y.signum() as i32;
                }
            }
        } else if p.shape.roof() && (base.shape.wall() || base.shape == Shape::Column) {
            p.x = base.x;
            p.y = base.y;
            p.z = base.z;
        } else if matches!(p.shape, Shape::Stair | Shape::Floor | Shape::Foundation)
            && base.shape == Shape::Stair
        {
            // Repeated clicks grow a flight. Switching to a deck caps it.
            (p.x, p.y, p.z) = (
                base.x + base.forward().x as i32,
                base.y + 1,
                base.z + base.forward().z as i32,
            );
            if p.shape == Shape::Stair {
                p.turn = base.turn;
            }
        } else if let Some(level) = base.deck_level() {
            p.x = base.x;
            p.z = base.z;
            p.y = level;
            if matches!(p.shape, Shape::Foundation | Shape::Floor | Shape::Stair)
                && hit.normal.y == 0.
            {
                p.x += hit.normal.x as i32;
                p.z += hit.normal.z as i32;
                // Face a raised landing to attach a stair up from the ground.
                if p.shape == Shape::Stair && p.forward().dot(hit.normal) < 0. {
                    p.y -= 1;
                }
            }
        }
        p
    }

    pub fn preview(
        &self,
        plan: Plan,
        ground: impl Fn(f32, f32) -> f32,
        feet: Vec3,
        mut blocked: impl FnMut(Block) -> bool,
    ) -> Preview {
        let fit = plan.fit(ground);
        let piece = Piece {
            plan,
            piers: fit.unwrap_or_default(),
            open: false,
        };
        let result = fit.and_then(|_| {
            self.next_id.checked_add(1).ok_or(BuildError::IdExhausted)?;
            self.check_space(&piece)?;
            let p = &piece.plan;
            if p.shape != Shape::Foundation
                && !self.neighbors(p).any(|(_, b)| supported_by(p, &b.plan))
            {
                return Err(BuildError::Unsupported);
            }
            check_clear(&piece, feet, &mut blocked)
        });
        Preview { piece, result }
    }

    pub fn place(
        &mut self,
        plan: Plan,
        ground: impl Fn(f32, f32) -> f32,
        feet: Vec3,
        blocked: impl FnMut(Block) -> bool,
    ) -> Result<Id, BuildError> {
        let preview = self.preview(plan, ground, feet, blocked);
        preview.result?;
        let id = self.next_id;
        self.next_id += 1;
        self.insert(id, preview.piece);
        Ok(id)
    }

    fn insert(&mut self, id: Id, piece: Piece) {
        self.cells
            .entry((piece.plan.x, piece.plan.z))
            .or_default()
            .push(id);
        self.pieces.insert(id, piece);
    }

    fn check_space(&self, piece: &Piece) -> Result<(), BuildError> {
        let p = &piece.plan;
        if matches!(p.sign, Some(Sign::FirstPlate(_)))
            && self
                .pieces
                .values()
                .any(|b| matches!(b.plan.sign, Some(Sign::FirstPlate(_))))
        {
            return Err(BuildError::FirstPlatePlaced);
        }
        for (id, other) in self.neighbors(p) {
            if conflict(piece, other) {
                return Err(BuildError::Occupied(id));
            }
        }
        Ok(())
    }

    /// Optional terrain check on loading a layout into a particular valley.
    pub fn validate_terrain(&self, ground: impl Fn(f32, f32) -> f32) -> Result<(), BuildError> {
        for piece in self.pieces.values() {
            let depths = piece.plan.fit(&ground)?;
            if depths
                .into_iter()
                .zip(piece.piers)
                .any(|(a, b)| (a - b).abs() > 0.001)
            {
                return Err(BuildError::InvalidSave);
            }
        }
        Ok(())
    }

    pub fn can_remove(&self, id: Id) -> Result<(), BuildError> {
        let p = &self.get(id).ok_or(BuildError::Missing)?.plan;
        if self.neighbors(p).any(|(_, b)| supported_by(&b.plan, p))
            && let Some(blocker) = self.disconnected(Some(id))
        {
            return Err(BuildError::InUse(blocker));
        }
        Ok(())
    }

    /// Return the paid plan. The caller can refund its bill exactly once.
    pub fn remove(&mut self, id: Id) -> Result<Plan, BuildError> {
        self.can_remove(id)?;
        let p = self.pieces.remove(&id).expect("checked piece").plan;
        let key = (p.x, p.z);
        if let Some(ids) = self.cells.get_mut(&key) {
            ids.retain(|&v| v != id);
            if ids.is_empty() {
                self.cells.remove(&key);
            }
        }
        Ok(p)
    }

    /// Root the graph at fitted foundations. An unsupported loop of floors or
    /// roof panels cannot keep itself in midair. Alternate load paths are fine.
    fn disconnected(&self, removed: Option<Id>) -> Option<Id> {
        let mut rooted = HashSet::new();
        let mut queue = VecDeque::new();
        for (id, piece) in self.iter() {
            if Some(id) != removed && piece.plan.shape == Shape::Foundation {
                rooted.insert(id);
                queue.push_back(id);
            }
        }
        while let Some(id) = queue.pop_front() {
            let base = &self.pieces[&id].plan;
            for (other, piece) in self.neighbors(base) {
                if Some(other) != removed
                    && !rooted.contains(&other)
                    && supported_by(&piece.plan, base)
                {
                    rooted.insert(other);
                    queue.push_back(other);
                }
            }
        }
        self.pieces
            .keys()
            .copied()
            .find(|id| Some(*id) != removed && !rooted.contains(id))
    }

    pub fn rename(&mut self, id: Id, text: &str) -> Result<(), BuildError> {
        let p = &mut self.pieces.get_mut(&id).ok_or(BuildError::Missing)?.plan;
        if p.shape != Shape::Sign || !matches!(p.sign, None | Some(Sign::Label(_))) {
            return Err(BuildError::NotLabel);
        }
        p.sign = Some(Sign::label(text)?);
        Ok(())
    }

    pub fn toggle_door(&mut self, id: Id, feet: Vec3) -> Result<bool, BuildError> {
        self.toggle_door_checked(id, feet, |_| false)
    }

    /// Never lower a shutter across a player, belt, cable or pipe.
    pub fn toggle_door_checked(
        &mut self,
        id: Id,
        feet: Vec3,
        mut blocked: impl FnMut(Block) -> bool,
    ) -> Result<bool, BuildError> {
        let door = self.pieces.get_mut(&id).ok_or(BuildError::Missing)?;
        if door.plan.shape != Shape::Doorway {
            return Err(BuildError::NotDoor);
        }
        if door.open {
            check_clear(
                &Piece {
                    open: false,
                    ..door.clone()
                },
                feet,
                &mut blocked,
            )?;
        }
        door.open = !door.open;
        Ok(door.open)
    }
}

fn check_clear(
    piece: &Piece,
    feet: Vec3,
    blocked: &mut impl FnMut(Block) -> bool,
) -> Result<(), BuildError> {
    let mut result = Ok(());
    piece.blocks(|b| {
        if hits_player(b, feet) {
            result = Err(BuildError::PlayerInWay);
        } else if result.is_ok() && blocked(b) {
            result = Err(BuildError::Obstructed);
        }
    });
    result
}

fn supported_by(p: &Plan, base: &Plan) -> bool {
    let dx = p.x - base.x;
    let dz = p.z - base.z;
    let adjacent = dx.abs() + dz.abs() == 1;
    let same = dx == 0 && dz == 0;
    let at = |v: Vec3| (p.center().xz() - v.xz()).abs().max_element() <= 1.;
    let on_deck = base.deck_level() == Some(p.y);
    let on_frame = (base.shape.wall() || base.shape == Shape::Column) && at(base.anchor());
    let on_stair = base.shape == Shape::Stair
        && p.y == base.y + 1
        && dx == base.forward().x as i32
        && dz == base.forward().z as i32;
    match p.shape {
        Shape::Foundation => false,
        Shape::Floor => (adjacent && on_deck) || (on_frame && p.y == base.y + STORY) || on_stair,
        Shape::Stair => {
            (on_stair && p.turn == base.turn)
                || (on_deck && (same || (dx == p.forward().x as i32 && dz == p.forward().z as i32)))
                || (base.deck_level() == Some(p.y + 1)
                    && dx == -(p.forward().x as i32)
                    && dz == -(p.forward().z as i32))
        }
        Shape::Lamp | Shape::Sign => {
            base.shape.wall() && p.y == base.y && p.anchor().xz() == base.anchor().xz()
        }
        Shape::FlatRoof | Shape::PitchedRoof => {
            p.y == base.y && (on_frame || (adjacent && base.shape.roof()))
        }
        _ => on_deck && (base.center().xz() - p.anchor().xz()).abs().max_element() <= 1.,
    }
}

fn conflict(a: &Piece, b: &Piece) -> bool {
    let p = &a.plan;
    let q = &b.plan;
    let m = p.shape.mount();
    let n = q.shape.mount();
    if m == n
        && m == Mount::WallFace
        && p.shape == q.shape
        && p.anchor() == q.anchor()
        && p.turn == q.turn
    {
        return true;
    }
    // Joins share a little space at right angles, like a timber lap joint.
    if matches!(m, Mount::Edge | Mount::Corner)
        && matches!(n, Mount::Edge | Mount::Corner)
        && p.anchor().xz() != q.anchor().xz()
    {
        return false;
    }
    if m == Mount::WallFace && q.shape.wall() && p.anchor().xz() == q.anchor().xz() && p.y == q.y
        || n == Mount::WallFace
            && p.shape.wall()
            && p.anchor().xz() == q.anchor().xz()
            && p.y == q.y
    {
        return false;
    }
    // A flight can run flush along either side of a stairwell.
    let along_side = |flight: &Plan, side: &Plan| {
        let delta = side.anchor() - flight.center();
        flight.shape == Shape::Stair
            && side.shape.mount() == Mount::Edge
            && delta.length_squared() == 1.
            && delta.dot(flight.forward()) == 0.
    };
    if along_side(p, q) || along_side(q, p) {
        return false;
    }
    let mut hit = false;
    a.blocks(|bounds| hit |= b.intersects(bounds));
    hit
}
