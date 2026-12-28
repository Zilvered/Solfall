//! A playable walkthrough with bounded harvests. Only resources available from
//! the terrain are introduced. All tools, samples, components and proof are earned.
use Item::*;
use LinkKind::{Power, Steam};
use Recipe as R;
use StationKind as K;
use Study::*;
use solfall_sim::*;

fn advance(f: &mut Factory, seconds: u32) {
    for _ in 0..seconds * HZ {
        f.tick();
    }
}

fn restore(f: &Factory) -> Factory {
    let json = serde_json::to_string(f).unwrap();
    let loaded: Factory = serde_json::from_str(&json).unwrap();
    loaded.validate().unwrap();
    assert_eq!(f, &loaded);
    loaded
}

fn gather(f: &mut Factory, bill: &[(Item, u32)]) {
    for &(item, n) in bill {
        assert!(matches!(
            item,
            Wood | Fiber
                | Resin
                | Stone
                | Clay
                | Sand
                | Coal
                | RawCopper
                | RawTin
                | RawIron
                | Water
        ));
        if matches!(item, RawCopper | RawTin | RawIron | Coal) {
            assert_eq!(f.inventory.get(Pick), 1);
        }
        if item == Water {
            assert_eq!(f.inventory.get(Pail), 1);
        }
        f.inventory.add(item, n);
    }
}

fn install(f: &mut Factory, kind: StationKind, x: i32, z: i32) -> Id {
    f.place(kind, Tile::new(x, 0, z))
        .unwrap_or_else(|e| panic!("{}: {e}", kind.name()))
}

fn make(f: &mut Factory, r: Recipe, n: u32) {
    let (item, count) = r.output();
    let before = f.inventory.get(item);
    f.craft(r, n)
        .unwrap_or_else(|e| panic!("{}: {e}", r.name()));
    assert_eq!(before + n * count, f.inventory.get(item));
}

fn run(f: &mut Factory, id: Id, r: Recipe, mut n: u32) {
    f.select(id, r).unwrap();
    let (item, count) = r.output();
    while n > 0 {
        let batches = n.min(BUFFER / count);
        for &(i, x) in r.inputs() {
            f.insert(id, i, x * batches).unwrap();
        }
        advance(f, batches * r.seconds());
        assert_eq!(
            f.stations[&id].output.get(item),
            batches * count,
            "{} failed: {}",
            r.name(),
            f.status(id)
        );
        f.collect(id).unwrap();
        n -= batches;
    }
}

fn research(f: &mut Factory, bench: Id, study: Study) {
    for &(i, n) in study.cost() {
        f.insert(bench, i, n).unwrap();
    }
    f.study(bench, study).unwrap();
    assert!(f.study(bench, study).is_err());
    advance(f, 3);
    *f = restore(f);
    assert!(!f.progress.researched(study));
    advance(f, study.seconds() - 3);
    assert!(f.progress.researched(study));
    assert!(f.study(bench, study).is_err());
}

