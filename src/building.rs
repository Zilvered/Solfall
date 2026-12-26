//! Construction uses integer bay addresses. A plan describes a purchase, while
//! a piece records the fitted supports and door state needed to restore it.
//! The caller owns inventory, unlocks and any external station or route locks.

mod layout;
mod mesh;
mod space;
#[cfg(test)]
mod tests;

pub use layout::{Buildings, Preview};
pub use mesh::{MeshBatch, ghost_material, glass_material, letter_material, solid_material};
pub(crate) use space::overlaps;
pub use space::{Hit, foundation_level, hits_player};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt;

pub type Id = u32;
pub const BAY: f32 = 2.0;
pub const STORY: i32 = 4;
const LIMIT: i32 = 249;
const MAX_PIER: f32 = 8.;
const SLAB: f32 = 0.18;
const RISERS: usize = 6;
const DOOR_HEIGHT: f32 = 2.44;
const DOOR_WIDTH: f32 = 1.52;
const RIDGE: f32 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shape {
    Foundation,
    Floor,
    Wall,
    Window,
    Doorway,
    FlatRoof,
    PitchedRoof,
    Stair,
    Railing,
    Column,
    Lamp,
    Sign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    Bay,
    Edge,
    Corner,
    WallFace,
}

impl Shape {
    pub const ALL: [Shape; 12] = [
        Self::Foundation,
        Self::Floor,
        Self::Wall,
        Self::Window,
        Self::Doorway,
        Self::FlatRoof,
        Self::PitchedRoof,
        Self::Stair,
        Self::Railing,
        Self::Column,
        Self::Lamp,
        Self::Sign,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Foundation => "Foundation",
            Self::Floor => "Floor",
            Self::Wall => "Wall",
            Self::Window => "Window wall",
            Self::Doorway => "Roll-up door",
            Self::FlatRoof => "Flat roof",
            Self::PitchedRoof => "Pitched roof",
            Self::Stair => "Stair",
            Self::Railing => "Railing",
            Self::Column => "Column",
            Self::Lamp => "Wall lamp",
            Self::Sign => "Sign",
        }
    }

    pub fn mount(self) -> Mount {
        match self {
            Self::Wall | Self::Window | Self::Doorway | Self::Railing => Mount::Edge,
            Self::Column => Mount::Corner,
            Self::Lamp | Self::Sign => Mount::WallFace,
            _ => Mount::Bay,
        }
    }

    fn wall(self) -> bool {
        matches!(self, Self::Wall | Self::Window | Self::Doorway)
    }

    fn roof(self) -> bool {
        matches!(self, Self::FlatRoof | Self::PitchedRoof)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Finish {
    Timber,
    Metal,
}

impl Finish {
    pub fn name(self) -> &'static str {
        match self {
            Self::Timber => "Timber",
            Self::Metal => "Metal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Supply {
    Timber,
    Stone,
    Glass,
    SteelPlate,
    Wire,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sign {
    Label(String),
    FirstPlate(u32),
    ExitStamp(String),
}

impl Sign {
    /// The workshop atlas covers engraved capitals, decimal digits and date separators.
    pub fn label(text: &str) -> Result<Self, BuildError> {
        let label = Self::Label(text.trim().to_ascii_uppercase());
        label
            .valid()
            .then_some(label)
            .ok_or(BuildError::InvalidSign)
    }

    fn valid(&self) -> bool {
        match self {
            Self::Label(s) => {
                !s.trim().is_empty()
                    && s.len() <= 24
                    && s.bytes().all(|b| {
                        b.is_ascii_uppercase() || b.is_ascii_digit() || b" -./".contains(&b)
                    })
            }
            Self::FirstPlate(n) => *n != 0,
            Self::ExitStamp(date) => {
                date.len() <= 12
                    && date.bytes().any(|b| b.is_ascii_digit())
                    && date
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b" -./".contains(&b))
            }
        }
    }
}

/// One 2 m bay. The integer y is the walk surface or the bottom of a story.
/// A roof sits one story above y. A stair rises 1 m toward forward.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub shape: Shape,
    pub finish: Finish,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// Clockwise quarter-turns from north (-Z), viewed from above.
    pub turn: u8,
    /// None on a sign means the stock workshop name.
    pub sign: Option<Sign>,
}

impl Plan {
    pub fn new(shape: Shape, finish: Finish, x: i32, y: i32, z: i32, turn: u8) -> Self {
        Self {
            shape,
            finish,
            x,
            y,
            z,
            turn: turn % 4,
            sign: None,
        }
    }

    pub fn rotate(&mut self) {
        self.turn = self.turn.wrapping_add(1) % 4;
    }

    pub fn forward(&self) -> Vec3 {
        [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X][self.turn as usize % 4]
    }

    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y)
    }

    pub fn center(&self) -> Vec3 {
        Vec3::new(self.x as f32 * BAY, self.y as f32, self.z as f32 * BAY)
    }

    /// World-space snap point for a cursor, marker, cost tag or route check.
    pub fn anchor(&self) -> Vec3 {
        let center = self.center();
        match self.shape.mount() {
            Mount::Edge => center + self.forward(),
            Mount::WallFace => {
                center
                    + self.forward()
                    + Vec3::Y
                        * if self.shape == Shape::Sign {
                            3.35
                        } else {
                            2.86
                        }
            }
            Mount::Corner => center + self.forward() - self.right(),
            Mount::Bay if self.shape.roof() => center + Vec3::Y * STORY as f32,
            Mount::Bay => center,
        }
    }

    /// Grow a run of edge pieces sideways, stairs uphill, or a deck straight ahead.
    pub fn next(&self) -> Self {
        let mut next = self.clone();
        let step = match self.shape.mount() {
            Mount::Edge | Mount::WallFace => self.right(),
            _ => self.forward(),
        };
        next.x = self.x.saturating_add(step.x as i32);
        next.z = self.z.saturating_add(step.z as i32);
        if self.shape == Shape::Stair {
            next.y = self.y.saturating_add(1);
        }
        next
    }

    /// Use the same immutable bill for purchasing, cancellation and recovery.
    pub fn bill(&self) -> &'static [(Supply, u32)] {
        use Finish::{Metal, Timber as Wood};
        use Shape::*;
        use Supply::*;
        if matches!(self.sign, Some(crate::building::Sign::FirstPlate(_))) {
            return &[(SteelPlate, 1)];
        }
        match (self.shape, self.finish) {
            (Foundation, Wood) => &[(Timber, 2), (Stone, 2)],
            (Foundation, Metal) => &[(SteelPlate, 1), (Stone, 2)],
            (Window, Wood) => &[(Timber, 2), (Glass, 1)],
            (Window, Metal) => &[(SteelPlate, 1), (Glass, 1)],
            (Lamp, Wood) => &[(Timber, 1), (Wire, 1), (Glass, 1)],
            (Lamp, Metal) => &[(SteelPlate, 1), (Wire, 1), (Glass, 1)],
            (Wall | Doorway | PitchedRoof, Wood) => &[(Timber, 3)],
            (Wall | Doorway | PitchedRoof, Metal) => &[(SteelPlate, 2)],
            (Floor | Stair | FlatRoof, Wood) => &[(Timber, 2)],
            (Railing | Column | Sign, Wood) => &[(Timber, 1)],
            (_, Metal) => &[(SteelPlate, 1)],
        }
    }

    fn validate(&self) -> Result<(), BuildError> {
        if self.turn >= 4
            || self.x.unsigned_abs() > LIMIT as u32
            || self.z.unsigned_abs() > LIMIT as u32
            || !(-2..=256).contains(&self.y)
        {
            return Err(BuildError::OutOfBounds);
        }
        if let Some(sign) = &self.sign
            && (self.shape != Shape::Sign || !sign.valid())
        {
            return Err(BuildError::InvalidSign);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub plan: Plan,
    pub open: bool,
    /// Depth from the walking surface to the footing at each local corner.
    pub piers: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    OutOfBounds,
    Buried,
    TooHigh,
    Unsupported,
    Occupied(Id),
    InUse(Id),
    Obstructed,
    PlayerInWay,
    InvalidSign,
    FirstPlatePlaced,
    NotDoor,
    NotLabel,
    Missing,
    InvalidSave,
    IdExhausted,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OutOfBounds => "Outside the building area",
            Self::Buried => "Raise the bay above the ground",
            Self::TooHigh => "Lower the bay or add a floor on columns",
            Self::Unsupported => "Snap to a supported bay or wall",
            Self::Occupied(_) => "Another piece occupies this space",
            Self::InUse(_) => "Support the attached pieces before dismantling",
            Self::Obstructed => "Clear the site or reroute the connection",
            Self::PlayerInWay => "Step clear of the highlighted area",
            Self::InvalidSign => "Use up to 24 letters, numbers, spaces, dashes, dots or slashes",
            Self::FirstPlatePlaced => "Your first plate is already on display",
            Self::NotDoor => "Select a doorway",
            Self::NotLabel => "Select an ordinary sign",
            Self::Missing => "Piece no longer present",
            Self::InvalidSave => "Invalid construction layout",
            Self::IdExhausted => "No more construction IDs",
        })
    }
}

impl std::error::Error for BuildError {}
