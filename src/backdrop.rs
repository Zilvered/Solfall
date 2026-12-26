//! Static, non-colliding scenery for the calibration yard.
use crate::yard::Yard;
use bevy::prelude::*;
use std::f32::consts::TAU;

// Local sequence keeps the skyline and the holes between trees identical on reset.
struct Scatter(u32);

impl Scatter {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.0
    }
}

fn radial(angle: f32) -> Vec3 {
    Vec3::new(angle.cos(), 0., angle.sin())
}

// Looking outward from the pad, a..b is left to right and c..d is the upper edge.
fn band(y: &mut Yard, a: Vec3, b: Vec3, c: Vec3, d: Vec3, colors: [u32; 2]) {
    y.tri(a, b, c, colors[0]);
    y.tri(c, b, d, colors[1]);
}

pub fn backdrop(y: &mut Yard) {
    let mut rng = Scatter(0x44ae3d2f);
    mountains(y, &mut rng);
    foothills(y, &mut rng);
    let clouds = [
        (-2.7, 0.46, 0.8),
        (-1.85, 0.52, 1.0),
        (-1.13, 0.36, 0.72),
        (-0.78, 0.55, 0.52),
        (0.18, 0.38, 0.78),
        (0.62, 0.54, 1.0),
        (1.4, 0.46, 0.67),
        (2.3, 0.55, 0.95),
        (2.98, 0.36, 0.55),
    ];
    for (azimuth, slope, size) in clouds {
        cloud(y, azimuth, slope, size);
    }
}

fn mountains(y: &mut Yard, rng: &mut Scatter) {
    // Elevations at 15 degree intervals. The eastern saddle opens toward the
    // timing lane, while the two higher peaks frame the northern workshop.
    let heights = [
        46., 59., 85., 50., 63., 40., 51., 74., 48., 53., 78., 55., 46., 81., 68., 45., 56., 90.,
        54., 77., 59., 41., 61., 88.,
    ];
    let n = heights.len() * 4;
    let mut ridge = Vec::with_capacity(n);
    for i in 0..n {
        let j = i / 4;
        let rise = heights[(j + 1) % heights.len()] - heights[j];
        let elevation = heights[j] + rise * (i % 4) as f32 / 4. + rng.unit() * 10.;
        let axis = radial(TAU * i as f32 / n as f32);
        let summit = axis * (184. + rng.unit() * 17.) + Vec3::Y * elevation;
        // A broken snow line follows the crests. Alternate warm rock and cool scree.
        let cap = ((elevation - 50.) * (0.35 + rng.unit() * 0.4)).max(0.);
        let snow = summit - (axis * (0.34 + rng.unit() * 0.34) + Vec3::Y) * cap;
        let ankle = axis * (123. + rng.unit() * 23.) + Vec3::Y * (15. + rng.unit() * 12.);
        let base = axis * 92. - Vec3::Y * 5.;
        ridge.push((base, ankle, snow, summit));
    }
    for i in 0..n {
        let (a, c, e, g) = ridge[i];
        let (b, d, f, h) = ridge[(i + 1) % n];
        let colors = if h.y > g.y {
            [0x90acbf, 0x7796ac]
        } else {
            [0xb0c2cc, 0x98b0c5]
        };
        band(y, a, b, c, d, [0x64939a, 0x749ba5]);
        band(y, c, d, e, f, colors);
        if e != g {
            y.tri(e, f, g, 0xd5e8f3);
        }
        if f != h {
            y.tri(g, f, h, 0xfff8eb);
        }
    }
}

