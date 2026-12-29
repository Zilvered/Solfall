//! Authored openings with reproducible upland forest, sediment beds and seams.
use super::{
    Node,
    ResourceKind::{self, *},
    geography::*,
};
use bevy::prelude::*;

pub(super) struct Scatter(pub u32);

impl Scatter {
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 * (1. / 16777216.)
    }

    pub fn signed(&mut self) -> f32 {
        self.unit() * 2. - 1.
    }
}

/// Saves and prop variation use the original generator's IDs. Keep the
/// active nodes packed for placement scans, with holes only in the lookup.
#[derive(Default)]
pub(super) struct Layout {
    pub nodes: Vec<Node>,
    by_id: Vec<Option<u32>>,
}

impl Layout {
    pub fn slots(&self) -> usize {
        self.by_id.len()
    }

    pub fn get(&self, id: u32) -> Option<&Node> {
        self.by_id
            .get(id as usize)?
            .map(|i| &self.nodes[i as usize])
    }

    pub fn retired(&self, id: u32) -> bool {
        matches!(self.by_id.get(id as usize), Some(None))
    }

    fn authored(&mut self, kind: ResourceKind, x: f32, z: f32, size: f32) {
        self.add(Some(kind), x, z, size);
        // Five authored patches were removed from the terrace and east bank.
        if matches!(self.slots(), 6 | 8 | 14 | 17 | 47) {
            self.by_id.push(None);
        }
    }

    fn add(&mut self, kind: Option<ResourceKind>, x: f32, z: f32, size: f32) {
        let Some(kind) = kind else {
            self.by_id.push(None);
            return;
        };
        let (capacity, radius, height) = match kind {
            Wood if size < 1. => (12, 0.57, 0.32),
            Wood => (24, 0.095 + size * 0.012, size),
            Resin => (12, 0.18, size),
            Fiber => (16, 0.42, 0.86),
            Stone if size < 0.5 => (32, 0.60, 0.37),
            Stone => (128, size * 0.86, size),
            Sand => (96, 0.86, 0.28),
            Clay => (96, 0.80, 0.38),
            Copper | Iron => (7200, 1.24, size),
            Tin => (1800, 1.04, size),
            Coal => (3600, 1.17, size),
            Water => unreachable!("water is sampled from the riverbed"),
        };
        let id = self.slots() as u32;
        self.by_id.push(Some(self.nodes.len() as u32));
        self.nodes.push(Node {
            id,
            kind,
            position: Vec3::new(x, super::height(x, z), z),
            capacity,
            radius,
            height,
            deep: false,
        });
    }

    /// Generation 2 reuses the full original scatter before changing any ore.
    /// The second set of hand seams north of the terrace remains accessible.
    pub fn split_deposits(&mut self) {
        for node in &mut self.nodes {
            // Beyond the guaranteed starting sites, keep thick veins on
            // level drill pads as industrial deposits throughout the valley.
            if node.kind.drillable() && node.height >= 1.42 && industrial_site(node.position) {
                node.deep = true;
                node.radius = super::SPIRE_RADIUS;
                node.height += 0.58;
                continue;
            }
            node.capacity = match node.kind {
                Copper | Coal => 160,
                Iron => 128,
                Tin => 64,
                _ => continue,
            };
            node.radius *= 0.67;
            node.height = 0.86 + node.height * 0.12;
        }
        // Append IDs only. These snapped sites lie on level ground north
        // of the west mill, outside its floor plan and the starter routes.
        for (kind, x, z, height) in [
            (Copper, -42., -14., 2.35),
            (Iron, -54., -18., 2.2),
            (Tin, -50., -26., 2.25),
            (Coal, -36., -22., 1.95),
        ] {
            self.add(Some(kind), x, z, height);
            let node = self.nodes.last_mut().expect("new deposit");
            node.radius = super::SPIRE_RADIUS;
            node.deep = true;
        }
    }
}

fn industrial_site(position: Vec3) -> bool {
    let p = position.xz();
    let tile = (p * 0.5).round() * 2.;
    if p.length_squared() < 90. * 90. || p.distance_squared(tile) > 0.72 * 0.72 {
        return false;
    }
    let level = super::height(tile.x, tile.y);
    // The LV drill sits on a two-metre bay, with no foundation underneath.
    [-1., 0., 1.].into_iter().all(|x| {
        [-1., 0., 1.].into_iter().all(|z| {
            let y = super::height(tile.x + x, tile.y + z);
            y > super::WATER_Y && (y - level).abs() < 0.17
        })
    })
}

