//! Targeted production equipment. The workshop retains specialist and tool prompts.
use super::*;
use solfall_sim::{Factory, Id, Inventory, LinkKind, Station, StationKind as Kind, StationState};

#[derive(Component)]
pub(in crate::shift) enum Part {
    Card,
    Panel,
    Rate,
    Fill,
    Line,
    Move,
}

#[derive(Component)]
pub(in crate::shift) enum Caption {
    Name,
    State,
    Job,
    Rate,
    Progress,
    Input,
    Output,
    Switch,
    Batch,
}

fn target(f: &Field) -> Option<&Station> {
    let Target::Station(id) = f.target else {
        return None;
    };
    if f.building() || f.build.instructions().is_some() {
        return None;
    }
    let s = f.works.factory.stations.get(&id)?;
    (s.recipe.is_some() || matches!(s.kind, Kind::Boiler | Kind::Drill)).then_some(s)
}

pub(super) fn handles(f: &Field) -> bool {
    target(f).is_some()
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    parent
        .spawn((
            Part::Card,
            Node {
                position_type: PositionType::Absolute,
                bottom: Px(134.),
                width: Percent(100.),
                justify_content: JustifyContent::Center,
                display: Display::None,
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Part::Panel,
                Node {
                    width: Px(790.),
                    height: Px(155.),
                    border: UiRect::all(Px(2.)),
                    ..default()
                },
                BorderColor(FRAME),
                BackgroundColor(INK.with_alpha(0.94)),
                BorderRadius::all(Px(10.)),
            ))
            .with_children(|p| {
                let end = |node: Node| Node {
                    justify_content: JustifyContent::End,
                    ..node
                };
                for (caption, node, size) in [
                    (Caption::Name, at(17., 4., 290., 36.), 26.),
                    (Caption::State, end(at(310., 4., 459., 36.)), 22.),
                    (Caption::Job, at(17., 41., 288., 32.), 22.),
                    (Caption::Progress, end(at(701., 41., 68., 32.)), 22.),
                    (Caption::Input, at(17., 73., 370., 28.), 19.),
                    (Caption::Output, end(at(390., 73., 379., 28.)), 19.),
                    (Caption::Batch, at(17., 146., 752., 28.), 19.),
                ] {
                    p.spawn(node)
                        .with_child((caption, fonts.label("", size, true, CREAM)));
                }
                p.spawn(at(307., 41., 392., 32.)).with_children(|meter| {
                    meter.spawn((
                        Part::Rate,
                        Caption::Rate,
                        Node {
                            width: Px(144.),
                            ..default()
                        },
                        fonts.label("", 20., true, MUTED),
                    ));
                    meter
                        .spawn((
                            Node {
                                flex_grow: 1.,
                                height: Px(18.),
                                ..default()
                            },
                            BackgroundColor(FRAME),
                            BorderRadius::all(Px(5.)),
                        ))
                        .with_child((
                            Part::Fill,
                            Node {
                                height: Percent(100.),
                                ..default()
                            },
                            BackgroundColor(GOLD),
                            BorderRadius::all(Px(5.)),
                        ));
                });
                p.spawn((at(17., 104., 752., 2.), BackgroundColor(FRAME)));
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    ..at(17., 111., 752., 35.)
                })
                .with_children(|keys| shortcuts(keys, fonts));
            });
        });
}

fn shortcuts(parent: &mut ChildSpawnerCommands, fonts: &Fonts) {
    for (key, action, visibility) in [
        ("I", "Open machine   /   Right-click", None),
        ("P", "Pause", None),
        ("X", "Line", Some(Part::Line)),
        ("T", "Copy", None),
        ("M", "Move", Some(Part::Move)),
        ("K", "Remove", None),
    ] {
        let mut group = parent.spawn(Node {
            align_items: AlignItems::Center,
            column_gap: Px(4.),
            ..default()
        });
        if let Some(visibility) = visibility {
            group.insert(visibility);
        }
        group.with_children(|pair| {
            pair.spawn((
                Node {
                    width: Px(24.),
                    height: Px(27.),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Px(2.)),
                    ..default()
                },
                BorderColor(MUTED),
                BorderRadius::all(Px(5.)),
                BackgroundColor(BAY),
            ))
            .with_child(fonts.label(key, 18., true, CREAM));
            let mut label = pair.spawn(fonts.label(action, 17., true, CREAM));
            if key == "P" {
                label.insert(Caption::Switch);
            }
        });
    }
}

