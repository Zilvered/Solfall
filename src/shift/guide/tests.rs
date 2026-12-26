use super::*;
use crate::shift::saves::Report;
use solfall::console_view::ConsoleView;

fn opening() -> App {
    let mut app = App::new();
    app.init_resource::<Guide>()
        .init_resource::<Field>()
        .init_resource::<Session>()
        .init_resource::<ConsoleView>()
        .insert_resource(Player::in_valley())
        .insert_resource(Valley::new(0))
        .insert_resource(Report {
            slot: 1,
            layout: 0,
            busy: false,
            saved: 0,
            restores: 0,
            recovery: 0,
        })
        .add_systems(Update, update);
    let mut guide = app.world_mut().resource_mut::<Guide>();
    guide.open = true;
    guide.opening = true;
    app.update();
    app
}

#[test]
fn selection_survives_a_live_update_and_tracks_the_chosen_source() {
    let mut app = opening();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    assert_eq!(guide.destination(), Some(Destination::Resource(Item::Wood)));
    guide.choose(Choice::Next);
    app.update();
    let guide = app.world().resource::<Guide>();
    assert_eq!(
        guide.destination(),
        Some(Destination::Resource(Item::Stone))
    );
    let stone = guide.preview.clone().unwrap();
    let mut f = app.world_mut().resource_mut::<Field>();
    f.works.factory.inventory.add(Item::Wood, 4);
    f.revision += 1;
    app.update();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    assert_eq!(guide.preview.as_ref(), Some(&stone));
    guide.choose(Choice::Track);
    app.update();
    let guide = app.world().resource::<Guide>();
    assert!(guide.show_compass && !guide.open);
    assert_eq!(guide.route.as_ref(), Some(&stone));
}

#[test]
fn recovery_hides_the_book_and_restoring_discards_the_old_valley_pin() {
    let mut app = opening();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    guide.choose(Choice::Track);
    guide.open = true;
    app.world_mut().resource_mut::<Report>().recovery = 1;
    app.update();
    let guide = app.world().resource::<Guide>();
    assert!(!guide.open && !guide.show_compass);
    assert!(guide.pin.is_some());
    let mut report = app.world_mut().resource_mut::<Report>();
    report.restores = 1;
    report.layout = 2;
    report.recovery = 0;
    app.insert_resource(Valley::new(2));
    app.update();
    let guide = app.world().resource::<Guide>();
    assert!(guide.pin.is_none() && guide.route.is_none() && guide.preview.is_none());
    assert!(!guide.open && !guide.show_compass);
}

#[test]
fn a_missing_location_cannot_replace_a_useful_pin() {
    let mut guide = Guide {
        open: true,
        pin: Some(Destination::Resource(Item::Wood)),
        ..default()
    };
    guide.choose(Choice::Track);
    assert!(guide.open);
    assert_eq!(guide.pin, Some(Destination::Resource(Item::Wood)));
    guide.choose(Choice::Clear);
    assert!(guide.pin.is_none());
}
