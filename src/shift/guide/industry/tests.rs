use super::*;
use solfall_sim::{HZ, Tile};

fn install(f: &mut Factory, kind: StationKind) -> Id {
    for &(item, n) in kind.cost() {
        f.inventory.add(item, n);
    }
    f.place(kind, Tile::new(f.stations.len() as i32, 0, 0))
        .unwrap()
}

fn book(f: &Factory) -> Vec<Entry> {
    let mut field = Field::default();
    field.works.factory = f.clone();
    let entries = entries(&field);
    assert_eq!(entries.len(), if f.is_demo() { 5 } else { 12 });
    for step in &entries {
        assert!(step.action.chars().count() <= 80, "{}", step.action);
        assert!(step.detail.chars().count() <= 80, "{}", step.detail);
        assert!(step.costs.len() <= 4);
    }
    entries
}

#[test]
fn demo_finishes_on_the_press_and_leaves_the_workshop_open() {
    let mut f = Factory::first_plate_demo();
    f.progress.copper_trial = true;
    f.progress.studies.extend(f.studies());
    let before = book(&f);
    assert_eq!(before[4].title, "Electric plate");
    assert!(!before[4].done);
    f.progress.electric_plates = 1;
    let after = book(&f);
    assert!(after.iter().all(|entry| entry.done));
    assert!(after[4].action.contains("stays open"));
    assert!(after[4].detail.contains("separate saves"));
    assert!(!f.progress.order_active && !f.progress.complete);
}

#[test]
fn electrical_samples_direct_the_player_to_a_capable_bench() {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress.studies.extend(&Study::ALL[..4]);
    let table = install(&mut f, Workbench);
    install(&mut f, ResearchBench);
    f.inventory.add(Item::RedSample, 4);
    let missing = &book(&f)[5];
    assert_eq!(missing.action, "Workbench → Plank for Engineering bench");
    assert_eq!(missing.costs[0].item, Item::Plank);
    install(&mut f, EngineeringBench);
    f.dismantle(table).unwrap();
    let route = &book(&f)[5];
    assert_eq!(route.targets[0], Station(EngineeringBench));
    assert!(
        route
            .action
            .contains("engineering bench choose Electrical samples")
    );
}

#[test]
fn samples_move_from_pack_to_wells_and_only_completed_work_clears_a_study() {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    assert_eq!(book(&f)[0].costs[0].item, Item::Wood);
    let table = install(&mut f, Workbench);
    assert_eq!(book(&f)[0].costs.len(), ResearchBench.cost().len());
    let bench = install(&mut f, ResearchBench);
    let missing = &book(&f)[0];
    assert!(missing.action.contains("Mechanical samples"));
    assert_eq!(&missing.targets[..2], &[Station(Workbench), Unit(bench)]);
    let mut dismantled = f.clone();
    dismantled.dismantle(table).unwrap();
    assert!(
        book(&dismantled)[0]
            .action
            .contains("Rebuild the workbench")
    );
    dismantled.inventory.add(Item::RedSample, 2);
    assert_eq!(book(&dismantled)[0].targets[0], Unit(bench));
    f.inventory.add(Item::RedSample, 2);
    f.insert(bench, Item::RedSample, 1).unwrap();
    let before = f.clone();
    let first = &book(&f)[0];
    assert_eq!(first.targets[0], Unit(bench));
    assert_eq!((first.costs[0].have, first.costs[0].need), (2, 2));
    assert!(
        first
            .action
            .contains("Right-click the research bench, add samples")
    );
    assert_eq!(f, before);
    f.insert(bench, Item::RedSample, 1).unwrap();
    f.study(bench, Study::BasicMechanics).unwrap();
    for _ in 0..HZ {
        f.tick();
    }
    assert!(book(&f)[0].action.contains("in progress"));
    f.set_paused(bench, true).unwrap();
    assert!(book(&f)[0].action.contains("Resume"));
    f.set_paused(bench, false).unwrap();
    for _ in HZ..Study::BasicMechanics.seconds() * HZ {
        f.tick();
    }
    let pages = book(&f);
    assert!(pages[0].done && pages[0].costs.is_empty());
    assert!(!pages[1].done);
    assert_eq!(pages[1].costs[0].have, 0);
    assert!(pages[3].action.contains("Metalworking"));
}

#[test]
fn reserved_samples_are_not_credited_as_loaded_or_sent_back_for_crafting() {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    f.progress.copper_trial = true;
    install(f, Workbench);
    let bench = install(f, ResearchBench);
    f.inventory.add(Item::RedSample, 2);
    f.insert(bench, Item::RedSample, 1).unwrap();
    let layout = &mut field.pack.layout;
    layout.reconcile(&f.inventory);
    layout.toggle_lock(layout.find(Item::RedSample).unwrap());
    let basic = &entries(&field)[0];
    assert!(basic.action.contains("Unlock Mechanical sample"));
    assert_eq!(basic.costs[0].have, 1);
}

