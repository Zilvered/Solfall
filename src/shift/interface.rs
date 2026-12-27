//! Workshop HUD and the field pack share the same inventory and shortcut layout.
pub(super) mod hotbar;
pub(super) mod pin;
pub(super) mod station;

use super::*;
use crate::hud::Fonts;
use bevy::{
    ecs::hierarchy::ChildSpawnerCommands,
    ui::Val::{Percent, Px},
};
use solfall::{gather_hint::GatherHint, preferences::key_label};
use std::collections::HashMap;

const fn rgb(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
const INK: Color = rgb(0x101d26);
const BAY: Color = rgb(0x162931);
const FRAME: Color = rgb(0x46616e);
const GOLD: Color = rgb(0xffc45d);
const CREAM: Color = rgb(0xfff2da);
const MUTED: Color = rgb(0xb6cbd0);
const TEAL: Color = rgb(0x6ed9c7);
const BAD: Color = rgb(0xff9a77);
const PANEL: Color = Color::srgb_u8(34, 54, 57);

fn at(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Px(x),
        top: Px(y),
        width: Px(w),
        height: Px(h),
        align_items: AlignItems::Center,
        ..default()
    }
}

fn centered(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        justify_content: JustifyContent::Center,
        ..at(x, y, w, h)
    }
}

#[derive(Resource, Default)]
pub(super) struct HudIcons(HashMap<Item, Handle<Image>>);

impl HudIcons {
    pub(super) fn load(&mut self, images: &mut Assets<Image>, item: Item) -> &Handle<Image> {
        self.0
            .entry(item)
            .or_insert_with(|| images.add(solfall::pictograms::icon(item)))
    }

    fn get(&self, item: Item) -> Handle<Image> {
        self.0.get(&item).cloned().unwrap_or_default()
    }
}

// Only rasterize newly referenced icons. Input-only tests have no render assets.
pub(super) fn icons(
    field: Res<Field>,
    images: Option<ResMut<Assets<Image>>>,
    mut icons: ResMut<HudIcons>,
    mut last: Local<([Option<Item>; 10], Option<Recipe>)>,
) {
    let Some(mut images) = images else { return };
    let layout = &field.pack.layout;
    let next = (layout.shortcuts, layout.pinned);
    if *last == next {
        return;
    }
    *last = next;
    let bill = layout.pinned.map_or(&[][..], |r| r.inputs());
    for item in layout
        .shortcuts
        .into_iter()
        .flatten()
        .chain(bill.iter().map(|&(item, _)| item))
    {
        icons.load(&mut images, item);
    }
}

#[derive(Component)]
pub(super) struct Craft(pub(super) Recipe);
#[derive(Component)]
pub(super) enum FieldText {
    Heading,
    Step,
    Activity,
}
#[derive(Component, PartialEq, Eq)]
pub(crate) enum Group {
    Hud,
    Objective,
    Tip,
    Pack,
    Toast,
}

fn plate() -> impl Bundle {
    (
        BorderColor(FRAME),
        BorderRadius::all(Px(10.)),
        BackgroundColor(INK.with_alpha(0.92)),
    )
}

fn goal(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    parent
        .spawn((
            Group::Objective,
            Node {
                position_type: PositionType::Absolute,
                left: Px(22.),
                top: Px(22.),
                width: Px(350.),
                border: UiRect::all(Px(3.)),
                padding: UiRect {
                    left: Px(44.),
                    right: Px(14.),
                    top: Px(10.),
                    bottom: Px(13.),
                },
                flex_direction: FlexDirection::Column,
                row_gap: Px(3.),
                ..default()
            },
            plate(),
        ))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    border: UiRect::all(Px(5.)),
                    ..at(15., 15., 17., 17.)
                },
                BorderColor(GOLD),
                Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            ));
            panel.spawn((
                FieldText::Heading,
                fonts.label("THE FIRST SHIFT", 19., true, GOLD),
            ));
            panel.spawn((FieldText::Step, fonts.label("", 23., true, CREAM)));
        });
}

fn dock(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    for (left, right, controls) in [
        (
            Px(22.),
            Val::Auto,
            [("Tab", "Field pack"), ("J", "Field guide")],
        ),
        (Val::Auto, Px(22.), [("B", "Machines"), ("H", "Structures")]),
    ] {
        parent
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left,
                    right,
                    bottom: Px(25.),
                    width: Px(164.),
                    height: Px(90.),
                    border: UiRect::all(Px(2.)),
                    ..default()
                },
                plate(),
            ))
            .with_children(|panel| {
                for (y, (key, action)) in [9., 48.].into_iter().zip(controls) {
                    panel
                        .spawn((
                            Node {
                                border: UiRect::all(Px(2.)),
                                ..centered(10., y, 40., 29.)
                            },
                            BorderRadius::all(Px(5.)),
                            BorderColor(FRAME),
                            BackgroundColor(INK),
                        ))
                        .with_child(fonts.label(key, 18., true, GOLD));
                    panel
                        .spawn(at(59., y, 100., 29.))
                        .with_child(fonts.label(action, 19., true, CREAM));
                }
            });
    }
}

