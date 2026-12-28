//! Controller-level checks using Bevy input edges and the same operator actions as play.
use super::{ConsoleView, Intent, StationInput, Tab};
use bevy::prelude::{
    ButtonInput, KeyCode,
    KeyCode::{Digit1, Digit2, Digit4, Enter, Equal, Escape, Minus},
};
use solfall_console::{Action, apply, routing, station};
use solfall_sim::{Factory, HZ, Id, Item, LinkKind, Recipe, StationKind as K, Study, Tile};

fn install(f: &mut Factory, kind: K) -> Id {
    for &(item, n) in kind.cost() {
        f.inventory.add(item, n);
    }
    f.place(kind, Tile::new(f.stations.len() as i32, 0, 0))
        .unwrap()
}

fn hit(key: KeyCode) -> ButtonInput<KeyCode> {
    let mut keys = ButtonInput::default();
    keys.press(key);
    keys
}

fn submit(view: &mut ConsoleView, f: &mut Factory, intent: Option<Intent>) {
    let Some(Intent::Execute(action)) = intent else {
        panic!("Expected an operator action, got {intent:?}");
    };
    let outcome = apply(f, action);
    assert!(outcome.is_ok(), "{action:?} · {outcome:?}");
    view.feedback(f, outcome);
}

#[test]
fn held_enter_triggers_one_pause_and_one_transfer() {
    let mut f = Factory::default();
    let id = install(&mut f, K::Crate);
    f.inventory.add(Item::Stone, 2);
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();

    let mut enter = hit(Enter);
    let pause = view.input(&f, &enter);
    submit(&mut view, &mut f, pause);
    assert!(f.stations[&id].paused);
    assert!(view.notice().contains("Pause"));
    enter.clear(); // Next frame, same key physically held.
    assert!(enter.pressed(Enter));
    assert_eq!(view.input(&f, &enter), None);
    assert!(f.stations[&id].paused);

    let resume = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, resume);
    assert!(!f.stations[&id].paused);
    assert_eq!(view.input(&f, &hit(Digit2)), None);
    assert_eq!(view.tab(), Some(Tab::Inventory));
    let transfer = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, transfer);
    assert_eq!(view.input(&f, &enter), None);
    assert_eq!(f.inventory.get(Item::Stone), 1);
    assert_eq!(f.stations[&id].output.get(Item::Stone), 1);
}

#[test]
fn holding_start_does_not_cancel_the_new_study() {
    let mut f = Factory::default();
    install(&mut f, K::Workbench);
    let id = install(&mut f, K::ResearchBench);
    f.progress.copper_trial = true;
    f.inventory.add(Item::RedSample, 2);
    f.auto_feed(id).unwrap();
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    assert_eq!(view.input(&f, &hit(Digit4)), None);

    let mut enter = hit(Enter);
    let start = view.input(&f, &enter);
    submit(&mut view, &mut f, start);
    enter.clear();
    assert_eq!(view.input(&f, &enter), None);
    assert_eq!(f.stations[&id].study, Some(Study::BasicMechanics));
    assert_eq!(f.inventory.get(Item::RedSample), 0);

    // A second press may pause the study, but cannot erase its progress.
    f.tick();
    let pause = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, pause);
    assert!(f.stations[&id].paused);
    assert!(f.stations[&id].fraction() > 0.);
    view.close();
    view.open(&f, id).unwrap();
    view.input(&f, &hit(Digit4));
    let resume = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, resume);
    assert!(!f.stations[&id].paused);
    assert_eq!(f.stations[&id].study, Some(Study::BasicMechanics));
    view.input(&f, &hit(KeyCode::ArrowDown));
    let cancel = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, cancel);
    assert_eq!(f.stations[&id].study, None);
    assert_eq!(f.inventory.get(Item::RedSample), 2);
}

