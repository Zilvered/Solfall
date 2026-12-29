use super::*;
use StationKind::*;
const GONE: &str = "Station no longer exists";
pub const FUELS: [Item; 3] = [Item::Coal, Item::Charcoal, Item::Wood];
pub(super) const TRIAL: &str = "Collect both ingots from one crushed copper ore";
impl Recipe {
    fn uses(self, item: Item) -> bool {
        self.inputs().iter().any(|entry| entry.0 == item)
    }
}

impl Station {
    pub fn space(&self, item: Item) -> u32 {
        match self.kind {
            Merger | Splitter | BeltPost => self.output.is_empty() as u32,
            Crate | IndustrialCrate => CRATE_CAPACITY.saturating_sub(self.output.get(item)),
            Boiler if item == Item::Water => (4 * LITRE - self.water) / LITRE,
            _ => BUFFER.saturating_sub(self.input.get(item)),
        }
    }
    pub fn accepts(&self, item: Item) -> bool {
        match self.kind {
            Crate | IndustrialCrate => true,
            Workbench | MechanicalBench | EngineeringBench | Splitter | Merger | BeltPost => false,
            Boiler => item == Item::Water || FUELS.contains(&item),
            ResearchBench => matches!(item, Item::GreenSample | Item::RedSample),
            Hearth if FUELS.contains(&item) => true,
            _ => self.recipe.is_some_and(|job| job.uses(item)),
        }
    }
}

fn withdraw(bank: &mut u64, limit: u32) -> u32 {
    let value = (*bank).min(limit.into());
    *bank -= value;
    value as u32
}

