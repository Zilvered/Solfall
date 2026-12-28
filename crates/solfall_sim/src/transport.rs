use super::*;
use LinkKind::*;
use StationKind::*;
use inventory::Proof;
use std::cell::OnceCell;
use std::collections::HashMap;

// A receiver accepts one non-belt utility. Links are public and can change
// order between ticks, so keep their positions only until this tick ends.
pub(super) enum Supplies {
    Scan,
    Indexed(OnceCell<Inlets>),
}

pub(super) struct Inlets {
    slots: Vec<Option<usize>>,
    sparse: HashMap<Id, usize>,
}

impl Inlets {
    fn new(links: &[Link]) -> Self {
        // Bound allocation by the live network, even after years of removing
        // and replacing stations. High station IDs use the sparse table.
        let mut slots = vec![None; links.len() * 2];
        let mut sparse = HashMap::new();
        for (i, link) in links.iter().enumerate() {
            if link.kind != Belt {
                if let Some(slot) = slots.get_mut(link.to as usize) {
                    slot.get_or_insert(i);
                } else {
                    sparse.entry(link.to).or_insert(i);
                }
            }
        }
        Self { slots, sparse }
    }

    fn get(&self, id: Id) -> Option<usize> {
        match self.slots.get(id as usize) {
            Some(&slot) => slot,
            None => self.sparse.get(&id).copied(),
        }
    }
}

impl Supplies {
    pub(super) fn for_tick(links: &[Link]) -> Self {
        if links.len() < 160 {
            Self::Scan
        } else {
            // Idle factories may never need a lookup.
            Self::Indexed(OnceCell::new())
        }
    }

    pub(super) fn inlet(&self, links: &[Link], to: Id, kind: LinkKind) -> Option<usize> {
        match self {
            Self::Scan => links.iter().position(|l| l.to == to && l.kind == kind),
            Self::Indexed(inputs) => inputs
                .get_or_init(|| Inlets::new(links))
                .get(to)
                .filter(|&i| links[i].kind == kind),
        }
    }
}

pub(super) const SPACING: u64 = HZ as u64 * 2;
pub(super) const TRAVEL: u64 = HZ as u64 / 2;
pub(super) fn next_key(cursor: Id, id: Id) -> (bool, Id) {
    (cursor >= id, id)
}

impl StationKind {
    pub fn input_ports(self) -> u32 {
        match self {
            Assembler => 4,
            Merger => 3,
            FirebrickFurnace | Hearth => 2,
            _ => 1,
        }
    }
    pub fn has_ports(self) -> bool {
        LinkKind::ALL
            .iter()
            .any(|&kind| self.can_send(kind) || self.can_receive(kind))
    }
    pub fn can_send(self, kind: LinkKind) -> bool {
        match kind {
            Water => self == Intake,
            Power => self == Turbine,
            Steam => self == Boiler,
            Belt => matches!(
                self,
                Assembler
                    | Bender
                    | ElectricFurnace
                    | Drill
                    | IndustrialCrate
                    | BeltPost
                    | Merger
                    | Splitter
            ),
        }
    }
    pub fn can_receive(self, kind: LinkKind) -> bool {
        match kind {
            Water => self == Boiler,
            Power => matches!(self, Drill | Assembler | Bender | ElectricFurnace),
            Steam => matches!(self, Turbine | Wiremill | Crusher | ForgeHammer),
            Belt => matches!(
                self,
                Assembler
                    | Bender
                    | ElectricFurnace
                    | IndustrialCrate
                    | BeltPost
                    | Merger
                    | Splitter
                    | ResearchBench
            ),
        }
    }
    /// Cargo is held for transfer here, rather than produced by a recipe.
    pub fn staging(self) -> bool {
        matches!(self, Crate | IndustrialCrate | BeltPost | Merger | Splitter)
    }
}

impl Station {
    fn auto_recipe(&self, item: Item) -> Option<Recipe> {
        if self.work != 0 || !matches!(self.kind, Crusher | Hearth | Wiremill) {
            return None;
        }
        for &(input, _) in self.recipe?.inputs() {
            if self.input.get(input) != 0 {
                return None;
            }
        }
        self.kind
            .recipes()
            .iter()
            .find(|job| job.inputs()[0].0 == item)
            .copied()
    }
}

