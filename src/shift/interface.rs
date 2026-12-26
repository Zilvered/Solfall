//! Sparse field HUD and the first hand-tool work surface.
use super::*;
use crate::hud::Fonts;
use bevy::ui::Val::{Percent, Px};

const AMBER: Color = Color::srgb_u8(248, 185, 105);
const OFF_WHITE: Color = Color::srgb_u8(244, 242, 230);
const MUTED: Color = Color::srgb_u8(178, 201, 197);
const DARK: Color = Color::srgba_u8(14, 26, 30, 240);
const PANEL: Color = Color::srgb_u8(34, 54, 57);

#[derive(Component)]
pub(super) struct Craft(Recipe);
#[derive(Component, Clone, Copy)]
pub(super) enum FieldText {
    Step,
    Status,
    Prompt,
    Activity,
    Contents,
    Supplies,
    Notice,
    Cost(Recipe),
}
#[derive(Component)]
pub(super) enum Group {
    Hud,
    Pack,
    Prompt,
    Toast,
}

pub(super) fn setup(mut commands: Commands, fonts: Res<Fonts>) {
    let row = |gap: f32| Node {
        column_gap: Px(gap),
        align_items: AlignItems::Center,
        ..default()
    };
    let col = |gap: f32| Node {
        flex_direction: FlexDirection::Column,
        row_gap: Px(gap),
        ..default()
    };
    let screen = Node {
        position_type: PositionType::Absolute,
        width: Percent(100.),
        height: Percent(100.),
        ..default()
    };
    let stripe = UiRect::left(Px(3.));
    commands
        .spawn((Group::Hud, screen.clone()))
        .with_children(|frame| {
            frame
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: Px(34.),
                        top: Px(32.),
                        padding: UiRect::axes(Px(21.), Px(14.)),
                        border: stripe,
                        ..col(6.)
                    },
                    BorderColor(AMBER),
                    BackgroundColor(DARK),
                ))
                .with_children(|p| {
                    p.spawn(fonts.label("THE FIRST SHIFT", 16., true, AMBER));
                    p.spawn((FieldText::Step, fonts.label("", 22., true, OFF_WHITE)));
                });
            frame
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Px(34.),
                        bottom: Px(32.),
                        padding: UiRect::axes(Px(20.), Px(14.)),
                        ..row(24.)
                    },
                    BackgroundColor(DARK),
                ))
                .with_children(|p| {
                    p.spawn((FieldText::Status, fonts.label("", 20., true, OFF_WHITE)));
                    p.spawn(fonts.label("C    Eat", 19., true, MUTED));
                    p.spawn(fonts.label(
                        "Tab    Pack     /     B    Machines     /     H    Structures",
                        19.,
                        true,
                        AMBER,
                    ));
                });
        });
    let wide = Node {
        position_type: PositionType::Absolute,
        width: Percent(100.),
        justify_content: JustifyContent::Center,
        ..default()
    };
    for (layer, field, base, color) in [
        (Group::Prompt, FieldText::Prompt, 32., OFF_WHITE),
        (Group::Toast, FieldText::Activity, 16., AMBER),
    ] {
        commands
            .spawn((
                layer,
                Node {
                    bottom: Percent(base),
                    display: Display::None,
                    ..wide.clone()
                },
            ))
            .with_children(|row| {
                row.spawn((
                    Node {
                        padding: UiRect::axes(Px(20.), Px(11.)),
                        ..default()
                    },
                    BackgroundColor(DARK),
                ))
                .with_child((
                    field,
                    TextLayout::new_with_justify(JustifyText::Center),
                    fonts.label("", 21., true, color),
                ));
            });
    }
    commands
        .spawn((
            Group::Pack,
            Node {
                display: Display::None,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..screen
            },
            BackgroundColor(Color::srgba_u8(7, 16, 18, 125)),
        ))
        .with_children(|frame| {
            frame
                .spawn((
                    Node {
                        width: Px(866.),
                        padding: UiRect::all(Px(34.)),
                        border: UiRect::top(Px(4.)),
                        ..col(22.)
                    },
                    BorderColor(AMBER),
                    BackgroundColor(DARK),
                ))
                .with_children(|p| {
                    p.spawn((Node {
                        width: Percent(100.),
                        justify_content: JustifyContent::SpaceBetween,
                        ..row(0.)
                    },))
                        .with_children(|head| {
                            head.spawn(fonts.label("Field pack", 36., true, OFF_WHITE));
                            head.spawn(fonts.label("Tab    Close", 20., true, MUTED));
                        });
                    p.spawn(Node {
                        column_gap: Px(32.),
                        ..default()
                    })
                    .with_children(|body| {
                        body.spawn(Node {
                            width: Px(342.),
                            ..col(14.)
                        })
                        .with_children(|left| {
                            left.spawn(fonts.label("CARRIED", 17., true, AMBER));
                            left.spawn((
                                FieldText::Contents,
                                fonts.label("", 21., false, OFF_WHITE),
                            ));
                        });
                        body.spawn(Node {
                            width: Px(416.),
                            ..col(14.)
                        })
                        .with_children(|right| {
                            right.spawn(fonts.label("HAND TOOLS", 17., true, AMBER));
                            for (recipe, label) in [
                                (Recipe::Pick, "1     Make stone pick"),
                                (Recipe::Hammer, "2     Make wooden hammer"),
                            ] {
                                right
                                    .spawn((
                                        Button,
                                        Craft(recipe),
                                        Node {
                                            width: Percent(100.),
                                            padding: UiRect::all(Px(18.)),
                                            ..col(6.)
                                        },
                                        BackgroundColor(PANEL),
                                    ))
                                    .with_children(|button| {
                                        button.spawn(fonts.label(label, 23., true, OFF_WHITE));
                                        button.spawn((
                                            FieldText::Cost(recipe),
                                            fonts.label("", 19., false, MUTED),
                                        ));
                                    });
                            }
                            right.spawn((FieldText::Supplies, fonts.label("", 20., false, MUTED)));
                        });
                    });
                    p.spawn((FieldText::Notice, fonts.label("", 20., true, AMBER)));
                });
        });
}

