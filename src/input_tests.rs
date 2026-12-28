//! Drive the ordinary input, controller, camera and menu systems in an isolated ECS world.
//! No native window, desktop input, GPU or filesystem is involved in these checks.
use super::*;
use bevy::window::WindowFocused;

pub(crate) fn rig() -> (App, Entity) {
    let mut app = App::new();
    let mut t = Time::<Real>::default();
    t.advance_by(std::time::Duration::from_millis(17));
    app.insert_resource(t)
        .init_resource::<Graphics>()
        .init_resource::<graphics::Panel>()
        .init_resource::<Player>()
        .init_resource::<Session>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<AccumulatedMouseMotion>()
        .insert_resource(Walls(vec![]))
        .add_event::<WindowFocused>()
        .add_systems(Startup, (setup, hud::setup))
        .add_systems(PostStartup, graphics::menu::setup)
        .add_systems(
            Update,
            (
                hud::buttons,
                controls,
                graphics::interact,
                camera,
                hud::refresh,
                graphics::menu::paint,
            )
                .chain(),
        );
    let w = app
        .world_mut()
        .spawn(Window {
            focused: true,
            ..default()
        })
        .id();
    app.update();
    app.update();
    (app, w)
}
pub(crate) fn tap(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset(key);
}
pub(crate) fn click(app: &mut App, action: fn(&hud::Action) -> bool) {
    let w = app.world_mut();
    let mut buttons = w.query::<(&hud::Action, &mut Interaction)>();
    let (_, mut interaction) = buttons.iter_mut(w).find(|(a, _)| action(a)).unwrap();
    *interaction = Interaction::Pressed;
    app.update();
}

#[test]
fn camera_uses_four_samples_unless_low_graphics_is_requested() {
    for (graphics, expected) in [
        (Graphics::default(), Msaa::Sample4),
        (Graphics::for_launch(true), Msaa::Off),
    ] {
        let mut app = App::new();
        app.insert_resource(graphics).add_systems(Startup, setup);
        app.update();
        let world = app.world_mut();
        let samples = world
            .query_filtered::<&Msaa, With<Camera3d>>()
            .single(world)
            .unwrap();
        assert_eq!(*samples, expected);
    }
}

#[test]
fn focus_pause_and_reentry_do_not_jump() {
    let (mut app, w) = rig();
    let yaw = app.world().resource::<Player>().yaw;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    app.update();
    let stop = app.world().resource::<Player>().motion.feet;
    assert!(stop.x > SPAWN.x);
    app.world_mut().get_mut::<Window>(w).unwrap().focused = false;
    app.update();
    assert!(app.world().resource::<Session>().paused);
    assert_eq!(
        app.world()
            .get::<Window>(w)
            .unwrap()
            .cursor_options
            .grab_mode,
        CursorGrabMode::None
    );
    app.world_mut().get_mut::<Window>(w).unwrap().focused = true;
    app.update();
    assert!(app.world().resource::<Session>().paused);
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::new(400., 12.);
    click(&mut app, |a| matches!(a, hud::Action::Play));
    assert!(!app.world().resource::<Session>().paused);
    let p = app.world().resource::<Player>();
    assert_eq!(p.motion.feet, stop);
    // A wrapped yaw may differ by a whole revolution without a change of view.
    let before = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
    let after = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
    assert!(before.distance(after) < 1e-5);
    assert_eq!(
        app.world()
            .get::<Window>(w)
            .unwrap()
            .cursor_options
            .grab_mode,
        CursorGrabMode::Confined
    );
}

