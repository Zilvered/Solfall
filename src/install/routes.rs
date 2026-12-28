//! Socket runs. Service lines remain walk-through so a hot steam
//! branch never fences the player in. Belts have a jumpable collision deck.
use super::*;
use crate::plant::{belt, utility};
use solfall_sim::LinkKind;
mod conveyor;
pub(crate) use conveyor::{BeltEnd, BeltRequest};

// Roller centre is 92 mm below the deck and its radius is 78 mm.
const ROLLER_DROP: f32 = 0.17;

/// The two former service layouts are recognized only on restore.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Legacy {
    Inset,
    Tangent,
}

#[derive(Clone, Copy)]
pub(super) struct Run {
    from: Id,
    to: Id,
    kind: LinkKind,
    pub(super) a: Vec3,
    pub(super) b: Vec3,
    rise: f32,
    risers: bool,
    leads: Option<[Vec3; 2]>,
    arch: bool,
}

impl Run {
    pub(super) fn ends_at(self, id: Option<Id>) -> bool {
        id == Some(self.from) || id == Some(self.to)
    }

    fn shares_outlet(self, other: Run) -> bool {
        self.from == other.from && self.kind == other.kind && self.a == other.a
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
        let top = if self.belt() {
            0.45 + if self.arch { belt::LIFT } else { 0. }
        } else {
            0.30
        };
        Block {
            min: self.a.min(self.b) - Vec3::new(0.30, self.rise, 0.30),
            max: self.a.max(self.b) + Vec3::new(0.30, top, 0.30),
        }
    }

    pub(super) fn obstructs(self, b: Block) -> bool {
        // Use the same sampled boxes here and in check_run. A wall that just
        // misses a diagonal line must not invalidate a previously playable save.
        overlap(self.envelope(), b) && self.clearance(b).any(|part| overlap(part, b))
    }

    // Compare only the portion inside the other run's envelope. Test posts
    // as well as spans, in either construction order, even for shared ports.
    fn crosses(self, other: Run) -> bool {
        let bounds = other.envelope();
        overlap(self.envelope(), bounds) && self.clearance(bounds).any(|part| other.obstructs(part))
    }

    fn terminals(self) -> impl Iterator<Item = Block> {
        let (out, incoming) = belt::axes(self.a, self.b);
        [(self.a, out), (self.b, incoming)]
            .into_iter()
            .map(move |(p, axis)| {
                // A conveyor connector is wide across the deck but only the
                // riser's foot extends behind it. A square here would block a
                // legitimate right-angle turn between two faces of a post.
                let radius = if self.belt() {
                    Vec3::new(0.295, 0.44, 0.295) - axis.abs() * (0.295 - 0.112)
                } else {
                    Vec3::new(0.10, 0., 0.10)
                };
                Block {
                    min: p - radius.with_y(self.rise - EPS),
                    max: p + radius,
                }
            })
    }

    fn clear_of_ground(self) -> bool {
        let radius = self.radius();
        // Check both guardrails and the underside of the rollers.
        let depth = if self.belt() { ROLLER_DROP } else { radius.y };
        self.path().spans().all(|(a, b)| {
            let delta = b - a;
            let count = (delta.xz().length() / 0.2).ceil().max(1.) as u32;
            let side = Vec3::Y.cross(delta).normalize_or_zero() * radius.x;
            (0..=count).all(|i| {
                let point = a.lerp(b, i as f32 / count as f32);
                [point, point + side, point - side]
                    .into_iter()
                    .all(|p| valley::height(p.x, p.z) <= point.y - depth)
            })
        })
    }

    fn posts(self, a: Vec3, b: Vec3, lo: f32, hi: f32) -> impl Iterator<Item = Block> {
        let distance = a.distance(b);
        let count = if self.belt() {
            belt::support_count(distance)
        } else {
            ((distance / 2.72).ceil() as u32).clamp(1, 192)
        };
        let first = ((lo * count as f32) as u32).max(1);
        let end = ((hi * count as f32).ceil() as u32 + 1).min(count);
        (first..end).filter_map(move |i| {
            let top = a.lerp(b, i as f32 / count as f32);
            let foot = if self.belt() {
                belt::foot(self.a, self.b, top)?
            } else {
                top - Vec3::Y * self.rise
            };
            let radius = if self.belt() { 0.265 } else { 0.12 };
            Some(Block {
                min: foot - Vec3::new(radius, -EPS, radius),
                max: top + Vec3::new(radius, 0., radius),
            })
        })
    }

