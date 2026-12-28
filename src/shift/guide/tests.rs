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
            machine_tour: false,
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
fn following_can_stop_without_a_waypoint_and_does_not_survive_a_reload() {
    let mut app = opening();
    let mut field = app.world_mut().resource_mut::<Field>();
    let f = &mut field.works.factory;
    for (item, n) in [(Item::Wood, 6), (Item::Stone, 3), (Item::Fiber, 1)] {
        f.inventory.add(item, n);
    }
    f.place(StationKind::Workbench, solfall_sim::Tile::default())
        .unwrap();
    app.world_mut()
        .resource_mut::<Guide>()
        .choose(Choice::Follow);
    app.update();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    assert!(guide.pin.is_none() && guide.instruction().unwrap().action.contains("Craft"));
    guide.choose(Choice::Clear);
    assert!(guide.instruction().is_none());
    guide.choose(Choice::Follow);
    app.world_mut().resource_mut::<Report>().restores = 1;
    app.update();
    assert!(app.world().resource::<Guide>().following.is_none());
}

#[test]
fn disabling_tutorial_clears_steps_but_manual_navigation_is_independent() {
    let mut app = opening();
    app.world_mut()
        .resource_mut::<Guide>()
        .choose(Choice::Track);
    app.update();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    assert!(guide.show_compass);
    guide.choose(Choice::Follow);
    app.update();
    let guide = app.world().resource::<Guide>();
    assert!(guide.instruction().unwrap().action.contains("wood"));
    assert!(!guide.show_compass && guide.pin.is_none() && guide.route.is_none());
    app.world_mut().resource_mut::<Session>().tutorial = false;
    app.update();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    assert!(guide.instruction().is_none() && guide.following.is_none());
    guide.open = true;
    guide.opening = true;
    app.update();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    guide.choose(Choice::Follow);
    assert!(guide.open && guide.following.is_none());
    guide.choose(Choice::Track);
    app.update();
    assert!(app.world().resource::<Guide>().show_compass);
    app.world_mut().resource_mut::<Session>().tutorial = true;
    app.update();
    let guide = app.world().resource::<Guide>();
    assert!(guide.show_compass && guide.following.is_none());
}

#[test]
fn selection_survives_a_live_update_and_tracks_the_chosen_source() {
    let mut app = opening();
    let mut guide = app.world_mut().resource_mut::<Guide>();
    assert_eq!(guide.entries[guide.selected].title, "Workbench");
    guide.choose(Choice::Select(1));
    assert_eq!(guide.entries[guide.selected].title, "Stone pick");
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

#[test]
fn chapter_navigation_stays_locked_until_the_copper_trial_and_home_returns_to_live_progress() {
    let mut g = Guide::default();
    let mut field = Field::default();
    g.choose(Choice::Chapter(Chapter::Industry));
    assert_eq!(g.chapter, Chapter::Workshop);
    field.works.factory.progress.copper_trial = true;
    g.industry_unlocked = true;
    g.choose(Choice::Goal);
    g.rebuild(&field);
    assert_eq!(g.chapter, Chapter::Industry);
    assert_eq!(g.entries[g.selected].title, "Basic Mechanics");
    g.choose(Choice::Chapter(Chapter::Workshop));
    g.rebuild(&field);
    assert_eq!(g.entries[g.selected].title, "Double copper");
    field
        .works
        .factory
        .progress
        .studies
        .extend(&solfall_sim::Study::ALL[..4]);
    g.choose(Choice::Goal);
    g.rebuild(&field);
    assert_eq!(g.entries[g.selected].title, "Electric plate");
    field.works.factory.progress.electric_plates = 1;
    g.rebuild(&field);
    assert_eq!(g.entries[g.selected].title, "Electric plate");
    assert_eq!(g.entries[g.goal].title, "Material Handling");
}
