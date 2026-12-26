//! Paint one static slab and project the yard onto it once. Reuse a projected height map to shade the static props.
use crate::yard::{SUN, Yard};
use bevy::{
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    },
};
const RES: usize = 64;
// Encode the height of this four-metre yard into an 8-bit shadow texture.
pub const HEIGHT_SCALE: f32 = 60.;
const W: usize = 24 * RES;
const H: usize = 16 * RES;
fn shadow_heights(y: &Yard) -> Vec<u8> {
    let mut map = vec![0; W * H];
    let project = |v: [f32; 3]| {
        let p = Vec3::from_array(v);
        ((p - SUN * p.y).xz() + Vec2::new(12., 8.)) * RES as f32
    };
    let (triangles, leftover) = y.points.as_chunks::<3>();
    debug_assert!(leftover.is_empty());
    for tri in triangles {
        let [a, b, c] = tri.map(project);
        let lo = a.min(b).min(c).max(Vec2::ZERO);
        let hi = a.max(b).max(c).ceil().min(Vec2::new(W as f32, H as f32));
        let ab = b - a;
        let ac = c - a;
        let area = ab.perp_dot(ac);
        if area.abs() < 0.001 {
            continue;
        }
        for j in lo.y as usize..hi.y as usize {
            for i in lo.x as usize..hi.x as usize {
                let d = Vec2::new(i as f32 + 0.5, j as f32 + 0.5) - a;
                let s = d.perp_dot(ac) / area;
                let t = ab.perp_dot(d) / area;
                if s >= 0. && t >= 0. && s + t <= 1. {
                    let [ya, yb, yc] = tri.map(|p| p[1]);
                    let height = ya + s * (yb - ya) + t * (yc - ya);
                    let pixel = &mut map[j * W + i];
                    *pixel = (*pixel).max((height * HEIGHT_SCALE).round() as u8);
                }
            }
        }
    }
    map
}
// Smooth, seeded patches in texture space. The smallest patch is several
// texels across so that scuffed paint stays quiet in motion at eye level.
fn mottling(i: usize, j: usize, size: usize, seed: u32) -> f32 {
    let value = |x: usize, z: usize| {
        let mut n =
            (x as u32).wrapping_mul(0x9e3779b9) ^ (z as u32).wrapping_mul(0x85ebca77) ^ seed;
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        (n >> 16) as f32 / 32768. - 1.
    };
    let smooth = |n: usize| {
        let t = (n % size) as f32 / size as f32;
        t * t * (3. - 2. * t)
    };
    let (x, z) = (i / size, j / size);
    let u = smooth(i);
    let row = |r| (1. - u) * value(x, r) + u * value(x + 1, r);
    let v = smooth(j);
    (1. - v) * row(z) + v * row(z + 1)
}

