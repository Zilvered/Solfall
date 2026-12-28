//! Inventory images share the exact geometry and face colors carried on belts.
//! Generate once per catalog item. The console owns handles, labels and sizing.
use bevy::{
    image::ImageSampler,
    prelude::Image,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
};
use solfall_sim::Item;

type Point = [f32; 3];
type Pixel = [u8; 4];
const SIDE: usize = 64;
const FULL: usize = SIDE * 2;
const LEVELS: u32 = 4;

/// A square, transparent sRGB icon. Cache its handle in the UI.
pub fn icon(item: Item) -> Image {
    image(Some(item), std::iter::empty())
}

/// Project the same colored triangles used in a machine or building mesh.
/// The caller caches the resulting image, so no camera or draw pass is needed.
pub fn model_icon(faces: impl IntoIterator<Item = ([Point; 3], u32)>) -> Image {
    image(None, faces)
}

fn image(item: Option<Item>, faces: impl IntoIterator<Item = ([Point; 3], u32)>) -> Image {
    let mut pixels = reduce(&raster(item, faces), FULL);
    let mut image = Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.as_flattened().to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    let data = image.data.as_mut().expect("CPU generated icon");
    data.reserve(SIDE * SIDE * 4 / 3);
    for level in 1..LEVELS {
        pixels = reduce(&pixels, SIDE >> (level - 1));
        data.extend_from_slice(pixels.as_flattened());
    }
    image.texture_descriptor.mip_level_count = LEVELS;
    image.sampler = ImageSampler::linear();
    image
}

// Fixed three-quarter view. Keep a real opening in wire and a clear path between contacts.
fn project([x, y, z]: Point) -> Point {
    let a = x * 0.5 + z * 0.866_025_4;
    [
        x * 0.866_025_4 - z * 0.5,
        y * 0.8 - a * 0.6,
        y * 0.6 + a * 0.8,
    ]
}

fn sub(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[i] - b[i])
}

fn surface(item: Option<Item>, a: Point, b: Point, c: Point, hex: u32) -> Option<Pixel> {
    let [x, y, z] = sub(b, a);
    let [u, v, w] = sub(c, a);
    let n = [y * w - z * v, z * u - x * w, x * v - y * u];
    if n[2] <= 1e-8 {
        return None;
    }
    // Broad upper-left light, with a small value lift on dark coal and rubber.
    let len = n[0].hypot(n[1]).hypot(n[2]);
    let light = 0.87 + (-0.27 * n[0] + 0.28 * n[1] + 0.08 * n[2]) / len;
    // Only these faces lose their light planes on the dark 16 px panel.
    // Raise diffuse light on the exposed facets and keep the belt rails matte.
    let lift = match item {
        Some(Item::Graphite) => 0.45,
        Some(Item::Belt) if hex == crate::palette::IRON => 0.40,
        Some(Item::Coal) => 0.33,
        Some(Item::CoalDust | Item::Charcoal) => 0.24,
        Some(Item::RawIron | Item::CrushedIron | Item::Wood) => 0.10,
        _ => 0.,
    };
    let light = light * (1. + lift * light.min(1.));
    let rgb = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
    let floor = (89. - f32::from(rgb[0].max(rgb[1]).max(rgb[2])) * 0.84).max(0.) * 0.6;
    let [r, g, b] = rgb.map(|v| ((f32::from(v) + floor) * light).round() as u8);
    Some([r, g, b, 255])
}

