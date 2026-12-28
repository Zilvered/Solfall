//! The station controls use the same focus, drag targets and art as the pack.
use super::*;
use solfall_sim::{LinkKind, StationKind, StationState};

#[derive(Component)]
pub(super) enum Section {
    Station,
    Icon(StationKind),
    RecipeChoice(bool),
    Output(bool),
    ItemDetail,
    Supplies,
    Row(usize),
    Batch,
    Research(bool),
    Storage(bool),
    MoreStock,
    PackOnly,
    Progress,
    Wear(Place),
}

#[derive(Clone, Copy)]
pub(super) enum Readout {
    Number,
    Title,
    Recipe,
    Bill,
    Port(Action),
    PortAction(Action),
    Status,
    Supply,
    Rate,
    Pause,
    Heading,
    Instructions,
    Material(usize),
    Counts(usize),
    Page,
    Return,
    Details,
}

pub(super) fn instructions(kind: StationKind) -> &'static str {
    match kind {
        StationKind::Boiler => {
            "Add water by the litre   /   Click a fuel to add one   /   Right-click to take back spare fuel"
        }
        StationKind::Crate => {
            "Drag a stack here to store it   /   Click a stored item to take one   /   Store matching fills existing stacks"
        }
        StationKind::ResearchBench => {
            "Research   View studies or return samples    /    Order   Check deliveries and take a reading"
        }
        _ => {
            "Click an input to add one   /   Shift-click to fill   /   Right-click output for one or click to collect all"
        }
    }
}

// The adjacent materials list keeps the full study names. Short well labels
// leave enough room for the count at the smallest supported UI scale.
fn port_stock(item: Item, count: u32) -> String {
    let label = match item {
        Item::RedSample => "Red sample",
        Item::GreenSample => "Green sample",
        _ => item.name(),
    };
    format!("{label} × {count}")
}

