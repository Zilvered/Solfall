//! A playable reference workshop for the private test. All stations, routes,
//! inventories and ore claims go through the ordinary placement and transfer APIs.
use super::{Field, Player};
use crate::{
    install::{Area, BeltEnd, BeltRequest, Installations, blocks_spawn},
    valley::{self, ResourceKind, Valley},
};
use bevy::prelude::*;
use solfall_sim::{HZ, Id, Item, LinkKind, Recipe, StationKind, StationKind::*, Study};

struct Yard {
    works: Installations,
    valley: Valley,
}

fn area(feet: Vec3) -> Area<'static> {
    Area {
        feet,
        ground: &|p| valley::height(p.x, p.z),
        blocked: &blocks_spawn,
    }
}

impl Yard {
    fn place(&mut self, kind: StationKind, x: i32, z: i32, turns: u8) -> Result<Id, String> {
        let (x, z) = (x as f32, z as f32);
        let base = Vec3::new(x, valley::height(x, z), z);
        for &(item, n) in kind.cost() {
            self.works.factory.inventory.add(item, n);
        }
        self.works
            .place(
                &mut self.valley,
                area(base + Vec3::Z * 3.),
                kind,
                base,
                turns,
            )
            .map_err(|e| format!("{} at {x}, {z} · {e}", kind.name()))
    }
    fn link(&mut self, from: Id, to: Id, kind: LinkKind) -> Result<(), String> {
        let (item, n) = self.works.factory.link_cost(from, to, kind)?;
        self.works.factory.inventory.add(item, n);
        let end = self.works.pose(to).ok_or("Missing destination")?.0;
        let start = self.works.pose(from).ok_or("Missing source")?.0;
        self.works
            .connect(
                &self.valley,
                area(end + (end - start).normalize() * 3.),
                from,
                to,
                kind,
            )
            .map_err(|e| format!("{} #{from} to #{to} · {e}", kind.name()))
    }
    fn stock(&mut self, id: Id, item: Item, count: u32) -> Result<(), String> {
        self.works.factory.inventory.add(item, count);
        self.works.factory.insert(id, item, count)
    }
    fn steam(&mut self, shore: i32, x: i32, z: i32) -> Result<Id, String> {
        let intake = self.place(Intake, shore, z, 0)?;
        let boiler = self.place(Boiler, x, z, 0)?;
        self.link(intake, boiler, LinkKind::Water)?;
        self.stock(boiler, Item::Coal, 48)?;
        Ok(boiler)
    }

    // Two parallel lines on the real copper and iron seams. The assemblers
    // draw wire and wind coils. Only a real delivery counts at the lab.
    fn coils(&mut self) -> Result<(), String> {
        use LinkKind::*;
        let fiber = *self
            .valley
            .nearest(ResourceKind::Fiber, Vec3::new(3., 0., -7.))
            .ok_or("No river approach")?;
        self.valley.harvest(fiber.id, fiber.capacity, 0);
        let boiler = self.place(Boiler, 0, -8, 0)?;
        let intake = self.place(Intake, 16, 0, 0)?;
        self.link(intake, boiler, Water)?;
        self.stock(boiler, Item::Coal, 48)?;
        let west = self.place(Turbine, -8, -10, 0)?;
        let east = self.place(Turbine, 6, -10, 0)?;
        let cu = self.place(Drill, -8, -14, 0)?;
        let copper = self.place(ElectricFurnace, -12, -12, 0)?;
        let wire = self.place(Assembler, -12, -6, 0)?;
        let fe = self.place(Drill, 6, -14, 0)?;
        let iron = self.place(ElectricFurnace, 10, -12, 0)?;
        let steel = self.place(ElectricFurnace, 4, -2, 0)?;
        let corner = self.place(BeltPost, 2, -6, 0)?;
        let press = self.place(Bender, 2, -12, 0)?;
        let coils = self.place(Assembler, -4, -14, 0)?;
        let lab = self.place(ResearchBench, -4, -18, 0)?;
        let pump = self.place(Intake, 14, -8, 0)?;
        let second = self.place(Boiler, 8, -6, 0)?;
        self.link(pump, second, Water)?;
        self.stock(second, Item::Coal, 48)?;
        self.link(boiler, west, Steam)?;
        self.link(second, east, Steam)?;
        for id in [cu, copper, wire, coils] {
            self.link(west, id, Power)?;
        }
        for id in [fe, iron, steel, press] {
            self.link(east, id, Power)?;
        }
        let f = &mut self.works.factory;
        f.select(wire, Recipe::CopperWire)?;
        f.select(iron, Recipe::Iron)?;
        f.select(steel, Recipe::Steel)?;
        self.stock(steel, Item::Charcoal, 48)?;
        for (from, to) in [
            (cu, copper),
            (copper, wire),
            (fe, iron),
            (wire, coils),
            (steel, corner),
            (corner, press),
            (press, coils),
            (coils, lab),
        ] {
            self.link(from, to, Belt)?;
        }
        // Rise above the second water pipe without blocking the iron line.
        let (item, count) = self.works.factory.link_cost(iron, steel, Belt)?;
        self.works.factory.inventory.add(item, count);
        self.works.lay_belt(
            &mut self.valley,
            area(Vec3::ZERO),
            BeltRequest {
                anchor: Some(iron),
                end: BeltEnd::Station(steel),
                reverse: false,
                arch: true,
            },
        )?;
        self.works.factory.start_order(lab)
    }

