//! Workshop HUD and the field pack share the same inventory and shortcut layout.
pub(super) mod crafting;
pub(super) mod hotbar;
pub(super) mod pin;
pub(super) mod station;

use super::build_menu::Blueprint;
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
pub(super) struct HudIcons {
    items: HashMap<Item, Handle<Image>>,
    builds: HashMap<Blueprint, Handle<Image>>,
}

impl HudIcons {
    pub(super) fn load(&mut self, images: &mut Assets<Image>, item: Item) -> &Handle<Image> {
        self.items
            .entry(item)
            .or_insert_with(|| images.add(solfall::pictograms::icon(item)))
    }

    fn get(&self, item: Item) -> Handle<Image> {
        self.items.get(&item).cloned().unwrap_or_default()
    }

    pub(super) fn load_build(
        &mut self,
        images: &mut Assets<Image>,
        blueprint: Blueprint,
    ) -> &Handle<Image> {
        self.builds
            .entry(blueprint)
            .or_insert_with(|| images.add(blueprint.icon()))
    }
}

type QuickIcons = ([Option<Item>; 10], Option<Recipe>, [Option<Blueprint>; 10]);

// Only rasterize newly referenced icons. Input-only tests have no render assets.
pub(super) fn icons(
    field: Res<Field>,
    images: Option<ResMut<Assets<Image>>>,
    mut icons: ResMut<HudIcons>,
    mut last: Local<QuickIcons>,
) {
    let Some(mut images) = images else { return };
    let layout = &field.pack.layout;
    let next = (layout.shortcuts, layout.pinned, layout.builds);
    if *last == next {
        return;
    }
    *last = next;
    for blueprint in layout.builds.into_iter().flatten() {
        icons.load_build(&mut images, blueprint);
    }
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
pub(super) enum FieldText {
    GuideKey,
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
    Craft,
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
        (Val::Auto, Px(22.), [("V", "Crafting"), ("B", "Build menu")]),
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
                    panel.spawn(at(59., y, 100., 29.)).with_children(|cell| {
                        let mut label = cell.spawn(fonts.label(action, 19., true, CREAM));
                        if key == "J" {
                            label.insert(FieldText::GuideKey);
                        }
                    });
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
    // Wait for refresh to show the field. Gameplay can be gated by the title.
    commands
        .spawn((
            Group::Hud,
            Node {
                display: Display::None,
                ..screen
            },
        ))
        .with_children(|frame| {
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
    crafting::setup(&mut commands, &fonts);
    pack::setup(&mut commands, &fonts, images);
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
            let name = node.kind.item().name();
            let title = if node.requires_drill() {
                format!("Deep {name} · Infinite")
            } else {
                format!("{name} · {count} left")
            };
            let group = |label| QUICK_GATHER.then_some((key_label(BATCH_KEY), label));
            match field.method(node) {
                Method::DrillOnly => hint.blocked(&title, field.drill_hint()),
                Method::Gather => hint.show(&title, key, "Gather", group("Take batch")),
                Method::Chip => hint.show(&title, key, "Chip by hand", None),
                Method::Mine => {
                    let action = match node.kind {
                        ResourceKind::Wood | ResourceKind::Resin => "Chop",
                        ResourceKind::Clay | ResourceKind::Sand => "Dig",
                        _ => "Mine",
                    };
                    hint.show(
                        &title,
                        key,
                        format_args!("{action} ×{}", count.min(GATHER_PER_HIT)),
                        group("Batch"),
                    );
                }
                Method::Needs(tool) => {
                    if let Some(blocker) = tool.equip_blocker(field) {
                        hint.blocked(&title, blocker)
                    } else if tool.available(field) {
                        hint.show(&title, "T", format_args!("Equip {}", tool.label()), None)
                    } else {
                        hint.blocked(&title, &format!("Workbench · Craft {}", tool.label()))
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
    if field.machine_tour {
        return "J    Find a machine\nRight-click to inspect".into();
    }
    let f = &field.works.factory;
    let bag = &f.inventory;
    let has = |item| bag.get(item) > 0;
    let station = |kind| {
        f.stations
            .values()
            .any(|s| s.kind == kind || s.kind.supports_bench(kind))
    };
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
        if let Some(item) = field.locked_ingredient(kind.cost(), 1) {
            return Field::unlock_hint(item);
        }
        let slot = match kind {
            Workbench => 1,
            Hearth => 2,
            _ => unreachable!("opening stations"),
        };
        format!("B then {slot} · Build a {name} · E to place")
    };
    if f.progress.order_active {
        return f.progress.order_hint().into();
    }
    let hearths = || f.stations.values().filter(|s| s.kind == Hearth);
    if f.progress.copper_trial {
        return guide::industry_objective(field);
    }
    if f.progress.paired_ingots() == 1 {
        return guide::trial_objective(field);
    }
    if !f.progress.collected_output
        && f.stations
            .values()
            .any(|s| !s.kind.staging() && !s.output.is_empty())
    {
        return "Right-click a machine   ·   Shift-click its output".into();
    }
    if guide::trial_underway(field) {
        return guide::trial_objective(field);
    }
    if f.progress.bronze > 0 || has(Item::Bronze) || station(Boiler) || station(Crusher) {
        if f.links
            .iter()
            .any(|l| l.kind == solfall_sim::LinkKind::Steam && f.stations[&l.to].kind == Crusher)
        {
            return guide::trial_objective(field);
        }
        return guide::steam_objective(field);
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
        if let Some(item) = field.locked_ingredient(Recipe::BronzeBlend.inputs(), 1) {
            return Field::unlock_hint(item);
        }
        return "Right-click Workbench → Bronze blend".into();
    }
    if !blended {
        match blend {
            Some((Item::Tin, _)) if !supplied(Item::RawTin) => {
                return "Mine tin · Hearth → Smelt tin for bronze".into();
            }
            Some((Item::Copper, n))
                if !supplied(Item::RawCopper) && (has(Item::Tin) || has(Item::Copper)) =>
            {
                return format!("Hearth → Smelt copper ore · {n} more for bronze");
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
        let material = if blended {
            Item::BronzeBlend
        } else if matches!(blend, Some((Item::Tin, _))) || !supplied(Item::RawCopper) {
            Item::RawTin
        } else {
            Item::RawCopper
        };
        if !hearths().any(|s| s.input.get(material) > 0)
            && has(material)
            && field.spendable(material) == 0
        {
            return Field::unlock_hint(material);
        }
        if !hearths()
            .any(|s| s.smelts_left() > 0 || solfall_sim::FUELS.iter().any(|&i| s.input.get(i) > 0))
        {
            if field.fuel_locked() {
                return "Tab · Unlock some fuel with L".into();
            }
            if !solfall_sim::FUELS.into_iter().any(has) {
                return "Gather wood or coal for the hearth".into();
            }
        }
        let job = match material {
            Item::BronzeBlend => Recipe::Bronze,
            Item::RawTin => Recipe::Tin,
            _ => Recipe::Copper,
        };
        return format!("Right-click Hearth → {}", job.name());
    }
    if has(Item::Pick) || has(Item::IronPick) {
        if let Some(blocker) = super::hands::Tool::Pick.equip_blocker(field) {
            return blocker.into();
        }
        if !station(Hearth) {
            return build(Hearth);
        }
        return "Mine a green copper seam · Hearth → Smelt copper ore".into();
    }
    if !station(Workbench) {
        if bag.get(Item::Wood) == 0 {
            return "Gather 4 wood from fallen branches for a Workbench".into();
        }
        return build(Workbench);
    }
    match missing(Recipe::Pick.inputs()) {
        None => field
            .locked_ingredient(Recipe::Pick.inputs(), 1)
            .map_or_else(
                || "Right-click Workbench → Stone pick".into(),
                Field::unlock_hint,
            ),
        Some((Item::Fiber, _)) => "Gather fiber from tall grass for a stone pick".into(),
        Some((item, n)) => format!(
            "Gather {n} more {} for a stone pick",
            item.name().to_lowercase()
        ),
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
        hidden: session.paused || console.is_open() || guide.open || f.build_menu.open,
        recovery: saves.as_ref().is_some_and(|report| report.recovery != 0),
        debug: session.debug,
        tutorial: session.tutorial
            && (!f.works.factory.is_demo()
                || f.works.factory.progress.electric_plates == 0
                || f.workshop.objective().is_some()),
        tracking: guide.show_compass,
        instruction: guide.instruction(),
        unbound: (0..10)
            .all(|i| f.pack.layout.shortcuts[i].is_none() && f.pack.layout.blueprint(i).is_none()),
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
            Group::Pack => state.pack && !f.crafting.open,
            Group::Craft => state.pack && f.crafting.open,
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
            FieldText::GuideKey => if f.machine_tour {
                "Tour guide"
            } else {
                "Field guide"
            }
            .into(),
            FieldText::Heading if f.machine_tour => "MACHINE TOUR".into(),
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
    fn steam_must_reach_a_crusher_until_the_copper_pair_exists() {
        use solfall_sim::{LinkKind::Steam, StationKind::*, Study};

        let place = |field: &mut Field, kind: StationKind, x| {
            let f = &mut field.works.factory;
            for &(item, n) in kind.cost() {
                f.inventory.add(item, n);
            }
            f.place(kind, Tile::new(x, 0, 0)).unwrap()
        };
        let mut field = Field::default();
        place(&mut field, Workbench, -3);
        let hearth = place(&mut field, Hearth, -2);
        let crusher = place(&mut field, Crusher, 1);
        assert_eq!(objective(&field), "Gather 8 more stone for the boiler.");
        let boiler = place(&mut field, Boiler, 0);
        field.works.factory.inventory.add(Item::Pipe, 2);
        let connect = objective(&field);
        assert!(connect.contains("X at the boiler") && connect.contains("E at the crusher"));

        field
            .works
            .factory
            .progress
            .studies
            .insert(Study::BasicMechanics);
        let hammer = place(&mut field, ForgeHammer, -1);
        let f = &mut field.works.factory;
        f.connect(boiler, hammer, Steam).unwrap();
        assert_eq!(objective(&field), connect);
        field.works.factory.connect(boiler, crusher, Steam).unwrap();
        assert!(objective(&field).contains("Mine copper ore. Save one"));
        field.works.factory.inventory.add(Item::RawCopper, 1);
        assert!(objective(&field).contains("Crush copper · Add one copper ore"));
        field
            .works
            .factory
            .insert(crusher, Item::RawCopper, 1)
            .unwrap();
        field.works.factory.set_paused(crusher, true).unwrap();
        assert!(objective(&field).contains("Steam crusher · P"));
        field.works.factory.set_paused(crusher, false).unwrap();
        assert!(
            objective(&field).contains("Water pail"),
            "{}",
            objective(&field)
        );
        field.works.factory.set_paused(boiler, true).unwrap();
        assert!(objective(&field).contains("Resume the boiler"));
        field.works.factory.set_paused(boiler, false).unwrap();

        let f = &mut field.works.factory;
        for (id, item) in [
            (boiler, Item::Water),
            (boiler, Item::Coal),
            (hearth, Item::Coal),
        ] {
            f.inventory.add(item, 1);
            f.insert(id, item, 1).unwrap();
        }
        for _ in 0..(f.stations[&boiler].seconds() + Recipe::CrushedCopper.seconds()) * HZ {
            f.tick();
        }
        f.collect(crusher).unwrap();
        f.disconnect(boiler, crusher, Steam).unwrap();
        assert!(
            objective(&field).contains("Smelt crushed copper"),
            "{}",
            objective(&field)
        );
        let f = &mut field.works.factory;
        f.insert(hearth, Item::CrushedCopper, 2).unwrap();
        for _ in 0..2 * Recipe::SmeltCrushed.seconds() * HZ {
            f.tick();
        }
        f.take_output(hearth, Item::Copper, 1).unwrap();
        assert!(objective(&field).contains("1/2 collected"));
        field.works.factory.collect(hearth).unwrap();
        assert!(objective(&field).contains("Research"));
    }

    #[test]
    fn the_opening_hud_points_to_the_exact_tool_card_after_four_wood() {
        let mut field = Field::default();
        assert!(objective(&field).contains("4 wood from fallen branches"));
        let f = &mut field.works.factory;
        f.inventory.add(Item::Wood, 4);
        assert!(objective(&field).contains("B then 1"));
        let f = &mut field.works.factory;
        f.place(StationKind::Workbench, Tile::default()).unwrap();
        for &(item, n) in Recipe::Pick.inputs() {
            f.inventory.add(item, n);
        }
        assert_eq!(objective(&field), "Right-click Workbench → Stone pick");
        field.works.factory.craft(Recipe::Pick, 1).unwrap();
        assert!(objective(&field).contains("stone for a hearth"));
    }

    #[test]
    fn research_and_electricity_use_the_actual_next_machine_and_recipe() {
        use solfall_sim::Study::*;
        let mut field = Field::default();
        let f = &mut field.works.factory;
        f.inventory.add(Item::Wood, 4);
        f.place(StationKind::Workbench, Tile::default()).unwrap();
        f.progress.copper_trial = true;
        f.inventory.add(Item::Bronze, 2);
        assert_eq!(objective(&field), "Workbench → Plank for Research bench");
        let f = &mut field.works.factory;
        f.inventory.add(Item::Plank, 4);
        f.inventory.add(Item::Paper, 1);
        f.inventory.add(Item::Charcoal, 1);
        f.place(StationKind::ResearchBench, Tile::new(2, 0, 0))
            .unwrap();
        assert!(objective(&field).contains("Mechanical samples"));
        let p = &mut field.works.factory.progress;
        p.studies.extend([
            BasicMechanics,
            PrimitiveMetallurgy,
            Metalworking,
            ElectricalTheory,
        ]);
        p.steel = 100;
        p.wire = 100;
        // Historical production does not pay for today's turbine.
        assert!(objective(&field).contains("Firebrick furnace"));
        field.works.factory.progress.electric_plates = 1;
        if field.works.factory.is_demo() {
            assert!(objective(&field).contains("First plate complete"));
        } else {
            assert!(objective(&field).contains("Mechanical samples"));
        }
    }

    #[test]
    fn hearth_counts_materials_and_recognizes_fuel_credit() {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        f.inventory.add(Item::RawCopper, 1);
        f.inventory.add(Item::Stone, 1);
        assert_eq!(objective(&field), "Gather 7 more stone for a hearth");
        field.works.factory.inventory.add(Item::Stone, 7);
        assert_eq!(objective(&field), "B then 2 · Build a hearth · E to place");

        let f = &mut field.works.factory;
        let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
        assert_eq!(objective(&field), "Gather wood or coal for the hearth");
        field.works.factory.inventory.add(Item::Wood, 1);
        assert!(objective(&field).contains("Hearth → Smelt copper ore"));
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
        assert!(objective(&field).contains("Shift-click its output"));
        let f = &mut field.works.factory;
        f.collect(id).unwrap();
        f.inventory.add(Item::RawCopper, 1);
        assert!(objective(&field).contains("Hearth → Smelt copper ore"));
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
        assert!(objective(&field).contains("Shift-click its output"));
        field.works.factory.progress.copper_trial = true;
        assert!(objective(&field).contains("Rebuild the workbench"));
    }

    #[test]
    fn bronze_needs_a_complete_bill_and_only_one_workbench() {
        let mut field = Field::default();
        let bag = &mut field.works.factory.inventory;
        bag.add(Item::Copper, 1);
        bag.add(Item::Tin, 1);
        bag.add(Item::Wood, 3);
        assert_eq!(
            objective(&field),
            "Hearth → Smelt copper ore · 2 more for bronze"
        );
        field.works.factory.inventory.add(Item::Copper, 2);
        assert_eq!(objective(&field), "Gather 1 more wood for a workbench");
        field.works.factory.inventory.add(Item::Wood, 1);
        assert_eq!(
            objective(&field),
            "B then 1 · Build a workbench · E to place"
        );
        let f = &mut field.works.factory;
        f.place(StationKind::Workbench, Tile::default()).unwrap();
        assert_eq!(objective(&field), "Right-click Workbench → Bronze blend");
        field.works.factory.craft(Recipe::BronzeBlend, 1).unwrap();
        assert_eq!(objective(&field), "Gather 8 more stone for a hearth");
    }
}
