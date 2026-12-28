use super::*;
use StationKind::*;
use inventory::Proof;
use transport::{SPACING, TRAVEL};

impl Item {
    pub(super) fn mineral(self) -> bool {
        use Item::*;
        matches!(
            self,
            Stone | Clay | Sand | Coal | RawIron | RawTin | RawCopper
        )
    }
}

impl Progress {
    fn prerequisites(&self, study: Study) -> bool {
        if !self.copper_trial || (study == Study::MaterialHandling && self.electric_plates == 0) {
            return false;
        }
        study.requires().iter().all(|s| self.studies.contains(s))
    }

    fn valid(&self) -> bool {
        use Study::*;
        if self.coils > ORDER_SIZE
            || self.coils as usize != self.receipts.len()
            || self.complete != (self.readings != 0)
            || self.complete && !self.ready_to_read()
        {
            return false;
        }
        if self.coils != 0 && !self.order_active {
            return false;
        }
        for (required, study) in [
            (self.order_active, AutomatedAssembly),
            (self.shore_water, BasicMechanics),
            (
                self.automatic_iron || self.automatic_copper,
                PoweredExtraction,
            ),
            (self.electric_plates != 0, ElectricalTheory),
        ] {
            if required && !self.researched(study) {
                return false;
            }
        }
        self.studies.iter().all(|s| self.prerequisites(*s))
            && bounded([self.bronze, self.wire, self.steel, self.electric_plates])
    }
}

fn bounded(values: [u64; 4]) -> bool {
    values.into_iter().all(|value| value <= u64::MAX / 2)
}

impl Station {
    fn valid_job(&self, p: &Progress) -> bool {
        let unlocked = |gate: Option<Study>| gate.is_none_or(|study| p.researched(study));
        let kind = self.kind;
        if !unlocked(kind.unlock()) || self.work != 0 && self.work >= self.target() {
            return false;
        }
        let recipes = kind.recipes();
        let recipe_ok = match self.recipe {
            None => kind.is_bench() || recipes.is_empty(),
            Some(job) => {
                !kind.is_bench()
                    && recipes.contains(&job)
                    && unlocked(job.unlock())
                    && (self.work == 0 || self.input.has(job.inputs(), 1))
            }
        };
        recipe_ok
            && self.study.is_none_or(|subject| {
                kind == ResearchBench
                    && !p.researched(subject)
                    && p.prerequisites(subject)
                    && self.input.has(subject.cost(), 1)
            })
            && match self.deposit {
                None => kind != Drill || self.work == 0,
                Some((ore, _)) => kind == Drill && ore.mineral(),
            }
    }

    fn valid_meters(&self, f: &Factory) -> bool {
        let steps = self.steps_running;
        if steps > f.ticks || self.turns.steps_left > HZ * 10 {
            return false;
        }
        let (water, heat, fuel) = match self.kind {
            Boiler => (4 * LITRE, WARMUP, COAL),
            _ => (0, 0, 0),
        };
        let credit = if self.kind == Hearth { 8 } else { 0 };
        self.hearth_credit <= credit
            && self.water <= water
            && self.heat <= heat
            && self.fuel <= fuel
            && self.steam_used <= 10 * steps
            && self.power_used <= 32 * steps
            && self.produced <= 8 * steps
    }

    fn possible_output(&self, item: Item) -> bool {
        match self.kind {
            Workbench | MechanicalBench | EngineeringBench => false,
            Drill => self.deposit.map(|d| d.0) == Some(item),
            Merger | Splitter | BeltPost => !matches!(item, Item::Water),
            Crate | IndustrialCrate => true,
            machine => machine
                .recipes()
                .iter()
                .any(|recipe| item == recipe.output().0),
        }
    }

    fn valid_buffers(&self) -> bool {
        if !(self.input.valid() && self.output.valid()) {
            return false;
        }
        let storage = self.kind.storage();
        for (item, count) in self.input.iter() {
            if storage || item == Item::Water || count > BUFFER || !self.accepts(item) {
                return false;
            }
        }
        let limit = if storage { CRATE_CAPACITY } else { BUFFER };
        let mut remaining = if matches!(self.kind, Merger | Splitter | BeltPost) {
            1
        } else {
            u32::MAX
        };
        for (item, count) in self.output.iter() {
            if count > limit || count > remaining || !self.possible_output(item) {
                return false;
            }
            remaining -= count;
        }
        true
    }
}

