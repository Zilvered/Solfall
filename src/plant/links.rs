//! Connection meshes and cargo placement use identical piecewise-linear
//! centerlines. The simulation supplies dispatch, arrival and queue order.
use super::{Run, belt, geometry::*};
use bevy::prelude::*;
use solfall_sim::{Item, LinkKind};

#[derive(Clone, Copy)]
pub(super) enum Path<'a> {
    Direct([V; 2]),
    Deck(belt::Deck),
    Via(&'a [V]),
}

impl Path<'_> {
    pub(super) fn between(kind: LinkKind, a: V, b: V, arch: bool) -> Self {
        if kind == LinkKind::Belt && (arch || (a.x != b.x && a.z != b.z)) {
            Self::Deck(belt::Deck::new(a, b, arch))
        } else {
            Self::Direct([a, b])
        }
    }

    pub fn points(&self) -> &[V] {
        match self {
            Self::Direct(p) => p,
            Self::Deck(deck) => deck.points(),
            Self::Via(p) => p,
        }
    }

    pub fn cargo(self, run: &Run, tick: u64) -> impl Iterator<Item = (Item, Transform)> {
        let length = self
            .points()
            .windows(2)
            .map(|p| p[0].distance(p[1]))
            .sum::<f32>();
        // A staging post has an exposed turntable. Carry the parcel all
        // the way to its center and leave from that same point. An occupied
        // table, like a machine inlet, queues parcels outside the opening.
        let table = super::size(solfall_sim::StationKind::BeltPost).x * 0.5;
        let margin = 0.16_f32.min(length * 0.25);
        let from = if run.from_post { -table } else { margin };
        let to = if run.onto_post {
            length + table
        } else {
            length - margin
        };
        let mut stop = to;
        run.cargo.iter().filter_map(move |c| {
            let elapsed = tick.saturating_sub(c.dispatched);
            let duration = c.arrival.saturating_sub(c.dispatched).max(1);
            let fraction = (elapsed as f32 / duration as f32).min(1.);
            let s = (from + (to - from) * fraction).min(stop);
            // Maintain a queue when a receiver has no free space.
            stop = (s - 0.39).max(0.);
            if s < 0. || s > length {
                let p = self.points();
                let last = p.len() - 1;
                let (port, direction, offset) = if s < 0. {
                    (p[0], p[1] - p[0], s)
                } else {
                    (p[last], p[last] - p[last - 1], s - length)
                };
                let frame = Segment::new(port, port + direction.with_y(0.))?;
                return Some((c.item, frame.parcel(offset)));
            }
            let mut offset = s;
            for ends in self.points().windows(2) {
                let frame = Segment::new(ends[0], ends[1])?;
                if offset <= frame.length + 0.0001 {
                    return Some((c.item, frame.parcel(offset)));
                }
                offset -= frame.length;
            }
            None
        })
    }
}

pub(super) fn port_height(kind: LinkKind) -> f32 {
    match kind {
        LinkKind::Water => 0.41,
        LinkKind::Steam => 1.39,
        LinkKind::Power => 1.74,
        LinkKind::Belt => 0.74,
    }
}

fn belt_terminal(g: &mut Shape, p: V, toward: V, outlet: bool) {
    let base = p - V::Y * port_height(LinkKind::Belt);
    let out = (toward - p).with_y(0.).try_normalize().unwrap_or(V::Z);
    let q = Quat::from_rotation_arc(V::Z, out);
    g.rod(base + V::Y * 0.102, p - V::Y * 0.08, 0.054, IRON);
    g.disc(base + V::Y * 0.139, V::Y, 0.112, 0.101, IRON);
    g.disc(base + V::Y * 0.196, V::Y, 0.105, 0.031, STEEL);
    // A full-width letterbox seats against the casing, even when its
    // neighbour is in the very next bay. Leave the parcel lane open.
    let depth = (p.distance(toward) * 0.22).min(0.075);
    let face = p + out * (depth * 0.5);
    let enamel = if outlet { 0xffc047 } else { 0x42d9d2 };
    for side in [-1., 1.] {
        let post = face + q * V::new(side * 0.258, 0.17, 0.);
        g.box_q(post, V::new(0.074, 0.43, depth), q, DEEP);
        g.box_q(
            post + out * (depth * 0.5),
            V::new(0.044, 0.27, 0.005),
            q,
            enamel,
        );
    }
    g.box_q(face + V::Y * 0.41, V::new(0.59, 0.06, depth), q, enamel);
}