fn walkthrough() -> Factory {
    let mut f = Factory::default();
    assert!(f.inventory.is_empty());
    assert!(f.stations.is_empty());
    assert!(f.craft(R::Pick, 1).is_err());

    gather(&mut f, &[(Wood, 4)]);
    install(&mut f, K::Workbench, -4, 2);
    assert!(f.inventory.is_empty());
    gather(&mut f, &[(Wood, 4), (Fiber, 2), (Stone, 21)]);
    make(&mut f, R::Pick, 1);
    make(&mut f, R::Hammer, 1);
    // One raw ore stays in the bag and all six coal are accounted for.
    let boiler = install(&mut f, K::Hearth, 0, 0);
    let cu = install(&mut f, K::Hearth, 2, 1);
    gather(
        &mut f,
        &[(RawCopper, 13), (RawTin, 4), (RawIron, 3), (Coal, 6)],
    );
    f.insert(boiler, Coal, 2).unwrap();
    f.insert(cu, Coal, 3).unwrap();
    run(&mut f, boiler, R::Copper, 12);
    run(&mut f, boiler, R::Tin, 4);
    run(&mut f, cu, R::Iron, 3);
    make(&mut f, R::BronzeBlend, 4);
    run(&mut f, cu, R::Bronze, 16);
    assert_eq!(f.progress.bronze, 16);
    assert!(f.upgrade(boiler, K::Boiler).is_err());
    assert!(f.can_craft(R::Casing, 1).is_err());
    assert!(f.can_craft(R::Pipe, 1).is_err());
    gather(&mut f, &[(Wood, 1), (Stone, 2)]);
    make(&mut f, R::Plank, 1);
    install(&mut f, K::MechanicalBench, -4, 3);
    make(&mut f, R::Casing, 2);
    make(&mut f, R::Gear, 2);
    make(&mut f, R::Valve, 1);
    f.upgrade(boiler, K::Boiler).unwrap();
    let crusher = install(&mut f, K::Crusher, 1, 0);
    make(&mut f, R::Pail, 1);
    make(&mut f, R::Pipe, 1);
    f.connect(boiler, crusher, Steam).unwrap();
    gather(&mut f, &[(Water, 4)]);
    f.auto_feed(boiler).unwrap();
    assert_eq!(f.inventory.get(Coal), 0);
    assert_eq!(f.inventory.get(RawCopper), 1);
    f.auto_feed(crusher).unwrap();
    advance(&mut f, 119);
    assert!(!f.stations[&boiler].hot());
    f = restore(&f);
    advance(&mut f, 11);
    assert_eq!(f.stations[&boiler].steam_units(), 12.0);
    f.collect(crusher).unwrap();
    assert_eq!(f.inventory.get(CrushedCopper), 2);
    run(&mut f, cu, R::SmeltCrushed, 1);
    assert!(!f.progress.copper_trial);
    f = restore(&f);
    run(&mut f, cu, R::SmeltCrushed, 1);
    assert!(f.progress.copper_trial);
    assert_eq!(f.inventory.get(Copper), 2);
    assert_eq!(f.stations[&cu].smelts_left(), 3);

    // Pay for both drills, every sample, all links and the first shift.
    gather(
        &mut f,
        &[
            (Wood, 124),
            (RawCopper, 97),
            (RawIron, 103),
            (RawTin, 43),
            (Clay, 51),
            (Sand, 2),
            (Stone, 16),
            (Coal, 104),
            (Resin, 86),
        ],
    );
    make(&mut f, R::Paper, 9);
    make(&mut f, R::Plank, 11);
    run(&mut f, cu, R::Charcoal, 1);
    let lab = install(&mut f, K::ResearchBench, 1, 4);
    assert!(f.can_study(lab, MaterialHandling).is_err());
    f.insert(boiler, Coal, 12).unwrap();
    f.insert(cu, Coal, 55).unwrap();
    run(&mut f, cu, R::Copper, 97);
    run(&mut f, cu, R::Tin, 43);
    run(&mut f, cu, R::Iron, 103);
    make(&mut f, R::BronzeBlend, 10);
    run(&mut f, cu, R::Bronze, 40);
    make(&mut f, R::Pipe, 1);
    run(&mut f, crusher, R::CoalDust, 16);
    make(&mut f, R::RedSample, 8);
    research(&mut f, lab, BasicMechanics);
    let intake = install(&mut f, K::Intake, 0, -1);
    f.connect(intake, boiler, LinkKind::Water).unwrap();
    let hammer = install(&mut f, K::ForgeHammer, -1, 0);
    f.connect(boiler, hammer, Steam).unwrap();
    for study in [PrimitiveMetallurgy, Metalworking, ElectricalTheory] {
        research(&mut f, lab, study);
    }
    run(&mut f, cu, R::Charcoal, 102);
    run(&mut f, cu, R::Glass, 2);
    run(&mut f, cu, R::Firebrick, 51);
    let furnace = install(&mut f, K::FirebrickFurnace, -1, 1);
    let mill = install(&mut f, K::Wiremill, 2, 2);
    f.connect(boiler, mill, Steam).unwrap();
    run(&mut f, furnace, R::Steel, 96);
    run(&mut f, hammer, R::SteelPlate, 74);
    run(&mut f, hammer, R::SteelRod, 21);
    run(&mut f, mill, R::CopperWire, 67);
    run(&mut f, mill, R::TinWire, 33);
    assert!(f.can_craft(R::Graphite, 1).is_err());
    install(&mut f, K::EngineeringBench, -4, 4);
    for (r, n) in [
        (R::TinCable, 65),
        (R::Graphite, 21),
        (R::MagneticRod, 12),
        (R::Motor, 12),
        (R::Resistor, 8),
        (R::Board, 16),
        (R::Circuit, 16),
        (R::Piston, 3),
        (R::Hull, 7),
        (R::Rotor, 1),
    ] {
        make(&mut f, r, n);
    }
    let turbine = install(&mut f, K::Turbine, 0, 1);
    let press = install(&mut f, K::Bender, -1, 2);
    f.connect(boiler, turbine, Steam).unwrap();
    f.connect(turbine, press, Power).unwrap();
    assert!(
        f.can_study(lab, MaterialHandling)
            .unwrap_err()
            .contains("electric plate")
    );
    f.insert(press, Steel, 1).unwrap();
    advance(&mut f, 5);
    assert_eq!(f.stations[&press].fraction(), 0.5);
    f.disconnect(turbine, press, Power).unwrap();
    let spent = f.stations[&boiler].steam_units();
    f = restore(&f);
    advance(&mut f, 60);
    assert_eq!(f.stations[&boiler].steam_units(), spent);
    assert_eq!(f.stations[&press].fraction(), 0.5);
    assert!(f.status(press).contains("cable"));
    f.connect(turbine, press, Power).unwrap();
    advance(&mut f, 5);
    f.collect(press).unwrap();
    assert_eq!(f.progress.electric_plates, 1);
    assert_eq!(f.stations[&press].power_used, 6400);
    make(&mut f, R::GlassPane, 2);
    make(&mut f, R::CopperCable, 3);
    make(&mut f, R::GreenSample, 3);
    for study in [MaterialHandling, AutomatedAssembly, PoweredExtraction] {
        research(&mut f, lab, study);
    }
    assert_eq!(f.progress.studies.len(), 7);
    assert_eq!(f.inventory.get(RedSample) + f.inventory.get(GreenSample), 0);

    make(&mut f, R::Belt, 2);
    make(&mut f, R::DrillHead, 2);
    let drill_cu = install(&mut f, K::Drill, 2, 0);
    let drill_fe = install(&mut f, K::Drill, -2, 0);
    // Neither the old hearth nor the steam mill can receive mined ore.
    // Use two electric smelting lanes and a second assembler for wire.
    let copper = install(&mut f, K::ElectricFurnace, 3, 0);
    let wires = install(&mut f, K::Assembler, 3, 3);
    let iron = install(&mut f, K::ElectricFurnace, -2, 1);
    let steel = install(&mut f, K::ElectricFurnace, -2, 2);
    let assembler = install(&mut f, K::Assembler, 1, 3);
    f.select(iron, R::Iron).unwrap();
    f.select(steel, R::Steel).unwrap();
    f.select(wires, R::CopperWire).unwrap();
    f.insert(steel, Charcoal, 6).unwrap();
    f.set_deposit(drill_cu, RawCopper, 12).unwrap();
    f.set_deposit(drill_fe, RawIron, 6).unwrap();
    for id in [drill_cu, drill_fe, assembler, copper, iron, steel, wires] {
        f.connect(turbine, id, Power).unwrap();
    }
    assert!(f.connect(drill_cu, cu, LinkKind::Belt).is_err());
    assert!(f.connect(mill, assembler, LinkKind::Belt).is_err());
    for (a, b) in [
        (drill_cu, copper),
        (copper, wires),
        (wires, assembler),
        (drill_fe, iron),
        (iron, steel),
        (steel, press),
        (press, assembler),
        (assembler, lab),
    ] {
        f.connect(a, b, LinkKind::Belt).unwrap();
    }
    f.start_order(lab).unwrap();
    assert!(f.read_trace(lab).is_err());
    assert_eq!(f.inventory.get(Coal), 0);
    f
}