pub(super) fn clicks(
    session: Res<Session>,
    mut field: ResMut<Field>,
    mut buttons: Query<(&Craft, &Interaction, &mut BackgroundColor), Changed<Interaction>>,
) {
    if session.paused || !session.pack {
        return;
    }
    for (craft, action, mut tint) in &mut buttons {
        tint.0 =
            if *action == Interaction::None || field.works.factory.can_craft(craft.0, 1).is_err() {
                PANEL
            } else {
                Color::srgb_u8(54, 87, 88)
            };
        if *action == Interaction::Pressed {
            field.action = Some(craft.0);
        }
    }
}

fn prompt(field: &Field, v: &Valley) -> String {
    if let Some(text) = field.build.instructions() {
        return text;
    }
    if let Some(text) = field.workshop.instructions(&field.works, field.target) {
        return text;
    }
    match field.target {
        Target::Air | Target::Station(_) => String::new(),
        Target::River => "Fresh water     /     E    Fill pail".into(),
        Target::Resource(id) => {
            let Some(n) = v.node(id) else {
                return String::new();
            };
            let count = v.remaining(id);
            if count == 0 {
                return String::new();
            }
            let rock = n.kind.drillable() || (n.kind == ResourceKind::Stone && n.height > 0.5);
            let verb = if rock
                && n.kind == ResourceKind::Stone
                && field.works.factory.inventory.get(Item::Pick) == 0
            {
                "E    Chip stone by hand"
            } else if rock && field.works.factory.inventory.get(Item::Pick) == 0 {
                "Pick needed    ·    Tab    Tools"
            } else if rock {
                "E    Mine     /     G    Mine batch"
            } else {
                "E    Gather     /     G    Take batch"
            };
            format!("{}     ·     {count} left\n{verb}", n.kind.item().name())
        }
    }
}

