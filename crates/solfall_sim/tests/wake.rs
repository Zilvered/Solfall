//! Inspect the first eligible step. Final output totals alone can hide a late wake.
use solfall_sim::{
    BUFFER, Factory, HZ, Id, Item::*, LinkKind, Recipe, StationKind::*, Study, Tile,
};

fn advance(f: &mut Factory, steps: u32) {
    for _ in 0..steps {
        f.tick();
    }
}

fn idle_mill(fuel: solfall_sim::Item) -> (Factory, Id, Id, Id) {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress.studies.extend(Study::ALL);
    for &item in solfall_sim::Item::ALL {
        f.inventory.add(item, 128);
    }
    f.place(Workbench, Tile::new(-1, 0, 0)).unwrap();
    let mill = f.place(Crusher, Tile::new(1, 0, 0)).unwrap();
    let boiler = f.place(Boiler, Tile::default()).unwrap();
    let intake = f.place(Intake, Tile::new(0, 0, 1)).unwrap();
    f.connect(boiler, mill, LinkKind::Steam).unwrap();
    f.connect(intake, boiler, LinkKind::Water).unwrap();
    f.insert(boiler, Water, 4).unwrap();
    f.insert(boiler, fuel, 1).unwrap();
    // Warm up for 120 seconds and wait through one idle belt dispatch cycle.
    advance(&mut f, 122 * HZ);
    assert!(f.stations[&boiler].hot());
    assert_eq!(f.stations[&boiler].water_litres(), 4.);
    assert!(!f.stations[&boiler].running);
    (f, boiler, mill, intake)
}

#[test]
fn direct_input_wakes_a_full_boiler_and_collection_restarts_the_mill() {
    let (mut f, boiler, mill, intake) = idle_mill(Coal);
    f.insert(boiler, Coal, 2).unwrap();
    f.tick();
    let batches = BUFFER / 2;
    f.stations
        .get_mut(&mill)
        .unwrap()
        .input
        .add(RawCopper, batches + 1);
    f.tick();
    assert_eq!(f.stations[&mill].steam_used, 6);
    assert_eq!(f.stations[&intake].steps_running, 0);
    f.tick();
    assert_eq!(f.stations[&intake].steps_running, 1);

    advance(&mut f, batches * 10 * HZ - 2);
    assert_eq!(f.stations[&mill].output.get(CrushedCopper), BUFFER);
    let paid = f.stations[&boiler].steam_used;
    advance(&mut f, HZ);
    assert_eq!(f.stations[&boiler].steam_used, paid);
    assert!(!f.stations[&mill].running);
    f.collect(mill).unwrap();
    f.tick();
    assert_eq!(f.stations[&boiler].steam_used, paid + 6);
    assert_eq!(f.stations[&mill].fraction(), 1. / 200.);
}

#[test]
fn reconnecting_the_intake_tops_up_a_hot_boiler_without_a_consumer() {
    let (mut f, boiler, mill, intake) = idle_mill(Coal);
    f.insert(mill, RawCopper, 1).unwrap();
    f.tick();
    f.set_paused(mill, true).unwrap();
    f.disconnect(intake, boiler, LinkKind::Water).unwrap();
    advance(&mut f, HZ);

    // One crusher step frees six quanta, less than a full ten-quantum refill.
    let b = &f.stations[&boiler];
    assert!(b.hot());
    assert_eq!(b.water_litres(), 47_994. / 12_000.);
    assert_eq!(f.stations[&intake].steps_running, 0);
    f.connect(intake, boiler, LinkKind::Water).unwrap();
    f.tick();
    let pipe = f.links.iter().find(|l| l.from == intake).unwrap();
    assert_eq!((pipe.transfers, pipe.last_tick), (1, f.ticks));
    assert!(f.stations[&intake].running);
    let b = &f.stations[&boiler];
    assert!(b.hot() && !b.running);
    assert_eq!(b.water_litres(), 4.);
    assert_eq!(b.steam_used, 6);
}

#[test]
fn belt_dispatch_frees_the_second_output_slot_before_power_allocation() {
    let (mut f, boiler, _, _) = idle_mill(Coal);
    let turbine = f.place(Turbine, Tile::new(0, 0, -1)).unwrap();
    let mill = f.place(Assembler, Tile::new(1, 0, -1)).unwrap();
    f.select(mill, Recipe::CopperWire).unwrap();
    f.connect(boiler, turbine, LinkKind::Steam).unwrap();
    f.connect(turbine, mill, LinkKind::Power).unwrap();
    let bin = f.place(IndustrialCrate, Tile::new(2, 0, -1)).unwrap();
    f.connect(mill, bin, LinkKind::Belt).unwrap();
    f.insert(mill, Copper, 1).unwrap();
    f.stations
        .get_mut(&mill)
        .unwrap()
        .output
        .add(CopperWire, BUFFER - 1);
    advance(&mut f, 2 * HZ - 1);
    assert_eq!(f.stations[&mill].output.get(CopperWire), BUFFER - 1);
    assert_eq!(f.stations[&boiler].steam_used, 0);
    f.tick();
    let belt = f.links.iter().find(|l| l.from == mill).unwrap();
    assert_eq!(belt.cargo[0].dispatched, f.ticks);
    assert_eq!(f.stations[&mill].output.get(CopperWire), BUFFER - 2);
    assert_eq!(f.stations[&boiler].steam_used, 10);
    assert_eq!(f.stations[&mill].power_used, 32);
    assert_eq!(f.stations[&mill].fraction(), 1. / 200.);
}

