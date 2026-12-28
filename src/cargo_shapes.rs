//! Emit a single opaque, flat-faced cargo mesh.
//! Footprint fits a unit square. +Y is up. Center the root on the belt deck.
//! The same faces feed the conveyor renderer and inventory icons.

use crate::palette::{BAND, BRASS, COPPER, DEEP, EDGE, IRON, LIP, OXIDE, RED, STEEL, TEAL};
use solfall_sim::Item;
use std::f32::consts::{FRAC_PI_2, TAU};

type P = [f32; 3];
type Grid = [i16; 3];

const TIN: u32 = 0xb0c0b9;
const HOST: u32 = 0x8b4930;
const SEAM: u32 = 0xde924f;
const TIN_ROCK: u32 = 0x81705b;
const ORE: u32 = 0x934e38;
const COKE: u32 = 0x424b57;
const CHAR: u32 = 0x484a46;
const SLATE: u32 = 0x696c6c;
const WOOD: u32 = 0x8b5739;
const CUT: u32 = 0xc18d56;
const STRAW: u32 = 0xc6a366;
const PAPER: u32 = 0xd1c3a5;
const GLASS: u32 = 0x7ca49e;
const GREEN: u32 = 0x39775a;
const GRAPHITE: u32 = 0x344250;

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
    Z,
}
use Axis::*;

// Map the cross section (u,v) and its axial position w into a right-handed frame.
impl Axis {
    fn point(self, center: Grid, u: f32, v: f32, w: f32) -> P {
        let delta = match self {
            X => [w, u, v],
            Y => [u, w, -v],
            Z => [u, v, w],
        };
        std::array::from_fn(|i| (center[i] as f32 + delta[i]) * 0.01)
    }
}

struct Mesh<F>(F);

impl<F: FnMut(P, P, P, u32)> Mesh<F> {
    fn quad(&mut self, a: P, b: P, c: P, d: P, color: u32) {
        (self.0)(a, b, c, color);
        (self.0)(a, c, d, color);
    }

    // Strip of stations [x, low, high]. Successive stations make one convex cell.
    // Duplicate ends are avoided so the cutouts survive backface culling.
    fn strip(&mut self, axis: Axis, center: Grid, depth: i16, stations: &[Grid], color: u32) {
        let face = |[u, lo, hi]: Grid| {
            let p = |v: i16, side: f32| {
                axis.point(center, u as f32, v as f32, side * depth as f32 * 0.5)
            };
            [p(lo, -1.), p(hi, -1.), p(hi, 1.), p(lo, 1.)]
        };
        let mut a = face(stations[0]);
        self.quad(a[0], a[3], a[2], a[1], color);
        for &station in &stations[1..] {
            let b = face(station);
            for i in 0..4 {
                let j = (i + 1) % 4;
                self.quad(a[i], a[j], b[j], b[i], color);
            }
            a = b;
        }
        self.quad(a[0], a[1], a[2], a[3], color);
    }

    // Taper and skew the multi-layered host and its seams together. Each point
    // keeps its deck height. The back edge is set in from the main face.
    fn rock(&mut self, depth: i16, stations: &[Grid], color: u32) {
        let rough = |[x, y, z]: P| {
            let taper = 1.0 - y * 0.44 - x.abs() * 0.50;
            [x + z * y * 0.39, y, z * taper + 0.12 * x]
        };
        Mesh(|a, b, c, finish| (self.0)(rough(a), rough(b), rough(c), finish)).strip(
            Z,
            [0, 0, 0],
            depth,
            stations,
            color,
        );
    }

    // Box with a bottom-center anchor. This keeps every load seated on its deck.
    fn block(&mut self, center: Grid, [w, h, d]: Grid, color: u32) {
        let left = -(w / 2);
        self.strip(Z, center, d, &[[left, 0, h], [left + w, 0, h]], color)
    }

