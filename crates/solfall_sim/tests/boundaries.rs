//! Focused fault injection. These fixtures intentionally start with known
//! resources and unlocks. first_shift.rs covers the unmodified progression.
use Item::*;
use LinkKind::Steam;
use StationKind as K;
use solfall_sim::*;

fn run(f: &mut Factory, seconds: u32) {
    for _ in 0..HZ * seconds {
        f.tick();
    }
}

fn reload(f: &Factory) -> Factory {
    let g: Factory = serde_json::from_str(&serde_json::to_string(f).unwrap()).unwrap();
    g.validate().unwrap();
    assert_eq!(*f, g);
    g
}

fn lab() -> Factory {
    let mut f = Factory::default();
    f.progress.studies.extend(Study::ALL);
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    for &i in Item::ALL {
        f.inventory.add(i, 512);
    }
    put(&mut f, K::Workbench, -10, 0);
    f
}

fn put(f: &mut Factory, k: StationKind, x: i32, z: i32) -> Id {
    f.place(k, Tile::new(x, 0, z)).unwrap()
}

fn hot(f: &mut Factory) -> Id {
    let b = put(f, K::Boiler, 0, 0);
    f.insert(b, Coal, 8).unwrap();
    f.insert(b, Water, 4).unwrap();
    run(f, 120);
    assert!(f.stations[&b].hot());
    assert_eq!(f.stations[&b].water_litres(), 4.0);
    assert_eq!(f.stations[&b].fuel_coal(), 0.5);
    b
}

fn wire(f: &mut Factory, a: Id, b: Id) {
    let kind = f.route(a, b).unwrap();
    f.connect(a, b, kind).unwrap();
}

#[test]
fn each_manual_recipe_requires_its_own_bench_even_after_a_reload() {
    let benches = [K::Workbench, K::MechanicalBench, K::EngineeringBench];
    let mut f = lab();
    let initial = f.station_at(Tile::new(-10, 0, 0)).unwrap();
    f.dismantle(initial).unwrap();
    let empty = f.clone();
    for &job in Recipe::ALL {
        assert_eq!(job.bench().is_some(), job.craftable());
        assert!(f.craft(job, 1).is_err());
    }
    assert_eq!(f, empty);

    for kind in benches {
        let id = put(&mut f, kind, 0, 0);
        assert_eq!(f.stations[&id].recipe, None);
        f = reload(&f);
        let before = f.clone();
        for other in benches {
            assert_eq!(kind.supports_bench(other), kind == other);
        }
        for &job in Recipe::ALL {
            let available = job.bench() == Some(kind);
            assert_eq!(kind.recipes().contains(&job), available, "{kind:?} {job:?}");
            assert_eq!(f.can_craft(job, 1).is_ok(), available, "{kind:?} {job:?}");
            if !available {
                assert!(f.craft(job, 1).is_err());
            }
        }
        assert_eq!(f, before);
        f.dismantle(id).unwrap();
    }
}

#[test]
fn all_ores_double_at_the_hearth_but_only_matching_copper_ingots_pass_the_trial() {
    let mut f = lab();
    f.progress = Progress::default();
    let boiler = hot(&mut f);
    let crusher = put(&mut f, K::Crusher, 1, 0);
    let hearth = put(&mut f, K::Hearth, 2, 0);
    wire(&mut f, boiler, crusher);
    f.insert(hearth, Coal, 1).unwrap();

    for (ore, pieces, metal) in [
        (RawCopper, CrushedCopper, Copper),
        (RawTin, CrushedTin, Tin),
        (RawIron, CrushedIron, Iron),
    ] {
        let before = f.inventory.get(metal);
        f.insert(crusher, ore, 1).unwrap();
        run(&mut f, 10);
        assert_eq!(f.stations[&crusher].output.get(pieces), 2);
        f.take_output(crusher, pieces, 2).unwrap();
        f.insert(hearth, pieces, 2).unwrap();
        run(&mut f, 5);
        f.take_output(hearth, metal, 1).unwrap();
        assert_eq!(f.inventory.get(metal), before + 1);
        if metal != Copper {
            run(&mut f, 5);
            f.take_output(hearth, metal, 1).unwrap();
            assert_eq!(f.inventory.get(metal), before + 2);
        } else {
            // Leave one copper half in the pack while processing both other ores.
            f.select(hearth, Recipe::Tin).unwrap();
        }
        f = reload(&f);
        assert_eq!(f.progress.paired_ingots(), 1);
    }
    f.insert(hearth, CrushedCopper, 1).unwrap();
    run(&mut f, 5);
    f.take_output(hearth, Copper, 1).unwrap();
    assert!(f.progress.copper_trial);
}