pub(super) fn objective(field: &Field) -> &'static str {
    use solfall_sim::StationKind::*;
    if let Some(hint) = field.workshop.objective() {
        return hint;
    }
    let f = &field.works.factory;
    let bag = &f.inventory;
    let has = |item| bag.get(item) > 0;
    let station = |kind| f.stations.values().any(|s| s.kind == kind);
    if !field.can_sprint() {
        return "Berries restore sprinting";
    }
    if f.progress.order_active {
        return f.progress.order_hint();
    }
    if f.progress.copper_trial {
        if !f.progress.studies.is_empty() {
            return "F at the bench   ·   Research and orders";
        }
        return "The research bench takes samples";
    }
    if station(Crusher) {
        return "Crush ore, then smelt both halves";
    }
    if f.progress.bronze > 0 || has(Item::Bronze) {
        return "Steam needs a boiler and a crusher";
    }
    if has(Item::BronzeBlend) {
        return "Smelt the bronze blend";
    }
    if has(Item::Copper) && has(Item::Tin) {
        return "Blend three copper with one tin at a bench";
    }
    if f.stations
        .values()
        .any(|s| !matches!(s.kind, Crate | Splitter | Merger) && !s.output.is_empty())
    {
        return "Z    Collect finished goods";
    }
    if f.stations.values().any(|s| s.kind == Hearth && s.running) {
        return "Smelting    ·    The hearth runs on its own";
    }
    if f.stations.values().any(|s| s.kind == Hearth && s.paused) {
        return "P    Resume the paused hearth";
    }
    if has(Item::Copper) {
        return if has(Item::RawTin) {
            "Copper smelted   ·   Smelt tin ore"
        } else {
            "Copper smelted   ·   Look for tin"
        };
    }
    if station(Hearth) {
        return "E    Load the hearth with ore and fuel";
    }
    if has(Item::RawCopper) && !has(Item::Coal) {
        return "Dark seams hold coal";
    }
    if has(Item::RawCopper) {
        return "B    Build a hearth for smelting";
    }
    if has(Item::Pick) {
        return "Copper lies in the green seams";
    }
    if !has(Item::Wood) || !has(Item::Stone) {
        return "Look for fallen wood and loose stone";
    }
    if !has(Item::Fiber) {
        return "Tall grass yields fiber";
    }
    "A stone pick opens the ore seams"
}

pub(super) fn refresh(
    session: Res<Session>,
    (console, saves): (
        Res<solfall::console_view::ConsoleView>,
        Option<Res<saves::Report>>,
    ),
    f: Res<Field>,
    valley: Res<Valley>,
    mut panels: Query<(&Group, &mut Node)>,
    mut fields: Query<(&FieldText, &mut Text)>,
    mut last: Local<Option<(u64, u32, bool, bool)>>,
) {
    let stamp = (
        f.revision,
        f.food.div_ceil(10),
        session.pack,
        session.paused || console.is_open(),
    );
    if *last == Some(stamp) {
        return;
    }
    *last = Some(stamp);
    let prompt = prompt(&f, &valley);
    for (kind, mut panel) in &mut panels {
        let show = !session.paused
            && !console.is_open()
            && match kind {
                Group::Hud => !session.pack,
                Group::Pack => session.pack,
                Group::Prompt => {
                    !session.pack
                        && !prompt.is_empty()
                        && saves.as_ref().is_none_or(|report| report.recovery == 0)
                }
                Group::Toast => !session.pack && !f.message.is_empty(),
            };
        panel.display = if show { Display::Flex } else { Display::None };
    }
    let bag = &f.works.factory.inventory;
    for (field, mut text) in &mut fields {
        let value = match field {
            FieldText::Cost(recipe) => {
                let missing = recipe
                    .inputs()
                    .iter()
                    .filter_map(|&(item, n)| {
                        let left = n.saturating_sub(bag.get(item));
                        (left > 0).then(|| format!("{} {}", left, item.name().to_lowercase()))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                if missing.is_empty() {
                    let uses = recipe
                        .inputs()
                        .iter()
                        .map(|&(item, n)| format!("{} {}", n, item.name().to_lowercase()))
                        .collect::<Vec<_>>()
                        .join("   /   ");
                    format!("Ready     ·     {uses}")
                } else {
                    format!("Missing    {missing}")
                }
            }
            FieldText::Status => format!("Food    {}%", f.food.div_ceil(10)),
            FieldText::Step => objective(&f).to_owned(),
            FieldText::Activity => f.message.clone(),
            FieldText::Prompt => prompt.clone(),
            FieldText::Supplies => {
                if bag.get(Item::Pick) > 0 {
                    format!("Pick    {} / {PICK_USES} uses left", PICK_USES - f.wear)
                } else {
                    "A pick lasts for 192 units of ore or rock.".into()
                }
            }
            FieldText::Notice => {
                if f.message.is_empty() {
                    "C    Eat     /     F6    Save     F7    Slot     F9    Load".into()
                } else {
                    f.message.clone()
                }
            }
            FieldText::Contents if bag.is_empty() => "Empty".into(),
            FieldText::Contents => {
                let pages = bag.iter().count().div_ceil(PAGE_SIZE);
                let page = f.page.min(pages.saturating_sub(1));
                let mut content = bag
                    .iter()
                    .skip(page * PAGE_SIZE)
                    .take(PAGE_SIZE)
                    .map(|(item, n)| format!("{n:>3}     {}", item.name()))
                    .collect::<Vec<_>>()
                    .join("\n");
                if pages > 1 {
                    content.push_str(&format!("\n[  ]     Page {} / {pages}", page + 1));
                }
                content
            }
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
