//! Fixed silhouettes for the scale walk. These shapes have no production state.
use crate::yard::Yard;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(crate) const IRON: u32 = 0x343336;
pub(crate) const STEEL: u32 = 0x807d79;
pub(crate) const EDGE: u32 = 0xb5b0a7;
pub(crate) const TEAL: u32 = 0x2c5958;
pub(crate) const LIP: u32 = 0x48706d;
pub(crate) const DEEP: u32 = 0x1e3d3d;
pub(crate) const COPPER: u32 = 0xc27044;
pub(crate) const BAND: u32 = 0x9e512d;
pub(crate) const OXIDE: u32 = 0x683828;
pub(crate) const BRASS: u32 = 0xcc9246;
pub(crate) const RED: u32 = 0x9d2f20;
const SHADE: u32 = 0x17191d;
const SAFETY: u32 = 0xf4a433;

/// Per-face [roughness, highlight strength]. A high roughness spreads the
/// reflected light. Strength controls how much of it reaches the eye.
pub(crate) fn finish(color: u32) -> [f32; 2] {
    match color {
        STEEL | EDGE => [0.43, 0.78],
        BRASS => [0.49, 0.95],
        COPPER => [0.64, 0.88],
        BAND => [0.70, 0.75],
        OXIDE => [0.81, 0.27],
        TEAL | LIP | DEEP | RED => [0.78, 0.10],
        IRON | SHADE => [0.84, 0.19],
        _ => [0.93, 0.0],
    }
}

pub fn machines(y: &mut Yard) {
    let boiler = Vec3::new(-2., 0., -2.);
    let crusher = Vec3::new(2., 0., -2.);
    plinth(y, boiler);
    plinth(y, crusher);
    steam_boiler(y, boiler);
    jaw_crusher(y, crusher);
}

// Turn a cross section around local +Y. Each point specifies the height, radius
// and finish of the segment arriving there. A zero radius closes an end.
fn turn(y: &mut Yard, base: Vec3, q: Quat, sides: usize, profile: &[(f32, f32, u32)]) {
    let axis = q * Vec3::Y;
    let spoke = |i| {
        let (sin, cos) = (TAU * i as f32 / sides as f32).sin_cos();
        q * Vec3::new(cos, 0., -sin)
    };
    let mut a = spoke(0);
    for i in 1..=sides {
        let b = spoke(i % sides);
        for pair in profile.windows(2) {
            let (h0, r0, _) = pair[0];
            let (h1, r1, color) = pair[1];
            let p = base + axis * h0;
            let t = base + axis * h1;
            if r0 > 0. {
                y.tri(p + a * r0, p + b * r0, t + b * r1, color);
            }
            if r1 > 0. {
                y.tri(p + a * r0, t + b * r1, t + a * r1, color);
            }
        }
        a = b;
    }
}

fn bolt(y: &mut Yard, foot: Vec3, normal: Vec3, r: f32, color: u32) {
    turn(
        y,
        foot,
        Quat::from_rotation_arc(Vec3::Y, normal),
        6,
        &[
            (0., r, color),
            (r * 0.65, r, color),
            (r * 0.79, r * 0.84, color),
            (r * 0.79, 0., color),
        ],
    );
}

fn plinth(y: &mut Yard, base: Vec3) {
    for (height, span, thickness, color) in [
        (0.03, 1.99, 0.06, SHADE),
        (0.076, 1.92, 0.032, STEEL),
        (0.168, 1.96, 0.152, IRON),
        (0.252, 1.95, 0.016, 0x49474a),
    ] {
        y.box_at(
            base + Vec3::Y * height,
            Vec3::new(span, thickness, span),
            color,
        );
    }
    for x in [-0.85, 0.85] {
        for z in [-0.85, 0.85] {
            let p = base + Vec3::new(x, 0.26, z);
            y.cylinder(p + Vec3::Y * 0.008, 0.092, 0.016, Quat::IDENTITY, SHADE);
            bolt(y, p + Vec3::Y * 0.016, Vec3::Y, 0.062, EDGE);
        }
    }
}

