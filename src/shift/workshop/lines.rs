//! Field connections share panel validation and add a meter for the line in view.
use super::{Area, Field, LinkKind, Plant, Target, Valley, cycle};
use bevy::prelude::*;
use solfall_console::routing::{self, CONVEYOR_HINT, Rate, RouteKey};

#[cfg(test)]
mod operator_tests;

impl Field {
    pub(super) fn quote_line(
        &self,
        valley: &Valley,
        area: Area,
        key: RouteKey,
    ) -> Result<(solfall_sim::Item, u32), String> {
        if key.kind == LinkKind::Belt {
            return Err(CONVEYOR_HINT.into());
        }
        let bill = self
            .works
            .quote_link(valley, area, key.from, key.to, key.kind)?;
        self.check_payment(&[bill])?;
        Ok(bill)
    }

    // Both the panel and the field tool must recheck at confirmation. The
    // player can change a lock or spend stock after seeing a valid preview.
    pub(super) fn connect_line(
        &mut self,
        valley: &Valley,
        area: Area,
        key: RouteKey,
    ) -> Result<(), String> {
        if key.kind == LinkKind::Belt {
            return Err(CONVEYOR_HINT.into());
        }
        let bill = self.works.factory.link_cost(key.from, key.to, key.kind)?;
        self.check_payment(&[bill])?;
        self.works
            .connect(valley, area, key.from, key.to, key.kind)?;
        self.paid(&[bill], 1);
        Ok(())
    }