impl Factory {
    fn get(&self, id: Id) -> Result<&Station, String> {
        self.stations.get(&id).ok_or_else(|| GONE.into())
    }
    pub fn station_at(&self, tile: Tile) -> Option<Id> {
        self.stations
            .values()
            .find_map(|m| (tile == m.tile).then_some(m.id))
    }
    fn gate(&self, gate: Option<Study>) -> Result<(), String> {
        match gate {
            Some(g) if !self.allows_study(g) => Err(DEMO_LIMIT.into()),
            Some(g) if !self.progress.researched(g) => Err(format!("Study {} first", g.name())),
            _ => Ok(()),
        }
    }
    fn require_table(&self) -> Result<(), String> {
        self.stations
            .values()
            .any(|m| m.kind.is_bench())
            .then_some(())
            .ok_or_else(|| "Place a workbench first".into())
    }
    pub fn can_craft(&self, recipe: Recipe, batches: u32) -> Result<(), String> {
        if !self.allows_recipe(recipe) {
            return Err(DEMO_LIMIT.into());
        }
        let Some(bench) = recipe.bench() else {
            return Err("Use a production machine".into());
        };
        self.gate(recipe.unlock())?;
        if !self.stations.values().any(|s| s.kind == bench) {
            return Err(format!("Place a {} first", bench.name().to_lowercase()));
        }
        let (i, q) = recipe.output();
        if batches > (u32::MAX - self.inventory.get(i)) / q {
            return Err("Batch too large".into());
        }
        self.inventory.check(recipe.inputs(), batches)
    }
    pub fn craft(&mut self, recipe: Recipe, batches: u32) -> Result<(), String> {
        self.can_craft(recipe, batches)?;
        let (i, q) = recipe.output();
        self.inventory.pay(recipe.inputs(), batches);
        self.inventory.add(i, batches * q);
        Ok(())
    }
    pub fn can_upgrade(&self, id: Id, kind: StationKind) -> Result<(), String> {
        let price = kind.upgrade_cost();
        if self.get(id)?.kind != Hearth || price.is_empty() {
            return Err("Select a hearth for this retrofit".into());
        }
        self.gate(kind.unlock())?;
        self.inventory.check(price, 1)
    }
    pub fn can_place(&self, kind: StationKind, tile: Tile) -> Result<(), String> {
        if let Some(id) = self.station_at(tile) {
            self.gate(kind.unlock())?;
            if self.stations[&id].kind != Hearth || kind.upgrade_cost().is_empty() {
                return Err("Tile occupied".into());
            }
            return self.can_upgrade(id, kind);
        }
        self.can_build(kind)
    }
    /// Quote a new installation before the player chooses a site.
    /// An existing hearth may instead qualify for the smaller retrofit bill.
    pub fn can_build(&self, kind: StationKind) -> Result<(), String> {
        self.gate(kind.unlock())?;
        if kind == ResearchBench && self.stations.values().any(|m| m.kind == kind) {
            return Err("One research bench per workshop".into());
        }
        if matches!(kind, ResearchBench | Crusher | Boiler) {
            self.require_table()?
        }
        self.inventory.check(kind.cost(), 1)
    }
    fn install(&mut self, id: Id, kind: StationKind, tile: Tile) {
        let mut m = Station::new(id, kind, tile);
        match kind {
            Boiler => {
                m.fuel = withdraw(&mut self.saved_fuel, COAL);
                m.water = withdraw(&mut self.saved_water, LITRE * 4)
            }
            Hearth => m.hearth_credit = withdraw(&mut self.saved_smelts, 8),
            _ => {}
        }
        self.stations.insert(id, m);
    }
    pub fn place(&mut self, kind: StationKind, tile: Tile) -> Result<Id, String> {
        self.can_place(kind, tile)?;
        if let Some(id) = self.station_at(tile) {
            return self.upgrade(id, kind).map(|()| id);
        }
        self.last_id = self.last_id.checked_add(1).ok_or("No more station IDs")?;
        self.inventory.pay(kind.cost(), 1);
        self.install(self.last_id, kind, tile);
        Ok(self.last_id)
    }
    fn remove_station(&mut self, id: Id) -> Station {
        let mut m = self.stations.remove(&id).unwrap();
        for index in (0..self.links.len()).rev() {
            let link = &self.links[index];
            if [link.from, link.to].contains(&id) {
                self.remove_link(index)
            }
        }
        for bin in [&mut m.output, &mut m.input] {
            bin.drain_to(&mut self.inventory, &mut self.progress)
        }
        self.saved_smelts += m.hearth_credit as u64;
        m
    }
    pub fn upgrade(&mut self, id: Id, kind: StationKind) -> Result<(), String> {
        self.can_upgrade(id, kind)?;
        self.inventory.pay(kind.upgrade_cost(), 1);
        let tile = self.remove_station(id).tile;
        self.install(id, kind, tile);
        Ok(())
    }
    pub fn dismantle(&mut self, id: Id) -> Result<(), String> {
        self.get(id)?;
        let m = self.remove_station(id);
        self.inventory.refund(m.kind.cost());
        self.saved_water += m.water as u64;
        self.saved_fuel += m.fuel as u64;
        Ok(())
    }
    pub fn set_paused(&mut self, id: Id, paused: bool) -> Result<(), String> {
        let m = self.stations.get_mut(&id).ok_or(GONE)?;
        m.paused = paused;
        m.running &= !paused;
        Ok(())
    }
    pub fn set_deposit(&mut self, id: Id, item: Item, remaining: u32) -> Result<(), String> {
        let m = self.stations.get_mut(&id).ok_or(GONE)?;
        if m.kind != Drill || !item.mineral() {
            return Err("Place a drill at a mineral deposit".into());
        }
        if let Some((ore, stock)) = m.deposit
            && (item != ore
                || remaining > stock
                || (stock == INFINITE_RESERVE && remaining != stock))
        {
            return Err("This drill is bound to its original deposit".into());
        }
        m.deposit = Some((item, remaining));
        Ok(())
    }
    pub fn check_recipe(&self, kind: StationKind, recipe: Recipe) -> Result<(), String> {
        if !self.allows_station(kind) || !self.allows_recipe(recipe) {
            return Err(DEMO_LIMIT.into());
        }
        if !kind.is_bench() && kind.recipes().contains(&recipe) {
            return self.gate(recipe.unlock());
        }
        Err("Recipe needs another station".into())
    }
    pub fn select(&mut self, id: Id, recipe: Recipe) -> Result<(), String> {
        self.check_recipe(self.get(id)?.kind, recipe)?;
        let m = self.stations.get_mut(&id).unwrap();
        if m.recipe == Some(recipe) {
            return Ok(());
        }
        if m.work != 0 {
            return Err("Finish the batch or unload inputs first".into());
        }
        m.recipe = Some(recipe);
        let returns = m
            .input
            .iter()
            .filter(|&(i, _)| !m.accepts(i))
            .collect::<Vec<_>>();
        for (i, q) in returns {
            m.input.transfer(&mut self.inventory, i, q)
        }
        Ok(())
    }
    pub fn insert(&mut self, id: Id, item: Item, n: u32) -> Result<(), String> {
        let m = self.get(id)?;
        if !self.allows_station(m.kind) || !self.allows_item(item) {
            return Err(DEMO_LIMIT.into());
        }
        if n == 0 || n > self.inventory.get(item) {
            return Err(format!("Need {n} {}", item.name()));
        }
        let tank = m.kind == Boiler && item == Item::Water;
        if m.space(item) < n {
            return Err(if tank {
                "Not enough room in the 4 L tank"
            } else {
                "Input full"
            }
            .into());
        }
        if !m.accepts(item) {
            let &recipe = m
                .kind
                .recipes()
                .iter()
                .find(|r| r.uses(item))
                .ok_or("Item does not fit this port")?;
            self.select(id, recipe)?
        }
        let m = self.stations.get_mut(&id).unwrap();
        if tank {
            self.inventory.take(item, n);
            m.water += LITRE * n
        } else {
            self.inventory.transfer(
                if m.kind.storage() {
                    &mut m.output
                } else {
                    &mut m.input
                },
                item,
                n,
            )
        }
        Ok(())
    }
    /// Pick a side explicitly for slot controls. The generic helper is for
    /// callers that ask for an item without designating a specific buffer.
    pub fn withdraw_one(&mut self, id: Id, item: Item) -> Result<(), String> {
        if self.get(id)?.output.get(item) > 0 {
            self.take_output(id, item, 1)
        } else {
            self.take_input(id, item)
        }
    }

