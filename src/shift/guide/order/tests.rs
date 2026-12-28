use super::*;
use solfall_sim::{
    HZ,
    Item::{Coal, Coil, RawCopper, RawIron, Steel, Water},
    LinkKind::{Belt, Power, Steam},
    Tile,
};

fn run(f: &mut Factory, seconds: u32) {
    for _ in 0..seconds * HZ {
        f.tick();
    }
}

fn place(f: &mut Factory, kind: StationKind, x: i32) -> Id {
    f.place(kind, Tile::new(x, 0, 0)).unwrap()
}

fn study(f: &mut Factory, bench: Id, study: Study) {
    for &(item, count) in study.cost() {
        f.insert(bench, item, count).unwrap();
    }
    f.study(bench, study).unwrap();
    run(f, study.seconds());
}

// Seed the preceding studies and enough stock to exercise the real machines.
fn workshop() -> (Factory, Id, Id, Id) {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.studies.extend([
        Study::BasicMechanics,
        Study::Metalworking,
        Study::PrimitiveMetallurgy,
        Study::ElectricalTheory,
    ]);
    for &i in Item::ALL {
        f.inventory.add(i, 128);
    }
    place(&mut f, Workbench, -1);
    let boiler = place(&mut f, Boiler, 0);
    let bench = place(&mut f, ResearchBench, 1);
    let turbine = place(&mut f, Turbine, 2);
    let press = place(&mut f, Bender, 3);
    f.insert(boiler, Water, 4).unwrap();
    f.insert(boiler, Coal, 8).unwrap();
    f.connect(boiler, turbine, Steam).unwrap();
    f.connect(turbine, press, Power).unwrap();
    f.insert(press, Steel, 1).unwrap();
    assert_eq!(checks(&f).targets[0], Station(Bender));
    let seconds = f.stations[&boiler].seconds() + f.stations[&press].seconds();
    run(&mut f, seconds);
    assert_eq!(f.progress.electric_plates, 1);
    study(&mut f, bench, Study::MaterialHandling);
    (f, bench, boiler, turbine)
}

fn pages(f: &Factory) -> [Entry; 4] {
    let pages = entries(f);
    for e in &pages {
        assert!(e.title.chars().count() <= 20);
        assert!(e.action.chars().count() <= 80, "{}", e.action);
        assert!(e.detail.chars().count() <= 80, "{}", e.detail);
        assert!(e.costs.len() <= 4);
    }
    pages
}

#[test]
fn order_tab_unlocks_before_drills_and_earlier_checks_still_count() {
    let (mut f, bench, boiler, _) = workshop();
    assert!(f.start_order(bench).is_err());
    let [start, checks, ..] = pages(&f);
    assert!(start.action.contains("Automated Assembly"));
    assert_eq!(checks.targets[0], Resource(Water));
    let intake = place(&mut f, Intake, -2);
    f.connect(intake, boiler, LinkKind::Water).unwrap();
    assert_eq!(pages(&f)[1].targets, [Unit(intake), Unit(boiler)]);
    study(&mut f, bench, Study::AutomatedAssembly);
    assert!(pages(&f)[0].action.contains("5 Order"));
    f.start_order(bench).unwrap();
    let [start, checks, coils, reading] = pages(&f);
    assert!(start.done && !reading.done);
    assert!(checks.action.contains("Powered Extraction"));
    assert_eq!(
        coils.costs,
        [Cost {
            item: Coil,
            have: 0,
            need: ORDER_SIZE
        }]
    );
    study(&mut f, bench, Study::PoweredExtraction);
    let check = &pages(&f)[1];
    assert!(check.detail.starts_with("2/4"));
    assert_eq!(check.targets[0], Resource(RawCopper));
    f.validate().unwrap();
}

#[test]
fn an_unrelated_running_job_never_reports_coil_progress() {
    let (mut f, bench, _, turbine) = workshop();
    study(&mut f, bench, Study::AutomatedAssembly);
    f.start_order(bench).unwrap();
    let other = place(&mut f, Assembler, 4);
    f.connect(turbine, other, Power).unwrap();
    f.select(other, Recipe::RedSample).unwrap();
    for &(item, count) in Recipe::RedSample.inputs() {
        f.insert(other, item, count).unwrap();
    }
    run(&mut f, 1);
    assert!(f.stations[&other].running);
    let delivery = &pages(&f)[2];
    assert!(delivery.action.contains("select Instrument coil"));
    assert_eq!(delivery.targets[0], Station(Assembler));
    assert_eq!(delivery.costs.len(), 1);

    let coils = place(&mut f, Assembler, 5);
    let delivery = &pages(&f)[2];
    assert_eq!(delivery.targets[0], Unit(coils));
    assert_eq!(delivery.costs[1].item, Item::CopperWire);
    assert!(!delivery.action.contains("Assembling"));
}

