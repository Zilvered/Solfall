use super::*;
use crate::motion::{HEIGHT, RADIUS};

pub(super) fn overlap(a: Block, b: Block) -> bool {
    // Match building::space::overlaps, including the contact threshold.
    // Even a sub-millimetre mismatch can make a diagonal route fail on load.
    (a.max.min(b.max) - a.min.max(b.min)).min_element() > 0.0001
}

pub(super) fn player_in(feet: Vec3, b: Block) -> bool {
    feet.y < b.max.y - EPS
        && feet.y + HEIGHT > b.min.y + EPS
        && feet
            .xz()
            .distance_squared(feet.xz().clamp(b.min.xz(), b.max.xz()))
            < (RADIUS - EPS).powi(2)
}

pub(super) fn in_reach(feet: Vec3, b: Block, reach: f32) -> bool {
    let eyes = feet + Vec3::Y * EYE_HEIGHT;
    eyes.is_finite() && eyes.distance_squared(eyes.clamp(b.min, b.max)) <= reach * reach
}

pub(super) fn ray_box(origin: Vec3, dir: Vec3, b: Block) -> Option<f32> {
    let mut near = 0_f32;
    let mut far = f32::INFINITY;
    for i in 0..3 {
        if dir[i].abs() < 1e-7 {
            if origin[i] < b.min[i] || origin[i] > b.max[i] {
                return None;
            }
        } else {
            let a = (b.min[i] - origin[i]) / dir[i];
            let z = (b.max[i] - origin[i]) / dir[i];
            near = near.max(a.min(z));
            far = far.min(a.max(z));
            if near > far {
                return None;
            }
        }
    }
    Some(near)
}

fn shore(p: Vec3) -> bool {
    if (p.y - valley::WATER_Y).abs() > 0.65 {
        return false;
    }
    let mut wet = false;
    let mut dry = false;
    for x in [-2., 0., 2.] {
        for z in [-2., 0., 2.] {
            let water = valley::water(p.x + x, p.z + z);
            wet |= water;
            dry |= !water;
        }
    }
    wet && dry
}

fn support(area: Area, ghost: Preview, block: Block) -> Result<(), String> {
    let p = ghost.base;
    let ground = valley::height(p.x, p.z);
    let on_terrain = (p.y - ground).abs() < EPS;
    let intake = ghost.kind == StationKind::Intake;
    if intake && !shore(p) {
        return Err("Place the intake on a riverbank".into());
    }
    if ghost.kind == StationKind::Drill && !on_terrain {
        return Err("Place the drill directly on the seam".into());
    }
    for x in [block.min.x, p.x, block.max.x] {
        for z in [block.min.z, p.z, block.max.z] {
            let q = Vec3::new(x, p.y, z);
            let y = (area.ground)(q);
            let level = if !on_terrain || (x == p.x && z == p.z) {
                EPS
            } else if intake {
                0.45
            } else {
                0.20
            };
            if !y.is_finite() || (y - p.y).abs() > level || valley::height(x, z) > p.y + level {
                return Err("Find level ground or lay a foundation".into());
            }
            if !intake && y <= valley::WATER_Y {
                return Err("Keep the station above water".into());
            }
        }
    }
    Ok(())
}

impl Installations {
    pub(super) fn check_site(
        &self,
        valley: &Valley,
        area: Area,
        fit: &Fit,
        replacing: Option<Id>,
    ) -> Result<(), String> {
        let b = self.check_footprint(valley, area, fit, replacing)?;
        if self.runs().any(|r| !r.ends_at(replacing) && r.obstructs(b)) {
            return Err("A connection crosses the site".into());
        }
        Ok(())
    }

    pub(super) fn check_footprint(
        &self,
        valley: &Valley,
        area: Area,
        fit: &Fit,
        replacing: Option<Id>,
    ) -> Result<Block, String> {
        let p = fit.ghost;
        let b = plant::hitbox(p.kind, p.base, p.turns);
        support(area, p, b)?;
        if player_in(area.feet, b) {
            return Err("Step clear of the station".into());
        }
        // Building placement and load validation use this same full hitbox.
        // The common overlap test already tolerates face-to-face contact.
        if (area.blocked)(b) {
            return Err("Another structure blocks the site".into());
        }
        if self.factory.stations.keys().any(|&id| {
            Some(id) != replacing && self.bounds(id).is_some_and(|other| overlap(b, other))
        }) {
            return Err("Station footprints overlap".into());
        }
        for node in valley.nodes() {
            if node.position.xz().distance_squared(p.base.xz()) > 12. || fit.seam == Some(node.id) {
                continue;
            }
            if overlap(b, node.block()) && valley.remaining(node.id) > 0 {
                return Err(format!("Clear the {} first", node.kind.item().name()));
            }
        }
        Ok(b)
    }
}
