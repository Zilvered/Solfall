use super::{Node, Paint, Scatter, TAU, Yard, height, radial, rgb};
use crate::valley::{DEEP_DRILL_RADIUS, ResourceKind::*};
use bevy::prelude::*;

pub(super) fn draw(y: &mut Yard, n: &Node, detailed: bool) {
    let mut rng = Scatter(n.id.wrapping_mul(16981).wrapping_add(838291));
    match n.kind {
        Wood if n.height < 1. => windfall(y, n.position, &mut rng),
        Wood | Resin => pine(y, n, &mut rng, detailed),
        Fiber => fiber(y, n, &mut rng, detailed),
        _ => outcrop(y, n, &mut rng, detailed),
    }
}

// Connect two irregular angular rings. The color of the upper edge
// catches the sun, while the lower edge stays cool in the reflected light.
fn band(y: &mut Yard, a: [Vec3; 2], b: [Vec3; 2], c: Vec3) {
    let [p, q] = a;
    let [r, s] = b;
    y.tint([p, q, s], [c * 0.58, c * 0.77, c]);
    y.tint([p, s, r], [c * 0.56, c * 0.96, c * 0.85]);
}

fn light(dir: Vec3) -> f32 {
    (0.51 + dir.dot(Vec3::new(-0.49, 0., 0.26))).clamp(0., 1.)
}

// A five-sided broken lump, also used for angular crown clusters.
fn lump(y: &mut Yard, p: Vec3, r: Vec3, c: Vec3, rng: &mut Scatter) {
    let angle = TAU * rng.unit();
    let peak = p + r * Vec3::new(0.23, 1., -0.15);
    let foot = p - Vec3::Y * r.y;
    for i in 0..5 {
        let dir = radial(angle + TAU * i as f32 / 5.);
        let a = p + dir * r;
        let b = p + radial(angle + TAU * ((i + 1) % 5) as f32 / 5.) * r;
        let lit = c * (0.49 + 0.67 * light(dir));
        y.flat([a, b, peak], lit);
        y.flat([a, foot, b], lit * 0.59);
    }
}

fn minerals(n: &Node) -> (u32, u32, u32) {
    match n.kind {
        Copper => (0x644e43, 0x569687, 0xd17c4e),
        Tin => (0x525a65, 0x8e9ba2, 0xc4cfca),
        Iron => (0x543c37, 0x9e533b, 0x80746b),
        Coal => (0x393739, 0x151c24, 0x384550),
        Clay => (0xa44f32, 0xc46b42, 0xde8955),
        Sand => (0xb59762, 0xe2be7c, 0xffe6a1),
        _ => (0x74716a, 0xaba79b, 0xcebfaa),
    }
}

