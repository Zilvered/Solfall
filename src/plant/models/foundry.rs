use super::*;

pub(super) fn kiln(a: &mut Assembly, kind: StationKind) {
    let tall = kind == FirebrickFurnace;
    let y = &mut a.body;
    let (rows, wide) = if tall { (11, 1.51) } else { (5, 1.31) };
    let top = 0.18 + rows as f32 * 0.185;
    let colors = [0x924833, 0xab6044, 0x83483b, 0xac644b, 0x9f573e];
    y.slab(
        V::Y * (0.18 + top) * 0.5,
        V::new(wide - 0.09, top - 0.18, wide - 0.09),
        0x534138,
    );
    // Interlocked brick courses with narrow recessed mortar lines.
    for row in 0..rows {
        for side in 0..4 {
            let q = Quat::from_rotation_y(side as f32 * TAU * 0.25);
            let unit = (wide - 0.115) / 4.;
            for j in 0..4 {
                let x = (j as f32 - 1.5) * unit + if row % 2 == 0 { 0.0575 } else { -0.0575 };
                let p = V::new(x, 0.266 + row as f32 * 0.185, wide * 0.5 - 0.0575);
                y.box_q(
                    q * p,
                    V::new(unit - 0.01, 0.173, 0.115),
                    q,
                    colors[(side * 2 + j + row * 3) % 5],
                );
            }
        }
    }
    for h in [0.24, top - 0.04] {
        y.slab(V::Y * h, V::new(wide + 0.065, 0.101, wide + 0.065), IRON);
    }
    if tall {
        for x in [-0.74, 0.74] {
            for z in [-0.74, 0.74] {
                y.slab(V::new(x, 1.19, z), V::new(0.082, 2.03, 0.082), IRON);
            }
        }
        y.slab(V::Y * 1.13, V::new(1.564, 0.091, 1.564), STEEL);
        y.slab(V::Y * 1.64 + V::Z * 0.781, V::new(0.94, 0.49, 0.10), DARK);
        for i in -2..=2 {
            y.slab(
                V::new(0., 1.64 + i as f32 * 0.078, 0.84),
                V::new(0.86, 0.048, 0.044),
                STEEL,
            );
        }
        y.disc(V::Y * (top + 0.058), V::Y, 0.58, 0.13, OXIDE);
        flue(y, V::Y * (top + 0.118), 0.506, 0.258);
    } else {
        y.turn(
            V::Y * top,
            V::Y,
            12,
            &[
                (0., 0.628, IRON),
                (0.234, 0.34, OXIDE),
                (0.246, 0.34, BAND),
                (0.246, 0., IRON),
            ],
        );
        flue(y, V::Y * (top + 0.229), 0.36, 0.188);
    }
    firebox(a, V::new(0., 0.635, wide * 0.5 + 0.058));
}

pub(super) fn boiler(a: &mut Assembly) {
    let y = &mut a.body;
    y.turn(
        V::ZERO,
        V::Y,
        24,
        &[
            (0.176, 0.797, IRON),
            (0.28, 0.797, IRON),
            (0.31, 0.734, STEEL),
            (0.92, 0.734, IRON),
            (0.96, 0.72, OXIDE),
            (1., 0.713, COPPER),
            (2.26, 0.713, TEAL),
            (2.37, 0.628, BAND),
            (2.47, 0.403, COPPER),
            (2.51, 0.31, BRASS),
            (2.51, 0., DARK),
        ],
    );
    for h in [0.91, 1.16, 2.17] {
        y.turn(
            V::Y * h,
            V::Y,
            24,
            &[
                (-0.063, 0.70, IRON),
                (-0.057, 0.739, BAND),
                (-0.039, 0.746, COPPER),
                (0.041, 0.746, BAND),
                (0.062, 0.74, COPPER),
                (0.062, 0.697, OXIDE),
            ],
        );
        for j in 0..12 {
            let q = Quat::from_rotation_y(TAU * j as f32 / 12.);
            let d = q * V::Z;
            y.disc(V::Y * h + d * 0.748, d, 0.028, 0.026, BRASS);
        }
    }
    flue(y, V::Y * 2.5, 0.429, 0.219);
    for h in [1.07, 2.17] {
        y.disc(V::new(-0.46, h, 0.646), V::Z, 0.086, 0.305, BRASS);
    }
    y.rod(
        V::new(-0.46, 1.08, 0.763),
        V::new(-0.46, 2.17, 0.763),
        0.043,
        DARK,
    );
    y.rod(
        V::new(-0.46, 1.13, 0.77),
        V::new(-0.46, 1.74, 0.77),
        0.047,
        0x7eb3ab,
    );
    valve(y, V::new(0.413, 1.44, 0.814));
    gauge(a, V::new(0.034, 1.79, 0.836));
    firebox(a, V::new(0., 0.746, 0.789));
}

