//! Movement keys belong to the local profile, independent of the current valley.
use super::{Intent, MenuInput, Presentation, Row, Session, back, graphics};
use bevy::prelude::*;
use solfall::preferences::{Action, BindError, Movement, key_label, video};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Home,
    Directions,
    Custom,
    Capture(Action),
}

#[derive(Default)]
pub(super) struct Editor {
    page: Page,
    draft: Movement,
    pointer: Option<Vec2>,
}

fn name(action: Action) -> &'static str {
    match action {
        Action::Forward => "Forward",
        Action::Left => "Left",
        Action::Backward => "Backward",
        Action::Right => "Right",
        Action::Jump => "Jump",
        Action::Sprint => "Sprint",
        _ => "another shortcut",
    }
}

fn problem(err: BindError) -> String {
    match err {
        BindError::InUse(owner) => format!("Already used for {}. Choose another key.", name(owner)),
        BindError::Unsupported => {
            "That key is unavailable. Try a free arrow, L, N, O, Y or Z.".into()
        }
    }
}

impl Editor {
    fn show(&self, selected: usize) -> Presentation {
        let key = |a| key_label(self.draft.key(a));
        let binding = |a| Row::new(name(a), key(a));
        let directions = &Movement::ACTIONS[..4];
        let mut menu = match self.page {
            Page::Home => Presentation::menu(
                "Controls",
                "Change how you move. Menu and inventory keys stay the same.",
                vec![
                    Row::new(
                        "Direction keys",
                        directions
                            .iter()
                            .map(|&a| key(a))
                            .collect::<Vec<_>>()
                            .join("  "),
                    ),
                    binding(Action::Jump),
                    binding(Action::Sprint),
                    Row::new("Apply and back", "Save for every valley on this PC"),
                    Row::new("Cancel", "Keep your current controls"),
                ],
                "Choose Direction keys for WASD, arrows or custom keys.",
            ),
            Page::Directions => Presentation::menu(
                "Direction keys",
                "You can still change jump and sprint separately.",
                vec![
                    Row::new("Use WASD", "W  A  S  D"),
                    Row::new("Use arrows", "Up  Left  Down  Right"),
                    Row::new("Custom keys", "Choose each direction"),
                    Row::new("Reset all six", "WASD, Space to jump and Shift to sprint"),
                    back(),
                ],
                "Apply your changes on the Controls screen.",
            ),
            Page::Custom => {
                let mut rows: Vec<_> = directions.iter().copied().map(binding).collect();
                rows.push(back());
                Presentation::menu(
                    "Custom keys",
                    "Choose a direction to change.",
                    rows,
                    "Each movement needs its own key.",
                )
            }
            Page::Capture(action) => Presentation::menu(
                &format!("Set {}", name(action)),
                format!(
                    "Current key    {}   ·   Shift also repeats placement.",
                    key(action)
                ),
                vec![Row::new("Cancel", "Keep the current key")],
                "Press W, A, S, D, L, N, O, Y, Z, an arrow, Space or Shift.",
            ),
        };
        menu.selected = selected;
        menu
    }

    fn go(&mut self, page: Page, selected: usize) -> Presentation {
        self.page = page;
        self.show(selected)
    }

    fn cancel(&mut self, session: &mut Session) -> Presentation {
        match self.page {
            Page::Home => {
                session.controls_menu = false;
                Presentation::default()
            }
            Page::Directions => self.go(Page::Home, 0),
            Page::Custom => self.go(Page::Directions, 2),
            Page::Capture(Action::Jump) => self.go(Page::Home, 1),
            Page::Capture(Action::Sprint) => self.go(Page::Home, 2),
            Page::Capture(a) => {
                let selected = Movement::ACTIONS
                    .iter()
                    .position(|&key| key == a)
                    .unwrap_or(0);
                self.go(Page::Custom, selected)
            }
        }
    }