#[test]
fn pause_buttons_and_slider_ignore_focus_loss_and_accept_the_first_click_back() {
    use bevy::ui::RelativeCursorPosition;

    let (mut app, window) = rig();
    tap(&mut app, KeyCode::Escape);
    let world = app.world_mut();
    world.resource_mut::<Session>().pause_on_focus_loss = false;
    let before = world.resource::<Session>().mix;
    let (mut drag, mut cursor) = world
        .query_filtered::<(&mut Interaction, &mut RelativeCursorPosition), With<hud::FootstepSlider>>()
        .single_mut(world)
        .unwrap();
    *drag = Interaction::Pressed;
    cursor.normalized = Some(Vec2::new(
        if before.footstep_volume > 0.5 { 0. } else { 1. },
        0.5,
    ));
    // A focus event can arrive before the window's final flag settles.
    world.send_event(WindowFocused {
        window,
        focused: false,
    });
    click(&mut app, |a| matches!(a, hud::Action::FocusPause));
    let s = app.world().resource::<Session>();
    assert!(s.background && s.paused && !s.pause_on_focus_loss);
    assert_eq!(s.mix, before);

    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    click(&mut app, |a| matches!(a, hud::Action::Play));
    assert!(app.world().resource::<Session>().paused);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    click(&mut app, |a| matches!(a, hud::Action::Play));
    let s = app.world().resource::<Session>();
    assert!(!s.background && !s.paused);
    assert_eq!(s.mix, before);
}

#[test]
fn menu_settings_and_reset_survive_pause() {
    let (mut app, _) = rig();
    tap(&mut app, KeyCode::F3);
    assert!(app.world().resource::<Session>().debug);
    tap(&mut app, KeyCode::Space);
    assert!(app.world().resource::<Session>().position.y > 0.);
    tap(&mut app, KeyCode::Escape);
    assert!(app.world().resource::<Session>().paused);
    click(&mut app, |a| matches!(a,hud::Action::Fov(v) if *v>0.));
    click(
        &mut app,
        |a| matches!(a,hud::Action::Sensitivity(v) if *v<0.),
    );
    tap(&mut app, KeyCode::KeyR);
    assert_eq!(app.world().resource::<Session>().position, SPAWN);
    click(&mut app, |a| matches!(a, hud::Action::Restart));
    let s = app.world().resource::<Session>();
    assert_eq!(s.fov, 75.);
    assert!(s.sensitivity < 0.12);
    assert!(!s.paused);
    assert_eq!(s.position, SPAWN);
    assert_eq!(s.speed, 0.);
    assert!(s.grounded);
}

#[test]
fn look_clamps_and_facing_stays_horizontal() {
    let (mut app, _) = rig();
    tap(&mut app, KeyCode::F4);
    assert!(!app.world().resource::<Session>().smooth);
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::new(6000., -10000.);
    app.update();
    let p = app.world().resource::<Player>();
    assert!((p.pitch.to_degrees() - 85.).abs() < 0.01);
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::ZERO;
    tap(&mut app, KeyCode::KeyW);
    let p = app.world().resource::<Player>();
    assert_eq!(p.motion.feet.y, 0.);
    assert!(p.motion.feet.x > SPAWN.x);
    tap(&mut app, KeyCode::KeyR);
    assert_eq!(app.world().resource::<Player>().motion.feet, SPAWN);
}

#[test]
fn a_held_modifier_cannot_block_fresh_movement_on_resume() {
    use KeyCode::*;
    let (mut app, _) = rig();
    tap(&mut app, Escape);
    for key in [ShiftLeft, KeyS] {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
    }
    tap(&mut app, Escape);
    assert_eq!(app.world().resource::<Player>().motion.feet, SPAWN);
    tap(&mut app, KeyW);
    assert!(app.world().resource::<Player>().motion.feet.x > SPAWN.x);
    let stopped = app.world().resource::<Player>().motion.feet;
    app.update();
    assert_eq!(app.world().resource::<Player>().motion.feet, stopped);
}

fn remapped_movement() -> Movement {
    use solfall::preferences::Action::{Jump, Sprint};
    let mut movement = Movement::default();
    movement.arrows().unwrap();
    movement.rebind(Sprint, KeyCode::KeyY).unwrap();
    movement.rebind(Jump, KeyCode::ShiftRight).unwrap();
    movement
}