pub(super) fn crusher(a: &mut Assembly) {
    let y = &mut a.body;
    casing(y, 1.54, 1.34, 0.58);
    y.slab(V::new(0., 1.01, -0.071), V::new(1.27, 0.87, 1.07), DEEP);
    for x in [-0.661, 0.661] {
        y.slab(V::new(x, 1.02, -0.052), V::new(0.109, 0.91, 1.192), TEAL);
        for j in 0..3 {
            y.disc(
                V::new(x, 0.764 + j as f32 * 0.264, 0.557),
                V::Z,
                0.038,
                0.036,
                BRASS,
            );
        }
    }
    // Flared open feed hopper with an inset throat and visible jaws.
    let center = V::new(0., 1.41, -0.123);
    for j in 0..4 {
        let q = Quat::from_rotation_y(TAU * j as f32 / 4.);
        let corner = |x, y, z| center + q * V::new(x, y, z);
        y.face(
            corner(-0.395, 0., 0.395),
            corner(0.395, 0., 0.395),
            corner(0.664, 0.641, 0.664),
            corner(-0.664, 0.641, 0.664),
            TEAL,
        );
        y.face(
            corner(0.35, 0., 0.35),
            corner(-0.35, 0., 0.35),
            corner(-0.609, 0.641, 0.609),
            corner(0.609, 0.641, 0.609),
            DEEP,
        );
        y.box_q(corner(0., 0.65, 0.648), V::new(1.39, 0.099, 0.098), q, LIP);
        y.box_q(
            corner(0., 0.612, 0.694),
            V::new(1.28, 0.039, 0.025),
            q,
            STEEL,
        );
    }
    y.slab(center + V::Y * 0.042, V::new(0.77, 0.041, 0.77), DARK);
    let mut jaw = Shape::default();
    for i in -2..=2 {
        y.slab(
            center + V::new(i as f32 * 0.134, 0.13, -0.217),
            V::new(0.108, 0.15, 0.267),
            STEEL,
        );
        jaw.slab(
            center + V::new(i as f32 * 0.134, 0.14, 0.218),
            V::new(0.108, 0.19, 0.25),
            EDGE,
        );
    }
    a.moving.push((Motion::Stroke(V::NEG_Z * 0.15, 2.), jaw));
    let hub = V::new(-0.098, 0.994, 0.723);
    y.disc(hub - V::Z * 0.14, V::Z, 0.138, 0.309, IRON);
    let mut flywheel = Shape::default();
    wheel(&mut flywheel, hub, 0.493, LIP);
    a.moving.push((Motion::Spin(hub, V::Z, -0.74), flywheel));
    // Louvered exhaust on the opposite face to the flywheel.
    y.slab(V::new(0., 0.94, -0.677), V::new(0.64, 0.44, 0.17), IRON);
    y.slab(V::new(0., 0.94, -0.77), V::new(0.56, 0.35, 0.03), DARK);
    for row in -2..=2 {
        y.slab(
            V::new(0., 0.94 + row as f32 * 0.068, -0.802),
            V::new(0.55, 0.028, 0.056),
            COPPER,
        );
    }
    y.disc(V::new(0.533, 0.95, 0.589), V::Y, 0.103, 0.66, COPPER);
    gauge(a, V::new(0.513, 1.34, 0.717));
}