fn tile(i: usize, j: usize) -> [u8; 3] {
    let x = i as f32 / RES as f32 - 12.;
    let z = j as f32 / RES as f32 - 8.;
    let stripe = (z - 5.6).abs();
    let wash = mottling(i, j, 74, 0x7ab7);
    let fleck = mottling(i, j, 13, 0x222d);
    let grit = mottling(i, j, 4, 0x13ca);
    let texture = 10. * wash + 6. * fleck + 5. * grit;
    let scratch = (fleck + 0.6 * grit - 0.65).max(0.);
    let paint = |rgb: [u8; 3]| rgb.map(|v| (v as f32 + texture - 44. * scratch) as u8);
    const GOLD: [u8; 3] = [213, 165, 82];
    const WHITE: [u8; 3] = [225, 222, 202];
    if stripe <= 1.35 {
        if stripe > 1.29 {
            return paint(WHITE);
        }
        if (x + 6.).abs() < 0.08 || (x - 4.).abs() < 0.08 {
            return paint(GOLD);
        }
        if stripe < 0.035 && (x + 12.) % 1.5 < 0.68 {
            return paint(WHITE);
        }
        if stripe > 1.0 && i % RES < 3 {
            return paint(WHITE);
        }
        if (x + 7.25 + stripe).abs() < 0.105 && stripe < 0.72 {
            return paint(GOLD);
        }
        // Foot traffic has worn two pale paths through the old blue-grey coating.
        let track = (1. - (stripe - 0.32 + 0.07 * wash).abs() * 2.6).max(0.);
        let wear = 0.05 + 0.18 * track + 0.27 * scratch;
        let lane = if (-6.0..=4.0).contains(&x) {
            [65., 85., 88.]
        } else {
            [79., 93., 95.]
        };
        return lane.map(|v| (v + texture + (151. - v) * wear) as u8);
    }
    // Painted safety markings around the plinths.
    let dx = (x.abs() - 2.).abs();
    let dz = (z + 2.).abs();
    if (1.10..1.21).contains(&dx.max(dz)) {
        if (x + z).rem_euclid(0.46) < 0.23 {
            return paint(GOLD);
        }
        return paint([49, 52, 51]);
    }
    if x.abs() > 11.55 || z.abs() > 7.55 {
        return paint([87, 91, 87]);
    }
    let u = i % (2 * RES);
    let v = j % (2 * RES);
    if u < 2 || v < 2 {
        return [100, 101, 98];
    }
    if u == 2 || v == 2 {
        return [184, 182, 173];
    }

    if (u.abs_diff(RES).abs_diff(RES - 7) < 2) && (v.abs_diff(RES).abs_diff(RES - 7) < 2) {
        return [84, 84, 79];
    }
    let bay = ((i / (2 * RES) * 17 + j / (2 * RES) * 23) % 7) as f32;
    let seam = u.min(2 * RES - u).min(v.min(2 * RES - v)) as f32;
    let grime = (1. - seam / 8.).max(0.) * (8. + 5. * fleck);
    let patina = (1. - (dx.max(dz) - 1.) * 0.95 + 0.3 * wash).clamp(0., 1.);
    let tone = bay + texture - grime - 4. * scratch;
    [
        (176. + tone - 10. * patina) as u8,
        (153. + tone - 12. * patina) as u8,
        (132. + tone - 14. * patina) as u8,
    ]
}
pub fn pad(y: &Yard) -> (Mesh, Image, Image) {
    let heights = shadow_heights(y);
    let mask: Vec<u8> = heights.iter().map(|&h| u8::from(h != 0)).collect();
    let mut pixels = Vec::with_capacity(W * H * 4);
    for j in 0..H {
        for i in 0..W {
            let rgb = tile(i, j);
            let k = j * W + i;
            let m = if i > 0 && i < W - 1 && j > 0 && j < H - 1 {
                (mask[k] + mask[k - 1] + mask[k + 1] + mask[k - W] + mask[k + W]) as f32 / 5.
            } else {
                mask[k] as f32
            };
            // Contact falloff keeps the heavy cast bases anchored in direct sun.
            let dx = ((i as f32 / RES as f32 - 12.).abs() - 2.).abs();
            let dz = (j as f32 / RES as f32 - 6.).abs();
            let ao = 1. - 0.38 * (1. - (dx.max(dz) - 0.97) / 0.19).clamp(0., 1.).powi(2);
            for (v, dim) in rgb.into_iter().zip([0.53, 0.43, 0.30]) {
                pixels.push((v as f32 * ao * (1. - m * dim)) as u8);
            }
            pixels.push(255);
        }
    }
    let usage = RenderAssetUsages::RENDER_WORLD;
    let tex = Image::new(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        usage,
    );
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, usage)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [-12., 0., -8.],
                [-12., 0., 8.],
                [12., 0., 8.],
                [-12., 0., -8.],
                [12., 0., 8.],
                [12., 0., -8.],
            ],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 6])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            vec![[0., 0.], [0., 1.], [1., 1.], [0., 0.], [1., 1.], [1., 0.]],
        );
    let shadows = Image::new(
        tex.texture_descriptor.size,
        TextureDimension::D2,
        heights,
        TextureFormat::R8Unorm,
        usage,
    );
    (mesh, tex, shadows)
}
