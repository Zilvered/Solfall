//! World-facing station actions. The simulation owns all balances. This layer
//! owns physical poses and drill claims. Every commit rechecks the current site.
mod geometry;
mod routes;
pub(crate) use routes::{BeltEnd, BeltRequest};
#[cfg(test)]
pub(crate) mod tests;

use crate::{
    motion::{Block, EYE_HEIGHT},
    plant::{self, Plant, Preview},
    valley::{self, Valley},
};
use bevy::prelude::*;
use geometry::{in_reach, overlap, player_in, ray_box};
use serde::{Deserialize, Serialize};
use solfall_sim::{Factory, HZ, INFINITE_RESERVE, Id, StationKind, Tile};
use std::collections::{BTreeMap, BTreeSet};

pub const REACH: f32 = 6.0;
/// Construction is measured to the nearest face. Handling stock and
/// operating machines still require the shorter interaction reach.
pub const BUILD_REACH: f32 = 14.0;
pub(crate) type RecoveredLines = Vec<(Id, Id, solfall_sim::LinkKind)>;
const BAY: f32 = 2.;
const EDGE: f32 = valley::LIMIT - BAY;
const EPS: f32 = 0.002;

/// Both the reset key and the pause menu return to this exact standing space.
pub fn blocks_spawn(block: Block) -> bool {
    player_in(valley::SPAWN, block)
}

/// Ground receives the aimed elevation so a floor below a roof can be selected.
/// Return the supporting deck top, falling back to valley::height on open land.
/// The blocker is for external geometry only, excluding these installations.
#[derive(Clone, Copy)]
pub struct Area<'a> {
    pub feet: Vec3,
    pub ground: &'a dyn Fn(Vec3) -> f32,
    pub blocked: &'a dyn Fn(Block) -> bool,
}

#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Installations {
    pub factory: Factory,
    pub turns: BTreeMap<Id, u8>,
    /// Station id to the single seam or deep bed it has claimed.
    pub deposits: BTreeMap<Id, u32>,
    // The simulation bills whole metres of rise. Keep the actual terrain height
    // separately so an intake on the bank neither floats nor sinks on restore.
    pub(crate) levels: BTreeMap<Id, f32>,
    /// Ordinary deck paths are derived entirely from station poses.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    arches: BTreeSet<(Id, Id)>,
}

struct Fit {
    ghost: Preview,
    tile: Tile,
    seam: Option<u32>,
}

impl Installations {
    pub fn pose(&self, id: Id) -> Option<(Vec3, u8)> {
        let tile = self.factory.stations.get(&id)?.tile;
        let p = Vec3::new(
            tile.x as f32 * BAY,
            *self.levels.get(&id)?,
            tile.z as f32 * BAY,
        );
        Some((p, *self.turns.get(&id)?))
    }

    pub fn sync(&self, plant: &mut Plant) {
        plant.sync(&self.factory);
        plant.set_arches(&self.arches);
        for &id in self.factory.stations.keys() {
            if let Some((base, turns)) = self.pose(id) {
                plant.pose(id, base, turns);
            }
        }
    }

    fn bounds(&self, id: Id) -> Option<Block> {
        let (p, t) = self.pose(id)?;
        Some(plant::hitbox(self.factory.stations[&id].kind, p, t))
    }

    /// Wall, door, support and crop placement queries include service runs.
    pub fn blocked(&self, block: Block) -> bool {
        self.factory
            .stations
            .keys()
            .any(|&id| self.bounds(id).is_some_and(|b| overlap(b, block)))
            || self.runs().any(|r| r.obstructs(block))
    }

    /// A clipped shrub or trunk is allowed to regrow once its footprint clears.
    pub fn covers(&self, p: Vec3) -> bool {
        self.blocked(Block::new(p + Vec3::Y * 8., Vec3::new(1.25, 16., 1.25)))
    }

    pub fn blocks(&self, out: &mut Vec<Block>) {
        out.extend(
            self.factory
                .stations
                .keys()
                .filter_map(|&id| self.bounds(id)),
        );
        for r in self.runs().filter(|r| r.belt()) {
            out.extend(r.parts());
        }
    }

