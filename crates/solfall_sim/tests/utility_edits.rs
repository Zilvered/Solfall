//! Edit live routes between ticks. Keep the cut, reload and first paid step
//! observable separately so a late catch-up cannot hide a stale connection.
use LinkKind::{Belt, Power, Steam, Water};
use StationKind::{Bender, Boiler, Crusher, IndustrialCrate, Intake, Turbine, Workbench};
use solfall_sim::{Factory, HZ, Id, Item, LinkKind, StationKind, Study, Tile};

const WARMUP: u64 = 120 * HZ as u64;
const BATCH: u64 = 10 * HZ as u64;

fn advance(f: &mut Factory, steps: u64) {
    for _ in 0..steps {
        f.tick();
    }
}

fn reload(f: &Factory) -> Factory {
    let saved = serde_json::to_vec(f).unwrap();
    let restored: Factory = serde_json::from_slice(&saved).unwrap();
    restored.validate().unwrap();
    assert_eq!(&restored, f);
    restored
}

fn hot_boiler(f: &mut Factory, site: Tile) -> Id {
    let b = f.place(Boiler, site).unwrap();
    f.insert(b, Item::Water, 1).unwrap();
    f.insert(b, Item::Coal, 2).unwrap();
    advance(f, WARMUP);
    assert!(f.stations[&b].hot());
    b
}

fn workshop(plates: u32) -> (Factory, Id, Id, Id) {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1; // Material Handling already earned.
    f.progress.studies.extend(Study::ALL);
    for &item in Item::ALL {
        f.inventory.add(item, 4096);
    }
    f.place(Workbench, Tile::new(-1, 0, 0)).unwrap();
    let b = hot_boiler(&mut f, Tile::default());
    let turbine = f.place(Turbine, Tile::new(1, 0, 0)).unwrap();
    let press = f.place(Bender, Tile::new(2, 0, 0)).unwrap();
    f.insert(press, Item::Steel, plates).unwrap();
    (f, b, turbine, press)
}

// Unloaded turbines increase the link count without drawing steam.
fn idle_branches(f: &mut Factory, boiler: Id, count: i32) {
    for i in 0..count {
        let idle = f.place(Turbine, Tile::new(i % 16, 0, 2 + i / 16)).unwrap();
        f.connect(boiler, idle, Steam).unwrap();
    }
}

fn meter(f: &Factory, from: Id, to: Id, transfers: u64, last: u64) {
    let link = f
        .links
        .iter()
        .find(|l| (l.from, l.to) == (from, to))
        .unwrap();
    assert_eq!(
        (link.transfers, link.last_tick),
        (transfers, last),
        "{link:?}"
    );
}

fn press_work(f: &Factory, press: Id, steps: u64) {
    let s = &f.stations[&press];
    let plates = steps / BATCH;
    assert_eq!(s.steps_running, steps);
    assert_eq!(s.power_used, 32 * steps);
    assert_eq!(s.fraction(), (steps % BATCH) as f32 / BATCH as f32);
    assert_eq!(s.produced, plates);
    assert_eq!(s.output.get(Item::SteelPlate), plates as u32);
    assert_eq!(f.progress.electric_plates, 1 + plates);
}

// Compare balances in hundredths of a steam unit. Include unopened coal
// so a second charge cannot hide behind the same fractional fuel gauge.
fn boiler_balance(f: &Factory, id: Id, steam: u64, water: u32, fuel: u32) {
    let b = &f.stations[&id];
    assert_eq!(b.steam_used, steam);
    assert_eq!(b.water_litres(), water as f32 / 12_000.);
    assert_eq!(b.input.get(Item::Coal), fuel / 24_000);
    assert_eq!(b.fuel_coal(), (fuel % 24_000) as f32 / 24_000.);
}

