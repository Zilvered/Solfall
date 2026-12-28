//! A single reusable grid shares its models with the HUD and pack.
use super::*;
use crate::{hud::Fonts, shift::interface::HudIcons};
use bevy::{
    ecs::hierarchy::ChildSpawnerCommands,
    ui::{
        FocusPolicy, RelativeCursorPosition,
        Val::{Percent, Px},
    },
};

const fn rgb(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
const INK: Color = rgb(0x101d26);
const BAY: Color = rgb(0x1a313b);
const FRAME: Color = rgb(0x46616e);
const GOLD: Color = rgb(0xffc45d);
const CREAM: Color = rgb(0xfff2da);
const MUTED: Color = rgb(0xb6cbd0);
const TEAL: Color = rgb(0x6ed9c7);
const BAD: Color = rgb(0xff9a77);
const COLUMNS: usize = 3;
pub(super) const MATERIALS: usize = 6;

pub(in crate::shift) fn install(app: &mut App) {
    app.add_systems(PostStartup, setup)
        .add_systems(Update, pointer.before(crate::controls).in_set(Gameplay))
        .add_systems(
            Update,
            (refresh, follow_cursor)
                .after(crate::controls)
                .before(pack::tooltip::show)
                .in_set(Gameplay),
        );
}

#[derive(Component)]
struct Root;
#[derive(Component)]
struct Ghost;
#[derive(Component, Clone, Copy)]
enum Art {
    Card(usize),
    Material(usize),
    Slot(usize),
}
#[derive(Component, Clone, Copy)]
enum Label {
    Name(usize),
    Status(usize),
    Title,
    Reason,
    MaterialHeading,
    Purpose,
    DemoHeading,
    Alternative,
    AmountHeading,
    Material(usize),
    Amount(usize),
    Confirm,
    Tip,
    Slot(usize),
    Notice,
}

fn rect([x, y, w, h]: [f32; 4]) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Px(x),
        top: Px(y),
        width: Px(w),
        height: Px(h),
        align_items: AlignItems::Center,
        overflow: Overflow::clip(),
        ..default()
    }
}

fn cell(p: &mut ChildSpawnerCommands, area: [f32; 4], content: impl Bundle) {
    p.spawn((rect(area), FocusPolicy::Pass))
        .with_child((content, FocusPolicy::Pass));
}

fn button(area: [f32; 4], action: Action) -> impl Bundle {
    (
        action,
        Button,
        RelativeCursorPosition::default(),
        Node {
            border: UiRect::all(Px(2.)),
            justify_content: JustifyContent::Center,
            ..rect(area)
        },
        BorderColor(FRAME),
        BorderRadius::all(Px(6.)),
        BackgroundColor(BAY),
    )
}

fn picture(p: &mut ChildSpawnerCommands, art: Art, x: f32, y: f32, size: f32) {
    p.spawn((
        art,
        rect([x, y, size, size]),
        ImageNode::default(),
        FocusPolicy::Pass,
    ));
}

fn setup(mut commands: Commands, fonts: Res<Fonts>) {
    commands.spawn((
        Ghost,
        Node {
            display: Display::None,
            ..rect([0., 0., 60., 60.])
        },
        ImageNode::default(),
        GlobalZIndex(108),
        FocusPolicy::Pass,
    ));
    commands
        .spawn((
            Root,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: Percent(100.),
                height: Percent(100.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(95),
            FocusPolicy::Block,
            BackgroundColor(Color::srgba_u8(5, 14, 19, 165)),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Px(1240.),
                    height: Px(748.),
                    ..default()
                },
                BackgroundColor(INK),
            ))
            .with_children(|p| {
                header(p, &fonts);
                cards(p, &fonts);
                details(p, &fonts);
                shortcuts(p, &fonts);
            });
        });
}

const PLACEMENT_HELP: &str = "Click a card or use arrows and Enter to preview.    /    E   Place    ·    F   Rotate    ·    Esc   Cancel";

