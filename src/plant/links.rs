//! Connection meshes and cargo placement use identical piecewise-linear
//! centerlines. The simulation supplies dispatch, arrival and queue order.
use super::{Run, geometry::*};
use bevy::prelude::*;
use solfall_sim::{Item, LinkKind};

#[derive(Clone, Copy)]
pub(super) enum Path<'a> {
    Direct([V; 2]),
    Via(&'a [V]),
}

impl Path<'_> {
    pub fn points(&self) -> &[V] {
        match self {
            Self::Direct(p) => p,
            Self::Via(p) => p,
        }
    }

    pub fn cargo(self, run: &Run, tick: u64) -> impl Iterator<Item = (Item, Transform)> {
        let length = self
            .points()
            .windows(2)
            .map(|p| p[0].distance(p[1]))
            .sum::<f32>();
        let mut stop = (length - 0.161).max(length * 0.5);
        run.cargo.iter().filter_map(move |c| {
            let elapsed = tick.saturating_sub(c.dispatched);
            let duration = c.arrival.saturating_sub(c.dispatched).max(1);
            let fraction = (elapsed as f32 / duration as f32).min(1.);
            let margin = 0.16_f32.min(length * 0.25);
            let s = (margin + (length - margin * 2.) * fraction).min(stop);
            // Maintain a queue when a receiver has no free space.
            stop = (s - 0.39).max(0.);
            let mut offset = s;
            for ends in self.points().windows(2) {
                let frame = Segment::new(ends[0], ends[1])?;
                if offset <= frame.length + 0.0001 {
                    let pose = Transform {
                        translation: frame.point(0., 0.009, offset),
                        rotation: frame.q,
                        scale: V::splat(0.31),
                    };
                    return Some((c.item, pose));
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
        LinkKind::Power => 1.57,
        LinkKind::Belt => 0.74,
    }
}

// A terminal riser seats the end coupling on the base, even at an open
// machine like the drill where an incoming cable could hit a moving shaft.
fn terminal(g: &mut Shape, p: V, kind: LinkKind) {
    let base = p - V::Y * port_height(kind);
    let (radius, color) = match kind {
        LinkKind::Steam => (0.079, BAND),
        LinkKind::Power => (0.043, DARK),
        LinkKind::Water => (0.069, 0x397688),
        LinkKind::Belt => (0.054, IRON),
    };
    let top = if kind == LinkKind::Belt {
        p - V::Y * 0.08
    } else {
        p
    };
    g.rod(base + V::Y * 0.102, top, radius, color);
    g.disc(base + V::Y * 0.139, V::Y, 0.112, 0.101, IRON);
    g.disc(base + V::Y * 0.196, V::Y, 0.105, 0.031, STEEL);
    if kind != LinkKind::Belt {
        g.disc(top - V::Y * 0.15, V::Y, radius * 1.2, 0.048, BRASS);
    }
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

    fn belt(&self, g: &mut Shape) -> (V, Shape) {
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
        let supports = ((self.length / 2.4).ceil() as usize).clamp(1, 192);
        for j in 0..=supports {
            let z = self.length * (j as f32 / supports as f32);
            g.disc(self.point(0., -0.092, z), q * V::X, 0.078, 0.601, STEEL);
            if j == 0 || j == supports {
                continue;
            }
            let p = self.point(0., -0.123, z);
            g.slab(p - V::Y * 0.301, V::new(0.098, 0.612, 0.104), IRON);
            g.slab(p - V::Y * 0.578, V::new(0.527, 0.074, 0.216), DEEP);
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
            if j % 4 == 0 {
                // Two flush strips between 6 mm treads and a load at 9 mm.
                let left = self.point(-0.129, 0.0075, z);
                let right = self.point(0.129, 0.0075, z);
                let d = q * V::Z * 0.022_f32.min(pitch * 0.09);
                let tip = self.point(0., 0.0075, z + pitch * 0.20) - d;
                treads.face(left, left + d, tip + d, tip, BRASS);
                treads.face(tip, tip + d, right + d, right, BRASS);
            }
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
        y.rod(self.p, self.p + axis * self.length, r, material);
        for j in 0..=n {
            let p = self.p + axis * (pitch * j as f32);
            y.disc(p, axis, r * 1.42, 0.144, IRON);
            y.disc(p, axis, r * 1.461, 0.082, trim);
            if j > 0 && j < n {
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
    if let [first, .., last] = points {
        terminal(&mut frame, *first, kind);
        terminal(&mut frame, *last, kind);
    }
    for p in points.windows(2) {
        let Some(segment) = Segment::new(p[0], p[1]) else {
            continue;
        };
        if kind == LinkKind::Belt {
            treads.push(segment.belt(&mut frame));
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