impl Readout {
    pub(super) fn text(self, f: &Field) -> (String, Color) {
        use Readout::*;
        use StationKind::*;
        let p = &f.pack;
        let Some(m) = &p.machine else {
            return (String::new(), MUTED);
        };
        let s = &f.works.factory.stations[&m.id];
        let bag = &f.works.factory.inventory;
        match self {
            Number => (format!("1    STATION  #{}", m.id), GOLD),
            Title => (m.kind.name().into(), CREAM),
            Recipe => match m.recipe {
                Some(r) if m.next_recipe.is_some() => (format!("{}    >", r.name()), GOLD),
                Some(r) => (r.name().into(), CREAM),
                None => (
                    match m.kind {
                        Boiler => "Steam production",
                        ResearchBench => s.study.map_or("Research", |study| study.name()),
                        _ => "Stored goods",
                    }
                    .into(),
                    CREAM,
                ),
            },
            Bill => match m.recipe {
                Some(r) if r.inputs().len() > 2 => {
                    let (out, n) = r.output();
                    (
                        format!("{} ingredients  →  {n} {}", r.inputs().len(), out.name()),
                        CREAM,
                    )
                }
                Some(r) => {
                    let mut inputs = r.inputs().iter().map(|(k, n)| format!("{n} {}", k.name()));
                    let mut line = inputs.next().unwrap_or_default();
                    for input in inputs {
                        line.push_str(&format!(" + {input}"));
                    }
                    let (out, n) = r.output();
                    (format!("{line}  →  {n} {}", out.name()), CREAM)
                }
                None if m.kind == Boiler => (
                    format!(
                        "{:.2} / 4 L    ·    {:.2} steam sent",
                        s.water_litres(),
                        s.steam_units()
                    ),
                    CREAM,
                ),
                None if m.kind == ResearchBench => (
                    format!(
                        "Studies complete   {} / {}",
                        f.works.factory.progress.studies.len(),
                        solfall_sim::Study::ALL.len()
                    ),
                    CREAM,
                ),
                None => (
                    format!(
                        "Items   {}    ·    Types   {}",
                        m.output_total,
                        m.slots.len()
                    ),
                    CREAM,
                ),
            },
            Port(Action::Collect) => (
                m.output
                    .map_or_else(|| "Empty".into(), |k| port_stock(k, m.output_count)),
                CREAM,
            ),
            Port(action) => {
                let title = match p.input_item(action) {
                    Some(Item::Water) => format!("Water   {:.2} L", s.water_litres()),
                    Some(k) if m.kind == Crate => k.name().to_owned(),
                    Some(k) => port_stock(k, s.input.get(k)),
                    None => "From pack".into(),
                };
                (title, CREAM)
            }
            PortAction(Action::Collect) => (
                format!("Collect all   ({})", m.output_total),
                if m.output_total > 0 { GOLD } else { MUTED },
            ),
            PortAction(action) => {
                let Some(item) = p.input_item(action) else {
                    return ("Drag a stack here".into(), MUTED);
                };
                if s.space(item) == 0 {
                    return ("Full".into(), MUTED);
                }
                if bag.get(item) > 0 && f.spendable(item) == 0 {
                    return ("Locked in pack".into(), GOLD);
                }
                let label = match (m.kind, action) {
                    (Crate, _) => "Store item",
                    (Boiler, Action::Load) => "Add 1 litre",
                    (Boiler, _) => "Add fuel",
                    _ => "Add one",
                };
                (label.into(), if bag.get(item) > 0 { GOLD } else { MUTED })
            }
            Status
                if m.kind == Crate
                    && [Item::Coil, Item::RawCopper, Item::RawIron]
                        .iter()
                        .any(|&item| s.output.get(item) > 0) =>
            {
                ("Manual pickup can void belt delivery credit".into(), GOLD)
            }
            Status if m.kind == ResearchBench && s.study.is_none() && !m.paused => {
                let progress = &f.works.factory.progress;
                let caption = if progress.complete {
                    "First Shift complete".into()
                } else if progress.order_active {
                    format!(
                        "Instrument coils   {}/{}",
                        progress.coils,
                        solfall_sim::ORDER_SIZE
                    )
                } else if crate::shift::workshop::order_ready(&f.works.factory) {
                    "Open Order to begin deliveries".into()
                } else {
                    "Choose a study in Research".into()
                };
                (caption, TEAL)
            }
            Status => match m.state {
                StationState::Running if m.recipe.is_some() => (
                    format!(
                        "Running   {:.0}%   ·   {} s at rated speed",
                        m.progress * 100.,
                        m.remaining_secs
                    ),
                    TEAL,
                ),
                StationState::Paused if m.recipe.is_some() && m.progress > 0. => (
                    format!(
                        "Paused {:.0}%   ·   Resume or cancel batch",
                        m.progress * 100.
                    ),
                    GOLD,
                ),
                StationState::Paused => ("Paused   ·   Resume to continue".into(), GOLD),
                StationState::NeedsInput if m.output_total > 0 => (
                    format!("Output ready   ·   {} in tray", m.output_total),
                    TEAL,
                ),
                StationState::NeedsInput
                    if m.recipe == Some(solfall_sim::Recipe::Copper)
                        && bag.get(Item::RawCopper) == 1
                        && crate::shift::guide::batch_target(
                            &f.works.factory,
                            s,
                            solfall_sim::Recipe::Copper,
                        ) == Some(0) =>
                {
                    ("1 ore left for the crusher".into(), TEAL)
                }
                StationState::NeedsInput => {
                    if let Some(&(item, cost)) = m
                        .recipe
                        .and_then(|r| r.inputs().iter().find(|&&(i, n)| s.input.get(i) < n))
                    {
                        let need = cost - s.input.get(item);
                        if f.spendable(item) >= need {
                            return (format!("Add {need} {}", item.name()), GOLD);
                        }
                        if bag.get(item) >= need {
                            return (format!("Unlock {} with L", item.name()), GOLD);
                        }
                    }
                    (m.status.clone(), BAD)
                }
                StationState::NeedsService if m.kind == Hearth && f.fuel_locked() => {
                    ("Unlock fuel in your pack with L".into(), GOLD)
                }
                StationState::NeedsService if m.kind == Hearth => {
                    ("Add fuel   ·   Coal, charcoal or wood".into(), GOLD)
                }
                StationState::OutputFull if m.kind != Crate => {
                    ("Output full   ·   Collect to continue".into(), BAD)
                }
                StationState::Ready | StationState::Running => (m.status.clone(), TEAL),
                _ => (m.status.clone(), BAD),
            },
            Supply => match (&m.warning, m.supply) {
                (Some(reason), _) => (reason.clone(), BAD),
                _ if m.kind == Hearth => {
                    let mut heat = s.smelts_left();
                    for item in solfall_sim::FUELS {
                        // The charcoal recipe keeps one wood as the ingredient.
                        let keep =
                            item == Item::Wood && m.recipe == Some(solfall_sim::Recipe::Charcoal);
                        heat += s.input.get(item).saturating_sub(u32::from(keep)) * item.smelts();
                    }
                    match heat {
                        0 => ("No fuel".into(), GOLD),
                        1 => ("Fuel for 1 smelt".into(), TEAL),
                        _ => (format!("Fuel for {heat} smelts"), TEAL),
                    }
                }
                (None, Some(id)) if m.kind.can_receive(LinkKind::Power) => {
                    (format!("LV   /   Turbine #{id}"), TEAL)
                }
                (None, Some(id)) => (format!("Steam   /   Boiler #{id}"), TEAL),
                _ => (
                    match m.kind {
                        Boiler => format!("{:.2} coal equivalent", s.fuel_coal()),
                        ResearchBench => "Sample storage".into(),
                        Crate => "Belt storage".into(),
                        _ => "Self-powered".into(),
                    },
                    TEAL,
                ),
            },
            Rate if m.kind == Boiler => (format!("Heat   {:.0}%", m.progress * 100.), MUTED),
            Rate if m.kind == Crate => (format!("{} per item", solfall_sim::CRATE_CAPACITY), MUTED),
            Rate if m.kind == ResearchBench => (format!("{} per type", solfall_sim::BUFFER), MUTED),
            Rate => (format!("Rated   {} items / min", m.rated_per_min), MUTED),
            Pause => (if m.paused { "Resume" } else { "Pause" }.into(), CREAM),
            Heading => (
                match m.kind {
                    ResearchBench => "SAMPLES",
                    Crate => "IN STORAGE",
                    _ => "MATERIALS",
                }
                .into(),
                GOLD,
            ),
            Instructions => (
                match m.kind {
                    Crate => "Click to take one   ·   Drag to store",
                    ResearchBench => "Click to load samples",
                    Boiler => "Click to add water or fuel",
                    _ => "Click to add   ·   Right-click to take",
                }
                .into(),
                MUTED,
            ),
            Material(i) => match p.supply(i) {
                Some(slot) if slot.fuel => (format!("{}    /    Fuel", slot.item.name()), GOLD),
                Some(slot) => {
                    let name = slot.item.name();
                    match m.recipe.and_then(|r| r.inputs().get(i)) {
                        Some(&(_, n)) if n > 1 => (format!("{name}   × {n} / cycle"), CREAM),
                        _ => (name.into(), CREAM),
                    }
                }
                None => (String::new(), MUTED),
            },
            Counts(i) => {
                let Some(slot) = p.supply(i) else {
                    return (String::new(), MUTED);
                };
                let stock = bag.get(slot.item);
                let free = f.spendable(slot.item);
                let stored = if slot.item == Item::Water {
                    format!("{:.2} L", s.water_litres())
                } else {
                    slot.count.to_string()
                };
                if free < stock {
                    let label = if free == 0 {
                        format!("Locked {stock}")
                    } else {
                        format!("Free {free}/{stock}")
                    };
                    return (format!("{label}   ·   Here {stored}"), GOLD);
                }
                (
                    format!("Pack  {stock}     ·     Here  {stored}"),
                    if stock > 0 || slot.count > 0 {
                        TEAL
                    } else {
                        MUTED
                    },
                )
            }
            Page => (
                format!(
                    "{} / {}   >",
                    p.stock_page % p.stock_pages() + 1,
                    p.stock_pages()
                ),
                GOLD,
            ),
            Return if m.kind == Crate => ("Store matching".into(), GOLD),
            Return if m.kind == Boiler => ("Return fuel".into(), CREAM),
            Return if m.paused && m.progress > 0. && m.recipe.is_some() => {
                ("Cancel batch".into(), BAD)
            }
            Return => ("Return inputs".into(), CREAM),
            Details if m.kind == Hearth => ("Recipes / refit".into(), GOLD),
            Details => ("H   Details".into(), CREAM),
        }
    }
}

