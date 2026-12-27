//! Low-poly construction helpers. Meshes are cached per station and facing.
//! Model colours are sRGB. Per-face directional light is baked in linear RGB.
pub(super) use crate::machines::{
    BAND, BRASS, COPPER, DEEP, EDGE, IRON, LIP, OXIDE, RED, STEEL, TEAL,
};
pub(super) use bevy::math::Vec3 as V;
use bevy::{
    prelude::*,
    render::{render_asset::RenderAssetUsages, render_resource::PrimitiveTopology},
};
use std::f32::consts::TAU;
pub(super) const DARK: u32 = 0x1b2026;
pub(super) const IVORY: u32 = 0xf0dbb0;
pub(super) const WOOD: u32 = 0x976443;
pub(super) const GRAIN: u32 = 0xbb8657;
pub(super) const FIRE: u32 = 0xffa444;

#[derive(Default)]
pub(super) struct Shape {
    pub triangles: Vec<([V; 3], u32)>,
}

impl Shape {
    pub fn face(&mut self, a: V, b: V, c: V, d: V, color: u32) {
        self.triangles
            .extend([([a, b, c], color), ([c, d, a], color)]);
    }

    pub fn slab(&mut self, p: V, s: V, c: u32) {
        self.box_q(p, s, Quat::IDENTITY, c);
    }

    pub fn box_q(&mut self, p: V, size: V, q: Quat, color: u32) {
        let x = q * V::X * size.x * 0.5;
        let y = q * V::Y * size.y * 0.5;
        let z = q * V::Z * size.z * 0.5;
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            self.face(
                p + a - b - c,
                p + a + b - c,
                p + a + b + c,
                p + a - b + c,
                color,
            );
            self.face(
                p - a - b - c,
                p - a - b + c,
                p - a + b + c,
                p - a + b - c,
                color,
            );
        }
    }

    /// Square bar, oriented along the supplied endpoints.
    pub fn bar(&mut self, a: V, b: V, width: f32, color: u32) {
        if let Some(dir) = (b - a).try_normalize() {
            self.box_q(
                (a + b) * 0.5,
                V::new(width, a.distance(b), width),
                Quat::from_rotation_arc(V::Y, dir),
                color,
            );
        }
    }

    pub fn rod(&mut self, a: V, b: V, r: f32, color: u32) {
        let d = b - a;
        if let Some(axis) = d.try_normalize() {
            self.disc((a + b) * 0.5, axis, r, d.length(), color);
        }
    }

    pub fn disc(&mut self, p: V, axis: V, r: f32, length: f32, color: u32) {
        let d = length * 0.5;
        let sides = if r > 0.26 {
            20
        } else if r > 0.07 {
            12
        } else {
            6
        };
        self.turn(
            p,
            axis,
            sides,
            &[
                (-d, 0., color),
                (-d, r, color),
                (d, r, color),
                (d, 0., color),
            ],
        );
    }

    /// Revolve an axial profile. Each point holds axial offset, radius and
    /// finish on the segment ending at that point.
    pub fn turn(&mut self, p: V, axis: V, sides: usize, profile: &[(f32, f32, u32)]) {
        self.sweep(p, axis, axis, sides, profile);
    }

    /// A sloping utility can follow its span while both end faces stay
    /// vertical against the mounting plates.
    pub fn sweep(&mut self, p: V, axis: V, normal: V, sides: usize, profile: &[(f32, f32, u32)]) {
        let q = Quat::from_rotation_arc(V::Y, normal);
        let spoke = |i| {
            let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
            q * V::new(c, 0., -s)
        };
        let mut u = spoke(0);
        for i in 1..=sides {
            let v = spoke(i % sides);
            for pair in profile.windows(2) {
                let (a, r, _) = pair[0];
                let (b, t, c) = pair[1];
                let lo = p + axis * a;
                let hi = p + axis * b;
                if r > 0. {
                    self.triangles
                        .push(([lo + u * r, lo + v * r, hi + v * t], c));
                }
                if t > 0. {
                    self.triangles
                        .push(([lo + u * r, hi + v * t, hi + u * t], c));
                }
            }
            u = v;
        }
    }

    pub fn mesh(&self, sun: V, ghost: bool) -> Mesh {
        let n = self.triangles.len() * 3;
        let mut points = Vec::with_capacity(n);
        let mut normals = Vec::with_capacity(n);
        let mut colors = Vec::with_capacity(n);
        let warm = V::new(0.97, 0.80, 0.64);
        let cool = V::new(0.45, 0.53, 0.62);
        for &([a, b, c], hex) in &self.triangles {
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let sky = 0.86 + 0.14 * normal.y;
            let sunlit = normal.dot(sun).max(0.);
            let color = LinearRgba::from(Color::srgb_u8(
                (hex >> 16) as u8,
                (hex >> 8) as u8,
                hex as u8,
            ));
            let base = V::new(color.red, color.green, color.blue);
            let edge = if matches!(hex, STEEL | EDGE | BAND | COPPER | BRASS) {
                0.065 * sunlit.powi(7)
            } else {
                0.
            };
            let rgb = if ghost {
                V::splat(0.51 + 0.44 * sunlit)
            } else if hex == FIRE {
                base * 1.45
            } else {
                base * (cool * sky + warm * sunlit) + warm * edge
            };
            points.extend([a.to_array(), b.to_array(), c.to_array()]);
            normals.extend([normal.to_array(); 3]);
            colors.extend([rgb.extend(1.).to_array(); 3]);
        }
        mesh(points, normals, colors)
    }
}

fn mesh(points: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, colors: Vec<[f32; 4]>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// A short soft-edged contact shadow. The outer rim is transparent to
/// avoid hard boundaries when adjacent stations share a foundation.
pub(super) fn shadow() -> Mesh {
    let mut p = Vec::new();
    let mut colors = Vec::new();
    for i in 0..16 {
        let corner = |j: i32, scale: f32| {
            let (s, c) = (TAU * (j % 16) as f32 / 16.).sin_cos();
            V::new(c, 0.0, s) * (scale / c.abs().max(s.abs()))
        };
        for (j, r, alpha) in [
            (i, 0.0, 0.57),
            (i + 1, 0.39, 0.46),
            (i, 0.39, 0.46),
            (i, 0.39, 0.46),
            (i + 1, 0.39, 0.46),
            (i + 1, 0.63, 0.),
            (i, 0.39, 0.46),
            (i + 1, 0.63, 0.),
            (i, 0.63, 0.),
        ] {
            p.push(corner(j, r).to_array());
            colors.push([0.02, 0.033, 0.057, alpha]);
        }
    }
    let normals = vec![V::Y.to_array(); p.len()];
    mesh(p, normals, colors)
}
