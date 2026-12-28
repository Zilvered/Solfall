//! The pause menu and title use the same rows, focus rules and slot labels.
//! Only an explicit confirmation or a successful save may close the game.
use super::{Intent, MenuInput, Presentation, Row, Session, back, label, saved};
use crate::shift::saves::{
    Report,
    paused::{Desk, Phase, Request},
};
use bevy::prelude::*;
use std::time::Duration;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    #[default]
    Home,
    Slots {
        quit: bool,
    },
    Replace {
        slot: u8,
        quit: bool,
    },
    Writing {
        quit: bool,
    },
    Discard,
    Saved,
    Failed,
}

#[derive(Default)]
pub(super) struct Dialog {
    page: Page,
    pointer: Option<Vec2>,
    elapsed: Duration,
    click: Option<(Vec2, Duration)>,
}

impl Dialog {
    // Rows share hitboxes across pages. Ignore both a second click and tiny
    // hover movements that would select Replace instead of the default Back.
    fn guarded(&mut self, cursor: Option<Vec2>, now: Duration, keyboard: bool) -> bool {
        if keyboard
            || self.click.is_some_and(|(origin, at)| {
                now.saturating_sub(at) >= Duration::from_millis(500)
                    || cursor.is_some_and(|p| p.distance_squared(origin) > 36.)
            })
        {
            self.click = None;
        }
        self.click.is_some()
    }
}

fn save_action(report: &Report) -> &'static str {
    if report.machine_tour {
        "Save tour"
    } else {
        "Save shift"
    }
}

impl Page {
    fn present(self, desk: &Desk, report: &Report) -> Presentation {
        let tour = report.machine_tour;
        let session = if tour { "tour" } else { "shift" };
        let mut menu = match self {
            Self::Home => {
                let can_save = report.recovery == 0 && !report.busy;
                let note = if report.busy {
                    "Wait for the current save operation to finish."
                } else if report.recovery != 0 {
                    "Resume first. Press F10 to use the backup or F7 to cancel recovery."
                } else {
                    "Your workshop is paused. Saving here leaves the autosave alone."
                };
                Presentation::menu(
                    "Save / quit",
                    if tour {
                        format!("Machine tour    /    {} selected", label(report.slot))
                    } else {
                        format!(
                            "Valley {}    /    {} selected",
                            report.layout + 1,
                            label(report.slot)
                        )
                    },
                    vec![
                        Row::new(save_action(report), "Choose a manual slot").available(can_save),
                        Row::new("Save and quit", "Close after the save succeeds")
                            .available(can_save),
                        Row::new("Quit without saving", "Leave your saves unchanged")
                            .available(!report.busy),
                        Row::new("Back", "Return to the pause menu"),
                    ],
                    note,
                )
            }
            Self::Slots { quit } => {
                let mut rows: Vec<_> = desk
                    .slots
                    .iter()
                    .enumerate()
                    .map(|(i, slot)| {
                        let name = label(i as u8 + 1);
                        match slot {
                            Ok(None) => Row::new(name, "Empty"),
                            Ok(Some(info)) => Row::new(name, saved(info)),
                            Err(_) => Row::new(name, "Cannot read this slot").available(false),
                        }
                    })
                    .collect();
                rows.push(back());
                Presentation::menu(
                    if quit {
                        "Save and quit"
                    } else {
                        save_action(report)
                    },
                    "Choose a manual slot. You can review an existing save before replacing it.",
                    rows,
                    "An empty slot saves immediately.",
                )
            }
            Self::Replace { slot, quit } => Presentation::menu(
                format!("Replace {}?", label(slot)).as_str(),
                if quit {
                    format!("Save this {session} here and quit after the save succeeds.")
                } else {
                    format!("Save this {session} in place of the existing one.")
                },
                vec![
                    Row::new("Replace save", format!("Write to {}", label(slot))),
                    back(),
                ],
                "Choose Back to pick a different slot.",
            ),
            Self::Discard => Presentation::menu(
                &format!("Leave this {session}?"),
                "All progress since your last save will be lost.",
                vec![Row::new("Quit without saving", "Exit to desktop"), back()],
                "Choose Back to keep playing or save first.",
            ),
            Self::Writing { .. } => Presentation::menu(
                &format!("Saving {session}"),
                "Please wait for the save to finish.",
                vec![],
                "",
            ),
            Self::Saved => Presentation::menu(
                if tour { "Tour saved" } else { "Shift saved" },
                format!("Your workshop is saved in {}.", label(report.slot)),
                vec![Row::new("Back", "Return to the pause menu")],
                if tour {
                    "Choose Machine tour, then Continue tour to return."
                } else {
                    "Continue opens the most recent save next time."
                },
            ),
            Self::Failed => Presentation::menu(
                "Save failed",
                "Your workshop is still open. Check the slot and try again.",
                vec![back()],
                desk.message.chars().take(88).collect::<String>(),
            ),
        };
        let preferred = match self {
            Self::Replace { .. } | Self::Discard => 1,
            Self::Slots { .. } => usize::from(report.slot.saturating_sub(1)),
            Self::Home if report.busy || report.recovery != 0 => 3,
            _ => 0,
        };
        menu.selected = if menu.choices.get(preferred).is_some_and(|r| r.enabled) {
            preferred
        } else {
            menu.choices.iter().position(|r| r.enabled).unwrap_or(0)
        };
        menu
    }
}