// Follow the inlet even when an empty tray hides the fault on this machine.
// Preserve the immediate supplier for the live meter and name the actual fault.
pub(in crate::shift) fn supply(f: &Factory, s: &Station) -> (Option<Id>, Option<String>) {
    let inlet = |to, kind| {
        f.links
            .iter()
            .find(|l| l.to == to && l.kind == kind)
            .map(|l| l.from)
    };
    let power = s.kind.can_receive(LinkKind::Power);
    if !power && !s.kind.can_receive(LinkKind::Steam) {
        return (None, None);
    }
    let mut target = s.id;
    if power {
        let Some(id) = inlet(target, LinkKind::Power) else {
            return (None, Some("LV cable\nX turbine · E here".into()));
        };
        target = id;
        match f.station_state(id) {
            StationState::Paused => return (Some(id), Some(format!("Turbine paused\nP at #{id}"))),
            StationState::NeedsService | StationState::Warming => {}
            _ => return (Some(id), None),
        }
    }
    let Some(id) = inlet(target, LinkKind::Steam) else {
        let end = if power { "turbine" } else { "here" };
        return (
            power.then_some(target),
            Some(format!("Steam pipe\nX boiler · E {end}")),
        );
    };
    let warning = match f.station_state(id) {
        StationState::Paused => Some(format!("Boiler paused\nP at #{id}")),
        StationState::VentBlocked => Some(format!("Boiler #{id}\nClear chimney")),
        StationState::Warming => Some(format!("Boiler #{id}\nWait for heat")),
        StationState::NeedsService => Some(format!("{}\nI at #{id}", f.status(id))),
        _ => None,
    };
    (Some(if power { target } else { id }), warning)
}

// The simulation owns fault priority, including upstream supply interruptions.
fn status(f: &Factory, s: &Station) -> (String, Color) {
    use StationState::*;
    let (state, text) = f.status_detail(s.id);
    match state {
        Running | Ready if s.kind == Kind::Boiler => (text, TEAL),
        Running => ("Running".into(), TEAL),
        Ready => ("Ready".into(), TEAL),
        WaitingTurn => ("Waiting for turn".into(), GOLD),
        NeedsService
            if s.kind.can_receive(LinkKind::Power) || s.kind.can_receive(LinkKind::Steam) =>
        {
            let action = supply(f, s)
                .1
                .map_or(text, |hint| hint.replace('\n', " · "));
            (action, BAD)
        }
        Warming => (text, GOLD),
        Paused => ("Paused   ·   P to resume".into(), GOLD),
        OutputFull => ("Output tray full".into(), BAD),
        VentBlocked => (crate::shift::vents::fix(s.kind).into(), BAD),
        _ => (text, BAD),
    }
}

fn job(s: &Station) -> String {
    match s.recipe {
        Some(r) if s.kind.recipes().len() > 1 => format!("[  ]   {}", r.name()),
        Some(r) => r.name().into(),
        None if s.kind == Kind::Boiler => "Boiler heat".into(),
        None => "Drilling".into(),
    }
}

// Nominal output per batch, independent of pauses, utility supply and belt traffic.
fn rated(s: &Station) -> Option<f32> {
    let seconds = s.seconds();
    if s.kind == Kind::Boiler || seconds == 0 {
        return None;
    }
    let units = s.recipe.map_or(1, |recipe| recipe.output().1);
    Some(60. * units as f32 / seconds as f32)
}

fn stock(bag: &Inventory, label: &str) -> String {
    let mut items = bag.iter();
    let Some((item, count)) = items.next() else {
        return format!("{label}   —");
    };
    let mut line = format!("{label}   {count} {}", item.name());
    if let Some((second, n)) = items.next() {
        let extra = format!("   ·   {n} {}", second.name());
        let rest = items.count();
        if rest == 0 && line.len() + extra.len() <= 36 {
            line.push_str(&extra);
        } else {
            line.push_str(&format!("   +{} more", rest + 1));
        }
    }
    line
}

