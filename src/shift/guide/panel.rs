//! The guide uses the same eight UI scales as the field HUD. Keep buttons
//! and labels alive while navigating so a held click never changes targets.
use super::*;
use crate::hud::Fonts;
use bevy::{
    ecs::hierarchy::ChildSpawnerCommands,
    ui::{
        FocusPolicy,
        Val::{Percent, Px},
    },
};
use std::collections::HashMap;

const WIDTH: f32 = 1240.;
const HEIGHT: f32 = 748.;
const STEPS: usize = 12;
const COSTS: usize = 4;
const GOLD: Color = Color::srgb_u8(248, 185, 105);
const IVORY: Color = Color::srgb_u8(244, 242, 230);
const PALE: Color = Color::srgb_u8(178, 201, 197);
const MINT: Color = Color::srgb_u8(161, 226, 195);
const SHORT: Color = Color::srgb_u8(255, 177, 146);
const INK: Color = Color::srgb_u8(25, 35, 40);
const DARK: Color = Color::srgb_u8(17, 27, 32);
const STEEL: Color = Color::srgb_u8(40, 56, 60);
const TEAL: Color = Color::srgb_u8(47, 84, 85);

pub(super) fn install(app: &mut App) {
    app.add_systems(PostStartup, setup)
        .add_systems(Update, clicks.before(crate::controls).in_set(Gameplay))
        .add_systems(PostUpdate, refresh.before(bevy::ui::UiSystem::Prepare));
}

#[derive(Component)]
enum Section {
    Guide,
    Step(usize),
    Record,
    Live,
    Bill,
    Empty,
    Row(usize),
}

#[derive(Component)]
struct Icon(usize);

#[derive(Component)]
enum Label {
    Heading,
    ListHeading,
    LiveTitle,
    LiveStatus,
    LiveFlow,
    Step(usize),
    Progress(usize),
    Title,
    Pressed,
    Stations,
    Connections,
    Action,
    Detail,
    Material(usize),
    Have(usize),
    Need(usize),
    Status(usize),
    Target,
    Location,
    Pin,
    Button(Choice, &'static str),
}

fn rect([x, y, w, h]: [f32; 4]) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Px(x),
        top: Px(y),
        width: Px(w),
        height: Px(h),
        overflow: Overflow::clip(),
        align_items: AlignItems::Center,
        ..default()
    }
}

fn cell(parent: &mut ChildSpawnerCommands, area: [f32; 4], content: impl Bundle) {
    parent
        .spawn((rect(area), FocusPolicy::Pass))
        .with_child((content, FocusPolicy::Pass));
}

fn button(
    parent: &mut ChildSpawnerCommands,
    fonts: &Fonts,
    area: [f32; 4],
    choice: Choice,
    name: &'static str,
) {
    parent
        .spawn((
            Node {
                justify_content: JustifyContent::Center,
                ..rect(area)
            },
            Button,
            choice,
            FocusPolicy::Block,
            BackgroundColor(STEEL),
            BorderColor(Color::NONE),
        ))
        .with_child((
            Label::Button(choice, name),
            fonts.label(name, 22., true, IVORY),
            FocusPolicy::Pass,
        ));
}

fn setup(mut commands: Commands, fonts: Res<Fonts>) {
    commands
        .spawn((
            Section::Guide,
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
            BackgroundColor(Color::srgba_u8(7, 16, 18, 156)),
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
                panel.spawn((rect([0., 0., WIDTH, 4.]), BackgroundColor(GOLD)));
                cell(
                    panel,
                    [26., 9., 220., 69.],
                    (Label::Heading, fonts.label("", 38., true, IVORY)),
                );
                button(
                    panel,
                    &fonts,
                    [245., 18., 254., 52.],
                    Choice::Chapter(Chapter::Workshop),
                    "PgUp    Workshop",
                );
                button(
                    panel,
                    &fonts,
                    [509., 18., 259., 52.],
                    Choice::Chapter(Chapter::Industry),
                    "PgDn    Industry",
                );
                button(
                    panel,
                    &fonts,
                    [798., 18., 242., 52.],
                    Choice::Goal,
                    "Home    Next step",
                );
                button(
                    panel,
                    &fonts,
                    [1052., 18., 162., 52.],
                    Choice::Close,
                    "Esc    Close",
                );
                stages(panel, &fonts);
                page(panel, &fonts);
                panel.spawn((rect([0., 668., WIDTH, 80.]), BackgroundColor(DARK)));
                cell(
                    panel,
                    [26., 680., 430., 56.],
                    (Label::Pin, fonts.label("", 22., true, PALE)),
                );
                button(
                    panel,
                    &fonts,
                    [465., 681., 253., 54.],
                    Choice::Follow,
                    "T    Follow steps",
                );
                button(
                    panel,
                    &fonts,
                    [730., 681., 248., 54.],
                    Choice::Clear,
                    "Backspace    Clear",
                );
                button(
                    panel,
                    &fonts,
                    [990., 681., 224., 54.],
                    Choice::Track,
                    "Enter    Track",
                );
            });
        });
}

