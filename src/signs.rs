//! Workshop and construction lettering. Rasterize each distinct mark once and batch all signs.
use bevy::{
    prelude::*,
    render::{
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    },
};
use std::collections::BTreeMap;
use swash::{
    FontRef,
    scale::{Render, ScaleContext, Source},
};

const FONT: &[u8] = include_bytes!("../assets/fonts/BarlowCondensed-SemiBold.ttf");
const SIDE: usize = 1024;

// Leave space between masks for the lower mip levels and include transparent
// pixels at every quad edge so filtering can soften the outer silhouette.
const GUTTER: usize = 20;
const BORDER: f32 = 3.;

#[derive(Debug, Clone, Copy)]
pub struct Sign<'a> {
    pub text: &'a str,
    /// Center of the line, halfway from baseline to cap height.
    pub p: Vec3,
    pub right: Vec3,
    pub height: f32,
    pub color: u32,
}

struct Glyph {
    origin: Vec2,
    size: Vec2,
    bearing: Vec2,
}

pub fn lettering(signs: &[Sign<'_>]) -> (Mesh, Image) {
    typeset(signs, 120., f32::INFINITY)
}

/// A smaller cap height keeps the whole editable alphabet in one texture.
/// Fit to the plaque using actual glyph advances, including wide letters.
pub fn plaques(signs: &[Sign<'_>], max_width: f32) -> (Mesh, Image) {
    typeset(signs, 72., max_width)
}

fn typeset(signs: &[Sign<'_>], cap: f32, max_width: f32) -> (Mesh, Image) {
    let tracking = cap * 0.10;
    let font = FontRef::from_index(FONT, 0).expect("Invalid Barlow Condensed font");
    let metrics = font.metrics(&[]);
    let ppem = cap * metrics.units_per_em as f32 / metrics.cap_height;
    let map = font.charmap();
    let advances = font.glyph_metrics(&[]).scale(ppem);
    let advance = |c| advances.advance_width(map.map(c)) + tracking;
    let mut context = ScaleContext::new();
    let mut scaler = context.builder(font).size(ppem).hint(false).build();
    let renderer = Render::new(&[Source::Outline]);

    // White RGB throughout the atlas prevents dark fringes under mip filtering.
    let mut pixels = [255, 255, 255, 0u8].repeat(SIDE * SIDE);
    let mut glyphs = BTreeMap::new();
    let (mut x, mut y, mut row_height) = (GUTTER, GUTTER, 0);
    for ch in signs.iter().flat_map(|sign| sign.text.chars()) {
        if ch.is_whitespace() || glyphs.contains_key(&ch) {
            continue;
        }
        let id = map.map(ch);
        assert_ne!(id, 0, "Missing sign glyph {ch:?}");
        let mask = renderer
            .render(&mut scaler, id)
            .expect("Missing sign outline");
        let place = mask.placement;
        let w = place.width as usize;
        let h = place.height as usize;
        if x + w + GUTTER > SIDE {
            x = GUTTER;
            y += row_height + 2 * GUTTER;
            row_height = 0;
        }
        assert!(
            x + w + GUTTER <= SIDE && y + h + GUTTER <= SIDE,
            "Yard lettering atlas full"
        );
        for (j, row) in mask.data.chunks_exact(w).enumerate() {
            for (i, &alpha) in row.iter().enumerate() {
                pixels[4 * ((y + j) * SIDE + x + i) + 3] = alpha;
            }
        }
        glyphs.insert(
            ch,
            Glyph {
                origin: Vec2::new(x as f32, y as f32) - BORDER,
                size: Vec2::new(w as f32, h as f32) + 2. * BORDER,
                bearing: Vec2::new(place.left as f32 - BORDER, place.top as f32 + BORDER),
            },
        );
        row_height = row_height.max(h);
        x += w + 2 * GUTTER;
    }

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut uvs = Vec::new();
    for s in signs {
        let right = s.right.normalize();
        let normal = right.cross(Vec3::Y);

        let width = s.text.chars().map(advance).sum::<f32>() - tracking;
        let scale = (s.height / cap).min(max_width / width.max(1.));
        let mut pen = s.p - (right * width + Vec3::Y * cap) * (0.5 * scale);
        let rgb = LinearRgba::from(Color::srgb_u8(
            (s.color >> 16) as u8,
            (s.color >> 8) as u8,
            s.color as u8,
        ));
        for ch in s.text.chars() {
            if let Some(g) = glyphs.get(&ch) {
                let top_left = pen + (right * g.bearing.x + Vec3::Y * g.bearing.y) * scale;
                // Texture rows run down. Preserve counterclockwise winding toward the reader.
                for corner in [
                    Vec2::ZERO,
                    Vec2::Y,
                    Vec2::ONE,
                    Vec2::ZERO,
                    Vec2::ONE,
                    Vec2::X,
                ] {
                    let local = g.size * corner;
                    let p = top_left + (right * local.x - Vec3::Y * local.y) * scale;
                    positions.push(p.to_array());
                    normals.push(normal.to_array());
                    colors.push([rgb.red, rgb.green, rgb.blue, 1.]);
                    uvs.push(((g.origin + local) / SIDE as f32).to_array());
                }
            }
            pen += right * (advance(ch) * scale);
        }
    }

    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    let atlas = Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    (mesh, atlas)
}

#[cfg(test)]
#[test]
fn letters_share_one_antialiased_atlas_and_spaces_emit_no_triangles() {
    let sign = Sign {
        text: "SOLFALL WORKSHOP YARD 01 SPRINT 1.65 M 2.0 M",
        p: Vec3::ZERO,
        right: Vec3::X,
        height: 0.75,
        color: 0xf6e6c0,
    };
    let (mesh, image) = lettering(&[sign]);
    assert_eq!(
        mesh.count_vertices(),
        6 * sign.text.chars().filter(|c| !c.is_whitespace()).count()
    );
    let bytes = image.data.as_deref().unwrap();
    assert_eq!(bytes.len(), SIDE * SIDE * 4);
    assert!(bytes.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
    assert!(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| (1..255).contains(&p[3]))
    );
    assert_eq!(&bytes[..4], &[255, 255, 255, 0]);
}
