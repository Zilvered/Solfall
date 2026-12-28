//! Fixed service sockets. The mesh, placement checks, ghost and installed
//! line all use the same face centres. There is no free end on the casing.
use super::{LinkKind, Preview, StationKind, Vec3, belt, links, size};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mount {
    pub kind: LinkKind,
    pub outlet: bool,
    pub normal: Vec3,
    pub face: Vec3,
}

fn mount(station: StationKind, kind: LinkKind, normal: Vec3, rotated: bool) -> Mount {
    let s = size(station);
    let extent = if rotated { Vec3::new(s.z, s.y, s.x) } else { s };
    Mount {
        kind,
        outlet: station.can_send(kind),
        normal,
        face: normal * extent * 0.5 + Vec3::Y * links::port_height(kind),
    }
}

pub(crate) fn mounts(station: StationKind) -> impl Iterator<Item = Mount> {
    [LinkKind::Water, LinkKind::Steam, LinkKind::Power]
        .into_iter()
        .filter(move |&k| station.can_send(k) || station.can_receive(k))
        .flat_map(move |kind| {
            [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
                .into_iter()
                .map(move |n| mount(station, kind, n, false))
        })
}

#[derive(Clone, Copy)]
pub(crate) struct Connection {
    pub a: Vec3,
    pub b: Vec3,
    out: Vec3,
    inlet: Vec3,
}

impl Connection {
    pub(crate) fn faces(self) -> [&'static str; 2] {
        [self.out, self.inlet].map(|n| {
            if n.x > 0. {
                "East"
            } else if n.x < 0. {
                "West"
            } else if n.z > 0. {
                "South"
            } else {
                "North"
            }
        })
    }

    // Leave both collars square to the housing. Even on a steep diagonal
    // the swept tube has room to turn entirely outside the casing.
    pub(crate) fn leads(self) -> Option<[Vec3; 2]> {
        (self.a.x != self.b.x && self.a.z != self.b.z)
            .then(|| [self.a + self.out * 0.18, self.b + self.inlet * 0.18])
    }
}

pub(crate) fn connection(a: Preview, b: Preview, kind: LinkKind) -> Option<Connection> {
    if kind == LinkKind::Belt || !a.kind.can_send(kind) || !b.kind.can_receive(kind) {
        return None;
    }
    let d = b.base - a.base;
    if d.x == 0. && d.z == 0. {
        return None;
    }
    // The nearest facing pair, with a consistent corner for diagonally
    // adjacent bays where there isn't room for two opposite elbows.
    let (out, incoming) = if d.x.abs() == d.z.abs() {
        belt::axes(a.base, b.base)
    } else {
        let axis = if d.x.abs() > d.z.abs() {
            Vec3::X * d.x.signum()
        } else {
            Vec3::Z * d.z.signum()
        };
        (axis, axis)
    };
    let port = |p: Preview, n| p.base + mount(p.kind, kind, n, p.turns % 2 == 1).face;
    Some(Connection {
        a: port(a, out),
        b: port(b, -incoming),
        out,
        inlet: -incoming,
    })
}
