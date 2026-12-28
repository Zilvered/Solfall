use super::*;
use crate::shift::build_menu::Blueprint;
use Action::{Output, Shortcut, Slot};
use Item::{Coal, Copper, Pick, RawCopper, Stone, Wood};
use MouseButton::{Left, Right};
use layout::BAR;
use solfall_sim::{HZ, StationKind, Tile};

fn drag(p: &mut Pack, path: &[Action], button: MouseButton, shift: bool) {
    p.request = None;
    p.destination = None;
    p.source = None;
    let mut mouse = ButtonInput::default();
    mouse.press(button);
    for &action in path {
        p.pointer(Some(action), &mouse, shift, 10);
        mouse.clear();
    }
    mouse.release(button);
    p.pointer(path.last().copied(), &mouse, shift, 11);
}

fn stack_pack() -> Pack {
    let mut bag = solfall_sim::Inventory::default();
    bag.add(Wood, 9);
    bag.add(Stone, 4);
    bag.add(Pick, 1);
    let mut p = Pack::default();
    p.layout.reconcile(&bag);
    p.layout.damage(2, 37);
    for i in 0..4 {
        p.layout
            .bind(i, Some(Blueprint::Station(StationKind::Hearth)))
            .unwrap();
    }
    p
}

#[test]
fn dragging_from_the_top_row_only_moves_the_released_stack_and_preserves_wear() {
    let mut p = stack_pack();
    drag(
        &mut p,
        &[Slot(2), Slot(12), Slot(22), Slot(42), Shortcut(0)],
        Left,
        false,
    );
    assert_eq!(p.layout.stock(BAR), Some(Pick));
    assert_eq!(p.layout.wear(BAR), 37);
    assert!(p.layout.blueprint(0).is_none());
    assert!(p.grab.is_none());
    for slot in [2, 12, 22, 42] {
        assert_eq!(p.layout.count(slot), 0);
    }
    drag(&mut p, &[Slot(0), Slot(10), Slot(20), Slot(1)], Left, false);
    assert_eq!(p.layout.stock(0), Some(Stone));
    assert_eq!(p.layout.count(1), 9);
    assert_eq!(p.layout.count(10) + p.layout.count(20), 0);
    assert!(p.grab.is_none());
}

#[test]
fn dragging_identical_tools_swaps_their_individual_wear() {
    let mut p = Pack::default();
    let mut bag = solfall_sim::Inventory::default();
    bag.add(Pick, 2);
    p.layout.reconcile(&bag);
    p.layout.damage(0, 7);
    p.layout.damage(1, 33);
    assert!(p.layout.assign(1, BAR));
    drag(&mut p, &[Slot(0), Slot(20), Shortcut(0)], Left, false);
    assert_eq!(p.layout.wear(0), 33);
    assert_eq!(p.layout.wear(BAR), 7);
    assert!(p.grab.is_none());
}

#[test]
fn explicit_click_and_number_replace_builds_but_locked_and_quick_moves_cannot() {
    let mut p = stack_pack();
    p.layout.toggle_lock(0);
    assert!(!p.layout.assign(0, BAR));
    assert!(p.layout.blueprint(0).is_some());
    p.layout.toggle_lock(0);
    drag(&mut p, &[Slot(0)], Left, false);
    drag(&mut p, &[Shortcut(0)], Left, false);
    assert_eq!(p.layout.count(BAR), 9);
    assert!(p.layout.assign(2, BAR + 1));
    assert_eq!(p.layout.wear(BAR + 1), 37);
    p.layout.toggle_lock(BAR + 1);
    drag(&mut p, &[Shortcut(1)], Right, false);
    assert!(!p.layout.assign(1, BAR + 1));
    assert_eq!(p.layout.wear(BAR + 1), 37);
    drag(&mut p, &[Slot(1)], Left, true);
    assert!(p.layout.blueprint(2).is_some());
    assert_eq!(p.layout.stock(BAR + 4), Some(Stone));
    drag(&mut p, &[Shortcut(2)], Right, false);
    assert!(p.layout.blueprint(2).is_none());
}

