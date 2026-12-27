use super::*;
use crate::building::Finish;
use render::Layer;
use solfall_sim::{Recipe, StationKind};
use std::collections::BTreeSet;

const FEET: Vec3 = Vec3::new(8., 0., 6.);
fn flat(_: f32, _: f32) -> f32 {
    0.
}
fn free(_: Block) -> bool {
    false
}
fn plan(shape: Shape) -> Plan {
    Plan::new(shape, Finish::Timber, 0, 0, 0, 0)
}
fn stock() -> Factory {
    let mut factory = Factory::default();
    for item in [
        Item::Wood,
        Item::Stone,
        Item::GlassPane,
        Item::SteelPlate,
        Item::CopperWire,
    ] {
        factory.inventory.add(item, 32);
    }
    factory
        .place(StationKind::Workbench, Tile::new(1, 0, 1))
        .unwrap();
    factory.craft(Recipe::Plank, 8).unwrap();
    factory
}
fn place(site: &mut Site, factory: &mut Factory, p: Plan) -> Id {
    site.place(factory, p, flat, FEET, free).unwrap()
}

#[test]
fn all_bills_have_one_charge_per_item_and_claim_actual_materials() {
    for shape in Shape::ALL {
        for finish in [Finish::Timber, Finish::Metal] {
            let plan = Plan::new(shape, finish, 0, 0, 0, 0);
            let mut seen = BTreeSet::new();
            for (item, n) in bill(&plan) {
                assert!(n > 0 && seen.insert(item));
            }
            assert!(seen.contains(&match finish {
                Finish::Timber => Item::Plank,
                Finish::Metal => Item::SteelPlate,
            }));
        }
    }
    assert_eq!(
        bill(&plan(Shape::Lamp)).collect::<Vec<_>>(),
        [
            (Item::Plank, 1),
            (Item::CopperWire, 1),
            (Item::GlassPane, 1)
        ]
    );
}

#[test]
fn a_stale_preview_cannot_spend_half_a_bill_or_leave_a_partial_build() {
    let mut site = Site::default();
    let mut factory = stock();
    let p = plan(Shape::Foundation);
    let initial = site.generation();
    assert_eq!(
        site.preview(&factory, p.clone(), flat, FEET, free).result,
        Ok(())
    );
    assert!(factory.inventory.take(Item::Stone, 31));
    let before = factory.clone();
    assert_eq!(
        site.place(&mut factory, p.clone(), flat, FEET, free),
        Err(SiteError::Need(Item::Stone, 1))
    );
    assert_eq!(factory, before);
    factory.inventory.add(Item::Stone, 1);
    let before = factory.clone();
    assert_eq!(
        site.place(&mut factory, p.clone(), flat, FEET, |_| true),
        Err(SiteError::Layout(BuildError::Obstructed))
    );
    assert_eq!(factory, before);
    assert_eq!(site.generation(), initial);
    let id = place(&mut site, &mut factory, p.clone());
    assert_eq!(id, 1);
    assert_eq!(factory.inventory.get(Item::Plank), 30);
    assert_eq!(factory.inventory.get(Item::Stone), 0);
    assert_eq!(site.remove(&mut factory, id, free).unwrap(), p);
    assert_eq!(factory, before);
    assert!(site.remove(&mut factory, id, free).is_err());
    assert_eq!(factory, before);
}

#[test]
fn a_deck_must_be_clear_and_a_refund_must_fit() {
    let mut site = Site::default();
    let mut factory = stock();
    let deck = place(&mut site, &mut factory, plan(Shape::Foundation));
    let station = factory
        .place(StationKind::Hearth, Tile::new(0, 0, 0))
        .unwrap();
    assert_eq!(
        site.remove(&mut factory, deck, free),
        Err(SiteError::Equipment)
    );
    factory.dismantle(station).unwrap();
    assert_eq!(
        site.remove(&mut factory, deck, |band| band.min.y > 0.),
        Err(SiteError::Equipment)
    );
    let count = factory.inventory.get(Item::Stone);
    factory.inventory.add(Item::Stone, u32::MAX - count);
    let before = factory.clone();
    assert_eq!(
        site.remove(&mut factory, deck, free),
        Err(SiteError::NoRoom(Item::Stone))
    );
    assert_eq!(factory, before);
    assert!(site.buildings.get(deck).is_some());
}

#[test]
fn workshop_and_keepsakes_survive_json_and_require_real_progress() {
    let mut site = Site::default();
    let mut factory = stock();
    place(&mut site, &mut factory, plan(Shape::Foundation));
    let door = place(&mut site, &mut factory, plan(Shape::Doorway));
    assert_eq!(site.toggle_door(door, FEET, free), Ok(true));
    assert!(site.toggle_door(door, FEET, |_| true).is_err());
    let mut plate = plan(Shape::Sign);
    plate.sign = Some(Sign::FirstPlate(1));
    assert_eq!(
        site.preview(&factory, plate.clone(), flat, FEET, free)
            .result,
        Err(SiteError::FirstPlateLocked)
    );
    factory.progress.electric_plates = 1;
    let display = place(&mut site, &mut factory, plate);
    assert_eq!(factory.inventory.get(Item::SteelPlate), 31);
    assert!(site.rename(display, "another").is_err());
    let mut stamp = Plan::new(Shape::Sign, Finish::Metal, 0, 0, -1, 2);
    stamp.sign = Some(Sign::ExitStamp("2030-12-04".into()));
    assert_eq!(
        site.place(&mut factory, stamp.clone(), flat, FEET, free),
        Err(SiteError::StampLocked)
    );
    factory.progress.complete = true;
    let stamp = place(&mut site, &mut factory, stamp);
    assert_eq!(factory.inventory.get(Item::SteelPlate), 30);
    let text = serde_json::to_string(&site).unwrap();
    assert!(!text.contains("changes"));
    let mut restored: Site = serde_json::from_str(&text).unwrap();
    assert_eq!(restored, site);
    assert_ne!(restored.generation(), site.generation());
    assert!(restored.buildings.get(door).unwrap().open);
    assert!(restored.validate(&factory, flat, free).is_ok());
    assert!(restored.validate(&factory, |_, _| 1., free).is_err());
    assert!(restored.validate(&factory, flat, |_| true).is_err());
    factory.progress.complete = false;
    assert_eq!(
        restored.validate(&factory, flat, free),
        Err(SiteError::StampLocked)
    );
    restored.remove(&mut factory, display, free).unwrap();
    assert_eq!(factory.inventory.get(Item::SteelPlate), 31);
    restored.remove(&mut factory, stamp, free).unwrap();
    assert_eq!(factory.inventory.get(Item::SteelPlate), 32);
}

