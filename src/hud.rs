//! Overlay for the workshop yard. Uses Bevy's built-in font and the world camera.
use crate::{Session, VERSION};
use Val::{Percent, Px};
use bevy::{app::AppExit, ecs::hierarchy::ChildSpawnerCommands, prelude::*};

const GOLD: Color = Color::srgb(1.0, 0.70, 0.27);
const IVORY: Color = Color::srgb(0.98, 0.96, 0.88);
const MUTED: Color = Color::srgb(0.68, 0.80, 0.79);
const INK: Color = Color::srgb(0.045, 0.11, 0.13);
const PANEL: Color = Color::srgba(0.045, 0.11, 0.13, 0.97);
const STEEL: Color = Color::srgb(0.11, 0.23, 0.25);
const RULE: Color = Color::srgb(0.21, 0.36, 0.37);

#[derive(Component)]
pub enum Layer {
    Aim,
    Menu,
    Debug,
}

#[derive(Component, Copy, Clone)]
pub enum Readout {
    Fov,
    Sensitivity,
    Telemetry,
}

#[derive(Component, Copy, Clone)]
pub enum Action {
    Play,
    Restart,
    Quit,
    Fov(f32),
    Sensitivity(f32),
}

fn label(value: &str, size: f32, color: Color) -> impl Bundle + use<> {
    (
        Text::new(value),
        TextFont {
            font_size: size,
            ..default()
        },
        TextColor(color),
    )
}

fn row(height: f32) -> Node {
    Node {
        width: Percent(100.0),
        height: Px(height),
        align_items: AlignItems::Center,
        column_gap: Px(8.0),
        ..default()
    }
}

