//! The station controls use the same focus, drag targets and art as the pack.
use super::*;
use solfall_sim::StationState;

#[derive(Component)]
pub(super) enum Section {
    Station,
    PackOnly,
    Progress,
    Wear(Place),
}

#[derive(Clone, Copy)]
pub(super) enum Readout {
    Recipe,
    Input,
    Output,
    Status,
    Boiler,
    Rate,
    Pause,
    Collect,
}

impl Readout {
    pub(super) fn text(self, m: &Snapshot) -> (String, Color) {
        use Readout::*;
        match self {
            Recipe => (format!("R    {}    >", m.recipe.name()), GOLD),
            Input => (format!("{} × {}", m.input.name(), m.input_count), CREAM),
            Output => (format!("{} × {}", m.output.name(), m.output_count), CREAM),
            Status => match m.state {
                StationState::Running => (
                    format!(
                        "Running   {:.0}%   ·   {} s at rated speed",
                        m.progress * 100.,
                        m.remaining_secs
                    ),
                    TEAL,
                ),
                StationState::Paused => (format!("Paused    {:.0}%", m.progress * 100.), GOLD),
                StationState::OutputFull => ("Output full   ·   Collect to continue".into(), BAD),
                _ => (m.status.clone(), BAD),
            },
            Boiler => match &m.warning {
                Some(reason) => (reason.clone(), BAD),
                None => (
                    format!("Steam   /   Boiler #{}", m.boiler.unwrap_or_default()),
                    TEAL,
                ),
            },
            Rate => (format!("Rated   {} items / min", m.rated_per_min), MUTED),
            Pause => (
                if m.paused {
                    "Space    Resume"
                } else {
                    "Space    Pause"
                }
                .into(),
                CREAM,
            ),
            Collect => (
                format!("Z    Collect all   ({})", m.output_total),
                if m.output_total > 0 { GOLD } else { MUTED },
            ),
        }
    }
}

fn port(p: &mut ChildSpawnerCommands, fonts: &Fonts, input: bool) {
    let (action, place, label) = if input {
        (Action::Load, Place::Input, Readout::Input)
    } else {
        (Action::Collect, Place::Output, Readout::Output)
    };
    p.spawn((
        action,
        Button,
        RelativeCursorPosition::default(),
        Node {
            width: Px(184.),
            height: Px(142.),
            border: UiRect::all(Px(2.)),
            flex_direction: FlexDirection::Column,
            row_gap: Px(2.),
            ..center()
        },
        BorderColor(FRAME),
        BackgroundColor(BAY),
    ))
    .with_children(|p| {
        p.spawn((Label::Machine(label), fonts.label("", 19., true, CREAM)));
        icon(p, place, Px(75.));
        if input {
            p.spawn(fonts.label("G    Load one", 20., true, GOLD));
        } else {
            p.spawn((
                Label::Machine(Readout::Collect),
                fonts.label("", 20., true, GOLD),
            ));
        }
    });
}

pub(super) fn setup(
    p: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    images: Option<&mut Assets<Image>>,
) {
    p.spawn((
        Section::Station,
        Node {
            height: Px(157.),
            display: Display::None,
            border: UiRect::bottom(Px(2.)),
            padding: UiRect::bottom(Px(9.)),
            ..row(9.)
        },
        BorderColor(FRAME),
    ))
    .with_children(|p| {
        p.spawn(Node {
            width: Px(275.),
            ..col(8.)
        })
        .with_children(|p| {
            p.spawn(row(7.)).with_children(|p| {
                if let Some(images) = images {
                    p.spawn((
                        ImageNode::new(images.add(crusher_icon::icon())),
                        Node {
                            width: Px(70.),
                            height: Px(70.),
                            ..default()
                        },
                    ));
                }
                p.spawn(col(1.)).with_children(|p| {
                    p.spawn(fonts.label("1    STATION", 18., true, GOLD));
                    p.spawn(fonts.label("Steam crusher", 28., true, CREAM));
                });
            });
            p.spawn(row(7.)).with_children(|p| {
                control(p, fonts, Action::Inventory, "2    Inventory", 145., None);
                control(p, fonts, Action::Routes, "3    Routes", 119., None);
            });
        });
        port(p, fonts, true);
        p.spawn(Node {
            flex_grow: 1.,
            flex_basis: Px(0.),
            min_width: Px(0.),
            align_items: AlignItems::Center,
            ..col(9.)
        })
        .with_children(|p| {
            control(
                p,
                fonts,
                Action::NextRecipe,
                "",
                232.,
                Some(Label::Machine(Readout::Recipe)),
            );
            p.spawn((Label::Batch, fonts.label("", 19., true, CREAM)));
            p.spawn((
                Node {
                    width: Percent(100.),
                    height: Px(10.),
                    ..default()
                },
                BackgroundColor(FRAME),
            ))
            .with_children(|p| {
                p.spawn((
                    Section::Progress,
                    Node {
                        width: Px(0.),
                        height: Percent(100.),
                        ..default()
                    },
                    BackgroundColor(GOLD),
                ));
            });
            p.spawn((
                Label::Machine(Readout::Status),
                fonts.label("", 19., true, TEAL),
            ));
        });
        port(p, fonts, false);
        p.spawn(Node {
            width: Px(193.),
            ..col(9.)
        })
        .with_children(|p| {
            p.spawn((
                Label::Machine(Readout::Boiler),
                fonts.label("", 20., true, TEAL),
            ));
            p.spawn((
                Label::Machine(Readout::Rate),
                fonts.label("", 19., true, MUTED),
            ));
            control(
                p,
                fonts,
                Action::Pause,
                "",
                190.,
                Some(Label::Machine(Readout::Pause)),
            );
        });
    });
}
