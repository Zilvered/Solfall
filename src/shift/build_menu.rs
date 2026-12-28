//! The build menu only selects a tool. Payment, placement and the final
//! collision check always stay with the workshop and construction controllers.
#[cfg(test)]
mod tests;
mod view;

use super::{Field, Gameplay, pack};
use crate::building::{Finish, Piece, Plan, Shape};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use solfall_sim::{DEMO_LIMIT, Item, StationKind};
pub(super) use view::install;

// A locked stack keeps its slot even when the proposed shortcut is available.
fn locked_stack(layout: &pack::layout::Layout, i: usize) -> bool {
    layout.shortcuts[i].is_some() && layout.locked(pack::layout::BAR + i)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) enum Blueprint {
    Station(StationKind),
    Structure(Shape, Finish),
}

impl Blueprint {
    fn at(page: Option<Finish>, i: usize) -> Option<Self> {
        Some(match page {
            None => Self::Station(*StationKind::ALL.get(i)?),
            Some(finish) => Self::Structure(*Shape::ALL.get(i)?, finish),
        })
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Station(k) => k.name(),
            Self::Structure(s, _) => s.name(),
        }
    }

    pub(super) fn icon(self) -> Image {
        match self {
            Self::Station(k) => crate::plant::icon(k),
            Self::Structure(s, finish) => Piece::icon(Plan::new(s, finish, 0, 0, 0, 2)),
        }
    }

    fn allowed(self, factory: &solfall_sim::Factory) -> bool {
        match self {
            Self::Station(k) => factory.allows_station(k),
            Self::Structure(..) => true,
        }
    }

    fn cost(self) -> Vec<(Item, u32)> {
        match self {
            Self::Station(k) => k.cost().to_vec(),
            Self::Structure(s, finish) => {
                crate::site::bill(&Plan::new(s, finish, 0, 0, 0, 0)).collect()
            }
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Action {
    Page(Option<Finish>),
    Card(usize),
    Slot(usize),
    Bind(usize, Blueprint),
    Ingredient(usize),
    Clear(usize),
    Confirm,
    Close,
}

#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Menu {
    pub(super) open: bool,
    // The closing frame belongs to the panel, never the world beneath it.
    pub(super) consumed: bool,
    pub(super) from_bar: bool,
    page: Option<Finish>,
    selected: usize,
    hold_bill: bool,
    drag: Option<usize>,
    inspect: Option<Item>,
    notice: String,
    click: Option<Action>,
}

impl Menu {
    fn selected(&self) -> Blueprint {
        Blueprint::at(self.page, self.selected).expect("selection on the active build page")
    }

    fn bill(&self, factory: &solfall_sim::Factory) -> Vec<(Item, u32)> {
        let b = self.selected();
        if b.allowed(factory) {
            b.cost()
        } else {
            Vec::new()
        }
    }

    fn keyboard(&mut self, keys: &ButtonInput<KeyCode>) -> Option<Action> {
        use KeyCode::*;
        if keys.just_pressed(Tab) {
            return Some(Action::Page(match self.page {
                None => Some(Finish::Timber),
                Some(Finish::Timber) => Some(Finish::Metal),
                Some(Finish::Metal) => None,
            }));
        }
        if let Some(n) = pack::number(keys) {
            if keys.any_pressed([ShiftLeft, ShiftRight]) {
                return Some(Action::Bind(n, self.selected()));
            }
            if keys.any_pressed([ControlLeft, ControlRight]) {
                return Some(Action::Clear(n));
            }
            return Some(Action::Card(n));
        }
        if keys.any_just_pressed([Enter, NumpadEnter]) {
            return Some(Action::Confirm);
        }
        let count = if self.page.is_none() {
            StationKind::ALL.len()
        } else {
            Shape::ALL.len()
        };
        if let Some((_, delta)) = [
            (ArrowLeft, -1),
            (ArrowRight, 1),
            (ArrowUp, -3),
            (ArrowDown, 3),
            (BracketLeft, -1),
            (BracketRight, 1),
        ]
        .iter()
        .find(|(key, _)| keys.just_pressed(*key))
        {
            self.hold_bill = false;
            self.notice.clear();
            self.selected = (self.selected as i32 + delta).rem_euclid(count as i32) as usize;
        }
        None
    }
}

impl Field {
    pub(crate) fn build_menu_open(&self) -> bool {
        self.build_menu.open
    }

    pub(crate) fn inspect_build_cost(&mut self) -> bool {
        let Some(item) = self.build_menu.inspect.take() else {
            return false;
        };
        self.build_menu.open = false;
        self.set_crafting(false);
        self.pack.inspect_production(&self.works.factory, item);
        self.revision += 1;
        true
    }

    pub(crate) fn build_input(&mut self, keys: &ButtonInput<KeyCode>, allowed: bool) -> bool {
        use KeyCode::*;
        let interrupted = !allowed || keys.any_just_pressed([F6, F7, F9, F10]);
        let active = self.build_menu.open;
        let toggle = keys.just_pressed(KeyB);
        self.build_menu.consumed = active || (toggle && !interrupted);
        if !self.build_menu.consumed {
            return false;
        }
        if interrupted || keys.just_pressed(Escape) || (active && toggle) {
            self.build_menu.open = false;
            self.build_menu.drag = None;
            self.build_menu.click = None;
            return true;
        }
        if !active {
            self.cancel_tool();
            self.message.clear();
            self.build_menu = Menu {
                open: true,
                consumed: true,
                ..default()
            };
        }
        let m = &mut self.build_menu;
        let click = m.click.take();
        let action = if m.drag.is_some() {
            click
        } else {
            m.keyboard(keys).or(click)
        };
        match action {
            Some(Action::Page(page)) => {
                m.page = page;
                m.hold_bill = false;
                m.selected = 0;
                m.notice.clear();
            }
            Some(Action::Close) => m.open = false,
            Some(Action::Bind(slot, choice)) => self.bind_build(slot, Some(choice)),
            Some(Action::Slot(i)) => {
                m.notice = if locked_stack(&self.pack.layout, i) {
                    "Locked slot   ·   Hover over this stack in the pack and press L to unlock"
                        .into()
                } else {
                    "Drag a build card here   ·   Right-click to clear a shortcut".into()
                };
            }
            Some(Action::Ingredient(i)) => {
                m.inspect = m.bill(&self.works.factory).get(i).map(|&(item, _)| item)
            }
            Some(Action::Clear(i)) => {
                if self.pack.layout.blueprint(i).is_some() {
                    self.bind_build(i, None);
                } else {
                    m.notice = "Only construction shortcuts can be cleared here".into();
                }
            }
            Some(Action::Card(i)) if Blueprint::at(m.page, i).is_none() => {}
            Some(choice @ (Action::Card(_) | Action::Confirm)) => {
                if let Action::Card(i) = choice {
                    m.selected = i;
                }
                let blueprint = m.selected();
                self.start_build(blueprint, false);
            }
            None => {}
        }
        true
    }

    fn bind_build(&mut self, i: usize, choice: Option<Blueprint>) {
        let layout = &mut self.pack.layout;
        let m = &mut self.build_menu;
        if choice.is_some_and(|b| !b.allowed(&self.works.factory)) {
            m.notice = DEMO_LIMIT.into();
            return;
        }
        let slot = (i + 1) % 10;
        let displaced = layout.shortcuts[i];
        m.notice = match layout.bind(i, choice) {
            Err(reason) => reason.into(),
            Ok(()) => {
                self.revision += 1;
                match (choice, displaced) {
                    (Some(b), Some(item)) => {
                        format!("{} on {slot}   ·   {} moved to pack", b.name(), item.name())
                    }
                    (Some(b), None) => format!("{} assigned to {slot}", b.name()),
                    (None, _) => format!("Shortcut {slot} cleared"),
                }
            }
        };
    }

    fn start_build(&mut self, blueprint: Blueprint, from_bar: bool) {
        if !blueprint.allowed(&self.works.factory) {
            if from_bar {
                self.tell(Err(DEMO_LIMIT.into()));
            } else {
                self.build_menu.notice = DEMO_LIMIT.into();
            }
            return;
        }
        self.build_menu.open = false;
        self.cancel_tool();
        self.build_menu.from_bar = from_bar;
        match blueprint {
            Blueprint::Station(k) => self.workshop.choose(k),
            Blueprint::Structure(s, finish) => self.build.choose(s, finish),
        }
        self.message.clear();
        self.revision += 1;
    }

    /// When a shortcut started placement, the bar stays live. Selecting a
    /// tool puts the blueprint away. Ordinary B and H previews keep their
    /// existing numbered piece selectors, including copy and move modes.
    pub(super) fn build_shortcut(&mut self, keys: &ButtonInput<KeyCode>, wheel: f32) -> bool {
        if self.building() && !self.build_menu.from_bar {
            return false;
        }
        let Some(i) = self.pack.layout.hotbar_input(keys, wheel) else {
            return false;
        };
        let blueprint = self.pack.layout.blueprint(i);
        if blueprint.is_none() && !self.building() {
            return false;
        }
        self.pack.layout.selected = i;
        self.next_take = None;
        self.swing = None;
        if let Some(choice) = blueprint {
            self.start_build(choice, true);
        } else {
            self.cancel_tool();
            self.message.clear();
            self.revision += 1;
        }
        true
    }
}