#[test]
fn electric_furnace_takes_only_the_selected_crushed_ore_from_a_belt() {
    let mut f = lab();
    let boiler = hot(&mut f);
    let turbine = put(&mut f, K::Turbine, 1, 0);
    let oven = put(&mut f, K::ElectricFurnace, 2, 0);
    let bin = put(&mut f, K::IndustrialCrate, 2, 1);
    wire(&mut f, boiler, turbine);
    wire(&mut f, turbine, oven);
    wire(&mut f, bin, oven);
    for item in [CrushedIron, CrushedTin] {
        f.insert(bin, item, 2).unwrap();
    }
    for (recipe, metal) in [
        (Recipe::SmeltCrushedIron, Iron),
        (Recipe::SmeltCrushedTin, Tin),
    ] {
        f.select(oven, recipe).unwrap();
        run(&mut f, 2);
        f = reload(&f);
        run(&mut f, 7);
        assert_eq!(f.stations[&oven].output.get(metal), 2);
        if metal == Iron {
            assert_eq!(f.stations[&bin].output.get(CrushedTin), 2);
        }
    }
    assert!(f.stations[&bin].output.is_empty());
    f.validate().unwrap();
}

#[test]
fn a_station_accepts_at_most_one_kind_of_utility() {
    // The routing index keeps a single non-belt inlet per station.
    for &kind in StationKind::ALL {
        let utilities = LinkKind::ALL_SERVICES
            .iter()
            .filter(|&&line| line != LinkKind::Belt && kind.can_receive(line))
            .count();
        assert!(utilities <= 1, "{kind:?} needs separate inlet slots");
    }
}

#[test]
fn sparse_power_routes_survive_reordering_and_reload() {
    let mut f = lab();
    let boiler = hot(&mut f);
    f.inventory.add(Pipe, 4096);
    for i in 0..158 {
        let idle = put(&mut f, K::Turbine, i % 16, 2 + i / 16);
        wire(&mut f, boiler, idle);
    }
    // Station IDs keep increasing even when the live workshop stays small.
    for _ in 0..400 {
        let tmp = put(&mut f, K::Crate, 2, 0);
        f.dismantle(tmp).unwrap();
    }
    let turbine = put(&mut f, K::Turbine, 1, 0);
    let press = put(&mut f, K::Bender, 2, 0);
    f.insert(press, Steel, 1).unwrap();
    wire(&mut f, boiler, turbine);
    wire(&mut f, turbine, press);
    assert_eq!(f.links.len(), 160);
    f.tick();
    f.links.reverse();
    let mut restored = reload(&f);
    for factory in [&mut f, &mut restored] {
        factory.tick();
        assert_eq!(factory.stations[&boiler].steam_used, 20);
        assert_eq!(factory.stations[&turbine].power_used, 64);
        assert_eq!(factory.stations[&press].steps_running, 2);
        for link in &factory.links {
            let active = link.to == press || link.to == turbine;
            assert_eq!(link.transfers, if active { 2 } else { 0 });
            assert_eq!(link.last_tick, if active { factory.ticks } else { 0 });
        }
    }
    assert_eq!(f, restored);
}

#[test]
fn invalid_requests_are_atomic() {
    let mut f = Factory::default();
    let initial = f.clone();
    assert!(f.craft(Recipe::Pick, 0).is_err());
    assert!(f.craft(Recipe::BronzeBlend, u32::MAX).is_err());
    assert!(f.place(K::Assembler, Tile::default()).is_err());
    assert!(f.collect(999).is_err());
    assert_eq!(f, initial);
    let mut f = lab();
    let a = put(&mut f, K::IndustrialCrate, 0, 0);
    let b = put(&mut f, K::IndustrialCrate, 1, 0);
    let c = put(&mut f, K::IndustrialCrate, -1, 0);
    let steep = f.place(K::IndustrialCrate, Tile::new(2, 9, 0)).unwrap();
    wire(&mut f, a, b);
    let before = f.clone();
    assert!(f.connect(a, c, LinkKind::Belt).is_err());
    assert!(f.connect(c, b, LinkKind::Belt).is_err());
    assert!(f.connect(c, steep, LinkKind::Belt).is_err());
    assert!(f.connect(a, b, Steam).is_err());
    assert!(f.connect(a, a, LinkKind::Belt).is_err());
    assert!(f.insert(a, Steel, 0).is_err());
    assert!(f.insert(a, Steel, 257).is_err());
    assert!(f.place(K::IndustrialCrate, Tile::default()).is_err());
    assert!(f.disconnect(c, b, Steam).is_err());
    assert_eq!(f, before);
}

