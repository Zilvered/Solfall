//! Read-only panels and typed operator actions for The First Shift.
//!
//! Obtain a panel from the relevant module. Render the optional hint only on
//! request. Keep the action carried by the button, never its row index. Rebuild
//! after a transaction, load or change of context and discard old input events.
//! The host checks reach, obstruction and placement before committing an edit.

pub mod inventory;
pub mod order;
pub mod research;
pub mod routing;
pub mod station;

use solfall_sim::{Factory, Id, Item, Station, StationKind};

/// A snapshot for a single open screen. No references to the live simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub title: String,
    pub subtitle: String,
    pub rows: Vec<Row>,
}

impl Panel {
    fn new(title: impl Into<String>, subtitle: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            rows: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub label: String,
    pub detail: String,
    pub item: Option<Item>,
    /// Fraction in the range 0..=1. None means the row has no meter.
    pub progress: Option<f32>,
    pub costs: Vec<Cost>,
    pub buttons: Vec<Button>,
    /// Kept out of the visible text so players can discover solutions unaided.
    pub hint: Option<String>,
}

impl Row {
    fn new(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: detail.into(),
            ..Self::default()
        }
    }

    fn item(mut self, item: Item) -> Self {
        self.item = Some(item);
        self
    }

    fn progress(mut self, fraction: f32) -> Self {
        self.progress = Some(fraction.clamp(0., 1.));
        self
    }

    fn cost(mut self, cost: Cost) -> Self {
        self.costs.push(cost);
        self
    }

    fn button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }

    fn hint(mut self, text: impl Into<String>) -> Self {
        self.hint = Some(text.into());
        self
    }
}

/// Counts use the source the action actually spends, such as the sample
/// wells for a study or the player's pack for a new link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub item: Item,
    pub have: u32,
    pub need: u32,
}

impl Cost {
    fn new(item: Item, have: u32, need: u32) -> Self {
        Self { item, have, need }
    }

    fn pack(factory: &Factory, item: Item, need: u32) -> Self {
        Self::new(item, factory.inventory.get(item), need)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub action: Action,
    /// Some(reason) means the action is unavailable.
    pub disabled: Option<String>,
}

impl Button {
    fn new(
        label: impl Into<String>,
        action: impl Into<Action>,
        availability: Result<(), String>,
    ) -> Self {
        Self {
            label: label.into(),
            action: action.into(),
            disabled: availability.err(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Inventory(inventory::Command),
    Research(research::Command),
    Routing(routing::Command),
    Station(station::Command),
    Order(order::Command),
}

impl From<inventory::Command> for Action {
    fn from(value: inventory::Command) -> Self {
        Self::Inventory(value)
    }
}

impl From<research::Command> for Action {
    fn from(value: research::Command) -> Self {
        Self::Research(value)
    }
}

impl From<routing::Command> for Action {
    fn from(value: routing::Command) -> Self {
        Self::Routing(value)
    }
}

impl From<station::Command> for Action {
    fn from(value: station::Command) -> Self {
        Self::Station(value)
    }
}

impl From<order::Command> for Action {
    fn from(value: order::Command) -> Self {
        Self::Order(value)
    }
}

/// Recheck current simulation state when a button is actually pressed.
pub fn apply(factory: &mut Factory, action: Action) -> Result<(), String> {
    match action {
        Action::Inventory(command) => inventory::apply(factory, command),
        Action::Research(command) => research::apply(factory, command),
        Action::Routing(command) => routing::apply(factory, command),
        Action::Station(command) => station::apply(factory, command),
        Action::Order(command) => order::apply(factory, command),
    }
}

fn station_at(factory: &Factory, id: Id) -> Result<&Station, String> {
    factory
        .stations
        .get(&id)
        .ok_or_else(|| "Station no longer exists".into())
}

fn bench(factory: &Factory, id: Id) -> Result<&Station, String> {
    let station = station_at(factory, id)?;
    if station.kind != StationKind::ResearchBench {
        return Err("Research bench required".into());
    }
    Ok(station)
}
