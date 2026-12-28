//! Late workshops on all three River Valley layouts. The walkthrough owns
//! research and crafting. Here both drills must claim and deplete real seams.
use super::*;
use solfall_sim::{LinkKind::*, Recipe};

fn workshop(layout: u8, split: bool) -> Installations {
    use Item::*;
    let mut works = rig();
    // Keep the earned studies and first plate prerequisite. This kit pays
    // for every machine, the hearth retrofit, all links and both fuels.
    let pack = &mut works.factory.inventory;
    *pack = Default::default();
    let (belts, cables) = [(38, 30), (38, 33), (42, 32)][usize::from(layout)];

    for (item, count) in [
        (Wood, 4),
        (Stone, 8),
        (Coal, 12),
        (Plank, 6),
        (Paper, 1),
        (Charcoal, 7),
        (Bronze, 4),
        (Pipe, 15),
        (Firebrick, 24),
        (SteelPlate, 22),
        (TinCable, cables),
        (Circuit, 14),
        (Motor, 14),
        (Piston, 3),
        (Hull, 8),
        (Rotor, 2),
        (Belt, belts),
        (DrillHead, 2),
        (Casing, 1),
        (Valve, 1),
    ] {
        pack.add(item, count);
    }
    if split {
        for &(item, count) in Boiler.cost().iter().chain(Intake.cost()) {
            pack.add(item, count);
        }
        // Replace three steam sections by three water and two steam sections.
        pack.add(Pipe, 2);
        pack.add(Coal, 12);
    }
    works
}

fn terrace(feet: Vec3) -> Area<'static> {
    Area {
        blocked: &blocks_spawn,
        ..area(feet)
    }
}

fn step(works: &mut Installations, valley: &mut Valley) {
    works.tick(valley);
    let tick = works.factory.ticks;
    if tick.is_multiple_of(u64::from(HZ)) {
        valley.regrow(tick / u64::from(HZ), |point| works.covers(point));
    }
}

fn reload(layout: u8, works: &Installations, valley: &Valley) -> (Installations, Valley) {
    let save = serde_json::to_vec(&(works, valley.state())).unwrap();
    let (copy, state): (Installations, _) = serde_json::from_slice(&save).unwrap();
    let mut restored = Valley::restore(layout, state).unwrap();
    let recovered = copy
        .validate(&mut restored, terrace(valley::SPAWN))
        .unwrap();
    assert!(recovered.is_empty(), "Lost connections: {recovered:?}");
    assert_eq!(copy, *works);
    (copy, restored)
}

// Inputs stay in a station until its job completes. Account for unfinished
// stock in both trays and on moving belts, even after the order fills.
fn check_materials(i: &Installations, v: &Valley, cu: Id, fe: Id) {
    use Item::*;
    let f = &i.factory;
    let on_line = |item| {
        let in_stations = f
            .stations
            .values()
            .map(|s| s.input.get(item) + s.output.get(item))
            .sum::<u32>();
        let moving = f
            .links
            .iter()
            .flat_map(|l| &l.cargo)
            .filter(|c| c.item == item)
            .count() as u32;
        in_stations + moving
    };
    let mined = |drill| {
        let seam = i.deposits[&drill];
        let taken = v.node(seam).unwrap().capacity - v.remaining(seam);
        assert_eq!(u64::from(taken), f.stations[&drill].produced);
        taken
    };
    let coils = f.progress.coils + on_line(Coil);
    // One ore gives two wires, or one plate on the iron line.
    assert_eq!(
        2 * mined(cu),
        2 * (on_line(RawCopper) + on_line(Copper)) + on_line(CopperWire) + 4 * coils
    );
    assert_eq!(
        mined(fe),
        on_line(RawIron) + on_line(Iron) + on_line(Steel) + on_line(SteelPlate) + coils
    );
}

