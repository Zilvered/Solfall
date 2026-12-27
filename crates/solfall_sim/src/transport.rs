//! Direct, independent service runs. A belt owns its cargo from removal at the
//! sending port until insertion at the receiving port. Disconnecting refunds both.
use crate::inventory::Proof;
use crate::*;
use StationKind::*;
use std::cell::OnceCell;
use std::collections::HashMap;

pub(super) const SPACING: u64 = 2 * HZ as u64; // thirty items per minute
pub(super) const TRAVEL: u64 = HZ as u64 / 2; // four metres per second

impl StationKind {
    pub fn can_send(self, kind: LinkKind) -> bool {
        match kind {
            LinkKind::Steam => self == Boiler,
            LinkKind::Water => self == Intake,
            LinkKind::Power => self == Turbine,
            LinkKind::Belt => matches!(
                self,
                Hearth
                    | Crusher
                    | Wiremill
                    | ForgeHammer
                    | FirebrickFurnace
                    | Drill
                    | Bender
                    | Assembler
                    | Merger
                    | Splitter
                    | Crate
            ),
        }
    }
    pub fn can_receive(self, kind: LinkKind) -> bool {
        match kind {
            LinkKind::Steam => matches!(self, Crusher | ForgeHammer | Wiremill | Turbine),
            LinkKind::Water => self == Boiler,
            LinkKind::Power => matches!(self, Bender | Assembler | Drill),
            LinkKind::Belt => matches!(
                self,
                Hearth
                    | Boiler
                    | Crusher
                    | ResearchBench
                    | Wiremill
                    | ForgeHammer
                    | FirebrickFurnace
                    | Bender
                    | Assembler
                    | Merger
                    | Splitter
                    | Crate
            ),
        }
    }

    pub fn input_ports(self) -> u32 {
        match self {
            Merger => 3,
            Assembler => 4,
            Hearth | FirebrickFurnace => 2,
            _ => 1,
        }
    }
}

// Links can be reordered or replaced between ticks, including through the
// public vector. Index just this step. Only look up entries by key so the map
// cannot change the station, job or belt iteration order.
pub(super) enum Supplies {
    Scan,
    Indexed(OnceCell<HashMap<(Id, LinkKind), usize>>),
}

impl Supplies {
    pub(super) fn for_tick(links: &[Link]) -> Self {
        // A direct search is cheaper on small workshops. The busy benchmark
        // breaks even at about 150 links. Avoid reserving space for belts.
        if links.len() < 160 {
            return Self::Scan;
        }
        // Skip indexing on ticks with no port requests. The first
        // request builds the index for the rest of this tick.
        Self::Indexed(OnceCell::new())
    }

    fn index(links: &[Link]) -> HashMap<(Id, LinkKind), usize> {
        let services = links.iter().filter(|l| l.kind != LinkKind::Belt).count();
        if services == 0 {
            return HashMap::new();
        }
        let mut inputs = HashMap::with_capacity(services);
        for (i, link) in links.iter().enumerate() {
            if link.kind != LinkKind::Belt {
                inputs.entry((link.to, link.kind)).or_insert(i);
            }
        }
        inputs
    }

    fn inlet(&self, f: &Factory, to: Id, kind: LinkKind) -> Option<usize> {
        match self {
            Self::Indexed(inputs) => inputs
                .get_or_init(|| Self::index(&f.links))
                .get(&(to, kind))
                .copied(),
            Self::Scan => f.links.iter().position(|l| l.to == to && l.kind == kind),
        }
    }

    pub(super) fn source(&self, f: &Factory, to: Id, kind: LinkKind) -> Option<Id> {
        self.inlet(f, to, kind).map(|i| f.links[i].from)
    }

    pub(super) fn meter(&self, f: &mut Factory, to: Id, kind: LinkKind) {
        let i = self.inlet(f, to, kind).expect("routed supply");
        let l = &mut f.links[i];
        l.last_tick = f.ticks;
        l.transfers += 1;
    }
}

impl Factory {
    /// Return the default service for compatible source/target sockets.
    pub fn route(&self, from: Id, to: Id) -> Option<LinkKind> {
        let a = self.stations.get(&from)?.kind;
        let b = self.stations.get(&to)?.kind;
        LinkKind::ALL_SERVICES
            .iter()
            .copied()
            .find(|&k| a.can_send(k) && b.can_receive(k))
    }

