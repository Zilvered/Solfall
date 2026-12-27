//! Version-one JSON fixtures go through the ordinary worker and temporary slots.
use super::*;
use serde_json::{Value, json};
use solfall_sim::LinkKind;

fn snapshot(field: &Field, valley: &Valley, site: &Site) -> Value {
    let state = Snapshot::capture(2, field, valley, &Player::in_valley(), site);
    serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap()
}

fn seed(dir: &Temp, data: &Value) {
    solfall::storage::save(
        &dir.0,
        Slot::Manual(1),
        VERSION,
        &serde_json::to_vec(data).unwrap(),
        |_| Ok(()),
    )
    .unwrap();
}

#[test]
fn zero_hunger_and_retired_goods_migrate_only_on_the_loaded_copy() {
    let (dir, mut app) = rig();
    let mut valley = Valley::new(2);
    let mut field = Field {
        remainder: 0.375,
        ..default()
    };
    let site = deck(&mut field, -8, 0);
    for (item, n) in [(Item::Pick, 1), (Item::Stone, 21), (Item::Coal, 2)] {
        field.works.factory.inventory.add(item, n);
    }
    let ore = *valley
        .nearest(valley::ResourceKind::Copper, Vec3::ZERO)
        .unwrap();
    let mined = valley.harvest(ore.id, 7, 0);
    field.works.factory.inventory.add(Item::RawCopper, mined);
    let area = Area {
        feet: valley::SPAWN,
        ground: &|p| valley::height(p.x, p.z),
        blocked: &crate::install::blocks_spawn,
    };
    let hearth = field
        .works
        .place(
            &mut valley,
            area,
            StationKind::Hearth,
            Vec3::new(-4., 0., 2.),
            1,
        )
        .unwrap();
    for (item, n) in [(Item::Coal, 2), (Item::RawCopper, mined)] {
        field.works.factory.insert(hearth, item, n).unwrap();
    }
    for _ in 0..35 {
        field.works.tick(&mut valley);
    }
    assert!(field.works.factory.stations[&hearth].running);
    field.pack.layout.reconcile(&field.works.factory.inventory);
    let pick = field.pack.layout.find(Item::Pick).unwrap();
    field.pack.layout.damage(pick, 7);
    let clean = snapshot(&field, &valley, &site);
    assert!(clean.get("food").is_none() && clean.get("retired_goods").is_none());
    let mut old = clean.clone();
    old.as_object_mut().unwrap().remove("pack");
    old["wear"] = json!(7);
    old["food"] = json!(0);
    let pack = &mut old["works"]["factory"]["inventory"];
    pack["Berries"] = json!({"count": 8, "marks": []});
    pack["Roots"] = json!({"count": 6, "marks": []});
    seed(&dir, &old);
    let path = dir.0.join("manual-1.sav");
    let bytes = fs::read(&path).unwrap();

    tap(&mut app, F9);
    let restored = app.world().resource::<Field>();
    assert_eq!(
        restored.message,
        "Loaded Slot 1   ·   Valley 3   ·   Food removed"
    );
    assert_eq!(restored.works, field.works);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert!(!path.with_extension("bak1").exists());

    tap(&mut app, F6);
    assert_eq!(fs::read(path.with_extension("bak1")).unwrap(), bytes);
    let saved = solfall::storage::load(&dir.0, Slot::Manual(1), VERSION, |b| {
        Ok(serde_json::from_slice::<Value>(b)?)
    })
    .unwrap();
    assert_eq!(saved.backup, 0);
    assert_eq!(saved.value, clean);
    tap(&mut app, F9);
    assert_eq!(
        app.world().resource::<Field>().message,
        "Loaded Slot 1   ·   Valley 3"
    );
}