#[test]
fn remapped_movement_waits_for_release_and_replaces_the_default_keys() {
    use KeyCode::*;
    let (mut app, _) = rig();
    tap(&mut app, Escape);
    app.world_mut().resource_mut::<Session>().movement = remapped_movement();
    for key in [ArrowDown, KeyY, ShiftRight] {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
    }
    tap(&mut app, Escape);
    assert_eq!(app.world().resource::<Session>().position, SPAWN);
    tap(&mut app, ArrowUp);
    let s = app.world().resource::<Session>();
    assert!(s.position.x > SPAWN.x && s.grounded);
    assert!((s.speed - 5.).abs() < 0.01);
    let stop = s.position;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    for old in [KeyW, KeyA, KeyS, KeyD, Space] {
        tap(&mut app, old);
        assert_eq!(app.world().resource::<Session>().position, stop);
    }
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyY);
    tap(&mut app, ArrowDown);
    let s = app.world().resource::<Session>();
    assert!(s.position.x < stop.x && (s.speed - 8.).abs() < 0.01);
    tap(&mut app, ShiftRight);
    assert!(app.world().resource::<Session>().position.y > 0.);
}

#[test]
fn pause_keycaps_follow_movement_edits_without_reopening() {
    fn labels(app: &mut App) -> [String; 3] {
        let world = app.world_mut();
        let mut result: [String; 3] = default();
        for (field, text) in world.query::<(&hud::Readout, &Text)>().iter(world) {
            let index = match field {
                hud::Readout::Directions => 0,
                hud::Readout::Sprint => 1,
                hud::Readout::Jump => 2,
                _ => continue,
            };
            result[index].clone_from(&text.0);
        }
        result
    }
    let (mut app, _) = rig();
    tap(&mut app, KeyCode::Escape);
    assert_eq!(labels(&mut app), ["WASD", "Shift", "Space"]);
    app.world_mut().resource_mut::<Session>().movement = remapped_movement();
    app.update();
    assert_eq!(labels(&mut app), ["↑←↓→", "Y", "R Shift"]);
}

#[test]
fn movement_editor_owns_escape_and_blocks_underlying_pause_actions() {
    use KeyCode::*;
    let (mut app, _) = rig();
    tap(&mut app, Escape);
    tap(&mut app, F2);
    assert!(
        !app.world().resource::<Session>().controls_menu,
        "The yard has no editor"
    );
    app.insert_resource(shift::saves::Report {
        machine_tour: false,
        slot: 1,
        layout: 0,
        busy: false,
        saved: 0,
        restores: 0,
        recovery: 0,
    });
    tap(&mut app, F2);
    assert!(app.world().resource::<Session>().controls_menu);
    for key in [Escape, F6, F3, F4, KeyW] {
        tap(&mut app, key);
    }
    click(&mut app, |a| matches!(a, hud::Action::Play));
    let s = app.world().resource::<Session>();
    assert!(s.paused && s.controls_menu && !s.save_menu);
    assert!(!s.debug && s.smooth);
    assert_eq!(s.position, SPAWN);
}

#[test]
fn resuming_with_a_held_key_does_not_freeze_gravity() {
    let (mut app, _) = rig();
    tap(&mut app, KeyCode::Space);
    tap(&mut app, KeyCode::Escape);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    click(&mut app, |a| matches!(a, hud::Action::Play));
    for _ in 0..60 {
        app.update();
    }
    let s = app.world().resource::<Session>();
    assert!(s.grounded);
    assert_eq!(s.position, SPAWN);
}

#[test]
fn test_pan_bypasses_mouse_and_stops_on_release() {
    let (mut app, _) = rig();
    app.update();
    let start = app.world().resource::<Player>().yaw;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F5);
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::new(300., 100.);
    for _ in 0..50 {
        app.update();
    }
    let p = app.world().resource::<Player>();
    let end = p.yaw;
    let traveled = (end - start).rem_euclid(std::f32::consts::TAU).to_degrees();
    assert!((traveled - 45. * 0.017 * 50.).abs() < 0.01);
    assert_eq!(p.pitch, 0.);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset(KeyCode::F5);
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::ZERO;
    app.update();
    assert!((app.world().resource::<Player>().yaw - end).abs() < 0.00001);
}