    pub fn link_cost(&self, from: Id, to: Id, kind: LinkKind) -> Result<(Item, u32), String> {
        let a = self.stations.get(&from).ok_or("Choose a source")?;
        let b = self.stations.get(&to).ok_or("Choose a destination")?;
        if from == to {
            return Err("Choose two different stations".into());
        }
        if !a.kind.can_send(kind) || !b.kind.can_receive(kind) {
            return Err(format!("No matching {} ports", kind.name()));
        }
        if kind == LinkKind::Belt && !self.progress.researched(Study::MaterialHandling) {
            return Err("Study Material Handling first".into());
        }
        let mut inputs = 0;
        let mut outputs = 0;
        for l in self.links.iter().filter(|l| l.kind == kind) {
            if l.from == from && l.to == to {
                return Err("Already connected".into());
            }
            inputs += u32::from(l.to == to);
            outputs += u32::from(l.from == from);
        }
        let limit = if kind == LinkKind::Belt {
            b.kind.input_ports()
        } else {
            1
        };
        if inputs >= limit {
            return Err("Inlet occupied".into());
        }
        let out_limit = match (kind, a.kind) {
            (LinkKind::Water, _) => 1,
            (LinkKind::Belt, Splitter) => 3,
            (LinkKind::Belt, _) => 1,
            _ => u32::MAX,
        };
        if outputs >= out_limit {
            return Err("Outlet occupied".into());
        }
        let horizontal = a.tile.x.abs_diff(b.tile.x).max(a.tile.z.abs_diff(b.tile.z));
        let vertical = a.tile.y.abs_diff(b.tile.y);
        if kind == LinkKind::Belt && vertical > horizontal {
            return Err("Allow one horizontal tile per metre of belt rise".into());
        }
        Ok((kind.item(), horizontal.max(vertical).max(1)))
    }

    pub fn connect(&mut self, from: Id, to: Id, kind: LinkKind) -> Result<(), String> {
        let (item, sections) = self.link_cost(from, to, kind)?;
        if !self.inventory.take(item, sections) {
            return Err(format!(
                "Need {} more {}",
                sections - self.inventory.get(item),
                item.name()
            ));
        }
        self.links.push(Link {
            from,
            to,
            kind,
            sections,
            transfers: 0,
            last_item: None,
            last_tick: 0,
            cargo: Default::default(),
        });
        Ok(())
    }

    pub fn disconnect(&mut self, from: Id, to: Id, kind: LinkKind) -> Result<(), String> {
        let i = self
            .links
            .iter()
            .position(|l| l.from == from && l.to == to && l.kind == kind)
            .ok_or("Route no longer exists")?;
        self.remove_link(i);
        Ok(())
    }

    pub(super) fn remove_link(&mut self, i: usize) {
        let link = self.links.remove(i);
        self.inventory.add(link.kind.item(), link.sections);
        let mut recovered = Inventory::default();
        for c in link.cargo {
            recovered.put(c.item, 1, c.proof);
        }
        recovered.drain_to(&mut self.inventory, &mut self.progress);
    }

    fn accepts_cargo(&self, id: Id, item: Item, proof: Option<Proof>) -> bool {
        let s = &self.stations[&id];
        if s.paused || s.space(item) == 0 || item == Item::Water {
            return false;
        }
        match s.kind {
            Crate | Splitter | Merger => true,
            ResearchBench if item == Item::Coil => {
                self.progress.order_active
                    && self.progress.coils < ORDER_SIZE
                    && matches!(proof,Some(Proof::Receipt(n)) if !self.progress.receipts.contains(&n))
            }
            _ => s.accepts(item) || s.auto_recipe(item).is_some(),
        }
    }

    fn arrive(&mut self, index: usize) {
        let l = &mut self.links[index];
        let c = l.cargo.pop_front().unwrap();
        let s = self.stations.get_mut(&l.to).unwrap();
        s.last_in = l.from;
        match s.kind {
            Crate | Merger | Splitter => {
                s.output.put(c.item, 1, c.proof);
                s.activity();
            }
            ResearchBench if c.item == Item::Coil => {
                if let Some(Proof::Receipt(n)) = c.proof {
                    debug_assert!(
                        !self.progress.receipts.contains(&n) && self.progress.coils < ORDER_SIZE
                    );
                    self.progress.receipts.push(n);
                    self.progress.coils += 1;
                }
            }
            _ => {
                if !s.accepts(c.item) {
                    s.recipe = s.auto_recipe(c.item);
                }
                debug_assert!(s.accepts(c.item));
                if c.proof == Some(Proof::Mined) {
                    match c.item {
                        Item::RawCopper => self.progress.automatic_copper = true,
                        Item::RawIron => self.progress.automatic_iron = true,
                        _ => {}
                    }
                }
                let proof = if s.kind == Assembler
                    && matches!(c.item, Item::CopperWire | Item::SteelPlate)
                {
                    Some(Proof::Conveyed)
                } else {
                    c.proof
                };
                s.input.put(c.item, 1, proof);
            }
        }
    }