impl Dialog {
    fn write(&mut self, desk: &mut Desk, slot: u8, quit: bool) {
        desk.request = Some(Request::Save(slot));
        self.page = Page::Writing { quit };
    }

    fn back(&mut self, session: &mut Session) {
        self.page = match self.page {
            Page::Home | Page::Saved => {
                session.save_menu = false;
                Page::Home
            }
            Page::Replace { quit, .. } => Page::Slots { quit },
            Page::Writing { .. } => return,
            _ => Page::Home,
        };
    }

    fn activate(&mut self, row: usize, session: &mut Session, desk: &mut Desk) -> bool {
        match (self.page, row) {
            (Page::Home, 0 | 1) => {
                self.page = Page::Slots { quit: row == 1 };
                desk.request = Some(Request::Scan);
            }
            (Page::Home, 2) => self.page = Page::Discard,
            (Page::Slots { quit }, 0..=2) => {
                let slot = row as u8 + 1;
                match desk.slots[row] {
                    Ok(Some(_)) => self.page = Page::Replace { slot, quit },
                    Ok(None) => self.write(desk, slot, quit),
                    Err(_) => {}
                }
            }
            (Page::Replace { slot, quit }, 0) => self.write(desk, slot, quit),
            (Page::Discard, 0) => return true,
            _ => self.back(session),
        }
        false
    }
}

pub(super) fn navigate(
    mut dialog: Local<Dialog>,
    mut session: ResMut<Session>,
    mut menu: ResMut<Presentation>,
    mut desk: ResMut<Desk>,
    report: Res<Report>,
    input: MenuInput,
    mut exit: EventWriter<AppExit>,
) {
    let cursor = input.window.cursor_position();
    if !menu.visible {
        *dialog = Dialog::default();
    }
    // Never replay a key held across a scan or commit, even for a fast write.
    let mut redraw = !menu.visible || (dialog.page == Page::Home && report.is_changed());
    if desk.request.is_none() {
        match (dialog.page, desk.phase) {
            (Page::Writing { quit }, Phase::Saved) => {
                if quit {
                    exit.write(AppExit::Success);
                    return;
                }
                dialog.page = Page::Saved;
                redraw = true;
            }
            (Page::Writing { .. } | Page::Slots { .. }, Phase::Failed) => {
                dialog.page = Page::Failed;
                redraw = true;
            }
            (Page::Slots { .. }, Phase::Ready) if desk.is_changed() => redraw = true,
            _ => {}
        }
    }
    // Count frames that received input. A hidden test client waits for
    // virtual input between frames, sometimes longer than a double click.
    dialog.elapsed += input.clock.delta();
    let now = dialog.elapsed;
    let keyboard = input.keys.any_just_pressed([
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::Enter,
        KeyCode::NumpadEnter,
        KeyCode::Escape,
    ]);
    let guarded = dialog.guarded(cursor, now, keyboard);
    if !guarded
        && !redraw
        && !session.background
        && desk.request.is_none()
        && !matches!(dialog.page, Page::Writing { .. })
    {
        let last = if keyboard { cursor } else { dialog.pointer };
        match input.intent(&menu, last) {
            Intent::Back => {
                dialog.back(&mut session);
                redraw = true;
            }
            Intent::Activate(row) => {
                if input.buttons.just_pressed(MouseButton::Left) {
                    dialog.click = cursor.map(|p| (p, now));
                }
                if dialog.activate(row, &mut session, &mut desk) {
                    exit.write(AppExit::Success);
                    return;
                }
                redraw = true;
            }
            Intent::Select(i) => menu.selected = i,
            Intent::None => {}
        }
    }
    dialog.pointer = cursor;
    if !session.save_menu {
        menu.visible = false;
    } else if redraw {
        *menu = if desk.request == Some(Request::Scan) {
            Presentation::menu(save_action(&report), "Checking manual slots…", vec![], "")
        } else {
            dialog.page.present(&desk, &report)
        };
    }
}