impl Link {
    fn valid_transit(&self, f: &Factory) -> bool {
        let last = self.last_tick;
        let sent = self.transfers;
        if last > f.ticks || sent > f.ticks || (last == 0) != (sent == 0) {
            return false;
        }
        if !matches!(self.kind, LinkKind::Belt) {
            return self.last_item.is_none() && self.cargo.is_empty();
        }
        let duration = u64::from(self.sections) * TRAVEL;
        let capacity = sent.min(duration.div_ceil(SPACING));
        if self.cargo.len() as u64 > capacity
            || self.last_item.is_none() != (sent == 0)
            || !last.is_multiple_of(SPACING)
            || last / SPACING < sent
        {
            return false;
        }
        let mut earliest = SPACING;
        for load in &self.cargo {
            let time = load.dispatched;
            if !(earliest..=last).contains(&time)
                || !time.is_multiple_of(SPACING)
                || time + duration != load.arrival
                || load.item == Item::Water
                || !f.stations[&self.from].possible_output(load.item)
            {
                return false;
            }
            earliest = time + SPACING;
        }
        match self.cargo.back() {
            None => true,
            Some(load) => (last, self.last_item) == (load.dispatched, Some(load.item)),
        }
    }
}

#[derive(Default)]
struct Ledger {
    goods: BTreeMap<Item, u64>,
    pairs: BTreeMap<u64, u8>,
    receipts: BTreeSet<u64>,
    assembly: bool,
    extraction: bool,
    serial: u64,
}

impl Ledger {
    fn proof(&mut self, i: Item, mark: Proof) -> Result<(), String> {
        use Item::*;
        use Proof::*;
        let numbers = 1..=self.serial;
        let accepted = match (i, mark) {
            (RawIron | RawCopper, Mined) => self.extraction,
            (SteelPlate | CopperWire, Conveyed) => true,
            (Coil, Receipt(id)) => {
                self.assembly
                    && numbers.contains(&id)
                    && !self.pairs.contains_key(&id)
                    && self.receipts.insert(id)
            }
            (CrushedCopper | Copper, Pair(id))
                if numbers.contains(&id) && !self.receipts.contains(&id) =>
            {
                let units = self.pairs.entry(id).or_insert(0);
                *units += 1;
                *units < 3
            }
            _ => false,
        };
        if accepted {
            Ok(())
        } else {
            Err("Invalid production proof".into())
        }
    }

    fn good(&mut self, i: Item, n: u32) -> Result<(), String> {
        let count = self.goods.entry(i).or_insert(0);
        *count += n as u64;
        if *count <= (u32::MAX / 2) as u64 {
            Ok(())
        } else {
            Err("Impossible inventory count".into())
        }
    }

    fn inventory(&mut self, inv: &Inventory) -> Result<(), String> {
        inv.iter()
            .try_for_each(|(item, count)| self.good(item, count))?;
        inv.proofs()
            .try_for_each(|(item, mark)| self.proof(item, mark))
    }

    fn routes(&mut self, factory: &Factory, legacy: bool) -> Result<(), String> {
        // Replay in order so each cost check sees only previously accepted connections.
        let mut network = factory.clone();
        network.links.clear();
        for route in &factory.links {
            let (material, length) =
                network.installed_cost(route.from, route.to, route.kind, legacy)?;
            if length != route.sections || !route.valid_transit(factory) {
                return Err("Invalid route state".into());
            }
            self.good(material, length)?;
            for load in &route.cargo {
                self.good(load.item, 1)?;
                match load.proof {
                    Some(Proof::Conveyed) => return Err("Invalid in-flight evidence".into()),
                    Some(proof) => self.proof(load.item, proof)?,
                    None => (),
                }
            }
            network.links.push(route.clone());
        }
        Ok(())
    }
}

impl Factory {
    pub fn validate(&self) -> Result<(), String> {
        self.validate_with_drops(std::iter::empty())
    }