#[test]
fn retrofit_and_mid_batch_dismantle_preserve_materials_and_fractional_credit() {
    let mut f = lab();
    let initial = f.inventory.clone();
    let h = put(&mut f, K::Hearth, 0, 0);
    f.insert(h, Coal, 1).unwrap();
    f.insert(h, RawCopper, 3).unwrap();
    run(&mut f, 7); // one finished, one partially processed, one queued
    assert_eq!(f.stations[&h].smelts_left(), 7);
    f.upgrade(h, K::Boiler).unwrap();
    assert_eq!(f.inventory.get(Copper), initial.get(Copper) + 1);
    assert_eq!(f.inventory.get(RawCopper), initial.get(RawCopper) - 1);
    assert!(f.upgrade(h, K::Boiler).is_err());
    f.insert(h, Water, 4).unwrap();
    f.insert(h, Coal, 2).unwrap();
    let c = put(&mut f, K::Crusher, 1, 0);
    wire(&mut f, h, c);
    f.insert(c, RawCopper, 2).unwrap();
    run(&mut f, 125);
    assert_eq!(f.stations[&c].fraction(), 0.5);
    let water = f.stations[&h].water_litres();
    let fuel = f.stations[&h].fuel_coal();
    assert_eq!(water, 3.95);
    assert_eq!(fuel, 0.475);
    f = reload(&f);
    f.dismantle(h).unwrap();
    assert!(f.dismantle(h).is_err());
    f.dismantle(c).unwrap();
    assert_eq!(f.inventory.get(RawCopper), initial.get(RawCopper) - 1);
    assert_eq!(f.inventory.get(CrushedCopper), initial.get(CrushedCopper));
    assert_eq!(f.inventory.get(Pipe), initial.get(Pipe));
    assert_eq!(f.inventory.get(Bronze), initial.get(Bronze));
    assert_eq!(f.inventory.get(Coal), initial.get(Coal) - 2);
    assert_eq!(f.inventory.get(Water), initial.get(Water) - 4);
    f = reload(&f);
    let b = put(&mut f, K::Boiler, 2, 0);
    assert_eq!(f.stations[&b].water_litres(), water);
    assert_eq!(f.stations[&b].fuel_coal(), fuel);
    assert!(!f.stations[&b].hot());
    let other = put(&mut f, K::Boiler, 3, 0);
    assert_eq!(f.stations[&other].water_litres(), 0.0);
    assert_eq!(f.stations[&other].fuel_coal(), 0.0);
    f.dismantle(b).unwrap();
    let h = put(&mut f, K::Hearth, 0, 0);
    assert_eq!(f.stations[&h].smelts_left(), 7);
    f.insert(h, RawCopper, 8).unwrap();
    run(&mut f, 60);
    assert_eq!(f.stations[&h].output.get(Copper), 7);
    assert_eq!(f.stations[&h].input.get(RawCopper), 1);
}

#[test]
fn in_flight_stock_has_one_owner_even_across_disconnect_or_dismantle() {
    for disconnect in [false, true] {
        let mut f = lab();
        let before = f.inventory.clone();
        let a = put(&mut f, K::IndustrialCrate, 0, 0);
        let b = put(&mut f, K::IndustrialCrate, 17, 0);
        wire(&mut f, a, b);
        f.insert(a, Iron, 20).unwrap();
        run(&mut f, 8);
        assert_eq!(f.links[0].cargo.len(), 4);
        assert_eq!(f.stations[&a].output.get(Iron), 16);
        assert_eq!(f.stations[&b].output.get(Iron), 0);
        f = reload(&f);
        if disconnect {
            f.disconnect(a, b, LinkKind::Belt).unwrap();
        }
        f.dismantle(b).unwrap();
        f.dismantle(a).unwrap();
        assert_eq!(before, f.inventory);
        assert!(f.links.is_empty());
    }
}