pub(super) fn generate(layout: u8) -> Layout {
    let mut world = Layout::default();
    // Frame the northward view from the home terrace. Leave a straight
    // service aisle from both near veins to the mill and the shallow ford.
    let [copper, iron, tin, coal] = [
        [(-8., -14.), (6., -14.), (-3., -21.), (-15., -22.)],
        [(6., -16.), (-10., -16.), (1., -24.), (-5., -14.)],
        [(-4., -18.), (6., -12.), (-12., -18.), (-7., -24.)],
    ][layout as usize];
    for (kind, (x, z), size) in [
        (Copper, copper, 1.57),
        (Iron, iron, 1.39),
        (Tin, tin, 1.18),
        (Coal, coal, 1.08),
    ] {
        world.authored(kind, x, z, size);
    }
    let shift = (layout as f32 - 1.) * 0.48;
    for (kind, x, z, size) in [
        (Wood, 2.2, -3.3, 0.),
        (Stone, -0.68, -4.6, 0.),
        (Fiber, 3.6, -6.9, 0.),
        (Resin, -5.2, -6.8, 6.8),
        (Wood, 8.6, -7.8, 8.4),
        (Stone, -5.2, -10.4, 0.),
        (Clay, 13.2, -4.5, 0.),
        (Sand, 11.1, -14.8, 0.),
        (Fiber, 10.6, 7.4, 0.),
        (Wood, -3.7, 4.4, 0.),
    ] {
        world.authored(kind, x + shift, z, size);
    }
    for (kind, x, z, size) in [
        (Wood, -17., -14., 11.),
        (Wood, -20., -19., 13.4),
        (Wood, -24., -14., 8.),
        (Wood, -12., -27., 8.7),
        (Wood, -16., -34., 13.1),
        (Resin, 8., -24., 7.6),
        (Wood, 3., -33., 8.6),
        (Wood, -10., -37., 9.),
        (Wood, -16., -37., 8.8),
        (Wood, 11., 18., 10.4),
        (Wood, 13., 23., 7.),
        (Wood, -3., 28., 9.),
        (Stone, -23., -18., 1.37),
        (Stone, -25., -22., 1.61),
        (Clay, 15., 12., 0.),
        (Sand, 15., 3., 0.),
        (Resin, -31., -16., 7.7),
        (Copper, -32., -34., 1.78),
        (Iron, -42., -32., 1.48),
        (Tin, -38., -42., 1.5),
        (Coal, -22., -42., 1.56),
        (Wood, 38., -9., 12.3),
        (Resin, 42., -6., 7.9),
        (Wood, 44., -11., 15.),
        (Copper, 48., -24., 1.64),
        (Iron, 56., -20., 1.8),
        (Sand, 40., 8., 0.),
        (Clay, 38., 2., 0.),
        (Stone, 41., -3., 1.3),
    ] {
        world.authored(kind, x, z, size);
    }

    let mut rng = Scatter(19751 + 10069 * layout as u32);
    // Jittered cells guarantee clearance even at the joins. The edge of
    // the woods follows the contours of the valley rather than the grid.
    for j in -62..62 {
        for i in -62..62 {
            let x = i as f32 * 8. + 4. + 2.45 * rng.signed();
            let z = j as f32 * 8. + 4. + 2.45 * rng.signed();
            if z.abs() < 48. && x.abs() < 61. || z.abs() < 29. && (x - 89.).abs() < 25. {
                continue;
            }
            let d = bank(x, z);
            if d < 1.7 || water(x, z) {
                continue;
            }
            let v = rng.unit();
            let forest = 0.54 * (x * 0.036 - z * 0.047).sin()
                + 0.28 * (x * 0.066 + z * 0.012).cos()
                + 0.22 * (z * 0.10).sin();
            let (kind, size) = if d < 6. && v < 0.46 {
                (Some(if rng.signed() > 0. { Sand } else { Clay }), 0.)
            } else if v < 0.015 && d > 14. {
                let ore = [Copper, Iron, Tin, Coal][(rng.unit() * 4.) as usize];
                (Some(ore), 1.1 + rng.unit() * 0.65)
            } else if v < 0.041 {
                (Some(Stone), 0.62 + 1.03 * rng.unit())
            } else if v < 0.10 {
                // Consume the same draw, even for a retired patch. Only sites
                // passing the slope check below ever received a persistent ID.
                let patch = [None, None, Some(Fiber), Some(Wood)][(rng.unit() * 4.) as usize];
                (patch, 0.)
            } else if v < 0.43 + 0.50 * forest && d > 4. {
                let kind = if rng.unit() < 0.11 { Resin } else { Wood };
                (Some(kind), 5.6 + rng.unit() * 8.6 + 2.6 * forest)
            } else {
                continue;
            };
            // Avoid a floating trunk or unreachable seam on a cliff edge.
            let h = height(x, z);
            if [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)]
                .iter()
                .any(|&(dx, dz)| (height(x + dx, z + dz) - h).abs() > 0.66)
            {
                continue;
            }
            world.add(kind, x, z, size);
        }
    }
    world
}
