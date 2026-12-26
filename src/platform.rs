//! Static deck markings and contact shading. The sun is evaluated per frame.
use crate::motion::Block;
use bevy::{
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    },
};
const RES: usize = 64;
const W: usize = 24 * RES;
const H: usize = 16 * RES;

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

pub fn pad(blocks: &[Block]) -> (Mesh, Image) {
    let visibility = crate::occlusion::floor_visibility(blocks, W, H, RES);
    let mut pixels = Vec::with_capacity(W * H * 4);
    for (k, ao) in visibility.into_iter().enumerate() {
        let rgb = tile(k % W, k / W);
        pixels.extend(rgb.map(|v| (u16::from(v) * u16::from(ao) / 255) as u8));
        pixels.push(255);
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
    (mesh, tex)
}