fn stages(panel: &mut ChildSpawnerCommands, fonts: &Fonts) {
    panel.spawn((rect([0., 84., 432., 584.]), BackgroundColor(DARK)));
    cell(
        panel,
        [30., 86., 155., 46.],
        (Label::ListHeading, fonts.label("", 20., true, GOLD)),
    );
    cell(
        panel,
        [216., 86., 202., 46.],
        fonts.label("Up / Down    Select", 20., true, PALE),
    );
    for index in 0..STEPS {
        let area = [14., 134. + index as f32 * 44., 404., 42.];
        panel
            .spawn((
                Node {
                    border: UiRect::left(Px(5.)),
                    ..rect(area)
                },
                Button,
                Choice::Select(index),
                Section::Step(index),
                FocusPolicy::Block,
                BackgroundColor(DARK),
                BorderColor(Color::NONE),
            ))
            .with_children(|row| {
                cell(
                    row,
                    [11., 0., 38., 42.],
                    fonts.label(&format!("{:02}", index + 1), 20., true, PALE),
                );
                cell(
                    row,
                    [51., 0., 278., 42.],
                    (Label::Step(index), fonts.label("", 22., true, IVORY)),
                );
                cell(
                    row,
                    [334., 0., 64., 42.],
                    (Label::Progress(index), fonts.label("", 20., true, MINT)),
                );
            });
    }
}

fn page(panel: &mut ChildSpawnerCommands, fonts: &Fonts) {
    let line = |label, size, bold, color| (label, fonts.label("", size, bold, color));
    cell(
        panel,
        [462., 91., 748., 54.],
        line(Label::Title, 35., true, IVORY),
    );
    cell(
        panel,
        [462., 148., 748., 68.],
        line(Label::Action, 24., true, IVORY),
    );
    cell(
        panel,
        [462., 219., 748., 65.],
        line(Label::Detail, 22., false, PALE),
    );
    panel
        .spawn((Section::Bill, rect([462., 296., 748., 237.])))
        .with_children(|bill| {
            for (x, w, name) in [
                (14., 276., "MATERIAL"),
                (312., 142., "AVAILABLE"),
                (466., 113., "NEED"),
                (594., 150., "STATUS"),
            ] {
                cell(bill, [x, 0., w, 36.], fonts.label(name, 20., true, GOLD));
            }
            for i in 0..COSTS {
                bill.spawn((
                    Section::Row(i),
                    rect([0., 39. + i as f32 * 50., 748., 47.]),
                    BackgroundColor(STEEL),
                ))
                .with_children(|row| {
                    row.spawn((Icon(i), rect([10., 3., 41., 41.]), ImageNode::default()));
                    cell(
                        row,
                        [63., 0., 242., 47.],
                        line(Label::Material(i), 22., true, IVORY),
                    );
                    cell(
                        row,
                        [312., 0., 145., 47.],
                        line(Label::Have(i), 22., true, IVORY),
                    );
                    cell(
                        row,
                        [466., 0., 125., 47.],
                        line(Label::Need(i), 22., true, IVORY),
                    );
                    cell(
                        row,
                        [594., 0., 150., 47.],
                        line(Label::Status(i), 21., true, MINT),
                    );
                });
            }
        });
    panel.spawn((Section::Record, rect([462., 294., 748., 235.])))
        .with_children(|record| {
            cell(record, [0., 0., 748., 34.], fonts.label("YOUR WORKSHOP", 20., true, GOLD));
            for (i, (title, value)) in [
                ("Electric plates", Label::Pressed),
                ("Stations", Label::Stations),
                ("Connections", Label::Connections),
            ].into_iter().enumerate() {
                record.spawn((rect([i as f32 * 252., 43., 242., 105.]), BackgroundColor(STEEL)))
                    .with_children(|column| {
                        cell(column, [16., 6., 210., 52.], line(value, 35., true, MINT));
                        cell(column, [16., 55., 210., 37.], fonts.label(title, 22., false, IVORY));
                    });
            }
            cell(record, [0., 162., 748., 63.], fonts.label(
                "Try powering a second machine from the same turbine. Check the supply at each machine.",
                21., false, PALE));
        });
    panel
        .spawn((
            Section::Live,
            rect([462., 302., 748., 200.]),
            BackgroundColor(STEEL),
        ))
        .with_children(|row| {
            cell(
                row,
                [18., 8., 710., 44.],
                line(Label::LiveTitle, 20., true, GOLD),
            );
            cell(
                row,
                [18., 52., 710., 76.],
                line(Label::LiveStatus, 24., true, IVORY),
            );
            cell(
                row,
                [18., 128., 710., 64.],
                line(Label::LiveFlow, 22., false, MINT),
            );
        });
    panel
        .spawn((
            Section::Empty,
            rect([462., 310., 748., 62.]),
            BackgroundColor(STEEL),
        ))
        .with_children(|row| {
            cell(
                row,
                [18., 0., 710., 62.],
                fonts.label("No materials to check for this step.", 22., false, PALE),
            )
        });
    panel.spawn((rect([462., 547., 748., 1.]), BackgroundColor(TEAL)));
    cell(
        panel,
        [462., 557., 494., 37.],
        line(Label::Target, 20., true, GOLD),
    );
    cell(
        panel,
        [462., 595., 494., 48.],
        line(Label::Location, 24., true, IVORY),
    );
    button(
        panel,
        fonts,
        [970., 577., 112., 54.],
        Choice::Prev,
        "‹    Left",
    );
    button(
        panel,
        fonts,
        [1094., 577., 116., 54.],
        Choice::Next,
        "Right    ›",
    );
}

