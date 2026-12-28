//! A stable set of controls over the live valley. The right side stays clear.
use super::Presentation;
use crate::brand;
use crate::hud::{Fonts, GOLD, INK, IVORY, PALE, at, centered, rgb, texture};
use bevy::{
    ecs::hierarchy::ChildSpawnerCommands,
    prelude::*,
    ui::{
        FocusPolicy,
        Val::{Percent, Px},
    },
};

const WIDTH: f32 = 632.;
const HEIGHT: f32 = 760.;
const INSET: f32 = 54.;
const CONTENT: f32 = WIDTH - INSET * 2.;
const ROWS: usize = 6;
const ROW_Y: f32 = 246.;
const PITCH: f32 = 82.;
const ROW_H: f32 = 74.;
const FRAME: Color = rgb(0x3b5054);

#[derive(Component)]
pub(super) struct Choice(pub usize);
#[derive(Component)]
pub(super) struct Root;

#[derive(Component, Clone, Copy)]
pub(super) enum Label {
    Heading,
    Detail,
    Name(usize),
    Summary(usize),
    Mark(usize),
    Note,
}

fn wordmark(p: &mut ChildSpawnerCommands, f: &Fonts, sun: ImageNode) {
    p.spawn((at(INSET, 6., 108., 84.), sun));
    let name = brand::NAME.to_uppercase();
    let size = brand::size(&name, 394., 66.);
    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..at(184., 0., 394., 70.)
    })
    .with_children(|letters| {
        for letter in name.chars() {
            letters.spawn(f.label(&letter.to_string(), size, true, IVORY));
        }
    });
    p.spawn(at(186., 72., 180., 25.)).with_child(f.label(
        brand::TAGLINE.unwrap_or("F I R S T    S H I F T"),
        18.,
        true,
        GOLD,
    ));
    p.spawn((at(362., 84., 129., 2.), BackgroundColor(FRAME)));
    p.spawn(Node {
        justify_content: JustifyContent::End,
        ..at(492., 72., 86., 25.)
    })
    .with_child(f.label(crate::VERSION, 18., true, PALE));
}

fn hints(p: &mut ChildSpawnerCommands, f: &Fonts) {
    p.spawn((at(INSET, 710., CONTENT, 2.), BackgroundColor(FRAME)));
    for (x, w, key, action) in [
        (54., 59., "↑ ↓", "Choose"),
        (239., 71., "Enter", "Select"),
        (442., 58., "Esc", "Back"),
    ] {
        p.spawn((
            centered(x, 725., w, 32.),
            BackgroundColor(rgb(0x28393e)),
            BorderRadius::all(Px(3.)),
        ))
        .with_child(f.label(key, 18., true, IVORY));
        p.spawn(at(x + w + 10., 725., 92., 32.))
            .with_child(f.label(action, 18., false, PALE));
    }
}

fn choices(p: &mut ChildSpawnerCommands, f: &Fonts) {
    for i in 0..ROWS {
        p.spawn((
            Choice(i),
            Button,
            FocusPolicy::Block,
            Node {
                display: Display::None,
                border: UiRect::all(Px(2.)),
                ..at(INSET, ROW_Y + i as f32 * PITCH, CONTENT, ROW_H)
            },
            BackgroundColor(INK),
            BorderColor(FRAME),
            BorderRadius::all(Px(4.)),
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Start,
                    justify_content: JustifyContent::Center,
                    height: Percent(100.),
                    ..at(20., 0., CONTENT - 80., ROW_H - 4.)
                },
                FocusPolicy::Pass,
            ))
            .with_children(|labels| {
                labels.spawn((
                    Label::Name(i),
                    f.label("", 24., true, IVORY),
                    FocusPolicy::Pass,
                ));
                labels.spawn((
                    Label::Summary(i),
                    f.label("", 18., false, PALE),
                    FocusPolicy::Pass,
                ));
            });
            row.spawn((
                Node {
                    height: Percent(100.),
                    ..centered(CONTENT - 63., 0., 49., ROW_H - 4.)
                },
                FocusPolicy::Pass,
            ))
            .with_child((
                Label::Mark(i),
                f.label("", 29., true, IVORY),
                FocusPolicy::Pass,
            ));
        });
    }
}

pub(super) fn setup(
    mut commands: Commands,
    fonts: Res<Fonts>,
    mut images: Option<ResMut<Assets<Image>>>,
) {
    let sun = texture(&mut images, 216, 168, brand::mark);
    // Even at 800 × 500, the fade starts beyond the text and the buttons.
    let shade = texture(&mut images, 256, 48, |u, v| {
        let fade = ((u - 0.85) / 0.15).clamp(0., 1.);
        let alpha = 1. - fade * fade * (3. - 2. * fade);
        let light = ((1. - v) * 13. + (1. - u) * 5.) as u8;
        [12 + light, 23 + light, 29 + light, (alpha * 255.) as u8]
    });
    commands
        .spawn((
            Root,
            GlobalZIndex(125),
            FocusPolicy::Block,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Percent(100.),
                height: Percent(100.),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Px(0.),
                    left: Px(0.),
                    width: Percent(52.),
                    max_width: Px(792.),
                    height: Percent(100.),
                    ..default()
                },
                shade,
                FocusPolicy::Pass,
            ));
            root.spawn(Node {
                width: Px(WIDTH),
                height: Px(HEIGHT),
                ..default()
            })
            .with_children(|p| {
                wordmark(p, &fonts, sun);
                p.spawn(at(INSET, 115., CONTENT, 50.))
                    .with_child((Label::Heading, fonts.label("", 36., true, IVORY)));
                p.spawn(at(INSET, 166., CONTENT, 57.))
                    .with_child((Label::Detail, fonts.label("", 20., false, PALE)));
                choices(p, &fonts);
                p.spawn(at(INSET, 651., CONTENT, 55.))
                    .with_child((Label::Note, fonts.label("", 18., false, IVORY)));
                hints(p, &fonts);
            });
        });
}

