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
fn old_deep_drills_upgrade_only_after_their_exact_claim_matches() {
    let mut valley = Valley::new(2);
    let node = *valley.drill_site(-42., -14.).unwrap();
    let mut field = Field::default();
    for &(item, count) in StationKind::Drill.cost() {
        field.works.factory.inventory.add(item, count);
    }
    let progress = &mut field.works.factory.progress;
    progress.studies.extend(Study::ALL);
    progress.copper_trial = true;
    progress.electric_plates = 1;
    let drill = field
        .works
        .place(
            &mut valley,
            Area {
                feet: node.position + Vec3::Z * 3.,
                ground: &|p| valley::height(p.x, p.z),
                blocked: &crate::install::blocks_spawn,
            },
            StationKind::Drill,
            node.position,
            0,
        )
        .unwrap();
    for remaining in [0, 123, node.capacity] {
        let (dir, mut app) = rig();
        let mut old = snapshot(&field, &valley, &Site::default());
        if remaining < node.capacity {
            old["harvest"]["changes"][node.id.to_string()] =
                json!({"remaining": remaining, "returns_at": null});
        }
        old["works"]["factory"]["stations"][drill.to_string()]["deposit"][1] = json!(remaining);
        let mut bad = old.clone();
        bad["works"]["factory"]["stations"][drill.to_string()]["deposit"][1] = json!(remaining + 1);
        assert!(
            serde_json::from_value::<Snapshot>(bad)
                .unwrap()
                .validate()
                .is_err()
        );
        seed(&dir, &old);
        let path = dir.0.join("manual-1.sav");
        let original = fs::read(&path).unwrap();
        tap(&mut app, F9);
        assert_eq!(fs::read(&path).unwrap(), original);
        for n in 1..=2 {
            if n == 2 {
                tap(&mut app, F6);
                tap(&mut app, F9);
            }
            let f = app.world().resource::<Field>();
            let v = app.world().resource::<Valley>();
            assert_eq!(
                app.world().resource::<Report>().restores,
                n,
                "{}",
                f.message
            );
            assert_eq!(f.message, "Loaded Slot 1   ·   Valley 3");
            assert_eq!(
                f.works.factory.stations[&drill].deposit,
                Some((Item::RawCopper, solfall_sim::INFINITE_RESERVE))
            );
            assert_eq!(v.remaining(node.id), remaining);
            assert!(v.drill_site(-42., -14.).is_none());
        }
    }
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
    field.pack.layout.damage(pick, 14);
    let clean = snapshot(&field, &valley, &site);
    assert!(clean.get("food").is_none() && clean.get("retired_goods").is_none());
    let mut old = clean.clone();
    old.as_object_mut().unwrap().remove("pack");
    old.as_object_mut().unwrap().remove("extended_tool_life");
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
fn legacy_tool_wear_scales_once_across_slots_and_recoverable_drops() {
    use crate::shift::pack::layout::OFF;
    use Item::{Axe, IronPick, IronShovel, Pick};

    let (dir, mut app) = rig();
    let mut field = Field::default();
    for tool in [Pick, Axe, IronPick, IronShovel] {
        field.works.factory.inventory.add(tool, 1);
    }
    let layout = &mut field.pack.layout;
    layout.reconcile(&field.works.factory.inventory);
    layout.equip(Pick);
    layout.damage(layout.hand(), 191);
    assert!(layout.move_slot(layout.find(IronPick).unwrap(), OFF));
    layout.damage(OFF, 575);
    let axe = layout.find(Axe).unwrap();
    layout.damage(axe, 64);
    layout.toggle_lock(axe);
    let shovel = layout.find(IronShovel).unwrap();
    layout.damage(shovel, 253);
    field.drop_stack(shovel, true, &Player::in_valley());
    let mut old = snapshot(&field, &Valley::new(2), &Site::default());
    old.as_object_mut().unwrap().remove("extended_tool_life");
    seed(&dir, &old);

    for key in [F9, F6, F9] {
        tap(&mut app, key);
        let restored = app.world().resource::<Field>();
        let layout = &restored.pack.layout;
        assert_eq!(layout.held(), Some(Pick));
        assert_eq!(layout.wear(layout.hand()), 382);
        assert_eq!(layout.wear(OFF), 1_150);
        assert!(layout.locked(axe));
        assert_eq!(layout.wear(axe), 128);
        assert_eq!(restored.drops[0].wear, 506);
    }
    let mut restored = app.world_mut().resource_mut::<Field>();
    assert!(restored.recover(valley::SPAWN));
    let layout = &restored.pack.layout;
    assert_eq!(layout.wear(layout.find(IronShovel).unwrap()), 506);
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

#[test]
fn duplicate_legacy_power_outlet_keeps_first_line_and_refunds_second_once() {
    use StationKind::*;
    let (dir, mut app) = rig();
    let mut field = Field::default();
    let mut valley = Valley::new(0);
    let area = Area {
        feet: Vec3::new(-9., 0., 3.),
        ground: &|p| valley::height(p.x, p.z),
        blocked: &crate::install::blocks_spawn,
    };
    let w = &mut field.works;
    w.factory.progress.copper_trial = true;
    w.factory.progress.electric_plates = 1;
    w.factory.progress.studies.extend(Study::ALL);
    for &item in Item::ALL {
        w.factory.inventory.add(item, 20);
    }
    let mut place = |k, x, z| {
        w.place(&mut valley, area, k, Vec3::new(x, 0., z), 1)
            .unwrap()
    };
    place(Workbench, -4., -2.);
    let turbine = place(Turbine, -12., 0.);
    let north = place(Bender, -6., -2.);
    let south = place(Bender, -6., 2.);
    let source = place(IndustrialCrate, -12., -4.);
    let destination = place(IndustrialCrate, -6., -4.);
    w.factory
        .connect(source, destination, LinkKind::Belt)
        .unwrap();
    w.factory.insert(source, Item::Iron, 1).unwrap();
    for _ in 0..2 * solfall_sim::HZ {
        w.factory.tick();
    }
    assert_eq!(w.factory.links[0].cargo.len(), 1);
    w.factory.connect(turbine, south, LinkKind::Power).unwrap();
    let expected = w.factory.clone();
    w.factory.connect(turbine, north, LinkKind::Power).unwrap();
    let old = Snapshot::capture(0, &field, &valley, &Player::in_valley(), &Site::default());
    seed(
        &dir,
        &serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap(),
    );
    let path = dir.0.join("manual-1.sav");
    let bytes = fs::read(&path).unwrap();
    tap(&mut app, F9);
    let loaded = app.world().resource::<Field>();
    assert!(
        loaded.message.contains("cable sections returned"),
        "{}",
        loaded.message
    );
    assert_eq!(loaded.works.factory, expected);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    tap(&mut app, F6);
    tap(&mut app, F9);
    let again = app.world().resource::<Field>();
    assert!(
        again.message.starts_with("Loaded") && !again.message.contains("returned"),
        "{}",
        again.message
    );
    assert_eq!(again.works.factory, expected);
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
    assert!(w.factory.inventory.take(Item::Belt, 5));
    assert!(w.factory.inventory.take(Item::Iron, 2));
    for _ in 0..80 {
        w.tick(&mut valley);
    }
    let mut old = snapshot(&field, &valley, &Site::default());
    old.as_object_mut().unwrap().remove("directed_belts");
    old["works"]["factory"]["links"] = json!([{
        "from":from,"to":to,"kind":LinkKind::Belt, "sections":5,
        "transfers":2,"last_tick":80,"last_item":"Iron",
        "cargo":[
            {"item":"Iron","dispatched":40,"arrival":90,"proof":null},
            {"item":"Iron","dispatched":80,"arrival":130,"proof":null}
        ]
    }]);
    old["food"] = json!(0);
    old["works"]["factory"]["stations"][from.to_string()]["output"]["Roots"] =
        json!({"count": 2, "marks": []});
    old
}

#[test]
fn mixed_belts_refund_the_valid_load_once_and_retire_food() {
    for food_index in [0, 1] {
        let mut old = old_belt();
        let line = &mut old["works"]["factory"]["links"][0];
        line["cargo"][food_index]["item"] = json!("Berries");
        if food_index == 1 {
            line["last_item"] = json!("Berries");
        }
        let loaded = Snapshot::decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        loaded.validate().unwrap();
        assert_eq!(loaded.returned_belts, 1);
        assert!(loaded.works.factory.links.is_empty());
        assert_eq!(loaded.works.factory.inventory.get(Item::Belt), 5);
        assert_eq!(loaded.works.factory.inventory.get(Item::Iron), 1);
        let again = Snapshot::decode(&serde_json::to_vec(&loaded).unwrap()).unwrap();
        assert_eq!(again.returned_belts, 0);
        assert_eq!(again.works.factory, loaded.works.factory);
    }
}

#[test]
fn a_food_only_belt_returns_its_sections_without_replacing_the_load() {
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
        assert!(loaded.works.factory.links.is_empty());
        assert_eq!(loaded.works.factory.inventory.get(Item::Belt), 5);
        assert_eq!(loaded.works.factory.inventory.get(Item::Iron), 0);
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