#[test]
fn demo_research_ignores_order_shortcuts_and_keeps_pause_after_loading() {
    let mut f = Factory::first_plate_demo();
    install(&mut f, K::Workbench);
    let id = install(&mut f, K::ResearchBench);
    f.progress.copper_trial = true;
    f.inventory.add(Item::RedSample, 2);
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    view.input(&f, &hit(Digit4));
    assert_eq!(view.row(), 1);
    view.input(&f, &hit(KeyCode::Digit5));
    assert_eq!(view.tab(), Some(Tab::Research));
    view.screen.as_mut().unwrap().pointer = Some(super::Control::Tab(Tab::Order));
    view.input(&f, &ButtonInput::default());
    assert_eq!(view.tab(), Some(Tab::Research));
    view.restrict_pack_costs(|_| 0);
    assert_eq!(view.input(&f, &hit(Enter)), None);
    assert!(view.notice().contains("Unlock"));
    view.input(&f, &hit(Digit1));
    view.input(&f, &hit(Digit4));
    let fill = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, fill);
    assert_eq!(view.row(), 2);
    let start = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, start);
    let pause = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, pause);
    assert!(f.stations[&id].paused);
    assert_eq!(f.stations[&id].study, Some(Study::BasicMechanics));
    assert_eq!(f.stations[&id].input.get(Item::RedSample), 2);
    view.input(&f, &hit(KeyCode::PageDown));
    assert_eq!(view.row(), 5);
    view.input(&f, &hit(KeyCode::PageUp));
    assert_eq!(view.row(), 2);
}

#[test]
fn research_keeps_the_selected_branch_when_loading_and_advances_only_on_completion() {
    use super::{
        Control,
        research::{CONTROLS, FIRST},
    };
    use solfall_console::research::Command;
    let mut f = Factory::default();
    install(&mut f, K::Workbench);
    let id = install(&mut f, K::ResearchBench);
    f.progress.copper_trial = true;
    f.progress.studies.insert(Study::BasicMechanics);
    f.inventory.add(Item::RedSample, 10);
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    view.input(&f, &hit(Digit4));
    assert_eq!(view.row(), CONTROLS);
    let click = |view: &mut ConsoleView, f: &Factory, control| {
        view.screen.as_mut().unwrap().pointer = Some(control);
        view.input(f, &ButtonInput::default())
    };
    // Choose steel ahead of wire, then use the shared well controls.
    let steel = FIRST + 2;
    assert_eq!(click(&mut view, &f, Control::Focus(steel, 0)), None);
    let load = click(&mut view, &f, Control::Press(CONTROLS, 0));
    submit(&mut view, &mut f, load);
    assert_eq!(view.row(), steel);
    let start = click(&mut view, &f, Control::Press(steel, 0));
    assert_eq!(
        start,
        Some(Intent::Execute(Action::Research(Command::Start(
            id,
            Study::PrimitiveMetallurgy
        ))))
    );
    submit(&mut view, &mut f, start);
    for _ in 0..Study::PrimitiveMetallurgy.seconds() * HZ {
        f.tick();
    }
    // A click just as the timer expires is still a Cancel for the old study.
    let stale = click(&mut view, &f, Control::Press(steel, 0));
    let Some(Intent::Execute(stale)) = stale else {
        panic!("Expected a stale cancellation, got {stale:?}");
    };
    assert_eq!(
        stale,
        Action::Research(Command::Cancel(id, Study::PrimitiveMetallurgy))
    );
    let err = apply(&mut f, stale);
    assert!(err.is_err());
    view.feedback(&f, err);
    assert_eq!(f.stations[&id].input.get(Item::RedSample), 4);
    assert_eq!(view.row(), FIRST + 1);
    let start_wire = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, start_wire);
    assert_eq!(f.stations[&id].study, Some(Study::Metalworking));
    assert_eq!(view.input(&f, &hit(KeyCode::Digit5)), None);
    assert_eq!(view.tab(), Some(Tab::Order));
    assert!(view.screen.as_ref().unwrap().study.is_none());
    view.input(&f, &hit(Digit4));
    let screen = view.screen.as_ref().unwrap();
    assert_eq!(screen.study, Some(FIRST + 1));
    assert_eq!((view.row(), screen.column), (CONTROLS, 1));
}

