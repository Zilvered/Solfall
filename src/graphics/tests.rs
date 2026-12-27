//! Exercise the live pause menu and input schedule without a native window.
use super::{Graphics, Panel, Setting, menu::Action};
use crate::{
    Session,
    input_tests::{rig, tap},
};
use bevy::{prelude::*, window::CursorGrabMode};
use solfall::preferences::video::{Preset, Video};

fn click(app: &mut App, action: Action) {
    let id = {
        let world = app.world_mut();
        let mut buttons = world.query::<(Entity, &Action, &mut Interaction)>();
        let (id, _, mut interaction) = buttons
            .iter_mut(world)
            .find(|(_, button, _)| **button == action)
            .unwrap_or_else(|| panic!("Missing button {action:?}"));
        *interaction = Interaction::Pressed;
        id
    };
    app.update();
    app.update(); // A held pointer must not repeat a step.
    if let Some(mut interaction) = app.world_mut().get_mut::<Interaction>(id) {
        *interaction = Interaction::None;
    }
    app.update();
}

#[test]
fn pointer_edits_only_the_draft_and_cancel_discards_it() {
    let (mut app, _) = rig();
    let original = app.world().resource::<Graphics>().active;
    tap(&mut app, KeyCode::Escape);
    click(&mut app, Action::Open);
    assert!(app.world().resource::<Panel>().open);
    click(&mut app, Action::Edit(Setting::Cascades, 1));
    let edited = Video {
        preset: Preset::Custom,
        cascades: original.cascades + 1,
        ..original
    };
    assert_eq!(app.world().resource::<Panel>().draft, edited);
    assert_eq!(app.world().resource::<Graphics>().active, original);

    click(&mut app, Action::Cancel);
    assert!(!app.world().resource::<Panel>().open);
    assert!(app.world().resource::<Session>().paused);
    click(&mut app, Action::Open);
    let panel = app.world().resource::<Panel>();
    assert!(panel.open);
    assert_eq!(panel.draft, original);
}

#[test]
fn row_reset_and_preview_revert_do_not_reach_the_player() {
    use KeyCode::*;
    let (mut app, window) = rig();
    let original = app.world().resource::<Graphics>().active;
    let spawn = app.world().resource::<Session>().position;
    tap(&mut app, KeyW);
    let stopped = app.world().resource::<Session>().position;
    assert_ne!(stopped, spawn);
    tap(&mut app, Escape);
    tap(&mut app, KeyG);
    tap(&mut app, ArrowDown);
    assert_eq!(app.world().resource::<Panel>().selected, Setting::Aa);
    tap(&mut app, ArrowLeft);
    assert_ne!(app.world().resource::<Panel>().draft.aa, original.aa);
    tap(&mut app, KeyR);
    assert_eq!(app.world().resource::<Panel>().draft.aa, original.aa);
    assert_eq!(app.world().resource::<Session>().position, stopped);

    tap(&mut app, ArrowLeft);
    let preview = app.world().resource::<Panel>().draft;
    assert_ne!(preview, original);
    click(&mut app, Action::Apply);
    assert_eq!(app.world().resource::<Graphics>().active, preview);
    assert!(app.world().resource::<Panel>().remaining.is_some());

    tap(&mut app, Escape);
    let panel = app.world().resource::<Panel>();
    assert!(panel.open && panel.remaining.is_none());
    assert_eq!(panel.draft, original);
    assert_eq!(app.world().resource::<Graphics>().active, original);
    assert!(app.world().resource::<Session>().paused);

    tap(&mut app, Escape);
    assert!(!app.world().resource::<Panel>().open);
    let session = app.world().resource::<Session>();
    assert!(session.paused);
    assert_eq!(session.position, stopped);
    let cursor = &app.world().get::<Window>(window).unwrap().cursor_options;
    assert!(cursor.visible);
    assert_eq!(cursor.grab_mode, CursorGrabMode::None);
}

#[test]
fn preview_blocks_play_and_focus_loss_takes_priority_over_keep() {
    use KeyCode::*;
    let (mut app, window) = rig();
    let original = app.world().resource::<Graphics>().active;
    for key in [Escape, KeyG, ArrowLeft, Enter] {
        tap(&mut app, key);
    }
    assert!(app.world().resource::<Panel>().remaining.is_some());
    assert_ne!(app.world().resource::<Graphics>().active, original);

    // A stale press from the underlying pause menu must not resume gameplay.
    crate::input_tests::click(&mut app, |a| matches!(a, crate::hud::Action::Play));
    assert!(app.world().resource::<Session>().paused);
    assert!(app.world().resource::<Panel>().remaining.is_some());

    app.world_mut().send_event(bevy::window::WindowFocused {
        window,
        focused: false,
    });
    tap(&mut app, Enter);
    let panel = app.world().resource::<Panel>();
    assert!(panel.open && panel.remaining.is_none());
    assert_eq!(panel.draft, original);
    assert_eq!(app.world().resource::<Graphics>().active, original);
    assert!(app.world().resource::<Session>().paused);
}

#[test]
fn value_controls_are_reversible_and_presets_reset_to_high() {
    let high = Video::preset(Preset::High);
    let custom = Video::preset(Preset::Custom);
    for row in Setting::ROWS {
        if row == Setting::Preset {
            continue;
        }
        let mut edited = high;
        row.edit(&mut edited, 1);
        assert_eq!(edited.preset, Preset::Custom, "{row:?}");
        assert_ne!(edited, custom, "{row:?} changed only the preset label");
        for step in [-1, 0] {
            let mut restored = edited;
            row.edit(&mut restored, step);
            assert_eq!(restored, custom, "{row:?}, step {step}");
        }
    }

    let mut edge = Video::preset(Preset::Potato);
    Setting::Preset.edit(&mut edge, -1);
    assert_eq!(edge, Video::preset(Preset::Ultra));
    Setting::Preset.edit(&mut edge, 1);
    assert_eq!(edge, Video::preset(Preset::Potato));
    for preset in [
        Preset::Potato,
        Preset::Low,
        Preset::Medium,
        Preset::High,
        Preset::Ultra,
        Preset::Custom,
    ] {
        let mut video = Video::preset(preset);
        Setting::Preset.edit(&mut video, 0);
        assert_eq!(video, high, "{preset:?}");
    }
}

#[test]
fn disabling_shadows_protects_custom_values_until_reenabled() {
    let children = [
        Setting::Size,
        Setting::Distance,
        Setting::Cascades,
        Setting::Filter,
    ];
    let mut video = Video::default();
    for row in children {
        row.edit(&mut video, 1);
    }
    let tuned = video;
    Setting::Shadows.edit(&mut video, -1);
    assert!(!video.shadows);
    let disabled = video;
    for row in children {
        assert!(row.disabled(video), "{row:?}");
        for step in [1, 0] {
            row.edit(&mut video, step);
            assert_eq!(video, disabled, "{row:?}, step {step}");
        }
    }
    Setting::Shadows.edit(&mut video, 1);
    assert_eq!(video, tuned);
}