    /// Movement needs just the surrounding bays, even on a very long belt.
    pub fn nearby_blocks(&self, feet: Vec3, out: &mut Vec<Block>) {
        let query = Block::new(feet + Vec3::Y, Vec3::new(6., 10., 6.));
        for s in self.factory.stations.values() {
            if (s.tile.x as f32 * BAY - feet.x).abs() <= 4.
                && (s.tile.z as f32 * BAY - feet.z).abs() <= 4.
                && let Some(b) = self.bounds(s.id)
                && overlap(query, b)
            {
                out.push(b);
            }
        }
        out.extend(self.nearby_belts(query));
    }

    /// Callers can use an earlier building hit as the upper reach bound.
    pub fn pick(&self, origin: Vec3, dir: Vec3, reach: f32) -> Option<(Id, f32)> {
        if !origin.is_finite() || !reach.is_finite() || reach <= 0. {
            return None;
        }
        let dir = dir.try_normalize()?;
        let nearest = self
            .factory
            .stations
            .keys()
            .filter_map(|&id| {
                let d = ray_box(origin, dir, self.bounds(id)?)?;
                (d <= reach.min(BUILD_REACH)).then_some((id, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let mut t = 0.;
        while t < nearest.1 {
            let p = origin + dir * t;
            if p.y + 0.025 < valley::height(p.x, p.z) {
                return None;
            }
            t += 0.16;
        }
        Some(nearest)
    }

    pub fn reachable(&self, feet: Vec3, id: Id) -> bool {
        self.bounds(id).is_some_and(|b| in_reach(feet, b, REACH))
    }

    fn build_reachable(&self, feet: Vec3, id: Id) -> bool {
        self.bounds(id)
            .is_some_and(|b| in_reach(feet, b, BUILD_REACH))
    }

    fn plan(
        &self,
        valley: &Valley,
        area: Area,
        kind: StationKind,
        point: Vec3,
        turns: u8,
        moving: Option<Id>,
    ) -> (Fit, Result<(), String>) {
        let sane = point.is_finite();
        let target = if sane { point } else { Vec3::ZERO };
        let mut base = (target / BAY).round() * BAY;
        let inside = base.x.abs() <= EDGE && base.z.abs() <= EDGE;
        base.x = base.x.clamp(-EDGE, EDGE);
        base.z = base.z.clamp(-EDGE, EDGE);
        let level = (area.ground)(base.with_y(target.y));
        base.y = if level.is_finite() { level } else { 0. };
        let tile = Tile::new(
            (base.x / BAY) as i32,
            base.y.round() as i32,
            (base.z / BAY) as i32,
        );
        let ghost = Preview {
            kind,
            base,
            turns: turns % 4,
            valid: false,
        };
        let seam = if kind == StationKind::Drill {
            valley.drill_site(base.x, base.z).map(|n| n.id)
        } else {
            None
        };
        let mut fit = Fit { ghost, tile, seam };
        let check = (|| {
            if !sane || !inside || !level.is_finite() || level.abs() > valley::LIMIT {
                return Err("Outside the valley".into());
            }
            let b = plant::hitbox(kind, base, ghost.turns);
            if !in_reach(area.feet, b, BUILD_REACH) {
                return Err("Move closer to the site".into());
            }
            if let Some(id) = moving {
                self.can_move(area.feet, id)?;
                if self.pose(id) == Some((base, ghost.turns)) {
                    return Err("Aim at a new site or press F to rotate".into());
                }
            }
            // An existing hearth must use the explicit retrofit action. A
            // placement click must never silently detach a working line.
            if self
                .factory
                .station_at(tile)
                .is_some_and(|id| Some(id) != moving)
            {
                return Err("Tile occupied".into());
            }
            if kind == StationKind::Drill && seam.is_none() {
                return Err("Aim at a free ore seam".into());
            }
            self.check_site(valley, area, &fit, moving)?;
            if moving.is_none() {
                self.factory.can_place(kind, tile)?;
            }
            Ok(())
        })();
        fit.ghost.valid = check.is_ok();
        (fit, check)
    }

    pub fn preview(
        &self,
        valley: &Valley,
        area: Area,
        kind: StationKind,
        point: Vec3,
        turns: u8,
    ) -> (Preview, Result<(), String>) {
        let (fit, check) = self.plan(valley, area, kind, point, turns, None);
        (fit.ghost, check)
    }

    pub fn can_move(&self, feet: Vec3, id: Id) -> Result<(), String> {
        let s = self
            .factory
            .stations
            .get(&id)
            .ok_or("Station no longer exists")?;
        if !self.build_reachable(feet, id) {
            return Err("Stay within reach of the original machine".into());
        }
        if s.kind == StationKind::Drill {
            return Err("Drill bound to a seam · Dismantle with K to change deposits".into());
        }
        if self
            .factory
            .links
            .iter()
            .any(|l| l.from == id || l.to == id)
        {
            return Err("Disconnect lines first · X at the source, Q at the destination".into());
        }
        Ok(())
    }

    pub fn preview_move(
        &self,
        valley: &Valley,
        area: Area,
        id: Id,
        point: Vec3,
        turns: u8,
    ) -> (Option<Preview>, Result<(), String>) {
        let Some(s) = self.factory.stations.get(&id) else {
            return (None, Err("Station no longer exists".into()));
        };
        let (fit, check) = self.plan(valley, area, s.kind, point, turns, Some(id));
        (Some(fit.ghost), check)
    }

    /// Only change the pose. A live machine keeps its identity, stock,
    /// service reserves and partial work through the entire preview.
    pub fn relocate(
        &mut self,
        valley: &Valley,
        area: Area,
        id: Id,
        point: Vec3,
        turns: u8,
    ) -> Result<(), String> {
        let s = self
            .factory
            .stations
            .get(&id)
            .ok_or("Station no longer exists")?;
        let (fit, check) = self.plan(valley, area, s.kind, point, turns, Some(id));
        check?;
        self.factory.stations.get_mut(&id).unwrap().tile = fit.tile;
        self.turns.insert(id, fit.ghost.turns);
        self.levels.insert(id, fit.ghost.base.y);
        Ok(())
    }

    pub fn place(
        &mut self,
        valley: &mut Valley,
        area: Area,
        kind: StationKind,
        point: Vec3,
        turns: u8,
    ) -> Result<Id, String> {
        let (fit, check) = self.plan(valley, area, kind, point, turns, None);
        check?;
        let id = self.factory.place(kind, fit.tile)?;
        if let Some(seam) = fit.seam {
            // plan() just selected this unclaimed node under the same exclusive
            // valley borrow and the station is a fresh drill.
            let item = valley.node(seam).unwrap().kind.item();
            self.factory
                .set_deposit(id, item, valley.drill_reserve(seam))
                .expect("fresh drill");
            assert!(valley.set_drilled(seam, true));
            self.deposits.insert(id, seam);
        }
        self.turns.insert(id, fit.ghost.turns);
        self.levels.insert(id, fit.ghost.base.y);
        Ok(id)
    }

    pub(crate) fn check_upgrade(
        &self,
        valley: &Valley,
        area: Area,
        id: Id,
        kind: StationKind,
    ) -> Result<(), String> {
        self.factory.can_upgrade(id, kind)?;
        solfall_console::station::retrofit_ready(&self.factory.stations[&id])?;
        if !self.build_reachable(area.feet, id) {
            return Err("Move closer to the hearth".into());
        }
        let (base, turns) = self.pose(id).ok_or("Missing hearth")?;
        let fit = Fit {
            ghost: Preview {
                kind,
                base,
                turns,
                valid: true,
            },
            tile: self.factory.stations[&id].tile,
            seam: None,
        };
        self.check_site(valley, area, &fit, Some(id))?;
        Ok(())
    }

    pub fn upgrade(
        &mut self,
        valley: &Valley,
        area: Area,
        id: Id,
        kind: StationKind,
    ) -> Result<(), String> {
        self.check_upgrade(valley, area, id, kind)?;
        self.factory.upgrade(id, kind)
    }

    /// Recover the full purchase, loose contents and routed cargo. A replacement
    /// drill must claim an actual seam again and cannot inherit the old reserve.
    pub fn dismantle(&mut self, valley: &mut Valley, feet: Vec3, id: Id) -> Result<(), String> {
        if !self.build_reachable(feet, id) {
            return Err("Move closer to the station".into());
        }
        if let Some(&seam) = self.deposits.get(&id) {
            let n = valley.node(seam).ok_or("Missing drill seam")?;
            if valley.remaining(seam) > 0 && player_in(feet, n.block()) {
                return Err("Step clear of the ore seam".into());
            }
        }
        self.factory.dismantle(id)?;
        self.arches.retain(|&(a, b)| a != id && b != id);
        if let Some(seam) = self.deposits.remove(&id) {
            valley.set_drilled(seam, false);
        }
        self.turns.remove(&id);
        self.levels.remove(&id);
        Ok(())
    }

    /// Run once at 20 Hz. A hand withdrawal made just before the claim must not
    /// race a drill's final stroke. Debit terrain only for completed extractions.
    pub fn tick(&mut self, valley: &mut Valley) {
        for (&id, &seam) in &self.deposits {
            let (item, count) = self.factory.stations[&id].deposit.expect("claimed drill");
            if count == INFINITE_RESERVE {
                continue;
            }
            let remaining = valley.remaining(seam);
            if remaining < count {
                self.factory
                    .set_deposit(id, item, remaining)
                    .expect("same finite seam");
            }
        }
        self.factory.tick();
        for (&id, &seam) in &self.deposits {
            let (_, count) = self.factory.stations[&id].deposit.unwrap();
            if count == INFINITE_RESERVE {
                continue;
            }
            let spent = valley.remaining(seam) - count;
            debug_assert!(spent <= 1);
            if spent != 0 {
                valley.harvest(seam, spent, self.factory.ticks / u64::from(HZ));
            }
        }
    }

    /// Check the entire candidate before hiding a single restored resource.
    pub(crate) fn validate(
        &self,
        valley: &mut Valley,
        area: Area,
    ) -> Result<RecoveredLines, String> {
        self.factory.validate()?;
        let stations = &self.factory.stations;
        if stations.len() != self.turns.len()
            || stations.len() != self.levels.len()
            || !area.feet.is_finite()
        {
            return Err("Invalid installation manifest".into());
        }
        let mut claimed = BTreeSet::new();
        for (&id, s) in stations {
            let (base, turns) = self.pose(id).ok_or("Missing station pose")?;
            if turns >= 4
                || !base.is_finite()
                || base.x.abs() > EDGE
                || base.z.abs() > EDGE
                || base.y.round() as i32 != s.tile.y
                || base.y.abs() > valley::LIMIT
            {
                return Err("Invalid station pose".into());
            }
            let seam = self.deposits.get(&id).copied();
            if s.kind == StationKind::Drill {
                let key = seam.ok_or("Missing drill claim")?;
                let node = valley.node(key).ok_or("Unknown drill claim")?;
                // A previous build saved finite deep reserves. Accept only the
                // exact mineral and count in the corresponding terrain record.
                let item = node.kind.item();
                if !claimed.insert(key)
                    || !node.supports_drill_at(base.xz())
                    || (s.deposit != Some((item, valley.drill_reserve(key)))
                        && s.deposit != Some((item, valley.remaining(key))))
                {
                    return Err("Drill and valley reserves disagree".into());
                }
            } else if seam.is_some() {
                return Err("Invalid drill owner".into());
            }
        }
        if claimed.len() != self.deposits.len() {
            return Err("Unknown drill owner".into());
        }
        for (&id, s) in stations {
            let (base, turns) = self.pose(id).unwrap();
            let fit = Fit {
                ghost: Preview {
                    kind: s.kind,
                    base,
                    turns,
                    valid: true,
                },
                tile: s.tile,
                seam: self.deposits.get(&id).copied(),
            };
            self.check_footprint(valley, area, &fit, Some(id))?;
        }
        let recover = self.saved_routes(valley, area)?;
        for seam in claimed {
            valley.set_drilled(seam, true);
        }
        Ok(recover)
    }
}