#[test]
fn research_locks_apply_only_to_transfers_never_to_stock_in_the_wells() {
    use super::research::{CONTROLS, FIRST};
    let mut f = Factory::default();
    install(&mut f, K::Workbench);
    let id = install(&mut f, K::ResearchBench);
    f.progress.copper_trial = true;
    f.inventory.add(Item::RedSample, 6);
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    view.input(&f, &hit(Digit4));
    view.restrict_pack_costs(|_| 0);
    let s = view.screen.as_ref().unwrap();
    assert_eq!(s.rows()[0].detail, "0 + 6 locked");
    assert!(s.rows()[0].buttons[0].disabled.is_some());
    assert!(s.rows()[CONTROLS].buttons[0].disabled.is_some());
    assert_eq!(view.input(&f, &hit(Enter)), None);
    assert!(view.notice().contains("Unlock"));
    f.insert(id, Item::RedSample, 2).unwrap();
    f.inventory.add(Item::GreenSample, 2);
    view.input(&f, &hit(Digit1));
    view.input(&f, &hit(Digit4));
    view.restrict_pack_costs(|item| if item == Item::GreenSample { 1 } else { 0 });
    let s = view.screen.as_ref().unwrap();
    assert_eq!(s.rows()[1].detail, "1 + 1 locked");
    assert!(s.rows()[CONTROLS].buttons[0].disabled.is_none());
    assert_eq!(s.rows()[FIRST].costs[0].have, 2);
    let start = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, start);
    assert_eq!(f.stations[&id].study, Some(Study::BasicMechanics));
}

#[test]
fn escape_and_removal_close_before_any_stale_commit() {
    let mut f = Factory::default();
    let id = install(&mut f, K::Hearth);
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    let mut keys = hit(Enter);
    keys.press(Escape);
    assert_eq!(view.input(&f, &keys), Some(Intent::Close));
    assert!(!view.is_open());
    assert_eq!(view.input(&f, &hit(Enter)), None);

    view.open(&f, id).unwrap();
    f.dismantle(id).unwrap();
    assert_eq!(view.input(&f, &hit(Enter)), Some(Intent::Close));
    assert_eq!(view.id(), None);
    assert_eq!(view.input(&f, &hit(Enter)), None);
}

fn supports(kind: K) -> bool {
    matches!(kind, K::Crusher | K::Wiremill | K::Bender)
}

#[test]
fn manual_stations_skip_routes_in_both_inventory_views() {
    let mut f = Factory::default();
    let mut view = ConsoleView::default();
    view.use_custom_station(|_| true);
    for kind in [K::Hearth, K::Crate, K::FirebrickFurnace] {
        f.progress.studies.extend(kind.unlock());
        let id = install(&mut f, kind);
        view.open(&f, id).unwrap();
        let tab = Some(StationInput::Tab(Tab::Routes));
        assert_eq!(view.station_input(&f, tab, |_| Ok(())), None);
        assert_eq!(view.custom_station_id(), Some(id));
        let inv = Some(StationInput::Tab(Tab::Inventory));
        assert_eq!(view.station_input(&f, inv, |_| Ok(())), None);
        assert_eq!(view.input(&f, &hit(KeyCode::Digit3)), None);
        assert_eq!(view.tab(), Some(Tab::Inventory));
    }
}

#[test]
fn custom_controls_replace_only_the_station_tab_of_registered_machines() {
    let mut f = Factory::default();
    let workbench = install(&mut f, K::Workbench);
    let mut view = ConsoleView::default();
    view.use_custom_station(supports);
    view.open(&f, workbench).unwrap();
    assert_eq!(view.custom_station_id(), None);

    for kind in [K::Crusher, K::Wiremill, K::Bender] {
        f.progress.studies.extend(kind.unlock());
        let id = install(&mut f, kind);
        view.open(&f, id).unwrap();
        assert_eq!(view.custom_station_id(), Some(id));
        let tab = Some(StationInput::Tab(Tab::Inventory));
        assert_eq!(view.station_input(&f, tab, |_| Ok(())), None);
        assert_eq!(view.tab(), Some(Tab::Inventory));
        assert_eq!(view.custom_station_id(), None);
        assert_eq!(view.input(&f, &hit(KeyCode::Digit3)), None);
        assert_eq!(view.tab(), Some(Tab::Routes));
        assert_eq!(view.custom_station_id(), None);
        assert_eq!(view.input(&f, &hit(Digit1)), None);
        assert_eq!(view.custom_station_id(), Some(id));
    }
}

