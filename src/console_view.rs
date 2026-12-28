//! Reusable station screen. Add ConsolePlugin, open a station, and call
//! ConsoleView::input in place of gameplay controls while it is open.
//! The host owns the cursor, reach and placement checks and factory mutations.
//! Pass the outcome to feedback before the next input. Close on save replacement.

mod inventory;
mod order;
mod research;
mod routing;
mod shell;
mod station;
#[cfg(test)]
mod tests;

use bevy::prelude::*;
use solfall_console::{Action, Panel, Row, routing::RouteKey};
use solfall_sim::{Factory, HZ, Id, StationKind, Study};

const ROWS: usize = 4;

#[derive(PartialEq)]
struct Page {
    panel: Panel,
    stats: [Stat; 3],
}

#[derive(PartialEq)]
struct Stat {
    label: String,
    value: String,
}

impl Stat {
    fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Station,
    Inventory,
    Routes,
    Research,
    Order,
}

const TABS: [Tab; 5] = [
    Tab::Station,
    Tab::Inventory,
    Tab::Routes,
    Tab::Research,
    Tab::Order,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Execute(Action),
    WorkshopBatch(Id),
    PickDestination(Id),
    Close,
}

pub struct ConsolePlugin;

impl Plugin for ConsolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ConsoleView>()
            .add_systems(PreUpdate, shell::pointer.after(bevy::ui::UiSystem::Focus))
            .add_systems(
                PostUpdate,
                shell::render
                    .before(bevy::ui::UiSystem::Prepare)
                    .before(bevy::ui::UiSystem::Stack),
            );
    }
}

#[derive(Default, Resource)]
pub struct ConsoleView {
    screen: Option<Screen>,
    custom_station: Option<fn(StationKind) -> bool>,
    dirty: bool,
}

struct Screen {
    id: Id,
    kind: StationKind,
    tab: Tab,
    details: bool,
    target: Option<Id>,
    batches: u32,
    updated: u64,
    page: Page,
    row: usize,
    // Keep the selected study visible while the player operates the wells.
    study: Option<usize>,
    studies: &'static [Study],
    wells: usize,
    column: usize,
    hint: u8,
    notice: String,
    pending: Option<(Action, String)>,
    pointer: Option<Control>,
    sweep: inventory::QuickTransfer,
    trace: Option<(solfall_console::order::Reading, f32)>,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Close,
    Tab(Tab),
    Focus(usize, usize),
    Press(usize, usize),
    Sweep(usize),
    Page(bool),
    Batches(bool),
    Hint,
    Route,
}

