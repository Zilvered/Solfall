//! The world supplies raw harvests, positions and time. Everything inside
//! the workshop must be possible using enabled buttons from the live panels.
use Item::*;
use Quantity::{Half, Max, One};
use Recipe as R;
use StationKind as K;
use solfall_console::{
    Action, Button, Panel, apply,
    inventory::{self, Command as Move, Port, Quantity},
    order, research, routing,
    station::{self, Command as Job},
};
use solfall_sim::{Factory, HZ, Id, Item, LinkKind, Recipe, StationKind, Study, Tile};

fn find(panel: Panel, action: impl Into<Action>) -> Button {
    let action = action.into();
    panel
        .rows
        .into_iter()
        .flat_map(|row| row.buttons)
        .find(|button| button.action == action)
        .unwrap_or_else(|| panic!("Missing control {action:?}"))
}

fn press(f: &mut Factory, button: Button) {
    assert!(button.disabled.is_none(), "Unavailable {button:?}");
    apply(f, button.action).unwrap();
}

fn supply(f: &mut Factory, raw: &[(Item, u32)]) {
    for &(item, n) in raw {
        assert!(matches!(
            item,
            Wood | Stone | Fiber | RawCopper | RawTin | RawIron | Coal | Water
        ));
        f.inventory.add(item, n);
    }
}

fn craft(f: &mut Factory, recipe: Recipe, batches: u32) {
    let kind = recipe.bench().unwrap();
    let bench = f.stations.values().find(|s| s.kind == kind).unwrap();
    let panel = station::crafting_at(f, bench.id, batches).unwrap();
    press(f, find(panel, Job::Craft { recipe, batches }));
}

fn insert(f: &mut Factory, id: Id, item: Item, quantity: Quantity) {
    let port = Port::from(&f.stations[&id]);
    let panel = inventory::panel(f, Some(id)).unwrap();
    press(
        f,
        find(
            panel,
            Move::Insert {
                port,
                item,
                quantity,
            },
        ),
    );
}

fn choose(f: &mut Factory, id: Id, recipe: Recipe) {
    let expected = f.stations[&id].recipe;
    if expected != Some(recipe) {
        let panel = station::panel(f, id).unwrap();
        press(
            f,
            find(
                panel,
                Job::Select {
                    id,
                    expected,
                    recipe,
                },
            ),
        );
    }
}

fn advance(f: &mut Factory, seconds: u32) {
    for _ in 0..HZ * seconds {
        f.tick();
    }
}

fn collect(f: &mut Factory, id: Id) {
    let port = Port::from(&f.stations[&id]);
    let products: Vec<_> = f.stations[&id].output.iter().collect();
    assert!(!products.is_empty());
    for (item, n) in products {
        for _ in 0..n {
            let panel = inventory::panel(f, Some(id)).unwrap();
            press(
                f,
                find(
                    panel,
                    Move::TakeOutput {
                        port,
                        item,
                        count: 1,
                    },
                ),
            );
        }
    }
}

fn produce(f: &mut Factory, id: Id, recipe: Recipe, batches: u32) {
    choose(f, id, recipe);
    for &(item, n) in recipe.inputs() {
        assert_eq!(f.inventory.get(item), n * batches);
        insert(f, id, item, Max);
    }
    advance(f, recipe.seconds() * batches);
    let (item, qty) = recipe.output();
    assert_eq!(
        f.stations[&id].output.get(item),
        qty * batches,
        "{}",
        f.status(id)
    );
    collect(f, id);
}

fn reload(f: &Factory) -> Factory {
    let bytes = serde_json::to_vec(f).unwrap();
    let world: Factory = serde_json::from_slice(&bytes).unwrap();
    world.validate().unwrap();
    assert_eq!(f, &world);
    world
}