    /// A fuel may also be the finished product. Never borrow from the outlet.
    pub fn take_input(&mut self, id: Id, item: Item) -> Result<(), String> {
        let s = self.stations.get_mut(&id).ok_or(GONE)?;
        if self.inventory.get(item) == u32::MAX {
            return Err("Pack full".into());
        }
        if s.kind == ResearchBench || s.input.get(item) == 0 {
            return Err("No matching input".into());
        }
        let committed = s
            .recipe
            .filter(|_| s.work > 0)
            .and_then(|r| r.inputs().iter().find(|(k, _)| *k == item))
            .map_or(0, |&(_, n)| n);
        if s.input.get(item) <= committed {
            return Err("Reserved for the active batch".into());
        }
        s.input.transfer(&mut self.inventory, item, 1);
        Ok(())
    }

    /// Only transfer the displayed product. A belt can take some or all of
    /// it mid-drag. Never silently substitute fuel, a later product or a partial stack.
    pub fn take_output(&mut self, id: Id, item: Item, count: u32) -> Result<(), String> {
        let station = self.stations.get_mut(&id).ok_or(GONE)?;
        if count == 0 || count > station.output.get(item) {
            return Err("Output changed · Pick up the stack again".into());
        }
        if self.inventory.get(item).checked_add(count).is_none() {
            return Err("Pack full".into());
        }
        let mut taken = Inventory::default();
        station.output.split_to(&mut taken, item, count);
        taken.drain_to(&mut self.inventory, &mut self.progress);
        self.progress.collected_output |= !station.kind.staging();
        Ok(())
    }