fn hearth() -> (Field, Id) {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    f.inventory.add(Stone, 8);
    f.inventory.add(RawCopper, 2);
    f.inventory.add(Coal, 1);
    let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
    f.insert(id, RawCopper, 2).unwrap();
    f.insert(id, Coal, 1).unwrap();
    for _ in 0..2 * Recipe::Copper.seconds() * HZ {
        f.tick();
    }
    field.pack.machine = Snapshot::read(f, id);
    assert_eq!(f.stations[&id].output.get(Copper), 2);
    (field, id)
}

fn execute(field: &mut Field) -> Result<(), String> {
    let Some(StationInput::Execute(action, _)) = field.pack.request.take() else {
        panic!("expected station command");
    };
    match action {
        solfall_console::Action::Inventory(command) => field
            .pack
            .inventory_action(&mut field.works.factory, command),
        _ => solfall_console::apply(&mut field.works.factory, action),
    }
}

#[test]
fn output_is_reserved_until_a_valid_drop_and_cancels_without_touching_the_ledger() {
    let (mut field, id) = hearth();
    let before = field.works.factory.clone();
    let mut z = ButtonInput::default();
    z.press(KeyCode::KeyZ);
    field.pack.keyboard(&z);
    assert!(field.pack.request.is_none());
    drag(&mut field.pack, &[Output], Left, false);
    assert!(field.pack.output_held());
    assert_eq!(field.pack.available_output(), 0);
    assert!(field.cancel_pack_gesture());
    assert_eq!(field.pack.available_output(), 2);
    assert_eq!(field.works.factory, before);
    let p = &mut field.pack;
    p.layout
        .bind(3, Some(Blueprint::Station(StationKind::Hearth)))
        .unwrap();
    drag(p, &[Output, Slot(4), Slot(24), Shortcut(3)], Left, false);
    assert_eq!(field.works.factory, before);
    assert!(p.layout.blueprint(3).is_some());
    execute(&mut field).unwrap();
    assert_eq!(field.pack.layout.count(BAR + 3), 2);
    assert!(field.pack.layout.blueprint(3).is_none());
    assert!(field.pack.grab.is_none());
    assert_eq!(field.works.factory.inventory.get(Copper), 2);
    assert!(field.works.factory.stations[&id].output.is_empty());
    assert!(field.works.factory.progress.collected_output);
}

#[test]
fn output_click_can_place_one_then_the_remainder_and_a_stale_drop_cannot_claim_another_stack() {
    let (mut field, id) = hearth();
    drag(&mut field.pack, &[Output], Left, false);
    drag(&mut field.pack, &[Slot(8)], Right, false);
    execute(&mut field).unwrap();
    assert_eq!(field.pack.grab.unwrap().amount, 1);
    assert_eq!(field.pack.layout.count(8), 1);
    drag(&mut field.pack, &[Slot(9)], Left, false);
    field.works.factory.withdraw_one(id, Copper).unwrap();
    let before = field.works.factory.clone();
    assert!(execute(&mut field).is_err());
    assert_eq!(field.works.factory, before);
    assert_eq!(field.pack.layout.count(9), 0);
    assert!(field.pack.grab.is_none());
}

#[test]
fn shift_output_skips_reserved_stacks_and_preserves_previous_products() {
    let (mut field, id) = hearth();
    let f = &mut field.works.factory;
    f.inventory.add(Copper, 3);
    f.stations.get_mut(&id).unwrap().output.add(Item::Tin, 1);
    field.pack.layout.reconcile(&f.inventory);
    field.pack.layout.toggle_lock(0);
    drag(&mut field.pack, &[Output], Left, true);
    execute(&mut field).unwrap();
    assert_eq!(field.pack.layout.count(0), 3);
    assert_eq!(field.pack.layout.count(1), 2);
    assert_eq!(field.works.factory.stations[&id].output.get(Item::Tin), 1);
}