fn late() -> Factory {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    f.progress.studies.extend(&Study::ALL[..4]);
    install(&mut f, Workbench);
    install(&mut f, ResearchBench);
    f
}

#[test]
fn hammer_plate_never_satisfies_the_bender_gate() {
    let mut f = late();
    let furnace = install(&mut f, FirebrickFurnace);
    f.inventory.add(Item::SteelPlate, 1);
    // Steel and wire made and spent earlier cannot pay today's bill.
    f.progress.steel = 100;
    f.progress.wire = 100;
    let pages = book(&f);
    assert!(!pages[4].done);
    assert!(pages[5].action.contains("bender"));
    // The furnace cannot run alone. Its iron and charcoal still need a hearth.
    assert_eq!(pages[4].targets[0], Resource(Item::Stone));
    assert!(pages[4].detail.contains("Rebuild a hearth"));
    assert_eq!(pages[4].targets[1], Unit(furnace));
    for &(item, n) in Recipe::Steel.inputs() {
        f.inventory.add(item, n * 27);
    }
    assert_eq!(book(&f)[4].targets[0], Unit(furnace));
    // 19 more plates, seven two-rod batches and the actual press ingot.
    assert_eq!(pages[4].costs[0].need, 27);
    f.inventory.add(Item::Motor, 2);
    // Six fewer rods saves three steel ingots.
    assert_eq!(book(&f)[4].costs[0].need, 24);
    f.inventory.add(Item::Steel, 24);
    assert!(book(&f)[4].action.contains(ForgeHammer.name()));
    f.progress.electric_plates = 1;
    let pages = book(&f);
    assert!(pages[4].done);
    assert!(pages[5].costs.iter().all(|c| c.need == 4));
    assert_eq!(pages[5].costs.len(), 2);
}

#[test]
fn installed_turbine_does_not_hide_the_missing_bench_or_spend_its_parts_twice() {
    let mut f = late();
    install(&mut f, Turbine);
    for &(item, n) in Bender.cost() {
        if item != Item::Piston {
            f.inventory.add(item, n);
        }
    }
    f.inventory.add(Item::Steel, 1);
    assert!(book(&f)[4].action.contains("wiremill"));
    f.inventory.add(Item::CopperWire, 2);
    assert_eq!(
        book(&f)[4].action,
        "Workbench → Plank for Engineering bench"
    );
    install(&mut f, EngineeringBench);
    assert!(book(&f)[4].action.contains("Piston"));
    f.inventory.add(Item::Piston, 1);
    assert!(book(&f)[4].action.contains("Build the LV bender"));
}

#[test]
fn a_loaded_press_tracks_the_linked_suppliers_through_recovery_and_completion() {
    let mut f = late();
    install(&mut f, Boiler);
    let boiler = install(&mut f, Boiler);
    let turbine = install(&mut f, Turbine);
    let press = install(&mut f, Bender);
    f.inventory.add(Item::Steel, 1);
    f.insert(press, Item::Steel, 1).unwrap();
    let link = &book(&f)[4];
    assert!(link.action.contains("cable"));
    assert_eq!(link.targets[0], Unit(turbine));
    assert_eq!(link.costs[0].need, 1);
    f.inventory.add(Item::TinCable, 1);
    f.connect(turbine, press, LinkKind::Power).unwrap();
    install(&mut f, Turbine);
    assert!(book(&f)[4].action.contains("Steam pipe"));
    f.inventory.add(Item::Pipe, 1);
    f.connect(boiler, turbine, LinkKind::Steam).unwrap();
    f.set_paused(turbine, true).unwrap();
    assert_eq!(book(&f)[4].targets[0], Unit(turbine));
    f.set_paused(turbine, false).unwrap();
    f.stations.get_mut(&boiler).unwrap().blocked_vent = true;
    assert!(book(&f)[4].action.contains("chimney"));
    f.stations.get_mut(&boiler).unwrap().blocked_vent = false;
    assert!(book(&f)[4].action.contains("water pail"));
    f.inventory.add(Item::Pail, 1);
    assert_eq!(book(&f)[4].targets, [Resource(Item::Water), Unit(boiler)]);
    f.inventory.add(Item::Water, 4);
    f.insert(boiler, Item::Water, 4).unwrap();
    let cold = &book(&f)[4];
    assert_eq!(cold.targets[0], Unit(boiler));
    assert!(cold.action.contains("coal"));
    f.inventory.add(Item::Coal, 2);
    f.insert(boiler, Item::Coal, 2).unwrap();
    assert!(book(&f)[4].action.contains("warming"));
    for _ in 0..121 * HZ {
        f.tick();
    }
    assert!(book(&f)[4].action.contains("Pressing"));
    for _ in 0..10 * HZ {
        f.tick();
    }
    assert!(book(&f)[4].done);
}