struct Segment {
    p: V,
    q: Quat,
    length: f32,
}

impl Segment {
    fn new(a: V, b: V) -> Option<Self> {
        let axis = (b - a).try_normalize()?;
        let right = V::Y.cross(axis).try_normalize().unwrap_or(V::X);
        let up = axis.cross(right);
        let q = Quat::from_mat3(&Mat3::from_cols(right, up, axis));
        Some(Self {
            p: a,
            q,
            length: a.distance(b),
        })
    }

    fn point(&self, x: f32, y: f32, z: f32) -> V {
        self.p + self.q * V::new(x, y, z)
    }

    fn parcel(&self, z: f32) -> Transform {
        Transform {
            translation: self.point(0., 0.009, z),
            rotation: self.q,
            scale: V::splat(0.31),
        }
    }

    fn belt(&self, g: &mut Shape, from: V, to: V) -> (V, Shape) {
        let mid = self.length * 0.5;
        let q = self.q;
        let deck = IRON;
        g.box_q(
            self.point(0., -0.051, mid),
            V::new(0.456, 0.102, self.length),
            q,
            deck,
        );
        for sign in [-1., 1.] {
            g.box_q(
                self.point(0.258 * sign, -0.034, mid),
                V::new(0.074, 0.183, self.length),
                q,
                DEEP,
            );
            g.box_q(
                self.point(0.258 * sign, 0.064, mid),
                V::new(0.076, 0.022, self.length),
                q,
                STEEL,
            );
        }
        // Thin repeated details on long cross-valley spans. Neither route
        // length nor a bad imported coordinate should drive unbounded loops.
        let supports = belt::support_count(self.length);
        for j in 0..=supports {
            let z = self.length * (j as f32 / supports as f32);
            g.disc(self.point(0., -0.092, z), q * V::X, 0.078, 0.601, STEEL);
            if j == 0 || j == supports {
                continue;
            }
            let top = self.point(0., 0., z);
            if let Some(foot) = belt::foot(from, to, top) {
                let height = (top.y - foot.y - 0.10).max(0.04);
                g.slab(
                    foot + V::Y * (height * 0.5),
                    V::new(0.098, height, 0.104),
                    IRON,
                );
                g.slab(foot + V::Y * 0.037, V::new(0.527, 0.074, 0.216), DEEP);
                if height > 0.9 {
                    g.slab(
                        foot + V::Y * (height - 0.15),
                        V::new(0.13, 0.08, 0.13),
                        BRASS,
                    );
                }
            }
        }
        // Fixed high-contrast chevrons stay readable when the line is idle or
        // full. The side markings remain visible under a queue of cargo.
        let count = ((self.length / 1.15).round() as usize).clamp(1, 256);
        let spacing = self.length / count as f32;
        let run = (spacing * 0.4).min(0.32);
        for j in 0..count {
            let z = spacing * (j as f32 + 0.5);
            let tip = self.point(0., 0.0075, z + run * 0.3);
            let edge = q * V::Z * (run * 0.35);
            for sign in [-1., 1.] {
                let wing = self.point(0.175 * sign, 0.0075, z - run * 0.3);
                if sign < 0. {
                    g.face(wing - edge, wing, tip, tip - edge, 0xffcf56);
                } else {
                    g.face(tip - edge, tip, wing, wing - edge, 0xffcf56);
                }
                let x = sign * 0.297;
                let middle = self.point(x, -0.035, z + run * 0.3);
                for dy in [-0.075, 0.075] {
                    let tail = self.point(x, -0.035 + dy, z - run * 0.3);
                    if sign * dy > 0. {
                        g.face(tail - edge, tail, middle, middle - edge, 0xffcf56);
                    } else {
                        g.face(middle - edge, middle, tail, tail - edge, 0xffcf56);
                    }
                }
            }
        }
        let mut treads = Shape::default();
        let n = ((self.length / 0.41).ceil() as usize).clamp(1, 1024);
        let pitch = self.length / n as f32;
        for j in 0..n {
            let z = j as f32 * pitch;
            treads.box_q(
                self.point(0., 0.003, z),
                V::new(0.425, 0.006, 0.026_f32.min(pitch * 0.18)),
                q,
                STEEL,
            );
        }
        (q * V::Z * pitch, treads)
    }