// A recessed 25 cm dial with a fixed needle for the scale walk.
fn dial(y: &mut Yard, center: Vec3) {
    let facing = Quat::from_rotation_z(-FRAC_PI_2);
    turn(
        y,
        center,
        facing,
        32,
        &[
            (-0.24, 0.082, OXIDE),
            (-0.084, 0.082, OXIDE),
            (-0.084, 0.14, IRON),
            (-0.072, 0.155, IRON),
            (-0.006, 0.155, IRON),
            (0.002, 0.149, STEEL),
            (0.012, 0.145, BRASS),
            (0.012, 0.129, BRASS),
            (0.004, 0.125, BAND),
            (0., 0.125, SHADE),
            (0., 0., 0xffedcd),
        ],
    );
    for i in -12_i32..=12 {
        let q = Quat::from_rotation_x(i as f32 * 0.19);
        let (length, width) = if i % 4 == 0 {
            (0.026, 0.008)
        } else {
            (0.013, 0.004)
        };
        y.oriented(
            center + Vec3::X * 0.0015 + q * Vec3::Y * (0.114 - length * 0.5),
            Vec3::new(0.003, length, width),
            q,
            if i <= -9 { RED } else { IRON },
        );
    }
    let needle = Quat::from_rotation_x(-0.8);
    let pivot = center + Vec3::X * 0.005;
    let tip = needle * Vec3::Y;
    let width = needle * Vec3::Z * 0.009;
    y.tri(
        pivot - tip * 0.032 - width,
        pivot + tip * 0.102,
        pivot - tip * 0.032 + width,
        SHADE,
    );
    y.cylinder(center + Vec3::X * 0.007, 0.015, 0.014, facing, IRON);
    y.cylinder(center + Vec3::X * 0.016, 0.007, 0.005, facing, BRASS);
}

// Open, chamfered rim and six individually seated cast spokes.
fn wheel(y: &mut Yard, hub: Vec3, r: f32, width: f32, rim: u32, spoke: u32) {
    let face = Quat::from_rotation_x(FRAC_PI_2);
    let d = width * 0.5;
    turn(
        y,
        hub,
        face,
        32,
        &[
            (-d, 0.91 * r, rim),
            (-d, 1.06 * r, rim),
            (-d * 0.83, 1.09 * r, rim),
            (d * 0.83, 1.09 * r, rim),
            (d, 1.06 * r, rim),
            (d, 0.94 * r, rim),
            (d * 0.83, 0.91 * r, rim),
            (-d, 0.91 * r, rim),
        ],
    );
    for i in 0..6 {
        let q = Quat::from_rotation_z(i as f32 * TAU / 6. + 0.20);
        y.oriented(
            hub + q * Vec3::Y * (r * 0.58),
            Vec3::new(r * 0.155, r * 0.72, width * 0.70),
            q,
            spoke,
        );
    }
    turn(
        y,
        hub,
        face,
        20,
        &[
            (-d, 0., rim),
            (-d, 0.29 * r, rim),
            (d, 0.29 * r, rim),
            (d * 1.18, 0.27 * r, rim),
            (d * 1.18, 0.16 * r, rim),
            (d * 1.54, 0.16 * r, BRASS),
            (d * 1.66, 0.146 * r, BRASS),
            (d * 1.66, 0., BRASS),
        ],
    );
}

