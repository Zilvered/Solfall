//! Graphics and controls share the player settings slot, separate from world saves.
use super::{Movement, Settings};
use crate::sound::Mix;
use crate::storage::{self, Loaded, SaveGuard, Slot};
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

pub fn save_audio(root: &Path, mix: Mix) -> io::Result<()> {
    let guard = SaveGuard::Unchanged(Slot::Settings.info(root)?);
    update_guarded(root, guard, |s| {
        s.master_volume = mix.master_volume;
        s.footstep_volume = mix.footstep_volume;
        s.gathering_volume = mix.gathering_volume;
        s.machinery_volume = mix.machinery_volume;
        s.interaction_volume = mix.interaction_volume;
        s.warning_volume = mix.warning_volume;
        Ok(())
    })
}

pub fn save_movement(root: &Path, movement: Movement) -> io::Result<()> {
    let guard = SaveGuard::Unchanged(Slot::Settings.info(root)?);
    update_guarded(root, guard, |s| movement.apply_to(s))
}

fn update(root: &Path, edit: impl FnOnce(&mut Settings)) -> io::Result<()> {
    update_guarded(root, SaveGuard::Any, |s| {
        edit(s);
        Ok(())
    })
}

fn update_guarded(
    root: &Path,
    guard: SaveGuard,
    edit: impl FnOnce(&mut Settings) -> io::Result<()>,
) -> io::Result<()> {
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
    edit(&mut current)?;
    storage::save_guarded(
        root,
        Slot::Settings,
        Settings::VERSION,
        &current.encode()?,
        guard,
        Settings::decode,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::{Action, BindError};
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
    fn a_legacy_mix_and_unrelated_preferences_survive_audio_changes() {
        let root = temp_dir();
        let initial = Settings::decode(br#"{"master_volume":0.3,"footstep_volume":0.1,"machinery_volume":0.7,"warning_volume":0.4,"voice_volume":0.2,"music_volume":0.6}"#).unwrap();
        let mut mix = Mix::from(&initial);
        assert_eq!((mix.gathering_volume, mix.interaction_volume), (1., 1.));
        assert_eq!(
            (
                mix.master_volume,
                mix.footstep_volume,
                mix.machinery_volume,
                mix.warning_volume
            ),
            (0.3, 0.1, 0.7, 0.4)
        );
        storage::save(
            &root,
            Slot::Settings,
            Settings::VERSION,
            &initial.encode().unwrap(),
            Settings::decode,
        )
        .unwrap();
        let low = Video::preset(Preset::Low);
        save(&root, low).unwrap();
        save_tutorial(&root, false).unwrap();
        mix.gathering_volume = 0.;
        mix.interaction_volume = 0.65;
        save_audio(&root, mix).unwrap();
        let saved = pause_settings(&root).unwrap();
        assert_eq!(Mix::from(&saved), mix);
        assert_eq!((saved.music_volume, saved.voice_volume), (0.6, 0.2));
        assert_eq!(saved.graphics, Some(low));
        assert!(!saved.tutorial);
        save_footsteps(&root, 0.8).unwrap();
        mix.footstep_volume = 0.8;
        assert_eq!(Mix::from(&pause_settings(&root).unwrap()), mix);
        fs::remove_dir_all(root).unwrap();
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
    fn movement_edits_preserve_the_latest_graphics_audio_and_pause_choices() {
        let root = temp_dir();
        let mut movement = Movement::default();
        save_movement(&root, movement).unwrap();
        movement.arrows().unwrap();
        movement.rebind(Action::Jump, KeyCode::KeyN).unwrap();
        movement
            .rebind(Action::Sprint, KeyCode::ShiftRight)
            .unwrap();
        save(&root, Video::preset(Preset::Potato)).unwrap();
        save_footsteps(&root, 0.31).unwrap();
        save_focus_pause(&root, false).unwrap();
        let mut expected = pause_settings(&root).unwrap();
        for action in Movement::ACTIONS {
            expected.rebind(action, movement.key(action)).unwrap();
        }
        save_movement(&root, movement).unwrap();
        assert_eq!(pause_settings(&root).unwrap(), expected);
        save_tutorial(&root, false).unwrap();
        assert_eq!(
            Movement::from_settings(&pause_settings(&root).unwrap()),
            movement
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn movement_uses_safe_defaults_for_legacy_world_keys_and_keeps_other_bindings() {
        let root = temp_dir();
        let old = br#"{"low_graphics":true,"master_volume":0.25,"bindings":{"Eat":"C","Jump":"U","Interact":"L","Debug":"F4","Smoothing":"F3"}}"#;
        storage::save(&root, Slot::Settings, 1, old, Settings::decode).unwrap();
        let mut expected = Settings::decode(old).unwrap();
        let mut movement = Movement::from_settings(&expected);
        assert_eq!(movement.key(Action::Jump), KeyCode::Space);
        assert_eq!(
            movement.rebind(Action::Jump, KeyCode::KeyL),
            Err(BindError::InUse(Action::Interact))
        );
        assert_eq!(pause_settings(&root).unwrap(), expected);
        expected.rebind(Action::Jump, KeyCode::Space).unwrap();
        save_movement(&root, movement).unwrap();
        assert_eq!(pause_settings(&root).unwrap(), expected);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mixed_legacy_keys_keep_valid_movement_and_read_only_shortcuts() {
        let root = temp_dir();
        let old = br#"{"bindings":{"Forward":"Up","Interact":"W","Jump":"U","Sprint":"Ctrl","Build":"Space"}}"#;
        storage::save(&root, Slot::Settings, 1, old, Settings::decode).unwrap();
        let original = pause_settings(&root).unwrap();
        let mut movement = Movement::from_settings(&original);
        assert_eq!(movement.key(Action::Forward), KeyCode::ArrowUp);
        assert_eq!(movement.key(Action::Sprint), KeyCode::ShiftLeft);
        assert_eq!(movement.key(Action::Jump), KeyCode::ArrowLeft);
        assert_eq!(pause_settings(&root).unwrap(), original);
        movement
            .rebind(Action::Sprint, KeyCode::ShiftRight)
            .unwrap();
        save_movement(&root, movement).unwrap();
        let saved = pause_settings(&root).unwrap();
        assert_eq!(saved.key(Action::Interact), KeyCode::KeyW);
        assert_eq!(saved.key(Action::Build), KeyCode::Space);
        assert_eq!(Movement::from_settings(&saved), movement);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exhausted_legacy_keys_use_session_defaults_without_overwriting_the_profile() {
        let root = temp_dir();
        let old = br#"{"bindings":{"Jump":"Ctrl","Interact":"Space","Inventory":"Right Shift",
            "Build":"Up","Remove":"Down","Rotate":"Left","Link":"Right","Journal":"L",
            "GatherGroup":"N","Scanner":"O","Recover":"Y","Debug":"Z"}}"#;
        storage::save(&root, Slot::Settings, 1, old, Settings::decode).unwrap();
        let original = pause_settings(&root).unwrap();
        let mut movement = Movement::from_settings(&original);
        assert_eq!(movement, Movement::default());
        movement.arrows().unwrap();
        assert_eq!(
            save_movement(&root, movement).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(pause_settings(&root).unwrap(), original);
        assert!(!root.join("settings.bak1").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stale_controls_cannot_overwrite_a_legacy_assignment_or_a_damaged_profile() {
        let root = temp_dir();
        let primary = root.join("settings.sav");
        let old = br#"{"bindings":{"Forward":"Up","Interact":"W"}}"#;
        storage::save(&root, Slot::Settings, 1, old, Settings::decode).unwrap();
        let original = fs::read(&primary).unwrap();
        let defaults = Movement::default();
        let mut loaded = Movement::from_settings(&pause_settings(&root).unwrap());
        let before = loaded;
        assert_eq!(loaded.wasd(), Err(BindError::InUse(Action::Interact)));
        assert_eq!(loaded.reset(), Err(BindError::InUse(Action::Interact)));
        assert_eq!(loaded, before);
        assert_eq!(
            save_movement(&root, defaults).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(fs::read(&primary).unwrap(), original);
        let backup = root.join("settings.bak1");
        assert!(!backup.exists());
        let duplicate = br#"{"bindings":{"Jump":"W"}}"#;
        storage::save(&root, Slot::Settings, 1, duplicate, |_| Ok(())).unwrap();
        let damaged = fs::read(&primary).unwrap();
        for has_backup in [true, false] {
            if !has_backup {
                fs::remove_file(&backup).unwrap();
            }
            assert_eq!(
                save_movement(&root, defaults).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
            assert_eq!(fs::read(&primary).unwrap(), damaged);
            if has_backup {
                assert_eq!(fs::read(&backup).unwrap(), original);
            }
        }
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
        assert_eq!(
            save_audio(&root, Mix::default()).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(fs::read(root.join("settings.sav")).unwrap(), before);
        fs::remove_dir_all(root).unwrap();
    }
}
