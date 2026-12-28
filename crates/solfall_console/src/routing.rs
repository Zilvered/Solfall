//! Directed connections. Only the host knows whether the physical run is clear.
use crate::{Button, Cost, Panel, Row, station_at};
use solfall_sim::{Factory, HZ, Id, Link, LinkKind, Station, StationKind};

pub const CONVEYOR_HINT: &str = "Use B · Conveyor to build a belt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteKey {
    pub from: Id,
    pub to: Id,
    pub kind: LinkKind,
    // A hearth retrofit keeps its ID but may change the meaning of a port.
    endpoints: (StationKind, StationKind),
}

impl RouteKey {
    pub fn new(a: &Station, b: &Station, kind: LinkKind) -> Self {
        Self {
            from: a.id,
            to: b.id,
            kind,
            endpoints: (a.kind, b.kind),
        }
    }

    fn matches(self, link: &Link) -> bool {
        (link.from, link.to, link.kind) == (self.from, self.to, self.kind)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Connect(RouteKey),
    Disconnect(RouteKey),
}

/// Discard pending clicks after structural edits or loading a save. The simulation
/// identifies a link by its directed ports, including after an identical rebuild.
pub fn apply(factory: &mut Factory, command: Command) -> Result<(), String> {
    let (Command::Connect(key) | Command::Disconnect(key)) = command;
    let a = station_at(factory, key.from)?;
    let b = station_at(factory, key.to)?;
    if (a.kind, b.kind) != key.endpoints {
        return Err("Station changed".into());
    }
    match command {
        Command::Connect(_) if key.kind == LinkKind::Belt && !factory.is_demo() => {
            Err(CONVEYOR_HINT.into())
        }
        Command::Connect(_) => factory.connect(key.from, key.to, key.kind),
        Command::Disconnect(_) => factory.disconnect(key.from, key.to, key.kind),
    }
}

fn label(a: &Station, b: &Station) -> String {
    format!("{} #{} → {} #{}", a.kind.name(), a.id, b.kind.name(), b.id)
}

fn preview(factory: &Factory, a: &Station, b: &Station, kind: LinkKind) -> Row {
    let key = RouteKey::new(a, b, kind);
    let mut row = Row::new(label(a, b), kind.name()).item(kind.item());
    let available = match factory.link_cost(a.id, b.id, kind) {
        Err(reason) => Err(reason),
        Ok((item, need)) => {
            let cost = Cost::pack(factory, item, need);
            let available = if cost.have < need {
                Err(format!(
                    "{} · {} short · need {need}, have {}",
                    item.name(),
                    need - cost.have,
                    cost.have
                ))
            } else {
                Ok(())
            };
            row = row.cost(cost);
            available
        }
    };
    row.button(Button::new("Connect", Command::Connect(key), available))
}

// Items in transit have already left the output but have not entered the inlet.
fn arrivals(link: &Link) -> u64 {
    link.transfers.saturating_sub(link.cargo.len() as u64)
}

pub fn state(ticks: u64, link: &Link, a: &Station, b: &Station) -> &'static str {
    if b.paused {
        return "Inlet paused";
    }
    if let Some(cargo) = link.cargo.front()
        && cargo.arrival <= ticks
    {
        return if b.space(cargo.item) == 0 {
            "Inlet full"
        } else {
            "Waiting at inlet"
        };
    }
    if a.paused {
        return "Outlet paused";
    }
    if link.kind != LinkKind::Belt {
        return if link.transfers > 0 && link.last_tick == ticks {
            "Supplying"
        } else {
            "Idle"
        };
    }
    if !link.cargo.is_empty() {
        "Moving"
    } else if a.output.is_empty() {
        "No output"
    } else if a.output.iter().all(|(item, _)| b.space(item) == 0) {
        "Inlet full"
    } else {
        "Output waiting"
    }
}

fn existing(factory: &Factory, link: &Link) -> Result<Row, String> {
    let a = station_at(factory, link.from)?;
    let b = station_at(factory, link.to)?;
    let key = RouteKey::new(a, b, link.kind);
    let status = state(factory.ticks, link, a, b);
    let detail = if link.kind == LinkKind::Belt {
        format!(
            "Belt · {status} · {} delivered · {} in transit · 30/min rated",
            arrivals(link),
            link.cargo.len()
        )
    } else {
        format!(
            "{} · {status} · {} active steps",
            link.kind.name(),
            link.transfers
        )
    };
    let item = link.cargo.front().map(|c| c.item).or(link.last_item);
    Ok(Row::new(label(a, b), detail)
        .item(item.unwrap_or_else(|| link.kind.item()))
        .button(Button::new("Disconnect", Command::Disconnect(key), Ok(())))
        .hint(format!(
            "Disconnect to recover {} × {} and any cargo in transit.",
            link.sections,
            link.kind.item().name()
        )))
}