fn enabled(guide: &Guide, choice: Choice) -> bool {
    match choice {
        Choice::Select(i) => i < guide.entries.len(),
        Choice::Prev | Choice::Next => guide
            .entries
            .get(guide.selected)
            .is_some_and(|e| e.targets.len() > 1),
        Choice::Track => guide.preview.is_some() && guide.destination().is_some(),
        Choice::Follow => guide.tour || (!guide.industry_unlocked && !guide.tutorial_off),
        Choice::Clear => guide.pin.is_some() || guide.following.is_some(),
        Choice::Chapter(Chapter::Workshop) => true,
        Choice::Chapter(Chapter::Industry) => guide.industry_unlocked,
        Choice::Goal => guide.goal < guide.entries.len(),
        Choice::Close => true,
    }
}

fn clicks(mut guide: ResMut<Guide>, buttons: Query<(&Choice, &Interaction), Changed<Interaction>>) {
    if guide.open
        && let Some((&choice, _)) = buttons
            .iter()
            .find(|(choice, i)| **i == Interaction::Pressed && enabled(&guide, **choice))
    {
        guide.click = Some(choice);
    }
}

fn paint(guide: &Guide, choice: Choice, interaction: Interaction) -> (Color, Color) {
    let selected =
        choice == Choice::Select(guide.selected) || choice == Choice::Chapter(guide.chapter);
    let edge = if selected { GOLD } else { Color::NONE };
    let fill = if !enabled(guide, choice) {
        INK
    } else if choice == Choice::Track {
        match interaction {
            Interaction::Hovered => IVORY,
            Interaction::Pressed => PALE,
            Interaction::None => GOLD,
        }
    } else if interaction == Interaction::Pressed {
        Color::srgb_u8(36, 70, 73)
    } else if selected || interaction == Interaction::Hovered {
        TEAL
    } else if matches!(choice, Choice::Select(_)) {
        DARK
    } else {
        STEEL
    };
    (fill, edge)
}

fn destination_name(target: Destination) -> String {
    match target {
        Destination::Resource(item) => item.name().into(),
        Destination::DroppedCopper => "Dropped copper".into(),
        Destination::Station(kind) => kind.name().into(),
        Destination::Unit(id) => format!("Station #{id}"),
    }
}