fn steam_boiler(y: &mut Yard, base: Vec3) {
    // One continuous turned shell, shoulder and flue with recessed seams.
    turn(
        y,
        base,
        Quat::IDENTITY,
        32,
        &[
            (0.26, 0.88, IRON),
            (0.407, 0.88, IRON),
            (0.42, 0.862, IRON),
            (0.42, 0.784, IRON),
            (0.452, 0.784, BAND),
            (0.464, 0.76, COPPER),
            (0.927, 0.76, COPPER),
            (0.948, 0.76, OXIDE),
            (0.948, 0.798, OXIDE),
            (0.96, 0.81, BAND),
            (1.1, 0.81, BAND),
            (1.112, 0.798, COPPER),
            (1.112, 0.76, BAND),
            (1.13, 0.76, OXIDE),
            (2.19, 0.76, COPPER),
            (2.21, 0.76, OXIDE),
            (2.21, 0.798, OXIDE),
            (2.22, 0.81, BAND),
            (2.38, 0.81, BAND),
            (2.39, 0.798, COPPER),
            (2.39, 0.76, BAND),
            (2.47, 0.64, COPPER),
            (2.555, 0.43, COPPER),
            (2.58, 0.307, COPPER),
            (2.606, 0.307, OXIDE),
            (2.635, 0.327, IRON),
            (2.67, 0.327, IRON),
            (2.684, 0.304, STEEL),
            (2.684, 0.22, IRON),
            (2.907, 0.22, IRON),
            (2.907, 0.25, SHADE),
            (2.99, 0.25, IRON),
            (3., 0.24, STEEL),
            (3., 0.19, IRON),
            (2.72, 0.19, SHADE),
            (2.72, 0., SHADE),
        ],
    );
    for i in 0..16 {
        let a = (i as f32 + 0.5) * TAU / 16.;
        let radial = Vec3::new(a.cos(), 0., a.sin());
        for level in [1.03, 2.30] {
            bolt(
                y,
                base + Vec3::Y * level + radial * 0.801,
                radial,
                0.043,
                BRASS,
            );
        }
    }
    let at = |x, h, z| base + Vec3::new(x, h, z);
    dial(y, at(0.977, 1.40, 0.));
    let outlet = Quat::from_rotation_z(-FRAC_PI_2);
    turn(
        y,
        at(0., 2.045, 0.),
        outlet,
        20,
        &[
            (0.725, 0.105, OXIDE),
            (0.905, 0.105, OXIDE),
            (0.905, 0.134, IRON),
            (0.92, 0.145, STEEL),
            (0.976, 0.145, BRASS),
            (0.986, 0.135, BRASS),
            (0.986, 0.101, BRASS),
            (0.975, 0.093, STEEL),
            (0.821, 0.093, SHADE),
            (0.821, 0., SHADE),
        ],
    );
    // Front sight tube, with a visible fill level and two ferrules.
    let tube = at(0.81, 1.59, -0.39);
    y.box_at(tube, Vec3::new(0.11, 0.81, 0.17), IRON);
    y.box_at(tube + Vec3::X * 0.058, Vec3::new(0.018, 0.65, 0.08), SHADE);
    y.box_at(
        tube + Vec3::new(0.071, -0.11, 0.),
        Vec3::new(0.012, 0.43, 0.061),
        0x80beb8,
    );
    // Graduations on the metal backing leave the sight glass unobscured.
    for i in -3..=3 {
        let width = if i % 2 == 0 { 0.034 } else { 0.018 };
        y.box_at(
            tube + Vec3::new(0.057, i as f32 * 0.087, -0.061),
            Vec3::new(0.006, 0.008, width),
            EDGE,
        );
    }
    for h in [1.22, 1.96] {
        y.cylinder(at(0.79, h, -0.39), 0.105, 0.09, Quat::IDENTITY, BRASS);
        y.cylinder(at(0.72, h, -0.39), 0.063, 0.21, outlet, STEEL);
    }
    // The valve and ash door face the approach from the timing lane.
    let side = Quat::from_rotation_x(FRAC_PI_2);
    y.cylinder(at(-0.14, 1.50, 0.775), 0.13, 0.19, side, IRON);
    y.cylinder(at(-0.14, 1.50, 0.86), 0.068, 0.18, side, BRASS);
    wheel(y, at(-0.14, 1.50, 0.928), 0.26, 0.075, RED, RED);
    y.box_at(at(0., 0.695, 0.755), Vec3::new(0.78, 0.46, 0.22), IRON);
    y.box_at(at(0., 0.695, 0.87), Vec3::new(0.70, 0.38, 0.016), SHADE);
    for h in [0.482, 0.908] {
        y.box_at(at(0., h, 0.89), Vec3::new(0.78, 0.034, 0.056), IRON);
    }
    for x in [-0.37, 0.37] {
        y.box_at(at(x, 0.695, 0.89), Vec3::new(0.04, 0.392, 0.056), IRON);
    }
    for i in -3..=3 {
        y.box_at(
            at(i as f32 * 0.091, 0.695, 0.894),
            Vec3::new(0.032, 0.381, 0.045),
            STEEL,
        );
    }
    // Feed line anchored to the foot, with a quarter bend into the barrel.
    let bend = at(-0.53, 1.78, 0.62);
    let mut start = at(-0.68, 0.26, 0.62);
    for i in 0..=5 {
        let (sin, cos) = (FRAC_PI_2 * i as f32 / 5.).sin_cos();
        let end = bend + Vec3::new(-cos, sin, 0.) * 0.15;
        let overlap = (end - start).normalize() * 0.011;
        y.beam(start - overlap, end + overlap, 0.076, IRON);
        start = end;
    }
    y.beam(start - Vec3::X * 0.012, at(-0.27, 1.93, 0.62), 0.076, IRON);
    for h in [0.48, 1.03, 1.76] {
        y.cylinder(at(-0.68, h, 0.62), 0.095, 0.087, Quat::IDENTITY, BRASS);
    }
}