#[test]
fn a_workshop_top_up_cannot_cross_a_recipe_change_or_another_station() {
    use solfall_console::inventory::Port;
    let mut f = Factory::default();
    let id = install(&mut f, K::Hearth);
    let other = install(&mut f, K::Hearth);
    let mut view = ConsoleView::default();
    view.use_custom_station(|kind| kind == K::Hearth);
    view.open(&f, id).unwrap();
    let old = Port::from(&f.stations[&id]);
    f.select(id, Recipe::Tin).unwrap();
    for stale in [old, Port::from(&f.stations[&other])] {
        assert_eq!(
            view.station_input(&f, Some(StationInput::WorkshopBatch(stale)), |_| Ok(())),
            None
        );
        assert_eq!(view.notice(), "Station or recipe changed");
    }
    let current = Port::from(&f.stations[&id]);
    assert_eq!(
        view.station_input(&f, Some(StationInput::WorkshopBatch(current)), |_| Ok(())),
        Some(Intent::WorkshopBatch(id))
    );
    assert_eq!(
        view.station_input(&f, Some(StationInput::Details), |_| Ok(())),
        None
    );
    assert_eq!(view.custom_station_id(), None);
    assert_eq!(view.input(&f, &hit(Digit1)), None);
    assert_eq!(view.custom_station_id(), Some(id));
    assert_eq!(view.notice(), "");
}

#[test]
fn custom_controls_only_dispatch_for_the_open_station_and_current_recipe() {
    use solfall_console::inventory::{Command as Transfer, Port, Quantity};
    let mut f = Factory::default();
    install(&mut f, K::Workbench);
    let id = install(&mut f, K::Crusher);
    let other = install(&mut f, K::Crusher);
    f.inventory.add(Item::RawCopper, 1);
    let mut view = ConsoleView::default();
    view.use_custom_station(supports);
    view.open(&f, id).unwrap();
    let port = Port::from(&f.stations[&id]);
    let request = |action| Some(StationInput::Execute(action, "Load"));
    for action in [
        Transfer::TakeOutput {
            port: Port::from(&f.stations[&other]),
            item: Item::Copper,
            count: 1,
        }
        .into(),
        Transfer::TakeOutput {
            port: Port {
                recipe: Some(Recipe::CoalDust),
                ..port
            },
            item: Item::Copper,
            count: 1,
        }
        .into(),
        Transfer::AutoFeed(port).into(),
        station::Command::Pause {
            id,
            kind: K::Boiler,
            paused: true,
        }
        .into(),
        station::Command::Select {
            id: other,
            expected: port.recipe,
            recipe: Recipe::CoalDust,
        }
        .into(),
    ] {
        assert_eq!(view.station_input(&f, request(action), |_| Ok(())), None);
        assert!(!view.notice().is_empty());
    }
    let load = Transfer::Insert {
        port,
        item: Item::RawCopper,
        quantity: Quantity::One,
    }
    .into();
    let intent = view.station_input(&f, request(load), |_| Ok(()));
    assert_eq!(intent, Some(Intent::Execute(load)));
    assert_eq!(view.station_input(&f, request(load), |_| Ok(())), None);
    submit(&mut view, &mut f, intent);
    assert_eq!(view.notice(), "Load");
    assert_eq!(f.stations[&id].input.get(Item::RawCopper), 1);
    assert!(f.stations[&other].input.is_empty());
}

#[test]
fn custom_station_closes_even_without_input_when_the_station_is_replaced_or_removed() {
    let mut f = Factory::default();
    install(&mut f, K::Workbench);
    let id = install(&mut f, K::Crusher);
    let mut view = ConsoleView::default();
    view.use_custom_station(supports);
    for kind in [Some(K::Boiler), Some(K::Wiremill), None] {
        let mut changed = Factory::default();
        if let Some(kind) = kind {
            install(&mut changed, K::Workbench);
            changed.progress.studies.extend(kind.unlock());
            assert_eq!(install(&mut changed, kind), id);
        }
        view.open(&f, id).unwrap();
        assert_eq!(
            view.station_input(&changed, None, |_| Ok(())),
            Some(Intent::Close)
        );
        assert!(!view.is_open());
    }
}

