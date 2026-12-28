//! The manual run uses the same tick and inventory code as the game.
//! Keep construction, edits, and result checks outside the per-step timer.
use crate::*;
use std::time::{Duration, Instant};

const STEPS: u64 = 520;
const STOP: u64 = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scene {
    Busy,
    Starved,
    Blocked,
    Restart,
    Cut,
    Idle,
    Wake,
}

const SCENES: [Scene; 7] = [
    Scene::Busy,
    Scene::Starved,
    Scene::Blocked,
    Scene::Restart,
    Scene::Cut,
    Scene::Idle,
    Scene::Wake,
];

fn workshop(crushers: u32, scene: Scene) -> Factory {
    use StationKind::*;
    assert!(crushers.is_multiple_of(2) && (2..=50_000).contains(&crushers));
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress.studies.extend(Study::ALL);
    for &item in Item::ALL {
        f.inventory.add(item, 1024);
    }
    let bench = f.place(Workbench, Tile::new(-2, 0, 0)).unwrap();
    let pump = f.place(Intake, Tile::new(-1, 0, 0)).unwrap();
    let boiler = f.place(Boiler, Tile::default()).unwrap();
    f.connect(pump, boiler, LinkKind::Water).unwrap();
    f.insert(boiler, Item::Coal, 1).unwrap();
    // A hot tank is still half empty on the last warmup tick. Only a
    // full tank with no jobs permits both boiler and intake to rest.
    let fill = matches!(scene, Scene::Idle | Scene::Wake);
    for _ in 0..if fill { 2 * WARMUP } else { WARMUP } {
        f.tick();
    }
    assert!(f.stations[&boiler].hot());
    if fill {
        assert_eq!(f.stations[&boiler].water, 4 * LITRE);
    }
    for z in [-1, 1] {
        let mill = f.place(Crusher, Tile::new(0, 0, z)).unwrap();
        let bin = f.place(Crate, Tile::new(1, 0, z)).unwrap();
        f.connect(boiler, mill, LinkKind::Steam).unwrap();
        f.connect_reference_belt(mill, bin).unwrap();
        if !fill && scene != Scene::Starved {
            f.insert(mill, Item::RawCopper, 8).unwrap();
        }
        if matches!(scene, Scene::Blocked | Scene::Restart) {
            f.stations
                .get_mut(&mill)
                .unwrap()
                .output
                .add(Item::CrushedCopper, BUFFER);
            f.insert(bin, Item::CrushedCopper, CRATE_CAPACITY).unwrap();
        }
    }
    f.validate_reference().unwrap();

    // Copy the hot line before its first job. All copies share one Factory,
    // one link vector and one clock. The intake has only metered water.
    let template = f.clone();
    let stride = template.last_id - 1;
    for row in 1..crushers / 2 {
        let offset = row * stride;
        for mut s in template
            .stations
            .values()
            .filter(|s| s.id != bench)
            .cloned()
        {
            s.id += offset;
            s.tile.x += 4 * row as i32;
            f.stations.insert(s.id, s);
        }
        for mut l in template.links.iter().cloned() {
            l.from += offset;
            l.to += offset;
            f.links.push(l);
        }
        f.last_id += stride;
    }
    f
}

fn edit(f: &mut Factory, scene: Scene, elapsed: u64) {
    match (scene, elapsed) {
        (Scene::Wake, STOP) => {
            let mills: Vec<_> = f
                .stations
                .values()
                .filter(|s| s.kind == StationKind::Crusher)
                .map(|s| s.id)
                .collect();
            f.inventory.add(Item::RawCopper, 8 * mills.len() as u32);
            for id in mills {
                f.insert(id, Item::RawCopper, 8).unwrap();
            }
        }
        (Scene::Restart, STOP) => {
            let full: Vec<_> = f
                .stations
                .values()
                .filter(|s| !s.output.is_empty())
                .map(|s| s.id)
                .collect();
            let before = f.inventory.get(Item::CrushedCopper);
            let reclaimed = full.len() as u32 / 2 * (BUFFER + CRATE_CAPACITY);
            for id in full {
                f.collect(id).unwrap();
            }
            assert_eq!(f.inventory.get(Item::CrushedCopper), before + reclaimed);
        }
        (Scene::Cut, 120 | 160) => {
            // Disconnect the first pair mid-job. Its boiler stays hot.
            let boiler = f
                .stations
                .values()
                .find(|s| s.kind == StationKind::Boiler)
                .unwrap()
                .id;
            let pair: Vec<_> = f
                .stations
                .values()
                .filter(|s| s.kind == StationKind::Crusher)
                .take(2)
                .map(|s| s.id)
                .collect();
            for mill in pair {
                if elapsed == 120 {
                    f.disconnect(boiler, mill, LinkKind::Steam).unwrap();
                } else {
                    f.connect(boiler, mill, LinkKind::Steam).unwrap();
                }
            }
        }
        _ => {}
    }
}

