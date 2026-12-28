//! Player preferences travel separately from the world. Escape always backs out.
use bevy::prelude::{ButtonInput, KeyCode, KeyCode::*};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, MapAccess, Visitor, value::StringDeserializer},
};
use std::{fmt, io};

mod movement;
pub mod video;

pub use movement::Movement;

// One declaration keeps the menu order, input lookup and default keys aligned.
macro_rules! actions {
    ($($action:ident => $key:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
        pub enum Action { $($action),+ }

        impl Action {
            pub const ALL: &'static [Self] = &[$(Self::$action),+];
        }

        const DEFAULT_KEYS: [KeyCode; Action::ALL.len()] = [$($key),+];
    };
}

actions! {
    Forward => KeyW, Left => KeyA, Backward => KeyS, Right => KeyD,
    Jump => Space, Sprint => ShiftLeft, Interact => KeyE, Inventory => Tab,
    Build => KeyB, Remove => KeyQ, Rotate => KeyF, Link => KeyX,
    Journal => KeyJ, GatherGroup => KeyG, Scanner => KeyT,
    Recover => KeyR, Debug => F3, Smoothing => F4, TestPan => F5,
}

/// Physical key labels are also the stable names in the settings payload.
pub const MAPPABLE_KEYS: &[(KeyCode, &str)] = &[
    (KeyA, "A"),
    (KeyB, "B"),
    (KeyC, "C"),
    (KeyD, "D"),
    (KeyE, "E"),
    (KeyF, "F"),
    (KeyG, "G"),
    (KeyH, "H"),
    (KeyI, "I"),
    (KeyJ, "J"),
    (KeyK, "K"),
    (KeyL, "L"),
    (KeyM, "M"),
    (KeyN, "N"),
    (KeyO, "O"),
    (KeyP, "P"),
    (KeyQ, "Q"),
    (KeyR, "R"),
    (KeyS, "S"),
    (KeyT, "T"),
    (KeyU, "U"),
    (KeyV, "V"),
    (KeyW, "W"),
    (KeyX, "X"),
    (KeyY, "Y"),
    (KeyZ, "Z"),
    (Digit0, "0"),
    (Digit1, "1"),
    (Digit2, "2"),
    (Digit3, "3"),
    (Digit4, "4"),
    (Digit5, "5"),
    (Digit6, "6"),
    (Digit7, "7"),
    (Digit8, "8"),
    (Digit9, "9"),
    (Space, "Space"),
    (Tab, "Tab"),
    (Enter, "Enter"),
    (Backspace, "Backspace"),
    (ShiftLeft, "Shift"),
    (ShiftRight, "Right Shift"),
    (ControlLeft, "Ctrl"),
    (ControlRight, "Right Ctrl"),
    (ArrowLeft, "Left"),
    (ArrowRight, "Right"),
    (ArrowUp, "Up"),
    (ArrowDown, "Down"),
    (Home, "Home"),
    (End, "End"),
    (PageUp, "Page Up"),
    (PageDown, "Page Down"),
    (Insert, "Insert"),
    (Delete, "Delete"),
    (F1, "F1"),
    (F2, "F2"),
    (F3, "F3"),
    (F4, "F4"),
    (F5, "F5"),
    (F6, "F6"),
    (F7, "F7"),
    (F8, "F8"),
    (F9, "F9"),
    (F10, "F10"),
    (F11, "F11"),
    (F12, "F12"),
];

pub fn key_label(key: KeyCode) -> &'static str {
    if key == Escape {
        return "Esc";
    }
    MAPPABLE_KEYS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or("?", |pair| pair.1)
}

#[derive(Debug, Eq, PartialEq)]
pub enum BindError {
    Unsupported,
    InUse(Action),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub fov: f32,
    pub sensitivity: f32,
    pub smooth: bool,
    pub tutorial: bool,
    pub pause_on_focus_loss: bool,
    pub toggle_sprint: bool,
    pub low_graphics: bool,
    pub vsync: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphics: Option<video::Video>,
    pub fullscreen: bool,
    pub width: u32,
    pub height: u32,
    pub ui_scale: f32,
    pub master_volume: f32,
    pub footstep_volume: f32,
    pub gathering_volume: f32,
    pub interaction_volume: f32,
    pub music_volume: f32,
    pub machinery_volume: f32,
    pub voice_volume: f32,
    pub warning_volume: f32,
    #[serde(serialize_with = "save_bindings", deserialize_with = "load_bindings")]
    bindings: [KeyCode; Action::ALL.len()],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            fov: 70.,
            sensitivity: 0.12,
            smooth: true,
            tutorial: true,
            pause_on_focus_loss: true,
            toggle_sprint: false,
            low_graphics: false,
            vsync: true,
            graphics: None,
            fullscreen: false,
            width: 1280,
            height: 720,
            ui_scale: 1.,
            master_volume: 0.5,
            footstep_volume: 0.2,
            gathering_volume: 1.,
            interaction_volume: 1.,
            music_volume: 0.,
            machinery_volume: 1.,
            voice_volume: 1.,
            warning_volume: 1.,
            bindings: DEFAULT_KEYS,
        }
    }
}