    // Revolved sections use the existing machinery convention (height, radius, finish).
    // A closed profile can describe a tube with a real bore or just part of a winding.
    fn turn(&mut self, axis: Axis, center: Grid, sides: usize, profile: &[(i16, i16, u32)]) {
        self.arc(axis, center, sides, 0, profile)
    }
    fn arc(
        &mut self,
        axis: Axis,
        center: Grid,
        sides: usize,
        open: usize,
        profile: &[(i16, i16, u32)],
    ) {
        let spoke = |i: usize, (h, r, _): (i16, i16, u32)| {
            let a = TAU * (i % sides) as f32 / sides as f32 - FRAC_PI_2;
            let (sin, cos) = a.sin_cos();
            axis.point(center, r as f32 * cos, r as f32 * sin, h as f32)
        };
        for i in open..sides - open {
            for pair in profile.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let p = spoke(i, a);
                let q = spoke(i + 1, a);
                let r = spoke(i + 1, b);
                let s = spoke(i, b);
                if a.1 != 0 {
                    (self.0)(p, q, r, b.2)
                }
                if b.1 != 0 {
                    (self.0)(p, r, s, b.2)
                }
            }
        }
        if open != 0 {
            let [a, b, c, d, _] = profile else {
                unreachable!()
            };
            let end = |i| [*a, *b, *c, *d].map(|p| spoke(i, p));
            let [a, b, c, d] = end(open);
            self.quad(a, b, c, d, profile[1].2);
            let [a, b, c, d] = end(sides - open);
            self.quad(d, c, b, a, profile[1].2);
        }
    }
    fn rod(&mut self, axis: Axis, center: Grid, length: i16, r: i16, color: u32) {
        let a = -(length / 2);
        let b = a + length;
        self.turn(
            axis,
            center,
            8,
            &[(a, 0, color), (a, r, color), (b, r, color), (b, 0, color)],
        )
    }
    // Broken ore. A faceted base joins an offset crest so the pile reads at low angles.
    fn chip(&mut self, [x, y, z]: Grid, radius: i16, height: i16, color: u32) {
        let p = |u: i16, v: i16, w: i16| {
            Y.point(
                [x, y, z],
                u as f32 * radius as f32 * 0.1,
                v as f32 * radius as f32 * 0.1,
                w as f32 * height as f32 * 0.1,
            )
        };
        let base = [
            p(-8, -6, 0),
            p(5, -9, 0),
            p(10, 1, 0),
            p(3, 9, 0),
            p(-9, 6, 0),
        ];
        let top = [
            p(-4, -5, 6),
            p(4, -5, 5),
            p(6, 2, 6),
            p(3, 6, 8),
            p(-6, 2, 7),
        ];
        for i in 0..5 {
            let j = (i + 1) % 5;
            (self.0)(p(0, 0, 0), base[j], base[i], color);
            self.quad(base[i], base[j], top[j], top[i], color);
            (self.0)(top[i], top[j], p(-2, 1, 10), color);
        }
    }
}