    fn activate(&mut self, row: usize, session: &mut Session, root: Option<&Path>) -> Presentation {
        match (self.page, row) {
            (Page::Home, 0) => self.go(Page::Directions, 0),
            (Page::Home, 1) => self.go(Page::Capture(Action::Jump), 0),
            (Page::Home, 2) => self.go(Page::Capture(Action::Sprint), 0),
            (Page::Home, 3) => {
                if self.draft != session.movement {
                    if root.is_none_or(|path| video::save_movement(path, self.draft).is_err()) {
                        let mut menu = self.show(row);
                        menu.note =
                            "Could not save settings. Your old keys still work. Retry or cancel."
                                .into();
                        return menu;
                    }
                    session.movement = self.draft;
                }
                self.cancel(session)
            }
            (Page::Directions, 0 | 1 | 3) => {
                let result = match row {
                    0 => self.draft.wasd(),
                    1 => self.draft.arrows(),
                    _ => self.draft.reset(),
                };
                if let Err(e) = result {
                    let mut menu = self.show(row);
                    menu.note = problem(e);
                    return menu;
                }
                self.go(Page::Home, 0)
            }
            (Page::Directions, 2) => self.go(Page::Custom, 0),
            (Page::Custom, 0..=3) => self.go(Page::Capture(Movement::ACTIONS[row]), 0),
            _ => self.cancel(session),
        }
    }
}

pub(super) fn navigate(
    mut editor: Local<Editor>,
    mut session: ResMut<Session>,
    mut menu: ResMut<Presentation>,
    graphics: Res<graphics::Panel>,
    input: MenuInput,
) {
    let cursor = input.window.cursor_position();
    if !menu.visible {
        editor.draft = session.movement;
        *menu = editor.go(Page::Home, 0);
        editor.pointer = cursor;
        return;
    }
    if session.background {
        return;
    }
    let intent = input.intent(&menu, editor.pointer);
    editor.pointer = cursor;
    if let Page::Capture(action) = editor.page {
        if matches!(intent, Intent::Back | Intent::Activate(_)) {
            *menu = editor.cancel(&mut session);
        } else if let Some(&key) = input.keys.get_just_pressed().next() {
            if input.keys.get_just_pressed().len() > 1 {
                menu.note = "Press one key at a time.".into();
                return;
            }
            match editor.draft.rebind(action, key) {
                Ok(()) => *menu = editor.cancel(&mut session),
                Err(e) => menu.note = problem(e),
            }
        }
        return;
    }
    match intent {
        Intent::Activate(i) => *menu = editor.activate(i, &mut session, graphics.root.as_deref()),
        Intent::Back => *menu = editor.cancel(&mut session),
        Intent::Select(i) => menu.selected = i,
        Intent::None => {}
    }
}

#[test]
fn failed_apply_keeps_the_draft_and_current_keys_until_cancelled() {
    let mut session = Session {
        controls_menu: true,
        ..default()
    };
    let mut editor = Editor::default();
    editor.activate(0, &mut session, None);
    let home = editor.activate(1, &mut session, None);
    assert!(home.choices[0].detail.starts_with("Up"));
    let failure = editor.activate(3, &mut session, None);
    assert!(failure.note.contains("Could not save"));
    assert_eq!(failure.selected, 3);
    assert!(session.controls_menu);
    assert_eq!(session.movement.key(Action::Forward), KeyCode::KeyW);
    assert_eq!(editor.draft.key(Action::Forward), KeyCode::ArrowUp);
    assert!(!editor.cancel(&mut session).visible);
    assert!(!session.controls_menu);
}

#[test]
fn a_preset_cannot_steal_a_custom_jump_key() {
    let mut session = Session::default();
    let mut editor = Editor::default();
    editor.draft.rebind(Action::Jump, KeyCode::ArrowUp).unwrap();
    editor.activate(0, &mut session, None);
    let before = editor.draft;
    let conflict = editor.activate(1, &mut session, None);
    assert_eq!(editor.page, Page::Directions);
    assert!(conflict.note.contains("Jump"));
    assert_eq!(editor.draft, before);
    editor.activate(3, &mut session, None);
    assert_eq!(editor.draft, Movement::default());
    assert_eq!(editor.page, Page::Home);
}