#[test]
fn retired_slots_keep_other_locks_shortcuts_and_pins_with_or_without_old_stock() {
    let mut field = Field::default();
    field.works.factory.inventory.add(Item::Pick, 1);
    let mut data = snapshot(&field, &Valley::new(2), &Site::default());
    data["food"] = json!(0);
    data["pack"] = json!({
        "slots": ["Berries", null, "Pick", "Roots"],
        "locked": [0, 2, 3],
        "auto_sort": true,
        "shortcuts": ["Roots", "Pick", null, null, null, null, null, null, null, "Berries"],
        "pinned": "Pick"
    });
    for retired in [false, true] {
        let (dir, mut app) = rig();
        if retired {
            data["works"]["factory"]["inventory"]["Berries"] = json!({"count":4, "marks":[]});
        }
        seed(&dir, &data);
        tap(&mut app, F9);
        let loaded = app.world().resource::<Field>();
        assert_eq!(loaded.works, field.works);
        let pack = &loaded.pack.layout;
        assert_eq!(pack.item(2), Some(Item::Pick));
        assert!(pack.auto_sort && pack.locked(2));
        assert!(!pack.locked(0) && !pack.locked(3));
        assert_eq!(pack.shortcuts[1], Some(Item::Pick));
        assert_eq!(pack.shortcuts.iter().flatten().count(), 1);
        assert_eq!(pack.pinned, Some(solfall_sim::Recipe::Pick));
    }
}

#[test]
fn only_a_retired_harvest_delta_triggers_the_notice_with_an_empty_pack() {
    let (dir, mut app) = rig();
    let valley = Valley::new(2);
    let mut old = snapshot(&Field::default(), &valley, &Site::default());
    old["food"] = json!(0);
    seed(&dir, &old);
    tap(&mut app, F9);
    assert_eq!(
        app.world().resource::<Field>().message,
        "Loaded Slot 1   ·   Valley 3"
    );
    // The terrace berry patch occupied resource ID 6 in every 0.0.2a layout.
    old["harvest"]["changes"]["6"] = json!({"remaining": 0, "returns_at": 3600});
    seed(&dir, &old);
    tap(&mut app, F9);
    assert!(
        app.world()
            .resource::<Field>()
            .message
            .contains("Food removed")
    );
    assert_eq!(app.world().resource::<Valley>().state(), valley.state());
}

#[test]
fn a_bad_legacy_primary_cannot_replace_the_world_or_rewrite_the_backup() {
    let (dir, mut app) = rig();
    let mut field = Field::default();
    field.works.factory.inventory.add(Item::Iron, 27);
    let mut old = snapshot(&field, &Valley::new(2), &Site::default());
    old["food"] = json!(0);
    old["works"]["factory"]["inventory"]["Roots"] = json!({"count": 3, "marks": []});
    seed(&dir, &old);
    old["works"]["factory"]["inventory"]["Iron"]["count"] = json!(0);
    seed(&dir, &old);
    let path = dir.0.join("manual-1.sav");
    let backup = path.with_extension("bak1");
    let before = (fs::read(&path).unwrap(), fs::read(&backup).unwrap());
    tap(&mut app, F9);
    assert_eq!(app.world().resource::<Report>().recovery, 1);
    assert_eq!(app.world().resource::<Report>().restores, 0);
    assert!(
        app.world()
            .resource::<Field>()
            .works
            .factory
            .inventory
            .is_empty()
    );
    tap(&mut app, F7);
    assert!(
        app.world()
            .resource::<Field>()
            .works
            .factory
            .inventory
            .is_empty()
    );
    tap(&mut app, F9);
    tap(&mut app, F10);
    let loaded = app.world().resource::<Field>();
    assert_eq!(loaded.works, field.works);
    assert!(loaded.message.contains("Food removed"));
    assert_eq!((fs::read(path).unwrap(), fs::read(backup).unwrap()), before);
}