#[test]
fn page_guard_ignores_jitter_until_motion_timeout_or_keyboard_navigation() {
    let start = Duration::ZERO;
    let origin = Vec2::new(110., 205.);
    let after = |ms| start + Duration::from_millis(ms);
    let mut dialog = Dialog::default();
    assert!(!dialog.guarded(Some(origin), start, false));
    dialog.click = Some((origin, start));
    assert!(dialog.guarded(Some(origin), after(80), false));
    assert!(dialog.guarded(Some(origin + Vec2::splat(4.)), after(499), false));
    assert!(!dialog.guarded(Some(origin), after(500), false));

    dialog.click = Some((origin, start));
    assert!(!dialog.guarded(Some(origin + Vec2::X * 10.), after(50), false));
    assert!(!dialog.guarded(Some(origin), after(100), false));

    dialog.click = Some((origin, start));
    assert!(!dialog.guarded(Some(origin), after(50), true));
    assert!(!dialog.guarded(Some(origin), after(100), false));
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::{ArrowDown, Enter, Escape};

    fn menu() -> App {
        let mut app = App::new();
        app.insert_resource(Session {
            paused: true,
            save_menu: true,
            ..default()
        })
        .insert_resource(Report {
            machine_tour: false,
            slot: 1,
            layout: 0,
            busy: false,
            saved: 0,
            restores: 0,
            recovery: 0,
        })
        .init_resource::<Desk>()
        .init_resource::<Presentation>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Time<Real>>()
        .add_systems(Update, navigate);
        app.world_mut().spawn(Window::default());
        app.update();
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    #[test]
    fn exit_waits_for_success_and_keeps_the_world_open_after_failure() {
        for outcome in [Phase::Failed, Phase::Saved] {
            let mut app = menu();
            press(&mut app, ArrowDown);
            press(&mut app, Enter);
            {
                let mut desk = app.world_mut().resource_mut::<Desk>();
                assert_eq!(desk.request.take(), Some(Request::Scan));
                desk.phase = Phase::Ready;
            }
            app.update();
            press(&mut app, Enter);
            {
                let mut desk = app.world_mut().resource_mut::<Desk>();
                assert_eq!(desk.request.take(), Some(Request::Save(1)));
                desk.phase = Phase::Saving;
            }
            press(&mut app, Escape);
            press(&mut app, Enter);
            assert!(app.world().resource::<Session>().save_menu);
            assert!(app.should_exit().is_none());
            app.world_mut().resource_mut::<Desk>().phase = outcome;
            app.update();
            if outcome == Phase::Saved {
                assert_eq!(app.should_exit(), Some(AppExit::Success));
            } else {
                assert!(app.should_exit().is_none());
                let menu = app.world().resource::<Presentation>();
                assert!(menu.visible && menu.heading == "Save failed");
                assert!(app.world().resource::<Session>().paused);
            }
        }
    }

    #[test]
    fn discard_requires_a_deliberate_selection_and_cannot_interrupt_an_active_job() {
        let mut app = menu();
        app.world_mut().resource_mut::<Report>().busy = true;
        app.update();
        let home = app.world().resource::<Presentation>();
        assert_eq!(home.selected, 3);
        assert!(home.choices[..3].iter().all(|row| !row.enabled));
        app.world_mut().resource_mut::<Report>().busy = false;
        app.update();
        press(&mut app, ArrowDown);
        press(&mut app, ArrowDown);
        press(&mut app, Enter);
        assert_eq!(app.world().resource::<Presentation>().selected, 1);
        press(&mut app, Enter);
        assert!(app.should_exit().is_none());
        assert_eq!(
            app.world().resource::<Presentation>().heading,
            "Save / quit"
        );
        assert!(app.world().resource::<Desk>().request.is_none());
        press(&mut app, ArrowDown);
        press(&mut app, ArrowDown);
        press(&mut app, Enter);
        press(&mut app, ArrowDown);
        press(&mut app, Enter);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
        assert!(app.world().resource::<Desk>().request.is_none());
    }
}
