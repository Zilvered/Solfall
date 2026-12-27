//! Player actions. Validate each whole purchase before changing balances.
use crate::*;
use StationKind::*;

impl Factory {
    fn get(&self, id: Id) -> Result<&Station, String> {
        self.stations
            .get(&id)
            .ok_or_else(|| "Station no longer exists".into())
    }

    pub fn station_at(&self, tile: Tile) -> Option<Id> {
        self.stations
            .values()
            .find(|s| s.tile == tile)
            .map(|s| s.id)
    }

    fn gate(&self, gate: Option<Study>) -> Result<(), String> {
        if let Some(study) = gate
            && !self.progress.researched(study)
        {
            return Err(format!("Study {} first", study.name()));
        }
        Ok(())
    }

    pub fn can_craft(&self, recipe: Recipe, batches: u32) -> Result<(), String> {
        if !recipe.craftable() {
            return Err("Use a production machine".into());
        }
        self.gate(recipe.unlock())?;
        if !recipe.by_hand() && !self.stations.values().any(|s| s.kind == Workbench) {
            return Err("Place a workbench first".into());
        }
        let (product, n) = recipe.output();
        n.checked_mul(batches)
            .and_then(|n| n.checked_add(self.inventory.get(product)))
            .ok_or("Batch too large")?;
        self.inventory.check(recipe.inputs(), batches)
    }

    pub fn craft(&mut self, recipe: Recipe, batches: u32) -> Result<(), String> {
        self.can_craft(recipe, batches)?;
        self.inventory.pay(recipe.inputs(), batches);
        let (product, n) = recipe.output();
        self.inventory.add(product, n * batches);
        Ok(())
    }

    pub fn can_place(&self, kind: StationKind, tile: Tile) -> Result<(), String> {
        self.gate(kind.unlock())?;
        if let Some(id) = self.station_at(tile) {
            if !kind.upgrade_cost().is_empty() && self.stations[&id].kind == Hearth {
                return self.can_upgrade(id, kind);
            }
            return Err("Tile occupied".into());
        }
        if kind == ResearchBench && self.stations.values().any(|s| s.kind == ResearchBench) {
            return Err("One research bench per workshop".into());
        }
        if matches!(kind, Boiler | Crusher | ResearchBench)
            && !self.stations.values().any(|s| s.kind == Workbench)
        {
            return Err("Place a workbench first".into());
        }
        self.inventory.check(kind.cost(), 1)
    }

    pub fn place(&mut self, kind: StationKind, tile: Tile) -> Result<Id, String> {
        self.can_place(kind, tile)?;
        if let Some(id) = self.station_at(tile) {
            self.upgrade(id, kind)?;
            return Ok(id);
        }
        let id = self.last_id.checked_add(1).ok_or("No more station IDs")?;
        self.last_id = id;
        self.inventory.pay(kind.cost(), 1);
        let mut s = Station::new(id, kind, tile);
        if kind == Hearth {
            s.hearth_credit = self.saved_smelts.min(8) as u32;
            self.saved_smelts -= u64::from(s.hearth_credit);
        }
        if kind == Boiler {
            self.restore_boiler(&mut s);
        }
        self.stations.insert(id, s);
        Ok(id)
    }

    fn restore_boiler(&mut self, s: &mut Station) {
        s.water = self.saved_water.min(u64::from(4 * LITRE)) as u32;
        self.saved_water -= u64::from(s.water);
        s.fuel = self.saved_fuel.min(u64::from(COAL)) as u32;
        self.saved_fuel -= u64::from(s.fuel);
    }

    pub fn can_upgrade(&self, id: Id, kind: StationKind) -> Result<(), String> {
        let s = self.get(id)?;
        if s.kind != Hearth || kind.upgrade_cost().is_empty() {
            return Err("Select a hearth for this retrofit".into());
        }
        self.gate(kind.unlock())?;
        self.inventory.check(kind.upgrade_cost(), 1)
    }

    /// Reuses the hearth body and banks its unspent firebox credit.
    /// Old belt ports disconnect with full refunds. Unfinished inputs return once.
    pub fn upgrade(&mut self, id: Id, kind: StationKind) -> Result<(), String> {
        self.can_upgrade(id, kind)?;
        self.inventory.pay(kind.upgrade_cost(), 1);
        let old = self.remove_station(id);
        let mut s = Station::new(id, kind, old.tile);
        self.saved_smelts += u64::from(old.hearth_credit);
        if kind == Boiler {
            self.restore_boiler(&mut s);
        }
        self.stations.insert(id, s);
        Ok(())
    }

    fn remove_station(&mut self, id: Id) -> Station {
        let mut s = self.stations.remove(&id).unwrap();
        for i in (0..self.links.len()).rev() {
            let l = &self.links[i];
            if l.from == id || l.to == id {
                self.remove_link(i);
            }
        }
        s.output.drain_to(&mut self.inventory, &mut self.progress);
        s.input.drain_to(&mut self.inventory, &mut self.progress);
        s
    }

