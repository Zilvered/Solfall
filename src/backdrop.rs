//! Static panorama for the 24 m yard. Angles start at north (-Z) and increase
//! toward the timing lane (+X). The walkable camera stays inside all the rings.
use crate::yard::Yard;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

struct Scatter(u32);
impl Scatter {
    fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.
    }
    fn signed(&mut self) -> f32 {
        self.unit() * 2. - 1.
    }
}

fn radial(angle: f32) -> Vec3 {
    Vec3::new(angle.sin(), 0., -angle.cos())
}

fn rgb(hex: u32) -> Vec3 {
    let c = LinearRgba::from(Color::srgb_u8(
        (hex >> 16) as u8,
        (hex >> 8) as u8,
        hex as u8,
    ));
    Vec3::new(c.red, c.green, c.blue)
}

fn triangle(y: &mut Yard, p: [Vec3; 3], color: [Vec3; 3]) {
    y.scenic_tri(p, color.map(|v| v.extend(1.).to_array()));
}

fn flat(y: &mut Yard, p: [Vec3; 3], color: Vec3) {
    triangle(y, p, [color; 3]);
}

fn normal([a, b, c]: [Vec3; 3]) -> Vec3 {
    (b - a).cross(c - a).normalize_or_zero()
}

pub fn backdrop(y: &mut Yard) {
    panorama(y, None);
    // Only the yard needs this inner ridge. It cuts through the valley's own foothills.
    range(y, 150., 0x889e, None);
    foothills(y);
}

/// Sky and high peaks shared by the yard and the valley.
pub(crate) fn panorama(y: &mut Yard, fog: Option<Color>) {
    sky(y);
    clouds(y);
    let haze = fog.map(|color| {
        let c = color.to_linear();
        Vec3::new(c.red, c.green, c.blue)
    });
    range(y, 282., 0x2dce, haze);
}

fn air(direction: Vec3) -> Vec3 {
    let elevation = direction.y.clamp(0., 1.);
    let clear = rgb(0xe2f0f4).lerp(rgb(0x508fcc), (elevation * 1.43).powf(0.72).min(1.));
    let glow = direction.dot(Vec3::new(-0.79, 0.47, 0.38)).max(0.);
    clear.lerp(rgb(0xffe6c6), 0.29 * glow.powi(4))
}

fn sky(y: &mut Yard) {
    // Reuse the seam vertices and finish the dome with a single zenith.
    const N: usize = 48;
    let mut prev = [Vec3::ZERO; N];
    for (k, phi) in [-0.15_f32, 0., 0.06, 0.16, 0.3, 0.48, 0.75, 1.04, 1.32]
        .into_iter()
        .enumerate()
    {
        let ring: [Vec3; N] = std::array::from_fn(|i| {
            radial(TAU * i as f32 / N as f32) * phi.cos() + Vec3::Y * phi.sin()
        });
        for i in 0..N {
            let j = (i + 1) % N;
            let fan = |y: &mut Yard, p: [Vec3; 3]| {
                triangle(y, p.map(|v| v * 462.), p.map(air));
            };
            if k > 0 {
                fan(y, [prev[i], prev[j], ring[i]]);
                fan(y, [ring[i], prev[j], ring[j]]);
            }
            if phi > 1.3 {
                fan(y, [ring[i], ring[j], Vec3::Y]);
            }
        }
        prev = ring;
    }
}