#[test]
fn empty_hands_to_solar_reading_on_one_shared_boiler() {
    let mut f = walkthrough();
    let boiler = f.station_at(Tile::default()).unwrap();
    let start = f.stations[&boiler].steam_units();
    for _ in 0..(600 * HZ) {
        f.tick();
        if f.progress.coils == 5 {
            break;
        }
    }
    assert_eq!(f.progress.coils, 5);
    let mut restored = restore(&f);
    advance(&mut f, 180);
    advance(&mut restored, 180);
    assert_eq!(f, restored);
    assert_eq!(f.stations[&boiler].steam_units() - start, 948.0);
    assert!(f.progress.ready_to_read());
    let lab = f.station_at(Tile::new(1, 0, 4)).unwrap();
    f.read_trace(lab).unwrap();
    f = restore(&f);
    assert!(f.progress.complete);
    f.read_trace(lab).unwrap();
    assert_eq!(f.progress.readings, 2);
    assert_eq!(f.progress.receipts.len(), 6);
    assert!(
        f.stations
            .values()
            .all(|s| s.deposit.is_none_or(|(_, n)| n == 0))
    );
    let stable = f.stations[&boiler].fuel_coal();
    advance(&mut f, 600);
    assert_eq!(f.stations[&boiler].fuel_coal(), stable);
    assert_eq!(f.progress.coils, 6);
}

