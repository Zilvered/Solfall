//! Deterministic First Shift workshop. No world, renderer, wall clock or file I/O.
//! Save the complete Factory, including partial work and turn cursors. Call tick()
//! exactly 20 times per simulated second. Pausing only stops the caller's clock.
mod actions;
mod catalog;
mod inventory;
#[cfg(test)]
mod scale;
mod simulation;
mod transport;

pub use catalog::*;
pub use inventory::Inventory;
use serde::{Deserialize, Serialize};
pub use simulation::StationState;
use std::collections::{BTreeMap, BTreeSet};

pub type Id = u32;
pub const HZ: u32 = 20;
pub const BUFFER: u32 = 64;
pub const CRATE_CAPACITY: u32 = 256;
pub const ORDER_SIZE: u32 = 6;
// One steam unit = 100 quanta. At 20Hz the boiler supplies 10 quanta/tick.
// A litre of water supplies 120 steam and one coal supplies 240.
const LITRE: u32 = 12_000;
const COAL: u32 = 24_000;
const WARMUP: u32 = 120 * HZ;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Tile {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Progress {
    pub studies: BTreeSet<Study>,
    pub bronze: u64,
    pub copper_trial: bool,
    pub steel: u64,
    pub wire: u64,
    pub electric_plates: u64,
    pub automatic_copper: bool,
    pub automatic_iron: bool,
    pub shore_water: bool,
    pub order_active: bool,
    pub coils: u32,
    pub complete: bool,
    pub readings: u32,
    pub receipts: Vec<u64>,
    halves: BTreeSet<u64>,
}

impl Progress {
    pub fn researched(&self, s: Study) -> bool {
        self.studies.contains(&s)
    }

    pub fn ready_to_read(&self) -> bool {
        self.coils == ORDER_SIZE
            && self.automatic_copper
            && self.automatic_iron
            && self.shore_water
            && self.electric_plates > 0
    }

    pub fn order_hint(&self) -> &'static str {
        if self.complete {
            "First Shift complete"
        } else if !self.order_active {
            "Select the order at the research bench"
        } else if self.coils < ORDER_SIZE {
            "Deliver six automated coils by belt"
        } else if !self.automatic_copper {
            "Belt drilled copper to a production machine"
        } else if !self.automatic_iron {
            "Belt drilled iron to a production machine"
        } else if !self.shore_water {
            "Supply a boiler from a shore intake"
        } else if self.electric_plates == 0 {
            "Press an electric plate"
        } else {
            "Read the trace at the research bench"
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: Id,
    pub to: Id,
    pub kind: LinkKind,
    pub sections: u32,
    /// Number of transported items (belts) or supply steps (utilities).
    pub transfers: u64,
    pub last_item: Option<Item>,
    pub last_tick: u64,
    pub cargo: std::collections::VecDeque<Cargo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cargo {
    pub item: Item,
    pub dispatched: u64,
    pub arrival: u64,
    proof: Option<inventory::Proof>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Turns {
    electric: bool,
    steps_left: u32,
    current: Option<Id>,
    last_electric: Id,
    rounding_phase: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Station {
    pub id: Id,
    pub kind: StationKind,
    pub tile: Tile,
    pub input: Inventory,
    pub output: Inventory,
    pub recipe: Option<Recipe>,
    pub study: Option<Study>,
    pub deposit: Option<(Item, u32)>,
    pub running: bool,
    pub paused: bool,
    pub blocked_vent: bool,
    pub produced: u64,
    pub steps_running: u64,
    pub steam_used: u64,
    pub power_used: u64,
    // Units of work are local to this machine. Use fraction() for display.
    work: u32,
    hearth_credit: u32,
    fuel: u32,
    water: u32,
    heat: u32,
    turns: Turns,
    last_in: Id,
    last_out: Id,
}

impl Station {
    fn new(id: Id, kind: StationKind, tile: Tile) -> Self {
        let recipe = match kind {
            StationKind::Workbench => None,
            _ => kind.recipes().first().copied(),
        };
        Self {
            id,
            kind,
            tile,
            recipe,
            input: Inventory::default(),
            output: Inventory::default(),
            study: None,
            deposit: None,
            running: false,
            paused: false,
            blocked_vent: false,
            produced: 0,
            steps_running: 0,
            steam_used: 0,
            power_used: 0,
            work: 0,
            hearth_credit: 0,
            fuel: 0,
            water: 0,
            heat: 0,
            turns: Turns::default(),
            last_in: 0,
            last_out: 0,
        }
    }

    pub fn seconds(&self) -> u32 {
        match self.kind {
            StationKind::Boiler => WARMUP / HZ,
            StationKind::Drill => 5,
            StationKind::Assembler => 10,
            StationKind::ResearchBench => self.study.map_or(0, Study::seconds),
            _ => self.recipe.map_or(0, Recipe::seconds),
        }
    }
    pub fn fraction(&self) -> f32 {
        if self.kind == StationKind::Boiler {
            return self.heat as f32 / WARMUP as f32;
        }
        self.work as f32 / self.target().max(1) as f32
    }
    pub fn water_litres(&self) -> f32 {
        self.water as f32 / LITRE as f32
    }
    pub fn fuel_coal(&self) -> f32 {
        self.fuel as f32 / COAL as f32
    }
    pub fn smelts_left(&self) -> u32 {
        self.hearth_credit
    }
    pub fn steam_units(&self) -> f64 {
        self.steam_used as f64 / 100.0
    }
    pub fn hot(&self) -> bool {
        self.heat == WARMUP
    }
    pub fn turn_left(&self) -> u32 {
        self.turns.steps_left.div_ceil(HZ)
    }

    fn target(&self) -> u32 {
        self.seconds() * HZ * self.steam_rate().max(1)
    }
    fn steam_rate(&self) -> u32 {
        match self.kind {
            StationKind::Crusher => 6,
            StationKind::ForgeHammer | StationKind::Wiremill => 4,
            _ => 0,
        }
    }

    fn activity(&mut self) {
        if !self.running {
            self.steps_running += 1;
            self.running = true;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Factory {
    pub inventory: Inventory,
    pub stations: BTreeMap<Id, Station>,
    pub links: Vec<Link>,
    pub progress: Progress,
    pub ticks: u64,
    last_id: Id,
    serial: u64,
    // Recover fractional charges in the next compatible firebox.
    saved_smelts: u64,
    saved_fuel: u64,
    saved_water: u64,
}

mod validation;