    pub fn dismantle(&mut self, id: Id) -> Result<(), String> {
        self.get(id)?;
        let s = self.remove_station(id);
        self.saved_smelts += u64::from(s.hearth_credit);
        self.saved_fuel += u64::from(s.fuel);
        self.saved_water += u64::from(s.water);
        self.inventory.refund(s.kind.cost());
        Ok(())
    }

    /// Check a machine's recipe before paying for a new installation.
    pub fn check_recipe(&self, kind: StationKind, recipe: Recipe) -> Result<(), String> {
        if kind == Workbench || !kind.recipes().contains(&recipe) {
            return Err("Recipe needs another station".into());
        }
        self.gate(recipe.unlock())
    }

    pub fn select(&mut self, id: Id, recipe: Recipe) -> Result<(), String> {
        let s = self.get(id)?;
        self.check_recipe(s.kind, recipe)?;
        if s.recipe == Some(recipe) {
            return Ok(());
        }
        if s.work > 0 {
            return Err("Finish the batch or unload inputs first".into());
        }
        let s = self.stations.get_mut(&id).unwrap();
        s.recipe = Some(recipe);
        // Return ingredients that would otherwise be stranded by the recipe change.
        let leftovers: Vec<_> = s.input.iter().filter(|(i, _)| !s.accepts(*i)).collect();
        for (item, n) in leftovers {
            s.input.transfer(&mut self.inventory, item, n);
        }
        Ok(())
    }

    pub fn set_deposit(&mut self, id: Id, item: Item, remaining: u32) -> Result<(), String> {
        let s = self.get(id)?;
        if s.kind != Drill || !item.mineral() {
            return Err("Place a drill at a mineral deposit".into());
        }
        if let Some((old, n)) = s.deposit
            && (old != item || remaining > n)
        {
            return Err("This drill is bound to a finite deposit".into());
        }
        self.stations.get_mut(&id).unwrap().deposit = Some((item, remaining));
        Ok(())
    }

    pub fn set_paused(&mut self, id: Id, paused: bool) -> Result<(), String> {
        let s = self
            .stations
            .get_mut(&id)
            .ok_or("Station no longer exists")?;
        s.paused = paused;
        if paused {
            s.running = false;
        }
        Ok(())
    }

    pub fn insert(&mut self, id: Id, item: Item, n: u32) -> Result<(), String> {
        let s = self.get(id)?;
        if n == 0 || self.inventory.get(item) < n {
            return Err(format!("Need {n} {}", item.name()));
        }
        if s.kind == Boiler && item == Item::Water {
            if n > (4 * LITRE - s.water) / LITRE {
                return Err("Not enough room in the 4 L tank".into());
            }
            self.inventory.take(item, n);
            self.stations.get_mut(&id).unwrap().water += n * LITRE;
            return Ok(());
        }
        if n > s.space(item) {
            return Err("Input full".into());
        }
        if !s.accepts(item) {
            let alternative = s
                .kind
                .recipes()
                .iter()
                .find(|r| r.inputs().iter().any(|&(i, _)| i == item));
            let r = alternative.ok_or("Item does not fit this port")?;
            self.select(id, *r)?;
        }
        let s = self.stations.get_mut(&id).unwrap();
        let dest = if s.kind == Crate {
            &mut s.output
        } else {
            &mut s.input
        };
        self.inventory.transfer(dest, item, n);
        Ok(())
    }

