//! Sparse field HUD and the first hand-tool work surface.
use super::*;
use crate::hud::Fonts;
use bevy::ui::Val::{Percent, Px};
use solfall::{gather_hint::GatherHint, preferences::key_label};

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
    Toast,
}

pub(super) fn setup(
    mut commands: Commands,
    fonts: Res<Fonts>,
    mut images: Option<ResMut<Assets<Image>>>,
) {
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
                        "J    Field guide     /     Tab    Pack     /     B    Machines     /     H    Structures",
                        19.,
                        true,
                        AMBER,
                    ));
                });
        });
    // The focus card sits below the reticle. Leave its lower band clear when feedback wraps.
    commands
        .spawn((
            Group::Toast,
            Node {
                position_type: PositionType::Absolute,
                width: Percent(100.),
                justify_content: JustifyContent::Center,
                top: Percent(23.),
                display: Display::None,
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    max_width: Percent(84.),
                    padding: UiRect::axes(Px(20.), Px(11.)),
                    ..default()
                },
                BackgroundColor(DARK),
            ))
            .with_child((
                FieldText::Activity,
                TextLayout::new_with_justify(JustifyText::Center),
                fonts.label("", 21., true, AMBER),
            ));
        });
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
                                        if let Some(images) = &mut images {
                                            let item = recipe.output().0;
                                            let icon = solfall::pictograms::icon(item);
                                            let handle = images.add(icon);
                                            button.spawn((
                                                Node {
                                                    position_type: PositionType::Absolute,
                                                    right: Px(18.),
                                                    top: Px(14.),
                                                    width: Px(32.),
                                                    height: Px(32.),
                                                    ..default()
                                                },
                                                BackgroundColor(DARK),
                                                ImageNode::new(handle)
                                                    .with_mode(NodeImageMode::Stretch),
                                                bevy::ui::FocusPolicy::Pass,
                                            ));
                                        }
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

fn prompt(field: &Field, valley: &Valley, hint: &mut GatherHint) {
    let key = key_label(TAKE_KEY);
    if let Some(text) = field
        .build
        .instructions()
        .or_else(|| field.workshop.instructions(&field.works, field.target))
    {
        let (title, detail) = text.split_once('\n').unwrap_or((&text, ""));
        hint.describe(title, detail);
        return;
    }
    match field.target {
        Target::Air | Target::Station(_) => hint.clear(),
        Target::River => match field.pail_space() {
            Ok(_) => hint.show("Fresh water", key, "Fill pail", None),
            Err(reason) => hint.blocked("Fresh water", reason),
        },
        Target::Resource(id) => {
            let Some(node) = valley.node(id) else {
                hint.clear();
                return;
            };
            let count = valley.remaining(id);
            if count == 0 {
                hint.clear();
                return;
            }
            let title = format!("{} · {count} left", node.kind.item().name());
            let group = |label| (field.food > 0).then_some((key_label(BATCH_KEY), label));
            match field.method(node) {
                Method::Gather => hint.show(&title, key, "Gather", group("Take batch")),
                Method::Chip => hint.show(&title, key, "Chip by hand", None),
                Method::Mine => hint.show(&title, key, "Mine", group("Mine batch")),
                Method::NeedsPick => hint.blocked(&title, "Stone pick required     [Tab] Craft"),
            }
        }
    }
}

/// Material Handling requires a plate made by the electric bender.
pub(super) fn production_goal(
    p: &solfall_sim::Progress,
) -> Option<(solfall_sim::StationKind, &'static str)> {
    use solfall_sim::StationKind::*;
    if p.order_active
        || !p.researched(solfall_sim::Study::ElectricalTheory)
        || p.electric_plates > 0
    {
        return None;
    }
    Some(match (p.steel, p.wire) {
        (0, _) => (FirebrickFurnace, "Forge steel in a firebrick furnace"),
        (_, 0) => (Wiremill, "Draw wire in a steam wiremill"),
        _ => (Bender, "Press steel in a powered LV bender"),
    })
}

