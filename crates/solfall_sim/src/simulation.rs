use super::*;
use LinkKind::{Power, Steam, Water};
use StationKind::*;
use StationState::*;
use inventory::Proof;
use transport::{Supplies, next_key};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

type Message = (StationState, String);
fn message(state: StationState, text: &str) -> Message {
    (state, text.into())
}

// Retain the selected link positions through dispatch so only paid
// routes are metered, with no second search for a turbine or its boiler.
struct Motor {
    power: usize,
    steam: usize,
}

#[derive(Default)]
struct Load {
    intake: Option<usize>,
    motors: Vec<Motor>,
    tools: Vec<(usize, u32)>,
    total: u32,
}

impl Item {
    /// Whole hearth operations paid for by one piece of fuel.
    pub fn smelts(self) -> u32 {
        match self {
            Self::Coal => 8,
            Self::Charcoal => 4,
            Self::Wood => 2,
            _ => 0,
        }
    }
}

impl Station {
    fn fuel_item(&self) -> Option<Item> {
        for i in actions::FUELS {
            let keep = i == Item::Wood && self.recipe == Some(Recipe::Charcoal);
            if self.input.get(i) > keep as u32 {
                return Some(i);
            }
        }
        None
    }
    fn consume(&mut self) -> Option<u32> {
        let i = self.fuel_item()?;
        assert!(self.input.take(i, 1));
        Some(i.smelts())
    }
    fn burn(&mut self, units: u32) -> bool {
        if units > self.fuel {
            let Some(credit) = self.consume() else {
                return false;
            };
            self.fuel += credit * (COAL / 8)
        }
        self.fuel -= units;
        true
    }
    fn dry(&self) -> bool {
        self.water < if self.hot() { 1 } else { 10 }
    }
    fn supply(&mut self, q: u32) -> bool {
        if self.water < q {
            self.heat = 0;
            return false;
        }
        if !self.burn(q) {
            return false;
        }
        self.activity();
        self.steam_used += q as u64;
        self.water -= q;
        if self.water == 0 {
            self.heat = 0
        }
        true
    }
    fn demand(&self) -> u32 {
        self.steam_rate().min(self.target() - self.work)
    }
    fn stop(&self, p: &Progress, verbose: bool) -> Option<Message> {
        let full = (OutputFull, "Output full");
        let (state, label) = match self.kind {
            _ if self.paused => (Paused, "Paused"),
            _ if self.blocked_vent => (VentBlocked, "Vent blocked"),
            Drill => match self.deposit {
                None => (NeedsInput, "No deposit"),
                Some((_, 0)) => (NeedsInput, "Deposit depleted"),
                Some((i, _)) if self.output.get(i) >= BUFFER => full,
                _ => return None,
            },
            ResearchBench if self.study.is_none() => {
                if verbose && p.order_active {
                    return Some((Ready, format!("Coils {}/6 · {}", p.coils, p.order_hint())));
                }
                (
                    Ready,
                    if p.copper_trial {
                        "Select a study"
                    } else {
                        actions::TRIAL
                    },
                )
            }
            ResearchBench => return None,
            _ => {
                let r = self.recipe?;
                let (i, q) = r.output();
                if self.output.get(i) > BUFFER - q {
                    full
                } else {
                    for &(input, count) in r.inputs() {
                        let n = count.saturating_sub(self.input.get(input));
                        if n > 0 {
                            return Some((
                                NeedsInput,
                                if verbose {
                                    let more = if n < count { " more" } else { "" };
                                    format!("Needs {n}{more} {}", input.name())
                                } else {
                                    String::new()
                                },
                            ));
                        }
                    }
                    if self.kind != Hearth || self.hearth_credit != 0 || self.fuel_item().is_some()
                    {
                        return None;
                    }
                    (NeedsService, "Add fuel")
                }
            }
        };
        Some(message(state, if verbose { label } else { "" }))
    }
}

