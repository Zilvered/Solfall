//! The line ends at the outside of the coupling. Everything inboard of
//! that plane is part of the cached, stationary machine mesh.
use super::super::utility::{Mount, mounts};
use super::*;
use solfall_sim::LinkKind;

pub(super) fn add(body: &mut Shape, station: StationKind) {
    for port in mounts(station) {
        match port.kind {
            LinkKind::Power => terminal(body, station, port),
            LinkKind::Water | LinkKind::Steam => plumbing(body, station, port),
            LinkKind::Belt => unreachable!(),
        }
    }
}

// Make elbows from overlapping runs, with a thicker union at each bend.
// The last point penetrates the fixed cylinder, drive casing or terminal.
fn feed(body: &mut Shape, points: &[V], r: f32, color: u32) {
    for (i, run) in points.windows(2).enumerate() {
        let a = run[0];
        let b = run[1];
        let axis = (b - a).normalize();
        if i > 0 {
            body.slab(a, V::splat(2.18 * r), IRON);
        }
        body.turn(a, axis, 8, &[(0., r, color), (a.distance(b), r, color)]);
    }
}

fn plumbing(body: &mut Shape, station: StationKind, port: Mount) {
    let n = port.normal;
    let p = port.face;
    let water = port.kind == LinkKind::Water;
    let (radius, paint) = if water {
        (0.119, 0x24c9c2)
    } else {
        (0.175, 0xe67a38)
    };
    let joint = p - n * 0.072;
    let front = n == V::Z;
    match station {
        Intake => {
            // Slope into the fixed pump base. A level pipe would end above
            // the plinth on the side away from the offset drum.
            feed(body, &[joint, n * 0.45 + V::Y * 0.32], 0.068, STEEL);
        }
        Boiler => {
            // The bottom feed enters the jacket below the grate. The paired
            // side risers carry water up past the fire and draw vapour high.
            let seat = n * 0.825 + V::Y * p.y;
            feed(body, &[joint, n * 0.65 + V::Y * p.y], 0.087, IRON);
            if n.x != 0. {
                let upper = seat.with_y(if water { 1.055 } else { 2.035 });
                feed(
                    body,
                    &[seat, upper, upper - n * 0.15],
                    0.056,
                    if water { STEEL } else { COPPER },
                );
            }
        }
        ForgeHammer => {
            // Feed the crown cylinder above the moving ram.
            let elbow = joint.with_y(2.606);
            feed(
                body,
                &[joint, elbow, n * 0.30 + V::Y * elbow.y],
                0.063,
                COPPER,
            );
        }
        Crusher | Turbine | Wiremill if front => {
            // Approach the fixed drive from the side of the flywheel, rotor
            // or reel. Keep the cross pipe forward of the rotating envelope.
            let (x, z) = match station {
                Crusher => (-0.661, 0.47),
                Turbine => (-0.695, 0.54),
                _ => (0.47, -0.12),
            };
            let bend = joint.with_x(x);
            feed(body, &[joint, bend, bend.with_z(z)], 0.044, COPPER);
            if station == Turbine {
                // Seat the steam elbow on the fixed rim, outside the blades.
                body.slab(bend.with_z(0.655), V::new(0.116, 0.234, 0.074), EDGE);
            }
        }
        Wiremill if n.x != 0. => {
            let elbow = joint.with_z(-0.28);
            feed(body, &[joint, elbow, elbow - n * 0.16], 0.044, COPPER);
        }
        // The crusher body and wiremill rail end just above the inlet.
        Crusher | Wiremill => feed(body, &[joint, n * 0.49 + V::Y * p.y], 0.044, IRON),
        _ => feed(body, &[joint, n * 0.49 + V::Y * p.y], 0.092, IRON),
    }

    // Flanged bronze union, with cast ears for the flow marks.
    let side = V::Y.cross(n);
    body.slab(
        p - n * 0.056,
        side.abs() * (2. * radius + 0.16) + V::Y * 0.106 + n.abs() * 0.068,
        IRON,
    );
    body.turn(
        p,
        n,
        8,
        &[
            (-0.09, 0., IRON),
            (-0.09, radius * 0.55, IRON),
            (-0.052, radius, COPPER),
            (-0.013, radius, paint),
            (0., radius * 0.86, paint),
            (0., radius * 0.45, BRASS),
            (-0.012, 0., DARK),
        ],
    );
    arrows(body, port, radius + 0.035, 0.020);
}

fn terminal(body: &mut Shape, station: StationKind, port: Mount) {
    let p = port.face;
    let n = port.normal;
    let side = V::Y.cross(n);
    let socket = p - n * 0.10;
    match station {
        Drill => {
            let bend = socket.with_y(2.384);
            feed(body, &[socket, bend, bend - n * 0.36], 0.046, DARK);
        }
        Assembler if n.z != 0. => {
            // Use the fixed overhead beam rather than the travelling tool.
            let bend = socket.with_y(1.932);
            feed(body, &[socket, bend, bend.with_z(-0.21)], 0.045, DARK);
        }
        Turbine if n == V::Z => {
            let bend = socket.with_y(1.948);
            // The matching saddle carries the junction box from the crown.
            body.slab(bend.with_z(0.655), V::new(0.234, 0.116, 0.074), EDGE);
            feed(body, &[socket, bend, bend.with_z(0.48)], 0.045, STEEL);
        }
        ElectricFurnace if n == V::Z => {
            let bend = socket.with_x(-0.4);
            feed(body, &[socket, bend, bend.with_z(0.44)], 0.043, BRASS);
        }
        _ => {
            let depth = match station {
                // At this height only the crown of the barrel covers the lead.
                Turbine if n.x != 0. => 0.12,
                Assembler => 0.70,
                Bender => 0.52,
                _ => 0.59,
            };
            feed(body, &[socket, n * depth + V::Y * p.y], 0.05, DARK);
        }
    }
    // Cast junction box, inset cover and insulated hexagonal cable gland.
    body.slab(
        socket,
        side.abs() * 0.38 + V::Y * 0.253 + n.abs() * 0.136,
        IRON,
    );
    body.slab(
        p - n * 0.03,
        side.abs() * 0.348 + V::Y * 0.218 + n.abs() * 0.024,
        DEEP,
    );
    body.turn(
        p,
        n,
        6,
        &[
            (-0.026, 0.105, IRON),
            (0., 0.093, 0xf9bd24),
            (0., 0.057, 0xffe67c),
            (-0.01, 0., DARK),
        ],
    );
    arrows(body, port, 0.134, 0.016);
}

fn arrows(body: &mut Shape, port: Mount, offset: f32, inset: f32) {
    let side = V::Y.cross(port.normal);
    for sign in [-1., 1.] {
        let centre = port.face + side * (sign * offset) - port.normal * inset;
        let direction = if port.outlet { sign } else { -sign };
        let tip = side * direction * 0.034;
        let wing = V::Y * 0.041;
        body.triangles.push((
            [centre + tip, centre - tip + wing, centre - tip - wing],
            IVORY,
        ));
    }
}
