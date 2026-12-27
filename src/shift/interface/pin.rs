//! Track one recipe batch using the same pin and stock as the field pack.
use super::*;

const ROWS: usize = 4;

#[derive(Component)]
pub(in crate::shift) enum Section {
    Card,
    Row(usize),
}

#[derive(Component)]
pub(in crate::shift) enum Caption {
    Title,
    Item(usize),
    Amount(usize),
}

#[derive(Component)]
pub(in crate::shift) struct Icon(usize);

fn header(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    // Lato has no pushpin glyph. Draw the pin in screen units so it scales with the HUD.
    parent
        .spawn((
            at(2., 7., 30., 30.),
            Transform::from_rotation(Quat::from_rotation_z(0.72)),
        ))
        .with_children(|pin| {
            for (x, y, w, h) in [
                (8., 2., 14., 4.),
                (10., 5., 10., 10.),
                (5., 14., 20., 4.),
                (14., 18., 2., 11.),
            ] {
                pin.spawn((at(x, y, w, h), BackgroundColor(GOLD)));
            }
        });
    parent
        .spawn(at(43., 0., 258., 45.))
        .with_child((Caption::Title, fonts.label("", 23., true, GOLD)));
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    parent
        .spawn((
            Section::Card,
            Node {
                position_type: PositionType::Absolute,
                top: Px(22.),
                right: Px(22.),
                width: Px(330.),
                padding: UiRect::axes(Px(12.), Px(3.)),
                border: UiRect::all(Px(2.)),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(INK.with_alpha(0.94)),
            BorderColor(FRAME),
            BorderRadius::all(Px(9.)),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    height: Px(45.),
                    ..default()
                })
                .with_children(|p| header(p, fonts));
            for i in 0..ROWS {
                panel
                    .spawn((
                        Section::Row(i),
                        Node {
                            height: Px(42.),
                            border: UiRect::top(Px(1.5)),
                            ..default()
                        },
                        BorderColor(FRAME),
                    ))
                    .with_children(|row| {
                        row.spawn((Icon(i), at(0., 3., 34., 34.), ImageNode::default()));
                        row.spawn(at(43., 0., 150., 40.))
                            .with_child((Caption::Item(i), fonts.label("", 19., true, CREAM)));
                        row.spawn(Node {
                            justify_content: JustifyContent::End,
                            ..at(193., 0., 108., 40.)
                        })
                        .with_child((Caption::Amount(i), fonts.label("", 19., true, TEAL)));
                    });
            }
        });
}

fn amount(have: u32, need: u32) -> (String, Color) {
    if have < need {
        return (format!("!  {have} / {need}"), BAD);
    }
    // Keep large stacks consistent with the pack's slot counters.
    let text = match have {
        1_000_000.. => format!("{}M / {need}", have / 1_000_000),
        10_000.. => format!("{}k / {need}", have / 1_000),
        _ => format!("{have} / {need}"),
    };
    (text, TEAL)
}

fn snapshot(field: &Field) -> Option<(Recipe, [u32; ROWS])> {
    let recipe = field.pack.layout.pinned?;
    let mut stock = [0; ROWS];
    for (count, &(item, _)) in stock.iter_mut().zip(recipe.inputs()) {
        *count = field.works.factory.inventory.get(item);
    }
    Some((recipe, stock))
}

pub(in crate::shift) fn refresh(
    field: Res<Field>,
    icons: Res<HudIcons>,
    mut previous: Local<Option<(Recipe, [u32; ROWS])>>,
    mut sections: Query<(&Section, &mut Node)>,
    mut captions: Query<(&Caption, &mut Text, &mut TextColor)>,
    mut pictures: Query<(&Icon, &mut ImageNode)>,
) {
    let next = snapshot(&field);
    if *previous == next {
        return;
    }
    let changed_recipe = previous.map(|(r, _)| r) != next.map(|(r, _)| r);
    *previous = next;
    if changed_recipe {
        let inputs = next.map_or(&[][..], |(r, _)| r.inputs());
        for (section, mut node) in &mut sections {
            let show = match *section {
                Section::Card => next.is_some(),
                Section::Row(i) => i < inputs.len(),
            };
            node.display = if show { Display::Flex } else { Display::None };
        }
        for (Icon(i), mut image) in &mut pictures {
            if let Some(&(item, _)) = inputs.get(*i) {
                image.image = icons.get(item);
            }
        }
    }
    let Some((recipe, stock)) = next else { return };
    for (caption, mut text, mut color) in &mut captions {
        match *caption {
            Caption::Title if changed_recipe => text.0 = recipe.name().into(),
            Caption::Item(i) if changed_recipe && i < recipe.inputs().len() => {
                text.0 = recipe.inputs()[i].0.name().into();
            }
            Caption::Amount(i) if i < recipe.inputs().len() => {
                (text.0, color.0) = amount(stock[i], recipe.inputs()[i].1);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pin_fits_and_tracks_carried_ingredients_in_bill_order() {
        let mut field = Field::default();
        assert_eq!(snapshot(&field), None);
        for &recipe in Recipe::ALL {
            field.pack.layout.pinned = Some(recipe);
            let (_, stock) = snapshot(&field).unwrap();
            assert!(recipe.inputs().len() <= stock.len());
            for (i, &(item, n)) in recipe.inputs().iter().enumerate() {
                assert_eq!(stock[i], 0);
                assert_eq!(amount(stock[i], n), (format!("!  0 / {n}"), BAD));
                field.works.factory.inventory.add(item, n);
                let (_, after) = snapshot(&field).unwrap();
                assert_eq!(amount(after[i], n), (format!("{n} / {n}"), TEAL));
                assert!(field.works.factory.inventory.take(item, n));
            }
        }
        assert_eq!(amount(u32::MAX, 1).0, "4294M / 1");
    }
}
