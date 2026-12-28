//! Quote one click as one purchase, including a new post if the free end
//! snaps to terrain. Only the first ground click buys an unconnected post.
use super::*;
use solfall_sim::{Item, LinkKind::Belt, StationKind::BeltPost, Study};

#[derive(Clone, Copy)]
pub(crate) enum BeltEnd {
    Station(Id),
    Ground(Vec3),
}

#[derive(Clone, Copy)]
pub(crate) struct BeltRequest {
    pub anchor: Option<Id>,
    pub end: BeltEnd,
    pub reverse: bool,
    pub arch: bool,
}

impl BeltRequest {
    fn ordered<T>(self, a: T, b: T) -> (T, T) {
        if self.reverse { (b, a) } else { (a, b) }
    }
}

pub(crate) struct BeltQuote {
    pub existing: Option<Id>,
    pub post: Option<Preview>,
    pub ports: Option<(Vec3, Vec3)>,
    pub cost: Result<u32, String>,
}

impl Installations {
    pub(super) fn view(&self, id: Id) -> Option<Preview> {
        let (base, turns) = self.pose(id)?;
        Some(Preview {
            kind: self.factory.stations[&id].kind,
            base,
            turns,
            valid: true,
        })
    }

    pub(crate) fn quote_belt(
        &self,
        valley: &Valley,
        area: Area,
        request: BeltRequest,
    ) -> BeltQuote {
        let (existing, ghost, tile, site) = match request.end {
            BeltEnd::Station(id) => (Some(id), self.view(id), None, Ok(())),
            BeltEnd::Ground(point) => {
                let (fit, site) = self.plan(valley, area, BeltPost, point, 0, None);
                // The small post is narrower than its grid bay. Snapping a
                // second time inside that bay resumes the existing endpoint.
                if let Some(id) = self.factory.station_at(fit.tile)
                    && self.factory.stations[&id].kind == BeltPost
                {
                    (Some(id), self.view(id), None, Ok(()))
                } else {
                    (None, Some(fit.ghost), Some(fit.tile), site)
                }
            }
        };
        let mut ports = None;
        let cost = (|| {
            let end = ghost.ok_or("Select the endpoint again")?;
            if let Some(id) = existing
                && !self.build_reachable(area.feet, id)
            {
                return Err("Move closer to the endpoint".into());
            }
            let post = if existing.is_none() {
                BeltPost.cost()[0].1
            } else {
                0
            };
            let Some(anchor) = request.anchor else {
                site?;
                let send = end.kind.can_send(Belt);
                let receive = end.kind.can_receive(Belt);
                if !send && !receive {
                    return Err("No conveyor port · Choose industrial equipment or ground".into());
                }
                let compatible = if request.reverse { receive } else { send };
                if !compatible {
                    return Err("Opposite port · F to reverse".into());
                }
                if !self.factory.progress.researched(Study::MaterialHandling) {
                    return Err("Study Material Handling first".into());
                }
                return Ok(post);
            };
            let start = self.view(anchor).ok_or("Select a new start")?;
            if start.base.xz() == end.base.xz() {
                return Err("Aim at another bay or machine port".into());
            }
            let (source, target) = request.ordered(start, end);
            let (a, b) = plant::belt_endpoints(source, target);
            ports = Some((a, b));
            site?;
            // Station IDs start at one. Zero represents a ghost for geometry
            // only, never a station inserted into the live simulation.
            let (from, to) = request.ordered(anchor, existing.unwrap_or(0));
            let (_, sections) = if let Some(tile) = tile {
                self.factory.post_link_cost(anchor, tile, request.reverse)?
            } else {
                self.factory.link_cost(from, to, Belt)?
            };
            let run = Run {
                from,
                to,
                kind: Belt,
                a,
                b,
                rise: a.y - source.base.y,
                risers: true,
                leads: None,
                arch: request.arch,
            };
            self.check_new_run(valley, area, run)?;
            let total = post + sections;
            let have = self.factory.inventory.get(Item::Belt);
            if have < total {
                let missing = total - have;
                let unit = if missing == 1 { "section" } else { "sections" };
                return Err(format!("Need {missing} more belt {unit} · {total} total"));
            }
            Ok(total)
        })();
        BeltQuote {
            existing,
            post: ghost.filter(|_| existing.is_none()),
            ports,
            cost,
        }
    }

    /// Recheck the free end, cost and clearance at confirmation. Both the
    /// price and direction come from the simulation's own link checks.
    pub(crate) fn lay_belt(
        &mut self,
        valley: &mut Valley,
        area: Area,
        request: BeltRequest,
    ) -> Result<Id, String> {
        let quote = self.quote_belt(valley, area, request);
        quote.cost?;
        let end = match quote.existing {
            Some(id) => id,
            None => {
                let post = quote.post.ok_or("Aim at ground or a deck")?;
                self.place(valley, area, BeltPost, post.base, 0)?
            }
        };
        if let Some(anchor) = request.anchor {
            let (from, to) = request.ordered(anchor, end);
            if let Err(reason) = self.factory.connect(from, to, Belt) {
                if quote.existing.is_none() {
                    self.dismantle(valley, area.feet, end)?;
                }
                return Err(reason);
            }
            if request.arch {
                self.arches.insert((from, to));
            }
        }
        Ok(end)
    }
}
