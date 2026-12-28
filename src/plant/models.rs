//! Complete station silhouettes, in metres around a local foot point.
mod conveyor;
mod foundry;
mod industry;
mod utilities;
mod workshop;
use super::{Activity, geometry::*, size};
use bevy::prelude::*;
use solfall_sim::{
    HZ,
    StationKind::{self, *},
};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub(super) enum Motion {
    Fixed,
    Spin(V, V, f32),
    Stroke(V, f32),
    Press(V),
    Gauge(V),
    Embers,
    Sample(usize),
}

impl Motion {
    pub fn offset(self, status: Activity) -> Transform {
        // Derive the phase from paid machine work. A stalled or paused
        // station freezes exactly where its motion stopped.
        let seconds = (status.ticks % (100 * HZ as u64)) as f32 / HZ as f32;
        let pivot = |p: V, q: Quat| Transform::from_translation(p - q * p).with_rotation(q);
        match self {
            Self::Fixed => Transform::IDENTITY,
            Self::Spin(p, axis, rate) => {
                pivot(p, Quat::from_axis_angle(axis, TAU * seconds * rate))
            }
            Self::Stroke(delta, rate) => {
                Transform::from_translation(delta * (0.5 - 0.5 * (TAU * rate * seconds).cos()))
            }
            Self::Press(delta) => {
                let t = (seconds * 1.25).fract();
                // Fast strike, short dwell, slower return under steam.
                let depth = if t < 0.32 {
                    (t / 0.32).powi(2)
                } else {
                    1. - ((t - 0.4).max(0.) / 0.6).sqrt()
                };
                Transform::from_translation(delta * depth)
            }
            Self::Gauge(p) => pivot(
                p,
                Quat::from_rotation_z(1.85 - 3.7 * status.fraction.clamp(0., 1.)),
            ),
            Self::Embers => {
                Transform::from_translation(V::Z * if status.running { 0.009 } else { -0.033 })
            }
            Self::Sample(i) => {
                Transform::from_translation(V::Y * if status.samples[i] { 0. } else { -0.34 })
            }
        }
    }
}

#[derive(Default)]
struct Assembly {
    body: Shape,
    moving: Vec<(Motion, Shape)>,
}

pub(super) fn build(kind: StationKind) -> Vec<(Motion, Shape)> {
    let mut assembly = Assembly::default();
    if !kind.is_bench() && !matches!(kind, ResearchBench | Crate | BeltPost) {
        let s = size(kind);
        let y = &mut assembly.body;
        y.slab(V::Y * 0.056, V::new(s.x, 0.112, s.z), DARK);
        y.slab(V::Y * 0.132, V::new(s.x - 0.04, 0.066, s.z - 0.04), IRON);
        y.slab(V::Y * 0.173, V::new(s.x - 0.11, 0.021, s.z - 0.11), STEEL);
        for x in [-1., 1.] {
            for z in [-1., 1.] {
                let p = V::new(x * (s.x * 0.5 - 0.13), 0.196, z * (s.z * 0.5 - 0.13));
                y.disc(p, V::Y, 0.046, 0.025, DARK);
                y.disc(p + V::Y * 0.018, V::Y, 0.032, 0.027, EDGE);
            }
        }
    }
    match kind {
        Workbench | MechanicalBench | EngineeringBench | ResearchBench => {
            workshop::bench(&mut assembly, kind)
        }
        Hearth | FirebrickFurnace => foundry::kiln(&mut assembly, kind),
        Boiler => foundry::boiler(&mut assembly),
        ForgeHammer | Bender => foundry::press(&mut assembly, kind),
        Crusher => foundry::crusher(&mut assembly),
        Wiremill => workshop::wiremill(&mut assembly),
        Turbine => foundry::turbine(&mut assembly),
        Drill => workshop::drill(&mut assembly),
        Assembler => workshop::assembler(&mut assembly),
        Intake => workshop::intake(&mut assembly),
        Crate => workshop::storage(&mut assembly.body),
        BeltPost => industry::post(&mut assembly.body),
        IndustrialCrate => industry::container(&mut assembly.body),
        ElectricFurnace => industry::electric(&mut assembly),
        Splitter | Merger => workshop::junction(&mut assembly, kind),
    }
    conveyor::add(&mut assembly.body, kind);
    utilities::add(&mut assembly.body, kind);
    let mut parts = vec![(Motion::Fixed, assembly.body)];
    parts.extend(assembly.moving);
    parts
}

fn casing(y: &mut Shape, w: f32, d: f32, top: f32) {
    let bottom = 0.18;
    y.slab(
        V::Y * (bottom + top) * 0.5,
        V::new(w, top - bottom, d),
        TEAL,
    );
    for h in [bottom + 0.05, top - 0.04] {
        y.slab(V::Y * h, V::new(w + 0.068, 0.092, d + 0.068), DEEP);
        y.slab(V::Y * (h + 0.048), V::new(w + 0.037, 0.017, d + 0.037), LIP);
    }
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            y.slab(
                V::new(x * w * 0.488, (bottom + top) * 0.5, z * d * 0.488),
                V::new(0.072, top - bottom, 0.072),
                IRON,
            );
        }
    }
    if top > 0.48 {
        let p = V::new(0., (bottom + top) * 0.5, d * 0.5);
        y.slab(p, V::new(w * 0.55, 0.18, 0.04), DEEP);
        for i in -2..=2 {
            y.slab(
                p + V::new(0., i as f32 * 0.033, 0.022),
                V::new(w * 0.49, 0.016, 0.022),
                LIP,
            );
        }
        for x in [-1., 1.] {
            y.disc(
                p + V::new(x * w * 0.36, 0., 0.009),
                V::Z,
                0.032,
                0.024,
                BRASS,
            );
        }
    }
}

