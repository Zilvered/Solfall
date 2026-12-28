//! Graphics choices share the versioned player settings slot, never a world save.
use super::Settings;
use crate::storage::{self, Loaded, Slot};
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Potato,
    Low,
    Medium,
    High,
    Ultra,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aa {
    Off,
    Fxaa,
    Msaa4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Filter {
    Hardware,
    Gaussian,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Video {
    pub preset: Preset,
    pub aa: Aa,
    pub hdr: bool,
    pub vsync: bool,
    pub shadows: bool,
    pub shadow_size: u32,
    pub shadow_distance: u32,
    pub cascades: u32,
    pub filter: Filter,
    pub detail_distance: u32,
    pub grass_distance: u32,
    pub vegetation_shadows: bool,
}

impl Default for Video {
    fn default() -> Self {
        Self::preset(Preset::High)
    }
}

impl Video {
    pub const fn preset(preset: Preset) -> Self {
        let high = Self {
            preset,
            aa: Aa::Msaa4,
            hdr: true,
            vsync: true,
            shadows: true,
            shadow_size: 2048,
            shadow_distance: 32,
            cascades: 2,
            filter: Filter::Gaussian,
            detail_distance: 155,
            grass_distance: 155,
            vegetation_shadows: true,
        };
        match preset {
            Preset::Potato => Self {
                aa: Aa::Off,
                hdr: false,
                shadows: false,
                shadow_size: 512,
                shadow_distance: 16,
                cascades: 1,
                filter: Filter::Hardware,
                detail_distance: 75,
                grass_distance: 0,
                vegetation_shadows: false,
                ..high
            },
            Preset::Low => Self {
                aa: Aa::Off,
                hdr: false,
                shadow_size: 1024,
                filter: Filter::Hardware,
                detail_distance: 100,
                grass_distance: 80,
                vegetation_shadows: false,
                ..high
            },
            Preset::Medium => Self {
                aa: Aa::Fxaa,
                shadow_size: 1024,
                detail_distance: 130,
                grass_distance: 100,
                ..high
            },
            Preset::High | Preset::Custom => high,
            Preset::Ultra => Self {
                shadow_size: 4096,
                shadow_distance: 75,
                cascades: 3,
                detail_distance: 250,
                ..high
            },
        }
    }

    /// Keep child settings intact while their effect is switched off.
    pub fn normalize(&mut self) {
        // Round down to a supported power of two before allocating a shadow map.
        self.shadow_size = 1 << self.shadow_size.clamp(512, 4096).ilog2();
        self.shadow_distance = self.shadow_distance.clamp(10, 300);
        self.cascades = self.cascades.clamp(1, 4);
        self.detail_distance = self.detail_distance.clamp(75, 500);
        self.grass_distance = self.grass_distance.min(155);
        if *self != Self::preset(self.preset) {
            self.preset = Preset::Custom;
        }
    }
}

fn settings(root: &Path) -> io::Result<Loaded<Settings>> {
    storage::load(root, Slot::Settings, Settings::VERSION, Settings::decode)
}

pub fn load(root: &Path) -> io::Result<Loaded<Video>> {
    let Loaded { value, backup } = settings(root)?;
    let video = value.graphics.unwrap_or_else(|| {
        let preset = if value.low_graphics {
            Preset::Low
        } else {
            Preset::High
        };
        let mut video = Video::preset(preset);
        video.vsync = value.vsync;
        video.normalize();
        video
    });
    Ok(Loaded {
        value: video,
        backup,
    })
}

pub fn save(root: &Path, video: Video) -> io::Result<()> {
    update(root, |s| s.graphics = Some(video))
}

pub fn pause_settings(root: &Path) -> io::Result<Settings> {
    Ok(settings(root)?.value)
}

pub fn save_focus_pause(root: &Path, value: bool) -> io::Result<()> {
    update(root, |s| s.pause_on_focus_loss = value)
}

pub fn save_tutorial(root: &Path, value: bool) -> io::Result<()> {
    update(root, |s| s.tutorial = value)
}

pub fn save_footsteps(root: &Path, value: f32) -> io::Result<()> {
    update(root, |s| s.footstep_volume = value)
}

fn update(root: &Path, edit: impl FnOnce(&mut Settings)) -> io::Result<()> {
    let mut current = match settings(root) {
        Ok(Loaded { value, backup: 0 }) => value,
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Recover the settings backup before saving preferences",
            ));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Settings::default(),
        Err(e) => return Err(e),
    };
    edit(&mut current);
    storage::save(
        root,
        Slot::Settings,
        Settings::VERSION,
        &current.encode()?,
        Settings::decode,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Action;
    use bevy::prelude::KeyCode;
    use std::{fs, path::PathBuf};

    fn temp_dir() -> PathBuf {
        let mut id = 0;
        loop {
            let root =
                std::env::temp_dir().join(format!("solfall-video-{}-{id}", std::process::id()));
            match fs::create_dir(&root) {
                Ok(()) => return root,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => id += 1,
                Err(e) => panic!("{e}"),
            }
        }
    }

    #[test]
    fn muted_steps_survive_a_graphics_change_and_keep_the_existing_preset() {
        let root = temp_dir();
        let low = Video::preset(Preset::Potato);
        save(&root, low).unwrap();
        save_footsteps(&root, 0.).unwrap();
        assert_eq!(load(&root).unwrap().value, low);
        save(&root, Video::preset(Preset::High)).unwrap();
        assert_eq!(pause_settings(&root).unwrap().footstep_volume, 0.);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tutorial_choice_survives_volume_and_graphics_edits() {
        assert!(Settings::decode(b"{}").unwrap().tutorial);
        let root = temp_dir();
        assert!(Settings::decode(b"{}").unwrap().pause_on_focus_loss);
        save_focus_pause(&root, false).unwrap();
        save_tutorial(&root, false).unwrap();
        save_footsteps(&root, 0.25).unwrap();
        let low = Video::preset(Preset::Low);
        save(&root, low).unwrap();
        assert!(!pause_settings(&root).unwrap().tutorial);
        save_tutorial(&root, true).unwrap();
        let s = pause_settings(&root).unwrap();
        assert!(s.tutorial);
        assert!(!s.pause_on_focus_loss);
        assert_eq!(s.footstep_volume, 0.25);
        assert_eq!(s.graphics, Some(low));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn first_save_creates_the_settings_slot() {
        let root = temp_dir();
        assert_eq!(load(&root).unwrap_err().kind(), io::ErrorKind::NotFound);
        let video = Video::preset(Preset::Potato);
        save(&root, video).unwrap();
        let saved = load(&root).unwrap();
        assert_eq!((saved.value, saved.backup), (video, 0));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn presets_round_trip_without_changing_effective_settings() {
        assert_eq!(Video::default(), Video::preset(Preset::High));
        for preset in [
            Preset::Potato,
            Preset::Low,
            Preset::Medium,
            Preset::High,
            Preset::Ultra,
            Preset::Custom,
        ] {
            let video = Video::preset(preset);
            assert_eq!(video.preset, preset);
            let settings = Settings {
                graphics: Some(video),
                ..Settings::default()
            };
            let loaded = Settings::decode(&settings.encode().unwrap()).unwrap();
            assert_eq!(loaded.graphics, Some(video));
        }
    }

    #[test]
    fn validation_bounds_custom_values_and_retains_disabled_shadow_choices() {
        let mut v = Video {
            shadows: false,
            shadow_size: 3072,
            shadow_distance: 0,
            cascades: u32::MAX,
            detail_distance: u32::MAX,
            grass_distance: u32::MAX,
            ..Video::default()
        };
        v.normalize();
        assert_eq!(v.preset, Preset::Custom);
        assert!(!v.shadows && v.vegetation_shadows);
        assert_eq!(
            (v.shadow_size, v.shadow_distance, v.cascades),
            (2048, 10, 4)
        );
        assert_eq!((v.detail_distance, v.grass_distance), (500, 155));
        v.shadow_size = 0;
        v.cascades = 0;
        v.shadow_distance = u32::MAX;
        v.detail_distance = 0;
        v.normalize();
        assert_eq!(
            (v.shadow_size, v.shadow_distance, v.cascades),
            (512, 300, 1)
        );
        assert_eq!(v.detail_distance, 75);
        v.shadow_size = u32::MAX;
        v.normalize();
        assert_eq!(v.shadow_size, 4096);
    }

    #[test]
    fn legacy_controls_and_audio_survive_graphics_changes() {
        let root = temp_dir();
        let old =
            br#"{"low_graphics":true,"vsync":false,"master_volume":0.25,"width":1920,"bindings":{"Jump":"U"}}"#;
        storage::save(&root, Slot::Settings, 1, old, Settings::decode).unwrap();
        let mut expected = Video::preset(Preset::Low);
        expected.vsync = false;
        expected.preset = Preset::Custom;
        assert_eq!(load(&root).unwrap().value, expected);

        let ultra = Video::preset(Preset::Ultra);
        save(&root, ultra).unwrap();
        let saved = settings(&root).unwrap().value;
        assert_eq!(saved.key(Action::Jump), KeyCode::KeyU);
        assert_eq!(saved.master_volume, 0.25);
        assert_eq!(saved.width, 1920);
        assert!(saved.vsync && !saved.low_graphics);
        assert_eq!(load(&root).unwrap().value, ultra);

        let primary = root.join("settings.sav");
        fs::write(&primary, b"damaged").unwrap();
        assert_eq!(load(&root).unwrap().backup, 1);
        assert_eq!(
            save(&root, ultra).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(primary).unwrap(), b"damaged");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unknown_formats_are_not_replaced() {
        let root = temp_dir();
        let future = br#"{"graphics":{"preset":"Future"}}"#;
        storage::save(&root, Slot::Settings, 1, future, |_| Ok(())).unwrap();
        let before = fs::read(root.join("settings.sav")).unwrap();
        assert_eq!(
            save(&root, Video::default()).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(root.join("settings.sav")).unwrap(), before);
        fs::remove_dir_all(root).unwrap();
    }
}