fn button(parent: &mut ChildSpawnerCommands, title: &str, action: Action, width: Val, height: f32) {
    let main = matches!(action, Action::Play);
    parent
        .spawn((
            Button,
            action,
            Node {
                width,
                height: Px(height),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BorderRadius::all(Px(3.0)),
            BackgroundColor(if main { GOLD } else { STEEL }),
        ))
        .with_child(label(
            title,
            if main { 18.0 } else { 16.0 },
            if main { INK } else { IVORY },
        ));
}

fn adjustment(parent: &mut ChildSpawnerCommands, title: &str, readout: Readout) {
    let step = |sign: f32| match readout {
        Readout::Sensitivity => Action::Sensitivity(sign * 0.01),
        Readout::Fov => Action::Fov(sign * 5.0),
        Readout::Telemetry => unreachable!(),
    };
    parent.spawn(row(34.0)).with_children(|line| {
        line.spawn((
            Node {
                flex_grow: 1.0,
                ..default()
            },
            label(title, 15.0, IVORY),
        ));
        button(line, "-", step(-1.0), Px(36.0), 34.0);
        line.spawn(Node {
            width: Px(72.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((readout, label("", 16.0, GOLD)));
        button(line, "+", step(1.0), Px(36.0), 34.0);
    });
}

fn title(parent: &mut ChildSpawnerCommands) {
    parent.spawn(row(46.0)).with_children(|bar| {
        // A setting sun above two narrowing horizontal reflections.
        bar.spawn(Node {
            width: Px(46.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Px(3.0),
            ..default()
        })
        .with_children(|mark| {
            for (width, height) in [(42., 21.), (34., 3.), (18., 2.)] {
                mark.spawn((
                    Node {
                        width: Px(width),
                        height: Px(height),
                        ..default()
                    },
                    BorderRadius::top(Px(21.0)),
                    BackgroundColor(GOLD),
                ));
            }
        });
        bar.spawn((
            Node {
                flex_grow: 1.0,
                ..default()
            },
            label("SOLFALL", 38.0, IVORY),
        ));
        bar.spawn(label("II  PAUSED", 14.0, GOLD));
    });
    parent.spawn(label(
        &format!("WORKSHOP YARD     /     PROTOTYPE {VERSION}"),
        13.0,
        MUTED,
    ));
}

fn rule(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            width: Percent(100.0),
            height: Px(1.0),
            ..default()
        },
        BackgroundColor(RULE),
    ));
}

fn menu(panel: &mut ChildSpawnerCommands) {
    title(panel);
    rule(panel);
    button(panel, "Resume", Action::Play, Percent(100.0), 44.0);
    panel.spawn(row(40.0)).with_children(|line| {
        button(line, "Reset position", Action::Restart, Px(222.0), 40.0);
        button(line, "Quit", Action::Quit, Px(122.0), 40.0);
    });
    rule(panel);
    adjustment(panel, "Vertical FOV", Readout::Fov);
    adjustment(panel, "Mouse sensitivity", Readout::Sensitivity);
    rule(panel);
    panel.spawn(label(
        "WASD Move   Shift Sprint   Space Jump\nR Reset     Esc Pause      F3 Stats\nF4 Toggle mouse smoothing",
        14.0, MUTED,
    ));
}

pub fn setup(mut commands: Commands) {
    let screen = Node {
        position_type: PositionType::Absolute,
        width: Percent(100.0),
        height: Percent(100.0),
        align_items: AlignItems::Center,
        ..default()
    };
    commands
        .spawn((
            Layer::Aim,
            Node {
                justify_content: JustifyContent::Center,
                ..screen.clone()
            },
        ))
        .with_child((
            Node {
                width: Px(6.0),
                height: Px(6.0),
                border: UiRect::all(Px(1.0)),
                ..default()
            },
            BorderColor(INK),
            BorderRadius::MAX,
            BackgroundColor(IVORY),
        ));

    commands
        .spawn((
            Layer::Debug,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Px(18.0),
                top: Px(18.0),
                border: UiRect::left(Px(3.0)),
                padding: UiRect::axes(Px(17.0), Px(13.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Px(8.0),
                ..default()
            },
            BorderColor(GOLD),
            BackgroundColor(PANEL),
        ))
        .with_children(|debug| {
            debug.spawn(label(&format!("SOLFALL  /  {VERSION}    F3"), 14.0, GOLD));
            debug.spawn((Readout::Telemetry, label("", 15.0, IVORY)));
        });

    commands
        .spawn((
            Layer::Menu,
            Node {
                display: Display::None,
                padding: UiRect::left(Val::Vw(6.0)),
                ..screen
            },
            BackgroundColor(Color::srgba(0.015, 0.05, 0.06, 0.41)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Px(400.0),
                    height: Px(444.0),
                    padding: UiRect::all(Px(24.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Px(10.0),
                    border: UiRect::top(Px(3.0)),
                    ..default()
                },
                BorderColor(GOLD),
                BackgroundColor(PANEL),
            ))
            .with_children(menu);
        });
}

pub fn buttons(
    mut session: ResMut<Session>,
    mut controls: Query<(&Interaction, &Action, &mut BackgroundColor), Changed<Interaction>>,
    mut exit: EventWriter<AppExit>,
) {
    for (interaction, action, mut background) in &mut controls {
        background.0 = match (action, interaction) {
            (Action::Play, Interaction::None) => GOLD,
            (Action::Play, Interaction::Hovered) => Color::srgb(1.0, 0.82, 0.48),
            (Action::Play, Interaction::Pressed) => Color::srgb(0.92, 0.60, 0.19),
            (_, Interaction::None) => STEEL,
            (_, Interaction::Hovered) => RULE,
            (_, Interaction::Pressed) => Color::srgb(0.07, 0.17, 0.18),
        };
        if !session.paused || *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            Action::Play => session.paused = false,
            Action::Restart => {
                session.reset = true;
                session.paused = false;
            }
            Action::Quit => {
                exit.write(AppExit::Success);
            }
            Action::Fov(step) => session.fov = (session.fov + step).clamp(50.0, 95.0),
            Action::Sensitivity(step) => {
                session.sensitivity = (session.sensitivity + step).clamp(0.03, 0.40);
            }
        }
    }
}

pub fn refresh(
    session: Res<Session>,
    mut layers: Query<(&Layer, &mut Node)>,
    mut readouts: Query<(&Readout, &mut Text)>,
) {
    let debug = !session.paused && session.debug;
    for (layer, mut node) in &mut layers {
        let show = match layer {
            Layer::Aim => !session.paused,
            Layer::Debug => debug,
            Layer::Menu => session.paused,
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    if !debug && !session.paused {
        return;
    }
    for (field, mut text) in &mut readouts {
        let display = match field {
            Readout::Fov if session.paused => format!("{:.0} deg", session.fov),
            Readout::Sensitivity if session.paused => format!("{:.2}", session.sensitivity),
            Readout::Telemetry if debug => {
                let p = session.position;
                let lane = session
                    .lane_seconds
                    .map_or_else(|| "--".to_owned(), |t| format!("{t:.2} s"));
                format!(
                    "FPS      {:>8.0}\nX        {:>8.2} m\nY        {:>8.2} m\nZ        {:>8.2} m\nSpeed    {:>8.2} m/s\nState    {:>12}\nFOV      {:>8.0} deg\nLast 10m {:>12}\nF4 Look  {:>12}\nPeak     {:>9.1} ms\nX moves  {:>12}",
                    session.fps,
                    p.x,
                    p.y,
                    p.z,
                    session.speed,
                    if session.grounded {
                        "Grounded"
                    } else {
                        "Airborne"
                    },
                    session.fov,
                    lane,
                    if session.smooth { "Smooth" } else { "Raw" },
                    session.samples.peak_ms,
                    format!("{}/{}", session.samples.moved, session.samples.total),
                )
            }
            _ => continue,
        };
        if text.0 != display {
            text.0 = display;
        }
    }
}