#[test]
fn reloading_a_steam_cut_preserves_overdue_and_in_flight_cargo() {
    let mut live = lab();
    let boiler = hot(&mut live);
    let start = live.ticks;
    let a = put(&mut live, K::Crusher, 1, 0);
    let b = put(&mut live, K::Crusher, -1, 0);
    let bin = put(&mut live, K::IndustrialCrate, 6, 1);
    for mill in [a, b] {
        wire(&mut live, boiler, mill);
        live.insert(mill, RawCopper, 2).unwrap();
    }
    let staging = put(&mut live, K::IndustrialCrate, 1, 1);
    wire(&mut live, staging, bin);
    let pack = live.inventory.clone();

    // Shared steam finishes the first batch at step 240. Fill the crate
    // after both items leave, then cut the first mill's pipe mid-batch.
    run(&mut live, 12);
    live.take_output(a, CrushedCopper, 2).unwrap();
    live.insert(staging, CrushedCopper, 2).unwrap();
    run(&mut live, 4);
    live.insert(bin, CrushedCopper, CRATE_CAPACITY).unwrap();
    live.disconnect(boiler, a, Steam).unwrap();
    run(&mut live, 1);
    assert_eq!(live.ticks, start + 340);
    // Each batch costs 1,200. Only the other mill drew steam for the last 20 ticks.
    assert_eq!(live.stations[&a].fraction(), 400. / 1_200.);
    assert_eq!(live.stations[&b].fraction(), 520. / 1_200.);
    assert_eq!(live.stations[&a].steam_used, 1_600);
    assert_eq!(live.stations[&b].steam_used, 1_720);
    let belt = live.links.iter().find(|l| l.to == bin).unwrap();
    let schedule: Vec<_> = belt
        .cargo
        .iter()
        .map(|c| (c.dispatched - start, c.arrival - start))
        .collect();
    assert_eq!(schedule, [(280, 330), (320, 370)]);

    let mut restored = reload(&live);
    for f in [&mut live, &mut restored] {
        f.collect(bin).unwrap();
        wire(f, boiler, a);
        f.tick();
        assert_eq!(f.stations[&a].steam_used, 1_605);
        assert_eq!(f.stations[&b].steam_used, 1_725);
        // The overdue item arrives at 341. The second keeps its original deadline.
        for step in 341..370 {
            assert_eq!(f.stations[&bin].output.get(CrushedCopper), 1, "step {step}");
            f.tick();
        }
        assert_eq!(f.stations[&bin].output.get(CrushedCopper), 2);
        assert!(f.links.iter().all(|l| l.cargo.is_empty()));

        // Both second batches finish before the next dispatch at step 520.
        for _ in 370..500 {
            f.tick();
        }
        assert_eq!(f.ticks, start + 500);
        assert_eq!(f.inventory, pack);
        assert_eq!(f.stations[&bin].output.get(CrushedCopper), 2);
        for (mill, tray) in [(a, 2), (b, 4)] {
            let s = &f.stations[&mill];
            assert_eq!(s.steam_used, 2_400);
            assert_eq!(s.produced, 4);
            assert!(s.input.is_empty());
            assert_eq!(s.output.get(CrushedCopper), tray);
        }
        let source = &f.stations[&boiler];
        assert_eq!(source.steam_used, 4_800);
        assert_eq!(source.water_litres(), 3.6);
        assert_eq!(source.fuel_coal(), 0.3);
        assert_eq!(source.input.get(Coal), 7);
    }
    assert_eq!(live, restored);
}