fn header(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    p.spawn((rect([0., 0., 1240., 4.]), BackgroundColor(GOLD)));
    cell(
        p,
        [24., 10., 190., 68.],
        fonts.label("Build", 38., true, CREAM),
    );
    for (index, (page, title)) in [
        (None, "Machines"),
        (Some(Finish::Timber), "Timber"),
        (Some(Finish::Metal), "Metal"),
    ]
    .into_iter()
    .enumerate()
    {
        p.spawn(button(
            [219. + index as f32 * 171., 17., 161., 53.],
            Action::Page(page),
        ))
        .with_child((fonts.label(title, 23., true, CREAM), FocusPolicy::Pass));
    }
    cell(
        p,
        [755., 13., 219., 61.],
        fonts.label("Tab   Change page", 20., false, MUTED),
    );
    p.spawn(button([1040., 17., 176., 53.], Action::Close))
        .with_child((
            fonts.label("Esc    Close", 21., true, CREAM),
            FocusPolicy::Pass,
        ));
}

fn cards(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let label = |key: Label, size: f32| (key, fonts.label("", size, true, CREAM));
    for i in 0..StationKind::ALL.len() {
        let x = 24. + (i % COLUMNS) as f32 * 264.;
        let y = 88. + (i / COLUMNS) as f32 * 60.5;
        p.spawn(button([x, y, 256., 56.], Action::Card(i)))
            .with_children(|card| {
                picture(card, Art::Card(i), 2., 1., 50.);
                cell(card, [57., 0., 193., 28.], label(Label::Name(i), 18.));
                cell(card, [57., 26., 147., 23.], label(Label::Status(i), 16.));
                if i < 10 {
                    cell(
                        card,
                        [218., 25., 28., 25.],
                        fonts.label(&((i + 1) % 10).to_string(), 17., true, GOLD),
                    );
                }
            });
    }
}

fn details(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let label = |key: Label, size: f32| (key, fonts.label("", size, true, CREAM));
    p.spawn((
        rect([828., 88., 388., 420.]),
        BackgroundColor(rgb(0x0a151e)),
    ))
    .with_children(|d| {
        cell(d, [18., 6., 352., 48.], label(Label::Title, 29.));
        cell(d, [18., 52., 226., 28.], label(Label::MaterialHeading, 17.));
        cell(d, [235., 52., 145., 28.], label(Label::AmountHeading, 17.));
        for i in 0..MATERIALS {
            let y = 83. + i as f32 * 34.;
            d.spawn((
                Action::Ingredient(i),
                Interaction::None,
                RelativeCursorPosition::default(),
                rect([10., y, 365., 33.]),
                FocusPolicy::Pass,
            ));
            picture(d, Art::Material(i), 15., y, 33.);
            cell(d, [54., y, 178., 33.], label(Label::Material(i), 19.));
            cell(d, [235., y, 149., 33.], label(Label::Amount(i), 19.));
        }
        cell(d, [18., 81., 352., 58.], label(Label::Purpose, 19.));
        cell(d, [18., 156., 352., 28.], label(Label::DemoHeading, 17.));
        cell(d, [18., 184., 352., 88.], label(Label::Alternative, 19.));
        cell(d, [18., 289., 352., 59.], label(Label::Reason, 19.));
        d.spawn(button([17., 352., 354., 52.], Action::Confirm))
            .with_child((label(Label::Confirm, 21.), FocusPolicy::Pass));
    });
}

fn shortcuts(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let label = |key: Label, size: f32| (key, fonts.label("", size, true, CREAM));
    cell(
        p,
        [24., 518., 180., 47.],
        fonts.label("HOTBAR", 21., true, GOLD),
    );
    cell(p, [169., 518., 1050., 47.], label(Label::Tip, 20.));
    for i in 0..10 {
        p.spawn(button(
            [24. + 120. * i as f32, 568., 111., 97.],
            Action::Slot(i),
        ))
        .with_children(|slot| {
            cell(
                slot,
                [7., 0., 23., 31.],
                fonts.label(&((i + 1) % 10).to_string(), 19., true, GOLD),
            );
            picture(slot, Art::Slot(i), 23., 2., 63.);
            cell(slot, [8., 64., 93., 28.], label(Label::Slot(i), 17.));
        });
    }
    cell(p, [24., 669., 1188., 38.], label(Label::Notice, 20.));
    cell(
        p,
        [24., 706., 1188., 31.],
        fonts.label(PLACEMENT_HELP, 19., false, MUTED),
    );
}

