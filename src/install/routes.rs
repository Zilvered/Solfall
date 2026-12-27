//! Straight socket runs. Service lines remain walk-through so a hot steam
//! branch never fences the player in. Belts have a jumpable collision deck.
use super::*;
use solfall_sim::LinkKind;

#[derive(Clone, Copy)]
pub(super) struct Run {
    from: Id,
    to: Id,
    kind: LinkKind,
    pub(super) a: Vec3,
    pub(super) b: Vec3,
    rise: f32,
    legacy: bool,
}

impl Run {
    pub(super) fn ends_at(self, id: Option<Id>) -> bool {
        id == Some(self.from) || id == Some(self.to)
    }

    fn radius(self) -> Vec3 {
        match self.kind {
            LinkKind::Belt => Vec3::new(0.295, 0.095, 0.295),
            LinkKind::Steam => Vec3::splat(0.15),
            LinkKind::Water => Vec3::splat(0.12),
            LinkKind::Power => Vec3::splat(0.07),
        }
    }

    fn envelope(self) -> Block {
        Block {
            min: self.a.min(self.b) - Vec3::new(0.30, self.rise, 0.30),
            max: self.a.max(self.b) + Vec3::splat(0.30),
        }
    }

    pub(super) fn obstructs(self, b: Block) -> bool {
        // Use the same sampled boxes here and in check_run. A wall that just
        // misses a diagonal line must not invalidate a previously playable save.
        overlap(self.envelope(), b) && self.near(b).any(|part| overlap(part, b))
    }

    // Compare only the portion inside the other run's envelope. Test posts
    // as well as spans, in either construction order, even for shared ports.
    fn crosses(self, other: Run) -> bool {
        let bounds = other.envelope();
        overlap(self.envelope(), bounds)
            && (self.near(bounds).any(|part| other.obstructs(part))
                || (self.belt() && self.terminals().any(|p| other.obstructs(p)))
                || (other.belt() && other.terminals().any(|p| self.obstructs(p))))
    }

    fn terminals(self) -> impl Iterator<Item = Block> {
        let radius = if self.belt() { 0.112 } else { 0.10 };
        [self.a, self.b].into_iter().map(move |p| Block {
            min: p - Vec3::new(radius, self.rise - EPS, radius),
            max: p + Vec3::new(radius, 0., radius),
        })
    }

    fn clear_of_ground(self) -> bool {
        let delta = self.b - self.a;
        let count = (delta.xz().length() / 0.2).ceil().max(1.) as u32;
        let radius = self.radius().y;
        let side = Vec3::Y.cross(delta).normalize_or_zero() * radius;
        (0..=count).all(|i| {
            let point = self.a.lerp(self.b, i as f32 / count as f32);
            [point, point + side, point - side]
                .into_iter()
                .all(|p| valley::height(p.x, p.z) <= point.y - radius)
        })
    }

    fn posts(self, lo: f32, hi: f32) -> impl Iterator<Item = Block> {
        let spacing = if self.belt() { 2.4 } else { 2.72 };
        let count = ((self.a.distance(self.b) / spacing).ceil() as u32).clamp(1, 192);
        let first = ((lo * count as f32) as u32).max(1);
        let end = ((hi * count as f32).ceil() as u32 + 1).min(count);
        (first..end).map(move |i| {
            let top = self.a.lerp(self.b, i as f32 / count as f32);
            let radius = if self.belt() { 0.265 } else { 0.12 };
            Block {
                min: top - Vec3::new(radius, self.rise - EPS, radius),
                max: top + Vec3::new(radius, 0., radius),
            }
        })
    }

    // Short boxes follow diagonal or climbing decks without filling the
    // rectangular region between the two stations.
    pub(super) fn parts(self) -> impl Iterator<Item = Block> {
        self.near(self.envelope())
    }

