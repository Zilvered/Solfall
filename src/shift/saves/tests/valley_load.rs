//! Slow, unpaced production test. The optional export is a normal, playable
//! F6 save. It contains the first 15 minutes of supplies, before test refills.
use super::*;
use solfall_sim::{
    Factory, Id,
    Item::{Charcoal, Iron, Steel},
    StationKind::{ElectricFurnace, IndustrialCrate},
};
use std::io::Write;

const BANKS: usize = 50;
const BATCH: u32 = 60;
const QUARTERS: u32 = 8;

fn steel(f: &Factory) -> u32 {
    let stored = f
        .stations
        .values()
        .map(|s| s.output.get(Steel))
        .sum::<u32>();
    let moving = f
        .links
        .iter()
        .flat_map(|l| &l.cargo)
        .filter(|c| c.item == Steel)
        .count();
    f.inventory.get(Steel) + stored + moving as u32
}

// The game normally gets these operations from the player. Pay from the kit
// and use the usual transfer checks instead of editing buffers mid-cycle.
fn resupply(f: &mut Factory, furnaces: &[Id], crates: &[Id]) {
    for &id in crates {
        f.collect(id).unwrap();
    }
    for &id in furnaces {
        f.insert(id, Iron, BATCH).unwrap();
        f.insert(id, Charcoal, BATCH).unwrap();
    }
}

fn round_trip(app: &mut App) {
    let before = app.world().resource::<Field>().works.clone();
    let layout = app.world().resource::<Field>().pack.layout.clone();
    let restores = app.world().resource::<Report>().restores;
    tap(app, F6);
    app.insert_resource(Field::default());
    tap(app, F9);
    let field = app.world().resource::<Field>();
    assert_eq!(
        app.world().resource::<Report>().restores,
        restores + 1,
        "{}",
        field.message
    );
    assert_eq!(field.works, before);
    assert_eq!(field.pack.layout, layout);
}

#[test]
#[ignore = "two simulated hours, 24 autosaves and nine manual reloads"]
fn two_hours_of_powered_production() {
    let (dir, mut app) = rig();
    let (works, valley) = crate::install::tests::loaded_valley();
    let mut field = Field { works, ..default() };
    field.pack.layout.reconcile(&field.works.factory.inventory);
    let f = &field.works.factory;
    let ids = |kind| {
        f.stations
            .values()
            .filter(|s| s.kind == kind)
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };
    let furnaces = ids(ElectricFurnace);
    let crates = ids(IndustrialCrate);
    assert_eq!((furnaces.len(), crates.len()), (BANKS, BANKS));
    let initial = steel(f);
    let start = f.ticks;
    let baseline: Vec<_> = furnaces
        .iter()
        .map(|id| f.stations[id].steps_running)
        .collect();
    // Look down the aisle from the two steel receivers to the river.
    let mut player = Player::in_valley();
    player.motion.feet = Vec3::new(0., valley::height(0., 8.), 8.);
    player.yaw = -std::f32::consts::FRAC_PI_2;
    player.pitch = -0.12;
    app.insert_resource(player);
    app.world_mut().resource_mut::<Report>().layout = 0;
    app.insert_resource(valley).insert_resource(field);
    round_trip(&mut app);
    let file = dir.0.join("manual-1.sav");
    if let Some(path) = std::env::var_os("SOLFALL_VALLEY_LOAD_SAVE") {
        let mut output =
            fs::File::create_new(&path).expect("Use a new path for the valley load save");
        output.write_all(&fs::read(&file).unwrap()).unwrap();
        output.sync_all().unwrap();
    }

    let feet = app.world().resource::<Player>().motion.feet;
    let site = app.world().resource::<Site>().clone();
    let reserve = (QUARTERS - 1) * BATCH * BANKS as u32;
    for item in [Iron, Charcoal] {
        app.world_mut()
            .resource_mut::<Field>()
            .works
            .factory
            .inventory
            .add(item, reserve);
    }
    let now = Instant::now();
    for interval in 1..=QUARTERS * 3 {
        let mut valley = app.world_mut().remove_resource::<Valley>().unwrap();
        {
            let mut field = app.world_mut().resource_mut::<Field>();
            for _ in 0..PERIOD {
                field.tick(&mut valley, feet, site.buildings());
            }
            let elapsed = u64::from(interval) * PERIOD;
            let f = &field.works.factory;
            assert_eq!(f.ticks - start, elapsed);
            for (&id, &prior) in furnaces.iter().zip(&baseline) {
                assert_eq!(
                    f.stations[&id].steps_running - prior,
                    elapsed,
                    "Furnace {id} stalled"
                );
            }
            assert_eq!(steel(f) - initial, interval * (BATCH / 3) * BANKS as u32);
            let field = &mut *field;
            field.pack.layout.reconcile(&field.works.factory.inventory);
        }
        app.insert_resource(valley);
        let saved = app.world().resource::<Report>().saved;
        app.update();
        settle(&mut app);
        assert_eq!(app.world().resource::<Report>().saved, saved + 1);
        if interval % 3 == 0 {
            round_trip(&mut app);
            if interval < QUARTERS * 3 {
                resupply(
                    &mut app.world_mut().resource_mut::<Field>().works.factory,
                    &furnaces,
                    &crates,
                );
            }
        }
    }
    let report = app.world().resource::<Report>();
    assert_eq!((report.saved, report.restores), (33, 9));
    let f = &app.world().resource::<Field>().works.factory;
    eprintln!(
        "{} steel, {} saves, {} restores, {} bytes in last manual save, {:.2?} unpaced",
        steel(f) - initial,
        report.saved,
        report.restores,
        fs::metadata(file).unwrap().len(),
        now.elapsed()
    );
}