    // Short boxes follow diagonal or climbing decks without filling the
    // rectangular region between the two stations.
    pub(super) fn parts(self) -> impl Iterator<Item = Block> {
        self.near(self.envelope())
    }

    pub(super) fn near(self, query: Block) -> impl Iterator<Item = Block> {
        self.boxes(query, false)
    }

    fn clearance(self, query: Block) -> impl Iterator<Item = Block> {
        self.boxes(query, true)
    }

    fn path(self) -> belt::Deck {
        if self.belt() {
            belt::Deck::new(self.a, self.b, self.arch)
        } else {
            belt::Deck::service(self.a, self.b, self.leads)
        }
    }

    fn boxes(self, query: Block, cargo: bool) -> impl Iterator<Item = Block> {
        self.path()
            .spans()
            .flat_map(move |(a, b)| self.leg(a, b, query, cargo))
            .chain(self.terminals().filter(move |_| self.risers))
    }

    // Project a padded query onto the dominant horizontal axis. Restrict
    // enumeration, retaining the original intervals to avoid collision seams.
    fn leg(
        self,
        start: Vec3,
        finish: Vec3,
        query: Block,
        cargo: bool,
    ) -> impl Iterator<Item = Block> {
        let d = finish - start;
        let axis = if d.x.abs() >= d.z.abs() { 0 } else { 2 };
        let a = (query.min[axis] - 0.31 - start[axis]) / d[axis];
        let b = (query.max[axis] + 0.31 - start[axis]) / d[axis];
        let lo = a.min(b).clamp(0., 1.);
        let hi = a.max(b).clamp(0., 1.);
        let count = (d.length() / 0.38).ceil().max(1.) as u32;
        let first = ((lo * count as f32) as u32).saturating_sub(1);
        let end = ((hi * count as f32).ceil() as u32 + 1).min(count);
        let mut radius = self.radius();
        if self.belt() && (d.x == 0. || d.z == 0.) {
            radius[axis] = 0.078;
        }
        let top = if self.belt() && cargo {
            // Reserve the underside of each roller as well as the payload
            // lane. The player's jumpable surface remains at deck height.
            radius.y = ROLLER_DROP;
            radius.with_y(0.36)
        } else {
            radius
        };
        (first..end)
            .map(move |i| {
                let a = start.lerp(finish, i as f32 / count as f32);
                let b = start.lerp(finish, (i + 1) as f32 / count as f32);
                Block {
                    min: a.min(b) - radius,
                    max: a.max(b) + top,
                }
            })
            .chain(self.posts(start, finish, lo, hi))
    }

    pub(super) fn belt(&self) -> bool {
        self.kind == LinkKind::Belt
    }
}

impl Installations {
    fn run(&self, from: Id, to: Id, kind: LinkKind) -> Option<Run> {
        self.span(from, to, kind, None)
    }

    pub(crate) fn service_ports(
        &self,
        from: Id,
        to: Id,
        kind: LinkKind,
    ) -> Option<utility::Connection> {
        utility::connection(self.view(from)?, self.view(to)?, kind)
    }

