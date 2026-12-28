//! Paid construction and service access. Build previews never mutate a save.
//! Call validate after loading the site, factory and valley together.
mod render;
#[cfg(test)]
mod tests;

use crate::{
    building::{BAY, BuildError, Buildings, Hit, Id, Piece, Plan, Shape, Sign, Supply},
    motion::Block,
};
use bevy::prelude::*;
pub use render::{Ghost, SitePlugin};
use serde::{Deserialize, Serialize};
use solfall_sim::{Factory, Item, Tile};
use std::{
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteError {
    Layout(BuildError),
    Need(Item, u32),
    Locked(Item),
    NoRoom(Item),
    FirstPlateLocked,
    StampLocked,
    Equipment,
    OutOfReach,
    SpawnBlocked,
}

impl From<BuildError> for SiteError {
    fn from(error: BuildError) -> Self {
        Self::Layout(error)
    }
}

impl fmt::Display for SiteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Layout(e) => e.fmt(f),
            Self::Need(item, n) => write!(f, "Need {n} more {}", item.name()),
            Self::Locked(item) => write!(f, "Unlock {} with L in the pack", item.name()),
            Self::NoRoom(item) => write!(f, "Make room for the recovered {}", item.name()),
            Self::FirstPlateLocked => f.write_str("Press an electric steel plate first"),
            Self::StampLocked => f.write_str("Read the first solar trace to unlock this stamp"),
            Self::Equipment => f.write_str("Move the equipment or connection on this deck first"),
            Self::OutOfReach => f.write_str("Move closer to the site"),
            Self::SpawnBlocked => f.write_str("Keep the arrival point clear"),
        }
    }
}

impl std::error::Error for SiteError {}

/// The same conversion feeds cost previews, payment and full recovery.
/// Only the static material list is borrowed, so a caller can keep the
/// iterator while moving the plan into the site.
pub fn bill(plan: &Plan) -> impl ExactSizeIterator<Item = (Item, u32)> + use<> {
    plan.bill().iter().map(|&(supply, count)| {
        let item = match supply {
            Supply::Timber => Item::Plank,
            Supply::Stone => Item::Stone,
            Supply::Glass => Item::GlassPane,
            Supply::SteelPlate => Item::SteelPlate,
            Supply::Wire => Item::CopperWire,
        };
        (item, count)
    })
}

fn unlocks(factory: &Factory, plan: &Plan) -> Result<(), SiteError> {
    match plan.sign {
        Some(Sign::FirstPlate(_)) if factory.progress.electric_plates == 0 => {
            Err(SiteError::FirstPlateLocked)
        }
        Some(Sign::ExitStamp(_)) if !factory.progress.complete => Err(SiteError::StampLocked),
        _ => Ok(()),
    }
}

