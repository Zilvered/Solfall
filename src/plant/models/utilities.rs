//! Permanent fittings share the fixed body mesh. Only the connected leads
//! belong to the line renderer. All dimensions are in station-local metres.
use super::super::utility::mounts;
use super::*;
use solfall_sim::LinkKind;

pub(super) fn add(body: &mut Shape, station: StationKind) {
    for port in mounts(station) {
        let (sides, radius, enamel, edge) = match port.kind {
            LinkKind::Water => (10, 0.157, 0x24c9c2, 0x8be8d4),
            LinkKind::Steam => (8, 0.188, 0xe67a38, 0xffb575),
            LinkKind::Power => (6, 0.133, 0xf9bd24, 0xffe67c),
            LinkKind::Belt => continue,
        };
        let p = port.face;
        let n = port.normal;
        let side = V::Y.cross(n);
        let neck = station == Boiler && port.kind == LinkKind::Steam;
        let offset = if neck || port.kind == LinkKind::Water {
            0.
        } else {
            0.407
        };

        // Station materials are two-sided. Fold the mounting plate and
        // upright from sheet metal instead of modelling closed boxes.
        let plate = p - n * 0.021;
        let left = radius + 0.122;
        let right = if offset == 0. { left } else { offset + 0.036 };
        let centre = plate + side * ((right - left) * 0.5);
        let width = side * ((left + right) * 0.5);
        let lip = V::Y * 0.068;
        let fold = -n * 0.016;
        panel(body, centre, width, lip, DARK);
        panel(body, centre + lip + fold, width, fold, IRON);

        if neck {
            // Seat the steam neck directly in the round boiler shell.
            let size = side.abs() * 0.188 + V::Y * 0.173 + n.abs() * 0.274;
            body.slab(p - n * 0.157, size, IRON);
        } else if !(station == Turbine && port.kind == LinkKind::Steam) {
            // Both turbine sockets share one upright. It reaches the plinth
            // beside the belt lane and stays in front of the moving parts.
            let top = plate + side * offset + lip - n * 0.028;
            let half = V::Y * ((top.y - 0.14) * 0.5);
            let edge = side * 0.036;
            let flange = n * 0.014;
            panel(body, top - half, edge, half, STEEL);
            panel(body, top - half + edge + flange, -flange, half, IRON);
        }

        // The arrow tabs remain visible outside a connected lead's ferrule.
        for sign in [-1., 1.] {
            let centre = plate + side * (sign * (radius + 0.061)) + n * 0.003;
            let direction = if port.outlet { sign } else { -sign };
            let tip = side * (direction * 0.046);
            let wing = V::Y * (direction * 0.052);
            body.triangles.push((
                [centre + tip, centre - tip + wing, centre - tip - wing],
                IVORY,
            ));
        }

        // One tapered ring and one recessed cap. The rim meets the lead
        // at the exact mount plane without overlapping its flat end cap.
        body.turn(
            p,
            n,
            sides,
            &[
                (-0.021, radius, enamel),
                (0., radius * 0.45, enamel),
                (-0.008, 0., if port.outlet { edge } else { DARK }),
            ],
        );
    }
}

fn panel(body: &mut Shape, p: V, across: V, up: V, finish: u32) {
    body.face(
        p - across - up,
        p + across - up,
        p + across + up,
        p - across + up,
        finish,
    );
}
