//! A second copper pair can still be in transit when the original trial completes.
use solfall_sim::{Factory, HZ, Item::*, LinkKind, Recipe, StationKind::*, Study, Tile};

#[test]
fn changing_a_wiremill_recipe_refunds_finished_copper_without_trial_marks() {
    let mut f = Factory::default();
    let mut place = |kind: solfall_sim::StationKind, x: i32| {
        for &(item, n) in kind.cost() {
            f.inventory.add(item, n);
        }
        f.place(kind, Tile::new(x, 0, 0)).unwrap()
    };
    let _bench = place(Workbench, -1);
    let boiler = place(Boiler, 0);
    let crusher = place(Crusher, 1);
    let hearth = place(Hearth, 2);
    let other = place(Hearth, 3);
    f.inventory.add(Pipe, 1);
    f.connect(boiler, crusher, LinkKind::Steam).unwrap();
    f.inventory.add(Water, 4);
    f.inventory.add(Coal, 3);
    f.insert(boiler, Water, 4).unwrap();
    f.insert(boiler, Coal, 1).unwrap();
    f.inventory.add(RawCopper, 2);
    f.insert(crusher, RawCopper, 2).unwrap();
    for _ in 0..141 * HZ {
        f.tick()
    }
    f.collect(crusher).unwrap();
    // Returning unsmelted parts must preserve both halves of the original pair.
    f.select(hearth, Recipe::SmeltCrushed).unwrap();
    f.insert(hearth, CrushedCopper, 4).unwrap();
    f.select(hearth, Recipe::Tin).unwrap();
    assert_eq!(f.inventory.get(CrushedCopper), 4);
    f.validate().unwrap();
    for h in [hearth, other] {
        f.select(h, Recipe::SmeltCrushed).unwrap();
        f.insert(h, Coal, 1).unwrap();
        f.insert(h, CrushedCopper, 2).unwrap();
    }
    for _ in 0..11 * HZ {
        f.tick()
    }
    f.collect(hearth).unwrap();
    assert!(f.progress.copper_trial);
    for study in [
        Study::BasicMechanics,
        Study::Metalworking,
        Study::PrimitiveMetallurgy,
        Study::ElectricalTheory,
        Study::MaterialHandling,
    ] {
        f.progress.studies.insert(study);
    }
    f.progress.electric_plates = 1;
    for &(item, n) in Wiremill.cost() {
        f.inventory.add(item, n);
    }
    let mill = f.place(Wiremill, Tile::new(4, 0, 0)).unwrap();
    f.inventory.add(Belt, 1);
    assert!(f.connect(other, mill, LinkKind::Belt).is_err());
    f.take_output(other, Copper, 2).unwrap();
    f.insert(mill, Copper, 2).unwrap();
    for _ in 0..10 * HZ {
        f.tick()
    }
    assert_eq!(f.stations[&mill].input.get(Copper), 2);
    f.validate().unwrap();
    for auto in [false, true] {
        let mut changed = f.clone();
        if auto {
            changed.inventory.add(Tin, 1);
            changed.insert(mill, Tin, 1).unwrap();
        } else {
            changed.select(mill, Recipe::TinWire).unwrap();
        }
        assert_eq!(changed.stations[&mill].recipe, Some(Recipe::TinWire));
        assert_eq!(changed.inventory.get(Copper), 4);
        changed.validate().expect("Refund must be saveable");
        let json = serde_json::to_vec(&changed).unwrap();
        let restored: Factory = serde_json::from_slice(&json).unwrap();
        restored.validate().unwrap();
        assert_eq!(restored, changed);
    }
}