#[test]
fn cutting_power_after_belt_removal_preserves_the_press_across_reload() {
    let (mut live, b, turbine, press) = workshop(1);
    let src = live.place(IndustrialCrate, Tile::new(0, 0, 1)).unwrap();
    let dst = live.place(IndustrialCrate, Tile::new(1, 0, 1)).unwrap();
    live.insert(src, Item::Stone, 1).unwrap();
    live.connect(src, dst, Belt).unwrap();
    live.connect(b, turbine, Steam).unwrap();
    live.connect(turbine, press, Power).unwrap();
    idle_branches(&mut live, b, 158);
    assert_eq!(live.links.len(), 161);
    advance(&mut live, 40);
    // Removing a loaded belt shifts both utility indices while the press runs.
    assert_eq!(live.links[0].cargo.len(), 1);
    live.disconnect(src, dst, Belt).unwrap();
    assert_eq!(live.links.len(), 160);
    live.tick();
    press_work(&live, press, 41);
    meter(&live, b, turbine, 41, live.ticks);
    meter(&live, turbine, press, 41, live.ticks);

    live.disconnect(turbine, press, Power).unwrap();
    assert_eq!(live.links.len(), 159);
    let mut restored = reload(&live);
    for f in [&mut live, &mut restored] {
        let cut = f.ticks;
        advance(f, BATCH);
        press_work(f, press, 41);
        assert_eq!(f.stations[&press].input.get(Item::Steel), 1);
        meter(f, b, turbine, 41, cut);
        boiler_balance(f, b, 410, 11_590, 35_590);

        f.connect(turbine, press, Power).unwrap();
        assert_eq!(f.links.len(), 160);
        meter(f, turbine, press, 0, 0);
        f.tick();
        press_work(f, press, 42);
        meter(f, turbine, press, 1, f.ticks);
        advance(f, (BATCH - 1) - 42);
        press_work(f, press, BATCH - 1);
        f.tick();
        let finished = f.ticks;
        f.tick();
        press_work(f, press, BATCH);
        assert_eq!(f.stations[&press].input.get(Item::Steel), 0);
        assert_eq!(f.stations[&turbine].power_used, 6_400);
        meter(f, b, turbine, BATCH, finished);
        meter(f, turbine, press, BATCH - 41, finished);
        boiler_balance(f, b, 2_000, 10_000, 34_000);
    }
    assert_eq!(live, restored);
}

#[test]
fn reordering_links_and_replacing_a_source_without_resizing_updates_the_next_tick() {
    let (mut f, a, turbine, press) = workshop(1);
    // Both boilers are one pipe section from this turbine.
    let b = hot_boiler(&mut f, Tile::new(1, 0, -1));
    f.connect(a, turbine, Steam).unwrap();
    f.connect(turbine, press, Power).unwrap();
    idle_branches(&mut f, a, 160);
    f.tick();

    f.links.swap(0, 2); // Active steam trades places with an idle run.
    f.tick();
    meter(&f, a, turbine, 2, f.ticks);
    f.links.reverse();
    f.tick();
    meter(&f, a, turbine, 3, f.ticks);
    meter(&f, turbine, press, 3, f.ticks);
    boiler_balance(&f, a, 30, 11_970, 35_970);
    boiler_balance(&f, b, 0, 12_000, 36_000);

    // The public link keeps its meter when only its source changes.
    f.links.iter_mut().find(|l| l.to == turbine).unwrap().from = b;
    f.tick();
    press_work(&f, press, 4);
    meter(&f, b, turbine, 4, f.ticks);
    meter(&f, turbine, press, 4, f.ticks);
    boiler_balance(&f, a, 30, 11_970, 35_970);
    boiler_balance(&f, b, 10, 11_990, 35_990);
    for idle in f.links.iter().filter(|l| l.from == a) {
        assert_eq!((idle.transfers, idle.last_tick), (0, 0));
    }
    f.validate().unwrap();
}

