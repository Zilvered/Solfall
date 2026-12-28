//! Stocked steel lines for the small-factory hardware check. Only the
//! furnaces count towards the 50 processors. Each has its own utilities.
use super::*;
use solfall_sim::Recipe;

// Intake x and surveyed z coordinates in metres on layout 0. The lines
// extend inland and leave a walking aisle between adjacent rows.
const WEST: &[(i32, &[i32])] = &[
    (2, &[-56]),
    (4, &[-52, -48, -44]),
    (6, &[-40]),
    (8, &[-36, -30]),
    (10, &[-26]),
    (12, &[-18, -12]),
    (16, &[-2, 6, 10]),
    (18, &[14, 20]),
    (20, &[26, 30, 34]),
    (22, &[38]),
    (24, &[42, 46, 50]),
];

const EAST: &[(i32, &[i32])] = &[
    (18, &[-46]),
    (22, &[-42, -38, -34]),
    (24, &[-30, -26]),
    (26, &[-22, -18]),
    (28, &[-14, -8]),
    (34, &[0]),
    (36, &[4]),
    (38, &[10, 14]),
    (40, &[18]),
    (42, &[22]),
    (44, &[26, 30]),
    (46, &[34, 38, 42, 46, 54]),
    (48, &[50, 58, 62, 66, 70]),
];

fn terrace(feet: Vec3) -> Area<'static> {
    Area {
        blocked: &blocks_spawn,
        ..area(feet)
    }
}

fn line(
    works: &mut Installations,
    valley: &mut Valley,
    x: f32,
    z: f32,
    inland: f32,
) -> Result<Id, String> {
    let site = terrace(p(x + 8. * inland, z + 2.));
    let mut build =
        |kind, distance| works.place(valley, site, kind, p(x + inland * distance, z), 0);
    let intake = build(Intake, 0.)?;
    let boiler = build(Boiler, 4.)?;
    let turbine = build(Turbine, 8.)?;
    let furnace = build(ElectricFurnace, 12.)?;
    let crate_id = build(IndustrialCrate, 16.)?;
    for (from, to, kind) in [
        (intake, boiler, LinkKind::Water),
        (boiler, turbine, LinkKind::Steam),
        (turbine, furnace, LinkKind::Power),
        (furnace, crate_id, LinkKind::Belt),
    ] {
        works.connect(valley, site, from, to, kind)?;
    }
    works.factory.select(furnace, Recipe::Steel)?;
    // Half a coal to warm up, then one coal per two minutes at full load.
    works.factory.insert(boiler, Item::Coal, 61)?;
    Ok(furnace)
}

pub(crate) fn loaded_valley() -> (Installations, Valley) {
    use Item::*;
    let mut valley = Valley::new(0);
    let mut works = Installations::default();
    let progress = &mut works.factory.progress;
    progress.studies.extend(Study::ALL);
    progress.copper_trial = true;
    progress.electric_plates = 1;
    // Explicit supplied kit. Pay for the bench, all five stations per
    // line, two sections per connection and the first 15 minutes of iron.
    for (item, count) in [
        (Wood, 4),
        (Stone, 400),
        (Casing, 50),
        (Valve, 50),
        (Bronze, 100),
        (Plank, 300),
        (SteelPlate, 150),
        (Motor, 100),
        (Hull, 100),
        (TinCable, 300),
        (Circuit, 100),
        (Rotor, 50),
        (Firebrick, 400),
        (Belt, 200),
        (Pipe, 200),
        (Coal, 3050),
        (Iron, 3000),
        (Charcoal, 3000),
    ] {
        works.factory.inventory.add(item, count);
    }
    works
        .place(
            &mut valley,
            terrace(valley::SPAWN),
            Workbench,
            p(-4., 0.),
            0,
        )
        .unwrap();
    let mut furnaces = Vec::new();
    for (inland, bank) in [(-1., WEST), (1., EAST)] {
        for &(x, rows) in bank {
            for &z in rows {
                let furnace = line(&mut works, &mut valley, x as f32, z as f32, inland)
                    .unwrap_or_else(|e| panic!("Intake ({x}, {z}): {e}"));
                furnaces.push(furnace);
            }
        }
    }
    assert_eq!(furnaces.len(), 50);
    // Let real intakes fill the boilers. Delay feeding until every line
    // can start together without consuming any of the measurement batch.
    for _ in 0..120 * HZ {
        works.tick(&mut valley);
    }
    for id in furnaces {
        works.factory.insert(id, Iron, 60).unwrap();
        works.factory.insert(id, Charcoal, 60).unwrap();
    }
    assert!(works.factory.inventory.is_empty());
    let recovered = works.validate(&mut valley, terrace(p(0., 8.))).unwrap();
    assert!(recovered.is_empty(), "Lost service lines: {recovered:?}");
    (works, valley)
}

#[test]
fn fifty_powered_furnaces_deliver_on_real_belts() {
    let (mut works, mut valley) = super::loaded_valley();
    // 15 s to forge, one more to dispatch and one to cross the belt.
    for _ in 0..17 * HZ {
        works.tick(&mut valley);
    }
    for station in works.factory.stations.values() {
        match station.kind {
            ElectricFurnace => {
                assert_eq!(station.steps_running, u64::from(17 * HZ));
                assert_eq!(station.produced, 1);
            }
            IndustrialCrate => assert_eq!(station.output.get(Item::Steel), 1),
            _ => {}
        }
    }
    assert_eq!(works.factory.links.len(), 200);
    assert!(works.factory.links.iter().all(|l| l.transfers > 0));
}