impl Settings {
    pub const VERSION: u32 = 1;

    pub fn key(&self, action: Action) -> KeyCode {
        self.bindings[action as usize]
    }

    pub fn pressed(&self, keys: &ButtonInput<KeyCode>, action: Action) -> bool {
        keys.pressed(self.key(action))
    }

    pub fn just_pressed(&self, keys: &ButtonInput<KeyCode>, action: Action) -> bool {
        keys.just_pressed(self.key(action))
    }

    pub fn rebind(&mut self, action: Action, key: KeyCode) -> Result<(), BindError> {
        if !MAPPABLE_KEYS.iter().any(|&(k, _)| k == key) {
            return Err(BindError::Unsupported);
        }
        for &other in Action::ALL {
            if other != action && self.key(other) == key {
                return Err(BindError::InUse(other));
            }
        }
        self.bindings[action as usize] = key;
        Ok(())
    }

    pub fn reset_bindings(&mut self) {
        self.bindings = DEFAULT_KEYS;
    }

    /// Call after UI edits, before applying the settings to the game.
    pub fn normalize(&mut self) {
        fn bounded(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
            if value.is_finite() {
                value.clamp(min, max)
            } else {
                fallback
            }
        }
        let defaults = Self::default();
        self.fov = bounded(self.fov, 50., 95., defaults.fov);
        self.sensitivity = bounded(self.sensitivity, 0.03, 0.40, defaults.sensitivity);
        if let Some(graphics) = &mut self.graphics {
            graphics.normalize();
            self.vsync = graphics.vsync;
            self.low_graphics = !graphics.hdr && graphics.aa == video::Aa::Off;
        }
        self.width = self.width.clamp(800, 7680);
        self.height = self.height.clamp(500, 4320);
        self.ui_scale = bounded(self.ui_scale, 0.75, 2., defaults.ui_scale);
        for (value, fallback) in [
            (&mut self.master_volume, defaults.master_volume),
            (&mut self.footstep_volume, defaults.footstep_volume),
            (&mut self.gathering_volume, defaults.gathering_volume),
            (&mut self.interaction_volume, defaults.interaction_volume),
            (&mut self.music_volume, defaults.music_volume),
            (&mut self.machinery_volume, defaults.machinery_volume),
            (&mut self.voice_volume, defaults.voice_volume),
            (&mut self.warning_volume, defaults.warning_volume),
        ] {
            *value = bounded(*value, 0., 1., fallback);
        }
    }

    pub fn encode(&self) -> io::Result<Vec<u8>> {
        let mut saved = *self;
        saved.normalize();
        Ok(serde_json::to_vec(&saved)?)
    }

    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        // Serde also accepts positional arrays for structs, which would let a
        // damaged file silently reset all controls to defaults.
        if !bytes.trim_ascii_start().starts_with(b"{") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "expected settings object",
            ));
        }
        let mut settings: Self = serde_json::from_slice(bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        settings.normalize();
        Ok(settings)
    }
}

// Keep an array in hot input code, but use action names on disk so menu
// reordering never changes a player's controls.
fn save_bindings<S: Serializer>(
    bindings: &[KeyCode; Action::ALL.len()],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(
        Action::ALL
            .iter()
            .zip(bindings.iter().copied().map(key_label)),
    )
}