fn clouds(y: &mut Yard) {
    let mut rng = Scatter(0xc104d);
    // Thin banks with sunlit tops, cool bases and translucent-looking edges.
    // Each point is preblended with its sky direction to keep a single opaque mesh.
    for (azimuth, slope, span, depth) in [
        (-0.68, 0.38, 0.097, 0.020),
        (-0.48, 0.488, 0.19, 0.036),
        (-0.37, 0.39, 0.17, 0.022),
        (0.33, 0.43, 0.128, 0.023),
        (0.19, 0.33, 0.067, 0.011),
        (1.34, 0.43, 0.175, 0.028),
        (1.98, 0.48, 0.19, 0.037),
        (2.44, 0.36, 0.15, 0.021),
        (-1.32, 0.41, 0.23, 0.039),
        (-1.81, 0.52, 0.18, 0.038),
        (-2.32, 0.35, 0.20, 0.038),
        (-3.07, 0.45, 0.18, 0.037),
    ] {
        let axis = radial(azimuth);
        let right = axis.cross(Vec3::Y);
        let mut prev = [(Vec3::ZERO, Vec3::ZERO); 5];
        let phase = rng.unit() * TAU;
        for i in 0..=56 {
            let w = i as f32 / 28. - 1.;
            let fade = (1. - w * w).max(0.);
            let lobe = 0.54
                + 0.24 * (w * 12. + phase).sin()
                + 0.16 * (w * 24. + azimuth).sin()
                + 0.06 * (w * 41.).cos();
            let billow = (0.21 + lobe) * (0.22 + fade * 0.74);
            let height_shift = depth * (0.12 * (w * 8.).sin() + 0.065 * rng.signed());
            let origin = axis + right * w * span + Vec3::Y * (slope + height_shift);
            let mut strip = [(Vec3::ZERO, Vec3::ZERO); 5];
            for (j, (height, shade, opacity)) in [
                (-0.76, 0xf2dcc8, 0.),
                (-0.19, 0xe2d6ce, 0.57),
                (0.20, 0xffe4c5, 0.86),
                (0.62, 0xffefd5, 0.93),
                (0.94, 0xfff4e4, 0.),
            ]
            .into_iter()
            .enumerate()
            {
                let dir = (origin + Vec3::Y * (depth * height * billow)).normalize();
                let weight = opacity * fade * (0.16 + 0.84 * lobe.sqrt());
                strip[j] = (dir * 399., air(dir).lerp(rgb(shade), weight));
            }
            if i > 0 {
                for j in 0..4 {
                    let (a, b, c, d) = (prev[j], strip[j], prev[j + 1], strip[j + 1]);
                    for p in [[a, b, c], [c, b, d]] {
                        triangle(y, p.map(|v| v.0), p.map(|v| v.1));
                    }
                }
            }
            prev = strip;
        }
    }
}

// Angular height profile. A saddle opens between the central snow peak and
// the steep eastern massif. Each ridge breaks into its own spurs toward the yard.
const CREST: &[(f32, f32)] = &[
    (-PI, 0.29),
    (-2.86, 0.41),
    (-2.73, 0.32),
    (-2.54, 0.37),
    (-2.36, 0.22),
    (-2.18, 0.31),
    (-1.91, 0.43),
    (-1.72, 0.32),
    (-1.56, 0.35),
    (-1.43, 0.25),
    (-1.13, 0.37),
    (-0.86, 0.305),
    (-0.77, 0.29),
    (-0.68, 0.32),
    (-0.57, 0.29),
    (-0.44, 0.355),
    (-0.32, 0.333),
    (-0.23, 0.351),
    (-0.12, 0.297),
    (-0.076, 0.325),
    (0., 0.397),
    (0.041, 0.37),
    (0.070, 0.375),
    (0.15, 0.331),
    (0.22, 0.279),
    (0.295, 0.265),
    (0.37, 0.302),
    (0.49, 0.374),
    (0.56, 0.402),
    (0.61, 0.385),
    (0.65, 0.413),
    (0.73, 0.456),
    (0.81, 0.383),
    (0.94, 0.309),
    (1.1, 0.34),
    (1.19, 0.265),
    (1.38, 0.377),
    (1.56, 0.25),
    (1.7, 0.27),
    (1.86, 0.465),
    (1.97, 0.39),
    (2.24, 0.225),
    (2.6, 0.423),
    (2.82, 0.28),
    (3.03, 0.341),
    (PI, 0.29),
];

fn skyline(a: f32) -> f32 {
    let angle = (a + PI).rem_euclid(TAU) - PI;
    let i = CREST.partition_point(|&(x, _)| x < angle).max(1);
    let (left, low) = CREST[i - 1];
    let (right, high) = CREST[i];
    low + (high - low) * (angle - left) / (right - left)
}

fn range(y: &mut Yard, radius: f32, seed: u32, haze: Option<Vec3>) {
    let mut rng = Scatter(seed);
    let far = radius > 200.;
    let (steps, rows) = if far { (310, 6) } else { (184, 4) };
    let mut prev = vec![Vec3::ZERO; steps];
    let mut next = prev.clone();
    for row in 0..=rows {
        let t = row as f32 / rows as f32;
        for (i, vertex) in next.iter_mut().enumerate() {
            let a = TAU * i as f32 / steps as f32;
            let rise = if far {
                skyline(a)
            } else {
                skyline(a - 0.18) * 0.68 + 0.020
            };
            let spur = (a * 27. + t * 3.).sin() + 0.53 * (a * 52. - t * 4.).cos();
            let r = radius * (0.68 + t * 0.32 + spur * 0.034 + 0.01 * rng.signed());
            let h = t * rise
                + (1. - t) * 0.045
                + rng.signed() * 0.013
                + spur * (0.01 + 0.019 * (1. - t));
            let theta = a + (rng.signed() + 1.9 * spur) * 0.20 * TAU / steps as f32;
            *vertex = (radial(theta) + Vec3::Y * h) * r;
        }
        if row > 0 {
            for i in 0..steps {
                let j = (i + 1) % steps;
                let (a, b, c, d) = (prev[i], prev[j], next[i], next[j]);
                let faces = if rng.unit() < 0.5 {
                    [[a, b, c], [c, b, d]]
                } else {
                    [[a, b, d], [a, d, c]]
                };
                for face in faces {
                    cliff(y, face, far, haze);
                }
            }
        }
        std::mem::swap(&mut prev, &mut next);
    }
}