    pub fn collect(&mut self, id: Id) -> Result<(), String> {
        let station = self.stations.get_mut(&id).ok_or(GONE)?;
        let bin = &mut station.output;
        if bin.is_empty() {
            return Err("Nothing ready to collect".into());
        }
        bin.drain_to(&mut self.inventory, &mut self.progress);
        self.progress.collected_output |= !station.kind.staging();
        Ok(())
    }
    pub fn unload(&mut self, id: Id) -> Result<(), String> {
        let m = self.stations.get_mut(&id).ok_or(GONE)?;
        if m.input.is_empty() {
            return Err("No inputs to return".into());
        }
        m.input.drain_to(&mut self.inventory, &mut self.progress);
        m.running = false;
        m.study = None;
        m.work = 0;
        Ok(())
    }
    pub fn auto_feed(&mut self, id: Id) -> Result<(), String> {
        self.auto_feed_available(id, |_| u32::MAX)
    }
    /// Use the same ingredient and fuel order when the pack reserves locked stacks.
    pub fn auto_feed_available(
        &mut self,
        id: Id,
        unlocked: impl Fn(Item) -> u32,
    ) -> Result<(), String> {
        let m = self.get(id)?;
        // A reserved stack can keep the current recipe selected, but it
        // cannot justify switching to a recipe we cannot actually load.
        let stocked = |r: Recipe, current: bool| {
            r.inputs().iter().any(|&(i, _)| {
                m.input.get(i) != 0 || (self.inventory.get(i) != 0 && (current || unlocked(i) > 0))
            })
        };
        if m.work == 0
            && m.recipe.is_some_and(|r| !stocked(r, true))
            && let Some(&r) = m
                .kind
                .recipes()
                .iter()
                .find(|&&r| stocked(r, false) && self.gate(r.unlock()).is_ok())
        {
            self.select(id, r)?
        }
        let m = &self.stations[&id];
        let bill: Bill = match m.kind {
            ResearchBench if self.is_demo() => &[(Item::RedSample, 1)],
            ResearchBench => &[(Item::RedSample, 1), (Item::GreenSample, 1)],
            Boiler => &[(Item::Water, 1)],
            _ => m.recipe.map_or(&[][..], Recipe::inputs),
        };
        let fuel = FUELS
            .into_iter()
            .find(|&i| {
                matches!(m.kind, Hearth | Boiler)
                    && self.inventory.get(i) > 0
                    && unlocked(i) > 0
                    && !bill.iter().any(|entry| entry.0 == i)
            })
            .map(|i| (i, 8u32.saturating_sub(m.input.get(i))));
        let mut result = Err("No matching supplies in your pack".into());
        for (i, limit) in bill.iter().map(|&(i, _)| (i, BUFFER)).chain(fuel) {
            let n = limit
                .min(self.stations[&id].space(i))
                .min(unlocked(i))
                .min(self.inventory.get(i));
            if n != 0 {
                self.insert(id, i, n)?;
                result = Ok(())
            }
        }
        result
    }
    fn bench(&self, id: Id) -> Result<&Station, String> {
        let m = self.get(id)?;
        if m.kind == ResearchBench {
            Ok(m)
        } else {
            Err("Use the research bench".into())
        }
    }
    pub fn can_study(&self, id: Id, study: Study) -> Result<(), String> {
        let m = self.bench(id)?;
        if !self.allows_study(study) {
            return Err(DEMO_LIMIT.into());
        }
        if m.study.is_some() {
            return Err("Experiment already running".into());
        }
        if self.progress.researched(study) {
            return Err("Already researched".into());
        }
        if !self.progress.copper_trial {
            return Err(TRIAL.into());
        }
        for &g in study.requires() {
            self.gate(Some(g))?
        }
        if study == Study::MaterialHandling && self.progress.electric_plates == 0 {
            return Err("Press your first electric plate".into());
        }
        m.input.check(study.cost(), 1)
    }
    pub fn study(&mut self, id: Id, study: Study) -> Result<(), String> {
        self.can_study(id, study)?;
        self.stations.get_mut(&id).unwrap().study = Some(study);
        Ok(())
    }
    pub fn start_order(&mut self, id: Id) -> Result<(), String> {
        self.bench(id)?;
        self.gate(Some(Study::AutomatedAssembly))?;
        if std::mem::replace(&mut self.progress.order_active, true) {
            return Err("Order already selected".into());
        }
        Ok(())
    }
    pub fn read_trace(&mut self, id: Id) -> Result<(), String> {
        self.bench(id)?;
        if self.is_demo() {
            return Err(DEMO_LIMIT.into());
        }
        let p = &mut self.progress;
        if !p.ready_to_read() {
            return Err(p.order_hint().into());
        }
        p.readings = p.readings.saturating_add(1);
        p.complete = true;
        Ok(())
    }
}

#[test]
fn taking_staged_cargo_never_completes_the_machine_output_lesson() {
    for kind in [Crate, Merger, Splitter] {
        let mut f = Factory::default();
        f.install(1, kind, Tile::default());
        let station = f.stations.get_mut(&1).unwrap();
        station.output.add(Item::Copper, 1);
        f.withdraw_one(1, Item::Copper).unwrap();
        assert!(!f.progress.collected_output);
        f.stations.get_mut(&1).unwrap().output.add(Item::Copper, 1);
        f.collect(1).unwrap();
        assert!(!f.progress.collected_output);
    }
}
