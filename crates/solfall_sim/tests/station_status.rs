use StationState::*;
use solfall_sim::{BUFFER, Factory, HZ, Id, Item, LinkKind, StationKind, StationState, Tile};

fn place(f: &mut Factory, kind: StationKind, x: i32) -> Id {
    if let Some(study) = kind.unlock() {
        f.progress.studies.insert(study);
    }
    for &(item, count) in kind.cost() {
        f.inventory.add(item, count);
    }
    f.place(kind, Tile::new(x, 0, 0)).unwrap()
}

fn feed(f: &mut Factory, id: Id, item: Item, count: u32) {
    f.inventory.add(item, count);
    f.insert(id, item, count).unwrap();
}

fn check(f: &Factory, id: Id, state: StationState, text: &str) {
    assert_eq!(f.station_state(id), state);
    assert_eq!(f.status_detail(id), (state, text.to_owned()));
    assert_eq!(f.status(id), text);
}

#[test]
fn assembler_reports_the_shortfall_for_a_partial_wire_delivery() {
    let mut f = Factory::default();
    let assembler = place(&mut f, StationKind::Assembler, 0);
    check(&f, assembler, NeedsInput, "Needs 4 Copper wire");
    feed(&mut f, assembler, Item::CopperWire, 2);
    check(&f, assembler, NeedsInput, "Needs 2 more Copper wire");
    feed(&mut f, assembler, Item::CopperWire, 2);
    check(&f, assembler, NeedsInput, "Needs 1 Steel plate");
}

#[test]
fn disconnected_crusher_warms_runs_and_blocks_on_its_last_batch() {
    let mut f = Factory::default();
    place(&mut f, StationKind::Workbench, 0);
    let boiler = place(&mut f, StationKind::Boiler, 1);
    let crusher = place(&mut f, StationKind::Crusher, 2);
    check(&f, crusher, NeedsInput, "Needs 1 Copper ore");
    feed(&mut f, crusher, Item::RawCopper, BUFFER / 2);
    check(&f, crusher, NeedsService, "Steam crusher needs Steam pipe");
    f.inventory.add(Item::Pipe, 1);
    f.connect(boiler, crusher, LinkKind::Steam).unwrap();
    check(&f, crusher, NeedsService, "Boiler needs water");
    feed(&mut f, boiler, Item::Water, 4);
    check(&f, crusher, NeedsService, "Boiler needs fuel");
    feed(&mut f, boiler, Item::Coal, 3);
    f.tick();
    check(&f, boiler, Warming, "Boiler warming · 120 s");
    check(&f, crusher, Warming, "Boiler warming · 120 s");
    for _ in 1..120 * HZ {
        f.tick();
    }
    check(&f, crusher, WaitingTurn, "Waiting for turn · 0%");
    for _ in 0..HZ {
        f.tick();
    }
    check(&f, crusher, Running, "Crush copper · 10% of 10 s");
    f.disconnect(boiler, crusher, LinkKind::Steam).unwrap();
    check(&f, crusher, NeedsService, "Steam crusher needs Steam pipe");
    f.connect(boiler, crusher, LinkKind::Steam).unwrap();
    for _ in HZ..(BUFFER / 2) * 10 * HZ {
        f.tick();
    }
    assert!(f.stations[&crusher].running);
    assert_eq!(f.stations[&crusher].output.get(Item::CrushedCopper), BUFFER);
    check(&f, crusher, OutputFull, "Output full");
    f.set_paused(crusher, true).unwrap();
    check(&f, crusher, Paused, "Paused");
    f.set_paused(crusher, false).unwrap();
    f.collect(crusher).unwrap();
    check(&f, crusher, NeedsInput, "Needs 1 Copper ore");
    f.dismantle(crusher).unwrap();
    check(&f, crusher, Removed, "Station removed");
}