#[test]
fn journal_releases_the_cursor_and_requires_fresh_movement_after_close() {
    use KeyCode::*;
    use shift::guide::Guide;
    let (mut app, window) = rig();
    app.init_resource::<shift::Field>().init_resource::<Guide>();
    let original = app.world().resource::<Session>().position;
    let yaw = app.world().resource::<Player>().yaw;
    tap(&mut app, KeyJ);
    assert!(app.world().resource::<Guide>().open);
    let cursor = &app.world().get::<Window>(window).unwrap().cursor_options;
    assert!(cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::None);
    for key in [KeyW, ShiftLeft, Space, F5] {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
    }
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::splat(160.);
    tap(&mut app, Escape);
    app.world_mut()
        .resource_mut::<AccumulatedMouseMotion>()
        .delta = Vec2::ZERO;
    for _ in 0..6 {
        app.update();
    }
    assert!(!app.world().resource::<Guide>().open);
    assert!(!app.world().resource::<Session>().paused);
    assert_eq!(app.world().resource::<Session>().position, original);
    let before = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
    let after = Quat::from_rotation_y(app.world().resource::<Player>().yaw) * Vec3::NEG_Z;
    assert!(before.distance(after) < 1e-5);
    let cursor = &app.world().get::<Window>(window).unwrap().cursor_options;
    assert!(!cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::Confined);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    tap(&mut app, KeyW);
    assert_ne!(app.world().resource::<Session>().position, original);
}

#[test]
fn losing_focus_closes_the_journal_and_pauses() {
    use shift::guide::Guide;
    let (mut app, window) = rig();
    app.init_resource::<shift::Field>().init_resource::<Guide>();
    tap(&mut app, KeyCode::KeyJ);
    app.world_mut().send_event(WindowFocused {
        window,
        focused: false,
    });
    app.update();
    assert!(!app.world().resource::<Guide>().open);
    assert!(app.world().resource::<Session>().paused);
    assert!(
        app.world()
            .get::<Window>(window)
            .unwrap()
            .cursor_options
            .visible
    );
    tap(&mut app, KeyCode::KeyJ);
    assert!(!app.world().resource::<Guide>().open);
}

#[test]
fn alt_tab_with_a_machine_open_never_latches_movement_or_releases_a_manual_pause() {
    use KeyCode::*;
    use solfall::console_view::ConsoleView;
    use solfall_sim::{Factory, Item, StationKind, Tile};
    for pause in [true, false] {
        let (mut app, w) = rig();
        let mut factory = Factory::default();
        factory.inventory.add(Item::Stone, 8);
        let hearth = factory.place(StationKind::Hearth, Tile::default()).unwrap();
        let mut view = ConsoleView::default();
        view.open(&factory, hearth).unwrap();
        app.insert_resource(view)
            .init_resource::<ButtonInput<MouseButton>>();
        app.world_mut()
            .resource_mut::<Session>()
            .pause_on_focus_loss = pause;
        app.update();
        for key in [KeyW, ShiftLeft, Tab, AltLeft] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.world_mut().get_mut::<Window>(w).unwrap().focused = false;
        let before = app.world().resource::<Player>().motion.feet;
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(app.world().resource::<Session>().paused, pause);
        assert!(app.world().resource::<Session>().background);
        assert_eq!(app.world().resource::<ConsoleView>().is_open(), !pause);
        assert_eq!(app.world().resource::<Player>().motion.feet, before);
        assert!(
            app.world()
                .resource::<ButtonInput<KeyCode>>()
                .get_pressed()
                .next()
                .is_none()
        );
        assert!(
            !app.world()
                .resource::<ButtonInput<MouseButton>>()
                .pressed(MouseButton::Left)
        );
        app.world_mut().get_mut::<Window>(w).unwrap().focused = true;
        app.update();
        if pause {
            tap(&mut app, Escape);
        } else {
            app.world_mut().resource_mut::<ConsoleView>().close();
        }
        app.update();
        assert!(!app.world().resource::<Session>().background);
        assert!(!app.world().resource::<Session>().paused);
        assert_eq!(
            app.world()
                .get::<Window>(w)
                .unwrap()
                .cursor_options
                .grab_mode,
            CursorGrabMode::Confined
        );
        tap(&mut app, KeyW);
        assert_ne!(app.world().resource::<Player>().motion.feet, before);
        tap(&mut app, Escape);
        app.world_mut().get_mut::<Window>(w).unwrap().focused = false;
        app.update();
        app.world_mut().get_mut::<Window>(w).unwrap().focused = true;
        app.update();
        assert!(app.world().resource::<Session>().paused);
    }
}
