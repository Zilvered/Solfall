//! Mechanical and electrical workshop fittings. Conveyor ports sit at the
//! same height as the moving deck, with roll-up shutters on unused faces.
use super::*;

const BLUE: u32 = 0x30669c;
const CYAN: u32 = 0x57d9db;
const AMBER: u32 = 0xffbf46;

pub(super) fn gears(y: &mut Shape) {
    for (p, r, teeth) in [
        (V::new(0.275, 1.352, -0.378), 0.175, 12),
        (V::new(0.604, 1.225, -0.378), 0.117, 8),
    ] {
        y.disc(p, V::Z, r, 0.082, STEEL);
        y.disc(p + V::Z * 0.045, V::Z, r * 0.72, 0.018, IRON);
        y.disc(p + V::Z * 0.06, V::Z, r * 0.37, 0.042, BRASS);
        for i in 0..teeth {
            let q = Quat::from_rotation_z(TAU * i as f32 / teeth as f32);
            y.box_q(p + q * V::Y * r, V::new(0.043, 0.069, 0.073), q, STEEL);
        }
    }
}

pub(super) fn instruments(a: &mut Assembly) {
    let y = &mut a.body;
    y.slab(V::new(0., 1.32, -0.36), V::new(1.71, 0.71, 0.43), BLUE);
    y.slab(V::new(0., 1.693, -0.36), V::new(1.76, 0.055, 0.46), DEEP);
    // Raised scope, luminous trace and four brass trim knobs.
    let screen = V::new(-0.35, 1.393, -0.117);
    y.slab(screen, V::new(0.86, 0.452, 0.109), IRON);
    y.slab(screen + V::Z * 0.056, V::new(0.763, 0.352, 0.018), DARK);
    for i in 0..12 {
        let t = i as f32;
        let point =
            |v: f32| screen + V::new(v * 0.057 - 0.342, (v * TAU / 6.).sin() * 0.107, 0.075);
        y.bar(point(t), point(t + 1.), 0.015, CYAN);
    }
    for i in 0..4 {
        let p = V::new(0.207 + i as f32 * 0.172, 1.116, -0.123);
        y.disc(p, V::Z, 0.057, 0.125, BRASS);
        y.slab(
            p + V::new(0., 0.022, 0.066),
            V::new(0.012, 0.042, 0.009),
            IVORY,
        );
    }
    // A wired test fixture rests on the work surface.
    y.slab(V::new(-0.128, 0.984, 0.24), V::new(1.14, 0.024, 0.48), TEAL);
    for i in 0..6 {
        let p = V::new(-0.575 + i as f32 * 0.157, 1.003, 0.246);
        y.slab(p, V::new(0.019, 0.01, 0.396), COPPER);
        y.slab(p + V::Y * 0.035, V::new(0.123, 0.06, 0.199), DARK);
        y.slab(
            p + V::Z * 0.162,
            V::new(0.063, 0.069, 0.046),
            if i == 4 { AMBER } else { CYAN },
        );
    }
    gauge(a, V::new(0.34, 1.417, -0.021));
    gauge(a, V::new(0.656, 1.417, -0.021));
}

pub(super) fn post(y: &mut Shape) {
    y.slab(V::Y * 0.055, V::new(0.66, 0.11, 0.66), IRON);
    y.slab(V::Y * 0.118, V::new(0.55, 0.032, 0.55), AMBER);
    for sign in [-1., 1.] {
        y.slab(
            V::new(sign * 0.179, 0.369, 0.),
            V::new(0.096, 0.501, 0.259),
            DEEP,
        );
        y.bar(
            V::new(0., 0.174, 0.),
            V::new(0., 0.551, sign * 0.232),
            0.069,
            STEEL,
        );
    }
    y.disc(V::Y * 0.593, V::Y, 0.326, 0.093, IRON);
    y.disc(V::Y * 0.659, V::Y, 0.4, 0.053, AMBER);
    y.disc(V::Y * 0.709, V::Y, 0.406, 0.062, DARK);
    for i in -2i32..=2 {
        y.slab(
            V::new(i as f32 * 0.134, 0.741, 0.),
            V::new(0.022, 0.006, if i.abs() == 2 { 0.45 } else { 0.696 }),
            STEEL,
        );
    }
}

