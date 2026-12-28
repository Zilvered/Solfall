//! One audio editor shared by the title screen and a paused shift.
//! No audio device is needed to view or save the mix.
use super::{Session, graphics};
use crate::hud::{Fonts, GOLD, INK, IVORY, PALE, SLATE, STEEL, at, centered, rgb};
use bevy::{
    prelude::*,
    ui::{
        FocusPolicy, RelativeCursorPosition,
        Val::{Percent, Px},
    },
};
use solfall::{preferences::video, sound::Mix};
use std::path::Path;

struct Channel {
    name: &'static str,
    hint: &'static str,
    gain: fn(&mut Mix) -> &mut f32,
}

impl Channel {
    fn value(&self, mut mix: Mix) -> f32 {
        *(self.gain)(&mut mix)
    }
}

const CHANNELS: [Channel; 6] = [
    Channel {
        name: "Master volume",
        hint: "Controls every sound. Set a slider to 0% to mute it.",
        gain: |m| &mut m.master_volume,
    },
    Channel {
        name: "Footsteps",
        hint: "Walking and running on soil and metal floors.",
        gain: |m| &mut m.footstep_volume,
    },
    Channel {
        name: "Tools & gathering",
        hint: "Picking up materials, chopping trees and striking ore.",
        gain: |m| &mut m.gathering_volume,
    },
    Channel {
        name: "Machinery",
        hint: "Steam, furnace fires and completed production batches.",
        gain: |m| &mut m.machinery_volume,
    },
    Channel {
        name: "Interactions",
        hint: "Buttons, building, successful actions and research milestones.",
        gain: |m| &mut m.interaction_volume,
    },
    Channel {
        name: "Warnings",
        hint: "Alerts when an action fails. Text messages stay visible.",
        gain: |m| &mut m.warning_volume,
    },
];

#[derive(Default, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "dev-mcp", derive(serde::Serialize))]
pub(crate) struct Editor {
    draft: Mix,
    selected: usize,
    failed: bool,
    drag: Option<usize>,
}

impl Session {
    pub(crate) fn open_audio(&mut self) {
        self.audio_menu = Some(Editor {
            draft: self.mix,
            ..default()
        });
    }
}

#[derive(Component, Clone, Copy)]
pub(super) enum Action {
    Select(usize),
    Slider(usize),
    Adjust(i32),
    Reset,
    Defaults,
    Cancel,
    Apply,
}

impl Editor {
    fn key(&self, keys: &ButtonInput<KeyCode>) -> Option<Action> {
        use KeyCode::*;
        let count = CHANNELS.len();
        [
            (Escape, Action::Cancel),
            (Enter, Action::Apply),
            (NumpadEnter, Action::Apply),
            (ArrowUp, Action::Select((self.selected + count - 1) % count)),
            (ArrowDown, Action::Select((self.selected + 1) % count)),
            (ArrowLeft, Action::Adjust(-5)),
            (ArrowRight, Action::Adjust(5)),
            (KeyR, Action::Reset),
            (Backspace, Action::Defaults),
        ]
        .into_iter()
        .find_map(|(k, a)| keys.just_pressed(k).then_some(a))
    }

    fn act(&mut self, action: Action, mix: &mut Mix, root: Option<&Path>) -> bool {
        let channel = &CHANNELS[self.selected];
        self.failed = false;
        self.drag = None;
        match action {
            Action::Select(i) => self.selected = i,
            Action::Slider(i) => {
                self.selected = i;
                self.drag = Some(i);
            }
            Action::Adjust(delta) => {
                let value = (channel.gain)(&mut self.draft);
                *value = ((*value * 100.).round() + delta as f32).clamp(0., 100.) / 100.;
            }
            Action::Reset => *(channel.gain)(&mut self.draft) = channel.value(Mix::default()),
            Action::Defaults => self.draft = Mix::default(),
            Action::Cancel => return true,
            Action::Apply => {
                if self.draft != *mix
                    && root.is_none_or(|r| video::save_audio(r, self.draft).is_err())
                {
                    self.failed = true;
                } else {
                    *mix = self.draft;
                    return true;
                }
            }
        }
        false
    }
}

