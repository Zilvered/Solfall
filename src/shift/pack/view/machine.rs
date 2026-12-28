//! The station controls use the same focus, drag targets and art as the pack.
use super::*;
use solfall_sim::{LinkKind, StationKind, StationState};

#[derive(Component)]
pub(super) enum Section {
    Station,
    Icon(StationKind),
    RecipeChoice(bool),
    RecipeList,
    Choice(usize),
    MoreRecipes,
    Output(bool),
    ItemDetail,
    Supplies,
    Row(usize),
    Batch,
    Research(bool),
    Order,
    Storage,
    Routes,
    PackOnly,
    Progress,
    Wear(Place),
}

#[derive(Clone, Copy)]
pub(super) enum Readout {
    Number,
    Title,
    Recipe,
    Choice(usize),
    Ingredients(usize),
    RecipeRange,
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
    Capacity,
    Return,
    Details,
}

pub(super) fn instructions(machine: &Snapshot) -> &'static str {
    match machine.kind {
        StationKind::Boiler => {
            "Add water by the litre   /   Click a fuel to add one   /   Right-click to take back spare fuel"
        }
        k if k.storage() => {
            "Drag between storage and pack   /   Right-click to split   /   Shift-click to move a stack   /   Wheel over storage to scroll"
        }
        StationKind::ResearchBench if !machine.has_order => {
            "Research   Choose a study or return samples   /   Use mechanical samples from a workbench"
        }
        StationKind::ResearchBench => {
            "Research   View studies or return samples    /    Order   Check deliveries and take a reading"
        }
        _ => {
            "Drag output to a slot   /   Shift-click for a stack   /   Right-click for one   /   Space   Pause   /   2   Inventory"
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

// Leave the full ingredient list on hover and in the supplies panel. A
// wrapped third line would push the recipe name out of the dropdown row.
fn recipe_bill(r: solfall_sim::Recipe) -> String {
    let (item, n) = r.output();
    let output = format!("{n} {}", item.name());
    if r.inputs().len() <= 2 {
        let inputs = r
            .inputs()
            .iter()
            .map(|(i, count)| format!("{count} {}", i.name()))
            .collect::<Vec<_>>()
            .join(" + ");
        let bill = format!("{inputs}  →  {output}");
        if bill.chars().count() <= 38 {
            return bill;
        }
    }
    format!("{} ingredients  →  {output}", r.inputs().len())
}

impl Readout {
    pub(super) fn text(self, f: &Field) -> (String, Color) {
        use Readout::*;
        use StationKind::*;
        let p = &f.pack;
        let Some(m) = &p.machine else {
            return (String::new(), MUTED);
        };
        if !matches!(self, Title) && m.kind.storage() != matches!(self, Page | Capacity) {
            return (String::new(), MUTED);
        }
        let Some(s) = f.works.factory.stations.get(&m.id) else {
            return (String::new(), MUTED);
        };
        let bag = &f.works.factory.inventory;
        match self {
            Number => (format!("1    STATION  #{}", m.id), GOLD),
            Title => (m.kind.name().into(), CREAM),
            Recipe => match m.recipe {
                Some(r) => (
                    format!(
                        "{}    {}",
                        r.name(),
                        if p.recipe_start.is_some() {
                            "↑"
                        } else {
                            "↓"
                        }
                    ),
                    GOLD,
                ),
                None => (
                    match m.kind {
                        Boiler => "Steam production",
                        ResearchBench => s.study.map_or("Research", |study| study.name()),
                        _ => "",
                    }
                    .into(),
                    CREAM,
                ),
            },
            Choice(i) => {
                let Some(r) = p.listed_recipe(i) else {
                    return (String::new(), MUTED);
                };
                let current = m.recipe == Some(r);
                let tag = if current { "    ·    Current" } else { "" };
                (
                    format!("{}   {}{tag}", i + 1, r.name()),
                    if current { GOLD } else { CREAM },
                )
            }
            Ingredients(i) => {
                let Some(r) = p.listed_recipe(i) else {
                    return (String::new(), MUTED);
                };
                if let Some(study) = r.unlock()
                    && !f.works.factory.progress.researched(study)
                {
                    return (format!("Requires {}", study.name()), BAD);
                }
                (recipe_bill(r), MUTED)
            }
            RecipeRange => {
                let start = p.recipe_start.unwrap_or(0);
                let end = (start + super::super::machine::RECIPES).min(p.recipe_count());
                (
                    format!("{}–{end} of {}   ·   Scroll", start + 1, p.recipe_count()),
                    TEAL,
                )
            }
            Bill => match m.recipe {
                Some(r) => (recipe_bill(r), CREAM),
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
                        f.works.factory.studies().len()
                    ),
                    CREAM,
                ),
                None => (String::new(), CREAM),
            },
            Port(Action::Output) => (
                m.output
                    .map_or_else(|| "Empty".into(), |k| port_stock(k, p.available_output())),
                CREAM,
            ),
            Port(action) => {
                let title = match p.input_item(action) {
                    Some(Item::Water) => format!("Water   {:.2} L", s.water_litres()),
                    Some(k) => port_stock(k, s.input.get(k)),
                    None => "From pack".into(),
                };
                (title, CREAM)
            }
            PortAction(Action::Output) if p.output_held() => ("Choose a slot".into(), GOLD),
            PortAction(Action::Output) if m.output_count == 0 => ("Output".into(), MUTED),
            PortAction(Action::Output) => ("Pick up".into(), TEAL),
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
                    (Boiler, Action::Load) => "Add 1 litre",
                    (Boiler, _) => "Add fuel",
                    _ => "Add one",
                };
                (label.into(), if bag.get(item) > 0 { GOLD } else { MUTED })
            }
            Status if m.kind == ResearchBench && s.study.is_none() && !m.paused => {
                let progress = &f.works.factory.progress;
                let caption =
                    if !m.has_order && progress.studies.len() == f.works.factory.studies().len() {
                        solfall_console::research::plate_goal(&f.works.factory).into()
                    } else if progress.complete {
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
                StationState::Warming | StationState::WaitingTurn => (m.status.clone(), GOLD),
                StationState::NeedsService if m.warning.is_some() => {
                    let service = if m.kind.can_receive(LinkKind::Power) {
                        "LV power"
                    } else {
                        "steam"
                    };
                    (format!("No {service}"), BAD)
                }
                StationState::NeedsService if m.kind == Hearth && f.fuel_locked() => {
                    ("Unlock fuel in your pack with L".into(), GOLD)
                }
                StationState::NeedsService if m.kind == Hearth => {
                    ("Add fuel   ·   Coal, charcoal or wood".into(), GOLD)
                }
                StationState::OutputFull => {
                    ("Output full   ·   Move a stack to your pack".into(), BAD)
                }
                StationState::Ready | StationState::Running => (m.status.clone(), TEAL),
                _ => (m.status.clone(), BAD),
            },
            Supply => match (&m.warning, m.supply) {
                (Some(reason), _) if m.state == StationState::Warming => (reason.clone(), GOLD),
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
                        _ => "Self-powered".into(),
                    },
                    TEAL,
                ),
            },
            Rate if m.kind == Boiler => (format!("Heat   {:.0}%", m.progress * 100.), MUTED),
            Rate if m.kind == ResearchBench => (format!("{} per type", solfall_sim::BUFFER), MUTED),
            Rate => (format!("Rated   {} items / min", m.rated_per_min), MUTED),
            Pause => (if m.paused { "Resume" } else { "Pause" }.into(), CREAM),
            Heading => (
                match m.kind {
                    ResearchBench => "SAMPLES",
                    _ => "MATERIALS",
                }
                .into(),
                GOLD,
            ),
            Instructions => (
                match m.kind {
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
            Page if p.stock_pages() > 1 => (
                format!(
                    "Scroll   ·   Page {} / {}",
                    p.stock_page % p.stock_pages() + 1,
                    p.stock_pages()
                ),
                GOLD,
            ),
            Page => (String::new(), MUTED),
            Capacity => {
                if m.kind == IndustrialCrate
                    && [Item::Coil, Item::RawCopper, Item::RawIron]
                        .iter()
                        .any(|&item| s.output.get(item) > 0)
                {
                    return ("Manual pickup can void belt delivery credit".into(), GOLD);
                }
                if let Some(g) = p.grab
                    && matches!(g.source, Source::Pack(_))
                {
                    let free = s.space(g.item);
                    return (
                        format!("{}   ·   {free} spaces left", g.item.name()),
                        if free > 0 { TEAL } else { BAD },
                    );
                }
                (
                    format!(
                        "{} stored   ·   Up to {} per item   ·   Drag to rearrange",
                        m.output_total,
                        solfall_sim::CRATE_CAPACITY
                    ),
                    MUTED,
                )
            }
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

pub(super) fn storage(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    p.spawn((
        Section::Storage,
        Node {
            display: Display::None,
            height: Px(210.),
            padding: UiRect::bottom(Px(10.)),
            border: UiRect::bottom(Px(2.)),
            ..col(8.)
        },
        BorderColor(FRAME),
    ))
    .with_children(|p| {
        p.spawn(Node {
            height: Px(42.),
            ..row(18.)
        })
        .with_children(|p| {
            p.spawn((
                Label::Machine(Readout::Title),
                fonts.label("", 30., true, GOLD),
            ));
            p.spawn((
                Label::Machine(Readout::Capacity),
                fonts.label("", 18., false, MUTED),
            ));
            p.spawn(Node {
                flex_grow: 1.,
                ..default()
            });
            p.spawn((
                Label::Machine(Readout::Page),
                fonts.label("", 18., true, TEAL),
            ));
            p.spawn((Section::Routes, Node::default()))
                .with_children(|p| {
                    control(p, fonts, Action::Routes, "Routes", 119., None);
                });
        });
        p.spawn(Node {
            display: Display::Grid,
            flex_grow: 1.,
            min_height: Px(0.),
            flex_basis: Px(0.),
            column_gap: Px(6.),
            row_gap: Px(6.),
            grid_template_columns: RepeatedGridTrack::flex(10, 1.),
            grid_template_rows: RepeatedGridTrack::flex(2, 1.),
            ..default()
        })
        .with_children(|p| {
            for i in 0..super::super::machine::STORAGE_SLOTS {
                slot(p, fonts, Place::Supply(i));
            }
        });
    });
}

fn recipes(p: &mut ChildSpawnerCommands, fonts: &Fonts) {
    p.spawn((
        Section::RecipeList,
        GlobalZIndex(92),
        FocusPolicy::Block,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: Px(44.),
            width: Percent(100.),
            min_width: Px(445.),
            max_width: Px(560.),
            padding: UiRect::all(Px(6.)),
            border: UiRect::all(Px(2.)),
            ..col(4.)
        },
        BackgroundColor(INK),
        BorderColor(GOLD),
    ))
    .with_children(|p| {
        for i in 0..super::super::machine::RECIPES {
            p.spawn((
                Section::Choice(i),
                Action::ChooseRecipe(i),
                Button,
                RelativeCursorPosition::default(),
                Node {
                    height: Px(55.),
                    border: UiRect::all(Px(1.)),
                    padding: UiRect::horizontal(Px(10.)),
                    overflow: Overflow::clip(),
                    ..row(10.)
                },
                BackgroundColor(BAY),
                BorderColor(FRAME),
            ))
            .with_children(|p| {
                icon(p, Place::Choice(i), Px(42.));
                p.spawn((col(0.), FocusPolicy::Pass)).with_children(|p| {
                    p.spawn((
                        Label::Machine(Readout::Choice(i)),
                        fonts.label("", 20., true, CREAM),
                        FocusPolicy::Pass,
                    ));
                    p.spawn((
                        Label::Machine(Readout::Ingredients(i)),
                        fonts.label("", 16., false, MUTED),
                        FocusPolicy::Pass,
                    ));
                });
            });
        }
        p.spawn((
            Section::MoreRecipes,
            Node {
                column_gap: Px(18.),
                ..center()
            },
        ))
        .with_children(|p| {
            control(p, fonts, Action::ScrollRecipes(-1), "↑", 60., None);
            p.spawn((
                Label::Machine(Readout::RecipeRange),
                fonts.label("", 20., true, TEAL),
            ));
            control(p, fonts, Action::ScrollRecipes(1), "↓", 60., None);
        });
    });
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
                p.spawn((Section::Routes, Node::default()))
                    .with_children(|p| {
                        control(p, fonts, Action::Routes, "3    Routes", 119., None);
                    });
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
            // Utility stations have a title in place of the list.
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
                        Action::RecipeMenu,
                        "",
                        265.,
                        Some(Label::Machine(Readout::Recipe)),
                    );
                    recipes(p, fonts);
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
        for (output, action) in [(true, Action::Output), (false, Action::Supply(1))] {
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
                fonts.label("", 18., true, TEAL),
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
            padding: UiRect::axes(Px(13.), Px(8.)),
            border: UiRect::all(Px(2.)),
            ..col(5.)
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
                    height: Px(54.),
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
                control(
                    p,
                    fonts,
                    Action::Return,
                    "",
                    151.,
                    Some(Label::Machine(Readout::Return)),
                );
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
                p.spawn((Section::Order, row(0.))).with_children(|p| {
                    control(p, fonts, Action::Order, "5    Order", 139., None);
                });
            });
    });
}