impl Factory {
    pub fn tick(&mut self) {
        self.tick_with(Supplies::for_tick(&self.links))
    }
    pub(super) fn tick_with(&mut self, supplies: Supplies) {
        self.ticks += 1;
        for m in self.stations.values_mut() {
            m.running = false
        }
        self.belts();
        let mut groups = BTreeMap::<Id, Load>::new();
        let mut local = Vec::new();
        for (&id, m) in &self.stations {
            if m.stop(&self.progress, false).is_some() {
                continue;
            }
            match m.kind {
                Hearth | FirebrickFurnace | ResearchBench => local.push(id),
                Boiler => {
                    let intake = if m.water < 4 * LITRE {
                        supplies.inlet(&self.links, id, Water)
                    } else {
                        None
                    };
                    // Consumers create their own entry in either station order.
                    // Hot idle boilers still wake for refills and dry resets.
                    if intake.is_some() || !m.hot() || m.dry() {
                        groups.entry(id).or_default().intake = intake;
                    }
                }
                _ if m.steam_rate() > 0 => {
                    if let Some(steam) = supplies.inlet(&self.links, id, Steam) {
                        let jobs = groups.entry(self.links[steam].from).or_default();
                        let q = m.demand();
                        jobs.total += q;
                        jobs.tools.push((steam, q))
                    }
                }
                _ if m.kind.can_receive(Power) => {
                    let Some(power) = supplies.inlet(&self.links, id, Power) else {
                        continue;
                    };
                    let t = self.links[power].from;
                    let turbine = &self.stations[&t];
                    if !turbine.paused
                        && !turbine.blocked_vent
                        && let Some(steam) = supplies.inlet(&self.links, t, Steam)
                    {
                        groups
                            .entry(self.links[steam].from)
                            .or_default()
                            .motors
                            .push(Motor { power, steam })
                    }
                }
                _ => {}
            }
        }
        for id in local {
            self.advance(id, 1)
        }
        for (b, jobs) in groups {
            self.run_boiler(b, jobs)
        }
    }
    fn run_boiler(&mut self, id: Id, jobs: Load) {
        let boiler = &self.stations[&id];
        if boiler.stop(&self.progress, false).is_some() {
            return;
        }
        if let Some(water) = jobs.intake
            && !self.stations[&self.links[water].from].paused
        {
            let src = self.links[water].from;
            let level = (boiler.water + 10).min(LITRE * 4);
            self.stations.get_mut(&id).unwrap().water = level;
            self.stations.get_mut(&src).unwrap().activity();
            self.meter(water);
            self.progress.shore_water = true
        }
        let b = self.stations.get_mut(&id).unwrap();
        if b.dry() {
            b.heat = 0;
            return;
        }
        if !b.hot() {
            if b.burn(5) {
                b.activity();
                b.heat += 1
            }
            return;
        }
        let mut t = b.turns;
        let motor = !jobs.motors.is_empty();
        let tool = !jobs.tools.is_empty();
        if !motor && !tool {
            return;
        }
        if t.steps_left == 0 || !(if t.electric { motor } else { tool }) {
            t.steps_left = HZ * 10;
            t.electric = motor && (!tool || !t.electric)
        }
        let q = if t.electric { 10 } else { jobs.total.min(10) };
        if !b.supply(q) {
            return;
        }
        if t.electric {
            let route = jobs
                .motors
                .into_iter()
                .min_by_key(|route| {
                    let id = self.links[route.power].to;
                    (Some(id) != t.current, next_key(t.last_electric, id))
                })
                .unwrap();
            let job = self.links[route.power].to;
            let generator = self.links[route.power].from;
            let g = self.stations.get_mut(&generator).unwrap();
            g.steam_used += 10;
            g.activity();
            g.power_used += 32;
            self.stations.get_mut(&job).unwrap().power_used += 32;
            self.meter(route.steam);
            self.meter(route.power);
            self.advance(job, 1);
            t.current = (self.stations[&job].work != 0).then_some(job);
            t.last_electric = job;
        } else {
            let mut remainder = 0;
            if jobs.total > 10 {
                remainder = t.rounding_phase % jobs.total;
                t.rounding_phase = (10 + remainder) % jobs.total
            }
            for (steam, mut share) in jobs.tools {
                if jobs.total > 10 {
                    remainder += share * 10;
                    share = remainder / jobs.total;
                    remainder %= jobs.total;
                }
                if share != 0 {
                    let job = self.links[steam].to;
                    self.meter(steam);
                    self.stations.get_mut(&job).unwrap().steam_used += share as u64;
                    self.advance(job, share)
                }
            }
        }
        t.steps_left -= 1;
        self.stations.get_mut(&id).unwrap().turns = t
    }
    fn advance(&mut self, id: Id, amount: u32) {
        let m = self.stations.get_mut(&id).unwrap();
        if m.kind == Hearth && m.hearth_credit == 0 {
            m.hearth_credit = m.consume().expect("hearth fuel")
        }
        m.activity();
        m.work += amount;
        debug_assert!(m.work <= m.target());
        if m.work != m.target() {
            return;
        }
        m.work = 0;
        let p = &mut self.progress;
        if let Some(g) = m.study.take() {
            p.studies.insert(g);
            m.input.pay(g.cost(), 1);
            m.produced += 1;
            return;
        }
        let (product, count, mark) = if let Some((i, n)) = &mut m.deposit {
            if *n != INFINITE_RESERVE {
                *n -= 1;
            }
            (
                *i,
                1,
                matches!(*i, Item::RawIron | Item::RawCopper).then_some(Proof::Mined),
            )
        } else {
            let recipe = m.recipe.expect("active production recipe");
            let (i, n) = recipe.output();
            let bill = recipe.inputs();
            let proof = match recipe {
                Recipe::SmeltCrushed if !p.copper_trial => m.input.mark(Item::CrushedCopper),
                Recipe::CrushedCopper if !p.copper_trial => {
                    self.serial += 1;
                    Some(Proof::Pair(self.serial))
                }
                Recipe::Coil
                    if bill
                        .iter()
                        .all(|&(input, q)| m.input.marked(input) >= q as usize) =>
                {
                    self.serial += 1;
                    Some(Proof::Receipt(self.serial))
                }
                _ => None,
            };
            match recipe {
                Recipe::PressPlate => p.electric_plates += 1,
                Recipe::Bronze => p.bronze += 1,
                Recipe::Steel => p.steel += 1,
                Recipe::TinWire | Recipe::CopperWire => p.wire += n as u64,
                _ => {}
            }
            m.input.pay(bill, 1);
            if m.kind == Hearth {
                m.hearth_credit -= 1
            }
            (i, n, proof)
        };
        m.produced += count as u64;
        m.output.put(product, count, mark)
    }
    pub fn station_state(&self, id: Id) -> StationState {
        self.readout(id, false).0
    }
    pub fn status(&self, id: Id) -> String {
        self.readout(id, true).1
    }
    pub fn status_detail(&self, id: Id) -> (StationState, String) {
        self.readout(id, true)
    }
    fn readout(&self, id: Id, verbose: bool) -> Message {
        macro_rules! show {
            ($state:expr,$($arg:tt)*)=>{return
                ($state,if verbose{format!($($arg)*)}else{String::new()})}
        }
        let Some(m) = self.stations.get(&id) else {
            show!(Removed, "Station removed")
        };
        if let Some(stop) = m.stop(&self.progress, verbose) {
            if verbose
                && m.kind == ResearchBench
                && stop.0 == Ready
                && self.is_demo()
                && self.progress.researched(Study::ElectricalTheory)
            {
                return (Ready, "All demo studies complete".into());
            }
            return stop;
        }
        let mut upstream = m;
        loop {
            let k = upstream.kind;
            if upstream.paused {
                show!(NeedsService, "{} paused", k.name())
            }
            if upstream.blocked_vent {
                show!(NeedsService, "{} vent blocked", k.name())
            }
            if k == Boiler {
                if upstream.dry() {
                    show!(NeedsService, "Boiler needs water")
                }
                let need = if upstream.hot() { 10 } else { 5 };
                if upstream.fuel < need && upstream.fuel_item().is_none() {
                    show!(NeedsService, "Boiler needs fuel")
                }
                if !upstream.hot() {
                    show!(
                        Warming,
                        "Boiler warming · {} s",
                        (WARMUP - upstream.heat).div_ceil(HZ)
                    )
                }
            }
            let Some(service) = [Power, Steam].into_iter().find(|&s| k.can_receive(s)) else {
                break;
            };
            let Some(inlet) = Supplies::Scan.inlet(&self.links, upstream.id, service) else {
                show!(NeedsService, "{} needs {}", k.name(), service.name())
            };
            upstream = &self.stations[&self.links[inlet].from];
        }
        match m.kind {
            Workbench | MechanicalBench | EngineeringBench => {
                show!(Ready, "Ready for crafting")
            }
            Boiler if m.running => show!(Running, "Supplying steam · {:.2} L", m.water_litres()),
            Boiler => show!(Ready, "Hot · standing by · {:.2} L", m.water_litres()),
            Turbine if m.running => show!(Running, "Supplying 32 LV/step"),
            Turbine => show!(Ready, "Ready · no load"),
            Intake => {
                if let Some(e) = self.links.iter().find(|e| e.from == id && e.kind == Water)
                    && let Some(b) = self.stations.get(&e.to)
                {
                    if b.paused {
                        show!(NeedsService, "Boiler paused")
                    }
                    if b.blocked_vent {
                        show!(NeedsService, "Boiler vent blocked")
                    }
                    if b.water >= LITRE * 4 {
                        show!(Ready, "Tank full")
                    }
                    if m.running && e.last_tick == self.ticks {
                        show!(Running, "Supplying 1 L/min")
                    }
                    show!(Ready, "Ready")
                }
                show!(NeedsService, "Connect a boiler")
            }
            Merger | Crate | IndustrialCrate | Splitter | BeltPost => {
                if m.running {
                    show!(Running, "Transferring")
                }
                if m.output.is_empty() {
                    show!(NeedsInput, "Empty")
                }
                if !m.kind.storage() {
                    show!(OutputFull, "Waiting for space")
                }
                for (i, _) in m.output.iter() {
                    if m.space(i) == 0 {
                        show!(OutputFull, "{} stack full", i.name())
                    }
                }
                show!(Ready, "In storage")
            }
            _ => {}
        }
        if !m.running && (m.kind.can_receive(Power) || m.steam_rate() != 0) {
            show!(
                WaitingTurn,
                "Waiting for turn · {:.0}%",
                100. * m.fraction()
            )
        }
        let name = m
            .study
            .map(Study::name)
            .or(m.recipe.map(Recipe::name))
            .unwrap_or("Drilling");
        show!(
            if m.running { Running } else { Ready },
            "{name} · {:.0}% of {} s",
            100. * m.fraction(),
            m.seconds()
        )
    }
}