#[test]
fn only_accepted_coils_and_completed_checks_enable_the_reading() {
    let (mut f, bench, boiler, turbine) = workshop();
    study(&mut f, bench, Study::AutomatedAssembly);
    study(&mut f, bench, Study::PoweredExtraction);
    f.start_order(bench).unwrap();
    let assembler = place(&mut f, Assembler, 4);
    f.connect(turbine, assembler, Power).unwrap();
    f.connect(assembler, bench, Belt).unwrap();

    // A hand-fed batch and a pack full of coils earn no receipts.
    for &(item, n) in Recipe::Coil.inputs() {
        f.insert(assembler, item, n).unwrap();
    }
    run(&mut f, 12);
    let delivery = &pages(&f)[2];
    assert_eq!(delivery.targets[0], Unit(assembler));
    assert!(delivery.action.contains("Hand-fed"));
    assert_eq!(delivery.costs[0].have, 0);
    f.select(assembler, Recipe::RedSample).unwrap();
    let delivery = &pages(&f)[2];
    assert_eq!(delivery.targets[0], Unit(assembler));
    assert_eq!(delivery.costs.len(), 1);
    assert!(delivery.action.contains("output belt"));
    f.collect(assembler).unwrap();
    f.select(assembler, Recipe::Coil).unwrap();

    for (i, &(item, n)) in Recipe::Coil.inputs().iter().enumerate() {
        let store = place(&mut f, IndustrialCrate, 5 + i as i32);
        f.insert(store, item, n * ORDER_SIZE).unwrap();
        f.connect(store, assembler, Belt).unwrap();
    }
    run(&mut f, 10);
    assert!(pages(&f)[2].action.contains("Assembling"));
    for _ in 0..20 * HZ {
        f.tick();
        if f.links.iter().any(|l| l.to == bench && !l.cargo.is_empty()) {
            break;
        }
    }
    assert!(pages(&f)[2].action.contains("final belt"));
    f.set_paused(bench, true).unwrap();
    run(&mut f, 2);
    assert!(pages(&f)[2].action.contains("Resume deliveries"));
    assert_eq!(pages(&f)[2].costs[0].have, 0);
    f.set_paused(bench, false).unwrap();
    run(&mut f, 80);
    assert_eq!(f.progress.receipts.len(), ORDER_SIZE as usize);
    assert!(pages(&f)[2].done);
    assert!(f.read_trace(bench).is_err());

    let intake = place(&mut f, Intake, -2);
    f.connect(intake, boiler, LinkKind::Water).unwrap();
    f.tick();
    for (ore, x) in [(RawCopper, -4), (RawIron, -6)] {
        assert_eq!(checks(&f).targets[0], Resource(ore));
        let drill = place(&mut f, Drill, x);
        let furnace = place(&mut f, ElectricFurnace, x - 1);
        if ore == RawIron {
            f.select(furnace, Recipe::Iron).unwrap();
        }
        f.set_deposit(drill, ore, 1).unwrap();
        f.connect(turbine, drill, Power).unwrap();
        f.connect(drill, furnace, Belt).unwrap();
        assert_eq!(checks(&f).targets[0], Unit(drill));
        f.set_paused(furnace, true).unwrap();
        run(&mut f, 8);
        let blocked = &pages(&f)[1];
        assert_eq!(blocked.targets[0], Unit(furnace));
        assert!(blocked.action.contains("inlet"));
        assert!(!blocked.action.contains("X at the drill"));
        f.set_paused(furnace, false).unwrap();
        for _ in 0..8 * HZ {
            f.tick();
            if f.links
                .iter()
                .any(|l| l.from == drill && !l.cargo.is_empty())
            {
                break;
            }
        }
        assert_eq!(checks(&f).targets[0], Unit(furnace));
        assert!(!checks(&f).done);
        run(&mut f, 1);
    }
    let [_, checks, _, reading] = pages(&f);
    assert!(checks.done && !reading.done);
    assert!(reading.action.contains("5 Order"));
    assert!(reading.action.contains("Read trace"));
    f.read_trace(bench).unwrap();
    assert!(pages(&f).iter().all(|e| e.done));
    assert_eq!(f.progress.readings, 1);
    f.validate().unwrap();
}