pub(super) fn press(a: &mut Assembly, kind: StationKind) {
    let hammer = kind == ForgeHammer;
    let top = if hammer { 2.32 } else { 1.91 };
    let y = &mut a.body;
    casing(y, 1.47, 1.27, 0.578);
    for x in [-0.613, 0.613] {
        y.slab(
            V::new(x, (top + 0.5) * 0.5, -0.221),
            V::new(0.236, top - 0.5, 0.694),
            TEAL,
        );
        y.slab(
            V::new(x, (top + 0.5) * 0.5, 0.149),
            V::new(0.17, top - 0.5, 0.05),
            LIP,
        );
        for h in [0.679, top - 0.19] {
            y.disc(V::new(x, h, 0.196), V::Z, 0.06, 0.054, STEEL);
        }
    }
    y.slab(
        V::new(0., top - 0.103, 0.),
        V::new(1.596, 0.303, 1.148),
        TEAL,
    );
    y.slab(
        V::new(0., top - 0.259, 0.),
        V::new(1.422, 0.062, 1.071),
        IRON,
    );
    let mut head = Shape::default();
    if hammer {
        y.slab(V::Y * 0.718, V::new(0.59, 0.251, 0.741), IRON);
        y.slab(V::Y * 0.874, V::new(0.823, 0.074, 0.675), STEEL);
        y.turn(
            V::Y * top,
            V::Y,
            20,
            &[
                (0., 0.388, IRON),
                (0.134, 0.388, COPPER),
                (0.165, 0.331, BAND),
                (0.426, 0.331, TEAL),
                (0.46, 0.354, BRASS),
                (0.525, 0.354, IRON),
                (0.525, 0., STEEL),
            ],
        );
        let origin = V::Y * 1.621;
        head.disc(V::Y * 2.023, V::Y, 0.163, 0.91, STEEL);
        head.slab(origin, V::new(0.636, 0.348, 0.68), IRON);
        head.slab(origin - V::Y * 0.18, V::new(0.558, 0.081, 0.593), EDGE);
        head.slab(origin + V::Z * 0.343, V::new(0.49, 0.091, 0.023), BRASS);
        a.moving.push((Motion::Press(-V::Y * 0.49), head));
    } else {
        for x in [-0.26, 0.26] {
            y.disc(V::new(x, 0.782, 0.032), V::Z, 0.177, 1.06, STEEL);
            y.disc(V::new(x, 0.782, 0.594), V::Z, 0.104, 0.083, IRON);
        }
        y.slab(V::new(0., 0.989, 0.091), V::new(0.924, 0.046, 1.062), EDGE);
        head.slab(V::Y * 1.47, V::new(0.389, 0.511, 0.721), STEEL);
        head.slab(V::Y * 1.213, V::new(0.114, 0.11, 0.818), IRON);
        a.moving.push((Motion::Stroke(-V::Y * 0.143, 0.4), head));
    }
    gauge(a, V::new(0.338, top - 0.114, 0.671));
}

pub(super) fn turbine(a: &mut Assembly) {
    let y = &mut a.body;
    casing(y, 1.572, 1.29, 0.51);
    let p = V::new(0., 1.244, 0.572);
    y.turn(
        p,
        V::Z,
        24,
        &[
            (-1.31, 0., IRON),
            (-1.31, 0.412, IRON),
            (-1.16, 0.573, TEAL),
            (-0.483, 0.573, DEEP),
            (-0.327, 0.738, TEAL),
            (-0.136, 0.796, LIP),
            (0.043, 0.796, TEAL),
            (0.068, 0.76, STEEL),
            (0.068, 0.637, IRON),
            (0.041, 0.607, BAND),
            (-0.133, 0.607, DARK),
            (-0.133, 0., DARK),
        ],
    );
    for z in [-0.52, -0.314, -0.111] {
        y.disc(V::new(0., p.y, z), V::Z, 0.631, 0.084, LIP);
    }
    let mut rotor = Shape::default();
    for i in 0..14 {
        let q = Quat::from_rotation_z(TAU * i as f32 / 14.);
        rotor.box_q(
            p + q * V::Y * 0.364,
            V::new(0.124, 0.405, 0.055),
            q * Quat::from_rotation_z(0.32),
            if i == 0 { BRASS } else { STEEL },
        );
        let d = q * V::Y;
        y.disc(p + d * 0.709 + V::Z * 0.072, V::Z, 0.031, 0.022, EDGE);
    }
    rotor.disc(p, V::Z, 0.211, 0.212, IRON);
    rotor.disc(p + V::Z * 0.109, V::Z, 0.141, 0.04, COPPER);
    a.moving.push((Motion::Spin(p, V::Z, 1.24), rotor));
    gauge(a, V::new(0.626, 0.581, 0.721));
}