/// The ore vein is cut into the surface triangles. It stays visible at
/// either detail level without decals, transparent layers or extra entities.
pub(super) fn deposit(y: &mut Yard, n: &Node, claimed: bool) {
    let (host, seam, crystal) = minerals(n);
    let (rock, oxide, metal) = (rgb(host), rgb(seam), rgb(crystal));
    let mut rng = Scatter(n.id.wrapping_mul(16981).wrapping_add(838291));
    let heading = rng.unit() * TAU;
    let p = n.position;
    let axis = radial(heading);
    let cross = axis.cross(Vec3::Y);
    let radius = DEEP_DRILL_RADIUS + 0.34;
    // Cross sections of two fractured veins. Jitter the breaks along and
    // across the fault, keeping the corners ordered so faces never fold.
    let mut bed = [[Vec3::ZERO; 8]; 12];
    for (i, row) in bed.iter_mut().enumerate() {
        let x = i as f32 / 11. * 1.94 - 0.97;
        let width = radius * (1. - x * x).sqrt();
        let along = x * radius + 0.15 * rng.signed();
        let main = 0.12 * rng.signed() - 0.17 * x;
        let spur = 0.64 + 0.09 * rng.signed();
        let lanes = [
            -1. + 0.07 * rng.signed(),
            -0.65 + 0.15 * rng.signed(),
            main - 0.04 - 0.12 * rng.unit(),
            main,
            main + 0.04 + 0.05 * rng.unit(),
            spur - 0.01 - 0.12 * rng.unit(),
            spur,
            1. + 0.07 * rng.signed(),
        ];
        for (point, lane) in row.iter_mut().zip(lanes) {
            let v = p + axis * along + cross * (lane * width);
            *point = v.with_y(height(v.x, v.z) + 0.046 + 0.046 * rng.unit());
        }
    }
    let edge = |y: &mut Yard, a: Vec3, b: Vec3| {
        let buried = |v: Vec3| v + (v - p).with_y(0.) * 0.054 - Vec3::Y * 0.21;
        band(y, [buried(a), buried(b)], [a, b], rock);
    };
    for (i, pair) in bed.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        for j in 0..7 {
            let mineral = match j {
                2 => metal,
                3 => oxide,
                5 if i % 4 != 0 => metal.lerp(oxide, 0.17),
                _ => rock.lerp(oxide, rng.unit() * 0.36),
            };
            let c = mineral * (0.91 + 0.28 * rng.signed());
            y.flat([a[j], b[j], a[j + 1]], c);
            y.flat([a[j + 1], b[j], b[j + 1]], c * (1. + 0.28 * rng.signed()));
        }
        edge(y, a[0], b[0]);
        edge(y, a[7], b[7]);
    }
    for row in [&bed[0], &bed[bed.len() - 1]] {
        for pair in row.windows(2) {
            edge(y, pair[0], pair[1]);
        }
    }
    // Low chips break up the outer lip, clear of the drill centers.
    for i in 0..6 {
        let bearing = heading + i as f32 * TAU / 6. + 0.32 * rng.signed();
        for (offset, size, color) in [(0., 0.26, rock), (0.081, 0.17, metal)] {
            let v = p + radial(bearing + offset) * (radius + 0.14 * rng.unit());
            let root = v.with_y(height(v.x, v.z) + 0.028);
            lump(
                y,
                root,
                Vec3::new(size, size * 0.58, size * 1.27),
                color,
                &mut rng,
            );
        }
    }
    if claimed {
        return;
    }

    // A split crystal crown fits inside one narrow collision footprint.
    // The smaller blades share the same root and lean away from the core.
    for (offset, width, h) in [
        (0., 0.74, 1.),
        (1.4, 0.33, 0.59),
        (3.6, 0.32, 0.39),
        (5.2, 0.28, 0.26),
    ] {
        let lean = radial(heading + offset) * n.radius;
        let root = if h == 1. { p } else { p + lean * 0.61 };
        let rise = Vec3::Y * (n.height * h);
        let tip = root + rise + lean * 0.34;
        let mut blade = [[Vec3::ZERO; 3]; 5];
        for (i, points) in blade.iter_mut().enumerate() {
            let side = radial(heading + offset + i as f32 * TAU / 5.) * n.radius * width;
            *points = [
                root + side,
                root + side * 0.88 + rise * (0.34 + 0.17 * rng.signed()),
                root + side * 0.58 + rise * (0.75 + 0.15 * rng.signed()) + lean * 0.13,
            ];
        }
        for i in 0..blade.len() {
            let a = blade[i];
            let b = blade[(i + 1) % blade.len()];
            let sun = 0.52 + 0.84 * light((a[0] + b[0] - 2. * root).normalize_or_zero());
            let face = if i % 3 == 0 { oxide } else { metal };
            band(y, [a[0], b[0]], [a[1], b[1]], rock.lerp(face, 0.63) * sun);
            band(y, [a[1], b[1]], [a[2], b[2]], face * sun);
            y.flat([a[2], b[2], tip], metal * (sun + 0.41));
        }
    }
}