fn app() -> App {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_plugins(SitePlugin);
    app
}

fn layer(app: &mut App, layer: Layer) -> Option<Entity> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Layer)>();
    let mut matches = query.iter(world).filter(|(_, l)| **l == layer);
    let found = matches.next().map(|(e, _)| e);
    assert!(matches.next().is_none(), "duplicate {layer:?} batch");
    found
}

#[test]
fn construction_plugin_updates_one_chunk_caches_letters_and_drops_old_saves() {
    let mut app = app();
    let mut factory = stock();
    let (door, sign) = {
        let mut site = app.world_mut().resource_mut::<Site>();
        place(&mut site, &mut factory, plan(Shape::Foundation));
        let door = place(&mut site, &mut factory, plan(Shape::Doorway));
        let sign = place(&mut site, &mut factory, plan(Shape::Sign));
        let mut far = plan(Shape::Foundation);
        far.x = -9;
        place(&mut site, &mut factory, far);
        (door, sign)
    };
    app.update();
    let entry = Layer::Structure((0, 0));
    let other = Layer::Structure((-2, 0));
    let old = layer(&mut app, entry).unwrap();
    let unchanged = layer(&mut app, other).unwrap();
    let label = layer(&mut app, Layer::Letters).unwrap();
    app.world_mut()
        .resource_mut::<Site>()
        .toggle_door(door, FEET, free)
        .unwrap();
    app.update();
    let new = layer(&mut app, entry).unwrap();
    assert_ne!(old, new);
    assert_eq!(layer(&mut app, other), Some(unchanged));
    assert_eq!(layer(&mut app, Layer::Letters), Some(label));
    app.world_mut()
        .resource_mut::<Site>()
        .rename(sign, "Mill 2")
        .unwrap();
    app.update();
    let renamed = layer(&mut app, Layer::Letters).unwrap();
    assert_ne!(label, renamed);
    assert_eq!(layer(&mut app, entry), Some(new));
    let restored: Site =
        serde_json::from_str(&serde_json::to_string(app.world().resource::<Site>()).unwrap())
            .unwrap();
    app.insert_resource(restored);
    app.update();
    assert_ne!(layer(&mut app, entry).unwrap(), new);
    assert_ne!(layer(&mut app, Layer::Letters).unwrap(), renamed);
    app.insert_resource(Site::default());
    app.update();
    assert_eq!(layer(&mut app, entry), None);
    assert_eq!(layer(&mut app, other), None);
    assert_eq!(layer(&mut app, Layer::Letters), None);
}

#[test]
fn preview_only_swaps_material_when_validity_changes_and_expires_on_load() {
    let mut app = app();
    let factory = stock();
    let p = plan(Shape::Foundation);
    let valid = app
        .world()
        .resource::<Site>()
        .preview(&factory, p.clone(), flat, FEET, free);
    let invalid = app
        .world()
        .resource::<Site>()
        .preview(&factory, p, flat, FEET, |_| true);
    app.world_mut().resource_mut::<Ghost>().show(&valid, false);
    app.update();
    let entity = layer(&mut app, Layer::Preview).unwrap();
    let mesh = app.world().get::<Mesh3d>(entity).unwrap().0.id();
    let tint = |app: &App| {
        app.world()
            .get::<MeshMaterial3d<StandardMaterial>>(entity)
            .unwrap()
            .0
            .id()
    };
    let before = tint(&app);
    app.world_mut().resource_mut::<Ghost>().show(&valid, true);
    app.update();
    let warning = tint(&app);
    assert_ne!(warning, before);
    assert_eq!(app.world().get::<Mesh3d>(entity).unwrap().0.id(), mesh);
    app.world_mut().resource_mut::<Ghost>().show(&invalid, true);
    app.update();
    assert_ne!(warning, tint(&app));
    assert_eq!(layer(&mut app, Layer::Preview), Some(entity));
    assert_eq!(app.world().get::<Mesh3d>(entity).unwrap().0.id(), mesh);
    assert_ne!(before, tint(&app));
    app.world_mut().resource_mut::<Ghost>().clear();
    app.update();
    assert_eq!(layer(&mut app, Layer::Preview), None);
    app.world_mut().resource_mut::<Ghost>().show(&valid, false);
    app.insert_resource(Site::default());
    app.update();
    assert_eq!(layer(&mut app, Layer::Preview), None);
}