#[test]
fn grinding_samples_checks_the_steam_path_before_sending_players_to_the_bench() {
    let mut f = Factory::default();
    f.progress.copper_trial = true;
    install(&mut f, Workbench);
    install(&mut f, ResearchBench);
    let boiler = install(&mut f, Boiler);
    let crusher = install(&mut f, Crusher);
    f.inventory.add(Item::Bronze, 1);
    f.inventory.add(Item::Paper, 1);
    // Missing pipe points to a bench. Once paid for, show the two actual ends.
    assert_eq!(book(&f)[0].targets[0], Station(Workbench));
    f.inventory.add(Item::Pipe, 1);
    assert_eq!(book(&f)[0].targets, [Unit(boiler), Unit(crusher)]);
    f.connect(boiler, crusher, LinkKind::Steam).unwrap();
    f.set_paused(crusher, true).unwrap();
    assert_eq!(book(&f)[0].targets[0], Unit(crusher));
    f.inventory.add(Item::CoalDust, 1);
    assert!(book(&f)[0].action.contains("Mechanical samples"));
}

#[test]
fn the_hud_names_the_station_holding_an_lv_component() {
    let mut f = late();
    let crate_id = install(&mut f, StationKind::Crate);
    f.inventory.add(Item::Piston, 1);
    f.insert(crate_id, Item::Piston, 1).unwrap();
    let guide = &book(&f)[4];
    assert_eq!(guide.targets[0], Unit(crate_id));
    assert_eq!(guide.action, "Storage crate · Take Piston for the LV line.");
}

#[test]
fn steel_inside_the_hammer_does_not_send_the_player_back_to_the_furnace() {
    let mut f = late();
    let boiler = install(&mut f, Boiler);
    let hammer = install(&mut f, ForgeHammer);
    f.inventory.add(Item::Steel, 28);
    f.insert(hammer, Item::Steel, 28).unwrap();
    let reserve = &book(&f)[4];
    assert_eq!(reserve.targets[0], Unit(hammer));
    assert_eq!(
        reserve.action,
        "Steam hammer · Take 1 steel back for the LV bender."
    );
    f.take_input(hammer, Item::Steel).unwrap();
    f.inventory.add(Item::Pipe, 1);
    assert_eq!(book(&f)[4].targets, [Unit(boiler), Unit(hammer)]);
}

#[test]
fn installed_press_recovers_spare_or_committed_steel_from_a_paused_hammer() {
    let mut line = late();
    let hammer = install(&mut line, ForgeHammer);
    let boiler = install(&mut line, Boiler);
    let turbine = install(&mut line, Turbine);
    let press = install(&mut line, Bender);
    line.inventory.add(Item::Pipe, 2);
    line.inventory.add(Item::TinCable, 1);
    line.connect(boiler, hammer, LinkKind::Steam).unwrap();
    line.connect(boiler, turbine, LinkKind::Steam).unwrap();
    line.connect(turbine, press, LinkKind::Power).unwrap();
    for item in [Item::Water, Item::Coal] {
        line.inventory.add(item, 1);
        line.insert(boiler, item, 1).unwrap();
    }
    for _ in 0..120 * HZ {
        line.tick();
    }
    for count in [1, 2] {
        let mut f = line.clone();
        f.inventory.add(Item::Steel, count);
        f.insert(hammer, Item::Steel, count).unwrap();
        for _ in 0..HZ {
            f.tick();
        }
        f.set_paused(hammer, true).unwrap();
        let held = f.stations[&hammer].fraction();
        assert!(held > 0.);
        let guide = &book(&f)[4];
        assert_eq!(guide.targets[0], Unit(hammer));
        if count == 1 {
            assert!(guide.detail.starts_with("Click Cancel batch"));
            assert!(f.take_input(hammer, Item::Steel).is_err());
            f.unload(hammer).unwrap();
            assert_eq!(f.stations[&hammer].fraction(), 0.);
        } else {
            assert!(guide.detail.starts_with("Right-click"));
            f.take_input(hammer, Item::Steel).unwrap();
            assert_eq!(f.stations[&hammer].fraction(), held);
        }
        assert_eq!(f.inventory.get(Item::Steel), 1);
        let next = &book(&f)[4];
        assert_eq!(next.targets[0], Unit(press));
        assert!(next.action.contains("add one steel ingot"));
    }
}

#[test]
fn a_busy_socket_points_to_the_loose_end_before_spending_more_pipe() {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    *f = late();
    let boiler = install(f, Boiler);
    let crusher = install(f, Crusher);
    let turbine = install(f, Turbine);
    let press = install(f, Bender);
    f.inventory.add(Item::Steel, 1);
    f.insert(press, Item::Steel, 1).unwrap();
    f.inventory.add(Item::Pipe, 1);
    f.connect(boiler, crusher, LinkKind::Steam).unwrap();
    f.inventory.add(Item::TinCable, 1);
    f.connect(turbine, press, LinkKind::Power).unwrap();
    for id in [boiler, crusher, turbine, press] {
        field.works.levels.insert(id, 0.);
        field.works.turns.insert(id, 0);
    }
    let blocked = plate(&field);
    assert_eq!(blocked.targets[0], Unit(turbine));
    assert!(blocked.action.contains("outlet busy"));
    assert!(blocked.costs.is_empty());
}