fn check(f: &Factory, n: u32, scene: Scene) -> serde_json::Value {
    let n = u64::from(n);
    let (active, interrupted) = match scene {
        Scene::Busy => (n, 0),
        Scene::Starved | Scene::Blocked | Scene::Idle => (0, 0),
        Scene::Restart | Scene::Wake => (n, n),
        Scene::Cut => (n, 2),
    };
    let warmup = u64::from(WARMUP);
    // Refilling precedes consumption. The first job on a full tank uses
    // stored water, and pumping starts a step later.
    let (start, pumped) = match scene {
        Scene::Idle => (2 * warmup, 0),
        Scene::Wake => (2 * warmup, STEPS - STOP - 1),
        _ => (warmup, STEPS),
    };
    let mut working = 0;
    let mut work = 0;
    let mut produced = 0;
    let mut stored = 0;
    for s in f.stations.values() {
        match s.kind {
            StationKind::Crusher => {
                working += u64::from(s.steps_running > 0);
                work += s.steps_running;
                produced += s.produced;
                assert_eq!(s.steam_used, 5 * s.steps_running);
                assert_eq!(s.work, (s.steam_used % u64::from(s.target())) as u32);
                let tray = match (scene, s.steps_running) {
                    (Scene::Blocked, _) => BUFFER,
                    (_, 0) => 0,
                    (_, STEPS) => 1,
                    _ => 2,
                };
                assert_eq!(s.output.get(Item::CrushedCopper), tray);
                assert_eq!(s.produced, if active == 0 { 0 } else { 4 });
                let ore = if matches!(scene, Scene::Starved | Scene::Idle) {
                    0
                } else {
                    8
                };
                assert_eq!(
                    u64::from(s.input.get(Item::RawCopper)) + s.produced / 2,
                    ore
                );
            }
            StationKind::Boiler => {
                assert_eq!(u64::from(s.water) + s.steam_used, 10 * (start + pumped));
                assert_eq!(
                    u64::from(s.fuel) + s.steam_used,
                    u64::from(COAL - 5 * WARMUP)
                );
            }
            StationKind::Crate => stored += u64::from(s.output.get(Item::CrushedCopper)),
            _ => {}
        }
    }
    let mut in_flight = 0;
    for l in &f.links {
        match l.kind {
            LinkKind::Water => assert_eq!(l.transfers, start + pumped),
            LinkKind::Steam => {
                let paid = f.stations[&l.to].steps_running;
                // Reconnecting starts the link meter over, not the job.
                let prior = if scene == Scene::Cut && paid < STEPS {
                    120
                } else {
                    0
                };
                assert_eq!(l.transfers + prior, paid);
            }
            LinkKind::Belt => {
                in_flight += l.cargo.len();
                if let Some(c) = l.cargo.front() {
                    assert_eq!(c.item, Item::CrushedCopper);
                    assert_eq!((c.dispatched, c.arrival), (f.ticks, f.ticks + 10));
                }
            }
            LinkKind::Power => unreachable!(),
        }
    }
    assert_eq!(f.ticks, start + STEPS);
    assert_eq!(working, active);
    assert_eq!(work, active * STEPS - interrupted * STOP);
    assert_eq!(in_flight as u64, active - interrupted);
    let delivered = stored
        - if scene == Scene::Blocked {
            n * u64::from(CRATE_CAPACITY)
        } else {
            0
        };
    assert_eq!(delivered, 2 * active);

    // The intake may run beyond boiler warmup to fill the tank.
    let station_steps =
        f.stations.values().map(|s| s.steps_running).sum::<u64>() - n / 2 * (start + warmup);
    assert_eq!(station_steps, n / 2 * pumped + work + work / 2 + delivered);
    serde_json::json!({
        "scene": format!("{scene:?}"), "steps": STEPS, "stations": f.stations.len(),
        "links": f.links.len(), "crushers": n, "working_crushers": working,
        "mean_working_crushers": work as f64 / STEPS as f64,
        "mean_working_stations": station_steps as f64 / STEPS as f64,
        "crushed": produced, "delivered": delivered, "in_flight": in_flight,
    })
}

