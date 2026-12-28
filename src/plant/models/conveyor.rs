//! Conveyor interfaces belong to the equipment. The external deck can
//! approach any clear side, but each side needs a path into the mechanism.
use super::*;
use crate::plant::belt;

pub(super) fn add(body: &mut Shape, kind: StationKind) {
    match kind {
        Drill => {
            // Annular ore collector. Keep the .371 m auger clear at all angles.
            body.turn(
                V::Y * super::super::links::port_height(solfall_sim::LinkKind::Belt),
                V::Y,
                12,
                &[
                    (-0.49, 0.46, IRON),
                    (-0.14, 0.54, TEAL),
                    (0., 0.54, IRON),
                    (0., 0.405, BRASS),
                    (-0.49, 0.405, DARK),
                ],
            );
        }
        IndustrialCrate | ElectricFurnace | Bender | Assembler | ResearchBench => {}
        // Junctions and belt posts already have a roller table at deck height.
        _ => return,
    }

    for n in [V::Z, V::X, V::NEG_Z, V::NEG_X] {
        let p = belt::mount(kind, 0, n);
        let side = V::Y.cross(n);
        let part = |body: &mut Shape, x: f32, y: f32, d: f32, w: f32, h: f32, finish| {
            body.slab(
                p + side * x + V::Y * y - n * (d * 0.5),
                side.abs() * w + V::Y * h + n.abs() * d,
                finish,
            );
        };
        // The nose roller is tangent to the belt. The lower pan and cheek
        // rails continue inward to the bearing, worktable or charging slot.
        let depth = match kind {
            Drill => 0.487,
            Bender if n.z != 0. => 0.36,
            // The bender's uprights sit farther inboard than the assembler's.
            Bender => 0.23,
            Assembler if n.z != 0. => 0.49,
            ResearchBench => 0.18,
            _ => 0.165,
        };
        part(body, 0., -0.088, depth, 0.568, 0.087, DEEP);
        body.disc(p - n * 0.044 - V::Y * 0.043, side, 0.043, 0.47, STEEL);
        for sign in [-1., 1.] {
            part(body, sign * 0.259, -0.011, depth, 0.072, 0.155, IRON);
        }

        match kind {
            Drill => {
                // Gravity chute from the auger collar to the powered roller.
                for x in [-1., 1.] {
                    let edge = p + side * (0.25 * x);
                    body.bar(
                        edge + V::Y * 0.04 - n * 0.07,
                        edge - n * 0.48 + V::Y * 0.191,
                        0.056,
                        TEAL,
                    );
                }
                body.slab(
                    p - n * 0.28 - V::Y * 0.032,
                    side.abs() * 0.438 + V::Y * 0.053 + n.abs() * 0.39,
                    STEEL,
                );
            }
            Assembler | Bender if n.z != 0. => {
                // Short open roller ramp to the anvil or the XY tool bed.
                let rise = if kind == Bender { 0.267 } else { 0.036 };
                for i in 1..=3 {
                    let t = i as f32 / 3.;
                    let at = p - n * (0.044 + (depth - 0.076) * t) + V::Y * (rise * t - 0.045);
                    body.disc(at, side, 0.045, 0.46, STEEL);
                }
                for x in [-1., 1.] {
                    let edge = p + side * (0.257 * x);
                    body.bar(edge - n * 0.033, edge - n * depth + V::Y * rise, 0.067, LIP);
                }
            }
            _ => {
                // Insulated furnace throat, storage shutter, side transfer
                // through a fixed upright, or a low mail slot under the lab desk.
                let (top, trim, inset) = match kind {
                    ElectricFurnace => (0.415, COPPER, 0.046),
                    IndustrialCrate => (0.423, 0xffbf46, 0.059),
                    ResearchBench => (0.21, 0x42d9d2, 0.009),
                    _ => (0.375, LIP, 0.083),
                };
                body.slab(
                    p + V::Y * (top * 0.5) - n * inset,
                    side.abs() * 0.507 + V::Y * top + n.abs() * 0.012,
                    DARK,
                );
                for x in [-1., 1.] {
                    part(body, x * 0.267, top * 0.5, depth, 0.068, top, DEEP);
                }
                part(body, 0., top, depth, 0.608, 0.045, trim);
            }
        }
    }
}
