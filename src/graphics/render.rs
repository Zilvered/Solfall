//! Live changes keep the player's camera, projection, fog and sun in place.
use super::Graphics;
use crate::{motion::EYE_HEIGHT, valley, yard};
use bevy::{
    core_pipeline::{core_3d::CORE_3D_DEPTH_FORMAT, fxaa::Fxaa, tonemapping::Tonemapping},
    pbr::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, ShadowFilteringMethod},
    prelude::*,
    render::{
        camera::CameraMainTextureUsages,
        render_resource::{
            TextureFormat, TextureFormatFeatureFlags as Flags, TextureFormatFeatures,
        },
        renderer::RenderAdapter,
        view::{ColorGrading, ViewTarget},
    },
    window::{PresentMode, PrimaryWindow},
};
use solfall::preferences::video::{Aa, Filter, Video};

pub(crate) fn supported(request: Video, adapter: Option<&RenderAdapter>) -> Video {
    let Some(adapter) = adapter else {
        return request;
    };
    constrain(
        request,
        adapter.limits().max_texture_dimension_2d,
        |format| adapter.get_texture_format_features(format),
    )
}

fn constrain(
    mut video: Video,
    max_size: u32,
    features: impl Fn(TextureFormat) -> TextureFormatFeatures,
) -> Video {
    if video.shadows {
        video.shadow_size = video.shadow_size.min(max_size);
    }
    let hdr = features(ViewTarget::TEXTURE_FORMAT_HDR);
    video.hdr &= hdr
        .allowed_usages
        .contains(CameraMainTextureUsages::default().0)
        && hdr.flags.contains(Flags::FILTERABLE | Flags::BLENDABLE);
    if video.aa == Aa::Msaa4 {
        let color = if video.hdr {
            hdr
        } else {
            features(TextureFormat::bevy_default())
        };
        // Only the color target resolves, but depth must match its sample count.
        if !color
            .flags
            .contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)
            || !features(CORE_3D_DEPTH_FORMAT)
                .flags
                .contains(Flags::MULTISAMPLE_X4)
        {
            video.aa = Aa::Fxaa;
        }
    }
    video.normalize();
    video
}

fn shadow_map(video: Video) -> DirectionalLightShadowMap {
    // Bevy allocates at least one layer even when there are no shadow casters.
    DirectionalLightShadowMap {
        size: if video.shadows {
            video.shadow_size as usize
        } else {
            512
        },
    }
}

fn sunlight(video: Video) -> impl Bundle {
    let distance = video.shadow_distance as f32;
    (
        DirectionalLight {
            shadows_enabled: video.shadows,
            shadow_normal_bias: match video.filter {
                Filter::Hardware => 0.85,
                Filter::Gaussian => 1.55,
            },
            shadow_depth_bias: 0.005,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: video.cascades as usize,
            minimum_distance: 0.035,
            first_cascade_far_bound: 8.0_f32.min(distance / video.cascades as f32),
            maximum_distance: distance,
            overlap_proportion: 0.15,
        }
        .build(),
    )
}

fn effects(video: Video) -> impl Bundle {
    // A quarter stop keeps the original midtone separation on the HDR path.
    let mut grade = ColorGrading::default();
    let tone = if video.hdr {
        grade.global.exposure = 0.25;
        Tonemapping::SomewhatBoringDisplayTransform
    } else {
        Tonemapping::None
    };
    (
        tone,
        grade,
        if video.aa == Aa::Msaa4 {
            Msaa::Sample4
        } else {
            Msaa::Off
        },
        Fxaa {
            enabled: video.aa == Aa::Fxaa,
            ..default()
        },
        match video.filter {
            Filter::Hardware => ShadowFilteringMethod::Hardware2x2,
            Filter::Gaussian => ShadowFilteringMethod::Gaussian,
        },
    )
}

fn set_vsync(mut windows: Query<&mut Window, With<PrimaryWindow>>, enabled: bool) {
    if let Ok(mut window) = windows.single_mut() {
        window.present_mode = if enabled {
            PresentMode::Fifo
        } else {
            PresentMode::AutoNoVsync
        };
    }
}

#[derive(Component)]
pub(crate) struct Applied(Video);

pub(crate) fn setup(
    mut commands: Commands,
    graphics: Res<Graphics>,
    valley: Option<Res<valley::Valley>>,
    windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let video = graphics.active;
    set_vsync(windows, video.vsync);
    commands.insert_resource(shadow_map(video));
    commands.spawn((
        sunlight(video),
        Transform::default().looking_to(-yard::SUN, Vec3::Y),
    ));
    let mut camera = commands.spawn((
        Camera3d::default(),
        Camera {
            hdr: video.hdr,
            ..default()
        },
        Applied(video),
        effects(video),
        Projection::Perspective(PerspectiveProjection {
            fov: 70_f32.to_radians(),
            near: 0.035,
            far: if valley.is_some() { 4000. } else { 500. },
            ..default()
        }),
        Transform::from_translation(yard::SPAWN + Vec3::Y * EYE_HEIGHT)
            .looking_to(Vec3::X, Vec3::Y),
    ));
    if valley.is_some() {
        camera.insert(valley::fog());
    }
}