pub(super) fn objective(field: &Field) -> String {
    use solfall_sim::StationKind::{self, *};
    if let Some(hint) = field.workshop.objective() {
        return hint.into();
    }
    let f = &field.works.factory;
    let bag = &f.inventory;
    let has = |item| bag.get(item) > 0;
    let station = |kind| f.stations.values().any(|s| s.kind == kind);
    let missing = |bill: solfall_sim::Bill| {
        bill.iter().find_map(|&(item, need)| {
            let n = need.saturating_sub(bag.get(item));
            (n > 0).then_some((item, n))
        })
    };
    let build = |kind: StationKind| {
        let name = kind.name().to_lowercase();
        if let Some((item, n)) = missing(kind.cost()) {
            let material = item.name().to_lowercase();
            return format!("Gather {n} more {material} for a {name}");
        }
        format!("B    Build a {name}")
    };
    if !field.can_sprint() {
        return "Berries restore sprinting".into();
    }
    if f.progress.order_active {
        return f.progress.order_hint().into();
    }
    let hearths = || f.stations.values().filter(|s| s.kind == Hearth);
    if f.progress.copper_trial {
        if let Some((_, hint)) = production_goal(&f.progress) {
            return hint.into();
        }
        if !f.progress.studies.is_empty() {
            return "F at the bench   ·   Research and orders".into();
        }
        return "The research bench takes samples".into();
    }
    if station(Crusher) {
        return "Crush ore, then smelt both halves".into();
    }
    if f.stations
        .values()
        .any(|s| !matches!(s.kind, Crate | Splitter | Merger) && !s.output.is_empty())
    {
        return "Z    Collect finished goods".into();
    }
    if f.progress.bronze > 0 || has(Item::Bronze) {
        return "Steam needs a boiler and a crusher".into();
    }
    let running = hearths().filter(|s| s.running).count();
    if running > 0 {
        let total = hearths().count();
        if total > 1 {
            return format!("Smelting    ·    {running} of {total} hearths running");
        }
        return "Smelting    ·    The hearth runs on its own".into();
    }
    if station(Hearth) && hearths().all(|s| s.paused) {
        return "P    Resume the hearth".into();
    }
    let blend = missing(Recipe::BronzeBlend.inputs());
    // Auto-feed transfers ingredients out of the pack, including the last ore.
    let supplied = |item| has(item) || hearths().any(|s| s.input.get(item) > 0);
    let blended = supplied(Item::BronzeBlend);
    if !blended && blend.is_none() {
        if !station(Workbench) {
            return build(Workbench);
        }
        return "Blend bronze at the workbench".into();
    }
    if !blended {
        match blend {
            Some((Item::Tin, _)) if !supplied(Item::RawTin) => {
                return "Mine tin for the bronze blend".into();
            }
            Some((Item::Copper, n))
                if !supplied(Item::RawCopper) && (has(Item::Tin) || has(Item::Copper)) =>
            {
                return format!("Smelt {n} more copper for bronze");
            }
            _ => {}
        }
    }
    if blended || supplied(Item::RawCopper) || supplied(Item::RawTin) {
        if !station(Hearth) {
            return build(Hearth);
        }
        if hearths().all(|s| s.blocked_vent || s.paused) {
            return "Clear the hearth vent".into();
        }
        if !hearths().any(|s| s.smelts_left() > 0)
            && ![Item::Coal, Item::Charcoal, Item::Wood]
                .into_iter()
                .any(supplied)
        {
            return "Gather wood or coal for the hearth".into();
        }
        if blended {
            return "Smelt the bronze blend".into();
        }
        if matches!(blend, Some((Item::Tin, _))) {
            return "Smelt tin at the hearth".into();
        }
        return "E    Feed the hearth".into();
    }
    if has(Item::Pick) {
        return "Copper lies in the green seams".into();
    }
    if bag.is_empty() {
        return "Look for fallen wood and loose stone".into();
    }
    match missing(Recipe::Pick.inputs()) {
        None => "Tab    Craft a stone pick".into(),
        Some((Item::Fiber, _)) => "Tall grass yields fiber".into(),
        Some((item, n)) => format!("Gather {n} more {} for a pick", item.name().to_lowercase()),
    }
}

