//! Paint one static slab and project the yard onto it once. No shadow passes at runtime.
use crate::yard::{SUN, Yard};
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
fn shadow_mask(y: &Yard) -> Vec<u8> {
    let mut map = vec![0; W * H];
    let project = |v: [f32; 3]| {
        let p = Vec3::from_array(v);
        ((p - SUN * p.y).xz() + Vec2::new(12., 8.)) * RES as f32
    };
    for tri in y.points.chunks_exact(3) {
        let (a, b, c) = (project(tri[0]), project(tri[1]), project(tri[2]));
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
                    map[j * W + i] = 1;
                }
            }
        }
    }
    map
}
fn tile(i: usize, j: usize) -> [u8; 3] {
    let x = i as f32 / RES as f32 - 12.;
    let z = j as f32 / RES as f32 - 8.;
    let stripe = (z - 5.6).abs();
    const GOLD: [u8; 3] = [252, 180, 57];
    const WHITE: [u8; 3] = [240, 239, 210];
    if stripe <= 1.35 {
        if stripe > 1.29 {
            return WHITE;
        }
        if (x + 6.).abs() < 0.08 || (x - 4.).abs() < 0.08 {
            return GOLD;
        }
        if stripe < 0.035 && (x + 12.) % 1.5 < 0.68 {
            return WHITE;
        }
        if stripe > 1.0 && i % RES < 3 {
            return WHITE;
        }
        if (x + 7.25 + stripe).abs() < 0.105 && stripe < 0.72 {
            return GOLD;
        }
        if x >= -6. && x <= 4. {
            return [57, 104, 109];
        }
        return [75, 104, 111];
    }
    // Painted safety markings around the plinths.
    let dx = (x.abs() - 2.).abs();
    let dz = (z + 2.).abs();
    if (1.10..1.21).contains(&dx.max(dz)) {
        if (x + z).rem_euclid(0.46) < 0.23 {
            return GOLD;
        }
        return [45, 55, 57];
    }
    if x.abs() > 11.55 || z.abs() > 7.55 {
        return [84, 98, 99];
    }
    let u = i % (2 * RES);
    let v = j % (2 * RES);
    if u < 2 || v < 2 {
        return [100, 114, 116];
    }
    if u == 2 || v == 2 {
        return [189, 198, 191];
    }
    if (u == RES || v == RES) && (u + v) % 12 < 6 {
        return [128, 142, 142];
    }
    if (u.abs_diff(RES).abs_diff(RES - 7) < 2) && (v.abs_diff(RES).abs_diff(RES - 7) < 2) {
        return [82, 94, 95];
    }
    let t = (((i / 128) * 17 + (j / 128) * 23) % 7) as u8;
    [151 + t, 161 + t, 158 + t]
}
pub fn pad(y: &Yard) -> (Mesh, Image) {
    let mask = shadow_mask(y);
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
            for (v, dim) in rgb.into_iter().zip([0.40, 0.32, 0.25]) {
                pixels.push((v as f32 * (1. - m * dim)) as u8);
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
    (mesh, tex)
}
