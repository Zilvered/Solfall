use super::*;
use bevy::input::keyboard::KeyCode::*;
use pack::layout::{BAR, Layout};
use solfall_sim::{Factory, StationKind::*, Tile};

fn keys(pressed: &[KeyCode]) -> ButtonInput<KeyCode> {
    let mut input = ButtonInput::default();
    for &key in pressed {
        input.press(key);
    }
    input
}

fn click(f: &mut Field, action: Action) {
    f.build_menu.click = Some(action);
    assert!(f.build_input(&default(), true));
}

#[test]
fn menu_owns_open_and_close_edges_but_never_places_or_pays() {
    let mut f = Field::default();
    f.works.factory.inventory.add(Item::Wood, 4);
    let before = f.works.clone();
    assert!(!f.build_input(&keys(&[KeyB]), false));
    assert!(f.build_input(&keys(&[KeyB]), true));
    assert!(f.build_menu_open());
    assert!(f.build_input(&keys(&[Escape, Enter]), true));
    assert!(!f.building());
    assert!(f.build_menu.consumed);
    assert!(!f.build_input(&default(), true));
    assert!(f.build_input(&keys(&[KeyB, Digit2]), true));
    assert!(f.building() && !f.build_menu_open());
    assert_eq!(f.workshop.selected(), Hearth);
    assert!(f.build_input(&keys(&[KeyB]), true));
    assert!(f.build_input(&keys(&[F9, Digit1]), true));
    assert!(!f.building());
    assert!(f.build_input(&keys(&[KeyB]), true));
    click(&mut f, Action::Card(0));
    assert!(f.building());
    assert_eq!(f.workshop.selected(), Workbench);
    assert_eq!(f.works, before);
}

#[test]
fn slot_assignment_persists_worn_tools_and_never_steals_a_locked_slot() {
    let mut f = Field::default();
    let bag = &mut f.works.factory.inventory;
    bag.add(Item::Pick, 1);
    bag.add(Item::Stone, 16);
    let l = &mut f.pack.layout;
    l.reconcile(bag);
    l.equip(Item::Pick);
    l.damage(BAR, 37);
    assert!(l.move_slot(l.find(Item::Stone).unwrap(), BAR + 1));
    l.toggle_lock(BAR + 1);
    assert!(f.build_input(&keys(&[KeyB]), true));
    click(&mut f, Action::Slot(1));
    assert!(f.build_menu.drag.is_none());
    assert!(f.build_menu.notice.contains("unlock"));
    f.build_input(&keys(&[ShiftRight, Digit2]), true);
    assert!(f.build_menu.notice.contains("Unlock"));
    assert_eq!(f.pack.layout.blueprint(1), None);
    click(&mut f, Action::Bind(0, Blueprint::Station(Hearth)));
    let mut l: Layout =
        serde_json::from_slice(&serde_json::to_vec(&f.pack.layout).unwrap()).unwrap();
    l.reconcile(&f.works.factory.inventory);
    assert_eq!(l.blueprint(0), Some(Blueprint::Station(Hearth)));
    assert_eq!(l.held(), None);
    assert_eq!(l.count(BAR + 1), 16);
    let pick = l.find(Item::Pick).unwrap();
    assert!(pick < BAR);
    assert_eq!(l.wear(pick), 37);
    assert!(!l.move_slot(pick, BAR));
    l.equip(Item::Pick);
    assert_eq!(l.hand(), BAR + 2);
    assert_eq!(l.wear(BAR + 2), 37);
    click(&mut f, Action::Clear(0));
    assert_eq!(f.pack.layout.blueprint(0), None);
    assert_eq!(f.works.factory.inventory.get(Item::Pick), 1);
}

#[test]
fn browsing_never_assigns_and_repeated_bindings_keep_the_shortcut() {
    let mut f = Field::default();
    assert!(f.build_input(&keys(&[KeyB]), true));
    click(&mut f, Action::Slot(0));
    assert!(f.build_input(&keys(&[BracketRight]), true));
    assert_eq!(f.build_menu.drag, None);
    assert_eq!(f.pack.layout.blueprint(0), None);
    let hearth = Some(Blueprint::Station(Hearth));
    assert!(f.build_input(&keys(&[ShiftLeft, Digit1]), true));
    assert_eq!(f.pack.layout.blueprint(0), hearth);
    click(&mut f, Action::Bind(0, Blueprint::Station(Hearth)));
    assert_eq!(f.pack.layout.blueprint(0), hearth);
    assert!(f.build_input(&keys(&[ShiftLeft, Digit1]), true));
    assert_eq!(f.pack.layout.blueprint(0), hearth);
    assert!(f.build_input(&keys(&[BracketLeft]), true));
    assert!(f.build_menu_open());
    assert_eq!(f.build_menu.selected(), Blueprint::Station(Workbench));
    assert!(f.build_input(&keys(&[ControlRight, Digit1]), true));
    assert_eq!(f.pack.layout.blueprint(0), None);
    assert!(f.build_menu_open());
    assert!(f.workshop.objective().is_none());
}