pub(super) fn refresh(
    (session, guide): (Res<Session>, Res<guide::Guide>),
    (console, saves): (
        Res<solfall::console_view::ConsoleView>,
        Option<Res<saves::Report>>,
    ),
    (f, valley): (Res<Field>, Res<Valley>),
    mut hint: ResMut<GatherHint>,
    mut panels: Query<(&Group, &mut Node)>,
    mut fields: Query<(&FieldText, &mut Text)>,
    mut last: Local<Option<(u64, u32, bool, bool)>>,
) {
    let stamp = (
        f.revision,
        f.food.div_ceil(10),
        session.pack,
        session.paused || console.is_open() || guide.open,
    );
    if *last == Some(stamp) {
        return;
    }
    *last = Some(stamp);
    if session.paused
        || session.pack
        || guide.open
        || console.is_open()
        || saves.as_ref().is_some_and(|report| report.recovery != 0)
    {
        hint.clear();
    } else {
        prompt(&f, &valley, &mut hint);
    }
    for (kind, mut panel) in &mut panels {
        let show = !session.paused
            && !guide.open
            && !console.is_open()
            && match kind {
                Group::Hud => !session.pack,
                Group::Pack => session.pack,
                Group::Toast => !session.pack && !f.message.is_empty(),
            };
        if matches!(kind, Group::Toast) {
            // Leave the station plate clear of save and placement messages.
            panel.top = Percent(if matches!(f.target, Target::Station(_)) || f.building() {
                15.
            } else {
                23.
            });
        }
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
            FieldText::Step => objective(&f),
            FieldText::Activity => f.message.clone(),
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

#[cfg(test)]
mod objective_tests {
    use super::*;
    use solfall_sim::{StationKind, Tile};

    #[test]
    fn electrical_theory_points_to_production_until_the_first_electric_plate() {
        use solfall_sim::Study::*;

        let mut field = Field::default();
        let progress = &mut field.works.factory.progress;
        progress.copper_trial = true;
        progress
            .studies
            .extend([BasicMechanics, PrimitiveMetallurgy, Metalworking]);
        assert!(objective(&field).contains("Research"));
        field
            .works
            .factory
            .progress
            .studies
            .insert(ElectricalTheory);
        assert_eq!(objective(&field), "Forge steel in a firebrick furnace");
        field.works.factory.progress.steel = 1;
        assert_eq!(objective(&field), "Draw wire in a steam wiremill");
        field.works.factory.progress.wire = 2;
        assert_eq!(objective(&field), "Press steel in a powered LV bender");
        field.works.factory.progress.electric_plates = 1;
        assert!(objective(&field).contains("Research"));
    }

    #[test]
    fn hearth_counts_materials_and_recognizes_fuel_credit() {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        f.inventory.add(Item::RawCopper, 1);
        f.inventory.add(Item::Stone, 1);
        assert_eq!(objective(&field), "Gather 7 more stone for a hearth");
        field.works.factory.inventory.add(Item::Stone, 7);
        assert_eq!(objective(&field), "B    Build a hearth");

        let f = &mut field.works.factory;
        let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
        assert_eq!(objective(&field), "Gather wood or coal for the hearth");
        field.works.factory.inventory.add(Item::Wood, 1);
        assert!(objective(&field).contains("Feed the hearth"));
        let f = &mut field.works.factory;
        f.auto_feed(id).unwrap();
        f.tick();
        assert!(objective(&field).starts_with("Smelting"));
        field.works.factory.set_paused(id, true).unwrap();
        assert_eq!(objective(&field), "P    Resume the hearth");
        // A complete blend in the pack must not hide a paused batch.
        field.works.factory.inventory.add(Item::Copper, 3);
        field.works.factory.inventory.add(Item::Tin, 1);
        assert_eq!(objective(&field), "P    Resume the hearth");
        assert!(field.works.factory.inventory.take(Item::Copper, 3));
        assert!(field.works.factory.inventory.take(Item::Tin, 1));
        let f = &mut field.works.factory;
        f.set_paused(id, false).unwrap();
        for _ in 0..Recipe::Copper.seconds() * HZ {
            f.tick();
        }
        assert!(objective(&field).contains("Collect"));
        let f = &mut field.works.factory;
        f.collect(id).unwrap();
        f.inventory.add(Item::RawCopper, 1);
        assert!(objective(&field).contains("Feed the hearth"));
    }

    #[test]
    fn a_paused_hearth_does_not_hide_other_work_or_finished_goods() {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        f.inventory.add(Item::Stone, 16);
        let idle = f.place(StationKind::Hearth, Tile::default()).unwrap();
        let active = f.place(StationKind::Hearth, Tile::new(4, 0, 0)).unwrap();
        f.inventory.add(Item::Wood, 1);
        f.auto_feed(idle).unwrap();
        f.set_paused(idle, true).unwrap();
        f.inventory.add(Item::RawCopper, 1);
        f.inventory.add(Item::Wood, 1);
        f.auto_feed(active).unwrap();
        f.tick();
        assert_eq!(objective(&field), "Smelting    ·    1 of 2 hearths running");
        for _ in 0..Recipe::Copper.seconds() * HZ {
            field.works.factory.tick();
        }
        assert!(objective(&field).contains("Collect"));
        field.works.factory.progress.copper_trial = true;
        assert!(objective(&field).contains("research bench"));
    }

    #[test]
    fn bronze_needs_a_complete_bill_and_only_one_workbench() {
        let mut field = Field::default();
        let bag = &mut field.works.factory.inventory;
        bag.add(Item::Copper, 1);
        bag.add(Item::Tin, 1);
        bag.add(Item::Wood, 3);
        assert_eq!(objective(&field), "Smelt 2 more copper for bronze");
        field.works.factory.inventory.add(Item::Copper, 2);
        assert_eq!(objective(&field), "Gather 1 more wood for a workbench");
        field.works.factory.inventory.add(Item::Wood, 1);
        assert_eq!(objective(&field), "B    Build a workbench");
        let f = &mut field.works.factory;
        f.place(StationKind::Workbench, Tile::default()).unwrap();
        assert_eq!(objective(&field), "Blend bronze at the workbench");
        field.works.factory.craft(Recipe::BronzeBlend, 1).unwrap();
        assert_eq!(objective(&field), "Gather 8 more stone for a hearth");
    }
}

#[cfg(test)]
mod pack_icon_tests {
    use super::*;
    use bevy::ui::FocusPolicy;

    #[test]
    fn tool_images_match_outputs_and_leave_clicks_on_the_buttons() {
        let mut app = App::new();
        app.init_resource::<Fonts>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Field>()
            .insert_resource(Session {
                pack: true,
                ..default()
            })
            .add_systems(PostStartup, setup)
            .add_systems(Update, clicks);
        app.update();

        let mut handles = Vec::new();
        for (recipe, item) in [(Recipe::Pick, Item::Pick), (Recipe::Hammer, Item::Hammer)] {
            let world = app.world_mut();
            let button = world
                .query_filtered::<(Entity, &Craft), With<Button>>()
                .iter(world)
                .find(|(_, craft)| craft.0 == recipe)
                .expect("missing tool button")
                .0;
            let mut images = world.query::<(Entity, &ChildOf, &ImageNode)>();
            let mut icons = images
                .iter(world)
                .filter(|(_, parent, _)| parent.parent() == button);
            let (icon, _, node) = icons.next().expect("missing tool image");
            assert!(icons.next().is_none());
            assert_eq!(world.get::<FocusPolicy>(icon), Some(&FocusPolicy::Pass));
            assert!(world.get::<Interaction>(icon).is_none());

            assert_eq!(recipe.output(), (item, 1));
            let image = world.resource::<Assets<Image>>().get(&node.image).unwrap();
            let expected = solfall::pictograms::icon(item);
            assert!(
                image.data.is_some() && image.data == expected.data,
                "wrong image for {item:?}"
            );
            handles.push(node.image.id());

            // Simulate the parent's Interaction exactly as the other input tests do.
            *world.get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
            app.update();
            assert_eq!(
                app.world_mut().resource_mut::<Field>().action.take(),
                Some(recipe)
            );
        }
        assert_ne!(handles[0], handles[1]);
    }
}