    /// Keep any in-flight bill intact. Route partial collection through the same
    /// proof accounting as the full output buffer.
    pub fn withdraw_one(&mut self, id: Id, item: Item) -> Result<(), String> {
        let s = self
            .stations
            .get_mut(&id)
            .ok_or("Station no longer exists")?;
        if self.inventory.get(item) == u32::MAX {
            return Err("Pack full".into());
        }
        if s.output.get(item) > 0 {
            let mut unit = crate::Inventory::default();
            let proof = s.output.mark(item);
            unit.put(item, 1, proof);
            s.output.take(item, 1);
            unit.drain_to(&mut self.inventory, &mut self.progress);
        } else {
            if s.kind == ResearchBench || s.input.get(item) == 0 {
                return Err("No matching stack".into());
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
        }
        Ok(())
    }

    pub fn collect(&mut self, id: Id) -> Result<(), String> {
        let s = self
            .stations
            .get_mut(&id)
            .ok_or("Station no longer exists")?;
        if s.output.is_empty() {
            return Err("Nothing ready to collect".into());
        }
        s.output.drain_to(&mut self.inventory, &mut self.progress);
        Ok(())
    }

    /// Cancel unfinished work and return the ingredients. Spent heat and energy
    /// stay spent. Materials are committed in the input slots until completion.
    pub fn unload(&mut self, id: Id) -> Result<(), String> {
        let s = self
            .stations
            .get_mut(&id)
            .ok_or("Station no longer exists")?;
        if s.input.is_empty() {
            return Err("No inputs to return".into());
        }
        s.input.drain_to(&mut self.inventory, &mut self.progress);
        s.work = 0;
        s.study = None;
        s.running = false;
        Ok(())
    }

    /// Prefer an explicit choice. Auto-select a compatible job only if the
    /// machine is empty and the current selection has no ingredients.
    pub fn auto_feed(&mut self, id: Id) -> Result<(), String> {
        let s = self.get(id)?;
        let can_feed = |r: Recipe| {
            r.inputs()
                .iter()
                .any(|&(i, _)| self.inventory.get(i) > 0 || s.input.get(i) > 0)
        };
        if let Some(current) = s.recipe
            && s.work == 0
            && !can_feed(current)
            && let Some(&other) = s
                .kind
                .recipes()
                .iter()
                .find(|&&r| self.gate(r.unlock()).is_ok() && can_feed(r))
        {
            self.select(id, other)?;
        }
        let s = self.get(id)?;
        let mut wanted: Vec<(Item, u32)> = match s.kind {
            ResearchBench => vec![(Item::RedSample, BUFFER), (Item::GreenSample, BUFFER)],
            Boiler => vec![(Item::Water, (4 * LITRE - s.water) / LITRE)],
            _ => s.recipe.map_or_else(Vec::new, |r| {
                r.inputs().iter().map(|&(i, _)| (i, s.space(i))).collect()
            }),
        };
        if matches!(s.kind, Hearth | Boiler) {
            for i in [Item::Coal, Item::Charcoal, Item::Wood] {
                if self.inventory.get(i) > 0 && !wanted.iter().any(|&(item, _)| item == i) {
                    wanted.push((i, 8_u32.saturating_sub(s.input.get(i))));
                    break;
                }
            }
        }
        let mut any = false;
        for (i, n) in wanted {
            let n = n
                .min(self.inventory.get(i))
                .min(self.stations[&id].space(i));
            if n > 0 {
                self.insert(id, i, n)?;
                any = true;
            }
        }
        if any {
            Ok(())
        } else {
            Err("No matching supplies in your pack".into())
        }
    }

    pub fn can_study(&self, id: Id, study: Study) -> Result<(), String> {
        let s = self.get(id)?;
        if s.kind != ResearchBench {
            return Err("Use the research bench".into());
        }
        if s.study.is_some() {
            return Err("Experiment already running".into());
        }
        if self.progress.researched(study) {
            return Err("Already researched".into());
        }
        if !self.progress.copper_trial {
            return Err("Collect both ingots from one crushed ore".into());
        }
        for &prereq in study.requires() {
            self.gate(Some(prereq))?;
        }
        if study == Study::MaterialHandling && self.progress.electric_plates == 0 {
            return Err("Press your first electric plate".into());
        }
        s.input.check(study.cost(), 1)
    }

    pub fn study(&mut self, id: Id, study: Study) -> Result<(), String> {
        self.can_study(id, study)?;
        self.stations.get_mut(&id).unwrap().study = Some(study);
        Ok(())
    }

    pub fn start_order(&mut self, id: Id) -> Result<(), String> {
        if self.get(id)?.kind != ResearchBench {
            return Err("Use the research bench".into());
        }
        self.gate(Some(Study::AutomatedAssembly))?;
        if self.progress.order_active {
            return Err("Order already selected".into());
        }
        self.progress.order_active = true;
        Ok(())
    }

    pub fn read_trace(&mut self, id: Id) -> Result<(), String> {
        if self.get(id)?.kind != ResearchBench {
            return Err("Use the research bench".into());
        }
        if !self.progress.ready_to_read() {
            return Err(self.progress.order_hint().into());
        }
        self.progress.complete = true;
        self.progress.readings = self.progress.readings.saturating_add(1);
        Ok(())
    }
}

impl Station {
    pub fn accepts(&self, item: Item) -> bool {
        match self.kind {
            Workbench | Merger | Splitter => false,
            Crate => true,
            ResearchBench => matches!(item, Item::RedSample | Item::GreenSample),
            Boiler => matches!(item, Item::Water | Item::Coal | Item::Charcoal | Item::Wood),
            Hearth if matches!(item, Item::Coal | Item::Charcoal) => true,
            Hearth if item == Item::Wood => true,
            _ => self
                .recipe
                .is_some_and(|r| r.inputs().iter().any(|&(i, _)| i == item)),
        }
    }

    pub fn space(&self, item: Item) -> u32 {
        match self.kind {
            Crate => CRATE_CAPACITY.saturating_sub(self.output.get(item)),
            Merger | Splitter => {
                if self.output.is_empty() {
                    1
                } else {
                    0
                }
            }
            Boiler if item == Item::Water => (4 * LITRE - self.water) / LITRE,
            _ => BUFFER.saturating_sub(self.input.get(item)),
        }
    }
}