pub(super) fn interact(
    mut session: ResMut<Session>,
    panel: Res<graphics::Panel>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    controls: Query<(&Action, &Interaction, Option<&RelativeCursorPosition>)>,
) {
    let session = &mut *session;
    let Some(editor) = session.audio_menu.as_mut() else {
        return;
    };
    if session.background {
        editor.drag = None;
        return;
    }
    let action = editor.key(&keys).or_else(|| {
        if !buttons.just_pressed(MouseButton::Left) {
            return None;
        }
        controls
            .iter()
            .find_map(|(action, state, _)| (*state == Interaction::Pressed).then_some(*action))
    });
    if let Some(action) = action
        && editor.act(action, &mut session.mix, panel.root.as_deref())
    {
        session.audio_menu = None;
        return;
    }
    if !buttons.pressed(MouseButton::Left) {
        editor.drag = None;
    } else if let Some(i) = editor.drag {
        for (action, _, pos) in &controls {
            if matches!(action, Action::Slider(row) if *row == i)
                && let Some(point) = pos.and_then(|p| p.normalized)
            {
                let fraction = (point.x * BAR - KNOB / 2.) / (BAR - KNOB);
                *(CHANNELS[i].gain)(&mut editor.draft) =
                    (fraction.clamp(0., 1.) * 100.).round() / 100.;
            }
        }
    }
}

const WIDTH: f32 = 920.;
const HEIGHT: f32 = 716.;
const BAR: f32 = 466.;
const KNOB: f32 = 12.;

#[derive(Component)]
pub(super) enum Shape {
    Page,
    Fill(usize),
    Knob(usize),
}

#[derive(Component)]
pub(super) enum Label {
    Level(usize),
    Note,
}

#[derive(Component)]
pub(super) struct Band(usize);

pub(super) fn setup(mut commands: Commands, fonts: Res<Fonts>) {
    let f = &*fonts;
    commands
        .spawn((
            Shape::Page,
            GlobalZIndex(126),
            FocusPolicy::Block,
            BackgroundColor(Color::srgba_u8(8, 18, 23, 162)),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Percent(100.),
                height: Percent(100.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Px(WIDTH),
                    height: Px(HEIGHT),
                    ..default()
                },
                BackgroundColor(INK),
            ))
            .with_children(|panel| {
                panel.spawn((at(0., 0., WIDTH, 3.), BackgroundColor(GOLD)));
                panel
                    .spawn(at(38., 19., 560., 52.))
                    .with_child(f.label("Audio", 36., true, IVORY));
                panel.spawn(at(38., 77., 840., 35.)).with_child(f.label(
                    "Drag a slider   /   ↑ ↓   Select   /   ← →   Adjust by 5%   /   0%   Mute",
                    21.,
                    false,
                    PALE,
                ));
                for (i, channel) in CHANNELS.iter().enumerate() {
                    panel
                        .spawn((
                            Band(i),
                            Node {
                                border: UiRect::left(Px(4.)),
                                ..at(38., 128. + i as f32 * 75., 844., 66.)
                            },
                            BorderColor(STEEL),
                            BackgroundColor(rgb(0x202f34)),
                        ))
                        .with_children(|row| {
                            row.spawn((
                                Button,
                                Action::Select(i),
                                at(0., 0., 246., 66.),
                                BackgroundColor(STEEL),
                            ))
                            .with_children(|button| {
                                button.spawn(at(18., 0., 225., 66.)).with_child(f.label(
                                    channel.name,
                                    22.,
                                    true,
                                    IVORY,
                                ));
                            });
                            row.spawn((
                                Button,
                                Action::Slider(i),
                                RelativeCursorPosition::default(),
                                at(264., 9., BAR, 48.),
                            ))
                            .with_children(|bar| {
                                bar.spawn((
                                    at(0., 19., BAR, 10.),
                                    BackgroundColor(SLATE),
                                    FocusPolicy::Pass,
                                ));
                                bar.spawn((
                                    Shape::Fill(i),
                                    at(0., 19., 0., 10.),
                                    BackgroundColor(GOLD),
                                    FocusPolicy::Pass,
                                ));
                                bar.spawn((
                                    Shape::Knob(i),
                                    at(0., 8., KNOB, 32.),
                                    BackgroundColor(IVORY),
                                    BorderRadius::all(Px(3.)),
                                    FocusPolicy::Pass,
                                ));
                            });
                            row.spawn(centered(736., 0., 104., 66.))
                                .with_child((Label::Level(i), f.label("", 23., true, GOLD)));
                        });
                }
                panel
                    .spawn(at(38., 580., 844., 38.))
                    .with_child((Label::Note, f.label("", 20., false, PALE)));
                panel.spawn((at(38., 625., 844., 2.), BackgroundColor(SLATE)));
                for (action, label, node) in [
                    (
                        Action::Cancel,
                        "Cancel    Esc",
                        centered(704., 24., 178., 50.),
                    ),
                    (
                        Action::Reset,
                        "Reset row    R",
                        centered(38., 646., 190., 48.),
                    ),
                    (
                        Action::Defaults,
                        "Defaults    Backspace",
                        centered(242., 646., 253., 48.),
                    ),
                    (
                        Action::Apply,
                        "Apply and back    Enter",
                        centered(606., 646., 276., 48.),
                    ),
                ] {
                    let apply = matches!(action, Action::Apply);
                    panel
                        .spawn((
                            Button,
                            action,
                            node,
                            BorderRadius::all(Px(4.)),
                            BackgroundColor(if apply { GOLD } else { STEEL }),
                        ))
                        .with_child(f.label(label, 20., true, if apply { INK } else { IVORY }));
                }
            });
        });
}