/// Input from the host's replacement for the Station tab. Execution still
/// returns to the operator for reach checks and feedback.
pub enum StationInput {
    Close,
    Tab(Tab),
    Details,
    Message(&'static str),
    WorkshopBatch(solfall_console::inventory::Port),
    Execute(Action, &'static str),
}

// The host checks reach against the open station, so a custom control must
// never dispatch an action for a different station or another tab.
fn matches_station(action: Action, station: &solfall_sim::Station) -> bool {
    use solfall_console::{
        inventory::{Command as Transfer, Port},
        station::Command,
    };
    match action {
        Action::Inventory(
            Transfer::Insert { port, .. }
            | Transfer::TakeInput { port, .. }
            | Transfer::ReturnInputs { port, .. }
            | Transfer::DepositMatching(port)
            | Transfer::TakeOutput { port, .. },
        ) => port == Port::from(station),
        Action::Station(Command::Pause { id, kind, .. }) => {
            id == station.id && kind == station.kind
        }
        Action::Station(Command::Select {
            id,
            expected,
            recipe,
        }) => {
            id == station.id
                && expected == station.recipe
                && station.kind.recipes().contains(&recipe)
        }
        _ => false,
    }
}

impl ConsoleView {
    /// Replace only the Station tab for kinds supported by the host.
    pub fn use_custom_station(&mut self, supports: fn(StationKind) -> bool) {
        self.custom_station = Some(supports);
    }

    pub fn custom_station_id(&self) -> Option<Id> {
        let s = self.screen.as_ref()?;
        let supports = self.custom_station?;
        (s.tab == Tab::Station && !s.details && supports(s.kind)).then_some(s.id)
    }

    pub fn station_input(
        &mut self,
        f: &Factory,
        request: Option<StationInput>,
        check: impl FnMut(RouteKey) -> Result<(), String>,
    ) -> Option<Intent> {
        let id = self.custom_station_id()?;
        let s = self.screen.as_mut()?;
        // A replacement can have its own custom controls and reuse this ID.
        let Some(station) = f.stations.get(&id).filter(|live| live.kind == s.kind) else {
            self.close();
            return Some(Intent::Close);
        };
        if s.pending.is_some() {
            return None;
        }
        s.pointer = Some(match request? {
            StationInput::Close => Control::Close,
            StationInput::Tab(tab) => Control::Tab(tab),
            StationInput::Details => {
                // Keep retrofits, the full recipe list and live meters one click away.
                s.details = true;
                s.focus(0, 0);
                if s.refresh(f).is_err() {
                    self.close();
                    return Some(Intent::Close);
                }
                self.dirty = true;
                return None;
            }
            StationInput::Message(message) => {
                self.inform(message.into());
                return None;
            }
            StationInput::WorkshopBatch(port) => {
                if port != station.into() {
                    self.inform("Station or recipe changed".into());
                    return None;
                }
                return Some(Intent::WorkshopBatch(id));
            }
            StationInput::Execute(action, label) => {
                if !matches_station(action, station) {
                    s.notice = "Station or recipe changed".into();
                    self.dirty = true;
                    return None;
                }
                s.pending = Some((action, label.into()));
                return Some(Intent::Execute(action));
            }
        });
        self.input_with(f, &ButtonInput::default(), check)
    }

    pub fn open(&mut self, f: &Factory, id: Id) -> Result<(), String> {
        self.start(f, id, None)
    }

    pub fn open_route(&mut self, f: &Factory, id: Id, target: Id) -> Result<(), String> {
        self.start(f, id, Some(target))
    }

    fn start(&mut self, f: &Factory, id: Id, target: Option<Id>) -> Result<(), String> {
        self.close();
        let (tab, page) = if target.is_some() {
            (Tab::Routes, routing::page(f, id, target)?)
        } else {
            (Tab::Station, station::page(f, id)?)
        };
        self.screen = Some(Screen {
            id,
            kind: f.stations[&id].kind,
            tab,
            details: false,
            target,
            batches: 1,
            updated: f.ticks,
            page,
            row: 0,
            study: None,
            studies: f.studies(),
            wells: solfall_console::research::wells(f).len(),
            column: 0,
            hint: 0,
            notice: String::new(),
            pending: None,
            pointer: None,
            sweep: default(),
            trace: None,
        });
        Ok(())
    }

    pub fn is_open(&self) -> bool {
        self.screen.is_some()
    }
    pub fn id(&self) -> Option<Id> {
        self.screen.as_ref().map(|s| s.id)
    }
    pub fn tab(&self) -> Option<Tab> {
        self.screen.as_ref().map(|s| s.tab)
    }
    pub fn row(&self) -> usize {
        self.screen.as_ref().map_or(0, |s| s.row)
    }
    pub fn hint(&self) -> u8 {
        self.screen.as_ref().map_or(0, |s| s.hint)
    }
    pub fn notice(&self) -> &str {
        self.screen.as_ref().map_or("", |s| &s.notice)
    }

    /// Apply the player's pack reservations to a freshly drawn bill. Other
    /// rows can refer to station buffers or research wells, not the pack.
    pub fn restrict_pack_costs(&mut self, available: impl Fn(solfall_sim::Item) -> u32) {
        use solfall_console::{
            routing::Command::Connect,
            station::Command::{Craft, Retrofit},
        };
        let Some(screen) = self.screen.as_mut().filter(|_| self.dirty) else {
            return;
        };
        if screen.tab == Tab::Research {
            research::restrict(&mut screen.page, screen.wells, available);
            return;
        }
        let mut adjusted = false;
        for row in &mut screen.page.panel.rows {
            let Some(button) = row.buttons.iter_mut().find(|b| {
                matches!(
                    b.action,
                    Action::Station(Craft { .. } | Retrofit { .. }) | Action::Routing(Connect(_))
                )
            }) else {
                continue;
            };
            for cost in &mut row.costs {
                let free = available(cost.item);
                if free < cost.have {
                    adjusted = true;
                    cost.have = free;
                    if free < cost.need && button.disabled.is_none() {
                        button.disabled =
                            Some(format!("Unlock {} in the pack with L", cost.item.name()));
                    }
                }
            }
        }
        if adjusted && screen.workbench() {
            screen.page.stats[2].value = screen
                .rows()
                .iter()
                .filter(|r| r.buttons.iter().any(|b| b.disabled.is_none()))
                .count()
                .to_string();
        }
    }

    pub fn inform(&mut self, message: String) {
        if let Some(s) = &mut self.screen {
            s.notice = message;
            self.dirty = true;
        }
    }

    pub fn close(&mut self) {
        self.screen = None;
        self.dirty = true;
    }

    /// Advance from the same frame clock as the host, including virtual input.
    pub fn update_trace(&mut self, delta_seconds: f32) {
        if let Some((_, elapsed)) = self.screen.as_mut().and_then(|s| s.trace.as_mut()) {
            *elapsed = (*elapsed + delta_seconds).clamp(0., 4.);
        }
    }

    /// Call after committing or rejecting Execute. A successful reading plays
    /// without taking the keyboard away from the operator.
    pub fn feedback(&mut self, f: &Factory, result: Result<(), String>) {
        let custom = self.custom_station_id().is_some();
        let Some(s) = self.screen.as_mut() else {
            return;
        };
        let Some((action, label)) = s.pending.take() else {
            return;
        };
        let filled = result.is_ok()
            && matches!(
                action,
                Action::Research(solfall_console::research::Command::FillBoth(_))
            );
        s.notice = match result {
            Err(reason) => reason,
            Ok(()) if custom => label,
            Ok(()) if let Action::Research(cmd) = action => research::feedback(cmd),
            Ok(()) => {
                if matches!(
                    action,
                    Action::Order(solfall_console::order::Command::ReadTrace(_))
                ) {
                    s.trace = solfall_console::order::reading(f).map(|v| (v, 0.));
                }
                format!("{label} applied")
            }
        };
        self.dirty = true;
        if s.refresh(f).is_err() {
            self.close();
        } else if filled
            && let Some(study) = s.study
            && research::ready(&s.rows()[study])
        {
            s.row = study;
            s.column = 0;
        }
    }

    pub fn input(&mut self, f: &Factory, keys: &ButtonInput<KeyCode>) -> Option<Intent> {
        self.input_with(f, keys, |_| Ok(()))
    }

    /// Preview clearance here. Check again at commit, alongside station reach.
    pub fn input_with(
        &mut self,
        f: &Factory,
        keys: &ButtonInput<KeyCode>,
        mut check: impl FnMut(RouteKey) -> Result<(), String>,
    ) -> Option<Intent> {
        let s = self.screen.as_mut()?;
        let pointer = s.pointer.take();
        let command = s.key(keys).or(pointer);
        if !f.stations.contains_key(&s.id) || command == Some(Control::Close) {
            self.close();
            return Some(Intent::Close);
        }
        // Dispatch against the snapshot actually drawn, never a newly sorted row.
        let mut intent = None;
        let mut refresh = f.ticks.abs_diff(s.updated) >= u64::from(HZ / 4);
        if let Some(c) = command {
            self.dirty = true;
            match c {
                Control::Close => unreachable!(),
                Control::Tab(tab) => {
                    if s.tabs().contains(&tab) && (tab != s.tab || s.details) {
                        s.tab = tab;
                        s.details = false;
                        s.focus(0, 0);
                        s.trace = None;
                        s.sweep.clear();
                        refresh = true;
                    }
                }
                Control::Route if s.tab == Tab::Routes => {
                    let id = s.id;
                    self.close();
                    return Some(Intent::PickDestination(id));
                }
                Control::Route => {}
                Control::Batches(more) if s.workbench() => {
                    s.batches = if more {
                        s.batches.saturating_add(1)
                    } else {
                        s.batches.saturating_sub(1).max(1)
                    };
                    s.focus(s.row, 0);
                    refresh = true;
                }
                Control::Batches(_) => {}
                Control::Page(next) if s.tab == Tab::Research => {
                    s.focus(
                        if next {
                            s.rows().len() - 1
                        } else {
                            s.first_study()
                        },
                        0,
                    );
                }
                Control::Page(next) => {
                    let page = s.row / ROWS;
                    let index = if next {
                        page + 1
                    } else {
                        page.saturating_sub(1)
                    };
                    if index * ROWS < s.rows().len() {
                        s.focus(index * ROWS, 0);
                    }
                }
                Control::Focus(r, c) => s.focus(r, c),
                Control::Hint => {
                    s.notice.clear();
                    if let Some(row) = s.hint_row().filter(|r| r.hint.is_some()) {
                        let levels = if s.tab == Tab::Order && order::diagram(row).is_some() {
                            3
                        } else {
                            2
                        };
                        s.hint = (s.hint + 1) % levels;
                    }
                }
                Control::Press(r, c) => {
                    if let Some(Action::Routing(solfall_console::routing::Command::Connect(key))) =
                        s.rows()
                            .get(r)
                            .and_then(|row| row.buttons.get(c))
                            .filter(|b| b.disabled.is_none())
                            .map(|b| b.action)
                    {
                        refresh = true;
                        if let Err(reason) = check(key) {
                            s.notice = reason;
                        } else {
                            intent = s.press(r, c, false);
                        }
                    } else {
                        intent = s.press(r, c, false);
                    }
                }
                Control::Sweep(r) => intent = s.press(r, 0, true),
            }
        }
        if refresh {
            match s.refresh(f) {
                Ok(changed) => self.dirty |= changed,
                Err(_) => {
                    self.close();
                    return Some(Intent::Close);
                }
            }
        }
        if s.tab == Tab::Routes && s.target.is_some() && (refresh || self.dirty) {
            routing::restrict(&mut s.page, check);
        }
        intent
    }
}

impl Screen {
    fn rows(&self) -> &[Row] {
        &self.page.panel.rows
    }
    fn selected(&self) -> Option<&Row> {
        self.rows().get(self.row)
    }
    fn hint_row(&self) -> Option<&Row> {
        self.rows().get(self.study.unwrap_or(self.row))
    }
    fn workbench(&self) -> bool {
        self.tab == Tab::Station && self.kind.is_bench()
    }
    fn tabs(&self) -> &'static [Tab] {
        if self.kind == StationKind::ResearchBench {
            if self.studies.contains(&Study::AutomatedAssembly) {
                &TABS
            } else {
                &TABS[..4]
            }
        } else if self.kind.has_ports() {
            &TABS[..3]
        } else {
            &TABS[..2]
        }
    }
    fn focus(&mut self, row: usize, column: usize) {
        self.row = row.min(self.rows().len().saturating_sub(1));
        if self.tab == Tab::Research && self.row >= self.first_study() {
            self.study = Some(self.row);
        }
        self.column = column.min(
            self.selected()
                .map_or(0, |r| r.buttons.len().saturating_sub(1)),
        );
        self.notice.clear();
        self.hint = 0;
    }
    fn press(&mut self, r: usize, c: usize, drag: bool) -> Option<Intent> {
        if self.pending.is_some() || (drag && self.tab != Tab::Inventory) {
            return None;
        }
        let button = self.rows().get(r)?.buttons.get(c)?;
        let action = button.action;
        let reason = button.disabled.clone();
        let label = if drag {
            "Transfer".to_owned()
        } else {
            button.label.clone()
        };
        if drag && reason.is_some() {
            return None;
        }
        let action = if drag {
            self.sweep.visit(action)?
        } else {
            action
        };
        self.focus(r, c);
        if let Some(reason) = reason {
            self.notice = reason;
            return None;
        }
        self.pending = Some((action, label));
        Some(Intent::Execute(action))
    }
    fn refresh(&mut self, f: &Factory) -> Result<bool, String> {
        self.updated = f.ticks;
        self.kind = f.stations.get(&self.id).ok_or("Station removed")?.kind;
        let page = match self.tab {
            Tab::Station => station::page_with_batches(f, self.id, self.batches)?,
            Tab::Inventory => inventory::page(f, self.id)?,
            Tab::Research => research::page(f, self.id)?,
            Tab::Routes => routing::page(f, self.id, self.target)?,
            Tab::Order => order::page(f, self.id)?,
        };
        if page == self.page {
            return Ok(false);
        }
        // Starting or reopening a live study must never leave Cancel as
        // the default Enter action. Keep the study visible and focus Pause.
        let follow_live = self.tab == Tab::Research
            && self.study.is_none_or(|i| self.rows()[i].progress.is_none());
        if self.tab == Tab::Research {
            self.refresh_study(&page);
        } else {
            self.study = None;
        }
        let next = page.panel.rows.get(self.row);
        if let Some(old) = self.selected().and_then(|r| r.buttons.get(self.column))
            && old.disabled.as_ref() == Some(&self.notice)
        {
            self.notice.clear();
        }
        if self.selected().map(|r| (&r.label, r.item)) != next.map(|r| (&r.label, r.item))
            || self.column >= next.map_or(1, |r| r.buttons.len().max(1))
        {
            self.column = 0;
            self.hint = 0;
        }
        self.page = page;
        if follow_live
            && self
                .study
                .is_some_and(|i| self.rows()[i].progress.is_some())
        {
            self.row = self.wells;
            self.column = 1;
        }
        self.row = self.row.min(self.rows().len().saturating_sub(1));
        Ok(true)
    }

    fn key(&self, keys: &ButtonInput<KeyCode>) -> Option<Control> {
        use KeyCode::*;
        let hit = |k| keys.just_pressed(k);
        if hit(Escape) || hit(KeyE) || hit(Tab) {
            return Some(Control::Close);
        }
        for (k, &tab) in [Digit1, Digit2, Digit3, Digit4, Digit5]
            .into_iter()
            .zip(self.tabs())
        {
            if hit(k) {
                return Some(Control::Tab(tab));
            }
        }
        let (r, c) = (self.row, self.column);
        let len = self.selected().map_or(0, |r| r.buttons.len()).max(1);
        Some(if hit(ArrowUp) {
            Control::Focus(r.saturating_sub(1), 0)
        } else if hit(ArrowDown) {
            Control::Focus(r + 1, 0)
        } else if hit(ArrowLeft) {
            Control::Focus(r, (c + len - 1) % len)
        } else if hit(ArrowRight) {
            Control::Focus(r, (c + 1) % len)
        } else if hit(PageUp) || hit(PageDown) {
            Control::Page(hit(PageDown))
        } else if hit(KeyH) {
            Control::Hint
        } else if hit(Equal) || hit(Minus) {
            Control::Batches(hit(Equal))
        } else if hit(KeyR) {
            Control::Route
        } else if hit(Enter) || hit(NumpadEnter) {
            Control::Press(r, c)
        } else {
            return None;
        })
    }
}