#[test]
fn rerouted_steam_keeps_the_crusher_running_through_a_turbine_swap() {
    let (mut f, a, turbine, press) = workshop(1);
    let b = hot_boiler(&mut f, Tile::new(3, 0, 0));
    let crusher = f.place(Crusher, Tile::new(0, 0, 1)).unwrap();
    f.insert(crusher, Item::RawCopper, 1).unwrap();
    f.connect(a, turbine, Steam).unwrap();
    f.connect(a, crusher, Steam).unwrap();
    f.connect(turbine, press, Power).unwrap();
    idle_branches(&mut f, a, 160);
    advance(&mut f, 17);
    press_work(&f, press, 17);
    assert_eq!(f.stations[&crusher].steam_used, 0);

    f.disconnect(a, turbine, Steam).unwrap();
    f.tick();
    press_work(&f, press, 17);
    assert_eq!(f.stations[&crusher].steam_used, 6);
    f.connect(b, turbine, Steam).unwrap();
    f.tick();
    press_work(&f, press, 18);
    meter(&f, b, turbine, 1, f.ticks);
    f.set_paused(turbine, true).unwrap();
    f.tick();
    press_work(&f, press, 18);
    meter(&f, b, turbine, 1, f.ticks - 1);
    boiler_balance(&f, b, 10, 11_990, 35_990);
    f.set_paused(turbine, false).unwrap();
    f.tick();
    press_work(&f, press, 19);

    f.dismantle(turbine).unwrap();
    f.tick();
    press_work(&f, press, 19);
    boiler_balance(&f, b, 20, 11_980, 35_980);
    let replacement = f.place(Turbine, Tile::new(1, 0, 0)).unwrap();
    // Dismantling leaves a gap in the station IDs.
    assert!(replacement as usize > f.stations.len());
    f.connect(b, replacement, Steam).unwrap();
    f.connect(replacement, press, Power).unwrap();
    f.tick();
    press_work(&f, press, 20);
    meter(&f, replacement, press, 1, f.ticks);
    assert_eq!(f.stations[&crusher].steam_used, 36);

    // The press has 20 paid steps and the crusher has six.
    let press_finished = f.ticks + (BATCH - 20);
    advance(&mut f, BATCH - 6);
    press_work(&f, press, BATCH);
    assert_eq!(f.stations[&crusher].output.get(Item::CrushedCopper), 2);
    meter(&f, a, crusher, BATCH, f.ticks);
    meter(&f, b, replacement, BATCH - 19, press_finished);
    meter(&f, replacement, press, BATCH - 19, press_finished);
    // The first boiler paid for 17 electric steps, then the whole crusher job.
    boiler_balance(&f, a, 1_370, 10_630, 34_630);
    boiler_balance(&f, b, 1_830, 10_170, 34_170);
}

#[test]
fn a_cut_water_line_drains_the_tank_then_reheats_before_power_returns() {
    let (mut f, b, turbine, press) = workshop(7);
    let inlet = f.place(Intake, Tile::new(0, 0, 1)).unwrap();
    f.connect(b, turbine, Steam).unwrap();
    f.connect(inlet, b, Water).unwrap();
    f.connect(turbine, press, Power).unwrap();
    f.tick();
    meter(&f, inlet, b, 1, f.ticks);
    f.disconnect(inlet, b, Water).unwrap();

    // One stored litre pays for exactly six more batches. The last tick
    // opens the second coal and leaves one step of work in the seventh plate.
    advance(&mut f, 6 * BATCH - 1);
    boiler_balance(&f, b, 12_000, 10, 24_000);
    f.tick();
    assert!(!f.stations[&b].hot());
    let dry = f.ticks;
    f.set_paused(inlet, true).unwrap();
    f.connect(inlet, b, Water).unwrap();
    let mut f = reload(&f);
    f.tick();
    meter(&f, inlet, b, 0, 0);
    boiler_balance(&f, b, 12_010, 0, 23_990);

    f.set_paused(inlet, false).unwrap();
    f.tick();
    meter(&f, inlet, b, 1, f.ticks);
    boiler_balance(&f, b, 12_010, 10, 23_985);
    assert_eq!(f.stations[&b].fraction(), 1. / WARMUP as f32);
    advance(&mut f, WARMUP - 1);
    assert!(f.stations[&b].hot());
    press_work(&f, press, 1_201);
    meter(&f, turbine, press, 1_201, dry);
    boiler_balance(&f, b, 12_010, 24_000, 11_990);
    f.tick();
    press_work(&f, press, 1_202);
    meter(&f, inlet, b, WARMUP + 1, f.ticks);
    meter(&f, turbine, press, 1_202, f.ticks);
    meter(&f, b, turbine, 1_202, f.ticks);
    boiler_balance(&f, b, 12_020, 24_000, 11_980);
}