#[test]
fn steps_survive_mid_cycle_reload() {
    for scene in SCENES {
        const SIZE: u32 = 80;
        let mut f = workshop(SIZE, scene);
        assert!(matches!(
            transport::Supplies::for_tick(&f.links),
            transport::Supplies::Indexed(_)
        ));
        let belt = f.links.iter().find(|l| l.kind == LinkKind::Belt).unwrap();
        let (mill, bin) = (belt.from, belt.to);
        let mut continuous = f.clone();
        f.validate_reference().unwrap();
        for t in 0..STEPS {
            edit(&mut f, scene, t);
            edit(&mut continuous, scene, t);
            f.tick();
            // The uninterrupted reference always scans the live links.
            continuous.tick_with(transport::Supplies::Scan);
            let elapsed = t + 1;
            let paid = match scene {
                Scene::Busy => elapsed,
                Scene::Starved | Scene::Blocked | Scene::Idle => 0,
                Scene::Restart | Scene::Wake => elapsed.saturating_sub(STOP),
                Scene::Cut => elapsed - elapsed.saturating_sub(120).min(STOP),
            };
            assert_eq!(f.stations[&mill].steps_running, paid);
            if (279..=291).contains(&paid) {
                let belt = f.links.iter().find(|l| l.from == mill).unwrap();
                assert_eq!(belt.cargo.len(), usize::from((280..290).contains(&paid)));
                assert_eq!(
                    f.stations[&bin].output.get(Item::CrushedCopper),
                    u32::from(paid >= 290)
                );
            }
            if matches!(elapsed, STOP | 140 | 285 | 325) {
                f = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
                f.validate_reference().unwrap();
            }
            assert_eq!(f, continuous, "{scene:?} tick {t}");
        }
        check(&f, SIZE, scene);
    }
}

#[test]
fn disconnected_crushers_do_not_draw_steam_from_belts() {
    let mut f = workshop(160, Scene::Busy);
    f.links.retain(|l| l.kind == LinkKind::Belt);
    f.validate_reference().unwrap();
    let mut reference = f.clone();
    f.tick();
    reference.tick_with(transport::Supplies::Scan);
    assert_eq!(f, reference);
    assert!(f.stations.values().all(|s| s.steam_used == 0));
}

#[test]
#[ignore = "manual headless capacity measurement"]
fn measure() {
    measure_steps("auto", Factory::tick);
}

#[test]
#[ignore = "manual reference using linear utility lookups"]
fn scan() {
    measure_steps("scan", |f| f.tick_with(transport::Supplies::Scan));
}

fn measure_steps(lookup: &str, tick: impl Fn(&mut Factory)) {
    let n = std::env::var("SOLFALL_SCALE")
        .unwrap_or_else(|_| "1000".into())
        .parse()
        .expect("SOLFALL_SCALE must be an even crusher count in 2..=50000");
    let mode = std::env::var("SOLFALL_SCENE").unwrap_or_else(|_| "busy".into());
    let mut ran = false;
    for scene in SCENES {
        if mode != "all" && !mode.eq_ignore_ascii_case(&format!("{scene:?}")) {
            continue;
        }
        ran = true;
        let mut f = workshop(n, scene);
        let mut samples = Vec::with_capacity(STEPS as usize);
        for t in 0..STEPS {
            edit(&mut f, scene, t);
            let start = Instant::now();
            tick(&mut f);
            samples.push(start.elapsed());
        }
        let mut report = check(&f, n, scene);
        report["lookup"] = lookup.into();
        if matches!(scene, Scene::Restart | Scene::Wake) {
            report["wake_ns"] = (samples[STOP as usize].as_nanos() as u64).into();
        }
        samples.sort_unstable();
        let total: Duration = samples.iter().sum();
        report["steps_per_second"] = (STEPS as f64 / total.as_secs_f64()).into();
        for (key, pct) in [("median_ns", 50), ("p95_ns", 95), ("worst_ns", 100)] {
            report[key] =
                (samples[(samples.len() * pct).div_ceil(100) - 1].as_nanos() as u64).into();
        }
        println!("scale {report}");
    }
    assert!(
        ran,
        "SOLFALL_SCENE must be busy, starved, blocked, restart, cut, idle, wake or all"
    );
}