#[test]
fn fair_split_and_merge_skip_stalled_branches_and_limit_throughput() {
    let mut f = lab();
    let src = put(&mut f, K::IndustrialCrate, 0, 0);
    let split = put(&mut f, K::Splitter, 1, 0);
    let a = put(&mut f, K::IndustrialCrate, 2, 0);
    let b = put(&mut f, K::IndustrialCrate, 2, 1);
    for (x, y) in [(src, split), (split, a), (split, b)] {
        wire(&mut f, x, y);
    }
    f.insert(src, RawTin, 60).unwrap();
    run(&mut f, 60);
    assert_eq!(f.links[0].transfers, 30);
    assert_eq!(f.stations[&a].output.get(RawTin), 14);
    assert_eq!(f.stations[&b].output.get(RawTin), 14);
    f.set_paused(a, true).unwrap();
    run(&mut f, 10);
    assert_eq!(f.stations[&a].output.get(RawTin), 14);
    assert!(f.stations[&b].output.get(RawTin) >= 18);
    f.set_paused(a, false).unwrap();
    let merge = put(&mut f, K::Merger, 3, 0);
    let sink = put(&mut f, K::IndustrialCrate, 4, 0);
    for (x, y) in [(a, merge), (b, merge), (merge, sink)] {
        wire(&mut f, x, y);
    }
    f = reload(&f);
    run(&mut f, 40);
    assert!(f.links[3].transfers.abs_diff(f.links[4].transfers) <= 1);
    run(&mut f, 180);
    assert_eq!(f.stations[&sink].output.get(RawTin), 60);
    assert!(f.links.iter().all(|l| l.cargo.is_empty()));
}

#[test]
fn two_crushers_share_proportionally_then_yield_to_an_electric_turn() {
    let mut f = lab();
    let boiler = hot(&mut f);
    let a = put(&mut f, K::Crusher, 1, 0);
    let b = put(&mut f, K::Crusher, -1, 0);
    for c in [a, b] {
        wire(&mut f, boiler, c);
        f.insert(c, RawCopper, 20).unwrap();
    }
    run(&mut f, 60);
    assert_eq!(f.stations[&boiler].steam_units(), 120.0);
    for c in [a, b] {
        assert_eq!(f.stations[&c].output.get(CrushedCopper), 10);
    }
    let turbine = put(&mut f, K::Turbine, 0, 1);
    let x = put(&mut f, K::Bender, 0, 2);
    let y = put(&mut f, K::Bender, 1, 2);
    wire(&mut f, boiler, turbine);
    for press in [x, y] {
        wire(&mut f, turbine, press);
        f.insert(press, Steel, 5).unwrap();
    }
    run(&mut f, 40);
    for press in [x, y] {
        assert_eq!(f.stations[&press].output.get(SteelPlate), 1);
        assert_eq!(f.stations[&press].power_used, 6400);
    }
    assert_eq!(f.stations[&turbine].steam_units(), 40.0);
    for c in [a, b] {
        assert_eq!(f.stations[&c].steam_units(), 80.0);
    }
}

#[test]
fn blocked_work_charges_nothing_and_resumes_without_restarting() {
    let mut f = lab();
    let boiler = hot(&mut f);
    let c = put(&mut f, K::Crusher, 1, 0);
    wire(&mut f, boiler, c);
    f.insert(c, RawCopper, 40).unwrap();
    run(&mut f, 4);
    f.stations.get_mut(&c).unwrap().blocked_vent = true;
    let spent = f.stations[&boiler].steam_units();
    run(&mut f, 30);
    assert!(f.status(c).contains("Vent"));
    assert_eq!(f.stations[&boiler].steam_units(), spent);
    f.stations.get_mut(&c).unwrap().blocked_vent = false;
    run(&mut f, 316);
    assert_eq!(f.stations[&c].output.get(CrushedCopper), 64);
    assert!(f.status(c).contains("full"));
    run(&mut f, 300);
    assert_eq!(f.stations[&boiler].steam_units(), 384.0);
    f.collect(c).unwrap();
    run(&mut f, 80);
    assert_eq!(f.stations[&c].output.get(CrushedCopper), 16);
    assert_eq!(f.stations[&boiler].steam_units(), 480.0);
    assert!(!f.stations[&boiler].hot());
    f.insert(c, RawCopper, 1).unwrap();
    let saved = f.stations[&boiler].fuel_coal();
    run(&mut f, 120);
    assert_eq!(f.stations[&boiler].fuel_coal(), saved);
    assert!(f.status(c).contains("water"));
    f.insert(boiler, Water, 1).unwrap();
    run(&mut f, 130);
    assert_eq!(f.stations[&c].output.get(CrushedCopper), 18);
}