fn cliff(y: &mut Yard, p: [Vec3; 3], far: bool, haze: Option<Vec3>) {
    let n = normal(p);
    let center = (p[0] + p[1] + p[2]) / 3.;
    let grade = center.y / center.xz().length();
    let exposure = n.dot(Vec3::new(-0.88, 0.42, 0.23)).clamp(0., 1.);
    let altitude = ((grade - 0.15) / 0.22).clamp(0., 1.);
    let rock = rgb(0x3c5b7c).lerp(rgb(0x8ea3bb), exposure);
    let pale = rgb(0x879fbf).lerp(rgb(0xffe8d0), exposure);
    let snow = ((grade + n.y * 0.09 - 0.364) * 30.).clamp(0., 1.);
    let surface = if far {
        rock.lerp(pale, snow)
            .lerp(rgb(0xacc8d9), 0.34 * (1. - altitude))
    } else {
        rgb(0x3a5360)
            .lerp(rgb(0x888a76), exposure)
            .lerp(rgb(0x799ab8), 0.30 + altitude * 0.35)
    };
    triangle(
        y,
        p,
        p.map(|v| {
            let mist = (0.33 - v.y / v.xz().length()).clamp(0., 0.24);
            let color = surface.lerp(rgb(0xa8c1d4), mist);
            // The sky mesh bypasses distance fog. Ease its lower slopes into
            // the fogged valley foothills while keeping the snow line clear.
            match haze {
                Some(tint) => color.lerp(tint, (6. * mist).min(0.86)),
                None => color,
            }
        }),
    );
}

fn foothills(y: &mut Yard) {
    let mut rng = Scatter(0x5a1a);
    const N: usize = 90;
    let mut last = [Vec3::NEG_Y; N];
    for (row, (radius, rise)) in [
        (17., 0.),
        (25., 3.6),
        (36., 6.),
        (55., 10.),
        (79., 16.),
        (119., 23.),
    ]
    .into_iter()
    .enumerate()
    {
        let mut ring = [Vec3::ZERO; N];
        for (i, v) in ring.iter_mut().enumerate() {
            let a = TAU * (i as f32 + rng.signed() * 0.24) / N as f32;
            let slope = 0.58
                + 0.24 * (5. * a - radius * 0.064).cos()
                + 0.11 * (9. * a - 1.4).sin()
                + 0.036 * (a * 19. + radius * 0.15).sin();
            let h = (slope + 0.035 * rng.signed()) * rise - 0.35;
            *v = radial(a) * (radius * (1. + rng.signed() * 0.045)) + Vec3::Y * h;
        }
        for i in 0..N {
            let j = (i + 1) % N;
            let (a, b, c, d) = (last[i], last[j], ring[i], ring[j]);
            if row == 0 {
                flat(y, [a, d, c], rgb(0x8a814f));
                continue;
            }
            let grove = (0.27 * c.x - 0.19 * c.z).cos() * 0.31 + (0.33 * c.x).sin() * 0.18;
            let haze = ((radius - 25.) / 126.).clamp(0., 0.59);
            for p in [[a, b, c], [c, b, d]] {
                let light = normal(p).dot(Vec3::new(-0.77, 0.52, 0.29));
                let colors = p.map(|v| {
                    let t = (0.27 + 0.48 * light + 0.12 * (0.24 * v.x - 0.2 * v.z).cos()
                        - 0.1 * (0.35 * v.x).sin())
                    .clamp(0., 1.);
                    let grass = rgb(0x2a524a).lerp(rgb(0x95ad5e), t * t);
                    grass.lerp(
                        rgb(0x638ca2),
                        ((v.xz().length() - 24.) / 110.).clamp(0., 0.63),
                    )
                });
                triangle(y, p, colors);
            }
            let in_front = c.z < 0. && c.x.abs() < -c.z * 1.32;
            let density = [0., 0.14, 0.29, 0.55, 0.59, 0.][row];
            if rng.unit() < density * (1. + grove) {
                let count = if radius > 50. { 3 } else { 1 };
                for k in 0..count {
                    let edge = c.lerp(d, (k as f32 + rng.unit()) / count as f32);
                    let foot = edge.lerp(b, rng.unit() * 0.66);
                    let mut height = 3. + rng.unit() * 6.5;
                    if in_front {
                        height = height.min(0.223 * -foot.z + 1.65 - foot.y);
                    }
                    if height > 1.4 {
                        fir(y, foot, height, haze, &mut rng);
                    }
                }
            }
        }
        last = ring;
    }
    // Leave the center of the pass open. The larger trees on the two spurs
    // frame the snowy summit when viewed through the workshop doorway.
    for (x, z, top) in [
        (-25., -22., 11.6),
        (-21., -22., 12.3),
        (-27., -32., 15.2),
        (-18., -21., 10.7),
        (-16.6, -22., 10.1),
        (-14.1, -22., 9.5),
        (-7., -55., 16.9),
        (3., -32., 12.8),
        (7.9, -40., 13.1),
        (14., -35., 11.5),
        (18., -32., 11.),
        (24., -35., 13.7),
        (24.6, -31., 12.5),
        (20., -22., 10.8),
        (22., -22., 11.1),
        (28., -26., 14.4),
        (34., -28., 12.4),
    ] {
        fir(y, Vec3::new(x, -0.45, z), top + 0.45, 0.02, &mut rng);
    }
}