#[test]
fn both_chests_split_real_stacks_and_reject_full_locked_and_stale_transfers() {
    for kind in [StationKind::Crate, StationKind::IndustrialCrate] {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        f.progress.studies.extend(solfall_sim::Study::ALL);
        for &(i, n) in kind.cost() {
            f.inventory.add(i, n);
        }
        let id = f.place(kind, Tile::default()).unwrap();
        f.inventory.add(Wood, 265);
        f.insert(id, Wood, 250).unwrap();
        let p = &mut field.pack;
        p.refresh_machine(f, Some(id));
        p.layout.reconcile(&f.inventory);
        assert_eq!(p.supply(3).unwrap().count, 58);
        p.layout.toggle_lock(0);
        drag(p, &[Slot(0)], Left, true);
        assert!(matches!(p.request.take(), Some(StationInput::Message(_))));
        p.layout.toggle_lock(0);
        drag(p, &[Slot(0), Slot(12), Action::Supply(8)], Left, false);
        execute(&mut field).unwrap();
        assert_eq!(field.pack.layout.count(0), 9);
        assert_eq!(field.pack.supply(8).unwrap().count, 6);
        assert_eq!(field.pack.supply(3).unwrap().count, 58);
        assert_eq!(field.works.factory.stations[&id].output.get(Wood), 256);
        drag(&mut field.pack, &[Slot(0)], Left, true);
        assert!(execute(&mut field).is_err());
        assert_eq!(field.works.factory.inventory.get(Wood), 9);
        field.pack.refresh_machine(&field.works.factory, Some(id));
        drag(&mut field.pack, &[Action::Supply(2)], Right, false);
        assert_eq!(field.pack.grab.unwrap().amount, 32);
        drag(&mut field.pack, &[Slot(4)], Left, false);
        execute(&mut field).unwrap();
        assert_eq!(field.pack.layout.count(4), 32);
        assert_eq!(field.works.factory.stations[&id].output.get(Wood), 224);
        drag(&mut field.pack, &[Action::Supply(0)], Left, true);
        execute(&mut field).unwrap();
        assert_eq!(field.works.factory.inventory.get(Wood), 105);
        assert_eq!(field.works.factory.stations[&id].output.get(Wood), 160);
        // Simulate a belt moving goods before the pending drag commits.
        drag(
            &mut field.pack,
            &[Action::Supply(1), Shortcut(0)],
            Left,
            false,
        );
        field.works.factory.collect(id).unwrap();
        let before = field.works.factory.clone();
        assert!(execute(&mut field).is_err());
        assert_eq!(field.works.factory, before);
        assert_eq!(field.pack.layout.count(BAR), 0);
    }
}

#[test]
fn chest_rearrangement_preserves_positions_and_never_claims_belt_delivery_credit() {
    use Action::Supply;
    let mut field = Field::default();
    let p = &mut field.pack;
    let f = &mut field.works.factory;
    let kind = StationKind::IndustrialCrate;
    f.progress.studies.extend(solfall_sim::Study::ALL);
    for &(i, n) in kind.cost() {
        f.inventory.add(i, n);
    }
    let id = f.place(kind, Tile::default()).unwrap();
    for (item, count) in [(Wood, 9), (Stone, 7)] {
        f.inventory.add(item, count);
        f.insert(id, item, count).unwrap();
    }
    let before = f.clone();
    p.refresh_machine(f, Some(id));
    drag(p, &[Supply(0), Supply(15)], Left, false);
    assert!(p.supply(0).is_none());
    drag(p, &[Supply(15)], Right, false);
    assert_eq!(p.in_storage(15), 4);
    drag(p, &[Supply(5)], Right, false);
    drag(p, &[Supply(6)], Left, false);
    drag(p, &[Supply(1), Supply(5)], Left, false);
    assert!(p.grab.is_none());
    assert!(p.request.is_none());
    assert_eq!(f, &before);
    p.layout = serde_json::from_slice(&serde_json::to_vec(&p.layout).unwrap()).unwrap();
    p.refresh_machine(f, Some(id));
    assert_eq!(p.supply(5).unwrap().item, Stone);
    assert_eq!(p.supply(1).unwrap().item, Wood);
    assert_eq!(p.in_storage(1), 1);
    assert_eq!(p.in_storage(6), 4);
    assert_eq!(p.in_storage(15), 4);
    // A belt can take units after a click. Even when the total would cover
    // the transfer, a different remaining stack must not be debited.
    drag(p, &[Supply(15)], Left, false);
    f.take_output(id, Wood, 4).unwrap();
    let live = f.clone();
    drag(p, &[Slot(3)], Left, false);
    assert!(execute(&mut field).is_err());
    assert_eq!(field.works.factory, live);
    assert!(field.pack.grab.is_none());
    assert_eq!(field.pack.in_storage(1), 1);
    assert_eq!(field.pack.in_storage(6), 4);
    assert_eq!(field.pack.in_storage(15), 0);
}

