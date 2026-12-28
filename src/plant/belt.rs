//! The same centerline drives the placement ghost, clearance, deck and cargo.
//! Endpoints are on axis-aligned sockets. Select a corner by position, so
//! reversing the flow leaves the chosen corridor in place.
use bevy::prelude::*;

pub(crate) const LIFT: f32 = 2.2;
pub(crate) const MIN_ARCH: f32 = 10.;
const SHOULDER: f32 = 0.38;

/// The receiving lip is part of the machine, flush with the end of the
/// conveyor bed. Use the same datum on the cached model and rotated ghost.
pub(super) fn mount(kind: super::StationKind, turns: u8, normal: Vec3) -> Vec3 {
    let size = super::size(kind);
    let extent = if turns % 2 == 1 { size.zyx() } else { size };
    normal * extent * 0.5 + Vec3::Y * super::links::port_height(solfall_sim::LinkKind::Belt)
}

pub(crate) fn axes(a: Vec3, b: Vec3) -> (Vec3, Vec3) {
    let d = b - a;
    let x = Vec3::X * d.x.signum();
    let z = Vec3::Z * d.z.signum();
    if d.x == 0. {
        (z, z)
    } else if d.z == 0. {
        (x, x)
    } else if d.x > 0. {
        (x, z)
    } else {
        (z, x)
    }
}

pub(crate) fn length(a: Vec3, b: Vec3) -> f32 {
    (b.x - a.x).abs() + (b.z - a.z).abs()
}

#[derive(Clone, Copy)]
pub(crate) struct Deck {
    // Two endpoints, five samples of a rounded corner, two arch shoulders.
    points: [Vec3; 9],
    count: usize,
}

impl Deck {
    pub(crate) fn straight(a: Vec3, b: Vec3) -> Self {
        let mut points = [a; 9];
        points[1] = b;
        Self { points, count: 2 }
    }

    pub(crate) fn service(a: Vec3, b: Vec3, leads: Option<[Vec3; 2]>) -> Self {
        let Some([start, end]) = leads else {
            return Self::straight(a, b);
        };
        let mut path = Self::straight(a, start);
        path.push(end);
        path.push(b);
        path
    }

    pub(crate) fn new(a: Vec3, b: Vec3, arch: bool) -> Self {
        if !arch && (a.x == b.x || a.z == b.z) {
            return Self::straight(a, b);
        }
        let mut deck = Self {
            points: [a; 9],
            count: 1,
        };
        let total = length(a, b);
        if total <= 0.001 {
            deck.push(b);
            return deck;
        }
        let mut next_shoulder = [SHOULDER, 1. - SHOULDER].into_iter().peekable();
        let mut previous = a;
        let mut append = |point: Vec3| {
            let t = length(a, point) / total;
            let baseline = |s| a.y + (b.y - a.y) * s;
            if arch {
                let start = length(a, previous) / total;
                while let Some(s) = next_shoulder.next_if(|&s| s <= t) {
                    if s - start > 0.001 && t - s > 0.001 {
                        let shoulder = previous.lerp(point, (s - start) / (t - start));
                        deck.push(shoulder.with_y(baseline(s) + LIFT));
                    }
                }
            }
            let rise = if arch {
                LIFT * (t.min(1. - t) / SHOULDER).clamp(0., 1.)
            } else {
                0.
            };
            deck.push(if point == b {
                b
            } else {
                point.with_y(baseline(t) + rise)
            });
            previous = point;
        };
        if a.x != b.x && a.z != b.z {
            let (out, incoming) = axes(a, b);
            let corner = a + out * (b - a).dot(out);
            let radius = length(a, corner).min(length(corner, b)).min(1.6) * 0.72;
            let first = corner - out * radius;
            let last = corner + incoming * radius;
            for i in 0..=4 {
                let t = i as f32 * 0.25;
                append(first.lerp(corner, t).lerp(corner.lerp(last, t), t));
            }
        }
        append(b);
        deck
    }

    fn push(&mut self, point: Vec3) {
        self.points[self.count] = point;
        self.count += 1;
    }

    pub(crate) fn points(&self) -> &[Vec3] {
        &self.points[..self.count]
    }

    pub(crate) fn spans(self) -> impl Iterator<Item = (Vec3, Vec3)> {
        (1..self.count).map(move |i| (self.points[i - 1], self.points[i]))
    }
}

// The footing stays at the interpolated floor, even on a lifted ramp.
// Keep the middle bay free so an arch can carry the belt over a crossing.
pub(crate) fn foot(a: Vec3, b: Vec3, top: Vec3) -> Option<Vec3> {
    let total = length(a, b).max(0.001);
    let offset = length(a, top);
    let level = a.lerp(b, (offset / total).clamp(0., 1.)).y;
    if top.y > level + 0.1 && (offset - total * 0.5).abs() < 2.2 {
        return None;
    }
    Some(top.with_y(level - super::links::port_height(solfall_sim::LinkKind::Belt)))
}

pub(crate) fn support_count(length: f32) -> u32 {
    ((length / 2.4).ceil() as u32).clamp(1, 192)
}