#[test]
fn fifty_live_stations_with_two_lines_and_a_dedicated_turbine_boiler() {
    let mut f = walkthrough();
    let boiler = f.station_at(Tile::default()).unwrap();
    let turbine = f.station_at(Tile::new(0, 0, 1)).unwrap();
    // A second independent source. Produce its bill from hand-mined ore.
    let variants = (1..=50).map(|x| Tile::new(x, 0, 20));
    let need = 50 - f.stations.len() - 2;
    gather(
        &mut f,
        &[
            (Stone, 8 * (need as u32 + 1)),
            (RawCopper, 6),
            (RawTin, 2),
            (Water, 4),
            (Coal, need as u32 + 7),
            (Clay, need as u32 * 8),
        ],
    );
    let mut hearths = Vec::new();
    for pos in variants.take(need) {
        hearths.push(f.place(K::Hearth, pos).unwrap());
    }
    let h = hearths[0];
    f.insert(h, Coal, 2).unwrap();
    run(&mut f, h, R::Copper, 6);
    run(&mut f, h, R::Tin, 2);
    make(&mut f, R::BronzeBlend, 2);
    run(&mut f, h, R::Bronze, 8);
    make(&mut f, R::Casing, 1);
    make(&mut f, R::Valve, 1);
    let second = install(&mut f, K::Boiler, 0, 2);
    let pump = install(&mut f, K::Intake, 0, 3);
    f.connect(pump, second, LinkKind::Water).unwrap();
    assert_eq!(f.stations.len(), 50);
    assert!(f.connect(second, turbine, Steam).is_err());
    f.disconnect(boiler, turbine, Steam).unwrap();
    f.connect(second, turbine, Steam).unwrap();
    f.insert(second, Water, 4).unwrap();
    f.insert(second, Coal, 5).unwrap();
    for h in hearths {
        f.select(h, R::Firebrick).unwrap();
        f.insert(h, Coal, 1).unwrap();
        f.insert(h, Clay, 8).unwrap();
    }
    advance(&mut f, 3);
    let mut loaded = restore(&f);
    advance(&mut f, 720);
    advance(&mut loaded, 720);
    assert_eq!(f, loaded);
    assert!(f.progress.ready_to_read());
    assert_eq!(f.stations.len(), 50);
    assert_eq!(
        f.stations
            .values()
            .map(|s| s.output.get(Firebrick))
            .sum::<u32>(),
        8 * need as u32
    );
    assert_eq!(f.progress.coils, 6);
}
