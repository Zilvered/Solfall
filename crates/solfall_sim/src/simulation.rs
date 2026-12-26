use crate::inventory::Proof;
use crate::transport::next_key;
use crate::*;
use StationKind::*;

#[derive(Default)]
struct Demand {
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

    // Report the first local restriction without allocating on each simulation step.
    fn local_fault(&self) -> Option<&'static str> {
        if self.paused {
            return Some("Paused");
        }
        if self.blocked_vent {
            return Some("Vent blocked");
        }
        if self.kind == Drill {
            return match self.deposit {
                None => Some("No deposit"),
                Some((_, 0)) => Some("Deposit depleted"),
                Some((i, _)) if self.output.get(i) >= BUFFER => Some("Output full"),
                _ => None,
            };
        }
        if self.kind == ResearchBench {
            return self.study.is_none().then_some("Select a study");
        }
        if let Some(r) = self.recipe {
            let (out, n) = r.output();
            if self.output.get(out) > BUFFER - n {
                return Some("Output full");
            }
            if let Some(&(item, _)) = r.inputs().iter().find(|&&(i, n)| self.input.get(i) < n) {
                return Some(item.name());
            }
            if self.kind == Hearth && self.hearth_credit == 0 && self.fuel_item().is_none() {
                return Some("Add fuel");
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
                    networks.entry(id).or_default();
                }
                ResearchBench | Hearth | FirebrickFurnace => local.push(id),
                Crusher | Wiremill | ForgeHammer => {
                    if let Some(b) = self.source(id, LinkKind::Steam) {
                        networks.entry(b).or_default().mechanical.push(id);
                    }
                }
                Drill | Bender | Assembler => {
                    if let Some(t) = self.source(id, LinkKind::Power)
                        && !self.stations[&t].paused
                        && !self.stations[&t].blocked_vent
                        && let Some(b) = self.source(t, LinkKind::Steam)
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
            self.network(boiler, jobs);
        }
    }

    fn network(&mut self, boiler: Id, jobs: Demand) {
        if self.stations[&boiler].local_fault().is_some() {
            return;
        }
        if let Some(intake) = self.source(boiler, LinkKind::Water)
            && !self.stations[&intake].paused
            && self.stations[&boiler].water < 4 * LITRE
        {
            let b = self.stations.get_mut(&boiler).unwrap();
            b.water = (b.water + 10).min(4 * LITRE);
            self.stations.get_mut(&intake).unwrap().activity();
            self.progress.shore_water = true;
            self.meter(boiler, LinkKind::Water);
        }
        let b = self.stations.get_mut(&boiler).unwrap();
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
            let turbine = self.source(id, LinkKind::Power).unwrap();
            let t = self.stations.get_mut(&turbine).unwrap();
            t.activity();
            t.steam_used += 10;
            t.power_used += 32;
            self.stations.get_mut(&id).unwrap().power_used += 32;
            self.meter(turbine, LinkKind::Steam);
            self.meter(id, LinkKind::Power);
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
                self.meter(id, LinkKind::Steam);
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
        let Some(s) = self.stations.get(&id) else {
            return "Station removed".into();
        };
        if s.paused {
            return "Paused".into();
        }
        if s.blocked_vent {
            return "Vent blocked".into();
        }
        match s.kind {
            Workbench => return "Ready for hand crafting".into(),
            ResearchBench if s.study.is_none() => {
                return if self.progress.order_active {
                    format!(
                        "Coils {}/6 · {}",
                        self.progress.coils,
                        self.progress.order_hint()
                    )
                } else if !self.progress.copper_trial {
                    "Collect both ingots from one crushed ore".into()
                } else {
                    "Select a study".into()
                };
            }
            Boiler => {
                if let Some(fault) = self.service_fault(id) {
                    return fault;
                }
                return if s.running {
                    format!("Supplying steam · {:.2} L", s.water_litres())
                } else {
                    format!("Hot · standing by · {:.2} L", s.water_litres())
                };
            }
            Turbine => {
                if let Some(fault) = self.service_fault(id) {
                    return fault;
                }
                return if s.running {
                    "Supplying 32 LV/step".into()
                } else {
                    "Ready · no load".into()
                };
            }
            Intake => {
                return if s.running {
                    "Supplying 1 L/min".into()
                } else if self.links.iter().any(|l| l.from == id) {
                    "Tank full".into()
                } else {
                    "Connect a boiler".into()
                };
            }
            Crate | Splitter | Merger => {
                return if s.running {
                    "Transferring".into()
                } else if s.output.is_empty() {
                    "Empty".into()
                } else {
                    "Waiting for space".into()
                };
            }
            _ => {}
        }
        if let Some(fault) = s.local_fault() {
            if let Some(r) = s.recipe
                && let Some(&(i, n)) = r.inputs().iter().find(|&&(i, _)| i.name() == fault)
            {
                return format!("Needs {} {}", n.saturating_sub(s.input.get(i)), i.name());
            }
            return fault.into();
        }
        if let Some(fault) = self.service_fault(id) {
            return fault;
        }
        if !s.running && (s.steam_rate() > 0 || s.kind.can_receive(LinkKind::Power)) {
            return format!("Waiting for turn · {:.0}%", s.fraction() * 100.0);
        }
        let action = s
            .study
            .map(Study::name)
            .or_else(|| s.recipe.map(Recipe::name))
            .unwrap_or("Drilling");
        format!(
            "{action} · {:.0}% of {} s",
            s.fraction() * 100.0,
            s.seconds()
        )
    }

    fn service_fault(&self, id: Id) -> Option<String> {
        let s = &self.stations[&id];
        if s.paused {
            return Some(format!("{} paused", s.kind.name()));
        }
        if s.blocked_vent {
            return Some(format!("{} vent blocked", s.kind.name()));
        }
        if s.kind == Boiler {
            if s.water == 0 || (!s.hot() && s.water < 10) {
                return Some("Boiler needs water".into());
            }
            if s.fuel < if s.hot() { 10 } else { 5 } && s.fuel_item().is_none() {
                return Some("Boiler needs fuel".into());
            }
            if !s.hot() {
                return Some(format!(
                    "Boiler warming · {} s",
                    (WARMUP - s.heat).div_ceil(HZ)
                ));
            }
        }
        for kind in [LinkKind::Power, LinkKind::Steam] {
            if s.kind.can_receive(kind) {
                return match self.source(id, kind) {
                    None => Some(format!("{} needs {}", s.kind.name(), kind.name())),
                    Some(src) => self.service_fault(src),
                };
            }
        }
        None
    }
}