pub(in crate::shift) fn refresh(
    f: Res<Field>,
    mut parts: Query<(&Part, &mut Node)>,
    mut labels: Query<(&Caption, &mut Text, &mut TextColor)>,
    mut last: Local<Option<u64>>,
) {
    if *last == Some(f.revision) {
        return;
    }
    *last = Some(f.revision);
    let station = target(&f);
    let rate = station.and_then(rated);
    let batch = station.and_then(|s| f.batch_hint(s));
    for (part, mut node) in &mut parts {
        let show = match (part, station) {
            (Part::Card, _) => station.is_some(),
            (_, None) => continue,
            (Part::Panel, _) => {
                let height = Px(if batch.is_some() { 182. } else { 155. });
                if node.height != height {
                    node.height = height;
                }
                continue;
            }
            (Part::Fill, Some(s)) => {
                let width = Percent(s.fraction() * 100.);
                if node.width != width {
                    node.width = width;
                }
                continue;
            }
            (Part::Rate, _) => rate.is_some(),
            (Part::Line, Some(s)) => s.kind.has_ports(),
            (Part::Move, Some(s)) => s.kind != Kind::Drill,
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    let Some(s) = station else {
        return;
    };
    for (label, mut text, mut color) in &mut labels {
        let (value, tone) = match label {
            Caption::Name => (s.kind.name().into(), CREAM),
            Caption::State => status(&f.works.factory, s),
            Caption::Job => (job(s), CREAM),
            Caption::Rate => (
                rate.map_or_else(String::new, |n| format!("Rated {n:.0}/min")),
                MUTED,
            ),
            Caption::Progress => (format!("{}%", (s.fraction() * 100.) as u32), GOLD),
            Caption::Input if s.kind == Kind::Drill => (
                match s.deposit {
                    None => "No deposit".into(),
                    Some((item, solfall_sim::INFINITE_RESERVE)) => {
                        format!("{} · Infinite", item.name())
                    }
                    Some((item, n)) => format!("{n} {} left", item.name()),
                },
                MUTED,
            ),
            Caption::Input => (stock(&s.input, "Loaded"), MUTED),
            Caption::Output if s.kind == Kind::Boiler => {
                (format!("Tank   {:.2} / 4 L", s.water_litres()), MUTED)
            }
            Caption::Output => (
                stock(&s.output, "Output"),
                if s.output.is_empty() { MUTED } else { TEAL },
            ),
            Caption::Switch => (if s.paused { "Resume" } else { "Pause" }.into(), CREAM),
            Caption::Batch => (batch.clone().unwrap_or_default(), GOLD),
        };
        if text.0 != value {
            text.0 = value;
        }
        if color.0 != tone {
            color.0 = tone;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solfall_sim::Tile;

    #[test]
    fn only_targeted_production_replaces_the_workshop_prompt() {
        let mut field = Field::default();
        let f = &mut field.works.factory;
        f.inventory.add(Item::Wood, 4);
        f.inventory.add(Item::Stone, 8);
        let bench = f.place(Kind::Workbench, Tile::default()).unwrap();
        let hearth = f.place(Kind::Hearth, Tile::new(2, 0, 0)).unwrap();
        assert!(!handles(&field));
        field.target = Target::Station(bench);
        assert!(!handles(&field));
        field.target = Target::Station(hearth);
        assert!(handles(&field));
        field.works.factory.stations.remove(&hearth);
        assert!(!handles(&field));
    }

    #[test]
    fn paused_work_keeps_its_progress_and_finished_output_is_ready_once() {
        let mut f = Factory::default();
        f.inventory.add(Item::Stone, 8);
        let id = f.place(Kind::Hearth, Tile::default()).unwrap();
        let read = |f: &Factory| status(f, &f.stations[&id]).0;
        assert!(read(&f).contains("Copper ore"));
        f.inventory.add(Item::RawCopper, 1);
        f.auto_feed(id).unwrap();
        assert_eq!(read(&f), "Add fuel");
        f.inventory.add(Item::Coal, 1);
        f.auto_feed(id).unwrap();
        let half = Recipe::Copper.seconds() * HZ / 2;
        for _ in 0..half {
            f.tick();
        }
        assert_eq!(read(&f), "Running");
        f.set_paused(id, true).unwrap();
        f.tick();
        assert!(read(&f).contains("resume"));
        assert_eq!(f.stations[&id].fraction(), 0.5);
        f.set_paused(id, false).unwrap();
        for _ in 0..half {
            f.tick();
        }
        assert_eq!(
            stock(&f.stations[&id].output, "Output"),
            "Output   1 Copper"
        );
        f.collect(id).unwrap();
        assert!(!stock(&f.stations[&id].output, "Output").contains("Copper"));
    }

    #[test]
    fn steam_failure_does_not_replace_the_selected_recipe() {
        let mut f = Factory::default();
        f.inventory.add(Item::Wood, 4);
        f.inventory.add(Item::Stone, 2);
        for &(i, n) in Kind::Crusher.cost() {
            f.inventory.add(i, n);
        }
        f.place(Kind::Workbench, Tile::default()).unwrap();
        let id = f.place(Kind::Crusher, Tile::new(2, 0, 0)).unwrap();
        f.inventory.add(Item::RawCopper, 1);
        f.auto_feed(id).unwrap();
        let crusher = &f.stations[&id];
        assert_eq!(status(&f, crusher).0, "Steam pipe · X boiler · E here");
        assert!(job(crusher).contains(Recipe::CrushedCopper.name()));
        assert_eq!(rated(crusher), Some(12.));
    }
}