    // Project a padded query onto the dominant horizontal axis. Restrict
    // enumeration, retaining the original intervals to avoid collision seams.
    pub(super) fn near(self, query: Block) -> impl Iterator<Item = Block> {
        let d = self.b - self.a;
        let axis = if d.x.abs() >= d.z.abs() { 0 } else { 2 };
        let a = (query.min[axis] - 0.31 - self.a[axis]) / d[axis];
        let b = (query.max[axis] + 0.31 - self.a[axis]) / d[axis];
        let lo = a.min(b).clamp(0., 1.);
        let hi = a.max(b).clamp(0., 1.);
        let count = (d.length() / 0.38).ceil().max(1.) as u32;
        let first = ((lo * count as f32) as u32).saturating_sub(1);
        let end = ((hi * count as f32).ceil() as u32 + 1).min(count);
        let radius = self.radius();
        (first..end)
            .map(move |i| {
                let a = self.a.lerp(self.b, i as f32 / count as f32);
                let b = self.a.lerp(self.b, (i + 1) as f32 / count as f32);
                Block {
                    min: a.min(b) - radius,
                    max: a.max(b) + radius,
                }
            })
            .chain(self.posts(lo, hi))
            .chain(
                self.terminals()
                    .filter(move |_| !self.belt() && !self.legacy),
            )
    }

    pub(super) fn belt(&self) -> bool {
        self.kind == LinkKind::Belt
    }
}

impl Installations {
    fn run(&self, from: Id, to: Id, kind: LinkKind) -> Option<Run> {
        self.span(from, to, kind, false)
    }

    fn span(&self, from: Id, to: Id, kind: LinkKind, legacy: bool) -> Option<Run> {
        let view = |id| {
            let (base, turns) = self.pose(id)?;
            Some(Preview {
                kind: self.factory.stations[&id].kind,
                base,
                turns,
                valid: true,
            })
        };
        let source = view(from)?;
        let target = view(to)?;
        if source.base.xz() == target.base.xz() {
            return None;
        }
        let (a, b) = plant::sockets(source, target, kind, legacy || kind == LinkKind::Belt);
        Some(Run {
            legacy,
            from,
            to,
            kind,
            a,
            b,
            rise: a.y - source.base.y,
        })
    }

