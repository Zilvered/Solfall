use super::{DEEP_DRILL_RADIUS, Paint, Scatter, Yard, radial, rgb};
use crate::valley::{CHUNK, geography::*};
use bevy::prelude::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
struct Point {
    p: Vec3,
    albedo: Vec3,
}

fn sample(x: f32, z: f32) -> Point {
    let y = lattice(x, z);
    let d = bank(x, z);
    let pasture = 0.46
        + 0.22 * (0.12 * x + 0.086 * z).cos()
        + 0.17 * (z * 0.285 - x * 0.15).sin()
        + 0.125 * (x * 0.047 - z * 0.124).sin();
    let meadow = rgb(0x667f46).lerp(rgb(0xbeb668), pasture);
    let upland = rgb(0x385443).lerp(rgb(0x888b4f), pasture);
    let grass = meadow.lerp(upland, ramp(2., 36., y) * 0.67 + ramp(60., 280., d) * 0.33);
    let sand = rgb(0x947b58).lerp(rgb(0xd9c796), pasture);
    let albedo = sand.lerp(grass, ramp(2., 8., d));
    Point {
        p: Vec3::new(x, y, z),
        albedo,
    }
}

fn turf(geo: &mut Yard, corners: [Point; 3], rng: &mut Scatter) {
    let [a, b, c] = corners.map(|v| v.p);
    let n = (b - a).cross(c - a).normalize();
    let sun = crate::yard::SUN.normalize();
    let outcrop = 1. - ramp(0.79, 0.957, n.y);
    let seam =
        0.5 + 0.22 * ((a.y + b.y + c.y) * 0.67 + (a.x + b.x) * 0.046).sin() + rng.signed() * 0.23;
    let mineral = rgb(0x535459).lerp(rgb(0xc8a886), seam);
    let light = Vec3::new(0.40, 0.49, 0.61) + Vec3::new(0.93, 0.77, 0.51) * n.dot(sun).max(0.);
    let mottling = 0.98 + rng.signed() * 0.074;
    geo.tint(
        [a, b, c],
        corners.map(|v| v.albedo.lerp(mineral, outcrop) * light * mottling),
    );
}

pub(super) fn landscape() -> Yard {
    let mut geo = Yard::default();
    let mut rng = Scatter(58155);
    // One extra collar beyond the walkable square hides the mesh boundary.
    const OUTER: i32 = 144;
    let row = |z| {
        (-OUTER..=OUTER)
            .map(|x| sample(x as f32 * GRID, z))
            .collect::<Vec<_>>()
    };
    let mut old = row(-OUTER as f32 * GRID);
    for j in -OUTER..OUTER {
        let z = j as f32 * GRID;
        let new = row(z + GRID);
        for i in 0..old.len() - 1 {
            let [a, b, c, d] = [old[i], old[i + 1], new[i], new[i + 1]];
            turf(&mut geo, [a, c, b], &mut rng);
            turf(&mut geo, [b, c, d], &mut rng);
        }
        stream(&mut geo, z, &mut rng);
        old = new;
    }
    foothills(&mut geo, OUTER);
    geo
}

// Join the edge of the high-resolution floodplain to the distant range.
// The first ring shares all edge vertices. Keep the costly detail in bounds.
fn foothills(geo: &mut Yard, outer: i32) {
    let radius = outer as f32 * GRID;
    for normal in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
        let point = |i: i32, distance: f32| {
            let edge = normal * radius + normal.perp() * i as f32 * GRID;
            let p = edge * (1. + distance / radius);
            let mut node = sample(edge.x, edge.y);
            let rise = ramp(0., 190., distance);
            let folds =
                (p.x * 0.036 + p.y * 0.031).sin() * 18. + (p.x * 0.015 - p.y * 0.017).cos() * 27.;
            let y = node.p.y + rise * (134. + folds);
            node.p = Vec3::new(p.x, y, p.y);
            // Share the lighting between long triangles to avoid striping on distant slopes.
            let aspect =
                (p.x * 0.036 + p.y * 0.031).cos() * 0.17 + (p.x * 0.015 - p.y * 0.017).sin() * 0.13;
            let stone = rgb(0x495964).lerp(rgb(0xa38b76), 0.46 + aspect);
            node.albedo = node.albedo.lerp(stone, ramp(0., 86., distance));
            node
        };
        for pair in [0., 20., 40., 65., 90., 120., 155., 195., 260., 400.].windows(2) {
            let (near, far) = (pair[0], pair[1]);
            for i in -outer..outer {
                let a = point(i, near);
                let b = point(i + 1, near);
                let c = point(i, far);
                let d = point(i + 1, far);
                for face in [[a, b, c], [b, d, c]] {
                    geo.tint(face.map(|v| v.p), face.map(|v| v.albedo));
                }
            }
        }
    }
}