#[test]
fn empty_pack_to_first_study_with_a_cancel_and_restart() {
    let mut f = Factory::default();
    let blocked = find(
        station::crafting(&f, 1).unwrap(),
        Job::Craft {
            recipe: R::Pick,
            batches: 1,
        },
    );
    assert!(blocked.disabled.as_deref().unwrap().contains("workbench"));
    assert!(apply(&mut f, blocked.action).is_err());
    assert_eq!(f, Factory::default());

    supply(&mut f, &[(Wood, 4)]);
    f.place(K::Workbench, Tile::new(-1, 0, 0)).unwrap();
    supply(&mut f, &[(Wood, 4), (Stone, 21), (Fiber, 2)]);
    craft(&mut f, R::Pick, 1);
    craft(&mut f, R::Hammer, 1);
    let heat = f.place(K::Hearth, Tile::new(0, 0, 0)).unwrap();
    let kiln = f.place(K::Hearth, Tile::new(2, 0, 1)).unwrap();
    supply(
        &mut f,
        &[(Coal, 6), (RawCopper, 12), (RawTin, 4), (RawIron, 3)],
    );
    choose(&mut f, kiln, R::Iron);
    insert(&mut f, kiln, Coal, Half);
    insert(&mut f, heat, Coal, Half);
    assert_eq!(f.inventory.get(Coal), 1);
    produce(&mut f, heat, R::Copper, 12);
    produce(&mut f, heat, R::Tin, 4);
    produce(&mut f, kiln, R::Iron, 3);
    craft(&mut f, R::BronzeBlend, 4);
    assert_eq!(f.stations[&kiln].input.get(Coal), 2);
    choose(&mut f, kiln, R::Bronze);
    assert!(f.stations[&kiln].input.is_empty());
    assert_eq!(f.stations[&kiln].smelts_left(), 5);
    assert_eq!(f.inventory.get(Coal), 3);
    insert(&mut f, kiln, Coal, Half);
    assert_eq!(f.inventory.get(Coal), 1);
    produce(&mut f, kiln, R::Bronze, 16);

    supply(&mut f, &[(Wood, 1), (Stone, 2)]);
    craft(&mut f, R::Plank, 1);
    f.place(K::MechanicalBench, Tile::new(-2, 0, 0)).unwrap();
    craft(&mut f, R::Casing, 2);
    craft(&mut f, R::Valve, 1);
    craft(&mut f, R::Gear, 2);
    let upgrade = find(
        station::panel(&f, heat).unwrap(),
        Job::Retrofit {
            id: heat,
            target: K::Boiler,
        },
    );
    press(&mut f, upgrade);
    let crusher = f.place(K::Crusher, Tile::new(1, 0, 0)).unwrap();
    craft(&mut f, R::Pail, 1);
    let pipe = |f: &Factory| {
        routing::panel(f, heat, Some(crusher))
            .unwrap()
            .rows
            .into_iter()
            .flat_map(|r| r.buttons)
            .find(|b| {
                matches!(
                    b.action,
                    Action::Routing(routing::Command::Connect(k)) if k.kind == LinkKind::Steam
                )
            })
            .unwrap()
    };
    assert!(pipe(&f).disabled.is_some());
    craft(&mut f, R::Pipe, 1);
    let link = pipe(&f);
    press(&mut f, link);
    supply(&mut f, &[(Water, 4), (RawCopper, 1)]);
    insert(&mut f, heat, Coal, One);
    insert(&mut f, heat, Water, Max);
    insert(&mut f, crusher, RawCopper, Max);
    advance(&mut f, 125);
    assert!(f.stations[&crusher].fraction() > 0.);
    f = reload(&f);
    advance(&mut f, 5);
    collect(&mut f, crusher);
    produce(&mut f, kiln, R::SmeltCrushed, 2);
    assert!(f.progress.copper_trial);
    assert_eq!(f.inventory.get(Coal), 0);

    // Make the extra bronze for the bench and samples from another small harvest.
    supply(&mut f, &[(RawCopper, 1), (RawTin, 1), (Coal, 2), (Wood, 3)]);
    produce(&mut f, kiln, R::Copper, 1);
    produce(&mut f, kiln, R::Tin, 1);
    craft(&mut f, R::BronzeBlend, 1);
    choose(&mut f, kiln, R::Bronze);
    insert(&mut f, kiln, Coal, One);
    produce(&mut f, kiln, R::Bronze, 4);
    craft(&mut f, R::Plank, 1);
    craft(&mut f, R::Paper, 1);
    produce(&mut f, kiln, R::Charcoal, 1);
    produce(&mut f, crusher, R::CoalDust, 1);
    let lab = f.place(K::ResearchBench, Tile::new(1, 0, 2)).unwrap();
    craft(&mut f, R::RedSample, 1);
    let study = Study::BasicMechanics;
    let act = |f: &mut Factory, cmd: research::Command| {
        let button = find(research::panel(f, lab).unwrap(), cmd);
        press(f, button);
    };
    use research::Command::*;
    let before = f.inventory.clone();
    act(&mut f, FillBoth(lab));
    act(&mut f, Start(lab, study));
    advance(&mut f, 3);
    act(&mut f, Cancel(lab, study));
    assert_eq!(f.inventory, before);
    assert!(!f.progress.researched(study));

    act(&mut f, FillBoth(lab));
    act(&mut f, Start(lab, study));
    advance(&mut f, 2);
    act(&mut f, Pause(lab, true));
    let snapshot = research::panel(&f, lab).unwrap();
    f = reload(&f);
    advance(&mut f, 5);
    assert_eq!(research::panel(&f, lab).unwrap(), snapshot);
    act(&mut f, Pause(lab, false));
    advance(&mut f, study.seconds() - 2);
    assert!(f.progress.researched(study));
    assert_eq!(f.stations[&lab].input.get(RedSample), 2);
    assert!(apply(&mut f, Cancel(lab, study).into()).is_err());
    act(&mut f, ReturnSamples(lab));
    assert_eq!(f.inventory.get(RedSample), 2);
    let end = reload(&f);
    assert!(
        find(
            order::panel(&end, lab).unwrap(),
            order::Command::StartOrder(lab)
        )
        .disabled
        .is_some()
    );
    assert!(order::reading(&end).is_none());
}