    fn span(&self, from: Id, to: Id, kind: LinkKind, legacy: Option<Legacy>) -> Option<Run> {
        let source = self.view(from)?;
        let target = self.view(to)?;
        if source.base.xz() == target.base.xz() {
            return None;
        }
        let ((a, b), leads) = if kind == LinkKind::Belt {
            (plant::belt_endpoints(source, target), None)
        } else if let Some(old) = legacy {
            (
                plant::legacy_sockets(source, target, kind, old == Legacy::Inset),
                None,
            )
        } else {
            let line = utility::connection(source, target, kind)?;
            ((line.a, line.b), line.leads())
        };
        Some(Run {
            // Fixed utility brackets sit inside the machine body. Only
            // belts and the previous external fittings need risers.
            risers: kind == LinkKind::Belt || legacy == Some(Legacy::Tangent),
            leads,
            from,
            to,
            kind,
            a,
            b,
            rise: a.y - source.base.y,
            arch: kind == LinkKind::Belt && self.arches.contains(&(from, to)),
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
    }

    /// Validate historical geometry before allowing any recovery. Keep all
    /// belts and the first usable connection to each socket in saved order.
    /// The load worker returns the list without editing the original file.
    pub(super) fn saved_routes(
        &self,
        valley: &Valley,
        area: Area,
    ) -> Result<RecoveredLines, String> {
        let mut recover = Vec::new();
        let mut kept = Vec::with_capacity(self.factory.links.len());
        let mut arches = 0;
        for l in &self.factory.links {
            if l.kind == LinkKind::Belt {
                let belt = self.run(l.from, l.to, l.kind).ok_or("Missing belt ports")?;
                self.check_run(valley, area, belt)?;
                arches += usize::from(belt.arch);
                kept.push(belt);
            }
        }
        if arches != self.arches.len() {
            return Err("Missing conveyor for raised span".into());
        }
        for l in self
            .factory
            .links
            .iter()
            .filter(|l| l.kind != LinkKind::Belt)
        {
            let key = (l.from, l.to, l.kind);
            let run = self
                .run(l.from, l.to, l.kind)
                .ok_or("Missing service ports")?;
            if let Err(reason) = self.check_run(valley, area, run) {
                if ![Legacy::Tangent, Legacy::Inset].into_iter().any(|old| {
                    self.span(l.from, l.to, l.kind, Some(old))
                        .is_some_and(|r| self.check_run(valley, area, r).is_ok())
                }) {
                    return Err(reason);
                }
                recover.push(key);
            } else if !run.clear_of_ground()
                || kept
                    .iter()
                    .any(|&other| run.shares_outlet(other) || run.crosses(other))
            {
                recover.push(key);
            } else {
                kept.push(run);
            }
        }
        Ok(recover)
    }

    fn check_run(&self, valley: &Valley, area: Area, r: Run) -> Result<(), String> {
        let Run { from, to, kind, .. } = r;
        if r.arch && belt::length(r.a, r.b) < belt::MIN_ARCH {
            return Err(format!(
                "Arches need {} m between ports · PgDn for level",
                belt::MIN_ARCH
            ));
        }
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
        if r.belt() {
            if !r.clear_of_ground() {
                return Err("Terrain blocks this route".into());
            }
            // Cargo clearance is reserved for construction, not a solid
            // platform. Saving while stood on a jumpable deck must work.
            let player = Block::new(area.feet + Vec3::Y, Vec3::new(1., 2., 1.));
            if overlap(r.envelope(), player) && r.near(player).any(|p| player_in(area.feet, p)) {
                return Err("Step clear of the belt".into());
            }
            for other in self
                .runs()
                .filter(|other| other.belt() && (other.from, other.to) != (from, to))
            {
                if [r.a, r.b].iter().any(|p| *p == other.a || *p == other.b) {
                    return Err("Port occupied · Route from another side".into());
                }
                if r.crosses(other) {
                    return Err("Another belt crosses this route".into());
                }
            }
        }
        for part in r.clearance(r.envelope()) {
            let p = (part.min + part.max) * 0.5;
            // Posts may sink into the slope. The actual line may not.
            if valley::height(p.x, p.z) > part.max.y - r.radius().y {
                return Err("Terrain blocks this route".into());
            }
            if (area.blocked)(part) {
                return Err("A structure blocks this route".into());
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
        if !self.build_reachable(area.feet, to) {
            return Err("Move closer to the destination".into());
        }
        let run = self
            .run(from, to, kind)
            .ok_or("Connect two different horizontal bays")?;
        self.check_new_run(valley, area, run)?;
        let have = self.factory.inventory.get(item);
        if have < n {
            return Err(format!("Need {} more {}", n - have, item.name()));
        }
        Ok((item, n))
    }

    fn check_new_run(&self, valley: &Valley, area: Area, run: Run) -> Result<(), String> {
        if !run.belt()
            && self.factory.links.iter().any(|l| {
                l.from == run.from
                    && l.kind == run.kind
                    && self
                        .run(l.from, l.to, l.kind)
                        .is_some_and(|other| run.shares_outlet(other))
            })
        {
            return Err(format!(
                "{} port already in use · Route from another side",
                run.kind.name()
            ));
        }
        self.check_run(valley, area, run)?;
        // Check the physical tube as well as its centre and supports.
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
        Ok(())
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
        if !self.build_reachable(feet, from) && !self.build_reachable(feet, to) {
            return Err("Move closer to either station".into());
        }
        self.factory.disconnect(from, to, kind)?;
        if kind == LinkKind::Belt {
            self.arches.remove(&(from, to));
        }
        Ok(())
    }
}