    fn service(&self, y: &mut Shape, kind: LinkKind) {
        let (r, material, trim) = match kind {
            LinkKind::Water => (0.084, 0x397688, 0x8fcac5),
            LinkKind::Steam => (0.105, BAND, COPPER),
            LinkKind::Power => (0.046, DARK, BRASS),
            LinkKind::Belt => unreachable!(),
        };
        let axis = self.q * V::Z;
        let n = ((self.length / 2.72).ceil() as usize).clamp(1, 192);
        let pitch = self.length / n as f32;
        let face = axis.with_y(0.).try_normalize().unwrap_or(axis);
        let sleeve = (pitch * 0.38).min(0.095);
        let sides = if kind == LinkKind::Power { 6 } else { 12 };
        for j in 0..n {
            let p = self.p + axis * (pitch * j as f32);
            // Inset both collars into the run. Even adjacent machines on
            // different levels get a flush cap instead of a protruding rod.
            y.sweep(
                p,
                axis,
                face,
                sides,
                &[
                    (0., 0., IRON),
                    (0., r * 1.42, IRON),
                    (sleeve * 0.42, r * 1.42, IRON),
                    (sleeve, r * 1.42, trim),
                    (sleeve, r, IRON),
                    (pitch - sleeve, r, material),
                    (pitch - sleeve, r * 1.42, IRON),
                    (pitch - sleeve * 0.42, r * 1.42, trim),
                    (pitch, r * 1.42, IRON),
                    (pitch, 0., IRON),
                ],
            );
            if j > 0 {
                let base = p - V::Y * port_height(kind);
                y.rod(base, p, 0.038, STEEL);
                y.slab(base + V::Y * 0.034, V::new(0.24, 0.068, 0.24), IRON);
            }
        }
    }
}

pub(super) struct Line {
    pub frame: Shape,
    pub treads: Vec<(V, Shape)>,
}

pub(super) fn build(kind: LinkKind, points: &[V]) -> Line {
    let mut frame = Shape::default();
    let mut treads = Vec::new();
    let [first, .., last] = points else {
        return Line { frame, treads };
    };
    if kind == LinkKind::Belt {
        belt_terminal(&mut frame, *first, points[1], true);
        belt_terminal(&mut frame, *last, points[points.len() - 2], false);
        for &joint in &points[1..points.len() - 1] {
            frame.disc(joint - V::Y * 0.059, V::Y, 0.293, 0.112, IRON);
        }
    }
    for p in points.windows(2) {
        let Some(segment) = Segment::new(p[0], p[1]) else {
            continue;
        };
        if kind == LinkKind::Belt {
            treads.push(segment.belt(&mut frame, *first, *last));
        } else {
            segment.service(&mut frame, kind);
        }
    }
    Line { frame, treads }
}

/// Fallback only. Production cargo can consume Plant::cargo_poses instead.
pub(super) fn parcel(item: Item) -> Shape {
    use Item::*;
    let mut y = Shape::default();
    let color = match item {
        Copper | RawCopper | CopperWire | CrushedCopper => COPPER,
        Steel | SteelPlate | Iron | RawIron | Tin | RawTin => STEEL,
        Coal | Charcoal | CoalDust => DARK,
        RedSample => RED,
        GreenSample => LIP,
        _ => WOOD,
    };
    y.slab(V::Y * 0.27, V::new(0.869, 0.54, 0.942), color);
    y.slab(V::Y * 0.279, V::new(0.144, 0.568, 0.957), BRASS);
    y
}