    fn send(&mut self, index: usize, item: Item) {
        let link = &mut self.links[index];
        let source = self.stations.get_mut(&link.from).unwrap();
        let proof = source.output.mark(item);
        assert!(source.output.take(item, 1));
        source.last_out = link.to;
        if matches!(source.kind, Splitter | Merger | Crate) {
            source.activity();
        }
        link.transfers += 1;
        link.last_item = Some(item);
        link.last_tick = self.ticks;
        link.cargo.push_back(Cargo {
            item,
            proof,
            dispatched: self.ticks,
            arrival: self.ticks + TRAVEL * u64::from(link.sections),
        });
    }

    /// Service arrivals first. A splitter and merger each keep a single staged
    /// item. Round-robin cursors survive saves and skip blocked branches.
    pub(super) fn belts(&mut self) {
        let mut incoming: BTreeMap<Id, Vec<usize>> = BTreeMap::new();
        for (i, l) in self.links.iter().enumerate() {
            if let Some(c) = l.cargo.front()
                && c.arrival <= self.ticks
                && self.accepts_cargo(l.to, c.item, c.proof)
            {
                incoming.entry(l.to).or_default().push(i);
            }
        }
        for (to, mut incoming) in incoming {
            let s = &self.stations[&to];
            if s.kind == Merger {
                incoming.sort_by_key(|&i| next_key(s.last_in, self.links[i].from));
            }
            for i in incoming {
                let c = self.links[i].cargo[0];
                if self.accepts_cargo(to, c.item, c.proof) {
                    self.arrive(i);
                }
            }
        }
        if !self.ticks.is_multiple_of(SPACING) {
            return;
        }
        let mut outgoing: BTreeMap<Id, Vec<usize>> = BTreeMap::new();
        for (i, l) in self.links.iter().enumerate() {
            if l.kind != LinkKind::Belt
                || l.cargo.len() as u64 >= (TRAVEL * u64::from(l.sections)).div_ceil(SPACING)
            {
                continue;
            }
            let src = &self.stations[&l.from];
            if !src.paused && !src.output.is_empty() {
                outgoing.entry(l.from).or_default().push(i);
            }
        }
        for (from, mut outgoing) in outgoing {
            let s = &self.stations[&from];
            if s.kind == Splitter {
                outgoing.sort_by_key(|&i| next_key(s.last_out, self.links[i].to));
            }
            for i in outgoing {
                let dest = self.links[i].to;
                let stock = &self.stations[&from].output;
                // A junction can release its staged unit during this same tick.
                // The incoming belt owns the next unit until the slot reopens.
                let dst = &self.stations[&dest];
                let junction = matches!(dst.kind, Merger | Splitter) && !dst.paused;
                let item = stock
                    .iter()
                    .find(|&(item, _)| {
                        (junction && item != Item::Water)
                            || self.accepts_cargo(dest, item, stock.mark(item))
                    })
                    .map(|(item, _)| item);
                if let Some(item) = item {
                    self.send(i, item);
                    break;
                }
            }
        }
    }
}

impl Station {
    /// On an empty single-feed machine, the arriving material can select a
    /// compatible process. Never change a committed job or multi-input bill.
    fn auto_recipe(&self, item: Item) -> Option<Recipe> {
        if !matches!(self.kind, Hearth | Wiremill | Crusher)
            || self.work > 0
            || self
                .recipe?
                .inputs()
                .iter()
                .any(|&(i, _)| self.input.get(i) > 0)
        {
            return None;
        }
        self.kind
            .recipes()
            .iter()
            .copied()
            .find(|r| r.inputs()[0].0 == item)
    }
}

pub(super) fn next_key(cursor: Id, id: Id) -> (bool, Id) {
    (id <= cursor, id)
}