#[test]
fn returning_from_custom_station_checks_the_retained_route_before_showing_it() {
    let mut f = Factory::default();
    install(&mut f, K::Workbench);
    let from = install(&mut f, K::Boiler);
    let to = install(&mut f, K::Crusher);
    f.inventory.add(Item::Pipe, 1);
    let mut view = ConsoleView::default();
    view.use_custom_station(|k| k == K::Boiler);
    view.open_route(&f, from, to).unwrap();
    assert_eq!(view.input(&f, &hit(Digit1)), None);
    assert_eq!(view.custom_station_id(), Some(from));
    let tab = Some(StationInput::Tab(Tab::Routes));
    let intent = view.station_input(&f, tab, |route| {
        assert_eq!(
            (route.from, route.to, route.kind),
            (from, to, LinkKind::Steam)
        );
        Err("Wall in the way".into())
    });
    assert_eq!(intent, None);
    assert_eq!(view.tab(), Some(Tab::Routes));
    assert_eq!(view.input(&f, &hit(Enter)), None);
    assert_eq!(view.notice(), "Wall in the way");
}

#[test]
fn workbench_costs_use_only_unlocked_supplies_on_every_batch_change() {
    let mut f = Factory::default();
    let id = install(&mut f, K::Workbench);
    for &(item, units) in Recipe::Pick.inputs() {
        f.inventory.add(item, units * 2);
    }
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    let free = |item| {
        if item == Item::Wood {
            2
        } else {
            f.inventory.get(item)
        }
    };
    view.input(&f, &hit(Equal));
    view.restrict_pack_costs(free);
    let screen = view.screen.as_ref().unwrap();
    let row = screen.selected().unwrap();
    assert_eq!(
        row.costs
            .iter()
            .find(|c| c.item == Item::Wood)
            .unwrap()
            .have,
        2
    );
    assert_eq!(view.input(&f, &hit(Enter)), None);
    assert!(view.notice().contains("Unlock Wood"));
    view.input(&f, &hit(Minus));
    view.restrict_pack_costs(free);
    assert!(matches!(
        view.input(&f, &hit(Enter)),
        Some(Intent::Execute(Action::Station(station::Command::Craft {
            recipe: Recipe::Pick,
            batches: 1
        })))
    ));
}

#[test]
fn workbench_batch_keys_change_the_dispatched_bill() {
    let mut f = Factory::default();
    let id = install(&mut f, K::Workbench);
    for &(item, units) in Recipe::Pick.inputs() {
        f.inventory.add(item, units * 2);
    }
    let mut view = ConsoleView::default();
    view.open(&f, id).unwrap();
    for key in [Equal, Equal, Minus] {
        assert_eq!(view.input(&f, &hit(key)), None);
    }
    let intent = view.input(&f, &hit(Enter));
    assert_eq!(
        intent,
        Some(Intent::Execute(Action::Station(station::Command::Craft {
            recipe: Recipe::Pick,
            batches: 2
        })))
    );
    submit(&mut view, &mut f, intent);
    assert_eq!(f.inventory.get(Item::Pick), 2);
    assert!(
        Recipe::Pick
            .inputs()
            .iter()
            .all(|&(i, _)| f.inventory.get(i) == 0)
    );
}

#[test]
fn route_clearance_applies_even_when_enter_arrives_on_the_opening_frame() {
    let mut f = Factory::default();
    install(&mut f, K::Workbench);
    let a = install(&mut f, K::Boiler);
    let b = install(&mut f, K::Crusher);
    f.inventory.add(Item::Pipe, 1);
    let mut view = ConsoleView::default();
    view.open_route(&f, a, b).unwrap();
    let blocked = view.input_with(&f, &hit(Enter), |route| {
        assert_eq!((route.from, route.to, route.kind), (a, b, LinkKind::Steam));
        Err("Wall in the way".into())
    });
    assert_eq!(blocked, None);
    assert_eq!(view.notice(), "Wall in the way");
    assert!(f.links.is_empty());
    assert_eq!(f.inventory.get(Item::Pipe), 1);

    // Once the next inspection sees a clear span the existing quote can be used.
    for _ in 0..HZ / 4 {
        f.tick();
    }
    assert_eq!(
        view.input_with(&f, &ButtonInput::default(), |_| Ok(())),
        None
    );
    let connect = view.input_with(&f, &hit(Enter), |_| Ok(()));
    assert!(matches!(
        connect,
        Some(Intent::Execute(Action::Routing(routing::Command::Connect(
            _
        ))))
    ));
    submit(&mut view, &mut f, connect);
    assert_eq!(f.links.len(), 1);
    assert_eq!(f.inventory.get(Item::Pipe), 0);
}
