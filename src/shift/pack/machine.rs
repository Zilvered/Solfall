//! A live view of manual ports. All transfers still go through the console.
use solfall_console::{
    Action,
    inventory::{Command as Transfer, Port, Quantity},
    station::Command as Control,
};
use solfall_sim::{FUELS, Factory, Id, Item, Recipe, Station, StationKind, StationState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    Load(Item, Quantity),
    TakeOutput(Item, u32),
    TakeInput(Item),
    Return,
    Pause,
    Select(Recipe),
}

/// One row per recipe ingredient, fuel option or stored product.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot {
    pub item: Item,
    pub count: u32,
    pub fuel: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Snapshot {
    pub id: Id,
    pub kind: StationKind,
    pub has_order: bool,
    pub recipe: Option<Recipe>,
    pub state: StationState,
    pub status: String,
    pub paused: bool,
    pub progress: f32,
    /// Seconds of work at rated speed. A shared boiler can take longer.
    pub remaining_secs: u32,
    pub rated_per_min: u32,
    pub supply: Option<Id>,
    pub warning: Option<String>,
    pub slots: Vec<Slot>,
    pub output: Option<Item>,
    pub output_count: u32,
    /// Includes finished goods left from an earlier recipe.
    pub output_total: u32,
    pub next_recipe: Option<Recipe>,
    steps_running: u64,
}

fn slots(factory: &Factory, station: &Station) -> Vec<Slot> {
    use StationKind::*;
    if station.kind.storage() {
        return Vec::new();
    }
    let bill = match station.kind {
        Boiler => &[(Item::Water, 1)][..],
        ResearchBench => solfall_console::research::wells(factory),
        _ => station.recipe.map_or(&[][..], Recipe::inputs),
    };
    let mut rows = Vec::with_capacity(ROWS);
    for &(item, _) in bill {
        rows.push(Slot {
            item,
            count: station.input.get(item),
            fuel: false,
        });
    }
    if matches!(station.kind, Boiler | Hearth) {
        for item in FUELS {
            // Wood in a charcoal recipe already has a row for the shared stack.
            if !bill.iter().any(|&(i, _)| i == item) {
                rows.push(Slot {
                    item,
                    count: station.input.get(item),
                    fuel: true,
                });
            }
        }
    }
    rows
}

impl Snapshot {
    pub fn has_output(&self) -> bool {
        self.recipe.is_some() || self.kind.storage()
    }

    pub fn supports(kind: StationKind) -> bool {
        use StationKind::*;
        kind.storage()
            || matches!(
                kind,
                Hearth
                    | Boiler
                    | Crusher
                    | ResearchBench
                    | ForgeHammer
                    | Wiremill
                    | FirebrickFurnace
                    | Bender
                    | Assembler
                    | ElectricFurnace
            )
    }

    pub fn read(factory: &Factory, id: Id) -> Option<Self> {
        let station = factory.stations.get(&id)?;
        let kind = station.kind;
        if !Self::supports(kind) {
            return None;
        }
        let recipe = station.recipe;
        let next_recipe = recipe.and_then(|current| {
            let recipes = kind.recipes();
            let index = recipes.iter().position(|&r| r == current)?;
            recipes
                .iter()
                .cycle()
                .skip(index + 1)
                .take(recipes.len() - 1)
                .copied()
                .find(|r| {
                    r.unlock()
                        .is_none_or(|gate| factory.progress.researched(gate))
                })
        });
        let (state, mut status) = factory.status_detail(id);
        if state == StationState::VentBlocked {
            status = crate::shift::vents::fix(kind).into();
        }
        let progress = station.fraction();
        // Assemblers can automate recipes with zero hand-crafting time.
        // Their own cycle is still ten seconds.
        let seconds = station.seconds();
        let remaining_secs = match recipe {
            Some(r) if station.input.has(r.inputs(), 1) && state != StationState::OutputFull => {
                seconds - (progress * seconds as f32) as u32
            }
            _ => 0,
        };
        let rated_per_min = recipe.map_or(0, |r| 60 * r.output().1 / seconds);
        let (supply, warning) = crate::shift::interface::station::supply(factory, station);
        let product = recipe.map(|r| r.output().0);
        // A previous product can still be ready after changing recipes.
        let output = product
            .filter(|&i| station.output.get(i) > 0)
            .or_else(|| station.output.iter().next().map(|(i, _)| i))
            .or(product);
        Some(Self {
            id,
            kind,
            has_order: kind == StationKind::ResearchBench && !factory.is_demo(),
            recipe,
            state,
            status,
            paused: station.paused,
            progress,
            remaining_secs,
            rated_per_min,
            supply,
            warning,
            slots: slots(factory, station),
            output,
            output_count: output.map_or(0, |i| station.output.get(i)),
            output_total: station.output.iter().map(|(_, count)| count).sum(),
            next_recipe,
            steps_running: station.steps_running,
        })
    }

