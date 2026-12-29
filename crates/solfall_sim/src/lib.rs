//! Deterministic First Shift workshop. No world, renderer, wall clock or file I/O.
//! Save the complete Factory, including partial work and turn cursors. Call tick()
//! exactly 20 times per simulated second. Pausing only stops the caller's clock.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
mod actions;
mod catalog;
mod inventory;
#[cfg(test)]
mod scale;
mod scope;
mod simulation;
mod transport;
mod validation;
pub use actions::FUELS;
pub use catalog::{Bill, Item, LinkKind, Recipe, StationKind, Study};
pub use inventory::Inventory;
pub use scope::DEMO_LIMIT;
pub use simulation::StationState;
pub type Id = u32;
pub const BUFFER: u32 = 64;
/// Reserve marker for deep deposits. Only powered drills extract from them,
/// and completed cycles never reduce this value.
pub const INFINITE_RESERVE: u32 = u32::MAX;
pub const ORDER_SIZE: u32 = 6;
pub const HZ: u32 = 20;
pub const CRATE_CAPACITY: u32 = 256;
// Charges use hundredths of a steam unit.
const LITRE: u32 = 12000;
const COAL: u32 = LITRE * 2;
const WARMUP: u32 = HZ * 120;

#[derive(Default, Eq, PartialEq, Clone, Debug, Serialize, Deserialize)]
pub struct Factory {
    pub inventory: Inventory,
    pub stations: BTreeMap<Id, Station>,
    pub links: Vec<Link>,
    pub progress: Progress,
    pub ticks: u64,
    last_id: Id,
    serial: u64,
    saved_smelts: u64,
    saved_fuel: u64,
    saved_water: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    first_plate_demo: bool,
}

#[derive(Default, Eq, PartialEq, Clone, Debug, Serialize, Deserialize)]
pub struct Progress {
    pub studies: BTreeSet<Study>,
    pub bronze: u64,
    /// Teach the output tray once, including after a partial withdrawal.
    #[serde(default)]
    pub collected_output: bool,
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
    /// The largest number collected from any one ore. Two unmatched
    /// receipts from different runs still count as one.
    pub fn paired_ingots(&self) -> u8 {
        if self.copper_trial {
            2
        } else {
            u8::from(!self.halves.is_empty())
        }
    }

    /// Keep the serials private. A matching part can still be crushed
    /// material or an ingot sitting in a tray.
    pub fn other_half(&self, stock: &Inventory, item: Item) -> bool {
        !self.halves.is_empty()
            && stock.proofs().any(|(i, proof)| {
                i == item
                    && matches!(proof, inventory::Proof::Pair(id) if self.halves.contains(&id))
            })
    }

    pub fn researched(&self, s: Study) -> bool {
        self.studies.contains(&s)
    }
    pub fn ready_to_read(&self) -> bool {
        self.automatic_iron
            && self.automatic_copper
            && self.shore_water
            && self.electric_plates != 0
            && self.coils == ORDER_SIZE
    }
    pub fn order_hint(&self) -> &'static str {
        match () {
            _ if self.complete => "First Shift complete",
            _ if !self.order_active => "Select the order at the research bench",
            _ if self.coils < ORDER_SIZE => "Deliver six automated coils by belt",
            _ if !self.automatic_copper => "Belt drilled copper to a production machine",
            _ if !self.automatic_iron => "Belt drilled iron to a production machine",
            _ if !self.shore_water => "Supply a boiler from a shore intake",
            _ if self.electric_plates == 0 => "Press an electric plate",
            _ => "Read the trace at the research bench",
        }
    }
}

#[derive(Copy, Clone, Default, Eq, PartialEq, Debug, Serialize, Deserialize, Hash)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Tile {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Tile { x, y, z }
    }
}

#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct Link {
    pub from: Id,
    pub to: Id,
    pub kind: LinkKind,
    pub sections: u32,
    pub transfers: u64,
    pub last_item: Option<Item>,
    pub last_tick: u64,
    pub cargo: VecDeque<Cargo>,
}

#[derive(Clone, Copy, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct Cargo {
    pub item: Item,
    pub dispatched: u64,
    pub arrival: u64,
    proof: Option<inventory::Proof>,
}

#[derive(Clone, Copy, Default, Eq, PartialEq, Debug, Serialize, Deserialize)]
struct Turns {
    electric: bool,
    steps_left: u32,
    current: Option<Id>,
    last_electric: Id,
    rounding_phase: u32,
}

#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct Station {
    pub id: Id,
    pub kind: StationKind,
    pub tile: Tile,
    pub input: Inventory,
    pub output: Inventory,
    pub recipe: Option<Recipe>,
    pub study: Option<Study>,
    /// Bound mineral and units remaining, or [INFINITE_RESERVE] for a deep deposit.
    pub deposit: Option<(Item, u32)>,
    pub running: bool,
    pub paused: bool,
    pub blocked_vent: bool,
    pub produced: u64,
    pub steps_running: u64,
    pub steam_used: u64,
    pub power_used: u64,
    work: u32,
    hearth_credit: u32,
    fuel: u32,
    water: u32,
    heat: u32,
    turns: Turns,
    last_in: Id,
    last_out: Id,
}
use StationKind as K;
impl Station {
    fn new(id: Id, kind: StationKind, tile: Tile) -> Self {
        Self {
            id,
            kind,
            tile,
            input: Inventory::default(),
            output: Inventory::default(),
            recipe: kind.recipes().first().copied().filter(|_| !kind.is_bench()),
            turns: Turns::default(),
            last_in: 0,
            last_out: 0,
            deposit: None,
            study: None,
            fuel: 0,
            water: 0,
            heat: 0,
            hearth_credit: 0,
            work: 0,
            steam_used: 0,
            power_used: 0,
            running: false,
            paused: false,
            blocked_vent: false,
            steps_running: 0,
            produced: 0,
        }
    }
    pub fn seconds(&self) -> u32 {
        match self.kind {
            K::Drill => 5,
            K::Assembler => 10,
            K::ElectricFurnace => {
                if self.recipe == Some(Recipe::Steel) {
                    15
                } else {
                    3
                }
            }
            K::Boiler => 120,
            K::ResearchBench => self.study.map_or(0, Study::seconds),
            _ => self.recipe.map_or(0, Recipe::seconds),
        }
    }
    fn steam_rate(&self) -> u32 {
        match self.kind {
            K::Wiremill | K::ForgeHammer => 4,
            K::Crusher => 6,
            _ => 0,
        }
    }
    fn target(&self) -> u32 {
        HZ * self.seconds() * self.steam_rate().max(1)
    }
    pub fn fraction(&self) -> f32 {
        let (a, b) = if self.kind == K::Boiler {
            (self.heat, WARMUP)
        } else {
            (self.work, self.target())
        };
        a as f32 / b.max(1) as f32
    }
    pub fn smelts_left(&self) -> u32 {
        self.hearth_credit
    }
    pub fn hot(&self) -> bool {
        self.heat == WARMUP
    }
    pub fn water_litres(&self) -> f32 {
        self.water as f32 / LITRE as f32
    }
    pub fn steam_units(&self) -> f64 {
        self.steam_used as f64 / 100.
    }
    pub fn fuel_coal(&self) -> f32 {
        self.fuel as f32 / COAL as f32
    }
    pub fn turn_left(&self) -> u32 {
        self.turns.steps_left.div_ceil(HZ)
    }
    fn activity(&mut self) {
        self.steps_running += u64::from(!self.running);
        self.running = true
    }
}
