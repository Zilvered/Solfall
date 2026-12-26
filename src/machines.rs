//! Fixed silhouettes for the scale walk. These shapes have no production state.
use crate::yard::Yard;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

const IRON: u32 = 0x313c45;
const STEEL: u32 = 0x6c7478;
const EDGE: u32 = 0xa9ada9;
const SHADE: u32 = 0x17242c;
const TEAL: u32 = 0x386c69;
const LIP: u32 = 0x609088;
const DEEP: u32 = 0x244648;
const COPPER: u32 = 0xbb704d;
const BAND: u32 = 0x965336;
const OXIDE: u32 = 0x713e31;
const BRASS: u32 = 0xc6a16a;
const RED: u32 = 0xb0392d;
const SAFETY: u32 = 0xffb954;

pub fn machines(y: &mut Yard) {
    let boiler = Vec3::new(-2., 0., -2.);
    let crusher = Vec3::new(2., 0., -2.);
    plinth(y, boiler);
    plinth(y, crusher);
    steam_boiler(y, boiler);
    jaw_crusher(y, crusher);
}

fn plinth(y: &mut Yard, base: Vec3) {
    for (height, span, thickness, color) in [
        (0.03, 1.99, 0.06, SHADE),
        (0.13, 1.95, 0.14, STEEL),
        (0.23, 1.99, 0.06, IRON),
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
            y.cylinder(p, 0.092, 0.027, Quat::IDENTITY, SHADE);
            y.cylinder(p + Vec3::Y * 0.03, 0.054, 0.055, Quat::IDENTITY, EDGE);
        }
    }
}

// The dial has a 25 cm face. The tick marks and contrasting pointer make the
// reading test independent of fonts, textures or any running simulation.
fn dial(y: &mut Yard, center: Vec3) {
    let facing = Quat::from_rotation_z(-FRAC_PI_2);
    for (x, radius, thickness, color) in [
        (-0.105, 0.076, 0.15, STEEL),
        (-0.038, 0.155, 0.075, IRON),
        (-0.007, 0.142, 0.030, BRASS),
        (0.004, 0.125, 0.012, 0xffedc5),
    ] {
        y.cylinder(center + Vec3::X * x, radius, thickness, facing, color);
    }
    for i in -6_i32..=6 {
        let q = Quat::from_rotation_x(i as f32 * 0.38);
        let size = if i % 2 == 0 { 0.026 } else { 0.014 };
        y.oriented(
            center + Vec3::X * 0.011 + q * Vec3::Y * 0.098,
            Vec3::new(0.004, size, 0.008),
            q,
            if i <= -5 { RED } else { IRON },
        );
    }
    let needle = Quat::from_rotation_x(-0.8);
    y.oriented(
        center + Vec3::X * 0.015 + needle * Vec3::Y * 0.031,
        Vec3::new(0.005, 0.123, 0.011),
        needle,
        SHADE,
    );
    y.cylinder(center + Vec3::X * 0.018, 0.016, 0.010, facing, IRON);
}

// A polygonal rim with a genuine opening between the spokes.
fn wheel(y: &mut Yard, hub: Vec3, radius: f32, width: f32, rim: u32, spoke: u32) {
    let segments = 16;
    let angle = TAU / segments as f32;
    for i in 0..segments {
        let q = Quat::from_rotation_z(i as f32 * angle);
        y.oriented(
            hub + q * Vec3::Y * radius,
            Vec3::new(0.44 * radius, 0.18 * radius, width),
            q,
            rim,
        );
    }
    for i in 0..3 {
        y.oriented(
            hub,
            Vec3::new(radius * 0.14, radius * 1.95, width * 0.65),
            Quat::from_rotation_z(i as f32 * TAU / 6. + 0.20),
            spoke,
        );
    }
    let face = Quat::from_rotation_x(FRAC_PI_2);
    y.cylinder(hub, radius * 0.29, width * 1.4, face, rim);
    y.cylinder(
        hub + Vec3::Z * width * 0.7,
        radius * 0.16,
        width * 0.4,
        face,
        BRASS,
    );
}