    fn handling(&mut self) -> Result<Id, String> {
        use LinkKind::*;
        let source = self.place(IndustrialCrate, -24, 12, 1)?;
        let splitter = self.place(Splitter, -20, 12, 0)?;
        let merger = self.place(Merger, -10, 12, 0)?;
        self.link(source, splitter, Belt)?;
        for z in [8, 16] {
            let a = self.place(BeltPost, -20, z, 0)?;
            let b = self.place(BeltPost, -10, z, 0)?;
            self.link(splitter, a, Belt)?;
            self.link(a, b, Belt)?;
            self.link(b, merger, Belt)?;
        }
        let boiler = self.steam(18, 0, 20)?;
        let turbine = self.place(Turbine, 0, 12, 0)?;
        let press = self.place(Bender, -6, 12, 1)?;
        let out = self.place(IndustrialCrate, -6, 16, 0)?;
        self.link(boiler, turbine, Steam)?;
        self.link(turbine, press, Power)?;
        self.link(merger, press, Belt)?;
        self.link(press, out, Belt)?;
        Ok(source)
    }
}

pub(super) fn build() -> Result<(Field, Valley, Player), String> {
    use Item::*;
    let mut yard = Yard {
        works: default(),
        valley: Valley::new(0),
    };
    let progress = &mut yard.works.factory.progress;
    progress.studies.extend(Study::ALL);
    progress.copper_trial = true;
    // Material Handling requires an earlier powered plate, even for a stocked workshop.
    progress.electric_plates = 1;
    // Face the tool racks and furnace doors into the central aisle.
    yard.place(Workbench, -4, 0, 2)?;
    yard.place(MechanicalBench, -8, 0, 2)?;
    yard.place(EngineeringBench, -12, 0, 2)?;
    let chest = yard.place(Crate, -16, 0, 2)?;
    for item in [
        RawCopper, RawIron, RawTin, Copper, Iron, Steel, Coal, Charcoal, Bronze, SteelPlate,
        CopperWire, TinWire,
    ] {
        yard.stock(chest, item, 64)?;
    }
    let hearth = yard.place(Hearth, -6, 4, 0)?;
    let forge = yard.place(FirebrickFurnace, -10, 4, 0)?;
    let mut tools = Vec::new();
    for (kind, z, shore, item) in [
        (Crusher, 6, 16, RawCopper),
        (ForgeHammer, 10, 16, Steel),
        (Wiremill, 14, 18, Copper),
    ] {
        let boiler = yard.steam(shore, 12, z)?;
        let tool = yard.place(kind, 8, z, 3)?;
        yard.link(boiler, tool, LinkKind::Steam)?;
        tools.push((tool, item));
    }
    let source = yard.handling()?;
    yard.coils()?;
    // Warm up with real fluid and power flow. The two drills should have
    // met the first order milestone when the visitor arrives.
    for _ in 0..HZ * 600 {
        yard.works.tick(&mut yard.valley);
        if yard.works.factory.progress.coils == 1 {
            break;
        }
    }
    if yard.works.factory.progress.coils != 1 {
        return Err("The example coil line stalled".into());
    }
    yard.stock(source, Steel, 240)?;
    for (station, input) in tools {
        yard.stock(station, input, 64)?;
    }
    yard.works.factory.select(hearth, Recipe::SmeltCrushed)?;
    yard.stock(hearth, CrushedCopper, 64)?;
    yard.stock(hearth, Coal, 8)?;
    yard.stock(forge, Iron, 64)?;
    yard.stock(forge, Charcoal, 64)?;
    for _ in 0..HZ * 34 {
        yard.works.tick(&mut yard.valley);
    }
    let mut field = Field {
        machine_tour: true,
        works: yard.works,
        ..default()
    };
    let kit = &mut field.works.factory.inventory;
    for (item, n) in [
        (IronPick, 1),
        (IronAxe, 1),
        (IronShovel, 1),
        (Pail, 1),
        (Wood, 24),
        (Fiber, 12),
        (Stone, 24),
        (RawCopper, 12),
        (RawIron, 12),
        (RawTin, 12),
        (Coal, 16),
        (Iron, 16),
        (Steel, 16),
        (SteelPlate, 24),
        (SteelRod, 12),
        (Bronze, 16),
        (Copper, 16),
        (CopperWire, 20),
        (TinWire, 12),
        (Resin, 16),
        (Plank, 12),
        (Paper, 8),
        (Graphite, 12),
        (Board, 4),
        (Resistor, 8),
        (DrillHead, 2),
        (TinCable, 24),
        (Pipe, 24),
        (Belt, 32),
    ] {
        kit.add(item, n);
    }
    let layout = &mut field.pack.layout;
    layout.reconcile(kit);
    for (slot, item) in [IronPick, IronAxe, IronShovel, Pail]
        .into_iter()
        .enumerate()
    {
        layout.replace(super::pack::layout::BAR + slot, item);
    }
    let mut player = Player::in_valley();
    player.motion.feet = Vec3::new(-1., 0., 2.);
    player.prior = player.motion.feet;
    player.yaw = 0.99;
    player.pitch = -0.18;
    Ok((field, yard.valley, player))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shift::pack::layout::BAR;
    use solfall_sim::ORDER_SIZE;

    #[test]
    fn complete_workshop() {
        let (field, mut valley, player) = build().expect("Valid machine tour");
        assert!(field.machine_tour);
        let works = &field.works;
        assert!(
            works
                .validate(&mut valley, area(player.motion.feet))
                .unwrap()
                .is_empty()
        );
        let f = &works.factory;
        assert_eq!(f.stations.len(), 43);
        assert_eq!(f.links.len(), 39);
        for &kind in StationKind::ALL {
            assert!(f.stations.values().any(|s| s.kind == kind), "{kind:?}");
        }
        for &kind in LinkKind::ALL {
            assert!(f.links.iter().any(|link| link.kind == kind), "{kind:?}");
        }
        for link in &f.links {
            assert!(link.transfers > 0, "Idle connection {link:?}");
        }
        for s in f.stations.values() {
            if s.recipe.is_some() || s.kind == Drill {
                assert!(s.produced > 0, "No output at {:?} #{}", s.kind, s.id);
            }
        }
        for (i, item) in [Item::IronPick, Item::IronAxe, Item::IronShovel, Item::Pail]
            .into_iter()
            .enumerate()
        {
            assert_eq!(field.pack.layout.stock(BAR + i), Some(item));
        }
    }

    #[test]
    fn both_industrial_lines_run_without_player_intervention() {
        let (mut field, mut valley, _) = build().unwrap();
        let works = &mut field.works;
        let f = &works.factory;
        let lab = f
            .stations
            .values()
            .find(|s| s.kind == ResearchBench)
            .unwrap()
            .id;
        let destination = f
            .stations
            .values()
            .find(|s| s.kind == IndustrialCrate && s.output.get(Item::SteelPlate) > 0)
            .unwrap();
        let (id, plates) = (destination.id, destination.output.get(Item::SteelPlate));
        assert!((1..ORDER_SIZE).contains(&f.progress.coils));
        let inventory = f.inventory.clone();
        for _ in 0..HZ * 300 {
            works.tick(&mut valley);
        }
        let f = &mut works.factory;
        assert!(f.stations[&id].output.get(Item::SteelPlate) > plates);
        assert_eq!(f.progress.coils, ORDER_SIZE);
        assert!(f.progress.ready_to_read() && !f.progress.complete);
        f.read_trace(lab).unwrap();
        assert!(f.progress.complete);
        assert_eq!(f.inventory, inventory);
    }
}