fn load_bindings<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[KeyCode; Action::ALL.len()], D::Error> {
    struct Bindings;
    impl<'de> Visitor<'de> for Bindings {
        type Value = [KeyCode; Action::ALL.len()];

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a map of actions to keyboard keys")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut bindings = DEFAULT_KEYS;
            let mut seen = [false; Action::ALL.len()];
            // Old settings can bind Eat to any key. Validate it with the other
            // bindings, then omit it from the active controls and future saves.
            let mut retired_key = None;
            while let Some((name, label)) = map.next_entry::<String, String>()? {
                let &(key, _) = MAPPABLE_KEYS
                    .iter()
                    .find(|(_, s)| *s == label)
                    .ok_or_else(|| M::Error::custom(format!("unsupported key {label}")))?;
                if name == "Eat" {
                    if retired_key.replace(key).is_some() {
                        return Err(M::Error::custom("duplicate action Eat"));
                    }
                    continue;
                }
                let action = Action::deserialize(StringDeserializer::<M::Error>::new(name))?;
                let i = action as usize;
                if seen[i] {
                    return Err(M::Error::custom(format!("duplicate action {action:?}")));
                }
                seen[i] = true;
                bindings[i] = key;
            }
            // Check the final assignment to allow valid swaps in a saved file.
            for (i, key) in bindings.iter().enumerate() {
                if bindings[..i].contains(key) || retired_key == Some(*key) {
                    return Err(M::Error::custom(format!(
                        "duplicate key {}",
                        key_label(*key)
                    )));
                }
            }
            Ok(bindings)
        }
    }
    deserializer.deserialize_map(Bindings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn defaults_preserve_controls_and_start_with_music_off() {
        let settings = Settings::default();
        assert_eq!(
            (settings.fov, settings.sensitivity, settings.smooth),
            (70., 0.12, true)
        );
        assert_eq!((settings.master_volume, settings.music_volume), (0.5, 0.));
        assert_eq!((settings.width, settings.height), (1280, 720));
        assert!(settings.vsync && !settings.low_graphics && !settings.fullscreen);
        assert_eq!(settings.key(Sprint), ShiftLeft);
        assert_eq!(settings.key(Recover), KeyR);
        assert_eq!(settings.key(Smoothing), F4);
        assert_eq!(settings.key(TestPan), F5);
        assert_eq!(
            Settings::decode(&settings.encode().unwrap()).unwrap(),
            settings
        );
    }

    #[test]
    fn remapping_controls_both_edges_and_held_keys() {
        let mut settings = Settings::default();
        let mut keys = ButtonInput::default();
        settings.rebind(Jump, ArrowUp).unwrap();
        keys.press(Space);
        assert!(!settings.pressed(&keys, Jump));
        keys.press(ArrowUp);
        assert!(settings.just_pressed(&keys, Jump));
        keys.clear();
        assert!(settings.pressed(&keys, Jump) && !settings.just_pressed(&keys, Jump));
        keys.release(ArrowUp);
        assert!(!settings.pressed(&keys, Jump));
        settings.reset_bindings();
        assert!(settings.pressed(&keys, Jump));
    }

    #[test]
    fn reserved_and_duplicate_keys_leave_bindings_intact() {
        let mut settings = Settings::default();
        assert_eq!(
            settings.rebind(Forward, Escape),
            Err(BindError::Unsupported)
        );
        assert_eq!(settings.rebind(Forward, KeyA), Err(BindError::InUse(Left)));
        assert_eq!(settings.rebind(Forward, KeyW), Ok(()));
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn swapped_keys_and_nondefault_settings_survive_restart() {
        let mut s = Settings::decode(br#"{"bindings":{"Right":"A","Left":"D"}}"#).unwrap();
        assert_eq!((s.key(Left), s.key(Right)), (KeyD, KeyA));
        s.toggle_sprint = true;
        s.low_graphics = true;
        s.vsync = false;
        s.fullscreen = true;
        s.width = 1920;
        s.height = 1080;
        s.music_volume = 0.3;
        s.ui_scale = 1.25;
        for &(key, label) in MAPPABLE_KEYS {
            assert_eq!(key_label(key), label);
            let action = Action::ALL
                .iter()
                .copied()
                .find(|&a| s.key(a) == key)
                .unwrap_or(Jump);
            s.rebind(action, key).unwrap();
            assert_eq!(Settings::decode(&s.encode().unwrap()).unwrap(), s);
        }
    }

    #[test]
    fn legacy_eat_binding_retires_without_moving_other_controls() {
        let mut defaults = Settings::decode(br#"{"bindings":{"Eat":"C"}}"#).unwrap();
        assert_eq!(defaults, Settings::default());
        defaults.rebind(Interact, KeyC).unwrap();

        let settings = Settings::decode(
            br#"{"fov":81,"bindings":{"Eat":"R","Recover":"C","Debug":"F4","Smoothing":"F3"}}"#,
        )
        .unwrap();
        assert_eq!(settings.fov, 81.);
        assert_eq!(settings.key(Recover), KeyC);
        assert_eq!(settings.key(Debug), F4);
        assert_eq!(settings.key(Smoothing), F3);
        let saved = settings.encode().unwrap();
        assert!(!std::str::from_utf8(&saved).unwrap().contains("Eat"));
        assert_eq!(Settings::decode(&saved).unwrap(), settings);
    }

    #[test]
    fn malformed_settings_cannot_take_over_controls() {
        for bad in [
            "{",
            "[]",
            " [75]",
            r#"{"bindings":{"Jump":"Esc"}}"#,
            r#"{"bindings":{"Jump":"B"}}"#,
            r#"{"bindings":{"Jump":"U","Jump":"Y"}}"#,
            r#"{"bindings":{"Eat":"Esc"}}"#,
            r#"{"bindings":{"Eat":"C","Eat":"U"}}"#,
            r#"{"bindings":{"Eat":"R"}}"#,
            r#"{"bindings":{"Wrong":"W"}}"#,
            r#"{"fov":null}"#,
            r#"{"vsync":false,"vsync":true}"#,
        ] {
            assert_eq!(
                Settings::decode(bad.as_bytes()).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
    }

    #[test]
    fn out_of_bounds_and_nonfinite_values_are_safe() {
        let mut s = Settings::decode(br#"{"width":0,"height":50000,"ui_scale":4,"fov":1,"sensitivity":8,"warning_volume":-1,"master_volume":12}"#).unwrap();
        assert_eq!((s.width, s.height, s.ui_scale), (800, 4320, 2.));
        assert_eq!((s.fov, s.sensitivity), (50., 0.4));
        assert_eq!((s.warning_volume, s.master_volume), (0., 1.));
        s.fov = f32::NAN;
        s.music_volume = f32::INFINITY;
        let saved = Settings::decode(&s.encode().unwrap()).unwrap();
        assert_eq!((saved.fov, saved.music_volume), (70., 0.));
    }
}