pub(crate) fn afford(factory: &Factory, plan: &Plan) -> Result<(), SiteError> {
    unlocks(factory, plan)?;
    for (item, n) in bill(plan) {
        let available = factory.inventory.get(item);
        if available < n {
            return Err(SiteError::Need(item, n - available));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct SitePreview {
    pub piece: Piece,
    pub result: Result<(), SiteError>,
    generation: u64,
}

/// Revisions are process-local. Independent saves, undo branches and freshly
/// loaded layouts can share every piece ID without sharing stale GPU assets.
fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug)]
struct Changes {
    current: u64,
    previous: u64,
    labels: u64,
    bay: Option<(i32, i32)>,
}

impl Default for Changes {
    fn default() -> Self {
        let current = next_revision();
        Self {
            current,
            previous: 0,
            labels: current,
            bay: None,
        }
    }
}

impl Changes {
    fn record(&mut self, plan: &Plan, text_only: bool) {
        self.previous = self.current;
        self.current = next_revision();
        self.bay = (!text_only).then_some((plan.x, plan.z));
        if plan.shape == Shape::Sign {
            self.labels = self.current;
        }
    }
}

#[derive(Resource, Clone, Debug, Default, Serialize, Deserialize)]
pub struct Site {
    buildings: Buildings,
    #[serde(skip)]
    changes: Changes,
}

impl PartialEq for Site {
    fn eq(&self, other: &Self) -> bool {
        self.buildings == other.buildings
    }
}

impl Site {
    /// Selection, collision and station planning cannot bypass payment or
    /// leave the cached scene out of sync with the saved layout.
    pub fn buildings(&self) -> &Buildings {
        &self.buildings
    }

    pub fn generation(&self) -> u64 {
        self.changes.current
    }

    pub fn snap(
        &self,
        template: &Plan,
        point: Vec3,
        hit: Option<Hit>,
        ground: impl Fn(f32, f32) -> f32,
    ) -> Plan {
        self.buildings.snap(template, point, hit, ground)
    }

    pub fn preview(
        &self,
        factory: &Factory,
        plan: Plan,
        ground: impl Fn(f32, f32) -> f32,
        feet: Vec3,
        blocked: impl FnMut(Block) -> bool,
    ) -> SitePreview {
        let preview = self.buildings.preview(plan, ground, feet, blocked);
        let result = preview
            .result
            .map_err(SiteError::from)
            .and_then(|_| afford(factory, &preview.piece.plan));
        SitePreview {
            piece: preview.piece,
            result,
            generation: self.generation(),
        }
    }

    /// Recheck both the bill and the current geometry when the player commits.
    /// No materials are consumed if a preview went stale.
    pub fn place(
        &mut self,
        factory: &mut Factory,
        plan: Plan,
        ground: impl Fn(f32, f32) -> f32,
        feet: Vec3,
        blocked: impl FnMut(Block) -> bool,
    ) -> Result<Id, SiteError> {
        afford(factory, &plan)?;
        let id = self.buildings.place(plan, ground, feet, blocked)?;
        let placed = &self.buildings.get(id).expect("newly placed piece").plan;
        for (item, n) in bill(placed) {
            // Bills contain at most one line per item, checked above.
            assert!(factory.inventory.take(item, n));
        }
        self.changes.record(placed, false);
        Ok(id)
    }

    /// A machine or route resting on a slab may touch it without a volume
    /// overlap. Let the controller take this reading before borrowing the bag.
    pub(crate) fn deck_contact(&self, id: Id) -> Option<Block> {
        let plan = &self.buildings.get(id)?.plan;
        let level = plan.deck_level()?;
        let center = plan.center().with_y(level as f32 + 0.05);
        Some(Block::new(center, Vec3::new(BAY - 0.02, 0.098, BAY - 0.02)))
    }

    pub fn remove(
        &mut self,
        factory: &mut Factory,
        id: Id,
        mut blocked: impl FnMut(Block) -> bool,
    ) -> Result<Plan, SiteError> {
        let plan = &self.buildings.get(id).ok_or(BuildError::Missing)?.plan;
        if let Some(y) = plan.deck_level()
            && (factory.station_at(Tile::new(plan.x, y, plan.z)).is_some()
                || self.deck_contact(id).is_some_and(&mut blocked))
        {
            return Err(SiteError::Equipment);
        }
        for (item, n) in bill(plan) {
            if factory.inventory.get(item).checked_add(n).is_none() {
                return Err(SiteError::NoRoom(item));
            }
        }
        let removed = self.buildings.remove(id)?;
        for (item, n) in bill(&removed) {
            factory.inventory.add(item, n);
        }
        self.changes.record(&removed, false);
        Ok(removed)
    }

    pub fn toggle_door(
        &mut self,
        id: Id,
        feet: Vec3,
        blocked: impl FnMut(Block) -> bool,
    ) -> Result<bool, SiteError> {
        let open = self.buildings.toggle_door_checked(id, feet, blocked)?;
        self.changes
            .record(&self.buildings.get(id).expect("checked door").plan, false);
        Ok(open)
    }

    pub fn rename(&mut self, id: Id, text: &str) -> Result<(), SiteError> {
        self.buildings.rename(id, text)?;
        self.changes
            .record(&self.buildings.get(id).expect("checked sign").plan, true);
        Ok(())
    }

    /// The layout's structural graph is checked by its deserializer. Validate
    /// dependencies on the restored valley, production progress and utility
    /// routes here. Already-built items are paid for and need no second bill.
    pub fn validate(
        &self,
        factory: &Factory,
        ground: impl Fn(f32, f32) -> f32,
        mut blocked: impl FnMut(Block) -> bool,
    ) -> Result<(), SiteError> {
        self.buildings.validate_terrain(ground)?;
        for (_, piece) in self.buildings.iter() {
            unlocks(factory, &piece.plan)?;
            let mut occupied = false;
            piece.blocks(|bounds| occupied |= blocked(bounds));
            if occupied {
                return Err(BuildError::Obstructed.into());
            }
        }
        Ok(())
    }
}
