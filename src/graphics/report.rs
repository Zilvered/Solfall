//! Read the actual render components independently of the requested profile.
use super::{Graphics, Panel, Preset};
use crate::valley::VegetationStats;
use bevy::{
    core_pipeline::fxaa::Fxaa,
    ecs::query::QuerySingleError,
    pbr::{CascadeShadowConfig, DirectionalLightShadowMap, ShadowFilteringMethod},
    prelude::*,
    window::PresentMode,
};
use serde_json::{Value, json};

type Effects = (
    &'static Camera,
    &'static Msaa,
    &'static Fxaa,
    &'static ShadowFilteringMethod,
);

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct View<'w, 's> {
    panel: Res<'w, Panel>,
    graphics: Res<'w, Graphics>,
    map: Res<'w, DirectionalLightShadowMap>,
    camera: Query<'w, 's, Effects, With<Camera3d>>,
    sun: Query<'w, 's, (&'static DirectionalLight, &'static CascadeShadowConfig)>,
    vegetation: Option<Res<'w, VegetationStats>>,
}

impl View<'_, '_> {
    pub fn low(&self) -> bool {
        self.graphics.active.preset == Preset::Low
    }

    pub fn report(&self, window: &Window) -> Result<Value, QuerySingleError> {
        let (camera, msaa, fxaa, filter) = self.camera.single()?;
        let (sun, cascades) = self.sun.single()?;
        Ok(json!({
            "open":self.panel.open, "confirming":self.panel.remaining.is_some(),
            "selected":self.panel.selected as usize, "message":self.panel.message,
            "draft":self.panel.draft, "active":self.graphics.active,
            "samples":msaa.samples(), "fxaa":fxaa.enabled, "hdr":camera.hdr,
            "vsync":window.present_mode == PresentMode::Fifo,
            "shadows":sun.shadows_enabled, "shadow_size":self.map.size,
            "shadow_distance":cascades.bounds.last(), "cascades":cascades.bounds.len(),
            "filter":if *filter == ShadowFilteringMethod::Hardware2x2 {"Hardware"} else {"Gaussian"},
            "vegetation":self.vegetation.as_deref(),
        }))
    }
}