fn pointer(
    mut field: ResMut<Field>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&Action, &RelativeCursorPosition)>,
    mut previous: Local<Option<Action>>,
    mut tip: ResMut<pack::tooltip::Tip>,
) {
    if !field.build_menu.open {
        *previous = None;
        return;
    }
    let over = buttons
        .iter()
        .find_map(|(&a, p)| p.mouse_over().then_some(a));
    let f = &mut *field;
    let m = &mut f.build_menu;
    if let Some(origin) = m.drag {
        if mouse.just_pressed(MouseButton::Right) {
            m.drag = None;
            m.notice = "Shortcut cancelled".into();
        } else if mouse.just_released(MouseButton::Left) || !mouse.pressed(MouseButton::Left) {
            m.drag = None;
            m.click = match over {
                Some(Action::Card(i)) if i == origin => Some(Action::Card(origin)),
                Some(Action::Slot(slot)) => {
                    Blueprint::at(m.page, origin).map(|b| Action::Bind(slot, b))
                }
                _ => {
                    m.notice = "Shortcut cancelled".into();
                    None
                }
            };
        }
        *previous = over;
        return;
    }
    // Crossing other cards on the way to an ingredient must not replace
    // a bill the player deliberately held in place.
    if !m.hold_bill
        && over != *previous
        && let Some(Action::Card(i)) = over
        && Blueprint::at(m.page, i).is_some()
    {
        m.selected = i;
        if m.notice == DEMO_LIMIT {
            m.notice.clear();
        }
    }
    *previous = over;
    if mouse.just_pressed(MouseButton::Left) {
        if let Some(Action::Card(i)) = over
            && Blueprint::at(m.page, i).is_some()
        {
            m.selected = i;
            m.hold_bill = false;
            m.notice.clear();
            if m.selected().allowed(&f.works.factory) {
                m.drag = Some(i);
            } else {
                m.notice = DEMO_LIMIT.into();
            }
        } else {
            m.click = over;
        }
    } else if mouse.just_pressed(MouseButton::Right) {
        match over {
            Some(Action::Card(i)) if Blueprint::at(m.page, i).is_some() => {
                let release = m.hold_bill && m.selected == i;
                m.selected = i;
                m.hold_bill = !release && m.selected().allowed(&f.works.factory);
                m.notice.clear();
            }
            Some(Action::Slot(i)) => m.click = Some(Action::Clear(i)),
            _ => {}
        }
    } else {
        match over {
            Some(Action::Card(i)) => {
                if let Some(b) = Blueprint::at(m.page, i)
                    && (b.allowed(&f.works.factory) || m.selected != i)
                {
                    tip.set(
                        b.name(),
                        if !b.allowed(&f.works.factory) {
                            DEMO_LIMIT
                        } else if m.hold_bill && m.selected == i {
                            "Right-click to release the materials list"
                        } else {
                            "Click to preview   ·   Right-click to keep materials in view"
                        },
                    );
                }
            }
            Some(Action::Ingredient(i)) => {
                if let Some(&(item, qty)) = m.bill(&f.works.factory).get(i) {
                    tip.set(
                        item.name(),
                        format!("{qty} needed   ·   Click for production recipes"),
                    );
                }
            }
            Some(Action::Slot(i)) => {
                if let Some(b) = f.pack.layout.blueprint(i) {
                    tip.set(
                        b.name(),
                        "Right-click to clear   ·   Drop a card to replace",
                    );
                } else if let Some(item) = f.pack.layout.shortcuts[i] {
                    tip.set(
                        item.name(),
                        if locked_stack(&f.pack.layout, i) {
                            "Locked   ·   Unlock in your pack with L"
                        } else {
                            "Drop a card to move this item into your pack"
                        },
                    );
                }
            }
            _ => {}
        }
    }
}