#[test]
fn deep_drill_keeps_its_reserve_but_needs_power_and_output_room() {
    let mut f = lab();
    let boiler = hot(&mut f);
    let intake = put(&mut f, K::Intake, -1, 0);
    let turbine = put(&mut f, K::Turbine, 1, 0);
    let drill = put(&mut f, K::Drill, 2, 0);
    f.set_deposit(drill, RawCopper, INFINITE_RESERVE).unwrap();
    assert!(f.set_deposit(drill, RawCopper, 1).is_err());
    assert!(f.set_deposit(drill, RawIron, INFINITE_RESERVE).is_err());
    run(&mut f, 5);
    assert_eq!(f.station_state(drill), StationState::NeedsService);
    assert_eq!(f.stations[&drill].produced, 0);

    wire(&mut f, intake, boiler);
    wire(&mut f, boiler, turbine);
    wire(&mut f, turbine, drill);
    f.set_paused(drill, true).unwrap();
    run(&mut f, 5);
    assert_eq!(f.stations[&drill].power_used, 0);
    f.set_paused(drill, false).unwrap();
    run(&mut f, 5 * BUFFER);
    assert_eq!(f.stations[&drill].output.get(RawCopper), BUFFER);
    assert_eq!(f.station_state(drill), StationState::OutputFull);
    let power = f.stations[&drill].power_used;
    run(&mut f, 10);
    assert_eq!(f.stations[&drill].power_used, power);
    f = reload(&f);
    assert_eq!(
        f.stations[&drill].deposit,
        Some((RawCopper, INFINITE_RESERVE))
    );

    let furnace = put(&mut f, K::ElectricFurnace, 3, 0);
    wire(&mut f, drill, furnace);
    run(&mut f, 10);
    assert!(f.progress.automatic_copper);
    assert!(f.stations[&drill].produced > u64::from(BUFFER));
    assert_eq!(
        f.stations[&drill].deposit,
        Some((RawCopper, INFINITE_RESERVE))
    );
    f.validate().unwrap();
}

#[test]
fn hand_transfers_cannot_forge_mining_evidence_or_delivered_coils() {
    let mut f = lab();
    let boiler = hot(&mut f);
    let turbine = put(&mut f, K::Turbine, 1, 0);
    let drill = put(&mut f, K::Drill, 2, 0);
    let storage = put(&mut f, K::IndustrialCrate, 3, 0);
    let furnace = put(&mut f, K::ElectricFurnace, 4, 0);
    let machine = put(&mut f, K::Assembler, 1, 1);
    let bench = put(&mut f, K::ResearchBench, 1, 2);
    for (a, b) in [
        (boiler, turbine),
        (turbine, drill),
        (turbine, machine),
        (storage, furnace),
        (machine, bench),
    ] {
        wire(&mut f, a, b);
    }
    f.start_order(bench).unwrap();
    f.set_deposit(drill, RawCopper, 1).unwrap();
    assert!(f.set_deposit(drill, RawCopper, INFINITE_RESERVE).is_err());
    run(&mut f, 5);
    assert!(f.set_deposit(drill, RawCopper, 1).is_err());
    f.collect(drill).unwrap();
    f.insert(storage, RawCopper, 1).unwrap();
    f.insert(machine, CopperWire, 4).unwrap();
    f.insert(machine, SteelPlate, 1).unwrap();
    run(&mut f, 15);
    assert_eq!(f.stations[&furnace].input.get(RawCopper), 1);
    assert!(!f.progress.automatic_copper);
    assert_eq!(f.stations[&machine].output.get(Coil), 1);
    assert_eq!(f.progress.coils, 0);
    assert!(f.insert(bench, Coil, 1).is_err());
    f.collect(machine).unwrap();

    // This time use two automatic ingredients but hand-carry the output.
    let wires = put(&mut f, K::IndustrialCrate, 0, 1);
    let plates = put(&mut f, K::IndustrialCrate, 2, 1);
    for c in [wires, plates] {
        wire(&mut f, c, machine);
    }
    f.disconnect(machine, bench, LinkKind::Belt).unwrap();
    f.insert(wires, CopperWire, 4).unwrap();
    f.insert(plates, SteelPlate, 1).unwrap();
    run(&mut f, 22);
    f.collect(machine).unwrap();
    let spare = put(&mut f, K::IndustrialCrate, 1, 3);
    f.insert(spare, Coil, 1).unwrap();
    wire(&mut f, spare, bench);
    f = reload(&f);
    run(&mut f, 10);
    assert_eq!(f.progress.coils, 0);
    assert_eq!(f.stations[&spare].output.get(Coil), 1);
    assert!(f.read_trace(bench).is_err());

    // Automatic delivery earns a single receipt and stops at the requested six.
    f.disconnect(spare, bench, LinkKind::Belt).unwrap();
    wire(&mut f, machine, bench);
    f.insert(wires, CopperWire, 28).unwrap();
    f.insert(plates, SteelPlate, 7).unwrap();
    run(&mut f, 100);
    assert_eq!(f.progress.coils, 6);
    assert_eq!(f.stations[&machine].output.get(Coil), 1);
    assert!(f.read_trace(bench).is_err()); // still missing production proofs
    assert_eq!(reload(&f).progress.receipts.len(), 6);
}