fn run(layout: u8, split: bool) {
    let mut v = Valley::new(layout);
    let mut i = workshop(layout, split);
    let aisle = |x: f32| terrace(if x > 0. { p(4., -8.) } else { p(-6., -8.) });
    let seam = |kind| {
        let pos = v.nearest(kind, valley::SPAWN).unwrap().position;
        (pos.x, pos.z)
    };
    let cu_site = seam(ResourceKind::Copper);
    let fe_site = seam(ResourceKind::Iron);
    // Valley 2 has iron to the west. Turn the lines around so their
    // products still converge on the same coil assembler.
    let swapped = cu_site.0 > fe_site.0;
    let west_sites = [(-12., -12.), (-12., -6.)];
    // Leave room for the eastern belt to rise over the second water feed.
    let east_sites = [(10., if split { -12. } else { -10. }), (4., -2.)];
    let [[cu_furnace, wire_site], [fe_furnace, steel_site]] = if swapped {
        [east_sites, west_sites]
    } else {
        [west_sites, east_sites]
    };
    let (press_site, coil_site, lab_site) = match layout {
        0 => ((2., -12.), (-4., -14.), (-4., -18.)),
        1 => ((-2., -14.), (2., -12.), (0., -12.)),
        _ => ((2., -12.), (-2., -14.), (-2., -18.)),
    };
    // Only the hand-gathered obstructions may be left in the pack.
    let mut gathered = solfall_sim::Inventory::default();
    if layout == 2 {
        let wood = *v.nearest(ResourceKind::Wood, p(3., -3.)).unwrap();
        let count = v.harvest(wood.id, wood.capacity, 0);
        i.factory.inventory.add(Item::Wood, count);
        gathered.add(Item::Wood, count);
    }
    let mut build = |kind, (x, z)| {
        let base = p(x, z);
        let site = if kind == Intake {
            terrace(p(12., -2.))
        } else {
            aisle(x)
        };
        i.place(&mut v, site, kind, base, 0)
            .unwrap_or_else(|e| panic!("{kind:?} at {base}: {e}"))
    };
    build(Workbench, (-4., 0.));
    let boiler = build(Hearth, (0., -8.));
    let intake = build(Intake, (16., 0.));
    let west = build(Turbine, (-8., -10.));
    let east = build(Turbine, (6., -10.));
    let cu = build(Drill, cu_site);
    let copper = build(ElectricFurnace, cu_furnace);
    let wire = build(Assembler, wire_site);
    let fe = build(Drill, fe_site);
    let iron = build(ElectricFurnace, fe_furnace);
    let steel = build(ElectricFurnace, steel_site);
    let corner = build(BeltPost, (2., -6.));
    let press = build(Bender, press_site);
    let coils = build(Assembler, coil_site);
    let lab = build(ResearchBench, lab_site);
    // In Valley 3 the usual lab bay holds copper. Keep its belt
    // outside the turbine supports with a turn at the north post.
    let north = (layout == 2).then(|| build(BeltPost, (-10., -18.)));
    let secondary = split.then(|| (build(Intake, (14., -8.)), build(Boiler, (8., -6.))));
    i.upgrade(&v, aisle(0.), boiler, Boiler).unwrap();
    i.factory.select(wire, Recipe::CopperWire).unwrap();
    i.factory.select(iron, Recipe::Iron).unwrap();
    i.factory.select(steel, Recipe::Steel).unwrap();

    let fiber = *v.nearest(ResourceKind::Fiber, p(3., -7.)).unwrap();
    let why = i
        .quote_link(&v, aisle(0.), intake, boiler, Water)
        .unwrap_err();
    assert!(why.contains("Fiber"), "{why}");
    let count = v.harvest(fiber.id, fiber.capacity, 0);
    i.factory.inventory.add(Item::Fiber, count);
    gathered.add(Item::Fiber, count);

    let east_furnace = if swapped { copper } else { iron };
    let mut link = |from, to, kind| {
        let end = i.pose(to).unwrap().0;
        let result = if kind == Belt {
            let request = BeltRequest {
                anchor: Some(from),
                end: BeltEnd::Station(to),
                reverse: false,
                arch: split && from == east_furnace,
            };
            i.lay_belt(&mut v, aisle(end.x), request).map(|_| ())
        } else {
            i.connect(&v, aisle(end.x), from, to, kind)
        };
        result.unwrap_or_else(|e| panic!("{kind:?} {:?} -> {end}: {e}", i.pose(from)));
    };
    link(intake, boiler, Water);
    link(boiler, west, Steam);
    if let Some((pump, second)) = secondary {
        link(pump, second, Water);
        link(second, east, Steam);
    } else {
        link(boiler, east, Steam);
    }
    let (cu_bank, fe_bank) = if swapped { (east, west) } else { (west, east) };
    for id in [cu, copper, wire, coils] {
        link(cu_bank, id, Power);
    }
    for id in [fe, iron, steel, press] {
        link(fe_bank, id, Power);
    }
    if let Some(post) = north {
        link(cu, post, Belt);
    }
    link(north.unwrap_or(cu), copper, Belt);
    link(copper, wire, Belt);
    link(fe, iron, Belt);
    link(iron, steel, Belt);
    if swapped {
        link(wire, corner, Belt);
        link(corner, coils, Belt);
        link(steel, press, Belt);
    } else {
        link(wire, coils, Belt);
        link(steel, corner, Belt);
        link(corner, press, Belt);
    }
    link(press, coils, Belt);
    link(coils, lab, Belt);

    i.factory.insert(steel, Item::Charcoal, 6).unwrap();
    i.factory.insert(boiler, Item::Coal, 12).unwrap();
    if let Some((_, other)) = secondary {
        i.factory.insert(other, Item::Coal, 12).unwrap();
    }
    assert_eq!(i.factory.inventory, gathered);
    i.factory.start_order(lab).unwrap();
    // A shared boiler serves one electrical load at a time. Two
    // independent banks should actually power both turbines together.
    let mut simultaneous = false;
    for _ in 0..1200 * HZ {
        step(&mut i, &mut v);
        simultaneous |= i.factory.stations[&west].running && i.factory.stations[&east].running;
        if i.factory.progress.coils == 5 {
            break;
        }
    }

    assert_eq!(simultaneous, split);
    assert_eq!(i.factory.progress.coils, 5);
    assert_eq!(v.remaining(fiber.id), 0);
    assert_eq!(i.factory.inventory, gathered);
    check_materials(&i, &v, cu, fe);
    assert!(i.factory.read_trace(lab).is_err());
    let (mut copy, mut restored) = reload(layout, &i, &v);
    for _ in 0..180 * HZ {
        step(&mut i, &mut v);
        step(&mut copy, &mut restored);
        if i.factory.progress.ready_to_read() {
            break;
        }
    }
    assert_eq!(copy, i);
    assert_eq!(restored.state(), v.state());
    assert_eq!(i.factory.inventory, gathered);
    assert!(i.factory.links.iter().all(|link| link.transfers > 0));

    check_materials(&copy, &restored, cu, fe);
    assert_eq!(copy.factory.progress.electric_plates, 7);
    assert_eq!(copy.factory.progress.receipts.len(), 6);
    assert!(!copy.factory.progress.complete);
    copy.factory.read_trace(lab).unwrap();
    let (finished, _) = reload(layout, &copy, &restored);
    assert!(finished.factory.progress.complete);
    assert_eq!(finished.factory.progress.readings, 1);
    assert_eq!(finished.factory.inventory, gathered);
}

#[test]
fn river_valley_two_lines_resume_at_five_coils() {
    run(0, false);
}

#[test]
fn river_valley_independent_boilers() {
    run(0, true);
}

#[test]
fn valley_two_shared() {
    run(1, false);
}

#[test]
fn valley_two_independent_boilers() {
    run(1, true);
}

#[test]
fn valley_three_shared() {
    run(2, false);
}

#[test]
fn valley_three_independent_boilers() {
    run(2, true);
}