    pub(super) fn nearby_belts(&self, b: Block) -> impl Iterator<Item = Block> + '_ {
        self.factory
            .links
            .iter()
            .filter(|l| l.kind == LinkKind::Belt)
            .filter_map(|l| self.run(l.from, l.to, l.kind))
            .filter(move |r| overlap(r.envelope(), b))
            .flat_map(move |r| r.near(b))
            .filter(move |&part| overlap(part, b))
    }

    pub(super) fn runs(&self) -> impl Iterator<Item = Run> + '_ {
        self.factory
            .links
            .iter()
            .filter_map(|l| self.run(l.from, l.to, l.kind))
            .chain(
                self.legacy_runs
                    .iter()
                    .filter_map(|&(from, to, kind)| self.span(from, to, kind, true)),
            )
    }

    /// True only when this line needs the old envelope to remain clear.
    pub(super) fn check_saved_run(
        &self,
        valley: &Valley,
        area: Area,
        from: Id,
        to: Id,
        kind: LinkKind,
    ) -> Result<bool, String> {
        let r = self
            .run(from, to, kind)
            .ok_or("Connect two different horizontal bays")?;
        self.check_run(valley, area, r)
            .map(|_| false)
            .or_else(|reason| {
                if r.belt() {
                    return Err(reason);
                }
                // A railing under an old high pipe, for example, may now be
                // where the external riser sits. Still check the whole old run.
                let old = self.span(from, to, kind, true).ok_or("Missing route")?;
                self.check_run(valley, area, old)
                    .map(|_| true)
                    .map_err(|_| reason)
            })
    }

    fn check_run(&self, valley: &Valley, area: Area, r: Run) -> Result<(), String> {
        let Run { from, to, kind, .. } = r;
        // Splitters and mergers may share a terminal but a second belt
        // cannot run backward down the same physical deck.
        if kind == LinkKind::Belt
            && self
                .factory
                .links
                .iter()
                .any(|l| l.kind == kind && l.from == to && l.to == from)
        {
            return Err("A belt already occupies this span".into());
        }
        for &id in self.factory.stations.keys() {
            if id != from && id != to && self.bounds(id).is_some_and(|b| r.obstructs(b)) {
                return Err("A station blocks this route".into());
            }
        }
        let start = self.deposits.get(&from);
        let end = self.deposits.get(&to);
        let lo = r.envelope().min.xz();
        let hi = r.envelope().max.xz();
        for n in valley.nodes() {
            let q = n.position.xz();
            if q.distance_squared(q.clamp(lo, hi)) > 2. * n.radius * n.radius
                || Some(&n.id) == start
                || Some(&n.id) == end
            {
                continue;
            }
            if r.obstructs(n.block()) && valley.remaining(n.id) > 0 {
                return Err(format!(
                    "Clear the {} along this route",
                    n.kind.item().name()
                ));
            }
        }
        let belts: Vec<_> = if r.belt() {
            self.runs()
                .filter(|&other| {
                    other.belt()
                        && !other.ends_at(Some(from))
                        && !other.ends_at(Some(to))
                        && overlap(other.envelope(), r.envelope())
                })
                .collect()
        } else {
            Vec::new()
        };
        for part in r.parts() {
            let p = (part.min + part.max) * 0.5;
            // Posts may sink into the slope. The actual line may not.
            if valley::height(p.x, p.z) > part.max.y - r.radius().y {
                return Err("Terrain blocks this route".into());
            }
            if (area.blocked)(part) {
                return Err("A structure blocks this route".into());
            }
            if r.belt() {
                if player_in(area.feet, part) {
                    return Err("Step clear of the belt".into());
                }
                if belts.iter().any(|&other| other.obstructs(part)) {
                    return Err("Another belt crosses this route".into());
                }
            }
        }
        Ok(())
    }

    /// The first end is picked in reach, then the player may walk to the
    /// destination. Requiring both ends to remain close would limit line length.
    pub fn quote_link(
        &self,
        valley: &Valley,
        area: Area,
        from: Id,
        to: Id,
        kind: LinkKind,
    ) -> Result<(solfall_sim::Item, u32), String> {
        let (item, n) = self.factory.link_cost(from, to, kind)?;
        if !self.reachable(area.feet, to) {
            return Err("Move closer to the destination".into());
        }
        let run = self
            .run(from, to, kind)
            .ok_or("Connect two different horizontal bays")?;
        self.check_run(valley, area, run)?;
        // Enforce new utility clearance at placement, not on restore. Older
        // workshops could cross lines and must still open for rerouting.
        // Belt-to-belt rules (including junctions) live in check_run.
        if !run.belt() && !run.clear_of_ground() {
            return Err("Terrain blocks this route".into());
        }
        for other in self.runs() {
            if !(run.belt() && other.belt()) && run.crosses(other) {
                return Err(format!(
                    "{} blocks this route · Change the path",
                    other.kind.name()
                ));
            }
        }
        let have = self.factory.inventory.get(item);
        if have < n {
            return Err(format!("Need {} more {}", n - have, item.name()));
        }
        Ok((item, n))
    }

    pub fn can_connect(
        &self,
        valley: &Valley,
        area: Area,
        from: Id,
        to: Id,
        kind: LinkKind,
    ) -> Result<(), String> {
        self.quote_link(valley, area, from, to, kind).map(|_| ())
    }

    pub fn connect(
        &mut self,
        valley: &Valley,
        area: Area,
        from: Id,
        to: Id,
        kind: LinkKind,
    ) -> Result<(), String> {
        self.can_connect(valley, area, from, to, kind)?;
        self.factory.connect(from, to, kind)
    }

    pub fn disconnect(
        &mut self,
        feet: Vec3,
        from: Id,
        to: Id,
        kind: LinkKind,
    ) -> Result<(), String> {
        if !self.reachable(feet, from) && !self.reachable(feet, to) {
            return Err("Move closer to either station".into());
        }
        self.factory.disconnect(from, to, kind)?;
        self.legacy_runs.remove(&(from, to, kind));
        Ok(())
    }
}
