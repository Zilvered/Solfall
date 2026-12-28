//! The build tool owns the temporary selection only. Each confirmed post or
//! belt is already a paid, saveable installation when the tool closes.
use super::{Area, Field, Id, Item, Kind, LinkKind, Plant, Target, Valley};
use crate::install::{BUILD_REACH, BeltEnd, BeltRequest};
use bevy::prelude::*;

#[derive(Default)]
pub(super) struct Tool {
    pub(super) anchor: Option<Id>,
    pub(super) reverse: bool,
    pub(super) arch: bool,
    pressed: bool,
    dragging: bool,
    released: bool,
}

impl Tool {
    pub(super) fn instructions(&self, note: &str) -> String {
        let shape = if self.arch { "Arch" } else { "Standard" };
        let flow = match (self.anchor, self.reverse) {
            (None, false) => "Choose OUT".into(),
            (None, true) => "Choose IN".into(),
            (Some(id), false) => format!("OUT #{id}  →  IN"),
            (Some(id), true) => format!("OUT  →  IN #{id}"),
        };
        format!(
            "Conveyor   /   {shape}   ·   {flow}\n{note}\nClick / drag or E    F Reverse    PgUp / PgDn Arch    Q Recover    Esc Finish"
        )
    }
}

impl Field {
    /// Only a world press can arm a drag. Releasing a menu click, including
    /// the card that selected this tool, cannot install a post.
    pub(in crate::shift) fn conveyor_mouse(
        &mut self,
        mouse: &ButtonInput<MouseButton>,
        world: bool,
    ) {
        if !self.workshop.laying_belt() {
            return;
        }
        let tool = &mut self.workshop.conveyor;
        let left = MouseButton::Left;
        tool.pressed = world && mouse.just_pressed(left);
        tool.released = world && tool.dragging && mouse.just_released(left);
        tool.dragging = world && (tool.dragging || tool.pressed) && mouse.pressed(left);
    }

    pub(super) fn lay_conveyor(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        point: Option<Vec3>,
        valley: &mut Valley,
        area: Area,
        plant: &mut Plant,
    ) {
        use KeyCode::*;
        let tool = &mut self.workshop.conveyor;
        if keys.just_pressed(KeyF) {
            tool.reverse = !tool.reverse;
            self.revision += 1;
        }
        if keys.any_just_pressed([PageUp, PageDown]) {
            tool.arch = keys.just_pressed(PageUp);
            self.revision += 1;
        }
        let click = std::mem::take(&mut tool.pressed) || keys.just_pressed(KeyE);
        let release = std::mem::take(&mut tool.released) && tool.anchor.is_some();
        let end = match self.target {
            Target::Station(id) => Some(BeltEnd::Station(id)),
            Target::Resource(_) => None,
            _ => point.map(BeltEnd::Ground),
        };
        let Some(end) = end else {
            plant.preview(None);
            plant.preview_link(None);
            self.note(format!(
                "Aim at clear ground, deck or port within {BUILD_REACH} m"
            ));
            return;
        };
        let request = BeltRequest {
            anchor: tool.anchor,
            end,
            reverse: tool.reverse,
            arch: tool.arch,
        };
        let quote = self.works.quote_belt(valley, area, request);
        let cost = quote.cost.and_then(|n| {
            self.check_payment(&[(Item::Belt, n)])?;
            Ok(n)
        });
        plant.preview(quote.post.map(|mut post| {
            post.valid = cost.is_ok();
            post
        }));
        if let Some((a, b)) = quote.ports {
            plant.preview_belt(a, b, cost.is_ok(), request.arch);
        } else if let Some(id) = quote.existing
            && request.anchor.is_none()
        {
            plant.preview_port(id, area.feet, request.reverse, cost.is_ok());
        } else {
            plant.preview_link(None);
        }
        let current = quote.existing.filter(|id| request.anchor == Some(*id));
        let available = self.spendable(Item::Belt);
        let note = match &cost {
            Ok(0) => "Select this port   ·   No cost until connected".into(),
            Ok(n) => {
                let part = match (request.anchor, quote.existing) {
                    (None, _) => "Place start post",
                    (_, None) => "Continue with post",
                    (_, Some(_)) => "Join port",
                };
                let unit = if *n == 1 { "section" } else { "sections" };
                format!("{part}   ·   {n} belt {unit}   ·   {available} available")
            }
            Err(_) if current.is_some() => {
                "Aim at next bay or port   ·   Esc keeps this end".to_owned()
            }
            Err(reason) => reason.clone(),
        };
        self.note(note);
        if keys.just_pressed(KeyQ) {
            let result = self.recover_belt(request.anchor, quote.existing, valley, area);
            if result.is_ok() {
                plant.preview(None);
                plant.preview_link(None);
                self.works.sync(plant);
            }
            self.tell_tool(result);
            return;
        }
        // A stationary click has both edges in the same bay. Its release
        // neither spends again nor flashes a spurious self-connection error.
        if !click && (!release || current.is_some()) {
            return;
        }
        let result = cost.and_then(|n| {
            let id = self.works.lay_belt(valley, area, request)?;
            if n > 0 {
                self.paid(&[(Item::Belt, n)], 1);
            }
            let post = self.works.factory.stations[&id].kind == Kind::BeltPost;
            let joining = request.anchor.is_some();
            if joining && !post {
                self.cancel_tool();
            } else {
                self.workshop.conveyor.anchor = Some(id);
                self.note("Aim at next bay or port   ·   Esc keeps this end".into());
            }
            plant.preview(None);
            plant.preview_link(None);
            self.works.sync(plant);
            self.revision += 1;
            Ok(if joining {
                let unit = if n == 1 { "section" } else { "sections" };
                format!("Conveyor connected   ·   {n} {unit}")
            } else if post {
                "Conveyor post selected".into()
            } else {
                format!("Port #{id} selected")
            })
        });
        self.tell_tool(result);
    }

    fn recover_belt(
        &mut self,
        anchor: Option<Id>,
        end: Option<Id>,
        valley: &mut Valley,
        area: Area,
    ) -> Result<String, String> {
        let id = end.ok_or("Aim at a conveyor post or linked station")?;
        let f = &self.works.factory;
        if let Some(start) = anchor
            && start != id
        {
            let link = f
                .links
                .iter()
                .find(|l| {
                    l.kind == LinkKind::Belt
                        && ((l.from, l.to) == (start, id) || (l.from, l.to) == (id, start))
                })
                .ok_or("Select both ends of the same span")?;
            self.works
                .disconnect(area.feet, link.from, link.to, link.kind)?;
            return Ok("Conveyor and cargo recovered".into());
        }
        if f.stations.get(&id).is_none_or(|s| s.kind != Kind::BeltPost)
            || f.links.iter().any(|l| l.from == id || l.to == id)
        {
            return Err("Select the first port, then Q on the other end".into());
        }
        self.works.dismantle(valley, area.feet, id)?;
        self.workshop.conveyor.anchor = None;
        self.target = Target::Air;
        Ok("Conveyor post recovered".into())
    }
}