#[test]
fn arrow_and_shift_binding_work_for_both_categories_and_the_wheel_leaves_placement() {
    let mut f = Field::default();
    for sequence in [
        &[KeyB][..],
        &[ArrowDown],
        &[ArrowRight],
        &[ArrowRight],
        &[ShiftLeft, Digit0],
        &[Tab],
        &[Tab],
        &[ArrowLeft],
        &[ShiftRight, Digit1],
    ] {
        assert!(f.build_input(&keys(sequence), true));
        assert!(f.build_menu_open());
    }
    assert_eq!(
        f.pack.layout.blueprint(9),
        Some(Blueprint::Station(ForgeHammer))
    );
    assert_eq!(
        f.pack.layout.blueprint(0),
        Some(Blueprint::Structure(Shape::Sign, Finish::Metal))
    );
    assert!(f.build_input(&keys(&[KeyB]), true));
    assert!(!f.build_input(&default(), true));
    assert!(f.build_shortcut(&keys(&[Digit0]), 0.));
    assert!(f.building());
    assert_eq!(f.workshop.selected(), ForgeHammer);
    assert!(f.build_shortcut(&default(), -1.));
    assert!(f.build.active());
    assert!(f.build.instructions().unwrap().contains("Metal   ·   Sign"));
    assert!(f.build_shortcut(&default(), -1.));
    assert!(!f.building());
    assert_eq!(f.pack.layout.selected, 1);
}

#[test]
fn quotes_include_research_workbench_and_full_material_requirements() {
    let mut f = Factory::default();
    for &item in Item::ALL {
        f.inventory.add(item, 100);
    }
    assert!(f.can_build(Boiler).unwrap_err().contains("workbench"));
    assert!(f.can_build(Turbine).unwrap_err().contains("Study"));
    f.place(Workbench, Tile::default()).unwrap();
    f.can_build(Boiler).unwrap();
    f.place(ResearchBench, Tile::new(2, 0, 0)).unwrap();
    assert!(f.can_build(ResearchBench).unwrap_err().contains("One"));
    for page in [None, Some(Finish::Timber), Some(Finish::Metal)] {
        for i in 0..StationKind::ALL.len() {
            let Some(b) = Blueprint::at(page, i) else {
                continue;
            };
            assert!((1..=view::MATERIALS).contains(&b.cost().len()));
            let bytes = b.icon().data.unwrap();
            let solid = bytes[..64 * 64 * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 0)
                .count();
            assert!(solid > 50, "blank build card for {b:?}");
        }
    }
}

#[test]
fn old_layout_has_no_blueprints_and_a_full_pack_refuses_replacement() {
    let mut l: Layout = serde_json::from_str("{}").unwrap();
    assert!(l.builds.iter().all(Option::is_none));
    let mut f = Factory::default();
    f.inventory.add(Item::Pick, BAR as u32 + 1);
    l.reconcile(&f.inventory);
    l.equip(Item::Pick);
    l.reconcile(&f.inventory);
    let before = l.clone();
    assert!(l.bind(0, Some(Blueprint::Station(Workbench))).is_err());
    assert_eq!(l, before);
}

#[test]
fn demo_keeps_indices_but_refuses_full_game_cards_and_shortcuts() {
    let mut f = Field::default();
    f.works.factory = Factory::first_plate_demo();
    f.build_input(&keys(&[KeyB]), true);
    click(&mut f, Action::Bind(0, Blueprint::Station(Bender)));
    for (i, &kind) in StationKind::ALL.iter().enumerate() {
        assert_eq!(Blueprint::at(None, i), Some(Blueprint::Station(kind)));
        if f.works.factory.allows_station(kind) {
            continue;
        }
        click(&mut f, Action::Card(i));
        assert_eq!(f.build_menu.notice, DEMO_LIMIT);
        click(&mut f, Action::Ingredient(0));
        assert!(!f.inspect_build_cost());
        f.build_input(&keys(&[Enter]), true);
        f.build_input(&keys(&[ShiftLeft, Digit1]), true);
        assert!(f.build_menu_open() && !f.workshop.construction_aim());
        assert_eq!(f.pack.layout.blueprint(0), Some(Blueprint::Station(Bender)));
    }
    f.build_input(&keys(&[Digit0]), true);
    assert_eq!(f.workshop.selected(), Bender);
    assert!(!f.build_menu_open() && f.workshop.construction_aim());
}