#[test]
fn belt_arrival_starts_the_selected_recipe_on_the_same_tick() {
    let (mut f, boiler, _, _) = idle_mill(Coal);
    let turbine = f.place(Turbine, Tile::new(0, 0, -1)).unwrap();
    let mill = f.place(ElectricFurnace, Tile::new(1, 0, -1)).unwrap();
    f.select(mill, Recipe::Iron).unwrap();
    f.connect(boiler, turbine, LinkKind::Steam).unwrap();
    f.connect(turbine, mill, LinkKind::Power).unwrap();
    let bin = f.place(IndustrialCrate, Tile::new(2, 0, -1)).unwrap();
    f.connect(bin, mill, LinkKind::Belt).unwrap();
    f.insert(bin, RawCopper, 1).unwrap();
    f.insert(bin, RawIron, 1).unwrap();
    advance(&mut f, 2 * HZ + HZ / 2 - 1);
    let belt = f.links.iter().find(|l| l.from == bin).unwrap();
    assert_eq!(belt.cargo[0].arrival, f.ticks + 1);
    assert_eq!(f.stations[&bin].output.get(RawCopper), 1);
    assert_eq!(f.stations[&boiler].steam_used, 0);
    f.tick();
    assert_eq!(f.stations[&mill].recipe, Some(Recipe::Iron));
    assert_eq!(f.stations[&mill].input.get(RawIron), 1);
    assert_eq!(f.stations[&mill].power_used, 32);
    assert_eq!(f.stations[&boiler].steam_used, 10);
}

#[test]
fn refueled_boiler_keeps_its_turn_across_a_blocked_vent_and_reload() {
    // One charcoal pays exactly for warmup.
    let (mut f, boiler, mill, _) = idle_mill(Charcoal);
    let turbine = f.place(Turbine, Tile::new(0, 0, -1)).unwrap();
    let press = f.place(Bender, Tile::new(0, 0, -2)).unwrap();
    f.connect(boiler, turbine, LinkKind::Steam).unwrap();
    f.connect(turbine, press, LinkKind::Power).unwrap();
    f.insert(press, Steel, 2).unwrap();
    f.insert(mill, RawCopper, 1).unwrap();
    advance(&mut f, HZ);
    assert_eq!(f.stations[&boiler].steam_used, 0);
    f.insert(boiler, Coal, 1).unwrap();
    f.tick();
    assert_eq!(f.stations[&press].power_used, 32);

    f.stations.get_mut(&boiler).unwrap().blocked_vent = true;
    advance(&mut f, 11 * HZ);
    assert_eq!(f.stations[&boiler].steam_used, 10);
    let save = serde_json::to_vec(&f).unwrap();
    let mut f: Factory = serde_json::from_slice(&save).unwrap();
    f.validate().unwrap();
    f.tick();
    assert_eq!(f.stations[&boiler].steam_used, 10);
    f.stations.get_mut(&boiler).unwrap().blocked_vent = false;
    f.tick();
    assert_eq!(f.stations[&press].power_used, 64);
    advance(&mut f, 10 * HZ - 2);
    assert_eq!(f.stations[&press].output.get(SteelPlate), 1);
    assert_eq!(f.stations[&mill].steam_used, 0);
    f.tick();
    assert_eq!(f.stations[&mill].steam_used, 6);
    assert_eq!(f.stations[&press].power_used, 6_400);
}

#[test]
fn changing_only_the_recipe_wakes_a_hearth_and_unpausing_preserves_its_fuel() {
    let mut f = Factory::default();
    f.inventory.add(Stone, 8);
    f.inventory.add(Wood, 2);
    let hearth = f.place(Hearth, Tile::default()).unwrap();
    f.insert(hearth, Wood, 2).unwrap();
    f.tick();
    assert_eq!(f.stations[&hearth].steps_running, 0);
    // The same two logs can now supply one ingredient and one fuel.
    f.stations.get_mut(&hearth).unwrap().recipe = Some(Recipe::Charcoal);
    f.tick();
    assert_eq!(f.stations[&hearth].steps_running, 1);
    assert_eq!(f.stations[&hearth].input.get(Wood), 1);
    f.set_paused(hearth, true).unwrap();
    advance(&mut f, HZ);
    assert_eq!(f.stations[&hearth].steps_running, 1);
    f.set_paused(hearth, false).unwrap();
    f.tick();
    assert_eq!(f.stations[&hearth].steps_running, 2);
    advance(&mut f, 5 * HZ - 2);
    assert_eq!(f.stations[&hearth].output.get(Charcoal), 1);
    assert_eq!(f.stations[&hearth].smelts_left(), 1);
}
