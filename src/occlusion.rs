//! Static object-space ambient visibility for the workshop machines.
//! Only the padded, local machine bounds occupy the texture. The receiver
//! samples clearance at two distances along its outward geometric normal.
use crate::motion::Block;
use bevy::{
    image::ImageSampler,
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
};

// Distances in texture cells. One more cell of white padding than the
// distance cutoff avoids edge clamping artifacts on unrelated structures.
const RANGE: f32 = 4.;
const BORDER: f32 = RANGE + 1.;

// Nearest squared distance to one edge, including its two endpoints.
fn edge_distance(q: Vec3, edge: Vec3, inv_len_sq: f32) -> f32 {
    (q - edge * (q.dot(edge) * inv_len_sq).clamp(0., 1.)).length_squared()
}

fn stamp(data: &mut [f32], size: UVec3, [a, b, c]: [Vec3; 3]) {
    let (ab, bc, ca) = (b - a, c - b, a - c);
    let Some(n) = ab.cross(bc).try_normalize() else {
        return;
    };
    let sides = [ab, bc, ca].map(|e| n.cross(e));
    let inv = [ab, bc, ca].map(|e| e.length_squared().recip());
    let pad = Vec3::splat(RANGE);
    let lo = (a.min(b).min(c) - pad).max(Vec3::ZERO).as_uvec3();
    let hi = (a.max(b).max(c) + pad).ceil().as_uvec3().min(size);
    for z in lo.z..hi.z {
        for y in lo.y..hi.y {
            let row = (z * size.y + y) * size.x;
            for x in lo.x..hi.x {
                let pixel = &mut data[(row + x) as usize];
                let p = Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5);
                let pa = p - a;
                let plane = n.dot(pa);
                if plane * plane >= *pixel {
                    continue;
                }
                let pb = p - b;
                let pc = p - c;
                let d2 =
                    if sides[0].dot(pa) >= 0. && sides[1].dot(pb) >= 0. && sides[2].dot(pc) >= 0. {
                        plane * plane
                    } else {
                        edge_distance(pa, ab, inv[0])
                            .min(edge_distance(pb, bc, inv[1]))
                            .min(edge_distance(pc, ca, inv[2]))
                    };
                *pixel = (*pixel).min(d2);
            }
        }
    }
}

/// Build a narrow-band unsigned distance field. The returned vector stores
/// the world-space lower corner and cells per metre. The longest side is
/// capped at 192 interior cells even if a later machine is much larger.
pub(crate) fn clearance(points: &[[f32; 3]]) -> (Image, Vec4) {
    let (triangles, leftover) = points.as_chunks::<3>();
    debug_assert!(leftover.is_empty());
    let first = points
        .first()
        .copied()
        .map(Vec3::from_array)
        .unwrap_or(Vec3::ZERO);
    let (mut min, mut max) = (first, first);
    for &xyz in points {
        let p = Vec3::from_array(xyz);
        min = min.min(p);
        max = max.max(p);
    }
    let scale = 192. / (max - min).max_element().max(6.);
    let origin = min - Vec3::splat(BORDER / scale);
    let size = ((max - min) * scale).ceil().as_uvec3() + UVec3::splat(2 * BORDER as u32);
    let mut distances = vec![RANGE * RANGE; (size.x * size.y * size.z) as usize];
    for tri in triangles {
        stamp(
            &mut distances,
            size,
            tri.map(|p| (Vec3::from_array(p) - origin) * scale),
        );
    }
    let mut field = Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: size.z,
        },
        TextureDimension::D3,
        distances
            .into_iter()
            .map(|d| (d.sqrt() * (255. / RANGE)).round() as u8)
            .collect(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    field.sampler = ImageSampler::linear();
    (field, origin.extend(scale))
}

/// Contact under actual grounded footprints. The narrow machine bases
/// coincide with their collision boxes to within 5 mm. The elevated
/// crossbeam casts a sun shadow but must not leave a dark threshold.
pub(crate) fn floor_visibility(blocks: &[Block], w: usize, h: usize, resolution: usize) -> Vec<u8> {
    let mut visibility = vec![255; w * h];
    let center = Vec2::new(w as f32, h as f32) * 0.5;
    let scale = resolution as f32;
    let width = 0.18 * scale;
    for b in blocks.iter().filter(|b| b.min.y <= 0.01 && b.max.y > 0.) {
        let low = b.min.xz() * scale + center;
        let high = b.max.xz() * scale + center;
        let lo = (low - Vec2::splat(width)).max(Vec2::ZERO).as_uvec2();
        let hi = (high + Vec2::splat(width))
            .ceil()
            .as_uvec2()
            .min(UVec2::new(w as u32, h as u32));
        for z in lo.y..hi.y {
            for x in lo.x..hi.x {
                let p = Vec2::new(x as f32, z as f32) + Vec2::splat(0.5);
                let falloff = (1. - p.distance(p.clamp(low, high)) / width).max(0.);
                let value = (255. * (1. - 0.29 * falloff * falloff)).round() as u8;
                let k = z as usize * w + x as usize;
                visibility[k] = visibility[k].min(value);
            }
        }
    }
    visibility
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearance_has_no_winding_dependency_and_ignores_collapsed_faces() {
        let p = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let (a, _) = clearance(&p);
        let (b, _) = clearance(&[p[2], p[1], p[0], p[1], p[1], p[1]]);
        assert_eq!(a.data, b.data);
        let pixels = a.data.unwrap();
        assert!(pixels.iter().any(|v| *v < 40));
        assert_eq!(pixels[0], 255);
    }

    #[test]
    fn recess_closes_the_near_probe_but_an_open_plane_does_not() {
        let size = UVec3::splat(12);
        let mut data = vec![RANGE * RANGE; 12 * 12 * 12];
        stamp(&mut data, size, [Vec3::ZERO, Vec3::X * 15., Vec3::Y * 15.]);
        // Probe 2.5 cells above the face, half a cell from a side wall.
        let k = (2 * 12 + 4) * 12;
        assert_eq!(data[k], 6.25);
        stamp(&mut data, size, [Vec3::ZERO, Vec3::Z * 15., Vec3::Y * 15.]);
        assert_eq!(data[k], 0.25);
        assert_eq!(data[k + 4], 6.25);
    }

    #[test]
    fn both_machine_bases_register_but_the_aisle_stays_clear() {
        let mut yard = crate::yard::Yard::default();
        crate::machines::machines(&mut yard);
        let (field, grid) = clearance(&yard.points);
        let size = field.texture_descriptor.size;
        let pixels = field.data.unwrap();
        let sample = |x| {
            let p = ((Vec3::new(x, 0., -2.) - grid.truncate()) * grid.w).as_uvec3();
            pixels[((p.z * size.height + p.y) * size.width + p.x) as usize]
        };
        assert!(sample(-2.) < 40 && sample(2.) < 40);
        assert_eq!(sample(0.), 255);
    }

    #[test]
    fn only_grounded_contacts_darken_and_overlaps_do_not_stack() {
        let b = Block::new(Vec3::Y * 0.5, Vec3::ONE);
        let tall = Block::new(Vec3::Y * 2., Vec3::ONE);
        let one = floor_visibility(&[b], 128, 128, 64);
        assert_eq!(one, floor_visibility(&[b, b, tall], 128, 128, 64));
        assert!(
            floor_visibility(&[tall], 128, 128, 64)
                .iter()
                .all(|&v| v == 255)
        );
        let row = &one[64 * 128..65 * 128];
        assert!(row[96] < row[101] && row[101] < row[109]);
        assert_eq!(row[109], 255);
    }
}