#[test]
fn last_crushed_ore_recipes_are_reachable_in_each_machine_dropdown() {
    use StationKind::{Crusher, ElectricFurnace, Hearth, Workbench};
    let mut field = Field::default();
    field
        .works
        .factory
        .progress
        .studies
        .extend(solfall_sim::Study::ALL);
    for (x, kind) in [Workbench, Crusher, Hearth, ElectricFurnace]
        .into_iter()
        .enumerate()
    {
        let f = &mut field.works.factory;
        for &(item, count) in kind.cost() {
            f.inventory.add(item, count);
        }
        let id = f.place(kind, Tile::new(x as i32, 0, 0)).unwrap();
        let jobs = match kind {
            Crusher => [Recipe::CrushedTin, Recipe::CrushedIron],
            Hearth | ElectricFurnace => [Recipe::SmeltCrushedTin, Recipe::SmeltCrushedIron],
            _ => continue,
        };
        for (offset, recipe) in jobs.into_iter().enumerate() {
            let p = &mut field.pack;
            p.machine = Snapshot::read(&field.works.factory, id);
            p.choose(Action::RecipeMenu, false);
            p.scroll_recipes(100);
            let row = p.recipe_count().min(machine::RECIPES) - 2 + offset;
            assert_eq!(p.listed_recipe(row), Some(recipe));
            p.choose(Action::ChooseRecipe(row), false);
            execute(&mut field).unwrap();
            let view = Snapshot::read(&field.works.factory, id).unwrap();
            assert_eq!(view.recipe, Some(recipe));
            assert_eq!(view.slots[0].item, recipe.inputs()[0].0);
            assert_eq!(view.output, Some(recipe.output().0));
        }
    }
}

#[test]
fn recipe_dropdown_preserves_steel_position_and_cannot_interrupt_work() {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    let kind = StationKind::ElectricFurnace;
    f.progress.studies.extend(solfall_sim::Study::ALL);
    for &(i, n) in kind.cost() {
        f.inventory.add(i, n);
    }
    let id = f.place(kind, Tile::default()).unwrap();
    let p = &mut field.pack;
    p.machine = Snapshot::read(f, id);
    p.choose(Action::RecipeMenu, false);
    assert_eq!(p.listed_recipe(0), Some(Recipe::Copper));
    assert_eq!(p.listed_recipe(8), Some(Recipe::Steel));
    p.choose(Action::ChooseRecipe(8), false);
    execute(&mut field).unwrap();
    assert_eq!(
        field.works.factory.stations[&id].recipe,
        Some(Recipe::Steel)
    );

    let (mut field, id) = hearth();
    let f = &mut field.works.factory;
    f.inventory.add(RawCopper, 1);
    f.insert(id, RawCopper, 1).unwrap();
    f.tick();
    field.pack.machine = Snapshot::read(f, id);
    let before = f.clone();
    field.pack.choose(Action::RecipeMenu, false);
    field.pack.choose(Action::ChooseRecipe(2), false);
    assert!(execute(&mut field).is_err());
    assert_eq!(field.works.factory, before);
}

#[test]
fn assembler_scroll_stops_at_both_ends_and_reopens_at_selected_job() {
    let mut field = Field::default();
    let f = &mut field.works.factory;
    let kind = StationKind::Assembler;
    f.progress.studies.extend(solfall_sim::Study::ALL);
    for &(i, n) in kind.cost() {
        f.inventory.add(i, n);
    }
    let id = f.place(kind, Tile::default()).unwrap();
    let p = &mut field.pack;
    p.machine = Snapshot::read(f, id);
    p.choose(Action::RecipeMenu, false);
    p.scroll_recipes(-1);
    assert_eq!(p.listed_recipe(0), Some(Recipe::Coil));
    p.choose(Action::ScrollRecipes(1), false);
    assert_eq!(p.listed_recipe(0), Some(Recipe::RedSample));
    p.scroll_recipes(100);
    let last = machine::RECIPES - 1;
    assert_eq!(p.listed_recipe(last), Some(Recipe::TinWire));
    p.choose(Action::ChooseRecipe(last), false);
    execute(&mut field).unwrap();
    let f = &field.works.factory;
    assert_eq!(f.stations[&id].recipe, Some(Recipe::TinWire));
    field.pack.machine = Snapshot::read(f, id);
    field.pack.choose(Action::RecipeMenu, false);
    assert_eq!(field.pack.listed_recipe(last), Some(Recipe::TinWire));
}