pub(crate) fn apply(
    mut commands: Commands,
    graphics: Res<Graphics>,
    view: Single<(Entity, &mut Camera, &mut Applied)>,
    sun: Single<Entity, With<DirectionalLight>>,
    windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !graphics.is_changed() {
        return;
    }
    let (id, mut camera, mut applied) = view.into_inner();
    let old = applied.0;
    let video = graphics.active;
    if old == video {
        return;
    }
    applied.0 = video;
    if old.vsync != video.vsync {
        set_vsync(windows, video.vsync);
    }
    if old.aa != video.aa || old.hdr != video.hdr || old.filter != video.filter {
        camera.hdr = video.hdr;
        commands.entity(id).insert(effects(video));
    }
    if old.shadows != video.shadows || old.shadow_size != video.shadow_size {
        commands.insert_resource(shadow_map(video));
    }
    if old.shadows != video.shadows
        || old.filter != video.filter
        || old.cascades != video.cascades
        || old.shadow_distance != video.shadow_distance
    {
        commands.entity(*sun).insert(sunlight(video));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::WgpuFeatures;
    use solfall::preferences::video::Preset;

    #[test]
    fn fallback_checks_effective_color_resolve_and_depth_independently() {
        let high = Video::preset(Preset::High);
        let features =
            |format: TextureFormat| format.guaranteed_format_features(WgpuFeatures::empty());
        assert_eq!(constrain(high, 4096, features), high);
        for (format, flag) in [
            (ViewTarget::TEXTURE_FORMAT_HDR, Flags::MULTISAMPLE_RESOLVE),
            (CORE_3D_DEPTH_FORMAT, Flags::MULTISAMPLE_X4),
        ] {
            let video = constrain(high, 4096, |f| {
                let mut caps = features(f);
                if f == format {
                    caps.flags.remove(flag);
                }
                caps
            });
            assert_eq!(video.aa, Aa::Fxaa);
            assert!(video.hdr);
        }
        let ldr = constrain(high, 1536, |f| {
            let mut caps = features(f);
            if f == ViewTarget::TEXTURE_FORMAT_HDR {
                caps.flags = Flags::empty();
            }
            caps
        });
        assert!(!ldr.hdr);
        assert_eq!(ldr.aa, Aa::Msaa4);
        assert_eq!(ldr.shadow_size, 1024);

        // While off, the renderer only allocates a small inactive map.
        // Preserve the user's chosen resolution until they enable shadows.
        let off = Video {
            shadows: false,
            ..high
        };
        assert_eq!(constrain(off, 1024, features).shadow_size, 2048);
    }

    #[test]
    fn changing_profiles_keeps_camera_and_restores_shadows_and_sync() {
        let mut app = App::new();
        app.insert_resource(Graphics::for_launch(false))
            .add_systems(Startup, setup)
            .add_systems(Update, apply);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.update();
        let world = app.world_mut();
        let camera = world
            .query_filtered::<Entity, With<Camera3d>>()
            .single(world)
            .unwrap();
        let sun = world
            .query_filtered::<Entity, With<DirectionalLight>>()
            .single(world)
            .unwrap();
        world.get_mut::<Transform>(camera).unwrap().translation = Vec3::Y;
        world.resource_mut::<Graphics>().active = Video {
            aa: Aa::Fxaa,
            vsync: false,
            ..Video::preset(Preset::Potato)
        };
        app.update();
        let world = app.world_mut();
        assert!(!world.get::<Camera>(camera).unwrap().hdr);
        assert!(world.get::<Fxaa>(camera).unwrap().enabled);
        assert_eq!(*world.get::<Msaa>(camera).unwrap(), Msaa::Off);
        assert!(!world.get::<DirectionalLight>(sun).unwrap().shadows_enabled);
        assert_eq!(world.resource::<DirectionalLightShadowMap>().size, 512);
        assert_eq!(
            world.get::<Window>(window).unwrap().present_mode,
            PresentMode::AutoNoVsync
        );

        world.resource_mut::<Graphics>().active = Video::preset(Preset::High);
        app.update();
        let world = app.world();
        assert_eq!(world.get::<Transform>(camera).unwrap().translation, Vec3::Y);
        assert!(world.get::<Camera>(camera).unwrap().hdr);
        assert!(!world.get::<Fxaa>(camera).unwrap().enabled);
        assert_eq!(*world.get::<Msaa>(camera).unwrap(), Msaa::Sample4);
        assert!(world.get::<DirectionalLight>(sun).unwrap().shadows_enabled);
        assert_eq!(world.resource::<DirectionalLightShadowMap>().size, 2048);
        assert_eq!(
            world.get::<Window>(window).unwrap().present_mode,
            PresentMode::Fifo
        );
    }
}