fn outcrop(y: &mut Yard, n: &Node, rng: &mut Scatter, detailed: bool) {
    let (host, seam, crystal) = minerals(n);
    let p = n.position;
    let r = n.radius;
    let h = n.height;
    let heading = rng.unit() * TAU;
    let mut arc = [[Vec3::ZERO; 4]; 7];
    for (i, a) in arc.iter_mut().enumerate() {
        let side = radial(heading + i as f32 * TAU / 7.) * r * (0.89 + 0.21 * rng.signed());
        let top = (0.73 + 0.21 * rng.signed()) * h;
        let seam = 0.34 + 0.15 * side.x + 0.085 * rng.signed();
        *a = [
            p + side - Vec3::Y * (0.65 * r),
            p + side * 0.94 + Vec3::Y * (h * seam),
            p + side * 0.86 + Vec3::Y * (h * (seam + 0.09)),
            p + side * (0.55 + 0.18 * rng.signed()) + Vec3::Y * top,
        ];
    }
    let crown = p + Vec3::Y * h + radial(heading) * r * 0.23;
    for i in 0..7 {
        let a = arc[i];
        let b = arc[(i + 1) % 7];
        let facing = light((a[0] + b[0] - 2. * p).normalize_or_zero());
        let rock = rgb(host) * (0.54 + 0.7 * facing);
        if detailed {
            for k in 0..3 {
                let c = if k == 1 {
                    rgb(seam) * (0.56 + 0.76 * facing)
                } else {
                    rock
                };
                band(y, [a[k], b[k]], [a[k + 1], b[k + 1]], c);
            }
        } else {
            band(y, [a[0], b[0]], [a[3], b[3]], rock.lerp(rgb(seam), 0.21));
        }
        y.flat([a[3], b[3], crown], rock.lerp(rgb(crystal), 0.37));
    }
    if !detailed {
        return;
    }
    for j in 0..8 {
        let face = arc[j % 7];
        let center = if j == 7 {
            crown
        } else {
            face[2].lerp(face[3], 0.55)
        };
        let size = match n.kind {
            Tin => Vec3::new(0.125, 0.31, 0.12),
            Coal => Vec3::new(0.36, 0.10, 0.28),
            Copper => Vec3::new(0.235, 0.175, 0.23),
            Iron => Vec3::new(0.25, 0.20, 0.23),
            _ => Vec3::new(0.16, 0.082, 0.19),
        };
        let c = if j % 3 == 1 { seam } else { crystal };
        lump(
            y,
            center,
            size * r * (0.72 + 0.41 * rng.unit()),
            rgb(c),
            rng,
        );
    }
    for _ in 0..5 {
        let mut pebble = p + radial(TAU * rng.unit()) * (r + 0.14);
        pebble.y = height(pebble.x, pebble.z);
        lump(
            y,
            pebble,
            Vec3::splat(r * (0.066 + 0.105 * rng.unit())),
            rgb(host),
            rng,
        );
    }
}

fn windfall(y: &mut Yard, p: Vec3, rng: &mut Scatter) {
    for k in 0..4 {
        let side = radial(1.31 + 0.43 * rng.signed());
        let up = Vec3::Y * 0.084;
        let shift = side.cross(Vec3::Y) * (k as f32 - 1.5) * 0.15;
        let a = p + up + shift - side * 0.53;
        let b = p + up + shift + side * 0.53 + Vec3::Y * 0.061;
        let across = side.cross(up);
        for i in 0..4 {
            let ends = [up, across, -up, -across, up];
            let lo = ends[i];
            let hi = ends[i + 1];
            band(
                y,
                [a + lo, a + hi],
                [b + lo, b + hi],
                rgb(0x986342) * (1. - 0.13 * i as f32),
            );
            for pos in [a, b] {
                y.flat([pos, pos + lo, pos + hi], rgb(0xedbd7b));
            }
        }
    }
}

