//! The landscape has baked sunlight and sky fill. Receive cast shadows without
//! applying another lighting model to the vertex colors.
use bevy::{
    asset::{load_internal_asset, weak_handle},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderRef},
};

const SHADER: Handle<Shader> = weak_handle!("d26a4fc4-38ef-4c8e-822b-6a7dcc0baf83");

pub(super) type Landscape = ExtendedMaterial<StandardMaterial, SunShadow>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(super) struct SunShadow {}

impl MaterialExtension for SunShadow {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

pub(super) fn install(app: &mut App) {
    if app.is_plugin_added::<bevy::pbr::PbrPlugin>() {
        app.add_plugins(MaterialPlugin::<Landscape>::default());
        load_internal_asset!(app, SHADER, "ground.wgsl", Shader::from_wgsl);
    } else {
        // The windowless valley tests build meshes without a render sub-app.
        app.init_resource::<Assets<Landscape>>();
    }
    app.world_mut().resource_mut::<Assets<Landscape>>().insert(
        &Handle::<Landscape>::default(),
        Landscape {
            base: StandardMaterial {
                unlit: true,
                fog_enabled: true,
                cull_mode: None,
                ..default()
            },
            extension: SunShadow {},
        },
    );
}