fn gauge(a: &mut Assembly, p: V) {
    let y = &mut a.body;
    y.turn(
        p,
        V::Z,
        24,
        &[
            (-0.15, 0., IRON),
            (-0.15, 0.082, IRON),
            (-0.08, 0.082, IRON),
            (-0.08, 0.142, DARK),
            (-0.015, 0.142, IRON),
            (0.006, 0.132, BRASS),
            (0.006, 0.117, BAND),
            (0., 0.117, DARK),
            (0., 0., IVORY),
        ],
    );
    for i in -8i32..=8 {
        let q = Quat::from_rotation_z(i as f32 * 0.243);
        let length = if i % 4 == 0 { 0.029 } else { 0.016 };
        y.box_q(
            p + q * V::new(0., 0.105 - length * 0.5, 0.002),
            V::new(0.006, length, 0.003),
            q,
            if i < -5 { RED } else { DARK },
        );
    }
    let mut needle = Shape::default();
    needle.slab(
        p + V::new(0., 0.035, 0.005),
        V::new(0.011, 0.12, 0.004),
        RED,
    );
    needle.disc(p + V::Z * 0.01, V::Z, 0.016, 0.012, DARK);
    a.moving.push((Motion::Gauge(p), needle));
}

fn wheel(y: &mut Shape, p: V, r: f32, style: u32) {
    y.turn(
        p,
        V::Z,
        24,
        &[
            (-0.06, r * 0.85, IRON),
            (-0.06, r * 0.97, IRON),
            (-0.04, r, STEEL),
            (0.047, r, style),
            (0.062, r * 0.96, EDGE),
            (0.062, r * 0.85, style),
            (-0.06, r * 0.85, DARK),
        ],
    );
    for i in 0..6 {
        let q = Quat::from_rotation_z(i as f32 * TAU / 6.);
        y.box_q(
            p + q * V::Y * (0.53 * r),
            V::new(0.135 * r, 0.73 * r, 0.075),
            q,
            style,
        );
    }
    y.disc(p, V::Z, r * 0.27, 0.16, IRON);
    y.disc(p + V::Z * 0.079, V::Z, r * 0.16, 0.044, BRASS);
    y.disc(
        p + V::new(0., r * 0.905, 0.063),
        V::Z,
        r * 0.047,
        0.012,
        IVORY,
    );
}

fn valve(y: &mut Shape, p: V) {
    y.disc(p - V::Z * 0.126, V::Z, 0.045, 0.25, BRASS);
    y.turn(
        p,
        V::Z,
        16,
        &[
            (-0.018, 0.116, RED),
            (-0.018, 0.141, RED),
            (0.018, 0.141, RED),
            (0.018, 0.116, RED),
            (-0.018, 0.116, RED),
        ],
    );
    for i in 0..3 {
        let q = Quat::from_rotation_z(i as f32 * TAU / 3.);
        y.box_q(p + q * V::Y * 0.06, V::new(0.026, 0.139, 0.026), q, RED);
    }
    y.disc(p, V::Z, 0.03, 0.06, EDGE);
}

fn flue(y: &mut Shape, p: V, h: f32, r: f32) {
    y.turn(
        p,
        V::Y,
        16,
        &[
            (0., r * 1.25, IRON),
            (0.08, r * 1.25, IRON),
            (0.1, r, BAND),
            (h - 0.095, r, DARK),
            (h - 0.08, r * 1.16, STEEL),
            (h, r * 1.16, IRON),
            (h, r * 0.83, STEEL),
            (h - 0.10, r * 0.83, DARK),
            (h - 0.10, 0., DARK),
        ],
    );
}

fn firebox(a: &mut Assembly, p: V) {
    let y = &mut a.body;
    y.slab(p - V::Z * 0.055, V::new(0.75, 0.42, 0.10), IRON);
    y.slab(p, V::new(0.62, 0.32, 0.014), DARK);
    for i in -3..=3 {
        y.slab(
            p + V::new(0.079 * i as f32, 0., 0.039),
            V::new(0.025, 0.34, 0.03),
            IRON,
        );
    }
    for dy in [-0.18, 0.18] {
        y.slab(p + V::new(0., dy, 0.038), V::new(0.71, 0.041, 0.055), STEEL);
    }
    let mut fire = Shape::default();
    fire.slab(p + V::Z * 0.004, V::new(0.57, 0.257, 0.006), 0xd3411a);
    fire.slab(
        p + V::new(0., -0.06, 0.01),
        V::new(0.54, 0.105, 0.006),
        FIRE,
    );
    a.moving.push((Motion::Embers, fire));
}
