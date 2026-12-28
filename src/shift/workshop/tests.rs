use super::*;
use solfall::console_view::ConsoleView;
use solfall_sim::{HZ, Tile};

fn input(key: KeyCode) -> ButtonInput<KeyCode> {
    let mut keys = ButtonInput::default();
    keys.press(key);
    keys
}

#[test]
fn copying_repeats_only_the_setup_and_charges_each_new_site() {
    let mut valley = Valley::new(0);
    let mut field = Field::default();
    let mut plant = Plant::default();
    let player = Player::in_valley();
    let area = Area {
        feet: player.motion.feet,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    field.works.factory.inventory.add(Item::Stone, 16);
    field.works.factory.inventory.add(Item::RawTin, 3);
    let source = field
        .works
        .place(&mut valley, area, Kind::Hearth, Vec3::X * -4., 1)
        .unwrap();
    let f = &mut field.works.factory;
    f.select(source, Recipe::Tin).unwrap();
    f.insert(source, Item::RawTin, 3).unwrap();
    f.set_paused(source, true).unwrap();
    let original = f.stations[&source].clone();
    field.target = Target::Station(source);
    let before = field.works.clone();
    assert!(field.handle_workshop(
        &input(KeyCode::KeyT),
        &player,
        &mut valley,
        &mut plant,
        &default()
    ));
    let mut repeat = input(KeyCode::KeyE);
    repeat.press(KeyCode::ShiftRight);
    field.build_station(&repeat, Vec3::X * -4., &mut valley, area, &mut plant);
    assert_eq!(field.works, before);
    assert!(field.workshop.placing);

    field.target = Target::Air;
    field.pack.layout.reconcile(&field.works.factory.inventory);
    let stone = field.pack.layout.find(Item::Stone).unwrap();
    field.pack.layout.toggle_lock(stone);
    field.build_station(&repeat, Vec3::X * 4., &mut valley, area, &mut plant);
    assert!(field.message.contains("Unlock Stone"));
    assert!(plant.candidate().is_some_and(|ghost| !ghost.valid));
    assert_eq!(field.works, before);
    field.pack.layout.toggle_lock(stone);
    field.build_station(&repeat, Vec3::X * 4., &mut valley, area, &mut plant);
    let after = field.works.clone();
    let f = &after.factory;
    let id = f.station_at(Tile::new(2, 0, 0)).unwrap();
    let copy = &f.stations[&id];
    assert_eq!(f.inventory.get(Item::Stone), 0);
    assert_eq!(f.stations[&source], original);
    assert_eq!(copy.recipe, Some(Recipe::Tin));
    assert_eq!(after.turns[&id], 1);
    assert!(!copy.paused && copy.input.is_empty() && copy.output.is_empty());
    assert!(field.workshop.placing);
    field.build_station(
        &repeat,
        Vec3::new(-4., 0., 2.),
        &mut valley,
        area,
        &mut plant,
    );
    assert!(field.message.contains("Stone"), "{}", field.message);
    assert_eq!(field.works, after);
    field.build_station(
        &input(KeyCode::Digit1),
        Vec3::ZERO,
        &mut valley,
        area,
        &mut plant,
    );
    assert!(field.workshop.copied.is_none());
    assert_eq!(field.workshop.selected(), Kind::Workbench);
    field.build_station(
        &input(KeyCode::Digit0),
        Vec3::ZERO,
        &mut valley,
        area,
        &mut plant,
    );
    assert_eq!(field.workshop.selected(), Kind::Bender);
    assert!(field.cancel_tool());
    field.works.validate(&mut valley, area).unwrap();
}

#[test]
fn placement_spends_the_free_hotbar_stack_and_moving_is_still_free() {
    use crate::shift::pack::layout::BAR;
    let mut valley = Valley::new(0);
    let mut field = Field::default();
    let mut plant = Plant::default();
    let area = Area {
        feet: valley::SPAWN,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    field.works.factory.inventory.add(Item::Wood, 68);
    let layout = &mut field.pack.layout;
    layout.reconcile(&field.works.factory.inventory);
    let wood = layout.find(Item::Wood).unwrap();
    assert!(layout.move_slot(wood + 1, BAR));
    assert_eq!(layout.count(BAR), 4);
    layout.toggle_lock(wood);
    layout.toggle_lock(BAR);
    field.workshop.choose(Kind::Workbench);
    let site = Vec3::X * 4.;
    let confirm = input(KeyCode::KeyE);
    field.build_station(&default(), site, &mut valley, area, &mut plant);
    assert!(plant.candidate().is_some_and(|ghost| !ghost.valid));
    assert!(field.workshop.note.contains("Unlock Wood with L"));
    field.build_station(&confirm, site, &mut valley, area, &mut plant);
    assert!(field.works.factory.stations.is_empty());
    assert_eq!(field.works.factory.inventory.get(Item::Wood), 68);
    field.pack.layout.toggle_lock(BAR);
    field.build_station(&default(), site, &mut valley, area, &mut plant);
    assert!(plant.candidate().is_some_and(|ghost| ghost.valid));
    field.build_station(&confirm, site, &mut valley, area, &mut plant);
    field.pack.layout.reconcile(&field.works.factory.inventory);
    assert_eq!(field.pack.layout.count(BAR), 0);
    assert_eq!(field.pack.layout.count(wood), 64);
    let id = *field.works.factory.stations.keys().next().unwrap();
    field.start_placement(id, None);
    field.build_station(&confirm, -site, &mut valley, area, &mut plant);
    assert_eq!(field.works.pose(id).unwrap().0.x, -site.x);
    assert_eq!(field.works.factory.inventory.get(Item::Wood), 64);
}

#[test]
fn a_boiler_copy_never_retrofits_the_target_hearth() {
    let mut valley = Valley::new(0);
    let mut field = Field::default();
    let mut plant = Plant::default();
    let area = Area {
        feet: valley::SPAWN,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    for (item, count) in [
        (Item::Wood, 4),
        (Item::Stone, 24),
        (Item::Casing, 2),
        (Item::Valve, 2),
    ] {
        field.works.factory.inventory.add(item, count);
    }
    let mut place = |kind, x, z| {
        field
            .works
            .place(&mut valley, area, kind, Vec3::new(x, 0., z), 0)
            .unwrap()
    };
    place(Kind::Workbench, -4., 2.);
    let boiler = place(Kind::Boiler, -4., 0.);
    let hearth = place(Kind::Hearth, 4., 0.);
    field.copy_station(boiler);
    field.target = Target::Station(hearth);
    let before = field.works.clone();
    field.build_station(
        &input(KeyCode::KeyE),
        Vec3::new(4., 0., 2.),
        &mut valley,
        area,
        &mut plant,
    );
    assert_eq!(field.works, before);
    assert!(field.workshop.note.contains("free site"));
    assert!(field.cancel_tool());
    assert!(field.workshop.copied.is_none());

    // A deliberate retrofit reuses the original stone and pays for fittings.
    let layout = &mut field.pack.layout;
    layout.reconcile(&field.works.factory.inventory);
    let casing = layout.find(Item::Casing).unwrap();
    layout.toggle_lock(casing);
    layout.toggle_lock(layout.find(Item::Stone).unwrap());
    field.workshop.choose(Kind::Boiler);
    let confirm = input(KeyCode::KeyE);
    field.build_station(&confirm, Vec3::X * 4., &mut valley, area, &mut plant);
    assert!(plant.candidate().is_some_and(|ghost| !ghost.valid));
    assert!(field.message.contains("Unlock Bronze"));
    assert_eq!(plant.candidate().unwrap().kind, Kind::Hearth);
    assert_eq!(field.works, before);
    let hint = field.workshop.instructions(&field).unwrap();
    assert!(
        hint.contains("1 Bronze casing")
            && hint.contains("1 Steam valve")
            && !hint.contains("Stone")
    );
    field.pack.layout.toggle_lock(casing);
    let obstructed = Area {
        blocked: &|_| true,
        ..area
    };
    field.build_station(
        &ButtonInput::default(),
        Vec3::X * 4.,
        &mut valley,
        obstructed,
        &mut plant,
    );
    assert!(field.workshop.note.contains("blocks the site"));
    assert!(plant.candidate().is_some_and(|ghost| !ghost.valid));
    assert_eq!(field.works, before);
    field.build_station(
        &ButtonInput::default(),
        Vec3::X * 4.,
        &mut valley,
        area,
        &mut plant,
    );
    assert_eq!(field.workshop.note, "Ready to retrofit");
    assert!(plant.candidate().is_none());
    field.build_station(&confirm, Vec3::X * 4., &mut valley, area, &mut plant);
    let f = &field.works.factory;
    assert_eq!(f.stations[&hearth].kind, Kind::Boiler);
    assert_eq!(f.inventory.get(Item::Casing), 0);
    assert_eq!(f.inventory.get(Item::Valve), 0);
    assert_eq!(f.inventory.get(Item::Stone), 8);
}

#[test]
fn a_machine_unlock_does_not_grant_all_of_its_recipes() {
    let mut f = solfall_sim::Factory::default();
    f.progress.studies.insert(Study::AutomatedAssembly);
    assert!(f.check_recipe(Kind::Assembler, Recipe::Coil).is_ok());
    assert!(f.check_recipe(Kind::Assembler, Recipe::DrillHead).is_err());
    assert!(f.check_recipe(Kind::Workbench, Recipe::Plank).is_err());
    assert!(f.check_recipe(Kind::Hearth, Recipe::TinWire).is_err());
}

#[test]
fn placement_keeps_reset_clear_and_never_spends_on_rejection() {
    let mut valley = Valley::new(0);
    let mut field = Field::default();
    let mut player = Player::in_valley();
    player.motion.feet = Vec3::X * 4.;
    field.works.factory.inventory.add(Item::Wood, 4);
    let area = Area {
        feet: player.motion.feet,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    let mut plant = Plant::default();
    field.workshop.placing = true;
    let confirm = input(KeyCode::KeyE);
    field.build_station(&confirm, valley::SPAWN, &mut valley, area, &mut plant);
    assert!(field.works.factory.stations.is_empty());
    assert_eq!(field.works.factory.inventory.get(Item::Wood), 4);
    assert!(field.message.contains("blocks"));
    field.build_station(&confirm, Vec3::X * 2., &mut valley, area, &mut plant);
    assert_eq!(field.works.factory.stations.len(), 1);
    let reset = Area {
        feet: valley::SPAWN,
        ..area
    };
    field.works.validate(&mut valley, reset).unwrap();

    // While aiming another placement at the new bench, F rotates the ghost.
    field.target = Target::Station(*field.works.factory.stations.keys().next().unwrap());
    field.workshop.placing = true;
    let rotate = input(KeyCode::KeyF);
    let mut view = ConsoleView::default();
    assert!(!field.operate_console(&mut view, &rotate, &player, &valley, &mut plant, &default()));
    assert!(field.handle_workshop(&rotate, &player, &mut valley, &mut plant, &default()));
    assert_eq!(field.workshop.turns, 1);
    assert!(!view.is_open());
}

#[test]
fn retrofit_confirmation_rechecks_a_hearth_that_just_started_smelting() {
    let mut valley = Valley::new(0);
    let player = Player::in_valley();
    let area = Area {
        feet: player.motion.feet,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    let mut field = Field::default();
    let mut plant = Plant::default();
    let mut view = ConsoleView::default();
    for (item, n) in [
        (Item::Stone, 8),
        (Item::Casing, 1),
        (Item::Valve, 1),
        (Item::Coal, 1),
        (Item::RawCopper, 1),
    ] {
        field.works.factory.inventory.add(item, n);
    }
    let id = field
        .works
        .place(&mut valley, area, Kind::Hearth, Vec3::new(-4., 0., 2.), 0)
        .unwrap();
    field.target = Target::Station(id);
    field.works.factory.auto_feed(id).unwrap();
    assert_eq!(field.works.factory.stations[&id].fraction(), 0.);
    // Prove both the site and the budget allow this upgrade before the first tick.
    field
        .works
        .clone()
        .upgrade(&valley, area, id, Kind::Boiler)
        .unwrap();

    // The loaded hearth has controls, Inputs, Firebox, then the Boiler retrofit.
    for key in [
        KeyCode::KeyI,
        KeyCode::ArrowDown,
        KeyCode::ArrowDown,
        KeyCode::ArrowDown,
    ] {
        assert!(field.operate_console(
            &mut view,
            &input(key),
            &player,
            &valley,
            &mut plant,
            &default()
        ));
    }
    assert_eq!(view.row(), 3);
    assert_eq!(field.cue, Some(solfall::sound::Cue::Button));
    field.works.tick(&mut valley);
    let before = field.works.clone();
    assert!(before.factory.stations[&id].fraction() > 0.);
    assert!(field.operate_console(
        &mut view,
        &input(KeyCode::Enter),
        &player,
        &valley,
        &mut plant,
        &default()
    ));
    assert!(
        view.notice().contains("Finish the batch"),
        "{}",
        view.notice()
    );
    assert_eq!(field.cue, Some(solfall::sound::Cue::Reject));
    assert_eq!(field.works, before);
}

#[test]
fn studying_assembly_first_still_allows_extraction_before_the_order() {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    for kind in [Kind::Workbench, Kind::ResearchBench] {
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
    }
    f.place(Kind::Workbench, Tile::new(1, 0, 1)).unwrap();
    let id = f.place(Kind::ResearchBench, Tile::new(2, 0, 1)).unwrap();
    let study = Study::PoweredExtraction;
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress
        .studies
        .extend(Study::ALL.iter().copied().filter(|s| *s != study));
    for &(item, n) in study.cost() {
        f.inventory.add(item, n);
        f.insert(id, item, n).unwrap();
    }
    let previous = input(KeyCode::BracketLeft);
    field.operate(id, &previous).unwrap();
    field.operate(id, &previous).unwrap();
    let begin = input(KeyCode::Enter);
    field.operate(id, &begin).unwrap();
    let f = &mut field.works.factory;
    assert!(!f.progress.order_active);
    assert_eq!(f.stations[&id].study, Some(study));
    for _ in 0..study.seconds() * HZ {
        f.tick();
    }
    assert!(f.progress.researched(study));
    field.operate(id, &begin).unwrap();
    assert!(field.works.factory.progress.order_active);
}

#[test]
fn crusher_rechecks_reach_before_a_transfer() {
    use solfall::console_view::StationInput;
    use solfall_console::inventory::{Command, Port, Quantity};

    let mut valley = Valley::new(0);
    let mut field = Field::default();
    let mut player = Player::in_valley();
    let area = Area {
        feet: player.motion.feet,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    for (kind, x) in [(Kind::Workbench, -4.), (Kind::Crusher, 4.)] {
        for &(k, n) in kind.cost() {
            field.works.factory.inventory.add(k, n);
        }
        let id = field
            .works
            .place(&mut valley, area, kind, Vec3::X * x, 0)
            .unwrap();
        field.target = Target::Station(id);
    }
    field.works.factory.inventory.add(Item::RawCopper, 1);
    let mut view = ConsoleView::default();
    view.use_custom_station(crate::shift::pack::supports);
    let mut plant = Plant::default();
    assert!(field.operate_console(
        &mut view,
        &input(KeyCode::KeyI),
        &player,
        &valley,
        &mut plant,
        &default()
    ));
    let id = view.custom_station_id().unwrap();
    let before = field.works.clone();
    let action = Command::Insert {
        port: Port::from(&field.works.factory.stations[&id]),
        item: Item::RawCopper,
        quantity: Quantity::One,
    };
    field.pack.request = Some(StationInput::Execute(action.into(), "Input loaded"));
    player.motion.feet = Vec3::X * 25.;
    assert!(field.operate_console(
        &mut view,
        &default(),
        &player,
        &valley,
        &mut plant,
        &default()
    ));
    assert_eq!(view.notice(), "Move closer to the station");
    assert_eq!(field.works, before);
    assert!(field.pack.request.is_none());
}

fn opening_batch(stock: &[(Item, u32)]) -> (Field, Id, Id, Id) {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    f.inventory.add(Item::Stone, 16);
    f.inventory.add(Item::Wood, 4);
    let bench = f.place(Kind::Workbench, Tile::default()).unwrap();
    let a = f.place(Kind::Hearth, Tile::new(1, 0, 0)).unwrap();
    let b = f.place(Kind::Hearth, Tile::new(-1, 0, 0)).unwrap();
    for &(i, n) in stock {
        f.inventory.add(i, n);
    }
    field.pack.layout.reconcile(&f.inventory);
    (field, bench, a, b)
}

#[test]
fn world_load_skips_reserved_stacks_and_does_not_switch_to_locked_ore() {
    use Item::*;
    let (mut field, _, a, b) =
        opening_batch(&[(RawCopper, 69), (Coal, 2), (Charcoal, 1), (RawTin, 3)]);
    let c = input(KeyCode::KeyC);
    for item in [RawCopper, Coal, RawTin] {
        let slot = field.pack.layout.find(item).unwrap();
        field.pack.layout.toggle_lock(slot);
    }
    field.operate(a, &c).unwrap();
    let f = &mut field.works.factory;
    assert_eq!(f.stations[&a].input.get(RawCopper), 5);
    assert_eq!(f.stations[&a].input.get(Charcoal), 1);
    assert_eq!(f.inventory.get(Coal), 2);
    assert_eq!(f.inventory.get(RawCopper), 64);
    assert_eq!(field.pack.unlocked_count(RawCopper), 0);
    f.select(b, Recipe::Iron).unwrap();
    let before = f.clone();
    assert!(field.operate(b, &c).is_err());
    assert_eq!(field.works.factory, before);

    let tin = field.pack.layout.find(RawTin).unwrap();
    field.pack.layout.toggle_lock(tin);
    field.operate(b, &c).unwrap();
    let station = &field.works.factory.stations[&b];
    assert_eq!(station.recipe, Some(Recipe::Tin));
    assert_eq!(station.input.get(RawTin), 3);
    assert!(field.operate(a, &c).unwrap_err().contains("with L"));
}

#[test]
fn world_collection_keys_do_not_bypass_the_machine_panel() {
    let (mut field, _, hearth, _) = opening_batch(&[(Item::Stone, 2), (Item::Plank, 4)]);
    let f = &mut field.works.factory;
    let store = f.place(Kind::Crate, Tile::new(2, 0, 0)).unwrap();
    f.insert(store, Item::Stone, 2).unwrap();
    f.stations
        .get_mut(&hearth)
        .unwrap()
        .output
        .add(Item::Copper, 1);
    let before = f.clone();
    for id in [hearth, store] {
        field.operate(id, &input(KeyCode::KeyZ)).unwrap();
        assert_eq!(field.works.factory, before);
    }
}

#[test]
fn prompt_and_craft_use_the_aimed_bench_even_when_a_remote_higher_tier_exists() {
    let (mut field, bench, ..) =
        opening_batch(&[(Item::Bronze, 4), (Item::Plank, 4), (Item::Stone, 2)]);
    let f = &mut field.works.factory;
    let advanced = f.place(Kind::MechanicalBench, Tile::new(20, 0, 0)).unwrap();
    field.workshop.bench = Kind::Workbench
        .recipes()
        .iter()
        .position(|&r| r == Recipe::Casing)
        .unwrap();
    let before = f.clone();
    field.target = Target::Station(bench);
    let prompt = field.workshop.instructions(&field).unwrap();
    let reason = field.operate(bench, &input(KeyCode::KeyC)).unwrap_err();
    assert!(reason.contains(Kind::MechanicalBench.name()));
    assert!(
        prompt.contains(&reason) && !prompt.contains("Ready"),
        "{prompt}"
    );
    assert_eq!(field.works.factory, before);
    field.target = Target::Station(advanced);
    assert!(
        field
            .workshop
            .instructions(&field)
            .unwrap()
            .contains("Ready")
    );
}

#[test]
fn world_storage_reports_only_the_unlocked_quantity_it_took() {
    let (mut field, _, _, _) = opening_batch(&[(Item::Stone, 67), (Item::Plank, 4)]);
    let id = field
        .works
        .factory
        .place(Kind::Crate, Tile::new(2, 0, 0))
        .unwrap();
    let slot = field.pack.layout.find(Item::Stone).unwrap();
    field.pack.layout.toggle_lock(slot);
    let c = input(KeyCode::KeyC);
    assert_eq!(field.operate(id, &c).unwrap(), "Stored 3 Stone");
    assert_eq!(field.pack.layout.count(slot), 64);
    assert!(field.operate(id, &c).unwrap_err().contains("Unlock"));
    let f = &field.works.factory;
    assert_eq!(f.stations[&id].output.get(Item::Stone), 3);
    assert_eq!(f.inventory.get(Item::Stone), 64);
}

#[test]
fn workshop_batch_accounts_for_both_hearths_heat_and_uncollected_output() {
    use Item::*;
    let (mut field, _, a, b) =
        opening_batch(&[(RawCopper, 13), (Coal, 6), (RawTin, 4), (RawIron, 3)]);
    let g = input(KeyCode::KeyG);
    let original = field.works.factory.clone();
    let hint = field.batch_hint(&original.stations[&a]).unwrap();
    assert!(
        hint.contains("12 Copper ore") && hint.contains("2 Coal") && hint.contains("1 ore left")
    );
    assert_eq!(original, field.works.factory);
    field.operate(a, &g).unwrap();
    let f = &mut field.works.factory;
    assert_eq!(f.inventory.get(RawCopper), 1);
    assert_eq!(f.inventory.get(Coal), 4);
    for _ in 0..HZ * 7 {
        f.tick()
    }
    let after = f.clone();
    assert!(field.operate(a, &g).is_err());
    assert!(field.operate(b, &g).is_err());
    assert_eq!(field.works.factory, after);
    field.works.factory.select(b, Recipe::Tin).unwrap();
    field.operate(b, &g).unwrap();
    let f = &mut field.works.factory;
    for _ in 0..HZ * 20 {
        f.tick()
    }
    assert_eq!(f.stations[&b].smelts_left(), 4);
    f.select(b, Recipe::Iron).unwrap();
    field.operate(b, &g).unwrap();
    let f = &field.works.factory;
    assert_eq!(f.inventory.get(Coal), 3);
    assert_eq!(f.stations[&b].input.get(RawIron), 3);
}

#[test]
fn batch_skips_locked_fuel_and_recovers_an_unfueled_load_without_extra_ore() {
    use Item::*;
    let (mut field, _, id, _) =
        opening_batch(&[(RawCopper, 13), (Coal, 2), (Charcoal, 1), (Wood, 1)]);
    let slot = field.pack.layout.find(Coal).unwrap();
    field.pack.layout.toggle_lock(slot);
    let g = input(KeyCode::KeyG);
    field.operate(id, &g).unwrap();
    let f = &mut field.works.factory;
    assert_eq!(f.stations[&id].input.get(RawCopper), 6);
    assert_eq!(f.inventory.get(Coal), 2);
    assert_eq!(field.pack.layout.count(slot), 2);
    for _ in 0..HZ * 30 {
        f.tick()
    }
    f.insert(id, RawCopper, 6).unwrap();
    field.pack.layout.reconcile(&f.inventory);
    let before = f.clone();
    assert!(field.operate(id, &g).unwrap_err().contains("fuel"));
    assert_eq!(field.works.factory, before);
    field.pack.layout.toggle_lock(slot);
    field.operate(id, &g).unwrap();
    assert_eq!(field.works.factory.inventory.get(RawCopper), 1);
    assert_eq!(field.works.factory.inventory.get(Coal), 1);
}

#[test]
fn mixing_and_casting_stop_at_four_batches_with_extra_stock() {
    use Item::*;
    let (mut field, bench, hearth, _) = opening_batch(&[(Copper, 15), (Tin, 5), (Coal, 2)]);
    field.workshop.bench = Kind::Workbench
        .recipes()
        .iter()
        .position(|&r| r == Recipe::BronzeBlend)
        .unwrap();
    let g = input(KeyCode::KeyG);
    field.operate(bench, &g).unwrap();
    let f = &mut field.works.factory;
    assert_eq!(f.inventory.get(BronzeBlend), 16);
    assert_eq!(f.inventory.get(Copper), 3);
    assert_eq!(f.inventory.get(Tin), 1);
    f.select(hearth, Recipe::Bronze).unwrap();
    field.pack.layout.reconcile(&f.inventory);
    assert!(field.operate(bench, &g).is_err());
    field.operate(hearth, &g).unwrap();
    assert_eq!(
        field.works.factory.stations[&hearth].input.get(BronzeBlend),
        16
    );
    assert!(field.operate(bench, &g).is_err());
}

#[test]
fn blocked_crusher_refuses_a_batch_without_spending_the_last_ore() {
    use Item::*;
    let (mut field, ..) = opening_batch(&[(Casing, 1), (Gear, 2), (Stone, 2), (RawCopper, 1)]);
    let f = &mut field.works.factory;
    let id = f.place(Kind::Crusher, Tile::new(0, 0, 1)).unwrap();
    f.stations.get_mut(&id).unwrap().blocked_vent = true;
    field.pack.layout.reconcile(&f.inventory);
    let before = f.clone();
    assert!(field.batch_hint(&before.stations[&id]).is_none());
    assert_eq!(
        field.operate(id, &input(KeyCode::KeyG)).unwrap_err(),
        "Vent blocked"
    );
    assert_eq!(field.works.factory, before);
}

#[test]
fn a_supplied_line_still_reports_the_local_fault_instead_of_suggesting_bulk_load() {
    use Item::*;
    let (mut field, ..) = opening_batch(&[(Casing, 1), (Gear, 2), (Stone, 2), (RawCopper, 2)]);
    let f = &mut field.works.factory;
    let id = f.place(Kind::Crusher, Tile::new(0, 0, 1)).unwrap();
    f.insert(id, RawCopper, 1).unwrap();
    f.inventory.add(CrushedCopper, 2);
    field.pack.layout.reconcile(&f.inventory);
    let g = input(KeyCode::KeyG);
    assert!(field.operate(id, &g).unwrap_err().contains("supplied"));
    field
        .works
        .factory
        .stations
        .get_mut(&id)
        .unwrap()
        .blocked_vent = true;
    let before = field.works.factory.clone();
    assert_eq!(field.operate(id, &g).unwrap_err(), "Vent blocked");
    assert_eq!(field.works.factory, before);
    field.works.factory.set_paused(id, true).unwrap();
    assert!(field.operate(id, &g).unwrap_err().contains("Resume"));
}

#[test]
fn batch_never_switches_recipe_or_loads_a_stopped_hearth_and_bulk_still_works() {
    use Item::*;
    let (mut field, _, a, _) = opening_batch(&[(RawCopper, 20), (Coal, 9), (Wood, 5)]);
    let g = input(KeyCode::KeyG);
    field.works.factory.select(a, Recipe::Tin).unwrap();
    let before = field.works.factory.clone();
    assert!(field.operate(a, &g).unwrap_err().contains("Tin ore"));
    assert_eq!(field.works.factory, before);
    field.works.factory.select(a, Recipe::Copper).unwrap();
    field.works.factory.set_paused(a, true).unwrap();
    let before = field.works.factory.clone();
    assert!(field.operate(a, &g).unwrap_err().contains("Resume"));
    assert_eq!(field.works.factory, before);
    field.works.factory.set_paused(a, false).unwrap();
    field.operate(a, &input(KeyCode::KeyC)).unwrap();
    let machine = &field.works.factory.stations[&a];
    assert_eq!(machine.input.get(RawCopper), 20);
    assert_eq!(machine.input.get(Coal), 8);
}