pub(super) fn paint(
    session: Res<Session>,
    mut previous: Local<Option<Editor>>,
    mut shapes: Query<(&Shape, &mut Node)>,
    mut bands: Query<(&Band, &mut BorderColor)>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
    mut buttons: Query<(&Action, &Interaction, &mut BackgroundColor), Changed<Interaction>>,
) {
    if session.audio_menu.is_none() && previous.is_none() {
        return;
    }
    for (action, interaction, mut color) in &mut buttons {
        color.0 = match (matches!(action, Action::Apply), interaction) {
            (true, Interaction::None) => GOLD,
            (true, _) => rgb(0xffca85),
            (_, Interaction::None) => STEEL,
            (_, _) => rgb(0x40585b),
        };
    }
    if session.audio_menu == *previous {
        return;
    }
    *previous = session.audio_menu;
    for (shape, mut node) in &mut shapes {
        match shape {
            Shape::Page => {
                node.display = if previous.is_some() {
                    Display::Flex
                } else {
                    Display::None
                }
            }
            Shape::Fill(i) | Shape::Knob(i) => {
                let Some(menu) = *previous else { continue };
                let x = CHANNELS[*i].value(menu.draft) * (BAR - KNOB);
                if matches!(shape, Shape::Fill(_)) {
                    node.width = Px(x + KNOB / 2.);
                } else {
                    node.left = Px(x);
                }
            }
        }
    }
    let Some(menu) = *previous else {
        return;
    };
    for (row, mut border) in &mut bands {
        border.0 = if row.0 == menu.selected { GOLD } else { STEEL };
    }
    for (label, mut text, mut color) in &mut labels {
        match label {
            Label::Level(i) => text.0 = format!("{:.0}%", CHANNELS[*i].value(menu.draft) * 100.),
            Label::Note => {
                color.0 = if menu.failed { rgb(0xffae90) } else { PALE };
                text.0 = if menu.failed {
                    "Could not save audio. Your previous levels still apply. Retry or cancel."
                } else if menu.draft.master_volume == 0. {
                    "Master volume is muted. Raise it to hear any sound."
                } else {
                    CHANNELS[menu.selected].hint
                }
                .into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_is_bounded_and_a_failed_save_keeps_the_draft() {
        let mut mix = Mix::default();
        let mut page = Editor::default();
        assert!(!page.act(Action::Adjust(-105), &mut mix, None));
        assert_eq!(page.draft.master_volume, 0.);
        assert_eq!(mix.master_volume, 0.5);
        assert!(!page.act(Action::Apply, &mut mix, None));
        assert!(page.failed);
        assert_eq!(page.draft.master_volume, 0.);
        assert!(page.act(Action::Cancel, &mut mix, None));
        assert_eq!(mix, Mix::default());
    }
}
