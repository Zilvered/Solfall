use super::*;

pub(super) fn bench(a: &mut Assembly, kind: StationKind) {
    let research = kind == ResearchBench;
    let y = &mut a.body;
    for x in [-0.781, 0.781] {
        for z in [-0.436, 0.436] {
            y.slab(V::new(x, 0.449, z), V::new(0.134, 0.898, 0.134), WOOD);
            y.slab(V::new(x, 0.064, z), V::new(0.159, 0.119, 0.159), IRON);
        }
        y.bar(
            V::new(x, 0.145, -0.433),
            V::new(x, 0.814, 0.431),
            0.065,
            OXIDE,
        );
    }
    y.slab(V::new(0., 0.18, -0.046), V::new(1.61, 0.051, 0.865), WOOD);
    y.slab(V::Y * 0.828, V::new(1.72, 0.094, 1.083), IRON);
    for i in -2..=2 {
        y.slab(
            V::new(0., 0.921, i as f32 * 0.238),
            V::new(1.85, 0.098, 0.232),
            if i % 2 == 0 { GRAIN } else { WOOD },
        );
    }
    for sign in [-1., 1.] {
        y.slab(
            V::new(0.391 * sign, 0.666, 0.166),
            V::new(0.689, 0.223, 0.616),
            DEEP,
        );
        y.slab(
            V::new(0.391 * sign, 0.666, 0.491),
            V::new(0.671, 0.199, 0.04),
            TEAL,
        );
        y.slab(
            V::new(0.391 * sign, 0.666, 0.536),
            V::new(0.232, 0.034, 0.059),
            BRASS,
        );
    }
    if research {
        y.slab(
            V::new(0.213, 1.264, -0.278),
            V::new(1.16, 0.579, 0.434),
            TEAL,
        );
        y.slab(
            V::new(0.213, 1.47, -0.271),
            V::new(1.218, 0.118, 0.466),
            DEEP,
        );
        for (i, color) in [0xd94838, 0x62c888].into_iter().enumerate() {
            let p = V::new(-0.659, 1., i as f32 * 0.431 - 0.16);
            y.disc(p, V::Y, 0.179, 0.056, IRON);
            y.disc(p + V::Y * 0.04, V::Y, 0.129, 0.039, BRASS);
            let mut vial = Shape::default();
            vial.disc(p + V::Y * 0.169, V::Y, 0.094, 0.238, color);
            vial.disc(p + V::Y * 0.296, V::Y, 0.101, 0.043, EDGE);
            a.moving.push((Motion::Sample(i), vial));
        }
        // Paper feed and chart stylus. The red line already on the scroll
        // is a baseline, leaving the actual reading to the research UI.
        y.slab(
            V::new(0.061, 0.98, 0.244),
            V::new(0.713, 0.014, 0.502),
            IVORY,
        );
        for z in [0.025, 0.454] {
            y.disc(V::new(0.061, 1.027, z), V::X, 0.06, 0.711, 0xdbc8a5);
        }
        y.slab(
            V::new(0.084, 0.989, 0.263),
            V::new(0.521, 0.005, 0.014),
            RED,
        );
        let mut arm = Shape::default();
        arm.rod(
            V::new(-0.198, 1.18, -0.146),
            V::new(-0.198, 0.999, 0.25),
            0.018,
            BRASS,
        );
        a.moving.push((Motion::Stroke(V::X * 0.50, 0.37), arm));
        gauge(a, V::new(0.248, 1.298, 0.018));
        gauge(a, V::new(0.613, 1.298, 0.018));
    } else if kind == EngineeringBench {
        super::industry::instruments(a);
    } else {
        y.slab(V::new(0., 1.317, -0.474), V::new(1.729, 0.689, 0.103), DEEP);
        for i in 0..6 {
            let x = -0.635 + 0.124 * i as f32;
            y.rod(
                V::new(x, 1.599, -0.369),
                V::new(x, 1.119 + 0.04 * (i % 3) as f32, -0.369),
                0.019,
                EDGE,
            );
            y.disc(
                V::new(x, 1.516, -0.369),
                V::Y,
                0.038,
                0.149,
                if i % 2 == 0 { GRAIN } else { RED },
            );
        }
        if kind == Workbench {
            // A hand mallet and a square laid across the bare timber.
            y.slab(V::new(0.26, 1., 0.14), V::new(0.74, 0.06, 0.065), GRAIN);
            y.slab(V::new(0.58, 1.05, 0.14), V::new(0.14, 0.16, 0.32), IRON);
            y.slab(V::new(-0.36, 0.99, 0.32), V::new(0.61, 0.03, 0.074), BRASS);
            y.slab(V::new(-0.62, 0.99, 0.10), V::new(0.09, 0.03, 0.44), BRASS);
            return;
        }
        super::industry::gears(y);
        // Bench vise with a lead screw and the exposed handle.
        let p = V::new(0.422, 1., 0.195);
        y.disc(p, V::Y, 0.207, 0.089, IRON);
        y.slab(p + V::Y * 0.104, V::new(0.489, 0.133, 0.211), TEAL);
        for x in [-0.159, 0.159] {
            y.slab(p + V::new(x, 0.209, 0.), V::new(0.098, 0.189, 0.226), TEAL);
            y.slab(p + V::new(x, 0.304, 0.), V::new(0.109, 0.051, 0.29), STEEL);
        }
        y.disc(p + V::new(0.309, 0.119, 0.), V::X, 0.039, 0.194, STEEL);
        y.rod(
            p + V::new(0.39, 0.24, 0.),
            p + V::new(0.39, -0.014, 0.),
            0.021,
            EDGE,
        );
        y.slab(
            V::new(-0.264, 0.981, 0.25),
            V::new(0.827, 0.019, 0.061),
            BRASS,
        );
    }
}