    pub fn validate_with_drops<'a>(
        &self,
        drops: impl IntoIterator<Item = &'a Inventory>,
    ) -> Result<(), String> {
        self.validate_network(drops, false)
    }

    #[cfg(any(test, feature = "reference-lines"))]
    pub fn validate_reference(&self) -> Result<(), String> {
        self.validate_network(std::iter::empty(), true)
    }

    /// Validate the old prices, ports, in-flight cargo and inventory bounds
    /// *before* refunding. The new geometry cannot be inferred from two IDs.
    pub fn retire_direct_belts<'a>(
        &mut self,
        drops: impl IntoIterator<Item = &'a Inventory>,
    ) -> Result<usize, String> {
        self.validate_network(drops, true)?;
        let before = self.links.len();
        for i in (0..before).rev() {
            if self.links[i].kind == LinkKind::Belt {
                self.remove_link(i);
            }
        }
        Ok(before - self.links.len())
    }

    fn validate_network<'a>(
        &self,
        drops: impl IntoIterator<Item = &'a Inventory>,
        legacy: bool,
    ) -> Result<(), String> {
        self.check_scope()?;
        let progress = &self.progress;
        let pack = &self.inventory;
        if self.ticks > u64::MAX / 100
            || !progress.valid()
            || !bounded([
                self.serial,
                self.saved_water,
                self.saved_fuel,
                self.saved_smelts,
            ])
            || !pack.valid()
            || !pack
                .proofs()
                .all(|entry| matches!(entry, (Item::CrushedCopper, Proof::Pair(_))))
        {
            return Err("Invalid workshop ledger".into());
        }
        let mut book = Ledger {
            assembly: progress.researched(Study::AutomatedAssembly),
            extraction: progress.researched(Study::PoweredExtraction),
            serial: self.serial,
            ..Ledger::default()
        };
        book.inventory(pack)?;
        for drop in drops {
            if !self.allows_stock(drop) {
                return Err(DEMO_LIMIT.into());
            }
            if !drop.valid_drop() {
                return Err("Invalid dropped stack".into());
            }
            book.inventory(drop)?;
        }
        for number in &progress.receipts {
            book.proof(Item::Coil, Proof::Receipt(*number))?;
        }
        for number in &progress.halves {
            book.proof(Item::Copper, Proof::Pair(*number))?;
        }
        let mut occupied = std::collections::HashSet::new();
        let mut benches = 0usize;
        for (id, machine) in &self.stations {
            benches += usize::from(machine.kind == ResearchBench);
            let conveyed = |(_, proof)| proof == Proof::Conveyed;
            if !(1..=self.last_id).contains(id)
                || machine.id != *id
                || benches > 1
                || !occupied.insert(machine.tile)
                || !machine.valid_meters(self)
                || !machine.valid_job(progress)
                || !machine.valid_buffers()
                || machine.kind != Assembler && machine.input.proofs().any(conveyed)
                || machine.output.proofs().any(conveyed)
            {
                return Err(format!("Invalid state in station {id}"));
            }
            for &(part, count) in machine.kind.cost() {
                book.good(part, count)?;
            }
            book.inventory(&machine.input)?;
            book.inventory(&machine.output)?;
        }
        book.routes(self, legacy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_copper_shares_the_same_trial_ledger() {
        let mut f = Factory {
            serial: 1,
            ..Default::default()
        };
        let mut drop = Inventory::default();
        f.inventory
            .put(Item::CrushedCopper, 2, Some(Proof::Pair(1)));
        assert!(f.inventory.move_stack(&mut drop, Item::CrushedCopper, 1));
        assert!(f.validate_with_drops([&drop]).is_ok());
        assert!(f.validate_with_drops([&drop, &drop]).is_err());
        f.serial = 0;
        assert!(f.validate_with_drops([&drop]).is_err());
    }

    #[test]
    fn provenance_requires_the_corresponding_research() {
        let mut ledger = Ledger {
            serial: 1,
            ..Default::default()
        };
        assert!(ledger.proof(Item::RawCopper, Proof::Mined).is_err());
        assert!(ledger.proof(Item::Coil, Proof::Receipt(1)).is_err());
        ledger.extraction = true;
        ledger.assembly = true;
        ledger.proof(Item::RawIron, Proof::Mined).unwrap();
        ledger.proof(Item::Coil, Proof::Receipt(1)).unwrap();
    }
}