fn fir(y: &mut Yard, foot: Vec3, height: f32, haze: f32, rng: &mut Scatter) {
    let near = foot.xz().length() < 45.;
    let sides = if near { 6 } else { 4 };
    let levels = if near { 9 } else { 6 };
    let heading = rng.unit() * TAU;
    let base = 0.17 + rng.unit() * 0.125;
    let width = (0.116 + 0.057 * rng.unit()) * height;
    let axis = (Vec3::Y + radial(heading) * 0.047) * height;
    let mist = rgb(0x7899a8);
    let dark = rgb(0x102e32)
        .lerp(rgb(0x203d2c), rng.unit())
        .lerp(mist, haze * 0.33);
    let green = rgb(0x327455)
        .lerp(rgb(0x63893d), rng.unit())
        .lerp(mist, haze * 0.64);
    let warm = rgb(0x99bb58)
        .lerp(rgb(0xe2b251), rng.unit())
        .lerp(mist, haze);
    let stem = radial(heading + 1.4) * height * 0.014;
    for r in [stem, stem.cross(Vec3::Y)] {
        let a = foot - Vec3::Y * 0.28;
        let b = foot + axis * (base + 0.25);
        let bark = rgb(0x514332).lerp(mist, haze * 0.49);
        flat(y, [a - r, a + r, b + r], bark);
        flat(y, [a - r, b + r, b - r], bark);
    }
    // Each branch has a drooping tip, a sunlit ridge and a shaded skirt.
    // Rotate neighboring tiers to break up the silhouette on both sides.
    for k in 0..levels {
        let t = k as f32 / levels as f32;
        let center = foot + axis * (base + t * (0.95 - base));
        let broad = width * (1. - t).powf(0.72);
        let tip = foot + axis * (1. - (1. - t - 1. / levels as f32) * 0.67);
        let lower = center - axis * 0.041;
        for i in 0..sides {
            let dir = radial(
                heading + 0.84 * k as f32 + TAU * (i as f32 + rng.signed() * 0.14) / sides as f32,
            );
            let wing = dir.cross(Vec3::Y) * broad * (0.36 + rng.unit() * 0.19);
            let joint = center + dir * broad * 0.46;
            let end = center + dir * broad * (1. + 0.25 * rng.signed())
                - axis * (0.02 + 0.064 * rng.unit());
            let sun =
                (0.38 + dir.dot(Vec3::new(-0.66, 0., 0.31)) + rng.signed() * 0.14).clamp(0., 1.);
            let face = dark
                .lerp(green, sun)
                .lerp(warm, sun.powi(4) * (0.16 + 0.52 * t));
            let crest = if k + 1 == levels {
                face
            } else {
                dark.lerp(face, 0.34)
            };
            triangle(y, [end, joint + wing, tip], [face, face, crest]);
            triangle(
                y,
                [joint - wing, end, tip],
                [face * 0.75, face * 0.67, crest],
            );
            flat(y, [joint - wing, joint + wing, lower], dark * 0.71);
        }
    }
}

#[cfg(test)]
#[test]
fn valley_backdrop_stays_outside_the_foothills() {
    let mut sky = Yard::default();
    panorama(&mut sky, Some(crate::valley::fog().color));
    // Even the nearest summit foot must clear the outer corner of the
    // 576 m terrain and its 400 m foothill extension by the first high rim.
    let rim_corner = (576. + 195.) * std::f32::consts::SQRT_2;
    assert!(!sky.points.is_empty());
    for p in sky.points {
        let v = Vec3::from(p) * 6.75;
        assert!(v.length() > rim_corner, "near backdrop vertex {v:?}");
    }
}

#[cfg(test)]
#[test]
fn ridge_wraps_at_the_south_seam() {
    for angle in [-PI, PI] {
        assert!((skyline(angle) - 0.29).abs() < 1e-6);
    }
}