fn show(mut node: Mut<Node>, visible: bool) {
    let display = if visible {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
}

type MenuRoot = (With<Root>, Without<Choice>, Without<Label>);

pub(super) fn paint(
    view: Res<Presentation>,
    root: Single<&mut Node, MenuRoot>,
    mut buttons: Query<
        (&Choice, &mut Node, &mut BackgroundColor, &mut BorderColor),
        Without<Label>,
    >,
    mut labels: Query<(&Label, &mut Text, &mut TextColor, &mut Node)>,
) {
    if !view.is_changed() {
        return;
    }
    show(root.into_inner(), view.visible);
    if !view.visible {
        return;
    }
    // Only the friends' build has six home actions. Other pages keep
    // the same pointer positions, including pause and overwrite prompts.
    let (top, pitch, height) = if view.choices.len() > 5 {
        (224., 70., 64.)
    } else {
        (ROW_Y, PITCH, ROW_H)
    };
    for (choice, mut node, mut fill, mut border) in &mut buttons {
        let row = view.choices.get(choice.0);
        node.top = Px(top + choice.0 as f32 * pitch);
        node.height = Px(height);
        show(node, row.is_some());
        let Some(row) = row else { continue };
        let selected = choice.0 == view.selected;
        fill.set_if_neq(BackgroundColor(if !row.enabled {
            rgb(0x1b292e)
        } else if selected {
            GOLD
        } else {
            rgb(0x293b41)
        }));
        border.set_if_neq(BorderColor(if selected { GOLD } else { FRAME }));
    }
    for (&label, mut text, mut color, node) in &mut labels {
        let (value, tint) = match label {
            Label::Heading => (view.heading.as_str(), IVORY),
            Label::Detail => (view.detail.as_str(), PALE),
            Label::Note => (view.note.as_str(), IVORY),
            Label::Name(i) | Label::Summary(i) | Label::Mark(i) => {
                let Some(row) = view.choices.get(i) else {
                    continue;
                };
                let active = i == view.selected && row.enabled;
                let strong = if active {
                    INK
                } else if row.enabled {
                    IVORY
                } else {
                    PALE
                };
                let subtle = if active { INK } else { PALE };
                match label {
                    Label::Name(_) => (row.name.as_str(), strong),
                    Label::Summary(_) => (row.detail.as_str(), subtle),
                    _ if !row.enabled => ("—", PALE),
                    _ if active => ("→", INK),
                    _ => ("›", PALE),
                }
            }
        };
        if text.0 != value {
            value.clone_into(&mut text.0);
        }
        show(node, !value.is_empty());
        color.set_if_neq(TextColor(tint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::Row;

    #[test]
    fn page_changes_reuse_buttons_and_hide_unused_rows() {
        let mut app = App::new();
        app.init_resource::<Fonts>()
            .insert_resource(Presentation {
                visible: true,
                choices: (0..ROWS)
                    .map(|i| Row {
                        name: format!("Shift {i}"),
                        detail: "River Valley".into(),
                        enabled: i > 0,
                    })
                    .collect(),
                selected: 1,
                ..default()
            })
            .add_systems(PostStartup, setup)
            .add_systems(Update, paint);
        app.update();
        let w = app.world_mut();
        let mut ids = [Entity::PLACEHOLDER; ROWS];
        for (id, row, node, policy) in w.query_filtered::<(Entity, &Choice, &Node, &FocusPolicy), (With<Button>, With<Interaction>)>().iter(w) {
            ids[row.0] = id;
            assert_eq!(*policy, FocusPolicy::Block);
            assert_eq!(node.display, Display::Flex);
            assert_eq!(node.top, Px(224. + row.0 as f32 * 70.));
            assert_eq!(node.height, Px(64.));
        }
        assert!(!ids.contains(&Entity::PLACEHOLDER));
        assert_eq!(w.get::<BackgroundColor>(ids[1]).unwrap().0, GOLD);
        for (label, text, policy) in w.query::<(&Label, &Text, &FocusPolicy)>().iter(w) {
            if matches!(label, Label::Name(_) | Label::Summary(_) | Label::Mark(_)) {
                assert_eq!(*policy, FocusPolicy::Pass);
            }
            if matches!(label, Label::Mark(0)) {
                assert_eq!(text.0, "—");
            }
        }
        {
            let mut page = w.resource_mut::<Presentation>();
            page.choices.truncate(2);
            page.selected = 0;
        }
        app.update();
        let w = app.world_mut();
        assert_eq!(w.get::<BorderColor>(ids[0]).unwrap().0, GOLD);
        assert_ne!(w.get::<BackgroundColor>(ids[0]).unwrap().0, GOLD);
        assert_ne!(w.get::<BackgroundColor>(ids[1]).unwrap().0, GOLD);
        for (i, &id) in ids[..2].iter().enumerate() {
            let node = w.get::<Node>(id).unwrap();
            assert_eq!(node.top, Px(ROW_Y + i as f32 * PITCH));
            assert_eq!(node.height, Px(ROW_H));
        }
        for &id in &ids[2..] {
            assert_eq!(w.get::<Node>(id).unwrap().display, Display::None);
        }
        w.resource_mut::<Presentation>().visible = false;
        app.update();
        let w = app.world_mut();
        let root = w.query_filtered::<&Node, With<Root>>().single(w).unwrap();
        assert_eq!(root.display, Display::None);
    }
}