/// Preview only the requested direction, then list both incoming and outgoing runs.
pub fn panel(factory: &Factory, from: Id, target: Option<Id>) -> Result<Panel, String> {
    let a = station_at(factory, from)?;
    let mode = match a.kind {
        StationKind::Splitter => " · Round-robin outlets",
        StationKind::Merger => " · Alternating inlets",
        _ => "",
    };
    let mut panel = Panel::new("Routes", format!("{} #{from}{mode}", a.kind.name()));
    if let Some(to) = target {
        let b = station_at(factory, to)?;
        if from == to {
            return Err("Source and destination are the same station".into());
        }
        for &kind in LinkKind::ALL_SERVICES {
            if factory.allows_item(kind.item()) && a.kind.can_send(kind) && b.kind.can_receive(kind)
            {
                if kind == LinkKind::Belt {
                    panel.rows.push(Row::new(label(a, b), CONVEYOR_HINT));
                } else {
                    panel.rows.push(preview(factory, a, b, kind));
                }
            }
        }
        if panel.rows.is_empty() {
            let mut row = Row::new(label(a, b), "No matching ports in this direction");
            if let Some(kind) = factory.route(to, from) {
                row = if kind == LinkKind::Belt {
                    row.hint(format!("B · Conveyor from #{to}, or press F to reverse."))
                } else {
                    row.hint(format!("Start the {} at station #{to}.", kind.name()))
                };
            }
            panel.rows.push(row);
        }
    }
    for link in &factory.links {
        if link.from == from || link.to == from {
            panel.rows.push(existing(factory, link)?);
        }
    }
    if panel.rows.is_empty() {
        let mut row = Row::new("No connections", "No active routes");
        if factory.is_demo() && a.kind == StationKind::ResearchBench {
            row = row.hint("Open Research to load mechanical samples by hand.");
        } else if factory.is_demo() && a.kind.can_receive(LinkKind::Power) {
            row = row.hint("Start an LV cable at the turbine and connect it here.");
        } else if a.kind.can_send(LinkKind::Belt) || a.kind.can_receive(LinkKind::Belt) {
            row = row.hint(CONVEYOR_HINT);
        } else if a.kind.has_ports() {
            row = row.hint("Select an outlet first, then its destination.");
        } else {
            row = row.hint("This station has no connection ports.");
        }
        panel.rows.push(row);
    }
    Ok(panel)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rate {
    ItemsPerMinute(f32),
    ActivePercent(f32),
}

/// One transient meter per inspected connection. Reset on structural edits and
/// load. Intervals use simulation time, so pausing never depresses throughput.
#[derive(Default)]
pub struct RouteMeter {
    start: Option<(RouteKey, u64, u64)>,
    last: Option<Rate>,
}

impl RouteMeter {
    pub fn sample(&mut self, factory: &Factory, key: RouteKey) -> Option<Rate> {
        let Some(link) = factory.links.iter().find(|link| key.matches(link)) else {
            *self = Self::default();
            return None;
        };
        let count = if link.kind == LinkKind::Belt {
            arrivals(link)
        } else {
            link.transfers
        };
        let now = factory.ticks;
        if let Some((previous, start, baseline)) = self.start
            && previous == key
            && now >= start
            && count >= baseline
        {
            let dt = now - start;
            if dt < u64::from(HZ) * 10 {
                return self.last;
            }
            let per_step = (count - baseline) as f32 / dt as f32;
            self.last = Some(if link.kind == LinkKind::Belt {
                Rate::ItemsPerMinute(per_step * HZ as f32 * 60.)
            } else {
                Rate::ActivePercent(per_step * 100.)
            });
        } else {
            self.last = None;
        }
        self.start = Some((key, now, count));
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action;
    use solfall_sim::{Item, StationKind::*, Study, Tile};

    fn workshop() -> Factory {
        let mut f = Factory::default();
        for &item in Item::ALL {
            f.inventory.add(item, 100);
        }
        f.progress.studies.extend(Study::ALL);
        f.place(Workbench, Tile::new(-1, 0, 0)).unwrap();
        f
    }

    fn command(row: &Row) -> Command {
        let Action::Routing(cmd) = &row.buttons[0].action else {
            panic!("expected routing button");
        };
        *cmd
    }

    fn ten_seconds(f: &mut Factory) {
        for _ in 0..10 * HZ {
            f.tick();
        }
    }

    #[test]
    fn demo_offers_power_to_the_bender_and_manual_samples_at_the_bench() {
        let mut f = Factory::first_plate_demo();
        f.progress.studies.extend(f.studies());
        let mut place = |kind: StationKind, x| {
            for &(item, count) in kind.cost() {
                f.inventory.add(item, count);
            }
            f.place(kind, Tile::new(x, 0, 0)).unwrap()
        };
        place(Workbench, 0);
        let bench = place(ResearchBench, 1);
        let press = place(Bender, 2);
        let turbine = place(Turbine, 3);
        let route = panel(&f, press, Some(bench)).unwrap();
        assert!(route.rows[0].detail.contains("No matching ports"));
        let hint = |id| panel(&f, id, None).unwrap().rows.remove(0).hint.unwrap();
        assert!(hint(bench).contains("mechanical samples"));
        assert!(hint(press).contains("turbine"));
        let supply = panel(&f, turbine, Some(press)).unwrap();
        assert_eq!(supply.rows[0].item, Some(LinkKind::Power.item()));
    }

    #[test]
    fn water_preview_keeps_direction_and_measures_service_steps() {
        let mut f = workshop();
        let a = f.place(Intake, Tile::default()).unwrap();
        let b = f.place(Boiler, Tile::new(2, 0, 0)).unwrap();
        let backwards = panel(&f, b, Some(a)).unwrap();
        assert!(backwards.rows[0].buttons.is_empty());
        assert!(backwards.rows[0].hint.is_some());
        let proposal = panel(&f, a, Some(b)).unwrap();
        assert_eq!(proposal.rows[0].costs[0].item, Item::Pipe);
        let Command::Connect(key) = command(&proposal.rows[0]) else {
            panic!("expected a new route");
        };
        assert!(f.links.is_empty());
        apply(&mut f, Command::Connect(key)).unwrap();
        let mut meter = RouteMeter::default();
        assert_eq!(meter.sample(&f, key), None);
        ten_seconds(&mut f);
        assert_eq!(meter.sample(&f, key), Some(Rate::ActivePercent(100.)));
        f.set_paused(b, true).unwrap();
        assert!(
            panel(&f, a, None).unwrap().rows[0]
                .detail
                .contains("Inlet paused")
        );
        ten_seconds(&mut f);
        assert_eq!(meter.sample(&f, key), Some(Rate::ActivePercent(0.)));
    }

    #[test]
    fn belt_meter_counts_arrivals_and_disconnect_recovers_cargo_once() {
        let mut f = workshop();
        let a = f.place(IndustrialCrate, Tile::default()).unwrap();
        let b = f.place(IndustrialCrate, Tile::new(17, 0, 0)).unwrap();
        f.insert(a, Item::Iron, 20).unwrap();
        let proposal = panel(&f, a, Some(b)).unwrap();
        assert!(proposal.rows[0].buttons.is_empty());
        assert_eq!(proposal.rows[0].detail, CONVEYOR_HINT);
        let connect = Command::Connect(RouteKey::new(
            &f.stations[&a],
            &f.stations[&b],
            LinkKind::Belt,
        ));
        assert!(apply(&mut f, connect).is_err());
        let stock = f.inventory.get(Item::Belt);
        f.connect(a, b, LinkKind::Belt).unwrap();
        let incoming = panel(&f, b, None).unwrap();
        let Command::Disconnect(key) = command(&incoming.rows[0]) else {
            panic!("expected an existing route");
        };
        assert_eq!((key.from, key.to), (a, b));
        let mut meter = RouteMeter::default();
        assert_eq!(meter.sample(&f, key), None);
        ten_seconds(&mut f);
        assert_eq!(f.links[0].cargo.len(), 5);
        assert_eq!(meter.sample(&f, key), Some(Rate::ItemsPerMinute(0.)));
        ten_seconds(&mut f);
        assert_eq!(meter.sample(&f, key), Some(Rate::ItemsPerMinute(30.)));
        apply(&mut f, Command::Disconnect(key)).unwrap();
        assert!(apply(&mut f, Command::Disconnect(key)).is_err());
        assert_eq!(meter.sample(&f, key), None);
        assert_eq!(f.inventory.get(Item::Belt), stock);
        assert_eq!(f.inventory.get(Item::Iron), 85);
    }

    #[test]
    fn manual_machines_have_no_conveyor_proposals() {
        let mut f = workshop();
        let store = f.place(IndustrialCrate, Tile::default()).unwrap();
        for (i, kind) in [Hearth, Crusher, Boiler, Crate].into_iter().enumerate() {
            let id = f.place(kind, Tile::new(1 + i as i32, 0, 0)).unwrap();
            for (a, b) in [(store, id), (id, store)] {
                let plan = panel(&f, a, Some(b)).unwrap();
                assert!(plan.rows[0].buttons.is_empty());
                assert!(plan.rows[0].detail.contains("No matching ports"));
            }
        }
    }

    #[test]
    fn short_and_retrofitted_runs_leave_no_partial_state() {
        let mut f = workshop();
        let a = f.place(Intake, Tile::default()).unwrap();
        let b = f.place(Boiler, Tile::new(3, 0, 0)).unwrap();
        let c = f.place(Hearth, Tile::new(1, 0, 0)).unwrap();
        f.inventory.take(Item::Pipe, 99);
        let short = panel(&f, a, Some(b)).unwrap();
        let reason = short.rows[0].buttons[0].disabled.as_deref().unwrap();
        assert!(reason.contains("2 short") && reason.contains("need 3, have 1"));
        assert!(apply(&mut f, command(&short.rows[0])).is_err());
        f.inventory.add(Item::Pipe, 2);
        let stale = Command::Connect(RouteKey::new(
            &f.stations[&a],
            &f.stations[&c],
            LinkKind::Water,
        ));
        f.upgrade(c, Boiler).unwrap();
        assert!(f.link_cost(a, c, LinkKind::Water).is_ok());
        assert!(apply(&mut f, stale).is_err());
        assert_eq!(f.inventory.get(Item::Pipe), 3);
        assert!(f.links.is_empty());
    }
}