fn foothills(y: &mut Yard, rng: &mut Scatter) {
    const N: usize = 68;
    let mut inner = [Vec3::NEG_Y; N];
    // The first ring is beyond the corner of the pad. Plant trees at actual
    // ground vertices so their bases meet the sloping, triangulated terrain.
    for (radius, rise, colors, density) in [
        (17., 0., [0x93a951, 0xa0b760], 0.),
        (24., 3., [0xb3c96d, 0xa9bd62], 0.23),
        (38., 7., [0x90af61, 0x82a658], 0.48),
        (58., 13., [0x68966b, 0x729e69], 0.69),
        (84., 21., [0x58877d, 0x61927e], 0.79),
        (111., 26., [0x568389, 0x608e91], 0.),
    ] {
        let mut outer = [Vec3::ZERO; N];
        for (i, spot) in outer.iter_mut().enumerate() {
            let a = i as f32 * TAU / N as f32;
            let folds = 0.56 + 0.25 * (4. * a - radius * 0.048).cos() + 0.13 * (7. * a + 0.4).sin();
            let h = rise * (folds + 0.27 * rng.unit()) - 0.4;
            *spot = radial(a) * (radius + 2. * rng.unit()) + Vec3::Y * h;
            // A clearing on the sight line along the lane and a few irregular copses.
            let open = a.cos() > 0.96 && radius < 50.;
            if !open && rng.unit() < density * (1. + 0.35 * (11. * a).sin()) {
                let tall = 4. + 7. * rng.unit();
                pine(y, *spot, tall, radius > 45., rng);
            } else if radius > 17. && radius < 45. && rng.unit() < 0.21 {
                rock(y, *spot, rng);
            }
        }
        for i in 0..N {
            let j = (i + 1) % N;
            if inner[i] == Vec3::NEG_Y {
                y.tri(inner[i], outer[j], outer[i], colors[0]);
            } else {
                band(y, inner[i], inner[j], outer[i], outer[j], colors);
            }
        }
        inner = outer;
    }
}

fn pine(y: &mut Yard, foot: Vec3, height: f32, far: bool, rng: &mut Scatter) {
    let palette = if far {
        [0x355f59, 0x40775f, 0x558768]
    } else if rng.unit() > 0.5 {
        [0x306048, 0x447842, 0x779b42]
    } else {
        [0x284f45, 0x32654a, 0x548241]
    };
    let start = TAU * rng.unit();
    let spread = 0.15 + 0.08 * rng.unit();
    for j in 0..6 {
        let a = radial(start + j as f32 * TAU / 6.);
        let b = radial(start + (j + 1) as f32 * TAU / 6.);
        let stem = |v: Vec3| foot + v * height * 0.023;
        let lower = Vec3::Y * 0.5;
        let upper = Vec3::Y * height * 0.32;
        band(
            y,
            stem(b) - lower,
            stem(a) - lower,
            stem(b) + upper,
            stem(a) + upper,
            [0x594635, 0x594635],
        );
        for (k, &color) in palette.iter().enumerate() {
            let level = k as f32;
            let rim = foot + Vec3::Y * height * (0.22 + 0.19 * level);
            let tip = foot + Vec3::Y * height * (0.62 + 0.19 * level);
            let width = spread * height * (1. - 0.19 * level);
            let (p, q) = (rim + a * width, rim + b * width);
            y.tri(q, p, tip, color);
            y.tri(p, q, rim - Vec3::Y * height * 0.055, 0x2c5042);
        }
    }
}

fn rock(y: &mut Yard, foot: Vec3, rng: &mut Scatter) {
    let size = 0.5 + 1.3 * rng.unit();
    let mut lower = [Vec3::ZERO; 6];
    let mut upper = [Vec3::ZERO; 6];
    for i in 0..6 {
        let v = radial(i as f32 * TAU / 6.) * size;
        lower[i] = foot + v - Vec3::Y * size * 0.35;
        upper[i] = foot + v * 0.72 + Vec3::Y * size * (0.35 + rng.unit() * 0.5);
    }
    for i in 0..6 {
        let j = (i + 1) % 6;
        band(
            y,
            lower[j],
            lower[i],
            upper[j],
            upper[i],
            [0x757e80, 0x92968c],
        );
        y.tri(upper[j], upper[i], foot + Vec3::Y * size, 0xa4a79d);
    }
}

fn cloud(y: &mut Yard, angle: f32, slope: f32, scale: f32) {
    let axis = radial(angle);
    let across = Vec3::new(-axis.z, 0., axis.x);
    let center = (axis + Vec3::Y * slope) * 265.;
    let point = |x: f32, h: f32| center + (across * x + Vec3::Y * h) * scale;
    let outline = [
        (-56., 0.),
        (-31., 4.),
        (-24., 11.),
        (-9., 13.),
        (-4., 19.),
        (11., 21.),
        (22., 9.),
        (36., 8.),
        (54., 0.),
    ];
    for pair in outline.windows(2) {
        let (x, h) = pair[0];
        let (u, k) = pair[1];
        let mid = point(x, h * 0.24);
        let next = point(u, k * 0.24);
        if h > 0. {
            y.tri(point(x, 0.), point(u, 0.), mid, 0xd7e9ed);
            y.tri(mid, next, point(x, h), 0xfff9eb);
        }
        if k > 0. {
            y.tri(mid, point(u, 0.), next, 0xd7e9ed);
            y.tri(point(x, h), next, point(u, k), 0xfff9eb);
        }
    }
}