    pub(super) fn route(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        valley: &Valley,
        area: Area,
        plant: &mut Plant,
    ) {
        use KeyCode::*;
        let Some(from) = self.workshop.source else {
            return;
        };
        let destination = match self.target {
            Target::Station(id) if id != from => Some(id),
            _ => None,
        };
        let Some(to) = destination else {
            plant.preview_link(None);
            self.workshop.meter = default();
            self.workshop.connected = false;
            self.note("Aim at the receiving machine".into());
            return;
        };
        let kind = self.works.factory.stations[&to].kind;
        if !kind.has_ports() {
            plant.preview_link(None);
            self.workshop.meter = default();
            self.workshop.connected = false;
            self.note(format!(
                "{} is manual   ·   No connection ports",
                kind.name()
            ));
            return;
        }
        if keys.just_pressed(KeyX) {
            self.workshop.source = Some(to);
            self.workshop.service = None;
            self.workshop.meter = default();
            self.workshop.connected = false;
            plant.preview_link(None);
            self.note("Aim at the receiving machine".into());
            self.revision += 1;
            return;
        }
        let f = &self.works.factory;
        let existing = f.links.iter().find(|l| l.from == from && l.to == to);
        let mut kind = self
            .workshop
            .service
            .or_else(|| existing.map(|l| l.kind))
            .or_else(|| f.route(from, to))
            .or_else(|| f.route(to, from))
            .unwrap_or(LinkKind::Steam);
        if keys.any_just_pressed([BracketLeft, BracketRight]) {
            let list = LinkKind::ALL;
            let mut i = list.iter().position(|k| *k == kind).unwrap();
            loop {
                i = cycle(i, list.len(), keys.just_pressed(BracketLeft));
                if list[i] != LinkKind::Belt || existing.is_some_and(|l| l.kind == LinkKind::Belt) {
                    break;
                }
            }
            kind = list[i];
            self.workshop.service = Some(kind);
        }
        let link = f
            .links
            .iter()
            .find(|l| l.from == from && l.to == to && l.kind == kind);
        self.workshop.connected = link.is_some();
        let source = &f.stations[&from];
        let receiver = &f.stations[&to];
        let key = RouteKey::new(source, receiver, kind);
        let detail = if let Some(link) = link {
            plant.preview_link(None);
            let rate = match self.workshop.meter.sample(f, key) {
                None => "Measuring 10 s".to_owned(),
                Some(Rate::ItemsPerMinute(n)) => format!("{n:.0}/min"),
                Some(Rate::ActivePercent(n)) => format!("{n:.0}% active"),
            };
            let status = routing::state(f.ticks, link, source, receiver);
            if kind == LinkKind::Belt {
                let in_flight = link.cargo.len();
                let delivered = link.transfers.saturating_sub(in_flight as u64);
                format!("{status}  ·  {delivered} delivered  ·  {in_flight} in transit  ·  {rate}")
            } else {
                let unit = if link.sections == 1 {
                    "section"
                } else {
                    "sections"
                };
                format!("{status}  ·  {rate}  ·  {} {unit}", link.sections)
            }
        } else if kind == LinkKind::Belt {
            self.workshop.meter = default();
            plant.preview_link(None);
            CONVEYOR_HINT.to_owned()
        } else {
            self.workshop.meter = default();
            let quote = self.quote_line(valley, area, key);
            let ports = self.works.service_ports(from, to, kind);
            plant.preview_service(kind, ports, quote.is_ok());
            match quote {
                Ok((item, n)) => {
                    let [out, inlet] = ports.expect("a quoted line has both ports").faces();
                    format!(
                        "Ready  ·  {n} {} of {}  ·  {out} OUT → {inlet} IN",
                        item.name(),
                        self.spendable(item)
                    )
                }
                Err(_)
                    if self.workshop.service.is_none()
                        && f.route(from, to).is_none()
                        && f.route(to, from).is_some() =>
                {
                    format!("Reverse direction  ·  Start at #{} with X", receiver.id)
                }
                Err(error) => error,
            }
        };
        self.note(format!(
            "{} #{to}  /  {}\n{detail}",
            receiver.kind.name(),
            kind.name()
        ));
        let outcome = if keys.just_pressed(KeyQ) && self.workshop.connected {
            self.works
                .disconnect(area.feet, from, to, kind)
                .map(|_| "Line recovered".into())
        } else if keys.just_pressed(KeyE) && !self.workshop.connected {
            self.connect_line(valley, area, key)
                .map(|_| format!("{} connected", kind.name()))
        } else {
            return;
        };
        if outcome.is_ok() {
            if keys.any_pressed([ShiftLeft, ShiftRight]) {
                self.workshop.service = None;
                self.workshop.connected = !self.workshop.connected;
                self.workshop.meter = default();
                self.workshop.note = "Source held  ·  Aim at the next station".into();
            } else {
                self.cancel_tool();
            }
            plant.preview_link(None);
            self.works.sync(plant);
        }
        self.tell_tool(outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shift::workshop::{Kind, blocks_spawn, ground};
    use solfall_sim::{HZ, Item, Study};

    fn keys(held: &[KeyCode]) -> ButtonInput<KeyCode> {
        let mut keys = ButtonInput::default();
        for &key in held {
            keys.press(key);
        }
        keys
    }

    #[test]
    fn x_cannot_create_a_belt_but_can_inspect_and_recover_its_cargo_once() {
        use KeyCode::*;
        let mut valley = Valley::new(0);
        let mut f = Field::default();
        for &i in Item::ALL {
            f.works.factory.inventory.add(i, 100);
        }
        let progress = &mut f.works.factory.progress;
        progress.studies.extend(Study::ALL);
        progress.copper_trial = true;
        progress.electric_plates = 1;
        let area = Area {
            feet: Vec3::new(-10., 0., 3.),
            ground: &ground,
            blocked: &blocks_spawn,
        };
        let mut place = |x| {
            f.works
                .place(
                    &mut valley,
                    area,
                    Kind::IndustrialCrate,
                    Vec3::new(x, 0., 0.),
                    0,
                )
                .unwrap()
        };
        let source = place(-14.);
        let dest = place(-6.);
        let manual = f
            .works
            .place(&mut valley, area, Kind::Crate, Vec3::new(-10., 0., -4.), 0)
            .unwrap();
        let mut plant = Plant::default();
        f.works.sync(&mut plant);
        f.works.factory.insert(source, Item::Iron, 10).unwrap();
        f.workshop.source = Some(source);
        f.target = Target::Station(manual);
        f.route(&keys(&[KeyX]), &valley, area, &mut plant);
        assert_eq!(f.workshop.source, Some(source));
        assert!(f.workshop.note.contains("No connection ports"));
        f.target = Target::Station(dest);
        let repeat = keys(&[ShiftLeft, KeyE]);
        let idle = keys(&[]);
        let before = f.works.clone();
        f.route(&idle, &valley, area, &mut plant);
        assert!(f.workshop.note.contains(CONVEYOR_HINT));
        f.route(&repeat, &valley, area, &mut plant);
        assert_eq!(f.works, before);
        assert!(f.message.contains(CONVEYOR_HINT));
        f.works
            .connect(&valley, area, source, dest, LinkKind::Belt)
            .unwrap();
        assert_eq!(f.workshop.source, Some(source));
        let initial = before.factory.inventory.get(Item::Belt);
        assert_eq!(f.works.factory.inventory.get(Item::Belt), initial - 4);
        f.route(&idle, &valley, area, &mut plant);
        assert!(f.workshop.note.contains("Measuring"));
        for _ in 0..10 * HZ {
            f.works.tick(&mut valley);
        }
        f.route(&idle, &valley, area, &mut plant);
        assert!(f.workshop.note.contains("24/min"), "{}", f.workshop.note);
        assert!(f.workshop.note.contains("4 delivered"));
        assert_eq!(f.works.factory.links[0].cargo.len(), 1);
        f.works.factory.set_paused(dest, true).unwrap();
        f.route(&idle, &valley, area, &mut plant);
        assert!(f.workshop.note.contains("Inlet paused"));
        let remove = keys(&[ShiftRight, KeyQ]);
        f.route(&remove, &valley, area, &mut plant);
        f.route(&remove, &valley, area, &mut plant);
        assert_eq!(f.workshop.source, Some(source));
        assert_eq!(f.works.factory.inventory.get(Item::Belt), initial);
        assert_eq!(f.works.factory.inventory.get(Item::Iron), 91);
        assert_eq!(f.works.factory.stations[&dest].output.get(Item::Iron), 4);
        assert_eq!(f.works.factory.stations[&source].output.get(Item::Iron), 5);
        assert!(f.works.factory.links.is_empty());
        f.route(&keys(&[KeyX]), &valley, area, &mut plant);
        assert_eq!(f.workshop.source, Some(dest));
        f.target = Target::Station(source);
        f.route(&keys(&[KeyE]), &valley, area, &mut plant);
        assert_eq!(f.workshop.source, Some(dest));
        assert!(f.works.factory.links.is_empty());
        f.works.validate(&mut valley, area).unwrap();
    }
}
