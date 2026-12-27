use crate::inventory::Proof;
use crate::transport::{Supplies, next_key};
use crate::*;
use StationKind::*;

/// Display category of the first applicable station status. Derived on demand,
/// so this never adds a field to a save or a second simulation clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StationState {
    Removed,
    Ready,
    Running,
    WaitingTurn,
    NeedsInput,
    OutputFull,
    NeedsService,
    Warming,
    Paused,
    VentBlocked,
}

// Both the scheduler and the readout consult this same allocation-free decision.
enum LocalFault {
    Reason(StationState, &'static str),
    Missing(Item, u32),
    NoStudy,
}

// The icon path ignores the formatting arguments, so observing the whole plant
// never formats the labels that are only needed for the selected machine.
type Report<R> = fn(StationState, std::fmt::Arguments<'_>) -> R;

#[derive(Default)]
struct Demand {
    intake: Option<Id>,
    mechanical: Vec<Id>,
    electric: Vec<Id>,
}

impl Station {
    fn fuel_item(&self) -> Option<Item> {
        [Item::Coal, Item::Charcoal, Item::Wood]
            .into_iter()
            .find(|&i| {
                let reserved = u32::from(i == Item::Wood && self.recipe == Some(Recipe::Charcoal));
                self.input.get(i) > reserved
            })
    }

    fn local_fault(&self) -> Option<LocalFault> {
        use LocalFault::*;
        use StationState::*;
        if self.paused {
            return Some(Reason(Paused, "Paused"));
        }
        if self.blocked_vent {
            return Some(Reason(VentBlocked, "Vent blocked"));
        }
        if self.kind == Drill {
            return match self.deposit {
                None => Some(Reason(NeedsInput, "No deposit")),
                Some((_, 0)) => Some(Reason(NeedsInput, "Deposit depleted")),
                Some((i, _)) if self.output.get(i) >= BUFFER => {
                    Some(Reason(OutputFull, "Output full"))
                }
                _ => None,
            };
        }
        if self.kind == ResearchBench {
            return self.study.is_none().then_some(NoStudy);
        }
        if let Some(r) = self.recipe {
            let (out, n) = r.output();
            if self.output.get(out) > BUFFER - n {
                return Some(Reason(OutputFull, "Output full"));
            }
            for &(item, count) in r.inputs() {
                let available = self.input.get(item);
                if available < count {
                    return Some(Missing(item, count - available));
                }
            }
            if self.kind == Hearth && self.hearth_credit == 0 && self.fuel_item().is_none() {
                return Some(Reason(NeedsService, "Add fuel"));
            }
        }
        None
    }

    fn light_hearth(&mut self) {
        if self.hearth_credit == 0 {
            let item = self.fuel_item().expect("hearth fuel");
            assert!(self.input.take(item, 1));
            self.hearth_credit = match item {
                Item::Coal => 8,
                Item::Charcoal => 4,
                _ => 2,
            };
        }
    }

    fn burn(&mut self, units: u32) -> bool {
        if self.fuel < units {
            let Some(item) = self.fuel_item() else {
                return false;
            };
            assert!(self.input.take(item, 1));
            self.fuel += match item {
                Item::Coal => COAL,
                Item::Charcoal => COAL / 2,
                _ => COAL / 4,
            };
        }
        self.fuel -= units;
        true
    }
}

impl Factory {
    pub fn tick(&mut self) {
        self.tick_with(Supplies::for_tick(&self.links));
    }

    pub(super) fn tick_with(&mut self, supplies: Supplies) {
        self.ticks += 1;
        for machine in self.stations.values_mut() {
            machine.running = false;
        }
        self.belts();

        let mut local = Vec::new();
        let mut networks = BTreeMap::<Id, Demand>::new();
        for (&id, s) in &self.stations {
            if s.local_fault().is_some() {
                continue;
            }
            match s.kind {
                Boiler => {
                    let intake = if s.water < 4 * LITRE {
                        supplies.source(self, id, LinkKind::Water)
                    } else {
                        None
                    };
                    // A hot boiler with water and no refill can rest. Ready
                    // consumers still create its entry in either ID order.
                    if intake.is_some() || !s.hot() || s.water == 0 {
                        networks.entry(id).or_default().intake = intake;
                    }
                }
                ResearchBench | Hearth | FirebrickFurnace => local.push(id),
                Crusher | Wiremill | ForgeHammer => {
                    if let Some(b) = supplies.source(self, id, LinkKind::Steam) {
                        networks.entry(b).or_default().mechanical.push(id);
                    }
                }
                Drill | Bender | Assembler => {
                    if let Some(t) = supplies.source(self, id, LinkKind::Power)
                        && !self.stations[&t].paused
                        && !self.stations[&t].blocked_vent
                        && let Some(b) = supplies.source(self, t, LinkKind::Steam)
                    {
                        networks.entry(b).or_default().electric.push(id);
                    }
                }
                _ => {}
            }
        }
        for id in local {
            let s = self.stations.get_mut(&id).unwrap();
            if s.kind == Hearth {
                s.light_hearth();
            }
            self.advance(id, 1);
        }
        for (boiler, jobs) in networks {
            self.network(boiler, jobs, &supplies);
        }
    }

    fn network(&mut self, boiler: Id, jobs: Demand, supplies: &Supplies) {
        let b = &self.stations[&boiler];
        if b.local_fault().is_some() {
            return;
        }
        let mut refill = false;
        if let Some(intake) = jobs.intake {
            let pump = self.stations.get_mut(&intake).unwrap();
            if !pump.paused {
                pump.activity();
                self.progress.shore_water = true;
                supplies.meter(self, boiler, LinkKind::Water);
                refill = true;
            }
        }
        let b = self.stations.get_mut(&boiler).unwrap();
        if refill {
            b.water = (b.water + 10).min(4 * LITRE);
        }
        if b.water == 0 || (!b.hot() && b.water < 10) {
            b.heat = 0;
            return;
        }
        if !b.hot() {
            if b.burn(5) {
                b.heat += 1;
                b.activity();
            }
            return;
        }
        if jobs.electric.is_empty() && jobs.mechanical.is_empty() {
            return;
        }
        let mut turns = b.turns;
        if turns.steps_left == 0
            || if turns.electric {
                jobs.electric.is_empty()
            } else {
                jobs.mechanical.is_empty()
            }
        {
            turns.electric =
                jobs.mechanical.is_empty() || (!jobs.electric.is_empty() && !turns.electric);
            turns.steps_left = 10 * HZ;
        }

        // A mixed workshop alternates ten-second windows. With no mechanical
        // demand, yield as soon as a ready electric job appears and vice versa.
        if turns.electric {
            let id = turns
                .current
                .filter(|id| jobs.electric.contains(id))
                .unwrap_or_else(|| {
                    *jobs
                        .electric
                        .iter()
                        .min_by_key(|&&id| next_key(turns.last_electric, id))
                        .unwrap()
                });
            if !self.supply(boiler, 10) {
                return;
            }
            let turbine = supplies.source(self, id, LinkKind::Power).unwrap();
            let t = self.stations.get_mut(&turbine).unwrap();
            t.activity();
            t.steam_used += 10;
            t.power_used += 32;
            self.stations.get_mut(&id).unwrap().power_used += 32;
            supplies.meter(self, turbine, LinkKind::Steam);
            supplies.meter(self, id, LinkKind::Power);
            self.advance(id, 1);
            turns.last_electric = id;
            turns.current = (self.stations[&id].work > 0).then_some(id);
        } else {
            let allocations = self.allocate(&jobs.mechanical, &mut turns.rounding_phase);
            let units = allocations.iter().map(|&(_, n)| n).sum();
            if !self.supply(boiler, units) {
                return;
            }
            for (id, n) in allocations {
                if n == 0 {
                    continue;
                }
                self.stations.get_mut(&id).unwrap().steam_used += u64::from(n);
                supplies.meter(self, id, LinkKind::Steam);
                self.advance(id, n);
            }
        }
        turns.steps_left -= 1;
        self.stations.get_mut(&boiler).unwrap().turns = turns;
    }

    fn supply(&mut self, id: Id, units: u32) -> bool {
        debug_assert!((1..=10).contains(&units));
        let b = self.stations.get_mut(&id).unwrap();
        if b.water < units {
            b.heat = 0;
            return false;
        }
        if !b.burn(units) {
            return false;
        }
        b.water -= units;
        b.steam_used += u64::from(units);
        b.activity();
        if b.water == 0 {
            b.heat = 0;
        }
        true
    }

    fn allocate(&self, jobs: &[Id], phase: &mut u32) -> Vec<(Id, u32)> {
        let mut loads: Vec<_> = jobs
            .iter()
            .map(|&id| {
                let s = &self.stations[&id];
                (id, s.steam_rate().min(s.target() - s.work))
            })
            .collect();
        let demand: u32 = loads.iter().map(|(_, q)| *q).sum();
        if demand <= 10 {
            return loads;
        }
        // Carry the fractional share between consumers. Rotating the starting
        // phase apportions exact long-run rates even with unequal demands.
        let mut carry = *phase % demand;
        *phase = (carry + 10) % demand;
        for (_, n) in &mut loads {
            carry += 10 * (*n);
            *n = carry / demand;
            carry %= demand;
        }
        debug_assert_eq!(loads.iter().map(|(_, n)| n).sum::<u32>(), 10);
        loads
    }

    fn advance(&mut self, id: Id, amount: u32) {
        let s = self.stations.get_mut(&id).unwrap();
        s.activity();
        s.work += amount;
        debug_assert!(s.work <= s.target());
        if s.work < s.target() {
            return;
        }
        s.work = 0;
        if let Some(study) = s.study.take() {
            s.input.pay(study.cost(), 1);
            self.progress.studies.insert(study);
            s.produced += 1;
            return;
        }
        if let Some((item, ref mut remaining)) = s.deposit {
            *remaining -= 1;
            let proof = matches!(item, Item::RawCopper | Item::RawIron).then_some(Proof::Mined);
            s.output.put(item, 1, proof);
            s.produced += 1;
            return;
        }
        let r = s.recipe.expect("active production recipe");
        let (out, count) = r.output();
        let proof = match r {
            Recipe::CrushedCopper if !self.progress.copper_trial => {
                self.serial += 1;
                Some(Proof::Pair(self.serial))
            }
            Recipe::SmeltCrushed if !self.progress.copper_trial => {
                s.input.mark(Item::CrushedCopper)
            }
            Recipe::Coil
                if r.inputs()
                    .iter()
                    .all(|&(item, n)| s.input.marked(item) >= n as usize) =>
            {
                self.serial += 1;
                Some(Proof::Receipt(self.serial))
            }
            _ => None,
        };
        if s.kind == Hearth {
            s.hearth_credit -= 1;
        }
        s.input.pay(r.inputs(), 1);
        s.output.put(out, count, proof);
        s.produced += u64::from(count);
        match r {
            Recipe::Bronze => self.progress.bronze += 1,
            Recipe::Steel => self.progress.steel += 1,
            Recipe::PressPlate => self.progress.electric_plates += 1,
            Recipe::CopperWire | Recipe::TinWire => self.progress.wire += u64::from(count),
            _ => {}
        }
    }
}

impl Factory {
    pub fn status(&self, id: Id) -> String {
        self.status_detail(id).1
    }

    pub fn status_detail(&self, id: Id) -> (StationState, String) {
        self.describe(id, |state, text| (state, text.to_string()))
    }

    pub fn station_state(&self, id: Id) -> StationState {
        self.describe(id, |state, _| state)
    }

    fn describe<R>(&self, id: Id, report: Report<R>) -> R {
        use StationState::*;
        let Some(s) = self.stations.get(&id) else {
            return report(Removed, format_args!("Station removed"));
        };
        if let Some(fault) = s.local_fault() {
            return match fault {
                LocalFault::Reason(state, text) => report(state, format_args!("{text}")),
                LocalFault::Missing(item, count) => {
                    report(NeedsInput, format_args!("Needs {} {}", count, item.name()))
                }
                LocalFault::NoStudy if self.progress.order_active => report(
                    Ready,
                    format_args!(
                        "Coils {}/6 · {}",
                        self.progress.coils,
                        self.progress.order_hint()
                    ),
                ),
                LocalFault::NoStudy if !self.progress.copper_trial => report(
                    Ready,
                    format_args!("Collect both ingots from one crushed ore"),
                ),
                LocalFault::NoStudy => report(Ready, format_args!("Select a study")),
            };
        }
        if let Some(fault) = self.service_fault(id, report) {
            return fault;
        }
        match s.kind {
            Workbench => return report(Ready, format_args!("Ready for hand crafting")),
            Boiler => {
                return if s.running {
                    report(
                        Running,
                        format_args!("Supplying steam · {:.2} L", s.water_litres()),
                    )
                } else {
                    report(
                        Ready,
                        format_args!("Hot · standing by · {:.2} L", s.water_litres()),
                    )
                };
            }
            Turbine => {
                return if s.running {
                    report(Running, format_args!("Supplying 32 LV/step"))
                } else {
                    report(Ready, format_args!("Ready · no load"))
                };
            }
            Intake => {
                let Some((pipe, boiler)) = self
                    .links
                    .iter()
                    .find(|l| l.from == id && l.kind == LinkKind::Water)
                    .and_then(|pipe| self.stations.get(&pipe.to).map(|b| (pipe, b)))
                else {
                    return report(NeedsService, format_args!("Connect a boiler"));
                };
                // A new pipe can replace an active one between ticks. The pump can
                // still add water when less than one whole litre fits.
                return if boiler.paused {
                    report(NeedsService, format_args!("Boiler paused"))
                } else if boiler.blocked_vent {
                    report(NeedsService, format_args!("Boiler vent blocked"))
                } else if boiler.water >= 4 * LITRE {
                    report(Ready, format_args!("Tank full"))
                } else if s.running && pipe.last_tick == self.ticks {
                    report(Running, format_args!("Supplying 1 L/min"))
                } else {
                    report(Ready, format_args!("Ready"))
                };
            }
            Crate | Splitter | Merger => {
                return if s.running {
                    report(Running, format_args!("Transferring"))
                } else if s.output.is_empty() {
                    report(NeedsInput, format_args!("Empty"))
                } else if s.kind == Crate {
                    // Storage capacity is per material, independent of any outgoing belt.
                    match s.output.iter().find(|&(item, _)| s.space(item) == 0) {
                        Some((item, _)) => {
                            report(OutputFull, format_args!("{} stack full", item.name()))
                        }
                        None => report(Ready, format_args!("In storage")),
                    }
                } else {
                    report(OutputFull, format_args!("Waiting for space"))
                };
            }
            _ => {}
        }
        if !s.running && (s.steam_rate() > 0 || s.kind.can_receive(LinkKind::Power)) {
            return report(
                WaitingTurn,
                format_args!("Waiting for turn · {:.0}%", s.fraction() * 100.0),
            );
        }
        let action = s
            .study
            .map(Study::name)
            .or_else(|| s.recipe.map(Recipe::name))
            .unwrap_or("Drilling");
        report(
            if s.running { Running } else { Ready },
            format_args!(
                "{action} · {:.0}% of {} s",
                s.fraction() * 100.0,
                s.seconds()
            ),
        )
    }

    fn service_fault<R>(&self, id: Id, report: Report<R>) -> Option<R> {
        use StationState::*;
        let s = &self.stations[&id];
        // An upstream stop is a supply problem for the consumer. Its own switch
        // and vent have already been checked by local_fault.
        if s.paused {
            return Some(report(
                NeedsService,
                format_args!("{} paused", s.kind.name()),
            ));
        }
        if s.blocked_vent {
            return Some(report(
                NeedsService,
                format_args!("{} vent blocked", s.kind.name()),
            ));
        }
        if s.kind == Boiler {
            if s.water == 0 || (!s.hot() && s.water < 10) {
                return Some(report(NeedsService, format_args!("Boiler needs water")));
            }
            if s.fuel < if s.hot() { 10 } else { 5 } && s.fuel_item().is_none() {
                return Some(report(NeedsService, format_args!("Boiler needs fuel")));
            }
            if !s.hot() {
                return Some(report(
                    Warming,
                    format_args!("Boiler warming · {} s", (WARMUP - s.heat).div_ceil(HZ)),
                ));
            }
        }
        for kind in [LinkKind::Power, LinkKind::Steam] {
            if s.kind.can_receive(kind) {
                return match Supplies::Scan.source(self, id, kind) {
                    None => Some(report(
                        NeedsService,
                        format_args!("{} needs {}", s.kind.name(), kind.name()),
                    )),
                    Some(src) => self.service_fault(src, report),
                };
            }
        }
        None
    }
}