fn raster(item: Option<Item>, model: impl IntoIterator<Item = ([Point; 3], u32)>) -> Vec<Pixel> {
    let mut faces = Vec::new();
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    let mut add = |points: [Point; 3], color: Pixel| {
        for p in points {
            for i in 0..2 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        faces.push((points, color));
    };
    let mut triangle = |points: [Point; 3], hex| {
        // A quarter turn exposes the pipe bore and the split ends of charcoal.
        let p = points.map(|[x, y, z]| {
            if matches!(item, Some(Item::Pipe | Item::Charcoal)) {
                project([-z, y, x])
            } else {
                project([x, y, z])
            }
        });
        if let Some(color) = surface(item, p[0], p[1], p[2], hex) {
            add(p, color)
        }
    };
    if item == Some(Item::Water) {
        // Litres have no belt mesh. Use a separate water drop so a pail stays a tool.
        let rim = [
            [0., 1., 0.],
            [-0.33, 0.47, 0.],
            [-0.36, 0.26, 0.],
            [-0.24, 0.06, 0.],
            [0., -0.02, 0.],
            [0.24, 0.06, 0.],
            [0.36, 0.26, 0.],
            [0.33, 0.47, 0.],
        ];
        let shades = [
            0x87c5cd, 0x9cd4d3, 0x75b3c6, 0x5289a2, 0x487b98, 0x4d879d, 0x5e9eaf, 0x70b3c2,
        ];
        for (i, color) in shades.into_iter().enumerate() {
            add(
                [rim[i], rim[(i + 1) % rim.len()], [-0.1, 0.35, 0.]],
                [(color >> 16) as u8, (color >> 8) as u8, color as u8, 255],
            );
        }
    } else if let Some(item) = item {
        crate::cargo_models::cargo(item, |a, b, c, hex| triangle([a, b, c], hex));
    } else {
        for (points, hex) in model {
            triangle(points, hex);
        }
    }

    let mut pixels = vec![[0; 4]; FULL * FULL];
    let mut depth = vec![f32::NEG_INFINITY; FULL * FULL];
    let scale = (FULL - 12) as f32 / (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let to_screen = |p: Point| {
        [
            (p[0] - (lo[0] + hi[0]) * 0.5) * scale + SIDE as f32,
            ((lo[1] + hi[1]) * 0.5 - p[1]) * scale + SIDE as f32,
            p[2],
        ]
    };
    for (face, color) in faces {
        let [a, b, c] = face.map(to_screen);
        let [dx, dy, dz] = sub(b, a);
        let [ex, ey, ez] = sub(c, a);
        let area = dx * ey - dy * ex;
        if area.abs() < 1e-6 {
            continue;
        }
        let range = |i: usize| {
            let start = a[i].min(b[i]).min(c[i]).floor() as usize;
            let end = a[i].max(b[i]).max(c[i]).ceil() as usize;
            start..end.min(FULL)
        };
        for y in range(1) {
            for x in range(0) {
                let px = x as f32 + 0.5 - a[0];
                let py = y as f32 + 0.5 - a[1];
                let u = (px * ey - py * ex) / area;
                let v = (dx * py - dy * px) / area;
                if u < -1e-5 || v < -1e-5 || u + v > 1.00001 {
                    continue;
                }
                let z = a[2] + u * dz + v * ez;
                let i = y * FULL + x;
                if z > depth[i] {
                    depth[i] = z;
                    pixels[i] = color;
                }
            }
        }
    }
    pixels
}

// Straight-alpha RGBA. Weight each sample by coverage so transparent texels
// cannot darken the silhouettes when the UI scales down to 16 or 24 pixels.
fn reduce(pixels: &[Pixel], width: usize) -> Vec<Pixel> {
    let mut out = Vec::with_capacity(width * width / 4);
    for y in (0..width).step_by(2) {
        for x in (0..width).step_by(2) {
            let i = y * width + x;
            let group = [
                pixels[i],
                pixels[i + 1],
                pixels[i + width],
                pixels[i + width + 1],
            ];
            let mut rgb = [0_u32; 3];
            let mut alpha = 0;
            for p in group {
                let a = u32::from(p[3]);
                alpha += a;
                for c in 0..3 {
                    rgb[c] += u32::from(p[c]) * a;
                }
            }
            let [r, g, b] = rgb.map(|v| ((v + alpha / 2) / alpha.max(1)) as u8);
            out.push([r, g, b, ((alpha + 2) / 4) as u8]);
        }
    }
    pad_edges(&mut out, width / 2);
    out
}

// Bilinear sampling blends RGB before alpha. A fully transparent black texel
// next to an opaque edge would therefore produce a dark fringe at 24 px.
// Extend nearby colors at each mip while preserving every alpha value.
fn pad_edges(pixels: &mut [Pixel], width: usize) {
    let mut queue = Vec::with_capacity(pixels.len());
    queue.extend((0..pixels.len()).filter(|&i| pixels[i][3] != 0));
    let original = queue.len();
    let mut read = 0;
    while let Some(&i) = queue.get(read) {
        read += 1;
        let x = i % width;
        let from = pixels[i];
        let mut visit = |next: usize| {
            if pixels[next][3] == 0 {
                // The copied nonzero alpha doubles as a temporary visited flag.
                pixels[next] = from;
                queue.push(next);
            }
        };
        if x + 1 < width {
            visit(i + 1);
        }
        if x > 0 {
            visit(i - 1);
        }
        if i + width < width * width {
            visit(i + width);
        }
        if i >= width {
            visit(i - width);
        }
    }
    for &i in &queue[original..] {
        pixels[i][3] = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_unique_readable_16px_icons() {
        let mut seen = HashSet::new();
        for &item in Item::ALL {
            let image = icon(item);
            assert!(image.asset_usage.contains(RenderAssetUsages::MAIN_WORLD));
            let bytes = image.data.unwrap();
            let small = &bytes[4 * (64 * 64 + 32 * 32)..][..4 * 16 * 16];
            let pixels = small.as_chunks::<4>().0;
            let coverage = pixels.iter().map(|p| usize::from(p[3])).sum::<usize>();
            assert!(
                (25 * 255..205 * 255).contains(&coverage),
                "{item:?} coverage {coverage}"
            );
            assert!(pixels.iter().any(|p| p[3] > 0 && p[3] < 255));
            assert!(seen.insert(small.to_vec()), "duplicate icon for {item:?}");
            assert_eq!(bytes.len(), 4 * (64 * 64 + 32 * 32 + 16 * 16 + 8 * 8));
            assert_eq!(image.texture_descriptor.mip_level_count, LEVELS);
        }
    }

    #[test]
    fn linear_sampling_at_an_icon_edge_keeps_its_color() {
        let mut pixels = [[0; 4]; 9];
        pixels[4] = [160, 83, 43, 127];
        pad_edges(&mut pixels, 3);
        for (i, p) in pixels.iter().enumerate() {
            assert_eq!(&p[..3], &[160, 83, 43]);
            assert_eq!(p[3], if i == 4 { 127 } else { 0 });
        }
    }

    #[test]
    fn coverage_preserves_color_on_transparent_edges() {
        let pixels = [[132, 70, 38, 255], [0; 4], [0; 4], [0; 4]];
        assert_eq!(reduce(&pixels, 2), [[132, 70, 38, 64]]);
    }
}