#[test]
fn every_dropdown_bill_has_a_single_short_line_with_the_actual_output() {
    for kind in StationKind::ALL {
        for &r in kind.recipes() {
            let line = recipe_bill(r);
            let (out, n) = r.output();
            assert!(line.chars().count() <= 38, "{line}");
            assert!(line.ends_with(&format!("→  {n} {}", out.name())), "{line}");
        }
    }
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

#[cfg(test)]
fn research_field(factory: Factory) -> Field {
    use solfall_sim::Tile;
    let mut field = Field::default();
    field.works.factory = factory;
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
    field
}

#[test]
fn demo_station_has_one_well_and_guides_the_player_to_the_electric_plate() {
    let mut field = research_field(Factory::first_plate_demo());
    let bench = field.pack.machine.as_ref().unwrap();
    assert!(!bench.has_order);
    assert!(!instructions(bench).contains("Order"));
    assert_eq!(bench.slots.len(), 1);
    assert_eq!(bench.slots[0].item, Item::RedSample);
    let f = &mut field.works.factory;
    f.progress.studies.extend(f.studies());
    assert!(Readout::Bill.text(&field).0.contains("4 / 4"));
    assert!(Readout::Status.text(&field).0.contains("LV bender"));
    field.works.factory.progress.electric_plates = 1;
    assert_eq!(
        Readout::Status.text(&field).0,
        "First electric plate complete"
    );
}

#[test]
fn completed_research_points_to_the_order_and_keeps_well_counts_compact() {
    use solfall_sim::Study;
    let mut field = research_field(Factory::default());
    assert!(field.pack.machine.as_ref().unwrap().has_order);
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
