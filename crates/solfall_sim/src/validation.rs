//! Validate the reconstructed state before the game replaces a working save.
//! Off the tick path, we can afford a second pass over all routes and receipts.
use crate::{
    inventory::Proof,
    transport::{SPACING, TRAVEL},
    *,
};
use StationKind::*;

impl Item {
    pub(super) fn mineral(self) -> bool {
        matches!(
            self,
            Self::RawCopper
                | Self::RawTin
                | Self::RawIron
                | Self::Coal
                | Self::Stone
                | Self::Sand
                | Self::Clay
        )
    }
}

impl Progress {
    fn prerequisites(&self, study: Study) -> bool {
        self.copper_trial
            && study.requires().iter().all(|&r| self.researched(r))
            && (study != Study::MaterialHandling || self.electric_plates > 0)
    }
    fn valid(&self) -> bool {
        self.coils <= ORDER_SIZE
            && self.receipts.len() == self.coils as usize
            && (self.coils == 0 || self.order_active)
            && (!self.complete || self.ready_to_read())
            && self.complete == (self.readings > 0)
            && (!self.order_active || self.researched(Study::AutomatedAssembly))
            && (self.electric_plates == 0 || self.researched(Study::ElectricalTheory))
            && (!(self.automatic_copper || self.automatic_iron)
                || self.researched(Study::PoweredExtraction))
            && (!self.shore_water || self.researched(Study::BasicMechanics))
            && self.studies.iter().all(|&s| self.prerequisites(s))
            && [self.bronze, self.steel, self.wire, self.electric_plates]
                .iter()
                .all(|&n| n <= u64::MAX / 2)
    }
}

impl Station {
    fn valid_job(&self, p: &Progress) -> bool {
        if self.kind.unlock().is_some_and(|s| !p.researched(s)) {
            return false;
        }
        if let Some(r) = self.recipe {
            if self.kind == Workbench
                || !self.kind.recipes().contains(&r)
                || r.unlock().is_some_and(|g| !p.researched(g))
                || (self.work > 0 && !self.input.has(r.inputs(), 1))
            {
                return false;
            }
        } else if self.kind != Workbench && !self.kind.recipes().is_empty() {
            return false;
        }
        if let Some(study) = self.study
            && (self.kind != ResearchBench
                || p.researched(study)
                || !p.prerequisites(study)
                || !self.input.has(study.cost(), 1))
        {
            return false;
        }
        if let Some((item, _)) = self.deposit
            && (self.kind != Drill || !item.mineral())
        {
            return false;
        }
        self.work == 0
            || (self.work < self.target() && (self.kind != Drill || self.deposit.is_some()))
    }

    fn valid_meters(&self, f: &Factory) -> bool {
        self.steps_running <= f.ticks
            && self.produced <= self.steps_running * 8
            && self.steam_used <= self.steps_running * 10
            && self.power_used <= self.steps_running * 32
            && self.turns.steps_left <= 10 * HZ
            && self.water <= 4 * LITRE
            && self.heat <= WARMUP
            && self.fuel <= COAL
            && self.hearth_credit <= 8
            && (self.kind == Boiler || (self.water == 0 && self.heat == 0 && self.fuel == 0))
            && (self.kind == Hearth || self.hearth_credit == 0)
    }

    fn possible_output(&self, item: Item) -> bool {
        match self.kind {
            Crate => true,
            Splitter | Merger => item != Item::Water,
            Drill => self.deposit.is_some_and(|(i, _)| i == item),
            Workbench => false,
            _ => self.kind.recipes().iter().any(|r| r.output().0 == item),
        }
    }

    fn valid_buffers(&self) -> bool {
        if !self.input.valid()
            || !self.output.valid()
            || self.input.iter().any(|(i, n)| {
                n > BUFFER || !self.accepts(i) || i == Item::Water || self.kind == Crate
            })
            || self.output.iter().any(|(i, n)| {
                n > if self.kind == Crate {
                    CRATE_CAPACITY
                } else {
                    BUFFER
                } || !self.possible_output(i)
            })
        {
            return false;
        }
        !matches!(self.kind, Splitter | Merger)
            || self.output.iter().map(|(_, n)| n).sum::<u32>() <= 1
    }
}

impl Link {
    fn valid_transit(&self, f: &Factory) -> bool {
        if self.last_tick > f.ticks
            || self.transfers > f.ticks
            || (self.transfers == 0) != (self.last_tick == 0)
        {
            return false;
        }
        if self.kind != LinkKind::Belt {
            return self.cargo.is_empty() && self.last_item.is_none();
        }
        let travel = TRAVEL * u64::from(self.sections);
        let len = self.cargo.len() as u64;
        if self.transfers > self.last_tick / SPACING
            || !self.last_tick.is_multiple_of(SPACING)
            || (self.transfers > 0) != self.last_item.is_some()
            || len > self.transfers
            || len > travel.div_ceil(SPACING)
        {
            return false;
        }
        let mut prev = 0;
        for c in &self.cargo {
            if c.dispatched < prev + SPACING
                || c.dispatched > self.last_tick
                || !c.dispatched.is_multiple_of(SPACING)
                || c.arrival != c.dispatched + travel
                || c.item == Item::Water
                || !f.stations[&self.from].possible_output(c.item)
            {
                return false;
            }
            prev = c.dispatched;
        }
        self.cargo
            .back()
            .is_none_or(|c| c.dispatched == self.last_tick && Some(c.item) == self.last_item)
    }
}