// Continue past the shore underneath the terrain. The same horizontal
// plane used by water() cuts every bank triangle, even along a tight bend.
fn stream(geo: &mut Yard, z: f32, rng: &mut Scatter) {
    let section = |z: f32, j: i32| {
        let point = Vec3::new(river(z) + j as f32 * 4., WATER_Y, z);
        let shallows = 1. - ramp(0., 7., -bank(point.x, z));
        let current = 0.4 + 0.22 * (z * 0.23).sin() + 0.12 * (point.x * 0.51).cos();
        let pool = rgb(0x246784).lerp(rgb(0x63bec2), current);
        (point, pool.lerp(rgb(0x78c8b3), shallows * 0.77))
    };
    for j in -4..4 {
        let a = section(z, j);
        let b = section(z, j + 1);
        let c = section(z + GRID, j);
        let d = section(z + GRID, j + 1);
        for face in [[a, c, b], [b, c, d]] {
            let glint = 1. + rng.signed() * 0.09;
            geo.tint(face.map(|v| v.0), face.map(|v| v.1 * glint));
        }
    }
    for _ in 0..13 {
        let f = z + GRID * rng.unit();
        let p = Vec3::new(river(f) + rng.signed() * 10., WATER_Y + 0.009, f);
        if bank(p.x, f) > -0.65 {
            continue;
        }
        let axis = Vec3::new(1., 0., 0.28 * rng.signed()) * (0.16 + 0.86 * rng.unit());
        let across = Vec3::Z * (0.022 + 0.051 * rng.unit());
        let light = rgb(0x65adb8).lerp(rgb(0xffefd4), rng.unit().powi(6));
        // Subpixel glints can cover an MSAA sample far from the pixel center.
        // Flat facets keep the HDR color bounded during interpolation.
        let base = rgb(0x559dae) + light;
        geo.tint([p - axis, p + across, p + axis], [(base + light) / 3.; 3]);
        geo.tint(
            [p - axis, p + axis, p - across],
            [(base + rgb(0x68b9bb)) / 3.; 3],
        );
    }
}

pub(super) fn meadow(geo: &mut Yard, corner: Vec2, seed: u32, deposits: &[Vec2]) {
    let mut rng = Scatter(0x5703 + seed * 7919);
    for _ in 0..600 {
        let x = corner.x + rng.unit() * CHUNK;
        let z = corner.y + rng.unit() * CHUNK;
        let d = bank(x, z);
        if d < 0.8 {
            continue;
        }
        let reeds = d < 3.4;
        let patch = (z * 0.37 + x * 0.53).sin() + (x * 0.27 - z * 0.22).cos();
        if !reeds && patch < -0.50 {
            continue;
        }
        let angle = rng.unit() * TAU;
        let tuft = if reeds { 0.52 } else { 0.17 };
        let straw = rgb(0x91a553).lerp(rgb(0xffce73), 0.63 * rng.unit());
        // Leave the bed and its broken edge bare, including under a drill.
        // Advance the same seed so unrelated clumps do not move.
        let bare = deposits
            .iter()
            .any(|p| p.distance_squared(Vec2::new(x, z)) < (DEEP_DRILL_RADIUS + 0.65).powi(2));
        for k in 0..5 {
            let offset = 0.09 + 0.24 * rng.unit();
            let length = 0.51 + rng.unit();
            if bare {
                continue;
            }
            let dir = radial(angle + k as f32 * 2.4);
            let mut p = Vec3::new(x, 0., z) + dir * offset;
            p.y = height(p.x, p.z) - 0.03;
            let w = dir.cross(Vec3::Y) * 0.048;
            let tip = p + (Vec3::Y + dir * 0.53) * tuft * length;
            geo.tint([p - w, p + w, tip], [rgb(0x576333), rgb(0x6e833a), straw]);
        }
    }
}
