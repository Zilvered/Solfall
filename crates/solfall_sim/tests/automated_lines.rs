//! first_shift.rs covers the progression. Here the workshop owns the plans
//! and building materials, but the production lines start cold and empty.
use solfall_sim::{
    Factory, HZ, Item::*, LinkKind, Recipe, StationKind::*, StationState, Study, Tile,
};

fn advance(f: &mut Factory, seconds: u32) {
    for _ in 0..HZ * seconds {
        f.tick();
    }
}

#[test]
fn two_mining_lines_share_one_boiler_and_recover_the_last_delivery() {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1; // Required to have studied Material Handling.
    f.progress.studies.extend(Study::ALL);

    // Pay the exact build bills so no spare ingredients can enter production.
    let mut place = |kind: solfall_sim::StationKind, x, z| {
        for &(item, count) in kind.cost() {
            f.inventory.add(item, count);
        }
        f.place(kind, Tile::new(x, 0, z)).unwrap()
    };
    place(Workbench, 0, -6);
    let intake = place(Intake, 0, 7);
    let boiler = place(Boiler, 0, 6);
    let west = place(Turbine, -6, 0);
    let east = place(Turbine, 6, 0);

    // Each turbine has four cable faces. Carry belts around the outside.
    let cu_drill = place(Drill, -6, 3);
    let cu_corner = place(BeltPost, -9, 3);
    let copper = place(ElectricFurnace, -9, 0);
    let wire_corner = place(BeltPost, -9, -3);
    let wire = place(Assembler, -6, -3);
    let coil = place(Assembler, -3, 0);
    let bench = place(ResearchBench, -3, 1);

    let fe_drill = place(Drill, 6, 3);
    let iron = place(ElectricFurnace, 9, 0);
    let store = place(IndustrialCrate, 10, -3);
    let merge = place(Merger, 9, -3);
    let steel = place(ElectricFurnace, 6, -3);
    let plate_corner = place(BeltPost, 3, -3);
    let press = place(Bender, 3, 0);

    f.set_deposit(cu_drill, RawCopper, 12).unwrap();
    f.set_deposit(fe_drill, RawIron, 6).unwrap();
    f.select(iron, Recipe::Iron).unwrap();
    f.select(steel, Recipe::Steel).unwrap();
    f.select(wire, Recipe::CopperWire).unwrap();

    let mut connect = |from, to, kind| {
        let (item, count) = f.link_cost(from, to, kind).unwrap();
        f.inventory.add(item, count);
        f.connect(from, to, kind).unwrap();
    };
    connect(intake, boiler, LinkKind::Water);
    for (turbine, loads) in [
        (west, [cu_drill, copper, wire, coil]),
        (east, [fe_drill, iron, steel, press]),
    ] {
        connect(boiler, turbine, LinkKind::Steam);
        for load in loads {
            connect(turbine, load, LinkKind::Power);
        }
    }
    // The steel furnace has a single inlet. Merge the two feedstocks there.
    for lane in [
        &[cu_drill, cu_corner, copper, wire_corner, wire, coil, bench][..],
        &[fe_drill, iron, merge, steel, plate_corner, press, coil],
        &[store, merge],
    ] {
        for pair in lane.windows(2) {
            connect(pair[0], pair[1], LinkKind::Belt);
        }
    }
    f.inventory.add(Charcoal, 6);
    f.insert(store, Charcoal, 6).unwrap();
    f.inventory.add(Coal, 5);
    f.insert(boiler, Coal, 1).unwrap();
    f.start_order(bench).unwrap();
    f.validate().unwrap();

    // The pump supplies all the water. One coal pays for the cold start
    // and only 60 seconds of shared electrical work before a fuel outage.
    advance(&mut f, 120);
    assert!(f.stations[&boiler].hot() && f.progress.shore_water);
    assert_eq!(f.stations[&steel].input.get(Charcoal), 6);
    assert_eq!(f.stations[&boiler].steam_used, 0);
    advance(&mut f, 65);
    assert_eq!(f.station_state(boiler), StationState::NeedsService);
    assert_eq!(f.stations[&boiler].steam_units(), 120.);
    assert!(f.progress.automatic_copper && f.progress.automatic_iron);
    assert_eq!(f.progress.coils, 0);
    f.insert(boiler, Coal, 4).unwrap();
    assert!(f.inventory.is_empty());

    // Block the bench while the sixth receipt is on the final belt.
    let delivery = f.links.iter().position(|l| l.to == bench).unwrap();
    for _ in 0..HZ * 600 {
        f.tick();
        if f.links[delivery].transfers == 6 {
            break;
        }
    }
    assert_eq!(f.progress.coils, 5);
    f.set_paused(bench, true).unwrap();
    advance(&mut f, 2);
    let parcel = f.links[delivery]
        .cargo
        .front()
        .expect("sixth coil on the belt");
    assert_eq!(parcel.item, Coil);
    assert!(parcel.arrival <= f.ticks);
    assert_eq!(f.progress.receipts.len(), 5);
    let saved = serde_json::to_vec(&f).unwrap();
    let restored: Factory = serde_json::from_slice(&saved).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored, f);

    // Recovering the parcel by hand strips its delivery proof.
    f.disconnect(coil, bench, LinkKind::Belt).unwrap();
    f.set_paused(bench, false).unwrap();
    assert_eq!(f.inventory.get(Coil), 1);
    assert!(f.insert(bench, Coil, 1).is_err());
    assert!(f.read_trace(bench).is_err());
    assert_eq!(f.progress.coils, 5);
    f.validate().unwrap();

    // Let the real belt finish instead. Preserve the first five receipts.
    let first_five = &f.progress.receipts;
    let mut f = restored;
    f.set_paused(bench, false).unwrap();
    advance(&mut f, 2);
    assert!(f.progress.ready_to_read());
    assert_eq!(f.progress.receipts.len(), 6);
    assert!(f.progress.receipts.starts_with(first_five));
    f.read_trace(bench).unwrap();
    assert!(f.progress.complete);
    assert!(f.inventory.is_empty());
    assert!(f.links.iter().all(|l| l.cargo.is_empty()));
    assert!(
        f.stations
            .values()
            .all(|m| m.input.is_empty() && m.output.is_empty())
    );

    // Both turbines draw on the same 474 machine-seconds of electrical work.
    for (id, produced, seconds) in [
        (cu_drill, 12, 60),
        (fe_drill, 6, 30),
        (copper, 12, 36),
        (iron, 6, 18),
        (wire, 24, 120),
        (steel, 6, 90),
        (press, 6, 60),
        (coil, 6, 60),
    ] {
        let m = &f.stations[&id];
        assert_eq!(m.produced, produced, "{:?}", m.kind);
        assert_eq!(m.power_used, seconds * u64::from(HZ) * 32, "{:?}", m.kind);
    }
    let generated = f.stations[&west].power_used + f.stations[&east].power_used;
    assert_eq!(generated, 474 * u64::from(HZ) * 32);
    assert_eq!(f.progress.electric_plates, 7);
    let b = &f.stations[&boiler];
    assert_eq!(b.steam_units(), 948.);
    assert_eq!(b.fuel_coal(), 0.55);
    let pumped = f.links.iter().find(|l| l.from == intake).unwrap().transfers;
    // 1,200 pump steps per litre. The rest stays in the tank.
    assert!((pumped as f32 / 1200. - b.water_litres() - 7.9).abs() < 0.0001);
    f.validate().unwrap();
}