pub(super) fn setup(
    mut commands: Commands,
    fonts: Res<Fonts>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let screen = Node {
        position_type: PositionType::Absolute,
        width: Percent(100.),
        height: Percent(100.),
        ..default()
    };
    commands.spawn((Group::Hud, screen)).with_children(|frame| {
        goal(frame, &fonts);
        dock(frame, &fonts);
        hotbar::spawn(frame, &fonts);
        pin::spawn(frame, &fonts);
        station::spawn(frame, &fonts);
        frame
            .spawn((
                Group::Tip,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Px(134.),
                    width: Percent(100.),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ))
            .with_children(|row| {
                row.spawn((
                    Node {
                        padding: UiRect::axes(Px(14.), Px(7.)),
                        ..default()
                    },
                    plate(),
                ))
                .with_child(fonts.label(
                    "Tab   Open pack     /     Shift + 1–0   Bind a stack",
                    19.,
                    true,
                    CREAM,
                ));
            });
    });

    // Center feedback below navigation, between the objective and the recipe pin.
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
                    max_width: Percent(40.),
                    padding: UiRect::axes(Px(20.), Px(11.)),
                    ..default()
                },
                plate(),
            ))
            .with_child((
                FieldText::Activity,
                TextLayout::new_with_justify(JustifyText::Center),
                fonts.label("", 21., true, GOLD),
            ));
        });
    pack::setup(&mut commands, &fonts, images);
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
    let key = "LMB";
    if let Some(text) = field
        .build
        .instructions()
        .or_else(|| field.workshop.instructions(field))
    {
        let (title, detail) = text.split_once('\n').unwrap_or((&text, ""));
        // Keep the controls in the placement panel. A covered exhaust takes
        // the place of "Ready to place" and leaves unrelated notices alone.
        if let Some(warning) = field.workshop.vent_warning
            && let Some((_, controls)) = detail.split_once('\n')
        {
            hint.describe(title, &format!("{warning}\n{controls}"));
        } else {
            hint.describe(title, detail);
        }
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
            let group = |label| Some((key_label(BATCH_KEY), label));
            match field.method(node) {
                Method::Gather => hint.show(&title, key, "Gather", group("Take batch")),
                Method::Chip => hint.show(&title, key, "Chip by hand", None),
                Method::Mine => hint.show(
                    &title,
                    key,
                    match node.kind {
                        ResourceKind::Wood | ResourceKind::Resin => "Chop",
                        ResourceKind::Clay | ResourceKind::Sand => "Dig",
                        _ => "Mine",
                    },
                    group("Batch"),
                ),
                Method::Needs(tool) => {
                    if tool.available(field) {
                        hint.show(&title, "T", &format!("Equip {}", tool.label()), None)
                    } else {
                        hint.blocked(&title, &format!("[E] Craft {}", tool.label()))
                    }
                }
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
    if f.progress.paired_ingots() == 1 {
        return "1/2 collected   ·   J to find the other piece".into();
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
        return "C    Feed the hearth".into();
    }
    if has(Item::Pick) || has(Item::IronPick) {
        return "Copper lies in the green seams".into();
    }
    if bag.is_empty() {
        return "Gather fallen wood · J then T for guidance".into();
    }
    match missing(Recipe::Pick.inputs()) {
        None => "Tab    Craft a stone pick".into(),
        Some((Item::Fiber, _)) => "Tall grass yields fiber".into(),
        Some((item, n)) => format!("Gather {n} more {} for a pick", item.name().to_lowercase()),
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct Stamp {
    revision: u64,
    pack: bool,
    hidden: bool,
    recovery: bool,
    debug: bool,
    tutorial: bool,
    tracking: bool,
    instruction: Option<std::sync::Arc<guide::Instruction>>,
    unbound: bool,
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
    mut last: Local<Option<Stamp>>,
) {
    let state = Stamp {
        revision: f.revision,
        // The crusher shares the pack surface while the station owns input.
        pack: !session.paused
            && !guide.open
            && (session.pack || console.custom_station_id().is_some()),
        hidden: session.paused || console.is_open() || guide.open,
        recovery: saves.as_ref().is_some_and(|report| report.recovery != 0),
        debug: session.debug,
        tutorial: session.tutorial,
        tracking: guide.show_compass,
        instruction: guide.instruction(),
        unbound: f.pack.layout.shortcuts.iter().all(Option::is_none),
    };
    if last.as_ref() == Some(&state) {
        return;
    }
    let visible = !state.hidden && !state.pack && !state.recovery;
    if visible && !station::handles(&f) {
        prompt(&f, &valley, &mut hint);
    } else {
        hint.clear();
    }
    for (kind, mut panel) in &mut panels {
        let show = match kind {
            Group::Hud => visible,
            Group::Objective => state.tutorial && !state.debug,
            // A doorway can own the prompt even when the field target is Air.
            Group::Tip => {
                state.tutorial
                    && state.unbound
                    && f.target == Target::Air
                    && !f.building()
                    && hint.is_empty()
            }
            Group::Pack => state.pack,
            Group::Toast => {
                // Leave machine badges clear unless a tracked destination needs the upper row.
                let top = if state.tracking {
                    Percent(23.)
                } else {
                    Px(94.)
                };
                if panel.top != top {
                    panel.top = top;
                }
                !state.hidden && !state.pack && !f.message.is_empty()
            }
        };
        let display = if show { Display::Flex } else { Display::None };
        if panel.display != display {
            panel.display = display;
        }
    }
    for (field, mut text) in &mut fields {
        let value = match field {
            FieldText::Heading => state
                .instruction
                .as_ref()
                .map_or_else(|| "THE FIRST SHIFT".into(), |s| s.heading.clone()),
            FieldText::Step => state
                .instruction
                .as_deref()
                .map_or_else(|| objective(&f), |s| s.action.clone()),
            FieldText::Activity => f.message.clone(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
    *last = Some(state);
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