impl Factory {
    pub fn route(&self, from: Id, to: Id) -> Option<LinkKind> {
        let src = self.stations.get(&from)?;
        let dst = self.stations.get(&to)?;
        LinkKind::ALL_SERVICES
            .iter()
            .copied()
            .filter(|&k| k != Belt || !self.is_demo())
            .find(|&k| src.kind.can_send(k) && dst.kind.can_receive(k))
    }
    pub fn link_cost(&self, from: Id, to: Id, kind: LinkKind) -> Result<(Item, u32), String> {
        self.installed_cost(from, to, kind, false)
    }
    pub(super) fn installed_cost(
        &self,
        from: Id,
        to: Id,
        kind: LinkKind,
        legacy: bool,
    ) -> Result<(Item, u32), String> {
        let src = self.stations.get(&from).ok_or("Choose a source")?;
        let dst = self.stations.get(&to).ok_or("Choose a destination")?;
        self.connection_cost(src, dst, kind, legacy)
    }
    /// Validate the free end of a preview without placing a post or copying the network.
    pub fn post_link_cost(
        &self,
        existing: Id,
        tile: Tile,
        reverse: bool,
    ) -> Result<(Item, u32), String> {
        let station = self
            .stations
            .get(&existing)
            .ok_or("Select the connection again")?;
        let post = Station::new(
            self.last_id.checked_add(1).ok_or("No station IDs left")?,
            BeltPost,
            tile,
        );
        if reverse {
            self.connection_cost(&post, station, Belt, false)
        } else {
            self.connection_cost(station, &post, Belt, false)
        }
    }
    fn connection_cost(
        &self,
        src: &Station,
        dst: &Station,
        kind: LinkKind,
        legacy: bool,
    ) -> Result<(Item, u32), String> {
        let (from, to) = (src.id, dst.id);
        if kind == Belt && self.is_demo() {
            return Err(DEMO_LIMIT.into());
        }
        if from == to {
            return Err("Choose two different stations".into());
        }
        // Old files and the published powered-v2 workload used belt ports
        // even on hand-fed machines. No gameplay command uses these rules.
        let ports = if legacy && kind == Belt {
            matches!(
                src.kind,
                Hearth
                    | Crate
                    | Crusher
                    | Wiremill
                    | ForgeHammer
                    | FirebrickFurnace
                    | Assembler
                    | Bender
                    | Drill
                    | Splitter
                    | Merger
            ) && matches!(
                dst.kind,
                Hearth
                    | Crate
                    | Crusher
                    | Wiremill
                    | ForgeHammer
                    | FirebrickFurnace
                    | Assembler
                    | Bender
                    | Boiler
                    | ResearchBench
                    | Splitter
                    | Merger
            )
        } else {
            src.kind.can_send(kind) && dst.kind.can_receive(kind)
        };
        if !ports {
            return Err(format!("No matching {} ports", kind.name()));
        }
        if kind == Belt && !self.progress.researched(Study::MaterialHandling) {
            return Err("Study Material Handling first".into());
        }
        let (mut ins, mut outs) = (0u32, 0u32);
        for edge in &self.links {
            if edge.kind != kind {
                continue;
            }
            match (edge.from == from, edge.to == to) {
                (true, true) => return Err("Already connected".into()),
                (true, _) => outs += 1,
                (_, true) => ins += 1,
                _ => {}
            }
        }
        if ins
            >= if kind == Belt {
                dst.kind.input_ports()
            } else {
                1
            }
        {
            return Err("Inlet occupied".into());
        }
        if matches!(kind, Water | Belt) && outs >= if src.kind == Splitter { 3 } else { 1 } {
            return Err("Outlet occupied".into());
        }
        let (a, b) = (src.tile, dst.tile);
        let span = a.z.abs_diff(b.z).max(a.x.abs_diff(b.x));
        let rise = a.y.abs_diff(b.y);
        if kind == Belt && rise > span {
            return Err("Allow one horizontal tile per metre of belt rise".into());
        }
        // Belts follow two orthogonal legs around a corner. Utilities and
        // legacy sections still span the straight distance between tiles.
        let length = if kind == Belt && !legacy {
            a.x.abs_diff(b.x)
                .checked_add(a.z.abs_diff(b.z))
                .ok_or("Conveyor too long")?
        } else {
            span
        };
        Ok((kind.item(), 1.max(length).max(rise)))
    }
    pub fn connect(&mut self, from: Id, to: Id, kind: LinkKind) -> Result<(), String> {
        self.install_connection(from, to, kind, false)
    }
    /// Build the frozen pre-workshop benchmark only. Omitted from normal binaries.
    #[cfg(any(test, feature = "reference-lines"))]
    pub fn connect_reference_belt(&mut self, from: Id, to: Id) -> Result<(), String> {
        self.install_connection(from, to, Belt, true)
    }
    fn install_connection(
        &mut self,
        from: Id,
        to: Id,
        kind: LinkKind,
        legacy: bool,
    ) -> Result<(), String> {
        let (i, sections) = self.installed_cost(from, to, kind, legacy)?;
        self.inventory.require(i, sections)?;
        self.inventory.take(i, sections);
        self.links.push(Link {
            from,
            to,
            sections,
            kind,
            cargo: VecDeque::new(),
            last_tick: 0,
            last_item: None,
            transfers: 0,
        });
        Ok(())
    }
    pub fn disconnect(&mut self, from: Id, to: Id, kind: LinkKind) -> Result<(), String> {
        let index = self
            .links
            .iter()
            .position(|e| (e.from, e.to, e.kind) == (from, to, kind))
            .ok_or("Route no longer exists")?;
        self.remove_link(index);
        Ok(())
    }
    pub(super) fn remove_link(&mut self, i: usize) {
        let edge = self.links.remove(i);
        self.inventory.add(edge.kind.item(), edge.sections);
        let mut load = Inventory::default();
        for unit in edge.cargo {
            load.put(unit.item, 1, unit.proof)
        }
        load.drain_to(&mut self.inventory, &mut self.progress)
    }
    pub(super) fn meter(&mut self, slot: usize) {
        let edge = &mut self.links[slot];
        edge.transfers += 1;
        edge.last_tick = self.ticks;
    }
    fn accepts_cargo(&self, id: Id, item: Item, proof: Option<Proof>) -> bool {
        let dst = &self.stations[&id];
        if item == Item::Water || dst.paused || dst.space(item) == 0 {
            return false;
        }
        if dst.kind == ResearchBench {
            let p = &self.progress;
            return item == Item::Coil
                && p.order_active
                && p.coils < ORDER_SIZE
                && matches!(proof,Some(Proof::Receipt(n)) if
                !p.receipts.contains(&n));
        }
        dst.kind.staging() || dst.accepts(item) || dst.auto_recipe(item).is_some()
    }
    fn arrive(&mut self, index: usize) {
        let edge = &mut self.links[index];
        let Cargo {
            item, mut proof, ..
        } = edge.cargo.pop_front().unwrap();
        let m = self.stations.get_mut(&edge.to).unwrap();
        m.last_in = edge.from;
        if m.kind.staging() {
            m.activity();
            m.output.put(item, 1, proof);
            return;
        }
        let p = &mut self.progress;
        if m.kind == ResearchBench && item == Item::Coil {
            if let Some(Proof::Receipt(n)) = proof {
                p.coils += 1;
                p.receipts.push(n)
            }
            return;
        }
        if !m.accepts(item) {
            m.recipe = m.auto_recipe(item)
        }
        if proof == Some(Proof::Mined) {
            p.automatic_copper |= item == Item::RawCopper;
            p.automatic_iron |= item == Item::RawIron;
        }
        if m.kind == Assembler && matches!(item, Item::SteelPlate | Item::CopperWire) {
            proof = Some(Proof::Conveyed)
        }
        m.input.put(item, 1, proof)
    }
    fn send(&mut self, index: usize, item: Item) {
        let edge = &mut self.links[index];
        let m = self.stations.get_mut(&edge.from).unwrap();
        edge.cargo.push_back(Cargo {
            dispatched: self.ticks,
            arrival: self.ticks + edge.sections as u64 * TRAVEL,
            item,
            proof: m.output.mark(item),
        });
        assert!(m.output.take(item, 1));
        if m.kind.staging() {
            m.activity()
        }
        m.last_out = edge.to;
        edge.last_tick = self.ticks;
        edge.last_item = Some(item);
        edge.transfers += 1;
    }
    pub(super) fn belts(&mut self) {
        let mut ready = Vec::new();
        for (i, e) in self.links.iter().enumerate() {
            if let Some(c) = e.cargo.front()
                && c.arrival <= self.ticks
                && self.accepts_cargo(e.to, c.item, c.proof)
            {
                let dst = &self.stations[&e.to];
                let key = if dst.kind == Merger {
                    next_key(dst.last_in, e.from)
                } else {
                    (false, 0)
                };
                ready.push((e.to, key, i))
            }
        }
        ready.sort_unstable();
        for &(id, _, i) in &ready {
            let c = self.links[i].cargo[0];
            if self.accepts_cargo(id, c.item, c.proof) {
                self.arrive(i)
            }
        }
        if !self.ticks.is_multiple_of(SPACING) {
            return;
        }
        ready.clear();
        for (i, e) in self.links.iter().enumerate() {
            if e.kind != Belt || e.cargo.len() as u64 * SPACING >= TRAVEL * e.sections as u64 {
                continue;
            }
            let src = &self.stations[&e.from];
            if src.paused || src.output.is_empty() {
                continue;
            }
            let key = if src.kind == Splitter {
                next_key(src.last_out, e.to)
            } else {
                (false, 0)
            };
            ready.push((e.from, key, i))
        }
        ready.sort_unstable();
        let mut sent = None;
        for (id, _, i) in ready {
            if sent == Some(id) {
                continue;
            }
            let bin = &self.stations[&id].output;
            let to = self.links[i].to;
            let dst = &self.stations[&to];
            let junction = !dst.paused && matches!(dst.kind, Splitter | Merger | BeltPost);
            let choice = bin.iter().find(|&(item, _)| {
                junction && item != Item::Water || self.accepts_cargo(to, item, bin.mark(item))
            });
            if let Some((item, _)) = choice {
                self.send(i, item);
                sent = Some(id)
            }
        }
    }
}