/// Keep receipt numbers unique across the installed instrument, in-flight
/// goods and machine buffers. A crushed pair owns at most two physical units.
#[derive(Default)]
struct Ledger {
    serial: u64,
    extraction: bool,
    assembly: bool,
    receipts: BTreeSet<u64>,
    pairs: BTreeMap<u64, u8>,
    goods: BTreeMap<Item, u64>,
}

impl Ledger {
    fn proof(&mut self, i: Item, mark: Proof) -> Result<(), String> {
        let valid = match mark {
            Proof::Pair(n)
                if matches!(i, Item::Copper | Item::CrushedCopper)
                    && n > 0
                    && n <= self.serial
                    && !self.receipts.contains(&n) =>
            {
                let count = self.pairs.entry(n).or_default();
                *count += 1;
                *count <= 2
            }
            Proof::Receipt(n)
                if self.assembly
                    && i == Item::Coil
                    && n > 0
                    && n <= self.serial
                    && !self.pairs.contains_key(&n) =>
            {
                self.receipts.insert(n)
            }
            Proof::Mined => self.extraction && matches!(i, Item::RawCopper | Item::RawIron),
            Proof::Conveyed => matches!(i, Item::CopperWire | Item::SteelPlate),
            _ => false,
        };
        valid
            .then_some(())
            .ok_or_else(|| "Invalid production proof".into())
    }

    fn inventory(&mut self, inv: &Inventory) -> Result<(), String> {
        for (i, n) in inv.iter() {
            self.good(i, n)?;
        }
        for (i, p) in inv.proofs() {
            self.proof(i, p)?;
        }
        Ok(())
    }

    fn good(&mut self, i: Item, n: u32) -> Result<(), String> {
        let total = self.goods.entry(i).or_default();
        *total += u64::from(n);
        // Ensure every machine and every route could be dismantled in one go.
        if *total > u64::from(u32::MAX / 2) {
            return Err("Impossible inventory count".into());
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
        let p = &self.progress;
        if !p.valid()
            || self.ticks > u64::MAX / 100
            || self.serial > u64::MAX / 2
            || [self.saved_smelts, self.saved_fuel, self.saved_water]
                .iter()
                .any(|&n| n > u64::MAX / 2)
            || !self.inventory.valid()
            || self
                .inventory
                .proofs()
                .any(|(i, m)| i != Item::CrushedCopper || !matches!(m, Proof::Pair(_)))
        {
            return Err("Invalid workshop ledger".into());
        }
        let mut ledger = Ledger {
            serial: self.serial,
            extraction: p.researched(Study::PoweredExtraction),
            assembly: p.researched(Study::AutomatedAssembly),
            ..Default::default()
        };
        ledger.inventory(&self.inventory)?;
        for drop in drops {
            if !drop.valid_drop() {
                return Err("Invalid dropped stack".into());
            }
            ledger.inventory(drop)?;
        }
        for &n in &p.receipts {
            ledger.proof(Item::Coil, Proof::Receipt(n))?;
        }
        for &n in &p.halves {
            ledger.proof(Item::Copper, Proof::Pair(n))?;
        }
        let mut tiles = std::collections::HashSet::new();
        let mut bench = false;
        for (&id, s) in &self.stations {
            if id == 0
                || id > self.last_id
                || id != s.id
                || !tiles.insert(s.tile)
                || (s.kind == ResearchBench && std::mem::replace(&mut bench, true))
                || !s.valid_meters(self)
                || !s.valid_job(p)
                || !s.valid_buffers()
                || s.input
                    .proofs()
                    .any(|(_, mark)| mark == Proof::Conveyed && s.kind != Assembler)
                || s.output.proofs().any(|(_, mark)| mark == Proof::Conveyed)
            {
                return Err(format!("Invalid state in station {id}"));
            }
            for &(i, n) in s.kind.cost() {
                ledger.good(i, n)?;
            }
            ledger.inventory(&s.input)?;
            ledger.inventory(&s.output)?;
        }
        let mut rebuilt = self.clone();
        rebuilt.links.clear();
        for l in &self.links {
            let (item, cost) = rebuilt.link_cost(l.from, l.to, l.kind)?;
            if l.sections != cost || !l.valid_transit(self) {
                return Err("Invalid route state".into());
            }
            ledger.good(item, cost)?;
            for c in &l.cargo {
                ledger.good(c.item, 1)?;
                if let Some(mark) = c.proof {
                    if mark == Proof::Conveyed {
                        return Err("Invalid in-flight evidence".into());
                    }
                    ledger.proof(c.item, mark)?;
                }
            }
            rebuilt.links.push(l.clone());
        }
        Ok(())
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