fn port(p: &mut ChildSpawnerCommands, fonts: &Fonts, action: Action) {
    let place = match action {
        Action::Load => Place::Input,
        Action::Supply(i) => Place::Supply(i),
        _ => Place::Output,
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
        p.spawn((
            Label::Machine(Readout::Port(action)),
            fonts.label("", 18., true, CREAM),
        ));
        icon(p, place, Px(72.));
        p.spawn((
            Label::Machine(Readout::PortAction(action)),
            fonts.label("", 20., true, GOLD),
        ));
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
                    use StationKind::{Bender, Crusher, Wiremill};
                    for &kind in StationKind::ALL.iter().filter(|&&k| Snapshot::supports(k)) {
                        let image = match kind {
                            Crusher | Wiremill | Bender => images.add(machine_icon::icon(kind)),
                            _ => Handle::default(),
                        };
                        p.spawn((
                            Section::Icon(kind),
                            Place::Machine(kind),
                            ImageNode::new(image),
                            Node {
                                width: Px(70.),
                                height: Px(70.),
                                display: Display::None,
                                ..default()
                            },
                        ));
                    }
                }
                p.spawn(col(1.)).with_children(|p| {
                    p.spawn((
                        Label::Machine(Readout::Number),
                        fonts.label("", 18., true, GOLD),
                    ));
                    p.spawn((
                        Label::Machine(Readout::Title),
                        fonts.label("", 28., true, CREAM),
                    ));
                });
            });
            p.spawn(row(7.)).with_children(|p| {
                control(p, fonts, Action::Inventory, "2    Inventory", 145., None);
                control(p, fonts, Action::Routes, "3    Routes", 119., None);
            });
        });
        port(p, fonts, Action::Load);
        p.spawn(Node {
            flex_grow: 1.,
            flex_basis: Px(0.),
            min_width: Px(0.),
            align_items: AlignItems::Center,
            ..col(9.)
        })
        .with_children(|p| {
            // A fixed recipe occupies the same row without a button or shortcut.
            let recipe_row = Node {
                width: Percent(100.),
                height: Px(40.),
                display: Display::None,
                ..center()
            };
            p.spawn((Section::RecipeChoice(true), recipe_row.clone()))
                .with_children(|p| {
                    control(
                        p,
                        fonts,
                        Action::NextRecipe,
                        "",
                        265.,
                        Some(Label::Machine(Readout::Recipe)),
                    );
                });
            p.spawn((Section::RecipeChoice(false), recipe_row))
                .with_children(|p| {
                    p.spawn((
                        Label::Machine(Readout::Recipe),
                        fonts.label("", 20., true, CREAM),
                    ));
                });
            p.spawn((
                Label::Machine(Readout::Bill),
                fonts.label("", 18., true, CREAM),
            ));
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
        for (output, action) in [(true, Action::Collect), (false, Action::Supply(1))] {
            p.spawn((Section::Output(output), Node::default()))
                .with_children(|p| port(p, fonts, action));
        }
        p.spawn(Node {
            width: Px(193.),
            ..col(9.)
        })
        .with_children(|p| {
            p.spawn((
                Label::Machine(Readout::Supply),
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

/// This column replaces recipe browsing only while the player is operating
/// a machine. Each material row is both a one-unit button and a stack target.
pub(super) fn supplies(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    p.spawn((
        Section::Supplies,
        Node {
            width: Px(338.),
            padding: UiRect::all(Px(13.)),
            border: UiRect::all(Px(2.)),
            ..col(7.)
        },
        BackgroundColor(BAY),
        BorderColor(FRAME),
    ))
    .with_children(|p| {
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..row(5.)
        })
        .with_children(|p| {
            p.spawn((
                Label::Machine(Readout::Heading),
                fonts.label("", 23., true, GOLD),
            ));
            p.spawn((Section::MoreStock, Node::default()))
                .with_children(|p| {
                    control(
                        p,
                        fonts,
                        Action::NextStock,
                        "",
                        100.,
                        Some(Label::Machine(Readout::Page)),
                    );
                });
        });
        p.spawn((
            Label::Machine(Readout::Instructions),
            fonts.label("", 18., false, MUTED),
        ));
        for i in 0..super::super::machine::ROWS {
            p.spawn((
                Section::Row(i),
                Action::Supply(i),
                Button,
                RelativeCursorPosition::default(),
                Node {
                    height: Px(58.),
                    padding: UiRect::horizontal(Px(8.)),
                    border: UiRect::all(Px(1.)),
                    ..row(10.)
                },
                BorderColor(FRAME),
                BackgroundColor(INK),
            ))
            .with_children(|p| {
                icon(p, Place::Supply(i), Px(42.));
                p.spawn(col(0.)).with_children(|p| {
                    p.spawn((
                        Label::Machine(Readout::Material(i)),
                        fonts.label("", 20., true, CREAM),
                    ));
                    p.spawn((
                        Label::Machine(Readout::Counts(i)),
                        fonts.label("", 17., false, MUTED),
                    ));
                });
            });
        }
        p.spawn(Node {
            flex_grow: 1.,
            ..default()
        });
        p.spawn((Section::Batch, Node::default()))
            .with_children(|p| {
                control(p, fonts, Action::Batch, "", 308., Some(Label::Batch));
            });
        p.spawn((Section::Research(false), row(8.)))
            .with_children(|p| {
                for (storage, action) in [(true, Action::Deposit), (false, Action::Return)] {
                    p.spawn((Section::Storage(storage), Node::default()))
                        .with_children(|p| {
                            control(
                                p,
                                fonts,
                                action,
                                "",
                                151.,
                                Some(Label::Machine(Readout::Return)),
                            );
                        });
                }
                control(
                    p,
                    fonts,
                    Action::Details,
                    "",
                    147.,
                    Some(Label::Machine(Readout::Details)),
                );
            });
        p.spawn((Section::Research(true), row(8.)))
            .with_children(|p| {
                control(p, fonts, Action::Research, "4    Research", 159., None);
                control(p, fonts, Action::Order, "5    Order", 139., None);
            });
    });
}

#[test]
fn a_supplied_hearth_does_not_ask_for_the_crushers_last_ore() {
    use crate::shift::pack::machine::Snapshot;
    use solfall_sim::{HZ, Tile};
    let mut field = Field::default();
    let f = &mut field.works.factory;
    f.inventory.add(Item::Stone, 8);
    let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
    f.inventory.add(Item::Copper, 11);
    f.inventory.add(Item::RawCopper, 2);
    f.inventory.add(Item::Coal, 1);
    f.insert(id, Item::RawCopper, 1).unwrap();
    f.insert(id, Item::Coal, 1).unwrap();
    for _ in 0..=Recipe::Copper.seconds() * HZ {
        f.tick();
    }
    field.pack.machine = Snapshot::read(f, id);
    assert!(Readout::Status.text(&field).0.contains("Output ready"));
    let f = &mut field.works.factory;
    f.collect(id).unwrap();
    field.pack.machine = Snapshot::read(f, id);
    assert_eq!(Readout::Status.text(&field).0, "1 ore left for the crusher");
    field.works.factory.progress.copper_trial = true;
    assert_eq!(Readout::Status.text(&field).0, "Add 1 Copper ore");
}

#[test]
fn hearth_controls_explain_locks_and_count_only_wood_available_as_fuel() {
    use crate::shift::pack::machine::Snapshot;
    use solfall_sim::{Recipe, Tile};
    let mut field = Field::default();
    let f = &mut field.works.factory;
    f.inventory.add(Item::Stone, 8);
    f.inventory.add(Item::RawCopper, 1);
    f.inventory.add(Item::Wood, 2);
    let id = f.place(StationKind::Hearth, Tile::default()).unwrap();
    field.pack.machine = Snapshot::read(f, id);
    field.pack.layout.reconcile(&f.inventory);
    let slot = field.pack.layout.find(Item::RawCopper).unwrap();
    field.pack.layout.toggle_lock(slot);
    assert_eq!(Readout::Status.text(&field).0, "Unlock Copper ore with L");
    assert!(Readout::Counts(0).text(&field).0.contains("Locked 1"));
    assert_eq!(
        Readout::PortAction(Action::Load).text(&field).0,
        "Locked in pack"
    );
    field.pack.layout.toggle_lock(slot);
    assert_eq!(Readout::Status.text(&field).0, "Add 1 Copper ore");

    let f = &mut field.works.factory;
    f.select(id, Recipe::Charcoal).unwrap();
    f.insert(id, Item::Wood, 1).unwrap();
    field.pack.machine = Snapshot::read(f, id);
    assert_eq!(Readout::Supply.text(&field).0, "No fuel");
    assert!(Readout::Status.text(&field).0.contains("Add fuel"));
    let f = &mut field.works.factory;
    f.insert(id, Item::Wood, 1).unwrap();
    field.pack.machine = Snapshot::read(f, id);
    assert_eq!(Readout::Supply.text(&field).0, "Fuel for 2 smelts");
}

#[test]
fn completed_research_points_to_the_order_and_keeps_well_counts_compact() {
    use solfall_sim::{Study, Tile};
    let mut field = Field::default();
    let f = &mut field.works.factory;
    for (x, kind) in [StationKind::Workbench, StationKind::ResearchBench]
        .into_iter()
        .enumerate()
    {
        for &(item, count) in kind.cost() {
            f.inventory.add(item, count);
        }
        let id = f.place(kind, Tile::new(x as i32, 0, 0)).unwrap();
        field.pack.machine = crate::shift::pack::machine::Snapshot::read(f, id);
    }
    assert_eq!(Readout::Status.text(&field).0, "Choose a study in Research");
    field.works.factory.progress.studies.extend(Study::ALL);
    assert_eq!(
        Readout::Status.text(&field).0,
        "Open Order to begin deliveries"
    );
    field.works.factory.progress.order_active = true;
    assert!(Readout::Status.text(&field).0.contains("Instrument coils"));
    assert_eq!(port_stock(Item::RedSample, 64), "Red sample × 64");
    assert_eq!(port_stock(Item::GreenSample, 64), "Green sample × 64");
}