fn follow_cursor(
    field: Res<Field>,
    windows: Query<&Window>,
    scale: Option<Res<UiScale>>,
    mut ghost: Query<(&mut Node, &mut ImageNode), With<Ghost>>,
    mut icons: ResMut<HudIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
) {
    let Ok((mut node, mut image)) = ghost.single_mut() else {
        return;
    };
    let m = &field.build_menu;
    if m.open
        && let Some(i) = m.drag
        && let Some(blueprint) = Blueprint::at(m.page, i)
        && let Some(cursor) = windows.single().ok().and_then(Window::cursor_position)
        && let Some(images) = images.as_deref_mut()
    {
        let at = cursor / scale.map_or(1., |s| s.0);
        node.display = Display::Flex;
        node.left = Px(at.x + 8.);
        node.top = Px(at.y - 46.);
        image.image = icons.load_build(images, blueprint).clone();
    } else if node.display != Display::None {
        node.display = Display::None;
    }
}

enum Blocker {
    Requirement(String),
    Locked(Item),
}

impl Blueprint {
    fn check(self, field: &Field) -> Result<(), Blocker> {
        let f = &field.works.factory;
        let locked = match self {
            Self::Station(k) => {
                f.can_build(k).map_err(Blocker::Requirement)?;
                field.locked_ingredient(k.cost(), 1)
            }
            Self::Structure(s, finish) => {
                let p = Plan::new(s, finish, 0, 0, 0, 0);
                crate::site::afford(f, &p).map_err(|e| Blocker::Requirement(e.to_string()))?;
                field.locked_supply(&p)
            }
        };
        match locked {
            Some(item) => Err(Blocker::Locked(item)),
            None => Ok(()),
        }
    }

    fn status(self, field: &Field) -> (&'static str, Color) {
        if !self.allowed(&field.works.factory) {
            return ("Full game", MUTED);
        }
        if let Self::Station(k) = self
            && k.unlock()
                .is_some_and(|study| !field.works.factory.progress.researched(study))
        {
            return ("Research", MUTED);
        }
        match self.check(field) {
            Ok(()) => ("Ready", TEAL),
            Err(Blocker::Locked(_)) => ("Locked", GOLD),
            Err(Blocker::Requirement(_)) => ("Missing", BAD),
        }
    }
}

const BIND_HELP: &str = "Drag a card onto a slot    /    Shift + 1–0   Assign    /    Right-click or Ctrl + 1–0   Clear";
const SLOT_HELP: &str = "An item in this slot moves back to the pack. Locked items stay put.";
const WORLD_HELP: &str =
    "In the world, use a numbered shortcut to build again. Materials are spent when you place it.";

// These descriptions replace the ingredient links for full-game machinery.
fn demo_details(blueprint: Blueprint) -> (&'static str, &'static str) {
    use StationKind::*;
    match blueprint {
        Blueprint::Station(Drill) => (
            "Uses LV power to mine ore\nfrom a seam automatically.",
            "Equip a pick and aim at a seam.\nHold left-click to mine ore.",
        ),
        Blueprint::Station(Assembler) => (
            "Uses LV power to make parts\nin repeating batches.",
            "Stand by an engineering bench.\nPress V, then G to craft motors\nand circuits.",
        ),
        Blueprint::Station(Splitter) => (
            "Divides items from one belt\namong several machines.",
            "Right-click a stack to take half.\nGive each machine a share.",
        ),
        Blueprint::Station(Merger) => (
            "Combines items from several\nbelts onto one belt.",
            "Open a firebrick furnace with I.\nShift-click iron and charcoal\nto load both ingredients.",
        ),
        Blueprint::Station(BeltPost) => (
            "Carries items from one machine\nto the next on a moving belt.",
            "Press I to open a machine.\nTake its output and carry it\nto the next machine.",
        ),
        Blueprint::Station(IndustrialCrate) => (
            "Stores goods between machines\nand feeds them onto belts.",
            "Build a storage crate. Open it\nwith I and Shift-click a stack\nto move it from your pack.",
        ),
        _ => ("", ""),
    }
}