impl Label {
    fn value(&self, g: &Guide, page: &Entry) -> (String, Color) {
        match *self {
            Self::Heading => (
                if g.tour { "Tour guide" } else { "Field guide" }.into(),
                IVORY,
            ),
            Self::ListHeading => (if g.tour { "MACHINES" } else { "STEPS" }.into(), GOLD),
            Self::LiveTitle => (
                g.live.as_ref().map(|c| c.title.clone()).unwrap_or_default(),
                GOLD,
            ),
            Self::LiveStatus => (
                g.live
                    .as_ref()
                    .map(|c| c.status.clone())
                    .unwrap_or_default(),
                IVORY,
            ),
            Self::LiveFlow => (
                g.live.as_ref().map(|c| c.flow.clone()).unwrap_or_default(),
                MINT,
            ),
            Self::Progress(i) if g.tour => {
                let n = g.entries.get(i).map_or(0, |e| e.targets.len());
                match n {
                    0 => ("—".into(), SHORT),
                    1 => (String::new(), PALE),
                    _ => (format!("× {n}"), MINT),
                }
            }
            Self::Step(i) => (g.entries.get(i).map_or("", |e| e.title).into(), IVORY),
            Self::Progress(i) => {
                if g.entries.get(i).is_some_and(|e| e.done) {
                    ("Done".into(), MINT)
                } else if g.goal == i {
                    ("Next".into(), GOLD)
                } else {
                    (String::new(), PALE)
                }
            }
            Self::Title => (page.title.into(), IVORY),
            Self::Pressed => (
                g.record.map(|r| r.pressed.to_string()).unwrap_or_default(),
                MINT,
            ),
            Self::Stations => (
                g.record.map(|r| r.stations.to_string()).unwrap_or_default(),
                MINT,
            ),
            Self::Connections => (
                g.record
                    .map(|r| r.connections.to_string())
                    .unwrap_or_default(),
                MINT,
            ),
            Self::Action => (page.action.clone(), IVORY),
            Self::Detail => (page.detail.clone(), PALE),
            Self::Material(i) | Self::Have(i) | Self::Need(i) | Self::Status(i) => {
                let Some(cost) = page.costs.get(i) else {
                    return (String::new(), IVORY);
                };
                match self {
                    Self::Material(_) => (cost.item.name().into(), IVORY),
                    Self::Have(_) => (cost.have.to_string(), IVORY),
                    Self::Need(_) => (cost.need.to_string(), IVORY),
                    _ if cost.have >= cost.need => ("Ready".into(), MINT),
                    _ => (format!("Missing {}", cost.need - cost.have), SHORT),
                }
            }
            Self::Target => {
                let total = page.targets.len();
                let label = if g.tour { "EXAMPLE" } else { "NEAREST" };
                if total > 1 {
                    (format!("{label}    {} / {total}", g.focus + 1), GOLD)
                } else {
                    (label.into(), GOLD)
                }
            }
            Self::Location => match (&g.preview, g.destination()) {
                (Some(fix), Some(_)) => (
                    format!(
                        "{}    ·    {:.0} m    {}",
                        fix.name, fix.meters, fix.bearing
                    ),
                    IVORY,
                ),
                (None, Some(target)) => (
                    format!("{}    ·    Not found", destination_name(target)),
                    PALE,
                ),
                _ => ("No destination for this step".into(), PALE),
            },
            Self::Pin if g.following.is_some() => ("Following workshop steps".into(), MINT),
            Self::Pin => match g.pin {
                Some(pin) => {
                    let name = g
                        .route
                        .as_ref()
                        .map_or_else(|| destination_name(pin), |fix| fix.name.clone());
                    (format!("Tracking    {name}"), MINT)
                }
                None => ("Track a destination to show the compass.".into(), PALE),
            },
            Self::Button(choice, name) => {
                let name = if choice == Choice::Follow && g.tour {
                    "T    Next machine"
                } else if choice == Choice::Goal && g.tour {
                    "Home    First stop"
                } else if choice == Choice::Chapter(Chapter::Industry) && !g.industry_unlocked {
                    "After double copper"
                } else if choice == Choice::Follow && g.tutorial_off {
                    "Tutorial off"
                } else {
                    name
                };
                let color = if !enabled(g, choice) {
                    Color::srgb_u8(143, 162, 157)
                } else if choice == Choice::Track {
                    DARK
                } else {
                    IVORY
                };
                (name.into(), color)
            }
        }
    }
}

// The field model samples the world twice a second while open. Avoid label
// allocation and text shaping when the new sample matches the visible one.
#[derive(Default)]
struct Cache {
    record: Option<WorkshopRecord>,
    live: Option<tour::Card>,
    selection: Option<(usize, usize, usize, Option<Destination>)>,
    entries: Vec<Entry>,
    preview: Option<Fix>,
    route: Option<Fix>,
    icons: HashMap<Item, Handle<Image>>,
}

