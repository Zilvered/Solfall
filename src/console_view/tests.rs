//! Controller-level checks using Bevy input edges and the same operator actions as play.
use super::{ConsoleView, Intent, Tab};
use bevy::prelude::{
    ButtonInput, KeyCode,
    KeyCode::{Digit2, Digit4, Enter, Equal, Escape, Minus},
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

    // The same row now offers Cancel. Only a fresh press may return the samples.
    let cancel = view.input(&f, &hit(Enter));
    submit(&mut view, &mut f, cancel);
    assert_eq!(f.stations[&id].study, None);
    assert_eq!(f.inventory.get(Item::RedSample), 2);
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
    let a = install(&mut f, K::Crate);
    let b = install(&mut f, K::Crate);
    f.progress.studies.insert(Study::MaterialHandling);
    f.inventory.add(Item::Belt, 1);
    let mut view = ConsoleView::default();
    view.open_route(&f, a, b).unwrap();
    let blocked = view.input_with(&f, &hit(Enter), |route| {
        assert_eq!((route.from, route.to, route.kind), (a, b, LinkKind::Belt));
        Err("Wall in the way".into())
    });
    assert_eq!(blocked, None);
    assert_eq!(view.notice(), "Wall in the way");
    assert!(f.links.is_empty());
    assert_eq!(f.inventory.get(Item::Belt), 1);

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
    assert_eq!(f.inventory.get(Item::Belt), 0);
}
