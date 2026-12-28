use super::*;
use crate::shift::workshop::{Installations, Kind, Player, blocks_spawn, ground};
use solfall_sim::Item;

#[test]
fn conveyor_drag_charges_one_combined_bill_and_preserves_the_locked_stack() {
    use solfall_sim::Study;
    let mut valley = Valley::new(0);
    let mut field = Field::default();
    let mut plant = Plant::default();
    let area = Area {
        feet: Vec3::new(-10., 0., 3.),
        ground: &ground,
        blocked: &blocks_spawn,
    };
    let f = &mut field.works.factory;
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress.studies.extend(Study::ALL);
    f.inventory.add(Item::Belt, 68);
    let layout = &mut field.pack.layout;
    layout.reconcile(&f.inventory);
    let reserved = layout.find(Item::Belt).unwrap();
    assert_eq!(layout.count(reserved), 64);
    layout.toggle_lock(reserved);
    field.workshop.choose(Kind::BeltPost);
    let mut input = |field: &mut Field, x: f32, mouse: &ButtonInput<MouseButton>, world, key| {
        field.conveyor_mouse(mouse, world);
        let mut keys = ButtonInput::default();
        if let Some(key) = key {
            keys.press(key);
        }
        field.lay_conveyor(&keys, Some(Vec3::X * x), &mut valley, area, &mut plant);
    };
    let mut down = ButtonInput::default();
    down.press(MouseButton::Left);
    let mut up = down.clone();
    up.clear();
    up.release(MouseButton::Left);
    input(&mut field, -14., &down, false, None);
    input(&mut field, -14., &up, true, None);
    assert!(field.works.factory.stations.is_empty());
    input(&mut field, -14., &down, true, None);
    let start = field.workshop.conveyor.anchor.unwrap();
    let partial = field.works.clone();
    assert_eq!(partial.factory.inventory.get(Item::Belt), 67);
    input(&mut field, -8., &up, true, None);
    assert_eq!(field.works, partial);
    assert!(field.message.contains("Unlock Belt section"));
    // Three sections alone would be affordable. The fourth pays for the
    // free end, so a failed confirmation must not leave an unrequested post.
    field.works.factory.inventory.add(Item::Belt, 1);
    field.pack.layout.reconcile(&field.works.factory.inventory);
    input(&mut field, -8., &default(), true, Some(KeyCode::KeyE));
    assert_eq!(field.works.factory.links.len(), 1);
    let link = &field.works.factory.links[0];
    assert_eq!(link.from, start);
    assert_eq!(field.workshop.conveyor.anchor, Some(link.to));
    assert_eq!(field.works.factory.inventory.get(Item::Belt), 64);
    assert_eq!(field.pack.layout.count(reserved), 64);
    let idle = ButtonInput::default();
    for x in [-14., -8., -14.] {
        input(&mut field, x, &idle, true, Some(KeyCode::KeyQ));
    }
    assert!(field.works.factory.links.is_empty());
    assert!(field.works.factory.stations.is_empty());
    assert_eq!(field.works.factory.inventory.get(Item::Belt), 69);
    assert!(field.pack.layout.locked(reserved));
}

#[test]
fn one_boiler_can_serve_two_crushers_without_charging_twice() {
    use crate::shift::pack::layout::BAR;
    use Item::{Casing, Gear, Pipe, Stone, Valve, Wood};
    use KeyCode::*;

    let mut valley = Valley::new(1);
    let mut field = Field::default();
    let mut plant = Plant::default();
    let player = Player::in_valley();
    let area = Area {
        feet: player.motion.feet,
        ground: &ground,
        blocked: &blocks_spawn,
    };
    for (item, count) in [
        (Wood, 4),
        (Stone, 12),
        (Casing, 3),
        (Gear, 4),
        (Valve, 1),
        (Pipe, 64),
    ] {
        field.works.factory.inventory.add(item, count);
    }
    let mut place = |kind, x, z| {
        field
            .works
            .place(&mut valley, area, kind, Vec3::new(x, 0., z), 3)
            .unwrap()
    };
    place(Kind::Workbench, -4., 0.);
    let boiler = place(Kind::Boiler, 4., 2.);
    let far = place(Kind::Crusher, 4., -2.);
    let near = place(Kind::Crusher, 4., 4.);
    field.works.sync(&mut plant);

    let mut press = |field: &mut Field, target, held: &[KeyCode]| {
        field.target = Target::Station(target);
        let mut keys = ButtonInput::default();
        for &key in held {
            keys.press(key);
        }
        assert!(field.handle_workshop(&keys, &player, &mut valley, &mut plant, &default()));
        assert_eq!(field.workshop.source, Some(boiler));
    };
    press(&mut field, boiler, &[KeyX]);
    let layout = &mut field.pack.layout;
    layout.reconcile(&field.works.factory.inventory);
    let reserved = layout.find(Pipe).unwrap();
    layout.toggle_lock(reserved);
    press(&mut field, far, &[]);
    assert!(field.workshop.note.contains("Unlock Bronze pipe"));
    press(&mut field, far, &[KeyE]);
    assert!(field.works.factory.links.is_empty());
    assert_eq!(field.works.factory.inventory.get(Pipe), 64);
    field.works.factory.inventory.add(Pipe, 4);
    let layout = &mut field.pack.layout;
    layout.reconcile(&field.works.factory.inventory);
    let spare = (0..50)
        .find(|&i| layout.stock(i) == Some(Pipe) && i != reserved)
        .unwrap();
    assert!(layout.move_slot(spare, BAR));
    for (target, remaining) in [(far, 2), (near, 1)] {
        press(&mut field, target, &[ShiftLeft, KeyE]);
        let f = &field.works.factory;
        assert_eq!(f.inventory.get(Pipe), 64 + remaining);
        assert_eq!(field.pack.layout.count(reserved), 64);
        assert_eq!(field.pack.layout.count(BAR), remaining);
        assert!(
            f.links
                .iter()
                .any(|l| l.from == boiler && l.to == target && l.kind == LinkKind::Steam)
        );
    }
    let paid = field.works.clone();
    assert_eq!(paid.factory.links.len(), 2);
    press(&mut field, near, &[ShiftLeft, KeyE]);
    assert_eq!(field.works, paid);

    // Run Escape through the player controls without a native window.
    let mut escape = ButtonInput::default();
    escape.press(Escape);
    let mut app = App::new();
    app.insert_resource(field)
        .insert_resource(player)
        .insert_resource(escape)
        .insert_resource(crate::Walls(vec![]))
        .init_resource::<Time<Real>>()
        .init_resource::<crate::Session>()
        .init_resource::<crate::AccumulatedMouseMotion>()
        .add_event::<bevy::window::WindowFocused>()
        .add_systems(Update, crate::controls);
    app.world_mut().spawn(Window {
        visible: false,
        ..default()
    });
    app.update();
    let field = app.world().resource::<Field>();
    assert_eq!(field.workshop.source, None);
    assert!(!app.world().resource::<crate::Session>().paused);
    let bytes = serde_json::to_vec(&field.works).unwrap();
    let restored: Installations = serde_json::from_slice(&bytes).unwrap();
    restored.validate(&mut Valley::new(1), area).unwrap();
    assert_eq!(restored, paid);
}