fn reject(f: &Factory, path: &str, bad_value: serde_json::Value) {
    let mut json = serde_json::to_value(f).unwrap();
    *json
        .pointer_mut(path)
        .unwrap_or_else(|| panic!("unknown field {path}")) = bad_value;
    let corrupted: Factory = serde_json::from_value(json).unwrap();
    assert!(corrupted.validate().is_err(), "accepted invalid {path}");
}

#[test]
fn reject_impossible_saves_before_spending_or_resuming() {
    use serde_json::json;
    let mut f = lab();
    let drill = put(&mut f, K::Drill, 0, 0);
    f.set_deposit(drill, RawCopper, 10).unwrap();
    let a = put(&mut f, K::IndustrialCrate, 1, 0);
    let b = put(&mut f, K::IndustrialCrate, 10, 0);
    f.insert(a, Coil, 4).unwrap();
    wire(&mut f, a, b);
    run(&mut f, 4);
    let valid = reload(&f);
    reject(
        &valid,
        &format!("/stations/{drill}/deposit/0"),
        json!("Coil"),
    );
    reject(
        &valid,
        &format!("/stations/{drill}/power_used"),
        json!(u64::MAX),
    );
    reject(&valid, "/inventory/Stone/count", json!(u32::MAX));
    reject(&valid, "/links/0/cargo/0/arrival", json!(40));
    reject(&valid, "/links/0/cargo/0/proof", json!({"Receipt":0}));
    reject(&valid, "/links/0/cargo/0/proof", json!("Mined"));
    reject(&valid, "/links/0/cargo/0/proof", json!({"Receipt":99}));
    reject(&valid, "/links/0/sections", json!(0));
    reject(&valid, "/links/0/transfers", json!(0));
    reject(&valid, "/progress/copper_trial", json!(false));
    reject(&valid, "/progress/electric_plates", json!(0));
    let mut invalid = valid.clone();
    let cargo = invalid.links[0].cargo.clone();
    invalid.links[0].cargo.extend(cargo);
    assert!(invalid.validate().is_err());
}

#[test]
fn reject_study_save_without_prerequisite_and_return_samples_on_cancellation() {
    let mut f = Factory::default();
    for &i in Item::ALL {
        f.inventory.add(i, 32);
    }
    put(&mut f, K::Workbench, 0, 0);
    let bench = put(&mut f, K::ResearchBench, 0, 1);
    f.progress.copper_trial = true;
    f.insert(bench, RedSample, 2).unwrap();
    f.study(bench, Study::BasicMechanics).unwrap();
    run(&mut f, 5);
    f = reload(&f);
    reject(&f, "/progress/copper_trial", serde_json::json!(false));
    f.unload(bench).unwrap();
    assert_eq!(f.inventory.get(RedSample), 32);
    f.progress.studies.extend([
        Study::BasicMechanics,
        Study::Metalworking,
        Study::PrimitiveMetallurgy,
    ]);
    f.insert(bench, RedSample, 8).unwrap();
    f.study(bench, Study::ElectricalTheory).unwrap();
    run(&mut f, 1);
    reject(
        &f,
        "/progress/studies",
        serde_json::json!(["BasicMechanics"]),
    );
    f.dismantle(bench).unwrap();
    assert_eq!(f.inventory.get(RedSample), 32);
    assert!(!f.progress.researched(Study::ElectricalTheory));
}