    pub fn port(&self) -> Port {
        Port {
            id: self.id,
            kind: self.kind,
            recipe: self.recipe,
        }
    }

    pub fn command(&self, op: Op) -> Action {
        let port = self.port();
        match op {
            Op::Load(item, quantity) => Transfer::Insert {
                port,
                item,
                quantity,
            }
            .into(),
            Op::TakeOutput(item, count) => Transfer::TakeOutput { port, item, count }.into(),
            Op::TakeInput(item) => Transfer::TakeInput { port, item }.into(),
            Op::Return => Transfer::ReturnInputs {
                port,
                steps_running: self.steps_running,
            }
            .into(),
            Op::Pause => Control::Pause {
                id: self.id,
                kind: port.kind,
                paused: !self.paused,
            }
            .into(),
            Op::Select(recipe) => Control::Select {
                id: self.id,
                expected: port.recipe,
                recipe,
            }
            .into(),
        }
    }
}

// Paging is a view over the original per-item storage ledger.
pub(super) const ROWS: usize = 4;
pub(super) const RECIPES: usize = 9;
pub(super) const STORAGE_SLOTS: usize = 20;

impl super::Pack {
    pub(in crate::shift) fn select_recipe(
        &mut self,
        factory: &mut Factory,
        id: Id,
        expected: Option<Recipe>,
        recipe: Recipe,
    ) -> Result<String, String> {
        let mut notice = String::new();
        solfall_console::station::select(factory, id, expected, recipe, |station, bag| {
            self.layout.reconcile(bag);
            self.layout.return_hearth(station)?;
            self.grab = None;
            notice = "Recipe changed · Hearth items returned to pack".into();
            Ok(())
        })?;
        Ok(notice)
    }

    pub(super) fn recipe_count(&self) -> usize {
        self.machine.as_ref().map_or(0, |m| m.kind.recipes().len())
    }

    pub(super) fn listed_recipe(&self, row: usize) -> Option<Recipe> {
        self.machine
            .as_ref()?
            .kind
            .recipes()
            .get(self.recipe_start? + row)
            .copied()
    }

    pub(super) fn toggle_recipes(&mut self) {
        if self.recipe_start.take().is_none()
            && let Some(m) = &self.machine
            && let Some(current) = m.recipe
        {
            let list = m.kind.recipes();
            let active = list.iter().position(|&r| r == current).unwrap_or(0);
            self.recipe_start = Some(
                active
                    .saturating_sub(RECIPES / 2)
                    .min(list.len().saturating_sub(RECIPES)),
            );
        }
    }

    pub(super) fn scroll_recipes(&mut self, rows: isize) {
        if let Some(start) = self.recipe_start {
            self.recipe_start = Some(
                start
                    .saturating_add_signed(rows)
                    .min(self.recipe_count().saturating_sub(RECIPES)),
            );
        }
    }

    pub(super) fn choose_recipe(&mut self, row: usize) {
        let Some(r) = self.listed_recipe(row) else {
            return;
        };
        self.recipe_start = None;
        if self.machine.as_ref().is_some_and(|m| m.recipe != Some(r)) {
            self.transfer(Op::Select(r));
        }
    }

    pub(super) fn storage(&self) -> bool {
        self.machine.as_ref().is_some_and(|m| m.kind.storage())
    }

    pub(super) fn stock_pages(&self) -> usize {
        self.chest().map_or(1, super::chest::Chest::pages)
    }

    pub(super) fn page_stock(&mut self, delta: isize) {
        self.stock_page =
            (self.stock_page as isize + delta).rem_euclid(self.stock_pages() as isize) as usize;
    }

    pub(super) fn stock_index(&self, row: usize) -> usize {
        (self.stock_page % self.stock_pages()) * STORAGE_SLOTS + row
    }

    pub(super) fn supply(&self, row: usize) -> Option<Slot> {
        if let Some(chest) = self.chest() {
            return chest.slot(self.stock_index(row));
        }
        self.machine.as_ref()?.slots.get(row).copied()
    }

    pub(super) fn input_item(&self, action: super::Action) -> Option<Item> {
        match action {
            super::Action::Load => Some(self.supply(0)?.item),
            super::Action::Supply(i) => Some(self.supply(i)?.item),
            _ => None,
        }
    }