fn ports(y: &mut Shape, kind: StationKind) {
    let half = size(kind) * 0.5;
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * TAU * 0.25);
        let depth = if i % 2 == 0 { half.z } else { half.x };
        let p = q * V::new(0., 0.74, depth - 0.045);
        y.box_q(p + V::Y * 0.17, V::new(0.67, 0.574, 0.072), q, DEEP);
        y.box_q(
            p + q * V::new(0., 0.19, 0.037),
            V::new(0.508, 0.392, 0.012),
            q,
            DARK,
        );
        y.box_q(p + V::Y * 0.417, V::new(0.565, 0.043, 0.085), q, AMBER);
        y.box_q(p - V::Y * 0.027, V::new(0.565, 0.052, 0.085), q, STEEL);
    }
}

pub(super) fn container(y: &mut Shape) {
    y.slab(V::Y * 0.774, V::new(1.566, 1.166, 1.508), TEAL);
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            let p = V::new(0.743 * x, 0.79, 0.707 * z);
            y.slab(p, V::new(0.169, 1.239, 0.161), DEEP);
            y.slab(p + V::Y * 0.471, V::new(0.18, 0.079, 0.176), AMBER);
        }
    }
    for level in [0.29, 0.467, 1.285, 1.414] {
        y.slab(V::Y * level, V::new(1.685, 0.084, 1.609), IRON);
    }
    y.slab(V::Y * 1.47, V::new(1.61, 0.074, 1.548), STEEL);
    for i in -3..=3 {
        y.slab(
            V::new(0.188 * i as f32, 1.516, 0.),
            V::new(0.061, 0.035, 1.31),
            DEEP,
        );
    }
    ports(y, IndustrialCrate);
}

pub(super) fn electric(a: &mut Assembly) {
    let y = &mut a.body;
    y.slab(V::Y * 0.747, V::new(1.731, 1.115, 1.667), BLUE);
    for i in [-1., 1.] {
        for j in [-1., 1.] {
            y.slab(
                V::new(i * 0.776, 0.72, j * 0.746),
                V::new(0.219, 1.064, 0.198),
                DEEP,
            );
        }
    }
    ports(y, ElectricFurnace);
    y.slab(V::Y * 1.263, V::new(1.805, 0.109, 1.758), IRON);
    y.disc(V::Y * 1.626, V::Y, 0.658, 0.612, DARK);
    for i in 0..5 {
        y.disc(V::Y * (1.379 + i as f32 * 0.113), V::Y, 0.70, 0.064, COPPER);
    }
    for i in [-1., 1.] {
        y.slab(
            V::new(i * 0.735, 1.62, 0.),
            V::new(0.125, 0.613, 0.224),
            IVORY,
        );
        y.slab(
            V::new(i * 0.735, 1.74, 0.),
            V::new(0.157, 0.124, 0.262),
            BRASS,
        );
    }
    y.disc(V::Y * 1.943, V::Y, 0.772, 0.106, STEEL);
    y.disc(V::Y * 2.014, V::Y, 0.607, 0.085, DEEP);
    y.slab(V::new(0., 1.572, 0.701), V::new(0.628, 0.407, 0.168), IRON);
    y.slab(
        V::new(0.124, 1.574, 0.789),
        V::new(0.272, 0.236, 0.021),
        DARK,
    );
    let mut heat = Shape::default();
    for i in 0..3 {
        heat.slab(
            V::new(0.122, 1.494 + i as f32 * 0.081, 0.806),
            V::new(0.212, 0.032, 0.014),
            FIRE,
        );
    }
    a.moving.push((Motion::Embers, heat));
    gauge(a, V::new(-0.149, 1.574, 0.821));
}
