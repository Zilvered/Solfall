//! Movement is editable independently of fixed world and menu shortcuts.
use super::{Action, BindError, DEFAULT_KEYS, KeyCode, Settings};
use Action::{Backward, Forward, Jump, Left, Right, Sprint};
use KeyCode::*;
use std::io;

// Also retain the other v1 key assignments for conflict detection. They are
// read-only here, and a save merges into the latest profile on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Movement([KeyCode; Action::ALL.len()]);

impl Default for Movement {
    fn default() -> Self {
        Self(DEFAULT_KEYS)
    }
}

impl Movement {
    pub const ACTIONS: [Action; 6] = [Forward, Left, Backward, Right, Jump, Sprint];
    const DIRECTIONS: [Action; 4] = [Forward, Left, Backward, Right];

    pub fn from_settings(settings: &Settings) -> Self {
        let mut movement = Self(settings.bindings);
        // Preserve legal v1 assignments. A default may already belong to a
        // different movement or to one of the read-only legacy shortcuts.
        for action in Self::ACTIONS {
            if allowed(movement.key(action)) {
                continue;
            }
            let preferred = DEFAULT_KEYS[action as usize];
            let Some(key) = std::iter::once(preferred)
                .chain(ALLOWED.iter().copied())
                .find(|key| !movement.0.contains(key))
            else {
                // No complete mapping fits. Use session defaults only.
                // apply_to rechecks the actual profile before any write.
                return Self::default();
            };
            movement.0[action as usize] = key;
        }
        movement
    }

    pub fn key(&self, action: Action) -> KeyCode {
        self.0[action as usize]
    }

    pub fn rebind(&mut self, action: Action, key: KeyCode) -> Result<(), BindError> {
        if !Self::ACTIONS.contains(&action) || !allowed(key) {
            return Err(BindError::Unsupported);
        }
        self.replace([action], [key])
    }

    pub fn arrows(&mut self) -> Result<(), BindError> {
        self.replace(
            Self::DIRECTIONS,
            [ArrowUp, ArrowLeft, ArrowDown, ArrowRight],
        )
    }

    pub fn wasd(&mut self) -> Result<(), BindError> {
        self.replace(
            Self::DIRECTIONS,
            Self::DIRECTIONS.map(|a| DEFAULT_KEYS[a as usize]),
        )
    }

    pub fn reset(&mut self) -> Result<(), BindError> {
        self.replace(
            Self::ACTIONS,
            Self::ACTIONS.map(|a| DEFAULT_KEYS[a as usize]),
        )
    }

    // Each caller supplies distinct keys. Check only against the actions
    // staying put, so swapping directions never fails halfway through.
    fn replace<const N: usize>(
        &mut self,
        actions: [Action; N],
        keys: [KeyCode; N],
    ) -> Result<(), BindError> {
        for &other in Action::ALL {
            if !actions.contains(&other) && keys.contains(&self.key(other)) {
                return Err(BindError::InUse(other));
            }
        }
        for (action, key) in actions.into_iter().zip(keys) {
            self.0[action as usize] = key;
        }
        Ok(())
    }

    pub(super) fn apply_to(&self, settings: &mut Settings) -> io::Result<()> {
        let mut latest = Self(settings.bindings);
        latest
            .replace(Self::ACTIONS, Self::ACTIONS.map(|a| self.key(a)))
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Another saved control uses a movement key.",
                )
            })?;
        settings.bindings = latest.0;
        Ok(())
    }
}

// Ctrl modifies Q to drop a whole stack and must not be a movement key.
const ALLOWED: &[KeyCode] = &[
    ArrowUp, ArrowLeft, ArrowDown, ArrowRight, KeyL, KeyN, KeyO, KeyY, KeyZ, KeyW, KeyA, KeyS,
    KeyD, Space, ShiftLeft, ShiftRight,
];

fn allowed(key: KeyCode) -> bool {
    ALLOWED.contains(&key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_replace_permuted_directions_atomically() {
        let settings = Settings::decode(
            br#"{"bindings":{"Left":"D","Right":"A","Jump":"Up","Sprint":"Right Shift"}}"#,
        )
        .unwrap();
        let mut movement = Movement::from_settings(&settings);
        let before = movement;
        assert_eq!(movement.arrows(), Err(BindError::InUse(Jump)));
        assert_eq!(movement, before);
        movement.wasd().unwrap();
        assert_eq!(
            Movement::ACTIONS.map(|a| movement.key(a)),
            [KeyW, KeyA, KeyS, KeyD, ArrowUp, ShiftRight]
        );
        movement.rebind(Jump, KeyY).unwrap();
        movement.arrows().unwrap();
        assert_eq!(
            Movement::ACTIONS.map(|a| movement.key(a)),
            [ArrowUp, ArrowLeft, ArrowDown, ArrowRight, KeyY, ShiftRight]
        );
        movement.rebind(Sprint, KeyA).unwrap();
        let before = movement;
        assert_eq!(movement.wasd(), Err(BindError::InUse(Sprint)));
        assert_eq!(movement, before);
        movement.reset().unwrap();
        assert_eq!(movement, Movement::default());
    }

    #[test]
    fn movement_rejects_duplicates_hotbar_and_fixed_world_shortcuts() {
        let mut movement = Movement::default();
        assert_eq!(movement.rebind(Forward, KeyA), Err(BindError::InUse(Left)));
        assert_eq!(
            movement.rebind(Action::Inventory, KeyY),
            Err(BindError::Unsupported)
        );
        for key in [
            Escape,
            Digit0,
            Digit1,
            Digit9,
            KeyC,
            KeyE,
            KeyR,
            KeyB,
            KeyT,
            KeyX,
            F5,
            F6,
            Tab,
            ControlLeft,
            ControlRight,
        ] {
            assert_eq!(movement.rebind(Jump, key), Err(BindError::Unsupported));
        }
        assert_eq!(movement, Movement::default());
        for key in [KeyL, KeyN, KeyO, KeyY, KeyZ, ShiftRight, ShiftLeft] {
            movement.rebind(Sprint, key).unwrap();
            assert_eq!(movement.key(Sprint), key);
        }
        assert_eq!(movement, Movement::default());
    }
}