impl Cache {
    fn changed(&mut self, g: &Guide) -> bool {
        if !g.open {
            return self.selection.take().is_some();
        }
        let state = Some((g.selected, g.goal, g.focus, g.pin));
        if state == self.selection
            && g.record == self.record
            && g.live == self.live
            && g.entries == self.entries
            && g.preview == self.preview
            && g.route == self.route
        {
            return false;
        }
        self.selection = state;
        self.record = g.record;
        self.live.clone_from(&g.live);
        self.entries.clone_from(&g.entries);
        self.preview.clone_from(&g.preview);
        self.route.clone_from(&g.route);
        true
    }
}

fn refresh(
    guide: Res<Guide>,
    mut nodes: Query<(&Section, &mut Node)>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
    mut buttons: Query<(
        &Choice,
        Ref<Interaction>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut icons: Query<(&Icon, &mut ImageNode)>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut cache: Local<Cache>,
) {
    let changed = cache.changed(&guide);
    if guide.open {
        for (&choice, i, mut bg, mut border) in &mut buttons {
            if changed || i.is_changed() {
                let (fill, edge) = paint(&guide, choice, *i);
                if bg.0 != fill {
                    bg.0 = fill;
                }
                if border.0 != edge {
                    border.0 = edge;
                }
            }
        }
    }
    if !changed {
        return;
    }
    let page = guide.entries.get(guide.selected).filter(|_| guide.open);
    let count = page.map_or(0, |e| e.costs.len());
    let record = guide.record.is_some() && guide.selected + 1 == guide.entries.len();
    for (section, mut node) in &mut nodes {
        let visible = match section {
            Section::Guide => page.is_some(),
            Section::Bill => count != 0,
            Section::Step(i) => *i < guide.entries.len(),
            Section::Record => record,
            Section::Live => guide.live.is_some(),
            Section::Empty => count == 0 && !record && guide.live.is_none(),
            Section::Row(i) => *i < count,
        };
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    let Some(page) = page else { return };
    for (label, mut text, mut tint) in &mut labels {
        let (value, color) = label.value(&guide, page);
        if text.0 != value {
            text.0 = value;
        }
        if tint.0 != color {
            tint.0 = color;
        }
    }
    if let Some(images) = images.as_mut() {
        for (icon, mut image) in &mut icons {
            if let Some(cost) = page.costs.get(icon.0) {
                let handle = cache
                    .icons
                    .entry(cost.item)
                    .or_insert_with(|| images.add(solfall::pictograms::icon(cost.item)));
                if image.image != *handle {
                    image.image = handle.clone();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Guide {
        let mut g = Guide {
            open: true,
            ..default()
        };
        g.rebuild(&Field::default());
        g
    }

    #[test]
    fn all_stages_and_four_supplies_fit_the_hud_scale_steps() {
        let g = book();
        assert_eq!(g.entries.len(), STEPS);
        let font = swash::FontRef::from_index(crate::FONT_BOLD, 0).unwrap();
        let map = font.charmap();
        let metrics = font.glyph_metrics(&[]).scale(22.);
        let width = |text: &str| {
            text.chars()
                .map(|c| metrics.advance_width(map.map(c)))
                .sum::<f32>()
        };
        let late = industry::entries(&Default::default());
        assert_eq!(late.len(), STEPS);
        for e in g.entries.iter().chain(late.iter()) {
            assert!(width(e.title) <= 278., "{}", e.title);
            assert!(e.costs.len() <= COSTS);
            for cost in &e.costs {
                assert!(width(cost.item.name()) <= 242.);
            }
        }
        for (w, h, scale) in [
            (800., 500., 0.6),
            (1120., 630., 0.8),
            (1280., 720., 0.8),
            (1600., 900., 1.),
            (1920., 1080., 1.2),
            (3840., 2160., 2.),
        ] {
            assert!(WIDTH * scale <= w && HEIGHT * scale <= h);
        }
    }

    #[test]
    fn demo_record_appears_after_pressing_and_updates_while_reading() {
        let mut field = Field::new_shift(true);
        let f = &mut field.works.factory;
        f.progress.copper_trial = true;
        f.progress.studies.extend(f.studies());
        let mut guide = Guide {
            open: true,
            industry_unlocked: true,
            ..default()
        };
        guide.choose(Choice::Goal);
        guide.rebuild(&field);
        assert_eq!(guide.selected, 4);
        assert!(guide.record.is_none());

        field.works.factory.progress.electric_plates = 1;
        guide.rebuild(&field);
        let mut cache = Cache::default();
        assert!(cache.changed(&guide));
        assert!(!cache.changed(&guide));
        let page = &guide.entries[guide.selected];
        assert_eq!(Label::Pressed.value(&guide, page).0, "1");
        assert_eq!(Label::Stations.value(&guide, page).0, "0");
        assert_eq!(Label::Connections.value(&guide, page).0, "0");
        field.works.factory.progress.electric_plates = 2;
        guide.rebuild(&field);
        assert!(cache.changed(&guide));
        let page = &guide.entries[guide.selected];
        assert_eq!(Label::Pressed.value(&guide, page).0, "2");
        guide.choose(Choice::Chapter(Chapter::Workshop));
        guide.rebuild(&field);
        assert!(guide.record.is_none());
    }

    #[test]
    fn stock_changes_refresh_the_balance_and_target_without_reopening() {
        let mut g = book();
        let mut cache = Cache::default();
        assert!(cache.changed(&g));
        assert!(!cache.changed(&g));
        let page = &mut g.entries[0];
        page.costs = vec![Cost {
            item: Item::Wood,
            have: 1,
            need: 4,
        }];
        assert_eq!(
            Label::Status(0).value(&g, &g.entries[0]),
            ("Missing 3".into(), SHORT)
        );
        g.entries[0].costs[0].have = 4;
        assert!(cache.changed(&g));
        assert_eq!(
            Label::Status(0).value(&g, &g.entries[0]),
            ("Ready".into(), MINT)
        );
        assert!(!enabled(&g, Choice::Track));
        g.preview = Some(Fix {
            name: "Fallen branch".into(),
            position: Vec3::ZERO,
            meters: 4.2,
            turn: 0.,
            bearing: "NE",
            pitch: 0.,
            target: Target::Resource(4),
        });
        assert!(cache.changed(&g));
        assert!(enabled(&g, Choice::Track));
        let (label, _) = Label::Location.value(&g, &g.entries[0]);
        assert!(label.contains("Fallen branch") && label.contains("4 m") && label.contains("NE"));
        g.close();
        assert!(cache.changed(&g));
        assert!(!cache.changed(&g));
    }

    #[test]
    fn mouse_press_fires_once_and_selection_survives_hover() {
        let mut app = App::new();
        app.init_resource::<Fonts>().insert_resource(book());
        install(&mut app);
        app.update();
        let button = |world: &mut World, choice| {
            world
                .query::<(Entity, &Choice)>()
                .iter(world)
                .find(|(_, c)| **c == choice)
                .unwrap()
                .0
        };
        let select = button(app.world_mut(), Choice::Select(1));
        let track = button(app.world_mut(), Choice::Track);
        *app.world_mut().get_mut::<Interaction>(track).unwrap() = Interaction::Pressed;
        app.update();
        assert_eq!(app.world().resource::<Guide>().click, None);
        *app.world_mut().get_mut::<Interaction>(select).unwrap() = Interaction::Pressed;
        app.update();
        {
            let mut guide = app.world_mut().resource_mut::<Guide>();
            let choice = guide.click.take().unwrap();
            assert_eq!(choice, Choice::Select(1));
            guide.choose(choice);
        }
        app.update();
        assert_eq!(app.world().resource::<Guide>().click, None);
        let other = button(app.world_mut(), Choice::Select(2));
        *app.world_mut().get_mut::<Interaction>(select).unwrap() = Interaction::None;
        *app.world_mut().get_mut::<Interaction>(other).unwrap() = Interaction::Hovered;
        app.update();
        assert_eq!(app.world().get::<BorderColor>(select).unwrap().0, GOLD);
        assert_eq!(
            app.world().get::<BorderColor>(other).unwrap().0,
            Color::NONE
        );
        app.world_mut().resource_mut::<Guide>().close();
        *app.world_mut().get_mut::<Interaction>(other).unwrap() = Interaction::Pressed;
        app.update();
        let world = app.world_mut();
        assert!(world.resource::<Guide>().click.is_none());
        assert!(
            world
                .query::<(&Section, &Node)>()
                .iter(world)
                .any(|(part, n)| matches!(part, Section::Guide) && n.display == Display::None)
        );
    }
}