// The hopper is a hollow taper. Its inner faces meet the dark chute below.
fn hopper(y: &mut Yard, base: Vec3) {
    let section = |height: f32, half_x: f32, half_z: f32| {
        [(1., 1.), (1., -1.), (-1., -1.), (-1., 1.)]
            .map(|(x, z)| base + Vec3::new(x * half_x, height, z * half_z))
    };
    let mut lower = section(1.34, 0.51, 0.58);
    for (height, half_x, half_z, color) in [
        (1.39, 0.51, 0.58, DEEP),
        (1.90, 0.736, 0.739, TEAL),
        (1.913, 0.774, 0.781, DEEP),
        (1.984, 0.774, 0.781, LIP),
        (2., 0.76, 0.767, LIP),
        (2., 0.676, 0.684, LIP),
        (1.94, 0.676, 0.684, TEAL),
        (1.39, 0.444, 0.50, DEEP),
    ] {
        let upper = section(height, half_x, half_z);
        for i in 0..4 {
            let j = (i + 1) % 4;
            y.tri(lower[i], lower[j], upper[j], color);
            y.tri(lower[i], upper[j], upper[i], color);
        }
        lower = upper;
    }
    y.box_at(base + Vec3::Y * 1.375, Vec3::new(0.91, 0.03, 1.02), SHADE);
}

fn jaw_crusher(y: &mut Yard, base: Vec3) {
    let at = |x, h, z| base + Vec3::new(x, h, z);
    let axle = Quat::from_rotation_x(FRAC_PI_2);
    // Recessed output trough with conspicuous approach markings.
    y.box_at(at(-0.57, 0.30, 0.), Vec3::new(0.85, 0.08, 1.05), SHADE);
    y.box_at(at(-0.964, 0.36, 0.), Vec3::new(0.065, 0.16, 1.07), SAFETY);
    for i in -3..=3 {
        y.oriented(
            at(-0.997, 0.36, i as f32 * 0.145),
            Vec3::new(0.005, 0.166, 0.064),
            Quat::from_rotation_x(0.40),
            IRON,
        );
    }
    y.box_at(at(0.25, 0.78, 0.), Vec3::new(1.12, 1.04, 1.20), DEEP);
    y.box_at(at(-0.34, 0.78, 0.), Vec3::new(0.10, 0.88, 1.08), SHADE);
    for side in [-1., 1.] {
        let z = side * 0.61;
        y.box_at(at(-0.41, 0.80, z), Vec3::new(0.69, 1.03, 0.20), TEAL);
        y.box_at(at(-0.39, 0.35, z), Vec3::new(0.91, 0.18, 0.32), TEAL);
        y.box_at(at(-0.39, 1.30, z), Vec3::new(0.80, 0.10, 0.26), LIP);
        y.box_at(at(0.63, 0.75, z), Vec3::new(0.33, 0.98, 0.16), TEAL);
        y.box_at(at(0.61, 0.33, z), Vec3::new(0.49, 0.14, 0.28), DEEP);
        for h in [0.59, 1.15] {
            bolt(y, at(-0.755, h, z), Vec3::NEG_X, 0.043, EDGE);
        }
        y.cylinder(at(-0.49, 0.90, side * 0.71), 0.145, 0.064, axle, IRON);
        y.cylinder(at(-0.49, 0.90, side * 0.75), 0.076, 0.057, axle, BRASS);
        // Fasteners on the bearing cover, set just proud of the flange.
        for (dx, dh) in [(0.11, 0.), (-0.11, 0.), (0., 0.11), (0., -0.11)] {
            y.cylinder(
                at(-0.49 + dx, 0.90 + dh, side * 0.746),
                0.014,
                0.014,
                axle,
                EDGE,
            );
        }
        y.box_at(
            at(-0.66, 0.401, side * 0.498),
            Vec3::new(0.65, 0.11, 0.05),
            STEEL,
        );
    }
    // Three ribbed rollers, each supported at both ends by the side plates.
    for (x, h, radius) in [
        (-0.49, 0.90, 0.176),
        (-0.61, 0.64, 0.091),
        (-0.48, 0.51, 0.084),
    ] {
        y.cylinder(at(x, h, 0.), radius * 0.91, 1.09, axle, IRON);
        for i in -6..=6 {
            y.cylinder(at(x, h, i as f32 * 0.08), radius, 0.073, axle, STEEL);
        }
    }
    y.box_at(at(-0.51, 1.19, 0.), Vec3::new(0.42, 0.18, 1.12), DEEP);
    y.box_at(at(-0.04, 1.30, 0.), Vec3::new(1.48, 0.107, 1.45), TEAL);
    hopper(y, at(-0.12, 0., 0.));
    y.cylinder(at(0.329, 0.88, 0.), 0.139, 1.80, axle, IRON);
    wheel(y, at(0.329, 0.88, 0.867), 0.526, 0.136, STEEL, TEAL);
    // Rear service cover and ventilation fins.
    y.box_at(at(0.833, 0.84, 0.), Vec3::new(0.095, 0.69, 1.04), IRON);
    for i in -2..=2 {
        y.box_at(
            at(0.888, 0.84 + i as f32 * 0.113, 0.),
            Vec3::new(0.12, 0.052, 0.93),
            STEEL,
        );
    }
}