pub(super) fn wiremill(a: &mut Assembly) {
    let y = &mut a.body;
    casing(y, 1.65, 1.214, 0.591);
    y.slab(V::new(0., 0.98, -0.298), V::new(1.66, 0.863, 0.598), TEAL);
    y.slab(V::new(0., 1.407, -0.298), V::new(1.698, 0.094, 0.652), LIP);
    for (sign, r) in [(-1., 0.334), (1., 0.287)] {
        let p = V::new(0.46 * sign, 1.021, 0.337);
        y.disc(p - V::Z * 0.236, V::Z, 0.118, 0.502, IRON);
        let mut reel = Shape::default();
        for d in [-0.225, 0.225] {
            reel.disc(p + V::Z * d, V::Z, r, 0.052, DEEP);
        }
        reel.disc(p, V::Z, r * 0.794, 0.427, COPPER);
        for i in -3..=3 {
            reel.disc(p + V::Z * (i as f32 * 0.054), V::Z, r * 0.81, 0.018, BAND);
        }
        wheel(&mut reel, p + V::Z * 0.291, r, STEEL);
        a.moving.push((Motion::Spin(p, V::Z, -sign * 0.64), reel));
    }
    y.rod(
        V::new(-0.481, 1.283, 0.28),
        V::new(0.512, 1.256, 0.28),
        0.019,
        0xe48b4e,
    );
    y.slab(V::new(0., 1.247, 0.194), V::new(0.157, 0.122, 0.421), IRON);
    y.slab(
        V::new(-0.44, 1.458, 0.011),
        V::new(0.14, 0.122, 0.115),
        IRON,
    );
    gauge(a, V::new(-0.44, 1.502, 0.161));
}

pub(super) fn drill(a: &mut Assembly) {
    let y = &mut a.body;
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            let p = V::new(x * 0.672, 0.18, z * 0.672);
            let q = V::new(x * 0.39, 2.35, z * 0.39);
            y.bar(p, q, 0.136, TEAL);
            y.slab(p + V::Y * 0.109, V::new(0.255, 0.242, 0.255), IRON);
            if z < 0. {
                y.bar(p + V::Y * 0.286, q.with_z(-q.z), 0.069, STEEL);
            }
        }
    }
    y.disc(V::Y * 0.214, V::Y, 0.569, 0.059, IRON);
    y.disc(V::Y * 0.241, V::Y, 0.465, 0.028, DARK);
    y.slab(V::Y * 2.354, V::new(1.111, 0.19, 1.111), IRON);
    y.slab(V::Y * 2.669, V::new(0.834, 0.496, 0.834), TEAL);
    y.slab(V::Y * 2.913, V::new(0.921, 0.067, 0.921), LIP);
    let mut auger = Shape::default();
    auger.disc(V::Y * 1.244, V::Y, 0.137, 2.114, STEEL);
    let edge = |i: i32, r: f32| {
        let q = Quat::from_rotation_y(i as f32 * TAU / 12.);
        V::Y * (0.27 + i as f32 * 0.039) + q * V::X * r
    };
    for i in 0..48 {
        auger.face(
            edge(i, 0.131),
            edge(i, 0.369),
            edge(i + 1, 0.369),
            edge(i + 1, 0.131),
            IRON,
        );
        auger.face(
            edge(i, 0.371),
            edge(i, 0.371) + V::Y * 0.034,
            edge(i + 1, 0.371) + V::Y * 0.034,
            edge(i + 1, 0.371),
            BRASS,
        );
    }
    a.moving.push((Motion::Spin(V::ZERO, V::Y, -0.56), auger));
}