#[test]
fn unpowered_bender_distinguishes_a_missing_cable_from_a_stopped_turbine() {
    let mut f = Factory::default();
    let turbine = place(&mut f, StationKind::Turbine, 0);
    let bender = place(&mut f, StationKind::Bender, 1);
    feed(&mut f, bender, Item::Steel, 1);
    check(&f, bender, NeedsService, "LV bender needs LV cable");
    f.inventory.add(Item::TinCable, 1);
    f.connect(turbine, bender, LinkKind::Power).unwrap();
    check(&f, bender, NeedsService, "LV turbine needs Steam pipe");
    f.set_paused(turbine, true).unwrap();
    check(&f, turbine, Paused, "Paused");
    check(&f, bender, NeedsService, "LV turbine paused");
    f.disconnect(turbine, bender, LinkKind::Power).unwrap();
    check(&f, bender, NeedsService, "LV bender needs LV cable");
}

#[test]
fn a_partly_filled_crate_is_storage_not_an_output_stop() {
    use solfall_sim::{CRATE_CAPACITY, Study};
    let mut f = Factory::default();
    let bin = place(&mut f, StationKind::Crate, 0);
    check(&f, bin, NeedsInput, "Empty");
    feed(&mut f, bin, Item::Stone, 1);
    check(&f, bin, Ready, "In storage");
    feed(&mut f, bin, Item::Stone, CRATE_CAPACITY - 2);
    check(&f, bin, Ready, "In storage");
    feed(&mut f, bin, Item::Stone, 1);
    check(&f, bin, OutputFull, "Stone stack full");
    // Other materials still fit. Name the full stack instead of the whole crate.
    feed(&mut f, bin, Item::Clay, 1);
    check(&f, bin, OutputFull, "Stone stack full");
    f.set_paused(bin, true).unwrap();
    check(&f, bin, Paused, "Paused");
    f.set_paused(bin, false).unwrap();
    f.collect(bin).unwrap();
    check(&f, bin, NeedsInput, "Empty");

    f.progress.studies.insert(Study::MaterialHandling);
    let dest = place(&mut f, StationKind::IndustrialCrate, 1);
    assert!(f.link_cost(bin, dest, LinkKind::Belt).is_err());
    let bin = place(&mut f, StationKind::IndustrialCrate, 2);
    let (item, count) = f.link_cost(bin, dest, LinkKind::Belt).unwrap();
    f.inventory.add(item, count);
    f.connect(bin, dest, LinkKind::Belt).unwrap();
    feed(&mut f, bin, Item::Stone, 2);
    for _ in 0..2 * HZ {
        f.tick();
    }
    check(&f, bin, Running, "Transferring");
    f.tick();
    check(&f, bin, Ready, "In storage");
}

#[test]
fn intake_reports_the_water_level_and_downstream_stops() {
    let mut f = Factory::default();
    place(&mut f, StationKind::Workbench, 0);
    let intake = place(&mut f, StationKind::Intake, 1);
    let boiler = place(&mut f, StationKind::Boiler, 2);
    check(&f, intake, NeedsService, "Connect a boiler");
    f.inventory.add(Item::Pipe, 1);
    f.connect(intake, boiler, LinkKind::Water).unwrap();
    check(&f, intake, Ready, "Ready");
    feed(&mut f, boiler, Item::Water, 3);
    f.tick();
    check(&f, intake, Running, "Supplying 1 L/min");
    assert_eq!(f.stations[&boiler].space(Item::Water), 0);
    assert!(f.stations[&boiler].water_litres() < 4.);

    // Neither a replacement line nor a stopped recipient is still supplying.
    f.disconnect(intake, boiler, LinkKind::Water).unwrap();
    check(&f, intake, NeedsService, "Connect a boiler");
    f.connect(intake, boiler, LinkKind::Water).unwrap();
    check(&f, intake, Ready, "Ready");
    f.tick();
    check(&f, intake, Running, "Supplying 1 L/min");
    f.set_paused(boiler, true).unwrap();
    check(&f, intake, NeedsService, "Boiler paused");
    f.set_paused(boiler, false).unwrap();
    f.stations.get_mut(&boiler).unwrap().blocked_vent = true;
    check(&f, intake, NeedsService, "Boiler vent blocked");
    f.tick();
    f.stations.get_mut(&boiler).unwrap().blocked_vent = false;
    check(&f, intake, Ready, "Ready");

    for _ in 0..60 * HZ {
        f.tick();
    }
    assert_eq!(f.stations[&boiler].water_litres(), 4.);
    check(&f, intake, Ready, "Tank full");
    f.set_paused(intake, true).unwrap();
    check(&f, intake, Paused, "Paused");
}