fn steam_boiler(y: &mut Yard, base: Vec3) {
    // Rolled shell, riveted bands, stepped shoulder and a dark flue mouth.
    let stack = [
        (0.34, 0.88, 0.16, IRON),
        (0.43, 0.80, 0.08, OXIDE),
        (1.38, 0.76, 1.90, COPPER),
        (1.02, 0.78, 0.18, OXIDE),
        (1.03, 0.81, 0.13, BAND),
        (2.28, 0.78, 0.20, OXIDE),
        (2.30, 0.81, 0.14, BAND),
        (2.39, 0.73, 0.07, COPPER),
        (2.46, 0.62, 0.08, COPPER),
        (2.53, 0.49, 0.07, 0xcf8961),
        (2.59, 0.36, 0.07, OXIDE),
        (2.66, 0.29, 0.08, STEEL),
        (2.83, 0.22, 0.26, IRON),
        (2.96, 0.25, 0.08, STEEL),
        (2.997, 0.19, 0.009, SHADE),
    ];
    for (height, radius, thickness, color) in stack {
        y.cylinder(
            base + Vec3::Y * height,
            radius,
            thickness,
            Quat::IDENTITY,
            color,
        );
    }
    for i in 0..14 {
        let a = (i as f32 + 0.5) * TAU / 14.;
        let radial = Vec3::new(a.cos(), 0., a.sin());
        for level in [1.03, 2.30] {
            y.cylinder(
                base + Vec3::Y * level + radial * 0.79,
                0.037,
                0.07,
                Quat::from_rotation_arc(Vec3::Y, radial),
                BRASS,
            );
        }
    }
    let at = |x, h, z| base + Vec3::new(x, h, z);
    dial(y, at(0.977, 1.40, 0.));
    let outlet = Quat::from_rotation_z(-FRAC_PI_2);
    for (x, radius, depth, color) in [
        (0.81, 0.105, 0.15, OXIDE),
        (0.87, 0.096, 0.12, COPPER),
        (0.94, 0.154, 0.08, STEEL),
        (0.979, 0.115, 0.012, BRASS),
        (0.985, 0.082, 0.014, SHADE),
    ] {
        y.cylinder(at(x, 2.09, 0.), radius, depth, outlet, color);
    }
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
    // A heavy side valve faces the approach from the timing lane.
    let side = Quat::from_rotation_x(FRAC_PI_2);
    y.cylinder(at(0., 1.50, 0.81), 0.13, 0.18, side, IRON);
    y.cylinder(at(0., 1.50, 0.86), 0.068, 0.18, side, BRASS);
    wheel(y, at(0., 1.50, 0.928), 0.26, 0.075, RED, RED);
    y.box_at(at(0., 0.70, 0.766), Vec3::new(0.78, 0.46, 0.22), IRON);
    y.box_at(at(0., 0.70, 0.882), Vec3::new(0.68, 0.36, 0.03), SHADE);
    for i in -3..=3 {
        y.box_at(
            at(i as f32 * 0.086, 0.70, 0.905),
            Vec3::new(0.037, 0.35, 0.03),
            STEEL,
        );
    }
    // Bent insulated run with copper collars, rising from the lower plinth.
    let path = [
        at(-0.64, 0.33, 0.62),
        at(-0.64, 1.83, 0.62),
        at(-0.54, 1.93, 0.62),
        at(-0.32, 1.93, 0.62),
    ];
    for segment in path.windows(2) {
        y.beam(segment[0], segment[1], 0.069, IRON);
    }
    for h in [0.48, 1.03, 1.76] {
        y.cylinder(at(-0.64, h, 0.62), 0.092, 0.087, Quat::IDENTITY, BRASS);
    }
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
    y.box_at(at(0.25, 0.76, 0.), Vec3::new(1.12, 0.96, 1.20), DEEP);
    y.box_at(at(-0.34, 0.72, 0.), Vec3::new(0.10, 0.83, 1.08), SHADE);
    for side in [-1., 1.] {
        let z = side * 0.61;
        y.box_at(at(-0.41, 0.80, z), Vec3::new(0.69, 1.03, 0.20), TEAL);
        y.box_at(at(-0.39, 0.35, z), Vec3::new(0.91, 0.18, 0.32), DEEP);
        y.box_at(at(-0.39, 1.30, z), Vec3::new(0.80, 0.10, 0.26), LIP);
        y.box_at(at(0.63, 0.75, z), Vec3::new(0.33, 0.98, 0.16), TEAL);
        y.box_at(at(0.61, 0.33, z), Vec3::new(0.49, 0.14, 0.28), DEEP);
        for h in [0.59, 1.15] {
            y.cylinder(
                at(-0.76, h, z),
                0.052,
                0.044,
                Quat::from_rotation_z(FRAC_PI_2),
                EDGE,
            );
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
    // Horizontal toothed drum and comb visible between the bearing housings.
    y.cylinder(at(-0.49, 0.90, 0.), 0.206, 1.12, axle, SHADE);
    for i in -4..=4 {
        let z = i as f32 * 0.11;
        y.cylinder(at(-0.49, 0.90, z), 0.235, 0.091, axle, STEEL);
        y.box_at(at(-0.72, 0.90, z), Vec3::new(0.072, 0.088, 0.085), EDGE);
        y.oriented(
            at(-0.54, 0.603, z),
            Vec3::new(0.24, 0.085, 0.072),
            Quat::from_rotation_z(0.34),
            EDGE,
        );
    }
    y.box_at(at(-0.52, 0.531, 0.), Vec3::new(0.40, 0.11, 1.05), IRON);
    y.box_at(at(-0.51, 1.23, 0.), Vec3::new(0.42, 0.15, 1.13), TEAL);
    // Feed hopper, splayed walls and heavy rolled lip.
    y.box_at(at(-0.12, 1.34, 0.), Vec3::new(0.97, 0.11, 1.29), DEEP);
    y.box_at(at(-0.12, 1.406, 0.), Vec3::new(0.86, 0.03, 1.04), SHADE);
    for side in [-1., 1.] {
        y.oriented(
            at(-0.12 + side * 0.567, 1.662, 0.),
            Vec3::new(0.094, 0.68, 1.32),
            Quat::from_rotation_z(-side * 0.47),
            TEAL,
        );
        y.box_at(
            at(-0.12 + side * 0.707, 1.957, 0.),
            Vec3::new(0.12, 0.086, 1.57),
            LIP,
        );
        // Each cheek widens in steps to meet the sloping feed panels.
        for tier in 0..4 {
            let t = tier as f32;
            y.box_at(
                at(-0.12, 1.455 + t * 0.135, side * (0.61 + t * 0.027)),
                Vec3::new(1.11 + 0.136 * t, 0.155, 0.106),
                TEAL,
            );
        }
        y.box_at(
            at(-0.12, 1.957, side * 0.73),
            Vec3::new(1.30, 0.086, 0.11),
            LIP,
        );
        // A recessed seam under the rolled lip and exposed steel along the wear edge.
        y.box_at(
            at(-0.12, 1.904, side * 0.725),
            Vec3::new(1.30, 0.022, 0.065),
            DEEP,
        );
        y.box_at(
            at(-0.12, 1.988, side * 0.784),
            Vec3::new(1.30, 0.016, 0.011),
            EDGE,
        );
    }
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
