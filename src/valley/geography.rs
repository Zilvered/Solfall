//! The walkable surface is the same triangular lattice used for rendering.
//! Do not sample the smooth source equations directly for player collision.
use bevy::prelude::*;

pub const LIMIT: f32 = 500.;
pub const SPAWN: Vec3 = Vec3::ZERO;
pub const WATER_Y: f32 = -0.45;
pub(crate) const GRID: f32 = 4.;

pub fn in_bounds(x: f32, z: f32) -> bool {
    x.abs() <= LIMIT && z.abs() <= LIMIT
}

/// True on the submerged part of the bed, including the shallow ford.
pub fn water(x: f32, z: f32) -> bool {
    in_bounds(x, z) && height(x, z) < WATER_Y
}

/// Metres at the player's feet, including the riverbed. Bounds are inclusive.
pub fn height(x: f32, z: f32) -> f32 {
    let x0 = (x / GRID).floor() * GRID;
    let z0 = (z / GRID).floor() * GRID;
    let u = (x - x0) / GRID;
    let v = (z - z0) / GRID;
    let b = lattice(x0 + GRID, z0);
    let c = lattice(x0, z0 + GRID);
    if u + v <= 1. {
        lattice(x0, z0) * (1. - u - v) + b * u + c * v
    } else {
        lattice(x0 + GRID, z0 + GRID) * (u + v - 1.) + b * (1. - v) + c * (1. - u)
    }
}

pub(super) fn ramp(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn river(z: f32) -> f32 {
    24. + 31. * (z / 122.).sin() + 3. * (z / 22.).sin() - 2.7 * (z / 30.).sin()
}

/// Signed distance on an east-west transect. The bed is negative.
pub(super) fn bank(x: f32, z: f32) -> f32 {
    (x - river(z)).abs() - (8.5 + 2.2 * (z / 43.).sin() + 1.3 * (z / 13.).sin())
}

pub(super) fn lattice(x: f32, z: f32) -> f32 {
    let margin = bank(x, z);
    if margin < 0. {
        let depth = 0.16 + 0.72 * ramp(5., 16., (z - 12.).abs());
        return WATER_Y - 0.02 - depth * ramp(0., 5., -margin);
    }
    // A modest rise on the east bank and a broad level launch terrace
    // to the west. Round both into a broken upland beyond the floodplain.
    let base = if x > river(z) { 1. } else { 0. };
    let level = ramp(0., 40., (x - 28.).abs().max(0.) - 88.).max(ramp(28., 74., z.abs()));
    let roll = (0.043 * x + 0.016 * z).sin() * 1.8
        + (z * 0.063 - x * 0.019).cos() * 1.2
        + (x * 0.127 + z * 0.095).sin() * 0.48
        + (z * 0.211 - x * 0.226).cos() * 0.24;
    let spurs = 0.67 + 0.19 * (0.027 * z + 0.018 * x).sin() + 0.12 * (0.057 * x - z * 0.044).cos();
    let ridge = ramp(90., 540., margin) * 88. * spurs
        + ramp(208., 530., z.abs()) * 30. * (1. - spurs * 0.52);
    // A mineral bluff just beyond the starter copper. The sides taper
    // toward the river and give two walkable approaches above the face.
    let edge = -z - 55. + 0.26 * x + 1.6 * (0.28 * x).sin();
    let bluff = 19.
        * ramp(0., 10., edge)
        * (1. - ramp(12., 96., edge))
        * (1. - ramp(12., 56., (x + 30.).abs()));
    let high = base + level * (4.2 + roll + ridge) + bluff;
    let shore = WATER_Y + 0.45 * ramp(0., 5., margin);
    shore + high * ramp(5., 31., margin)
}