fn pine(y: &mut Yard, n: &Node, rng: &mut Scatter, detailed: bool) {
    let p = n.position;
    let h = n.height;
    let resin = n.kind == Resin;
    let heading = rng.unit() * TAU;
    let axis = Vec3::Y * h + radial(heading) * h * 0.034;
    let width = (0.126 + 0.045 * rng.unit()) * h;
    let base = 0.25 + 0.085 * rng.unit();
    let dark = rgb(0x0d3034).lerp(rgb(0x233d31), rng.unit());
    let green = if resin {
        rgb(0x637947)
    } else {
        rgb(0x2f614e).lerp(rgb(0x658148), rng.unit())
    };
    let warm = if resin {
        rgb(0xc4ae61)
    } else {
        rgb(0x92bb53).lerp(rgb(0xe3bd62), rng.unit())
    };
    if detailed {
        for i in 0..6 {
            let a = radial(heading + i as f32 * TAU / 6.) * n.radius;
            let b = radial(heading + ((i + 1) % 6) as f32 * TAU / 6.) * n.radius;
            let bottom = p - Vec3::Y * 0.31;
            let top = p + axis * 0.83;
            let bark = rgb(0x4d3b31).lerp(rgb(0xa16d45), light(a.normalize()));
            band(
                y,
                [bottom + a * 1.22, bottom + b * 1.22],
                [top + a * 0.47, top + b * 0.47],
                bark,
            );
            let root = p + a * 2.1 - Vec3::Y * 0.11;
            y.flat([p + a + Vec3::Y * 0.45, root, p + b], bark * 0.7);
            if resin {
                let resin_pos = p + (a + b) * 0.59 + Vec3::Y * (0.91 + 0.37 * rng.unit());
                lump(
                    y,
                    resin_pos,
                    Vec3::new(0.071, 0.14, 0.064),
                    rgb(0xd18a31),
                    rng,
                );
            }
        }
    } else {
        for side in [Vec3::X, Vec3::Z] {
            let d = side * n.radius;
            band(
                y,
                [p - d, p + d],
                [p + axis * 0.53 - d, p + axis * 0.53 + d],
                rgb(0x664832),
            );
        }
    }
    let tiers = if detailed { 9 } else { 4 };
    let sides = if detailed { 6 } else { 5 };
    for k in 0..tiers {
        let t = k as f32 / tiers as f32;
        let center = p + axis * (base + t * (0.96 - base));
        let crest = p + axis * (1. - (1. - t - 1. / tiers as f32) * 0.62);
        let broad = width * (1. - t).powf(0.71);
        let angle = heading + k as f32 * 0.82;
        for i in 0..sides {
            let dir = radial(angle + i as f32 * TAU / sides as f32);
            let sun = (light(dir) + rng.signed() * 0.12).clamp(0., 1.);
            let color = dark
                .lerp(green, sun)
                .lerp(warm, sun.powi(5) * (0.28 + 0.51 * t));
            if !detailed {
                let next = radial(angle + ((i + 1) % sides) as f32 * TAU / sides as f32);
                y.tint(
                    [center + dir * broad, center + next * broad, crest],
                    [color, color * 0.73, dark],
                );
                continue;
            }
            let tip = center + dir * broad * (1. + 0.16 * rng.signed())
                - axis * (0.021 + 0.055 * rng.unit());
            let elbow = center + dir * broad * 0.40;
            let wing = dir.cross(Vec3::Y) * broad * (0.42 + 0.16 * rng.unit());
            let shade = if k + 1 == tiers {
                color
            } else {
                dark.lerp(color, 0.32)
            };
            y.tint([tip, elbow + wing, crest], [color, color * 0.85, shade]);
            y.tint(
                [elbow - wing, tip, crest],
                [color * 0.60, color * 0.83, shade],
            );
            y.tint(
                [tip, elbow - wing, elbow + wing],
                [color * 0.72, dark, dark],
            );
            y.flat(
                [center - axis * 0.044, elbow + wing, elbow - wing],
                dark * 0.66,
            );
        }
    }
}

fn fiber(y: &mut Yard, n: &Node, rng: &mut Scatter, detailed: bool) {
    let p = n.position;
    let clumps = if detailed { 9 } else { 3 };
    for i in 0..clumps {
        let dir = radial(i as f32 * 2.4 + 0.1 * rng.unit());
        let tip =
            p + dir * (0.24 + 0.22 * rng.unit()) + Vec3::Y * n.height * (0.57 + 0.44 * rng.unit());
        let c = rgb(0x4a8c3a).lerp(rgb(0xa4b73b), light(dir));
        let base = p - Vec3::Y * 0.041;
        let wing = dir.cross(Vec3::Y) * 0.036;
        y.tint(
            [base - wing, base + wing, tip],
            [c * 0.42, c * 0.55, rgb(0xffce69)],
        );
        if detailed {
            lump(y, tip, Vec3::new(0.038, 0.14, 0.039), rgb(0xffdf91), rng);
        }
    }
}

pub(super) fn shadow(y: &mut Yard, n: &Node) {
    let p = n.position;
    let axis = -crate::yard::SUN.with_y(0.);
    let tree = matches!(n.kind, Wood | Resin) && n.height > 1.;
    let lift = if n.requires_drill() { 0.09 } else { 0.017 };
    let shade = rgb(0x172631);
    let mut fan = |center: Vec3, along: f32, across: f32, opacity: f32| {
        let sample = |mut v: Vec3| {
            v.y = height(v.x, v.z) + lift;
            v
        };
        for i in 0..9 {
            let rim = |j: i32| {
                let d = radial((j % 9) as f32 * TAU / 9.);
                sample(center + axis * (along * d.z) + axis.cross(Vec3::Y) * (across * d.x))
            };
            let colors = [opacity, 0., 0.].map(|a| shade.extend(a).to_array());
            y.scenic_tri([sample(center), rim(i), rim(i + 1)], colors);
        }
    };
    fan(p, n.radius * 1.77, n.radius * 1.68, 0.74);
    if tree {
        for j in 1..=8 {
            let t = j as f32 / 9.;
            let w = if j < 2 {
                0.36
            } else {
                n.height * 0.23 * (1. - t)
            };
            fan(p + axis * n.height * t, n.height * 0.159, w, 0.49);
        }
    } else {
        fan(
            p + axis * n.height * 0.51,
            n.radius + n.height * 0.63,
            n.radius * 1.37,
            0.54,
        );
    }
}