pub(super) fn assembler(a: &mut Assembly) {
    let y = &mut a.body;
    casing(y, 1.649, 1.33, 0.735);
    y.slab(V::Y * 0.753, V::new(1.265, 0.046, 0.922), STEEL);
    y.slab(V::Y * 0.809, V::new(0.82, 0.103, 0.496), DEEP);
    for x in [-0.721, 0.721] {
        y.slab(V::new(x, 1.29, -0.24), V::new(0.224, 1.184, 0.693), TEAL);
        for j in 0..7 {
            y.slab(
                V::new(x, 0.982 + j as f32 * 0.082, 0.124),
                V::new(0.175, 0.031, 0.051),
                LIP,
            );
        }
    }
    for z in [-0.338, 0.153] {
        y.disc(V::new(0., 1.736, z), V::X, 0.054, 1.609, EDGE);
    }
    y.slab(V::new(0., 1.909, -0.213), V::new(1.732, 0.194, 0.784), LIP);
    y.slab(V::new(0., 1.913, 0.189), V::new(1.018, 0.113, 0.039), IRON);
    let mut tool = Shape::default();
    tool.slab(
        V::new(-0.388, 1.602, -0.044),
        V::new(0.376, 0.349, 0.59),
        DEEP,
    );
    tool.disc(V::new(-0.388, 1.262, 0.), V::Y, 0.113, 0.344, COPPER);
    tool.disc(V::new(-0.388, 1.006, 0.), V::Y, 0.047, 0.179, STEEL);
    a.moving.push((Motion::Stroke(V::X * 0.776, 0.4), tool));
    gauge(a, V::new(0.69, 1.884, 0.298));
}

pub(super) fn intake(a: &mut Assembly) {
    let y = &mut a.body;
    casing(y, 1.327, 1.214, 0.412);
    let p = V::new(0.181, 0.848, 0.25);
    y.disc(p - V::Z * 0.291, V::Z, 0.449, 0.918, TEAL);
    y.disc(p + V::Z * 0.168, V::Z, 0.469, 0.065, LIP);
    y.disc(p + V::Z * 0.211, V::Z, 0.356, 0.041, IRON);
    y.disc(V::new(-0.51, 0.551, -0.242), V::Y, 0.153, 0.828, 0x327681);
    y.disc(V::new(-0.396, 0.929, -0.242), V::X, 0.132, 0.413, STEEL);
    for h in [0.321, 0.497, 0.826] {
        y.disc(V::new(-0.51, h, -0.242), V::Y, 0.183, 0.06, BRASS);
    }
    let mut spindle = Shape::default();
    wheel(&mut spindle, p + V::Z * 0.277, 0.253, 0x4c9da2);
    a.moving.push((Motion::Spin(p, V::Z, 0.36), spindle));
    gauge(a, V::new(-0.235, 1.123, 0.42));
}

pub(super) fn storage(y: &mut Shape) {
    y.slab(V::Y * 0.638, V::new(1.457, 1.184, 1.188), OXIDE);
    for s in [-1., 1.] {
        for i in 0..4 {
            y.slab(
                V::new(0., 0.215 + 0.27 * i as f32, 0.597 * s),
                V::new(1.449, 0.257, 0.049),
                if i % 2 == 0 { WOOD } else { GRAIN },
            );
            y.slab(
                V::new(0.738 * s, 0.215 + 0.27 * i as f32, 0.),
                V::new(0.066, 0.262, 1.197),
                WOOD,
            );
        }
        y.bar(
            V::new(-0.586, 0.159, s * 0.635),
            V::new(0.586, 1.094, s * 0.635),
            0.091,
            WOOD,
        );
        for x in [-0.613, 0.613] {
            y.slab(
                V::new(x, 0.648, s * 0.638),
                V::new(0.086, 1.235, 0.075),
                IRON,
            );
            for h in [0.211, 1.097] {
                y.disc(V::new(x, h, s * 0.675), V::Z, 0.024, 0.018, EDGE);
            }
        }
    }
    for h in [0.067, 1.211] {
        y.slab(V::Y * h, V::new(1.602, 0.134, 1.277), IRON);
    }
    for j in -2..=2 {
        y.slab(
            V::new(0., 1.278, j as f32 * 0.226),
            V::new(1.514, 0.044, 0.213),
            GRAIN,
        );
    }
    y.slab(V::new(0., 1.136, 0.656), V::new(0.19, 0.238, 0.045), BRASS);
}

pub(super) fn junction(a: &mut Assembly, kind: StationKind) {
    let y = &mut a.body;
    casing(y, 1.258, 1.258, 0.653);
    y.disc(V::Y * 0.687, V::Y, 0.61, 0.098, DARK);
    let sign = if kind == Splitter { 1. } else { -1. };
    for i in 0..4 {
        let q = Quat::from_rotation_y(i as f32 * TAU / 4.);
        let d = q * V::Z;
        let forward = if i == 0 { -sign } else { sign };
        y.box_q(
            d * 0.571 + V::Y * 0.692,
            V::new(0.479, 0.097, 0.444),
            q,
            IRON,
        );
        for s in [-1., 1.] {
            let tip = V::Y * 0.756 + d * (0.538 + forward * 0.096);
            let wing = V::Y * 0.756 + d * (0.538 - forward * 0.061) + q * V::X * 0.151 * s;
            y.bar(
                tip,
                wing,
                0.037,
                if kind == Splitter { BRASS } else { EDGE },
            );
        }
    }
    let mut gate = Shape::default();
    gate.disc(V::Y * 0.814, V::Y, 0.162, 0.163, TEAL);
    gate.slab(V::new(0., 0.946, 0.086), V::new(0.133, 0.121, 0.464), LIP);
    a.moving
        .push((Motion::Spin(V::ZERO, V::Y, sign * 5.), gate));
}