fn caption(label: Label, field: &Field, bill: &[(Item, u32)]) -> (String, Color) {
    let m = &field.build_menu;
    let layout = &field.pack.layout;
    match label {
        Label::Name(i) | Label::Status(i) => {
            let Some(b) = Blueprint::at(m.page, i) else {
                return (String::new(), MUTED);
            };
            if matches!(label, Label::Name(_)) {
                (b.name().into(), CREAM)
            } else {
                let (s, c) = b.status(field);
                (s.into(), c)
            }
        }
        Label::Title => (m.selected().name().into(), GOLD),
        Label::Reason if !m.selected().allowed(&field.works.factory) => (DEMO_LIMIT.into(), MUTED),
        Label::Reason => match m.selected().check(field) {
            Err(Blocker::Requirement(reason)) => (reason, BAD),
            Err(Blocker::Locked(item)) => (Field::unlock_hint(item), GOLD),
            Ok(()) => ("Materials ready   ·   Choose a site".into(), TEAL),
        },
        Label::MaterialHeading if !m.selected().allowed(&field.works.factory) => ("WHAT IT DOES".into(), MUTED),
        Label::AmountHeading if bill.is_empty() => (String::new(), MUTED),
        Label::Purpose | Label::DemoHeading | Label::Alternative => {
            if m.selected().allowed(&field.works.factory) {
                return (String::new(), MUTED);
            }
            let (purpose, alternative) = demo_details(m.selected());
            match label {
                Label::Purpose => (purpose.into(), CREAM),
                Label::DemoHeading => ("IN THE DEMO".into(), TEAL),
                _ => (alternative.into(), CREAM),
            }
        }
        Label::MaterialHeading => ("CLICK FOR RECIPE".into(), MUTED),
        Label::AmountHeading => ("USABLE / NEED".into(), MUTED),
        Label::Material(i) | Label::Amount(i) => {
            let Some(&(item, need)) = bill.get(i) else {
                return (String::new(), MUTED);
            };
            if matches!(label, Label::Material(_)) {
                (item.name().into(), CREAM)
            } else {
                let have = field.spendable(item);
                (
                    format!("{have}  /  {need}"),
                    if have >= need { TEAL } else { BAD },
                )
            }
        }
        Label::Confirm if !m.selected().allowed(&field.works.factory) => ("Locked".into(), INK),
        Label::Confirm => ("Enter    Preview placement".into(), INK),
        Label::Tip if !m.selected().allowed(&field.works.factory) => ("Choose another card to preview or assign a shortcut".into(), MUTED),
        Label::Tip if m.drag.is_some() => (
            "Release on a slot to assign    /    Right-click to cancel".into(),
            GOLD,
        ),
        Label::Tip => (BIND_HELP.into(), MUTED),
        Label::Slot(i) => {
            let text = if m.drag.is_some() && !locked_stack(layout, i) {
                "Drop here"
            } else if layout.blueprint(i).is_some() {
                "Build"
            } else if locked_stack(layout, i) {
                return ("Locked".into(), GOLD);
            } else if let Some(item) = layout.shortcuts[i] {
                let slot = pack::layout::BAR + i;
                let uses = item.durability().saturating_sub(layout.wear(slot));
                if uses > 0 {
                    let unit = if uses == 1 { "use" } else { "uses" };
                    return (format!("{uses} {unit}"), CREAM);
                }
                return (format!("× {}", layout.count(slot)), CREAM);
            } else {
                "Empty"
            };
            (
                text.into(),
                if m.drag.is_some() && !locked_stack(layout, i) {
                    GOLD
                } else {
                    TEAL
                },
            )
        }
        Label::Notice if m.notice == DEMO_LIMIT => (WORLD_HELP.into(), MUTED),
        Label::Notice if !m.notice.is_empty() => (m.notice.clone(), GOLD),
        Label::Notice if m.drag.is_some() => (SLOT_HELP.into(), MUTED),
        Label::Notice if m.hold_bill => ("Materials held in view   ·   Click an ingredient for its recipe or right-click the card again to release.".into(), GOLD),
        Label::Notice => (WORLD_HELP.into(), MUTED),
    }
}

