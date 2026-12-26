//! Scenery for the fixed yard. The entire walkable area is inside the first ring.
//! Every surface is baked into the same static vertex buffer as the yard.
use crate::yard::Yard;
use bevy::prelude::*;
use std::f32::consts::TAU;

struct Scatter(u32);

impl Scatter {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.0
    }

    fn signed(&mut self) -> f32 {
        2. * self.unit() - 1.
    }
}

fn radial(angle: f32) -> Vec3 {
    Vec3::new(angle.cos(), 0., angle.sin())
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    let channel = |shift: u32| {
        let l = ((a >> shift) & 255) as f32;
        let r = ((b >> shift) & 255) as f32;
        ((l + (r - l) * t) as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

pub fn backdrop(y: &mut Yard) {
    let mut rng = Scatter(0x535f52);
    range(y, &mut rng, true);
    range(y, &mut rng, false);
    uplands(y, &mut rng);
}

// Broad spurs run all the way down the slope. The smaller ridges fade into the
// scree at their feet. A lower saddle opens on the axis of the timing lane.
fn range(y: &mut Yard, rng: &mut Scatter, distant: bool) {
    let peaks = [
        46., 54., 63., 52., 75., 88., 72., 62., 49., 51., 68., 63., 57., 70., 78., 56., 53., 61.,
        90., 55., 53., 68., 63., 57., 38., 45., 55., 77., 79., 57., 62., 51., 64., 46., 90., 69.,
    ];
    let (n, rows) = if distant { (180, 3) } else { (288, 8) };
    let mut last = vec![Vec3::ZERO; n];
    let mut next = last.clone();
    for row in 0..=rows {
        for (i, vertex) in next.iter_mut().enumerate() {
            let a = i as f32 * TAU / n as f32 + if distant { 0.57 } else { 0. };
            let u = i as f32 * peaks.len() as f32 / n as f32;
            let k = u as usize;
            let h = peaks[k] + u.fract() * (peaks[(k + 1) % peaks.len()] - peaks[k]);
            let t = row as f32 / rows as f32;
            let spur = (a * 18. + 4. * t).sin() + 0.57 * (a * 49. + t * 2.).cos();
            let ridge = 114. + t * 90. + 5. * spur + 3. * rng.signed();
            let flank = (a * 9. + 2. * t).cos() * 6. + spur * 5. + 3.7 * rng.signed();
            let mut height = -5. + t * h + t.sqrt() * flank;
            if distant {
                height += t * 13.;
            }
            let theta = a + rng.signed() * 0.19 * TAU / n as f32;
            *vertex = (radial(theta) * ridge + Vec3::Y * height) * if distant { 1.58 } else { 1. };
        }
        if row > 0 {
            for i in 0..n {
                let j = (i + 1) % n;
                let (a, b, c, d) = (last[i], last[j], next[i], next[j]);
                // Break the regular grid diagonals to avoid a repeating cliff texture.
                if rng.unit() < 0.5 {
                    cliff(y, a, b, c, distant);
                    cliff(y, c, b, d, distant);
                } else {
                    cliff(y, a, b, d, distant);
                    cliff(y, a, d, c, distant);
                }
            }
        }
        std::mem::swap(&mut last, &mut next);
    }
}

fn cliff(y: &mut Yard, a: Vec3, b: Vec3, c: Vec3, distant: bool) {
    let normal = (b - a).cross(c - a).normalize_or_zero();
    let height = (a.y + b.y + c.y) / (3. * if distant { 1.58 } else { 1. });
    let exposure = normal.dot(Vec3::new(-0.36, 0.53, 0.73)).clamp(0., 1.);
    let face = mix(0x465763, 0x989691, exposure);
    // Steep planes retain exposed slate even near the summit.
    let snow = (height - 73. + normal.y * 20.).clamp(0., 7.) / 7.;
    let rock = mix(0x344c4e, face, (height - 14.) / 25.);
    let ice = mix(0x96afc6, 0xe4e2dc, exposure);
    let surface = mix(rock, ice, snow);
    let color = if distant {
        mix(surface, 0x96a8b8, 0.38)
    } else {
        surface
    };
    y.tri(a, b, c, color);
}

fn uplands(y: &mut Yard, rng: &mut Scatter) {
    const N: usize = 100;
    let mut inside = [Vec3::NEG_Y; N];
    for (row, (radius, rise, density)) in [
        (17., 0., 0.),
        (25., 2.7, 0.14),
        (34., 6., 0.29),
        (47., 9., 0.38),
        (62., 13., 0.47),
        (82., 18., 0.54),
        (103., 20., 0.52),
        (127., 24., 0.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut outside = [Vec3::ZERO; N];
        for (i, p) in outside.iter_mut().enumerate() {
            let a = TAU * (i as f32 + rng.signed() * 0.28) / N as f32;
            let slope = 0.58
                + 0.31 * (4. * a - radius * 0.038).cos()
                + 0.18 * (a * 7. + 0.3).sin()
                + 0.08 * (a * 15. + radius * 0.1).cos();
            let h = (slope + rng.signed() * 0.075) * rise - 0.55;
            *p = radial(a) * (radius * (1. + 0.05 * rng.signed())) + Vec3::Y * h;
        }
        for i in 0..N {
            let j = (i + 1) % N;
            let (a, b, c, d) = (inside[i], inside[j], outside[i], outside[j]);
            if row == 0 {
                y.tri(a, d, c, 0x847e6a);
                continue;
            }
            let meadow = (c.x * 0.21 + c.z * 0.16).cos() + (c.z * 0.3).sin();
            let grove = meadow * 0.28 + (c.x * 0.4 - c.z * 0.36).sin() * 0.24;
            let grass = mix(0x666e52, 0xa69870, 0.4 - grove);
            let forest = mix(0x394b42, 0x6c7867, 0.32 - grove);
            let color = mix(grass, forest, (radius - 25.) / 55. + 0.4 * grove);
            y.tri(a, b, c, color);
            y.tri(c, b, d, mix(color, 0x48514a, rng.unit() * 0.17));
            let clearing = c.x > 0. && c.z.abs() < 0.22 * c.x && radius < 50.;
            if !clearing && rng.unit() < density * (1. + grove) {
                // Barycentric bases stay seated on the same face as their neighbors.
                fir(y, c, radius, rng);
                if rng.unit() < 0.69 {
                    let edge = c.lerp(d, 0.48 + rng.unit() * 0.38);
                    fir(y, edge.lerp(b, 0.18 + rng.unit() * 0.45), radius, rng);
                }
            } else if row < 4 && rng.unit() < 0.22 {
                let size = 0.36 + 1.36 * rng.unit();
                rock(y, c, size, rng);
                rock(y, c.lerp(d, 0.63), size * 0.4, rng);
            }
        }
        inside = outside;
    }
}

// Shallow relief is sufficient for trees seen from inside the restricted yard.
// Uneven boughs on either side of a center ridge create an irregular silhouette.
fn fir(y: &mut Yard, foot: Vec3, distance: f32, rng: &mut Scatter) {
    let across = Vec3::new(-foot.z, 0., foot.x).normalize();
    let front = across.cross(Vec3::Y);
    let tall = (3.7 + rng.unit() * 7.1) * if distance < 30. { 0.71 } else { 1. };
    let width = tall * (0.08 + rng.unit() * 0.08);
    let trunk = across * (tall * 0.011);
    let lean = across * (rng.signed() * tall * 0.041);
    let axis = Vec3::Y * tall + lean;
    let base = 0.12 + 0.19 * rng.unit();
    let cap = foot + axis * (base + 0.18);
    let root = foot - Vec3::Y * 0.28;
    y.tri(root - trunk, root + trunk, cap - trunk, 0x483f35);
    y.tri(cap - trunk, root + trunk, cap + trunk, 0x554738);
    let dark = mix(0x112323, 0x263329, rng.unit());
    let light = mix(0x35514a, 0x616c48, rng.unit());
    let tiers = if distance > 75. { 5 } else { 8 };
    for side in [-1., 1.] {
        let mut prev = foot + axis * base;
        let mut spine = prev;
        for i in 0..tiers {
            // Keep a common center seam. Vary the branch lengths and droop.
            let t = i as f32 / tiers as f32;
            let level = base + t * (1. - base);
            let center = foot + axis * level;
            let span = (1. - t).powf(0.71) * width;
            let tip = center
                + across * (side * span * (0.77 + 0.32 * rng.unit()))
                + Vec3::Y * (tall * (rng.signed() * 0.025 - 0.004));
            let crotch = center
                + across * (side * span * (0.30 + rng.unit() * 0.28))
                + Vec3::Y * (tall * 0.057);
            let ridge = center + front * span * 0.36 + Vec3::Y * (tall * 0.073);
            let lit = 0.25 + t * 0.22 + side * 0.13 + 0.3 * rng.unit();
            let mut face = |a, b, c, shade| {
                let color = mix(dark, light, shade);
                if side > 0. {
                    y.tri(a, b, c, color);
                } else {
                    y.tri(a, c, b, color);
                }
            };
            if i > 0 {
                face(spine, prev, tip, lit * 0.3);
            }
            face(spine, tip, ridge, lit);
            face(ridge, tip, crotch, lit * 1.12);
            prev = crotch;
            spine = ridge;
        }
        let apex = foot + axis;
        if side > 0. {
            y.tri(spine, prev, apex, light);
        } else {
            y.tri(spine, apex, prev, light);
        }
    }
}

fn rock(y: &mut Yard, foot: Vec3, size: f32, rng: &mut Scatter) {
    let mut lower = [Vec3::ZERO; 6];
    let mut upper = [Vec3::ZERO; 6];
    for i in 0..6 {
        let v = radial(i as f32 * TAU / 6.) * size;
        lower[i] = foot + v - Vec3::Y * size * 0.35;
        upper[i] =
            foot + v * (0.53 + 0.3 * rng.unit()) + Vec3::Y * size * (0.28 + rng.unit() * 0.5);
    }
    for i in 0..6 {
        let j = (i + 1) % 6;
        y.tri(lower[j], lower[i], upper[j], 0x514f45);
        y.tri(upper[j], lower[i], upper[i], 0x6e6b60);
        y.tri(upper[j], upper[i], foot + Vec3::Y * size * 0.62, 0x8d8776);
    }
}
