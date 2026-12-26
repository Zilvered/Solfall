//! Small forward material for the static workshop. Reuse the floor bake for prop shadows.
use crate::yard::SUN;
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
    #[uniform(0)]
    sun: Vec4,
    #[texture(1)]
    #[sampler(2)]
    shadows: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    grain: Handle<Image>,
    #[uniform(5)]
    field_grid: Vec4,
    #[texture(6, dimension = "3d")]
    #[sampler(7)]
    field: Handle<Image>,
}

impl Finish {
    pub fn new(
        shadows: Image,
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
        grain.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        Self {
            sun: SUN.extend(crate::platform::HEIGHT_SCALE),
            shadows: images.add(shadows),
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