fn old_belt() -> Value {
    let mut field = Field::default();
    let mut valley = Valley::new(2);
    let w = &mut field.works;
    let p = &mut w.factory.progress;
    p.copper_trial = true;
    p.electric_plates = 1;
    p.studies.extend(Study::ALL);
    for (item, n) in [(Item::Plank, 8), (Item::Belt, 5), (Item::Iron, 2)] {
        w.factory.inventory.add(item, n);
    }
    let area = Area {
        feet: Vec3::new(-9., 0., 3.),
        ground: &|p| valley::height(p.x, p.z),
        blocked: &crate::install::blocks_spawn,
    };
    let mut place = |x| {
        w.place(
            &mut valley,
            area,
            StationKind::Crate,
            Vec3::new(x, 0., 0.),
            0,
        )
        .unwrap()
    };
    let from = place(-14.);
    let to = place(-4.);
    w.connect(&valley, area, from, to, LinkKind::Belt).unwrap();
    w.factory.insert(from, Item::Iron, 2).unwrap();
    for _ in 0..80 {
        w.tick(&mut valley);
    }
    assert_eq!(w.factory.links[0].cargo.len(), 2);
    let mut old = snapshot(&field, &valley, &Site::default());
    old["food"] = json!(0);
    old["works"]["factory"]["stations"][from.to_string()]["output"]["Roots"] =
        json!({"count": 2, "marks": []});
    old
}

#[test]
fn mixed_belts_keep_the_other_item_and_its_delivery_schedule() {
    for food_index in [0, 1] {
        let mut old = old_belt();
        let line = &mut old["works"]["factory"]["links"][0];
        let kept = line["cargo"][1 - food_index].clone();
        line["cargo"][food_index]["item"] = json!("Berries");
        if food_index == 1 {
            line["last_item"] = json!("Berries");
        }
        let loaded = Snapshot::decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        loaded.validate().unwrap();
        let mut factory = loaded.works.factory;
        let link = &factory.links[0];
        let to = link.to;
        assert_eq!(link.last_item, Some(Item::Iron));
        assert_eq!(link.transfers, 1);
        assert_eq!(link.last_tick, link.cargo[0].dispatched);
        assert_eq!(json!(link.cargo), json!([kept]));
        while factory.ticks < 130 {
            factory.tick();
        }
        assert_eq!(factory.stations[&to].output.get(Item::Iron), 1);
    }
}

#[test]
fn a_food_only_belt_keeps_the_connection_and_can_clear_a_historical_meter() {
    let mut old = old_belt();
    let line = &mut old["works"]["factory"]["links"][0];
    line["last_item"] = json!("Roots");
    for cargo in line["cargo"].as_array_mut().unwrap() {
        cargo["item"] = json!("Roots");
    }
    for count in [2, 0] {
        old["works"]["factory"]["links"][0]["cargo"]
            .as_array_mut()
            .unwrap()
            .truncate(count);
        let loaded = Snapshot::decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        loaded.validate().unwrap();
        let line = &loaded.works.factory.links[0];
        assert!(line.cargo.is_empty());
        assert_eq!(
            (line.transfers, line.last_tick, line.last_item),
            (0, 0, None)
        );
        assert_eq!(line.sections, 5);
    }
}

#[test]
fn malformed_food_must_not_hide_corruption() {
    let mut old = old_belt();
    let line = &mut old["works"]["factory"]["links"][0];
    line["cargo"][1]["item"] = json!("Roots");
    line["last_item"] = json!("Roots");
    for (path, value) in [
        ("/links/0/cargo/1/proof", json!("Mined")),
        ("/links/0/cargo/1/arrival", json!(0)),
        ("/links/0/last_item", json!("Iron")),
        ("/links/0/transfers", json!(0)),
        ("/stations/1/output/Roots/count", json!(0)),
        ("/stations/1/output/Roots/marks", json!(["Mined"])),
    ] {
        let mut bad = old.clone();
        *bad["works"]["factory"].pointer_mut(path).unwrap() = value;
        assert!(
            Snapshot::decode(&serde_json::to_vec(&bad).unwrap()).is_err(),
            "{path}"
        );
    }
}