    pub(super) fn click_input(&mut self, action: super::Action, right: bool, stack: bool) {
        use solfall::console_view::StationInput;
        let Some(machine) = &self.machine else { return };
        if machine.kind.storage() {
            if let super::Action::Supply(i) = action
                && let Some(slot) = self.supply(i)
            {
                let source = super::Source::Output(machine.port(), Some(self.stock_index(i)));
                if stack {
                    self.source = Some(source);
                    self.transfer(Op::TakeOutput(slot.item, slot.count));
                } else {
                    self.grab = Some(super::Grab {
                        source,
                        item: slot.item,
                        amount: if right {
                            slot.count.div_ceil(2)
                        } else {
                            slot.count
                        },
                        pointer: true,
                    });
                }
            }
            return;
        }
        let Some(item) = self.input_item(action) else {
            return;
        };
        if right {
            if item == Item::Water {
                self.request = Some(StationInput::Message(
                    "Water already in the tank stays there",
                ));
            } else if machine.kind == StationKind::ResearchBench {
                self.request = Some(StationInput::Message("Open Research to return samples"));
            } else {
                self.transfer(Op::TakeInput(item));
            }
        } else {
            self.transfer(Op::Load(
                item,
                if stack { Quantity::Max } else { Quantity::One },
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Item::{Coal, CoalDust, CrushedCopper, Pipe, RawCopper, Stone, Water, Wood};
    use Quantity::{Half, Max, One};
    use solfall_console::apply;
    use solfall_sim::{BUFFER, HZ, LinkKind, Tile};

    fn rig() -> (Factory, Id, Id) {
        let mut f = Factory::default();
        for kind in [
            StationKind::Workbench,
            StationKind::Boiler,
            StationKind::Crusher,
        ] {
            for &(item, count) in kind.cost() {
                f.inventory.add(item, count);
            }
        }
        for (item, n) in [(Pipe, 1), (Coal, 8), (Water, 4), (RawCopper, BUFFER + 1)] {
            f.inventory.add(item, n);
        }
        f.place(StationKind::Workbench, Tile::new(-1, 0, 0))
            .unwrap();
        let boiler = f.place(StationKind::Boiler, Tile::default()).unwrap();
        let id = f.place(StationKind::Crusher, Tile::new(1, 0, 0)).unwrap();
        (f, boiler, id)
    }

    fn run(f: &mut Factory, seconds: u32) {
        for _ in 0..seconds * HZ {
            f.tick();
        }
    }

    fn hot() -> (Factory, Id) {
        let (mut f, boiler, id) = rig();
        f.connect(boiler, id, LinkKind::Steam).unwrap();
        f.insert(boiler, Water, 4).unwrap();
        f.insert(boiler, Coal, 4).unwrap();
        run(&mut f, 120);
        assert!(f.stations[&boiler].hot());
        (f, id)
    }

    fn act(f: &mut Factory, id: Id, op: Op) -> Result<(), String> {
        let command = Snapshot::read(f, id).unwrap().command(op);
        apply(f, command)
    }

    #[test]
    fn reports_steam_even_when_empty_and_never_switches_recipe_on_drop() {
        let (mut f, boiler, id) = rig();
        assert_eq!(Snapshot::read(&f, boiler).unwrap().slots[0].item, Water);
        assert!(Snapshot::read(&f, 999).is_none());
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!((view.state, view.supply), (StationState::NeedsInput, None));
        assert_eq!(
            view.warning.as_deref(),
            Some("Steam pipe\nX boiler · E here")
        );
        let before = f.clone();
        assert!(act(&mut f, id, Op::Load(Coal, One)).is_err());
        assert_eq!(f, before);
        act(&mut f, id, Op::Load(RawCopper, One)).unwrap();
        run(&mut f, 10);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(view.state, StationState::NeedsService);
        assert_eq!(
            (view.progress, view.slots[0].count, view.output_total),
            (0., 1, 0)
        );
        f.connect(boiler, id, LinkKind::Steam).unwrap();
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(view.supply, Some(boiler));
        assert_eq!(
            view.warning,
            Some(format!("Boiler needs water\nI at #{boiler}"))
        );
        f.insert(boiler, Water, 1).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().warning,
            Some(format!("Boiler needs fuel\nI at #{boiler}"))
        );
        f.insert(boiler, Coal, 1).unwrap();
        assert_eq!(Snapshot::read(&f, id).unwrap().state, StationState::Warming);
        f.set_paused(boiler, true).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().warning,
            Some(format!("Boiler paused\nP at #{boiler}"))
        );
    }

    #[test]
    fn pause_preserves_the_batch_and_one_ore_yields_two_collectible_units_once() {
        let (mut f, id) = hot();
        act(&mut f, id, Op::Load(RawCopper, One)).unwrap();
        run(&mut f, 5);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(view.state, StationState::Running);
        assert_eq!(view.warning, None);
        assert_eq!(
            (view.slots[0].item, view.output.unwrap()),
            (RawCopper, CrushedCopper)
        );
        assert_eq!(
            (view.progress, view.remaining_secs, view.rated_per_min),
            (0.5, 5, 12)
        );
        for paused in [false, true] {
            let before = f.clone();
            assert!(act(&mut f, id, Op::Select(Recipe::CoalDust)).is_err());
            assert_eq!(f, before);
            let view = Snapshot::read(&f, id).unwrap();
            assert_eq!((view.paused, view.progress), (paused, 0.5));
            act(&mut f, id, Op::Pause).unwrap();
            if !paused {
                run(&mut f, 10);
            }
        }
        run(&mut f, 4);
        assert_eq!(Snapshot::read(&f, id).unwrap().remaining_secs, 1);
        run(&mut f, 1);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(
            (view.slots[0].count, view.output_count, view.remaining_secs),
            (0, 2, 0)
        );
        let collect = view.command(Op::TakeOutput(CrushedCopper, 2));
        apply(&mut f, collect).unwrap();
        assert!(apply(&mut f, collect).is_err());
        assert_eq!(f.inventory.get(RawCopper), BUFFER);
        assert_eq!(f.inventory.get(CrushedCopper), 2);
        f.validate().unwrap();
    }

    #[test]
    fn switching_between_batches_invalidates_old_ports_and_collects_both_products() {
        let (mut f, id) = hot();
        act(&mut f, id, Op::Load(RawCopper, One)).unwrap();
        run(&mut f, 10);
        let old = Snapshot::read(&f, id).unwrap();
        act(&mut f, id, Op::Select(Recipe::CoalDust)).unwrap();
        assert!(apply(&mut f, old.command(Op::TakeOutput(CrushedCopper, 2))).is_err());
        act(&mut f, id, Op::Load(Coal, One)).unwrap();
        run(&mut f, 10);
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(
            (
                view.recipe.unwrap(),
                view.slots[0].item,
                view.output.unwrap()
            ),
            (Recipe::CoalDust, Coal, CoalDust)
        );
        assert_eq!(
            (view.rated_per_min, view.output_count, view.output_total),
            (6, 1, 3)
        );
        act(&mut f, id, Op::TakeOutput(CoalDust, 1)).unwrap();
        assert_eq!(f.inventory.get(CrushedCopper), 0);
        assert_eq!(Snapshot::read(&f, id).unwrap().output, Some(CrushedCopper));
        act(&mut f, id, Op::TakeOutput(CrushedCopper, 2)).unwrap();
        assert_eq!(
            (f.inventory.get(CrushedCopper), f.inventory.get(CoalDust)),
            (2, 1)
        );
        act(&mut f, id, Op::Select(Recipe::CrushedCopper)).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().recipe.unwrap(),
            Recipe::CrushedCopper
        );
    }

    #[test]
    fn full_buffers_stop_transfers_and_work_until_collection() {
        let (mut f, id) = hot();
        act(&mut f, id, Op::Load(RawCopper, Half)).unwrap();
        assert_eq!(
            Snapshot::read(&f, id).unwrap().slots[0].count,
            (BUFFER + 1).div_ceil(2)
        );
        act(&mut f, id, Op::Load(RawCopper, Max)).unwrap();
        assert!(act(&mut f, id, Op::Load(RawCopper, One)).is_err());
        assert_eq!(f.inventory.get(RawCopper), 1);
        run(&mut f, BUFFER / 2 * 10);
        let full = Snapshot::read(&f, id).unwrap();
        assert_eq!(full.state, StationState::OutputFull);
        assert_eq!(
            (full.output_count, full.slots[0].count),
            (BUFFER, BUFFER / 2)
        );
        run(&mut f, 10);
        assert_eq!(Snapshot::read(&f, id).unwrap(), full);
        act(&mut f, id, Op::TakeOutput(CrushedCopper, BUFFER)).unwrap();
        run(&mut f, 10);
        assert_eq!(Snapshot::read(&f, id).unwrap().output_total, 2);
    }

    fn install(f: &mut Factory, kind: StationKind, z: i32) -> Id {
        f.progress.studies.insert(kind.unlock().unwrap());
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
        f.place(kind, Tile::new(0, 0, z)).unwrap()
    }

    #[test]
    fn wiremill_rejects_wrong_inputs_stale_controls_and_mid_batch_changes() {
        let (mut f, crusher) = hot();
        let boiler = Snapshot::read(&f, crusher).unwrap().supply.unwrap();
        let mill = install(&mut f, StationKind::Wiremill, 1);
        f.inventory.add(Pipe, 1);
        f.connect(boiler, mill, LinkKind::Steam).unwrap();
        f.inventory.add(Item::Copper, 1);
        f.inventory.add(Item::Tin, 1);

        let old = Snapshot::read(&f, mill).unwrap();
        assert_eq!(old.recipe, Some(Recipe::CopperWire));
        assert!(act(&mut f, mill, Op::Load(Item::Tin, One)).is_err());
        act(&mut f, mill, Op::Select(Recipe::TinWire)).unwrap();
        assert!(apply(&mut f, old.command(Op::Load(Item::Copper, One))).is_err());
        assert!(apply(&mut f, old.command(Op::Select(Recipe::TinWire))).is_err());
        act(&mut f, mill, Op::Load(Item::Tin, One)).unwrap();
        run(&mut f, 5);
        assert!(act(&mut f, mill, Op::Select(Recipe::CopperWire)).is_err());
        let view = Snapshot::read(&f, mill).unwrap();
        assert_eq!(
            (view.slots[0].item, view.output.unwrap()),
            (Item::Tin, Item::TinWire)
        );
        assert_eq!((view.progress, view.rated_per_min), (0.5, 12));
        run(&mut f, 5);
        act(&mut f, mill, Op::TakeOutput(Item::TinWire, 2)).unwrap();
        assert_eq!(f.inventory.get(Item::TinWire), 2);
    }

    #[test]
    fn empty_bender_reports_turbine_and_upstream_boiler_faults() {
        let (mut f, boiler, _) = rig();
        let turbine = install(&mut f, StationKind::Turbine, 1);
        let bender = install(&mut f, StationKind::Bender, 2);
        let view = |f: &Factory| {
            let panel = Snapshot::read(f, bender).unwrap();
            if let Some(hint) = &panel.warning {
                assert!(
                    hint.lines().count() <= 2
                        && hint.lines().all(|line| line.chars().count() <= 20),
                    "{hint}"
                );
            }
            panel
        };
        assert!(view(&f).warning.unwrap().contains("LV cable"));
        f.inventory.add(Item::TinCable, 1);
        f.connect(turbine, bender, LinkKind::Power).unwrap();
        assert_eq!(view(&f).supply, Some(turbine));
        assert!(view(&f).warning.unwrap().contains("Steam pipe"));
        f.connect(boiler, turbine, LinkKind::Steam).unwrap();
        assert_eq!(view(&f).state, StationState::NeedsInput);
        assert_eq!(
            view(&f).warning,
            Some(format!("Boiler needs water\nI at #{boiler}"))
        );
        f.set_paused(turbine, true).unwrap();
        assert_eq!(
            view(&f).warning,
            Some(format!("Turbine paused\nP at #{turbine}"))
        );
        f.set_paused(turbine, false).unwrap();
        f.stations.get_mut(&boiler).unwrap().blocked_vent = true;
        assert_eq!(
            view(&f).warning,
            Some(format!("Boiler #{boiler}\nClear chimney"))
        );
        f.stations.get_mut(&boiler).unwrap().blocked_vent = false;
        f.set_paused(boiler, true).unwrap();
        assert_eq!(
            view(&f).warning,
            Some(format!("Boiler paused\nP at #{boiler}"))
        );
        f.set_paused(boiler, false).unwrap();
        f.insert(boiler, Water, 4).unwrap();
        f.insert(boiler, Coal, 4).unwrap();
        assert_eq!(
            view(&f).warning,
            Some(format!("Boiler #{boiler}\nWait for heat"))
        );
        run(&mut f, 120);
        assert_eq!(view(&f).warning, None);
        f.inventory.add(Item::Steel, 1);
        act(&mut f, bender, Op::Load(Item::Steel, One)).unwrap();
        run(&mut f, 2);
        f.set_paused(turbine, true).unwrap();
        run(&mut f, 1);
        let stopped = view(&f);
        assert_eq!(stopped.state, StationState::NeedsService);
        assert_eq!(stopped.progress, 0.2);
        assert_eq!(
            stopped.warning,
            Some(format!("Turbine paused\nP at #{turbine}"))
        );
        f.set_paused(turbine, false).unwrap();
        run(&mut f, 8);
        let ready = view(&f);
        assert_eq!(
            (ready.recipe.unwrap(), ready.rated_per_min),
            (Recipe::PressPlate, 6)
        );
        assert_eq!(
            (ready.output.unwrap(), ready.output_count),
            (Item::SteelPlate, 1)
        );
        act(&mut f, bender, Op::Pause).unwrap();
        assert!(view(&f).paused);
        act(&mut f, bender, Op::TakeOutput(Item::SteelPlate, 1)).unwrap();
        assert_eq!(f.inventory.get(Item::SteelPlate), 1);
    }

    #[test]
    fn every_manual_inlet_has_an_item_row_and_non_manual_stations_keep_their_meters() {
        let mut f = Factory::default();
        f.progress.studies.extend(solfall_sim::Study::ALL);
        for (x, &kind) in StationKind::ALL.iter().enumerate() {
            for &(i, n) in kind.cost() {
                f.inventory.add(i, n);
            }
            let id = f.place(kind, Tile::new(x as i32, 0, 0)).unwrap();
            let s = &f.stations[&id];
            let Some(panel) = Snapshot::read(&f, id) else {
                assert!(!Item::ALL.iter().any(|&i| s.accepts(i)), "Missing {kind:?}");
                continue;
            };
            if kind.storage() {
                assert!(panel.slots.is_empty());
                continue;
            }
            for &i in Item::ALL {
                assert_eq!(
                    panel.slots.iter().filter(|p| p.item == i).count(),
                    usize::from(s.accepts(i)),
                    "{kind:?} / {i:?}"
                );
            }
            assert!(panel.slots.len() <= ROWS);
            assert_eq!(panel.has_output(), s.recipe.is_some());
        }
    }

    #[test]
    fn boiler_takes_litres_and_spare_fuel_but_does_not_return_spent_heat_or_water() {
        let (mut f, id, _) = rig();
        act(&mut f, id, Op::Load(Water, Max)).unwrap();
        assert!(act(&mut f, id, Op::Load(Water, One)).is_err());
        act(&mut f, id, Op::Load(Coal, Quantity::Stack(3))).unwrap();
        f.tick();
        let spare = f.stations[&id].input.get(Coal);
        act(&mut f, id, Op::Return).unwrap();
        assert_eq!(f.stations[&id].water_litres(), 4.);
        assert_eq!(f.inventory.get(Coal), 5 + spare);
    }

    #[test]
    fn every_assembler_recipe_uses_the_machine_clock_and_has_a_button_for_each_input() {
        let mut f = Factory::default();
        f.progress.studies.extend(solfall_sim::Study::ALL);
        let kind = StationKind::Assembler;
        let id = install(&mut f, kind, 1);
        for &r in kind.recipes() {
            let panel = Snapshot::read(&f, id).unwrap();
            assert_eq!(panel.recipe, Some(r));
            assert_eq!(panel.rated_per_min, 6 * r.output().1);
            assert_eq!(panel.slots.len(), r.inputs().len());
            assert!(panel.slots.len() <= ROWS);
            for (slot, &(item, _)) in panel.slots.iter().zip(r.inputs()) {
                assert_eq!(slot.item, item);
            }
            act(&mut f, id, Op::Select(panel.next_recipe.unwrap())).unwrap();
        }
        assert_eq!(f.stations[&id].recipe, Some(kind.recipes()[0]));
    }

    #[test]
    fn furnace_and_assembler_inputs_share_the_real_bill_and_return_unused_material() {
        for kind in [StationKind::FirebrickFurnace, StationKind::Assembler] {
            let mut f = Factory::default();
            let id = install(&mut f, kind, 1);
            let recipe = f.stations[&id].recipe.unwrap();
            assert_eq!(recipe.inputs().len(), 2);
            for (i, &(item, n)) in recipe.inputs().iter().enumerate() {
                f.inventory.add(item, n);
                let view = Snapshot::read(&f, id).unwrap();
                assert_eq!(view.slots[i].item, item);
                act(&mut f, id, Op::Load(item, Max)).unwrap();
                assert_eq!(f.inventory.get(item), 0);
            }
            assert!(f.stations[&id].input.has(recipe.inputs(), 1));
            act(&mut f, id, Op::Return).unwrap();
            assert!(f.inventory.has(recipe.inputs(), 1));
        }
    }

    #[test]
    fn the_charcoal_recipe_has_one_wood_row_and_a_full_refund_before_firing() {
        let mut f = Factory::default();
        f.inventory.add(Stone, 10);
        let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
        f.select(id, Recipe::Charcoal).unwrap();
        f.inventory.add(Wood, 2);
        act(&mut f, id, Op::Load(Wood, Max)).unwrap();
        let view = Snapshot::read(&f, id).unwrap();
        assert_eq!(
            view.slots.iter().filter(|slot| slot.item == Wood).count(),
            1
        );
        assert!(!view.slots[0].fuel);
        act(&mut f, id, Op::Return).unwrap();
        assert_eq!(f.inventory.get(Wood), 2);
    }

    #[test]
    fn hearth_switch_returns_both_charcoal_stacks_and_wood_without_moving_locks() {
        use super::super::Pack;
        use Item::Charcoal;
        let mut f = Factory::default();
        f.inventory.add(Stone, 8);
        let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
        f.select(id, Recipe::Charcoal).unwrap();
        f.inventory.add(Wood, 10);
        f.inventory.add(Charcoal, BUFFER + 1);
        f.insert(id, Wood, 2).unwrap();
        f.insert(id, Charcoal, BUFFER).unwrap();
        run(&mut f, Recipe::Charcoal.seconds());
        f.insert(id, Charcoal, 1).unwrap();
        assert_eq!(f.stations[&id].output.get(Charcoal), 1);
        let mut p = Pack::default();
        p.layout.reconcile(&f.inventory);
        let locked = p.layout.find(Wood).unwrap();
        p.layout.toggle_lock(locked);
        let current = Some(Recipe::Charcoal);
        let before = f.clone();
        p.select_recipe(&mut f, id, current, Recipe::Charcoal)
            .unwrap();
        assert_eq!(f, before);
        assert!(p.select_recipe(&mut f, id, current, Recipe::Coil).is_err());
        assert_eq!(f, before);
        let notice = p.select_recipe(&mut f, id, current, Recipe::Tin).unwrap();
        assert!(notice.contains("returned to pack"));
        let s = &f.stations[&id];
        assert!(s.input.is_empty() && s.output.is_empty());
        assert_eq!(s.smelts_left(), Charcoal.smelts() - 1);
        assert!(f.progress.collected_output);
        assert_eq!(f.inventory.get(Wood), 9);
        assert_eq!(p.layout.locked_count(Wood), 8);
        assert_eq!(p.unlocked_count(Wood), 1);
        assert_eq!(p.unlocked_count(Charcoal), BUFFER + 1);
        assert_eq!(f.inventory.get(Charcoal), BUFFER + 1);
        f.validate().unwrap();
    }

    #[test]
    fn hearth_switch_rejects_partial_returns_when_only_one_slot_is_free() {
        use super::super::{Pack, layout::BAR};
        use crate::shift::build_menu::Blueprint;
        let mut f = Factory::default();
        f.inventory.add(Stone, 8 + BAR as u32 * BUFFER);
        let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
        f.set_paused(id, true).unwrap();
        for item in [RawCopper, Coal] {
            f.inventory.add(item, 1);
            f.insert(id, item, 1).unwrap();
        }
        let mut p = Pack::default();
        p.layout.reconcile(&f.inventory);
        p.layout.builds[1..].fill(Some(Blueprint::Station(StationKind::Hearth)));
        let before = (f.clone(), p.layout.clone());
        let result = p.select_recipe(&mut f, id, Some(Recipe::Copper), Recipe::Tin);
        assert!(result.unwrap_err().contains("Free a slot"));
        assert_eq!((f, p.layout), before);
    }

    #[test]
    fn hearth_switch_preserves_trial_progress_across_a_split_pair() {
        let (mut f, crusher) = hot();
        f.insert(crusher, RawCopper, 1).unwrap();
        run(&mut f, Recipe::CrushedCopper.seconds());
        f.collect(crusher).unwrap();
        f.inventory.add(Stone, 8);
        let id = f.place(StationKind::Hearth, Tile::new(2, 0, 0)).unwrap();
        for pieces in [2, 1] {
            act(&mut f, id, Op::Select(Recipe::SmeltCrushed)).unwrap();
            if pieces == 2 {
                f.insert(id, Coal, 1).unwrap();
            }
            f.insert(id, CrushedCopper, pieces).unwrap();
            run(&mut f, Recipe::SmeltCrushed.seconds());
            act(&mut f, id, Op::Select(Recipe::Tin)).unwrap();
            assert_eq!(f.inventory.get(CrushedCopper), pieces - 1);
            assert_eq!(f.inventory.get(Item::Copper), 3 - pieces);
            assert_eq!(f.progress.copper_trial, pieces == 1);
            f.validate().unwrap();
        }
    }

    #[test]
    fn a_charcoal_hearth_never_withdraws_from_the_other_side_of_the_machine() {
        use super::super::{Action as Button, Pack, StationInput};
        let mut f = Factory::default();
        f.inventory.add(Stone, 8);
        f.inventory.add(Wood, 1);
        f.inventory.add(Item::Charcoal, 2);
        let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
        f.select(id, Recipe::Charcoal).unwrap();
        f.insert(id, Item::Charcoal, 2).unwrap();
        let mut p = Pack {
            machine: Snapshot::read(&f, id),
            ..Default::default()
        };
        let take = |p: &mut Pack, f: &mut Factory, button| {
            p.choose(button, true);
            let Some(StationInput::Execute(Action::Inventory(command), _)) = p.request.take()
            else {
                panic!()
            };
            p.inventory_action(f, command)
        };
        p.choose(Button::Output, true);
        assert!(matches!(
            p.request.take(),
            Some(StationInput::Message("Nothing ready to collect"))
        ));
        assert_eq!(f.stations[&id].input.get(Item::Charcoal), 2);
        f.insert(id, Wood, 1).unwrap();
        run(&mut f, 5);
        p.machine = Snapshot::read(&f, id);
        assert_eq!(p.supply(2).unwrap().item, Item::Charcoal);
        take(&mut p, &mut f, Button::Supply(2)).unwrap();
        assert_eq!(f.stations[&id].input.get(Item::Charcoal), 0);
        assert!(take(&mut p, &mut f, Button::Supply(2)).is_err());
        assert_eq!(f.stations[&id].output.get(Item::Charcoal), 1);
        assert!(!f.progress.collected_output);
        // A belt or a prior click can empty the outlet before the next refresh.
        f.collect(id).unwrap();
        assert!(take(&mut p, &mut f, Button::Output).is_err());
        assert_eq!(f.stations[&id].input.get(Item::Charcoal), 0);
        assert_eq!(f.inventory.get(Item::Charcoal), 2);
    }

    #[test]
    fn locking_a_drag_or_shift_double_clicking_a_lock_never_loads_a_spare_stack() {
        use super::super::{Action as Button, Pack, StationInput};
        use bevy::prelude::{ButtonInput, MouseButton};
        let (mut f, _, id) = rig();
        let mut p = Pack {
            machine: Snapshot::read(&f, id),
            ..Default::default()
        };
        p.layout.reconcile(&f.inventory);
        let slot = p.layout.find(RawCopper).unwrap();
        p.pickup(slot, false, true);
        p.layout.toggle_lock(slot);
        p.drop_at(Some(Button::Load));
        let Some(StationInput::Execute(Action::Inventory(command), _)) = p.request.take() else {
            panic!()
        };
        assert!(p.inventory_action(&mut f, command).is_err());
        p.grab = None;
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        for tick in 1..=2 {
            p.pointer(Some(Button::Slot(slot)), &mouse, true, tick);
            assert!(
                matches!(p.request.take(), Some(StationInput::Message(msg)) if msg.contains("unlock"))
            );
        }
        assert_eq!(f.inventory.get(RawCopper), BUFFER + 1);
        assert!(f.stations[&id].input.is_empty());
    }

    #[test]
    fn full_crate_pages_leave_space_to_drop_into_a_new_slot() {
        use super::super::{Action as Button, Pack};
        let mut f = Factory::default();
        for &(i, n) in StationKind::Crate.cost() {
            f.inventory.add(i, n);
        }
        let id = f.place(StationKind::Crate, Tile::default()).unwrap();
        for item in [Stone, Wood, Coal, RawCopper, Pipe, Item::Tin] {
            let quantity = if item == Pipe {
                1
            } else {
                solfall_sim::CRATE_CAPACITY
            };
            f.inventory.add(item, quantity);
            f.insert(id, item, quantity).unwrap();
        }
        let mut p = Pack::default();
        p.refresh_machine(&f, Some(id));
        assert_eq!(p.stock_pages(), 2);
        p.scroll(Some(Button::Supply(4)), -1.);
        let last = p.supply(0).unwrap().item;
        p.click_input(Button::Supply(0), false, true);
        let Some(solfall::console_view::StationInput::Execute(action, _)) = p.request.take() else {
            panic!()
        };
        apply(&mut f, action).unwrap();
        assert_eq!(f.inventory.get(last), p.supply(0).unwrap().count);
        p.refresh_machine(&f, Some(id));
        assert_eq!(p.stock_pages(), 2);
        assert!(p.supply(0).is_none());
        p.layout.reconcile(&f.inventory);
        p.pickup(p.layout.find(last).unwrap(), false, true);
        p.drop_at(Some(Button::Supply(7)));
        let Some(solfall::console_view::StationInput::Execute(Action::Inventory(command), _)) =
            p.request.take()
        else {
            panic!()
        };
        p.inventory_action(&mut f, command).unwrap();
        p.refresh_machine(&f, Some(id));
        assert_eq!(p.stock_pages(), 2);
        assert_eq!(p.supply(7).unwrap().item, last);
        assert_eq!(f.inventory.get(last), 0);
        // The same screen position can address a new slot after scrolling.
        use bevy::prelude::{ButtonInput, MouseButton};
        p.page_stock(-1);
        let source = p.supply(0).unwrap();
        let mut mouse = ButtonInput::default();
        let cell = Some(Button::Supply(0));
        mouse.press(MouseButton::Left);
        p.pointer(cell, &mouse, false, 10);
        p.scroll(cell, -1.);
        mouse.clear();
        mouse.release(MouseButton::Left);
        p.pointer(cell, &mouse, false, 11);
        assert!(p.grab.is_none());
        assert_eq!(p.supply(0), Some(source));
        p.page_stock(-1);
        assert!(p.supply(0).is_none());
    }

    #[test]
    fn a_drag_to_the_wrong_row_cannot_feed_fuel_or_replace_a_recipe() {
        use super::super::{Action as Button, Pack};
        use solfall::console_view::StationInput;
        let (mut f, id, _) = rig();
        let mut p = Pack {
            machine: Snapshot::read(&f, id),
            ..Default::default()
        };
        p.layout.reconcile(&f.inventory);
        let before = f.clone();
        let slot = p.layout.find(Coal).unwrap();
        p.pickup(slot, false, true);
        p.drop_at(Some(Button::Supply(0))); // water
        assert!(matches!(p.request.take(), Some(StationInput::Message(_))));
        assert_eq!(f, before);
        assert_eq!(p.grab.unwrap().amount, 8);
        p.drop_at(Some(Button::Supply(1))); // coal
        let Some(StationInput::Execute(Action::Inventory(command), _)) = p.request.take() else {
            panic!()
        };
        p.inventory_action(&mut f, command).unwrap();
        assert_eq!(f.stations[&id].input.get(Coal), 8);
        assert_eq!(f.inventory.get(Coal), 0);
        assert!(p.grab.is_none());
    }
}
