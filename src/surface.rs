//! One forward material for the painted deck and the workshop's colored geometry.
use bevy::{
    asset::{load_internal_asset, weak_handle},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        mesh::MeshVertexBufferLayoutRef,
        render_asset::RenderAssetUsages,
        render_resource::{
            AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderRef,
            SpecializedMeshPipelineError, TextureDimension, TextureFormat,
        },
    },
};

const SHADER: Handle<Shader> = weak_handle!("ffe0192a-cc7f-4c04-b6af-c35c1218c17b");
pub fn install(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Finish>::default());
    load_internal_asset!(app, SHADER, "workshop.wgsl", Shader::from_wgsl);
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Finish {
    #[texture(0)]
    #[sampler(1)]
    paint: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    grain: Handle<Image>,
    #[uniform(4)]
    field_grid: Vec4,
    #[texture(5, dimension = "3d")]
    #[sampler(6)]
    field: Handle<Image>,
}

impl Finish {
    pub fn new(
        paint: Image,
        (field, field_grid): (Image, Vec4),
        images: &mut Assets<Image>,
    ) -> Self {
        // A single repeated grain tile. Mip filtering removes glitter at distance.
        let mut state = 0x2489fe49u32;
        let mut data = Vec::with_capacity(128 * 128 * 4);
        for _ in 0..128 * 128 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            data.extend_from_slice(&state.to_le_bytes());
        }
        let mut grain = Image::new(
            Extent3d {
                width: 128,
                height: 128,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        mipmaps(&mut grain);
        pack_grain_normals(&mut grain);
        grain.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        Self {
            paint: images.add(paint),
            grain: images.add(grain),
            field_grid,
            field: images.add(field),
        }
    }
}

impl Material for Finish {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    // The hopper and pipe fittings have visible inside faces.
    fn specialize(
        _: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

// RGBA8 box filter for the fixed atlas, ground and noise tile. Cap the pyramid
// before glyphs can bleed into their neighbours at the far end of the yard.
pub fn mipmaps(image: &mut Image) {
    let (mut w, mut h) = (image.width() as usize, image.height() as usize);
    let data = image.data.as_mut().expect("CPU generated RGBA image");
    assert_eq!(data.len(), 4 * w * h);
    data.reserve(data.len() / 3);
    let mut offset = 0;
    for _ in 0..5 {
        if w < 2 || h < 2 {
            break;
        }
        let start = data.len();
        for y in 0..h / 2 {
            for x in 0..w / 2 {
                let i = offset + (y * 2 * w + x * 2) * 4;
                for channel in 0..4 {
                    let top = i + channel;
                    let low = top + w * 4;
                    let sum = data[top] as u16
                        + data[top + 4] as u16
                        + data[low] as u16
                        + data[low + 4] as u16;
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        offset = start;
        w /= 2;
        h /= 2;
        image.texture_descriptor.mip_level_count += 1;
    }
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        anisotropy_clamp: 4,
        ..ImageSamplerDescriptor::linear()
    });
}

// Keep the original grain in B. Smooth across both repeat seams with [1 2 1] in
// each direction, then write negative central differences into RG. Sum
// unquantized slopes so distant mips stay neutral.
fn pack_grain_normals(image: &mut Image) {
    let side = image.width() as usize;
    assert_eq!(side, image.height() as usize);
    assert!(side.is_power_of_two());
    assert_eq!(image.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    let data = image.data.as_mut().expect("CPU generated grain");
    let mask = side - 1;
    let index = |x: usize, y: usize| (y & mask) * side + (x & mask);
    let height = |x, y| i64::from(data[4 * index(x, y) + 2]);
    let coords = |i| (side + i % side, side + i / side);
    let smooth: Vec<_> = (0..side * side)
        .map(|i| {
            let (x, y) = coords(i);
            let row = |j| height(x - 1, j) + 2 * height(x, j) + height(x + 1, j);
            row(y - 1) + 2 * row(y) + row(y + 1)
        })
        .collect();
    let mut slopes: Vec<_> = (0..side * side)
        .map(|i| {
            let (x, y) = coords(i);
            [
                smooth[index(x - 1, y)] - smooth[index(x + 1, y)],
                smooth[index(x, y - 1)] - smooth[index(x, y + 1)],
            ]
        })
        .collect();

    // Opposing kernels share one column (or row), reducing the peak from
    // 16 to 12 times the input range. Signed zero is exactly byte 128.
    let mut range = 12 * 255;
    let mut offset = 0;
    for level in 0..image.texture_descriptor.mip_level_count {
        let width = side >> level;
        if level != 0 {
            // Compact in place, always reading from the old row pair first.
            for y in 0..width {
                for x in 0..width {
                    let i = 2 * (y * 2 * width + x);
                    let j = i + 2 * width;
                    slopes[y * width + x] = std::array::from_fn(|c| {
                        slopes[i][c] + slopes[i + 1][c] + slopes[j][c] + slopes[j + 1][c]
                    });
                }
            }
            range *= 4;
        }
        for slope in &slopes[..width * width] {
            let pair = slope.map(|d| {
                let mag = (127 * d.abs() + range / 2) / range;
                (128 + d.signum() * mag) as u8
            });
            data[offset..offset + 2].copy_from_slice(&pair);
            offset += 4;
        }
    }
    debug_assert_eq!(offset, data.len());
}

#[cfg(test)]
mod normal_tests {
    use super::*;

    fn tile(size: u32, data: Vec<u8>) -> Image {
        let mut image = Image::new(
            Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::RENDER_WORLD,
        );
        mipmaps(&mut image);
        image
    }

    #[test]
    fn flat_height_has_no_direction_at_any_distance() {
        let mut image = tile(16, [13, 200, 47, 31].repeat(16 * 16));
        pack_grain_normals(&mut image);
        for &rgba in image.data.unwrap().as_chunks::<4>().0 {
            assert_eq!(rgba, [128, 128, 47, 31]);
        }
    }

    #[test]
    fn raised_corner_tilts_away_across_both_repeat_seams() {
        let mut bytes = vec![0; 8 * 8 * 4];
        bytes[2] = 255;
        let mut image = tile(8, bytes);
        pack_grain_normals(&mut image);
        let bytes = image.data.unwrap();
        let rg = |x: usize, y: usize| {
            let i = (y * 8 + x) * 4;
            [bytes[i], bytes[i + 1]]
        };
        assert_eq!(rg(0, 0), [128, 128]);
        assert_eq!(rg(1, 0), [170, 128]);
        assert_eq!(rg(7, 0), [86, 128]);
        assert_eq!(rg(0, 1), [128, 170]);
        assert_eq!(rg(0, 7), [128, 86]);
        assert_eq!(&bytes[bytes.len() - 4..][..2], &[128, 128]);
    }

    #[test]
    fn grain_retains_original_noise_and_rounds_once_per_level() {
        let mut state = 0x2489fe49u32;
        let bytes = (0..128 * 128)
            .flat_map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                state.to_le_bytes()
            })
            .collect();
        let original = tile(128, bytes).data.unwrap();
        let mut images = Assets::<Image>::default();
        let finish = Finish::new(
            Image::default(),
            (Image::default(), Vec4::ZERO),
            &mut images,
        );
        let grain = images.get(&finish.grain).unwrap();
        let ImageSampler::Descriptor(sampler) = &grain.sampler else {
            panic!("grain needs a repeating sampler");
        };
        assert!(matches!(sampler.address_mode_u, ImageAddressMode::Repeat));
        assert!(matches!(sampler.address_mode_v, ImageAddressMode::Repeat));
        let bytes = grain.data.as_ref().unwrap();
        assert_eq!(bytes.len(), original.len());
        for (a, b) in original
            .as_chunks::<4>()
            .0
            .iter()
            .zip(bytes.as_chunks::<4>().0)
        {
            assert_eq!(&a[2..], &b[2..]);
        }
        // Exact sum of the first 16 x 16 footprint. Recursively filtering
        // packed bytes would instead yield [128, 130] for this sample.
        let start = (128 * 128 + 64 * 64 + 32 * 32 + 16 * 16) * 4;
        assert_eq!(&bytes[start..start + 2], &[127, 129]);
    }
}