type ButtonParts = (
    &'static Action,
    Ref<'static, Interaction>,
    &'static mut Node,
    &'static mut BorderColor,
    &'static mut BackgroundColor,
);

#[derive(bevy::ecs::system::SystemParam)]
struct Panel<'w, 's> {
    root: Query<'w, 's, &'static mut Node, With<Root>>,
    buttons: Query<'w, 's, ButtonParts, Without<Root>>,
    labels: Query<'w, 's, (&'static Label, &'static mut Text, &'static mut TextColor)>,
    art: Query<'w, 's, (&'static Art, &'static mut ImageNode)>,
}

fn refresh(
    field: Res<Field>,
    mut panel: Panel,
    mut icons: ResMut<HudIcons>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut previous: Local<Option<(Menu, usize)>>,
) {
    let m = &field.build_menu;
    if !m.open {
        if previous.take().is_some() {
            for mut node in &mut panel.root {
                node.display = Display::None;
            }
        }
        return;
    }
    // A click can change a shortcut without moving the selection. Passive
    // station ticks never change the player's inventory while this menu is up.
    let studies = field.works.factory.progress.studies.len();
    let changed = previous
        .as_ref()
        .is_none_or(|(old, n)| old != m || studies != *n);
    for (&action, hover, mut node, mut line, mut fill) in &mut panel.buttons {
        if !changed && !hover.is_changed() {
            continue;
        }
        let active = match action {
            Action::Card(i) => {
                node.display = if Blueprint::at(m.page, i).is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                i == m.selected
            }
            Action::Ingredient(_) => {
                node.display = if m.selected().allowed(&field.works.factory) {
                    Display::Flex
                } else {
                    Display::None
                };
                false
            }
            Action::Page(p) => p == m.page,
            Action::Slot(i) => m.drag.is_some() && !locked_stack(&field.pack.layout, i),
            _ => false,
        };
        line.0 = if active {
            GOLD
        } else if *hover != Interaction::None {
            TEAL
        } else {
            FRAME
        };
        fill.0 = if action == Action::Confirm {
            if !m.selected().allowed(&field.works.factory) {
                MUTED
            } else if *hover == Interaction::Hovered {
                CREAM
            } else {
                GOLD
            }
        } else if active {
            rgb(0x49391e)
        } else if *hover != Interaction::None {
            rgb(0x28505a)
        } else {
            BAY
        };
    }
    if !changed {
        return;
    }
    *previous = Some((m.clone(), studies));
    for mut node in &mut panel.root {
        node.display = Display::Flex;
    }
    let bill = m.bill(&field.works.factory);
    for (&label, mut text, mut color) in &mut panel.labels {
        let (value, tint) = caption(label, &field, &bill);
        if text.0 != value {
            text.0 = value;
        }
        if color.0 != tint {
            color.0 = tint;
        }
    }
    let Some(images) = images.as_deref_mut() else {
        return;
    };
    let layout = &field.pack.layout;
    for (&art, mut image) in &mut panel.art {
        let handle = match art {
            Art::Card(i) => Blueprint::at(m.page, i).map(|b| icons.load_build(images, b)),
            Art::Material(i) => bill.get(i).map(|&(k, _)| icons.load(images, k)),
            Art::Slot(i) => match layout.blueprint(i) {
                Some(b) => Some(icons.load_build(images, b)),
                None => layout.shortcuts[i].map(|k| icons.load(images, k)),
            },
        };
        if let Some(h) = handle {
            if image.image != *h {
                image.image = h.clone();
            }
            image.color = Color::WHITE;
        } else {
            image.color = Color::NONE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_full_game_card_has_a_short_demo_alternative_without_recipe_links() {
        let mut field = Field::default();
        field.works.factory = solfall_sim::Factory::first_plate_demo();
        field.build_menu.notice = DEMO_LIMIT.into();
        for (i, &kind) in StationKind::ALL.iter().enumerate() {
            field.build_menu.selected = i;
            let bill = field.build_menu.bill(&field.works.factory);
            let locked = !field.works.factory.allows_station(kind);
            for (label, lines) in [(Label::Purpose, 2), (Label::Alternative, 3)] {
                let text = caption(label, &field, &bill).0;
                assert_eq!(!text.is_empty(), locked, "{kind:?}");
                assert!(
                    text.lines().count() <= lines && text.lines().all(|l| l.len() <= 34),
                    "{text}"
                );
            }
            if locked {
                assert!(caption(Label::Material(0), &field, &bill).0.is_empty());
                assert_ne!(caption(Label::Notice, &field, &bill).0, DEMO_LIMIT);
            }
        }
    }

    #[test]
    fn demo_lock_takes_precedence_over_research_and_materials() {
        let mut field = Field::default();
        field.works.factory = solfall_sim::Factory::first_plate_demo();
        field.build_menu.selected = StationKind::ALL
            .iter()
            .position(|&k| k == StationKind::Drill)
            .unwrap();
        let menu = &field.build_menu;
        let bill = menu.bill(&field.works.factory);
        assert!(bill.is_empty());
        assert_eq!(menu.selected().status(&field).0, "Full game");
        assert_eq!(caption(Label::Reason, &field, &bill).0, DEMO_LIMIT);
        assert_eq!(caption(Label::Confirm, &field, &bill).0, "Locked");
    }

    #[test]
    fn both_card_types_count_only_usable_materials_and_allow_free_previews() {
        use bevy::input::keyboard::KeyCode::KeyB;
        for (page, item, cost) in [
            (None, Item::Wood, 4),
            (Some(Finish::Timber), Item::Plank, 2),
        ] {
            let mut field = Field::default();
            field.works.factory.inventory.add(item, cost);
            field.works.factory.inventory.add(Item::Stone, 2);
            let layout = &mut field.pack.layout;
            layout.reconcile(&field.works.factory.inventory);
            let slot = layout.find(item).unwrap();
            layout.toggle_lock(slot);
            let before = field.works.factory.inventory.clone();
            let mut keys = ButtonInput::default();
            keys.press(KeyB);
            field.build_input(&keys, true);
            field.build_menu.page = page;
            let b = field.build_menu.selected();
            let bill = b.cost();
            assert_eq!(b.status(&field).0, "Locked");
            assert_eq!(
                caption(Label::Reason, &field, &bill).0,
                Field::unlock_hint(item)
            );
            assert_eq!(
                caption(Label::Amount(0), &field, &bill).0,
                format!("0  /  {cost}")
            );
            field.build_menu.click = Some(Action::Card(0));
            field.build_input(&default(), true);
            assert!(!field.build_menu_open() && field.building());
            assert_eq!(field.works.factory.inventory, before);
            assert!(field.pack.layout.locked(slot));
            field.pack.layout.toggle_lock(slot);
            assert_eq!(b.status(&field).0, "Ready");
        }
    }

    #[test]
    fn worn_tool_and_locked_stack_are_identifiable_before_binding() {
        let mut field = Field::default();
        field.works.factory.inventory.add(Item::Pick, 1);
        let layout = &mut field.pack.layout;
        layout.reconcile(&field.works.factory.inventory);
        layout.equip(Item::Pick);
        layout.damage(pack::layout::BAR, Item::Pick.durability() - 1);
        assert_eq!(caption(Label::Slot(0), &field, &[]).0, "1 use");
        field.pack.layout.toggle_lock(pack::layout::BAR);
        assert_eq!(caption(Label::Slot(0), &field, &[]).0, "Locked");
    }
}