pub fn cargo(item: Item, emit: impl FnMut(P, P, P, u32)) {
    let mut m = Mesh(emit);
    use Item::*;
    let base = [0, 0, 0];
    match item {
        // Keep the three host rocks conspicuously different before color enters.
        RawCopper => {
            m.rock(
                57,
                &[
                    [-42, 10, 22],
                    [-31, 0, 44],
                    [-9, 0, 67],
                    [18, 0, 58],
                    [41, 8, 26],
                ],
                HOST,
            );
            m.rock(
                62,
                &[[-36, 22, 31], [-6, 13, 25], [8, 29, 41], [28, 33, 41]],
                SEAM,
            );
            m.rock(64, &[[-12, 48, 60], [-4, 25, 51], [3, 22, 33]], SEAM);
        }
        RawTin => {
            m.rock(
                61,
                &[
                    [-39, 8, 31],
                    [-31, 0, 60],
                    [-12, 0, 60],
                    [-9, 0, 26],
                    [10, 0, 26],
                    [13, 0, 53],
                    [33, 0, 53],
                    [41, 10, 22],
                ],
                TIN_ROCK,
            );
            for (x, h) in [(-22, 60), (23, 53)] {
                m.rock(64, &[[x - 9, h - 12, h], [x + 10, h - 7, h + 3]], TIN);
            }
        }
        RawIron => {
            m.rock(
                62,
                &[
                    [-42, 10, 33],
                    [-23, 0, 64],
                    [6, 0, 55],
                    [8, 0, 35],
                    [30, 0, 35],
                    [43, 12, 23],
                ],
                ORE,
            );
            m.rock(
                67,
                &[[-38, 22, 29], [-17, 16, 23], [6, 14, 21], [32, 16, 23]],
                OXIDE,
            );
        }
        Coal => {
            m.rock(
                53,
                &[
                    [-42, 7, 12],
                    [-12, 0, 61],
                    [2, 0, 18],
                    [21, 0, 42],
                    [39, 4, 14],
                ],
                COKE,
            );
            m.chip([-4, 0, 38], 12, 21, GRAPHITE);
        }
        Charcoal | Wood => {
            let (body, end, r) = if item == Wood {
                (WOOD, CUT, 17)
            } else {
                (CHAR, 0x625f56, 12)
            };
            for (x, y, z, len) in [
                (-4, r, -r - 1, 76),
                (4, r, r + 1, 80),
                (0, r * 8 / 3, 0, 61),
            ] {
                if item == Wood && z == 0 {
                    continue;
                }
                let a = -(len / 2);
                let b = a + len;
                m.turn(
                    X,
                    [x, y, z],
                    8,
                    &[(a, 0, end), (a, r, end), (b, r, body), (b, 0, end)],
                )
            }
        }
        CrushedCopper => {
            for (x, z, r, h) in [
                (-25, 0, 17, 21),
                (8, -15, 18, 32),
                (30, 9, 14, 18),
                (-2, 19, 13, 16),
                (17, 30, 7, 10),
            ] {
                m.chip([x, 0, z], r, h, SEAM)
            }
        }
        CrushedTin => {
            m.chip([-21, 0, -10], 22, 30, TIN);
            m.chip([21, 0, -8], 17, 23, TIN);
            m.chip([4, 0, 22], 15, 17, TIN);
            m.chip([-23, 0, 22], 9, 12, TIN_ROCK);
        }
        CrushedIron => {
            m.chip([-25, 0, 11], 18, 24, ORE);
            m.chip([-8, 0, -21], 16, 18, OXIDE);
            m.chip([17, 0, 4], 21, 34, ORE);
            m.chip([0, 0, 29], 8, 13, OXIDE);
        }
        Copper => m.strip(
            Z,
            base,
            40,
            &[
                [-45, 0, 4],
                [-36, 0, 27],
                [-7, 0, 27],
                [0, 0, 15],
                [7, 0, 27],
                [36, 0, 27],
                [45, 0, 4],
            ],
            COPPER,
        ),
        Tin => {
            m.block(base, [89, 12, 35], TIN);
            for z in [-10, 10] {
                m.strip(
                    Z,
                    [0, 11, z],
                    11,
                    &[[-43, 0, 3], [-35, 0, 10], [35, 0, 10], [43, 0, 3]],
                    TIN,
                )
            }
        }
        Iron => {
            m.block(base, [65, 26, 58], IRON);
            for z in [-20, 20] {
                m.block([0, 26, z], [65, 8, 18], STEEL);
            }
            for x in [-22, 22] {
                m.block([x, 26, 0], [21, 8, 22], STEEL);
            }
        }
        Bronze => m.strip(
            Y,
            [0, 11, 0],
            22,
            &[
                [-44, -29, 29],
                [-35, -29, 29],
                [-24, -16, 16],
                [24, -16, 16],
                [35, -29, 29],
                [44, -29, 29],
            ],
            BRASS,
        ),
        Steel => m.strip(
            Z,
            base,
            47,
            &[
                [-36, 0, 16],
                [-20, 0, 16],
                [-18, 0, 39],
                [18, 0, 39],
                [20, 0, 16],
                [36, 0, 16],
            ],
            STEEL,
        ),
        SteelPlate => {
            m.strip(
                Y,
                [0, 3, 0],
                6,
                &[[-45, -15, 28], [-30, -30, 28], [32, -30, 28], [45, -30, 15]],
                STEEL,
            );
            m.block([-6, 5, -25], [74, 3, 5], EDGE)
        }
        CopperWire | TinWire => {
            let (sides, wire) = if item == CopperWire {
                (12, COPPER)
            } else {
                (6, TIN)
            };
            m.turn(
                Y,
                base,
                sides,
                &[
                    (0, 23, wire),
                    (0, 40, wire),
                    (14, 40, wire),
                    (18, 37, wire),
                    (18, 23, wire),
                    (0, 23, wire),
                ],
            );
            if item == CopperWire {
                for x in [-31, 31] {
                    m.block([x, 1, 0], [21, 19, 9], IRON);
                }
            } else {
                m.block([0, 1, 31], [18, 20, 23], IRON)
            }
        }
        CopperCable => {
            m.arc(
                Y,
                base,
                12,
                2,
                &[
                    (0, 23, DEEP),
                    (0, 40, DEEP),
                    (15, 40, TEAL),
                    (15, 23, LIP),
                    (0, 23, DEEP),
                ],
            );
            for x in [-27, 27] {
                m.rod(Z, [x, 8, 23], 23, 6, COPPER);
            }
        }
        TinCable => {
            m.block([0, 0, -25], [72, 15, 16], TEAL);
            for x in [-28, 28] {
                m.block([x, 0, 4], [16, 15, 42], TEAL);
                m.block([x, 3, 33], [9, 9, 16], TIN)
            }
        }
        Board | Circuit => {
            m.block(base, [80, 8, 59], TEAL);
            if item == Circuit {
                for x in [-19, 16] {
                    m.block([x, 7, -5], [22, 22, 23], IRON);
                }
                m.block([16, 7, 15], [17, 10, 10], STEEL);
                for x in [-32, -20, -8] {
                    m.block([x, 7, 23], [7, 3, 14], BRASS);
                }
            } else {
                for z in [-14, 14] {
                    m.block([0, 7, z], [74, 3, 7], COPPER);
                }
            }
        }
        Coil => m.turn(
            X,
            [0, 32, 0],
            8,
            &[
                (-38, 10, IRON),
                (-38, 32, STEEL),
                (-28, 32, STEEL),
                (-28, 21, STEEL),
                (-12, 21, COPPER),
                (-8, 21, BAND),
                (8, 21, COPPER),
                (12, 21, BAND),
                (28, 21, COPPER),
                (28, 32, STEEL),
                (38, 32, STEEL),
                (38, 10, STEEL),
                (-38, 10, IRON),
            ],
        ),
        RedSample => m.turn(
            Y,
            base,
            6,
            &[
                (0, 0, IRON),
                (0, 28, IRON),
                (7, 28, IRON),
                (7, 31, RED),
                (18, 31, RED),
                (28, 31, PAPER),
                (37, 31, RED),
                (37, 35, RED),
                (45, 35, RED),
                (45, 14, RED),
                (42, 14, IRON),
                (42, 0, IRON),
            ],
        ),
        GreenSample => {
            m.block(base, [45, 59, 45], GREEN);
            for y in [6, 22, 38] {
                m.block([0, y, 0], [50, 6, 50], DEEP);
            }
            for x in [-12, 12] {
                m.block([x, 58, 0], [10, 13, 12], BRASS);
            }
        }
        Water => {} // Metered fluid, never loose belt cargo.
        Fiber => {
            for (i, z) in [-20, -10, 0, 10, 20].into_iter().enumerate() {
                let offset = (i % 3) as i16;
                m.rod(X, [offset * 4 - 4, 6, z], 78 - offset * 3, 6, STRAW);
            }
            m.block([0, 1, 0], [12, 14, 54], WOOD)
        }
        Resin => m.turn(
            Y,
            base,
            8,
            &[
                (0, 0, OXIDE),
                (0, 26, OXIDE),
                (15, 32, 0xb17231),
                (39, 25, 0xc0863d),
                (53, 10, 0xc0863d),
                (53, 0, 0xc0863d),
            ],
        ),
        Stone => m.chip(base, 43, 34, SLATE),
        Clay => {
            for (x, z, len) in [(-6, -14, 68), (6, 14, 66)] {
                m.strip(
                    Z,
                    [x, 0, z],
                    26,
                    &[
                        [-len / 2, 0, 11],
                        [-len / 2 + 9, 0, 19],
                        [len / 2 - 8, 0, 22],
                        [len / 2, 0, 13],
                    ],
                    0xb96e4b,
                )
            }
        }
        Sand => m.turn(
            Y,
            base,
            9,
            &[
                (0, 0, STRAW),
                (0, 44, STRAW),
                (27, 8, 0xc2a475),
                (27, 0, 0xc2a475),
            ],
        ),
        CoalDust => m.turn(
            Y,
            base,
            8,
            &[
                (0, 0, COKE),
                (0, 44, COKE),
                (14, 23, COKE),
                (14, 0, GRAPHITE),
            ],
        ),
        Pick | Hammer | Axe | Shovel | IronPick | IronAxe | IronShovel => {
            let head = if matches!(item, IronPick | IronAxe | IronShovel) {
                TIN
            } else {
                SLATE
            };
            m.rod(X, [-11, 11, 0], 65, 6, WOOD);
            m.rod(X, [-25, 11, 0], 22, 7, HOST);
            match item {
                Pick | IronPick => {
                    // Narrow the cheeks toward each point as well as curving the
                    // head. A constant-width strip reads as a flat bar end-on.
                    let rotate = |[z, x, y]: P| {
                        let taper = ((0.47 - z.abs()) / 0.33).min(1.);
                        [x, 0.11 + (y - 0.11) * taper, z]
                    };
                    Mesh(|a, b, c, finish| (m.0)(rotate(a), rotate(b), rotate(c), finish)).strip(
                        Z,
                        [0, 0, 11],
                        12,
                        &[
                            [-43, 6, 8],
                            [-31, 13, 19],
                            [-14, 18, 27],
                            [0, 19, 29],
                            [14, 18, 27],
                            [31, 13, 19],
                            [43, 6, 8],
                        ],
                        head,
                    );
                    m.block([23, 0, 0], [17, 22, 15], head);
                    m.rod(X, [11, 11, 0], 6, 8, BAND);
                    m.rod(X, [31, 11, 0], 4, 6, CUT);
                }
                Axe | IronAxe => {
                    m.block([18, 0, 0], [21, 20, 28], head);
                    m.block([19, 4, -21], [30, 13, 20], head);
                    m.block([19, 7, -32], [34, 7, 5], TIN);
                }
                Shovel | IronShovel => {
                    m.block([23, 0, 0], [28, 6, 31], head);
                    m.block([39, 0, 0], [5, 5, 23], TIN);
                    m.rod(X, [15, 9, 0], 20, 8, head);
                }
                _ => m.block([23, 0, 0], [30, 25, 54], CUT),
            }
        }
        Pail => {
            m.turn(
                Y,
                base,
                10,
                &[
                    (0, 0, IRON),
                    (0, 24, IRON),
                    (47, 31, STEEL),
                    (47, 27, EDGE),
                    (6, 21, IRON),
                    (6, 0, IRON),
                ],
            );
            for x in [-28, 28] {
                m.block([x, 39, 0], [4, 24, 5], IRON);
            }
            m.block([0, 63, 0], [60, 4, 6], IRON)
        }
        Plank => {
            m.block([-5, 0, -6], [80, 10, 30], WOOD);
            m.block([5, 10, 6], [80, 10, 30], CUT)
        }
        Paper => {
            m.block(base, [64, 9, 48], PAPER);
            m.block([0, 1, 0], [11, 10, 50], STRAW)
        }
        BronzeBlend => {
            for (x, z, c) in [
                (-20, -13, COPPER),
                (20, -13, COPPER),
                (-20, 13, COPPER),
                (20, 13, TIN),
            ] {
                m.block([x, 0, z], [35, 17, 21], c)
            }
        }
        Pipe => m.turn(
            X,
            [0, 18, 0],
            8,
            &[
                (-43, 10, OXIDE),
                (-43, 18, BRASS),
                (-32, 18, BRASS),
                (-32, 14, OXIDE),
                (32, 14, BRASS),
                (32, 18, BRASS),
                (43, 18, BRASS),
                (43, 10, BRASS),
                (-43, 10, OXIDE),
            ],
        ),
        Firebrick => {
            m.block(base, [80, 17, 41], 0x93442a);
            for z in [-16, 16] {
                m.block([0, 17, z], [80, 5, 9], 0xb95a39);
            }
            for x in [-34, 0, 34] {
                m.block([x, 17, 0], [12, 5, 23], 0xb95a39);
            }
        }
        SteelRod => m.rod(X, [0, 9, 0], 94, 9, STEEL),
        Glass => m.turn(
            Y,
            base,
            7,
            &[
                (0, 0, LIP),
                (0, 26, LIP),
                (29, 34, GLASS),
                (38, 22, GLASS),
                (38, 0, GLASS),
            ],
        ),
        GlassPane => {
            m.block(base, [72, 4, 46], GLASS);
            for z in [-25, 25] {
                m.block([0, 0, z], [80, 7, 4], LIP);
            }
            for x in [-38, 38] {
                m.block([x, 0, 0], [4, 7, 46], LIP);
            }
        }
        Graphite => m.rod(Y, [0, 11, 0], 22, 34, GRAPHITE),
        MagneticRod => m.turn(
            X,
            [0, 13, 0],
            8,
            &[
                (-44, 0, RED),
                (-44, 13, RED),
                (-31, 13, RED),
                (-31, 9, RED),
                (31, 9, IRON),
                (31, 13, EDGE),
                (44, 13, EDGE),
                (44, 0, EDGE),
            ],
        ),
        Resistor => m.turn(
            X,
            [0, 13, 0],
            8,
            &[
                (-44, 0, STEEL),
                (-44, 3, STEEL),
                (-20, 3, STEEL),
                (-20, 13, PAPER),
                (-13, 13, PAPER),
                (-7, 13, BAND),
                (4, 13, PAPER),
                (10, 13, IRON),
                (20, 13, PAPER),
                (20, 3, PAPER),
                (44, 3, STEEL),
                (44, 0, STEEL),
            ],
        ),
        Motor => {
            m.turn(
                X,
                [0, 28, 0],
                8,
                &[
                    (-39, 0, DEEP),
                    (-39, 22, DEEP),
                    (-30, 26, TEAL),
                    (15, 26, TEAL),
                    (21, 19, STEEL),
                    (21, 7, STEEL),
                    (43, 7, STEEL),
                    (43, 0, EDGE),
                ],
            );
            for x in [-23, -11, 1] {
                m.rod(X, [x, 28, 0], 5, 28, LIP);
            }
        }
        Piston => m.turn(
            X,
            [0, 23, 0],
            8,
            &[
                (-41, 0, IRON),
                (-41, 23, IRON),
                (-29, 23, STEEL),
                (-29, 8, STEEL),
                (24, 8, BRASS),
                (24, 23, STEEL),
                (38, 23, STEEL),
                (38, 0, STEEL),
            ],
        ),
        Casing => {
            for z in [-31, 31] {
                m.block([0, 0, z], [72, 48, 10], COPPER);
                m.block([0, 40, z], [78, 9, 14], BRASS);
            }
            for x in [-31, 31] {
                m.block([x, 0, 0], [10, 48, 52], OXIDE);
                m.block([x, 40, 0], [14, 9, 48], BRASS);
            }
        }
        Gear => {
            m.turn(
                Y,
                base,
                12,
                &[
                    (0, 0, OXIDE),
                    (0, 33, COPPER),
                    (13, 33, BRASS),
                    (13, 17, OXIDE),
                    (20, 17, COPPER),
                    (20, 0, IRON),
                ],
            );
            for (x, z) in [
                (0, 36),
                (25, 25),
                (36, 0),
                (25, -25),
                (0, -36),
                (-25, -25),
                (-36, 0),
                (-25, 25),
            ] {
                m.block([x, 0, z], [14, 13, 14], BRASS);
            }
            m.rod(Y, [0, 20, 0], 2, 9, DEEP);
        }
        Valve => {
            m.turn(
                X,
                [0, 17, 0],
                8,
                &[
                    (-39, 0, IRON),
                    (-39, 17, COPPER),
                    (-30, 17, BRASS),
                    (-30, 11, OXIDE),
                    (30, 11, COPPER),
                    (30, 17, BRASS),
                    (39, 17, COPPER),
                    (39, 0, IRON),
                ],
            );
            m.rod(Y, [0, 17, 0], 34, 9, STEEL);
            m.rod(Y, [0, 44, 0], 9, 26, RED);
            m.rod(Y, [0, 53, 0], 4, 7, BRASS);
        }
        Hull => {
            for z in [-29, 29] {
                m.block([0, 0, z], [68, 48, 10], DEEP);
            }
            for x in [-29, 29] {
                m.block([x, 0, 0], [10, 48, 48], STEEL);
            }
        }
        Rotor => {
            m.block([0, 1, 0], [81, 10, 17], STEEL);
            m.block([0, 2, 0], [17, 11, 81], STEEL);
            m.rod(Y, [0, 13, 0], 26, 13, IRON)
        }
        Belt => {
            for z in [-21, 21] {
                m.block([0, 0, z], [90, 6, 9], STEEL);
            }
            for x in [-36, -18, 0, 18, 36] {
                m.block([x, 6, 0], [12, 5, 57], IRON);
            }
        }
        DrillHead => m.turn(
            Y,
            base,
            8,
            &[
                (0, 0, IRON),
                (0, 23, IRON),
                (13, 23, IRON),
                (13, 35, STEEL),
                (30, 19, STEEL),
                (30, 26, IRON),
                (45, 11, STEEL),
                (45, 17, IRON),
                (65, 0, STEEL),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn physical_cargo_has_closed_outward_faces() {
        // Count each shared edge in both directions. Snap only numerical residue
        // at the seam of a turned profile. Touching solids may share an edge.
        let key = |p: P| p.map(|n| (n * 1_000_000.).round() as i32);
        for &item in Item::ALL {
            let mut balance = BTreeMap::new();
            let mut volume = 0.;
            cargo(item, |a, b, c, _| {
                for (u, v) in [(a, b), (b, c), (c, a)] {
                    *balance.entry((key(u), key(v))).or_insert(0) += 1;
                    *balance.entry((key(v), key(u))).or_insert(0) -= 1;
                }
                volume += a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]);
            });
            if item == Item::Water {
                assert!(balance.is_empty());
            } else {
                assert!(volume > 0., "{item:?} has inconsistent orientation");
                assert!(
                    balance.values().all(|&n| n == 0),
                    "{item:?} has an open or reversed edge"
                );
            }
        }
    }
}
