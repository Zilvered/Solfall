//! The fixed workshop yard. Bake all prop geometry and face lighting once at startup.
use crate::{backdrop, machines, motion::Block, platform};
use bevy::{
    prelude::*,
    render::{render_asset::RenderAssetUsages, render_resource::PrimitiveTopology},
};
use std::f32::consts::TAU;
pub const SPAWN: Vec3 = Vec3::new(-10., 0., 5.6);
pub const SKY: Color = Color::srgb(0.686, 0.780, 0.828);
const INK: u32 = 0x22363e;
const TEAL: u32 = 0x365f5e;
const TRIM: u32 = 0x688482;
const YELLOW: u32 = 0xd1a251;
const CREAM: u32 = 0xe7dfcb;
const STEEL: u32 = 0x52626a;
const CLAY: u32 = 0xa4553f;
pub const SUN: Vec3 = Vec3::new(-0.53, 1.0, 0.42);

#[derive(Resource)]
pub struct Walls(pub Vec<Block>);
#[derive(Default)]
pub struct Yard {
    pub points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    normals: Vec<[f32; 3]>,
    pub blocks: Vec<Block>,
    distant: bool,
}
impl Yard {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, hex: u32) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let l = n.dot(SUN.normalize()).max(0.);
        let light = if self.distant {
            0.84 + 0.19 * l
        } else {
            0.58 + 0.23 * n.y + 0.58 * l
        };
        let rgb = LinearRgba::from(Color::srgb_u8(
            (hex >> 16) as u8,
            (hex >> 8) as u8,
            hex as u8,
        ));
        self.normals.extend([n.to_array(); 3]);
        for v in [a, b, c] {
            let f = light
                * if self.distant {
                    1.
                } else {
                    0.58 + 0.27 * (v.y * 2.5).clamp(0., 1.) + 0.22 * (v.y / 2.7).clamp(0., 1.)
                };
            let haze = if self.distant {
                (v.length() / 620.).min(0.29)
            } else {
                0.
            };
            let sky = LinearRgba::from(SKY);
            let base = [
                rgb.red * f * (0.94 + 0.12 * l),
                rgb.green * f,
                rgb.blue * f * (1.07 - 0.12 * l),
                1.,
            ];
            self.colors.push([
                base[0] * (1. - haze) + sky.red * haze,
                base[1] * (1. - haze) + sky.green * haze,
                base[2] * (1. - haze) + sky.blue * haze,
                1.,
            ]);
            self.points.push(v.to_array());
        }
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: u32) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }
    pub fn box_at(&mut self, p: Vec3, size: Vec3, col: u32) {
        self.oriented(p, size, Quat::IDENTITY, col);
    }
    pub fn oriented(&mut self, p: Vec3, size: Vec3, q: Quat, col: u32) {
        let x = q * Vec3::X * size.x * 0.5;
        let y = q * Vec3::Y * size.y * 0.5;
        let z = q * Vec3::Z * size.z * 0.5;
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            self.quad(
                p + a - b - c,
                p + a + b - c,
                p + a + b + c,
                p + a - b + c,
                col,
            );
            self.quad(
                p - a - b - c,
                p - a - b + c,
                p - a + b + c,
                p - a + b - c,
                col,
            );
        }
    }
    pub fn cylinder(&mut self, p: Vec3, r: f32, h: f32, q: Quat, col: u32) {
        let sides = if r > 0.20 {
            20
        } else if r > 0.08 {
            16
        } else {
            10
        };
        let dy = q * Vec3::Y * h * 0.5;
        let spoke = |i| {
            let a = TAU * i as f32 / sides as f32;
            q * Vec3::new(a.cos(), 0., -a.sin()) * r
        };
        for i in 0..sides {
            let a = p + spoke(i);
            let b = p + spoke(i + 1);
            self.tri(p + dy, a + dy, b + dy, col);
            self.tri(p - dy, b - dy, a - dy, col);
            self.quad(a - dy, b - dy, b + dy, a + dy, col);
        }
    }
    pub fn beam(&mut self, a: Vec3, b: Vec3, r: f32, col: u32) {
        let d = b - a;
        if d.length_squared() > 1e-8 {
            self.cylinder(
                (a + b) * 0.5,
                r,
                d.length(),
                Quat::from_rotation_arc(Vec3::Y, d.normalize()),
                col,
            );
        }
    }
    fn solid(&mut self, p: Vec3, size: Vec3, col: u32) {
        self.box_at(p, size, col);
        self.blocks.push(Block::new(p, size));
    }
    // Stencilled 5x7 lettering. Horizontal direction is the reader's right.
    fn sign(&mut self, text: &str, p: Vec3, right: Vec3, unit: f32, col: u32) {
        let origin = p - right * ((6 * text.len() - 1) as f32 * unit * 0.5) + Vec3::Y * 3.5 * unit;
        for (k, ch) in text.chars().enumerate() {
            let rows = match ch {
                'A' => [14, 17, 17, 31, 17, 17, 17],
                'B' => [30, 17, 17, 30, 17, 17, 30],
                'C' => [15, 16, 16, 16, 16, 16, 15],
                'D' => [30, 17, 17, 17, 17, 17, 30],
                'E' => [31, 16, 16, 30, 16, 16, 31],
                'F' => [31, 16, 16, 30, 16, 16, 16],
                'G' => [15, 16, 16, 19, 17, 17, 15],
                'H' => [17, 17, 17, 31, 17, 17, 17],
                'I' => [14, 4, 4, 4, 4, 4, 14],
                'J' => [7, 2, 2, 2, 2, 18, 12],
                'K' => [17, 18, 20, 24, 20, 18, 17],
                'L' => [16, 16, 16, 16, 16, 16, 31],
                'M' => [17, 27, 21, 21, 17, 17, 17],
                'N' => [17, 25, 21, 21, 19, 17, 17],
                'O' => [14, 17, 17, 17, 17, 17, 14],
                'P' => [30, 17, 17, 30, 16, 16, 16],
                'R' => [30, 17, 17, 30, 20, 18, 17],
                'S' => [15, 16, 16, 14, 1, 1, 30],
                'T' => [31, 4, 4, 4, 4, 4, 4],
                'U' => [17, 17, 17, 17, 17, 17, 14],
                'V' => [17, 17, 17, 17, 17, 10, 4],
                'W' => [17, 17, 17, 21, 21, 21, 10],
                'Y' => [17, 17, 10, 4, 4, 4, 4],
                '0' => [14, 17, 19, 21, 25, 17, 14],
                '1' => [4, 12, 4, 4, 4, 4, 14],
                '2' => [30, 1, 1, 14, 16, 16, 31],
                '5' => [31, 16, 16, 30, 1, 1, 30],
                '6' => [14, 16, 16, 30, 17, 17, 14],
                '.' => [0, 0, 0, 0, 0, 6, 6],
                '-' => [0, 0, 0, 31, 0, 0, 0],
                _ => continue,
            };
            for (j, row) in rows.into_iter().enumerate() {
                for i in 0..5 {
                    if row & (16 >> i) == 0 {
                        continue;
                    }
                    let a =
                        origin + right * ((k * 6 + i) as f32 * unit) - Vec3::Y * (j as f32 * unit);
                    let h = Vec3::Y * unit;
                    let w = right * unit;
                    self.quad(a - h, a - h + w, a + w, a, col);
                }
            }
        }
    }
}

fn perimeter(y: &mut Yard) {
    // A corrugated service wall with a long eye-level datum and 2 m bays.
    y.solid(Vec3::new(0., 2., -8.10), Vec3::new(24., 4., 0.2), STEEL);
    for i in -6..6 {
        let x = i as f32 * 2. + 1.;
        y.box_at(
            Vec3::new(x, 2., -7.98),
            Vec3::new(1.95, 3.85, 0.05),
            if i % 2 == 0 { 0x435056 } else { 0x48555a },
        );
        for j in -4..=4 {
            y.box_at(
                Vec3::new(x + j as f32 * 0.21, 0.73, -7.935),
                Vec3::new(0.06, 1.32, 0.06),
                INK,
            );
        }
        y.box_at(Vec3::new(x - 1., 2., -7.91), Vec3::new(0.09, 4., 0.18), INK);
    }
    for (height, h, c) in [
        (0.14, 0.28, 0x73858a),
        (1.65, 0.036, YELLOW),
        (3.92, 0.16, TEAL),
    ] {
        y.box_at(Vec3::new(0., height, -7.81), Vec3::new(24., h, 0.07), c);
    }
    y.sign("SOLFALL", Vec3::new(0., 2.88, -7.78), Vec3::X, 0.112, CREAM);
    y.sign(
        "WORKSHOP   YARD",
        Vec3::new(0., 2.02, -7.78),
        Vec3::X,
        0.041,
        YELLOW,
    );
    y.sign(
        "1.65 M",
        Vec3::new(-9., 1.96, -7.78),
        Vec3::X,
        0.047,
        YELLOW,
    );
    y.sign("01", Vec3::new(9., 2.9, -7.78), Vec3::X, 0.15, CREAM);
    for side in [-1., 1.] {
        let x = 12.1 * side;
        y.solid(Vec3::new(x, 0.58, 0.), Vec3::new(0.2, 1.16, 16.), INK);
        for i in -4..4 {
            y.box_at(
                Vec3::new(x, 0.56, i as f32 * 2. + 1.),
                Vec3::new(0.24, 0.9, 1.94),
                TEAL,
            );
        }
        y.box_at(Vec3::new(x, 1.12, 0.), Vec3::new(0.26, 0.08, 16.), YELLOW);
    }
    y.solid(Vec3::new(0., 0.56, 8.1), Vec3::new(24., 1.12, 0.20), STEEL);
    for i in -6..=6 {
        let x = i as f32 * 2.;
        y.box_at(Vec3::new(x, 0.55, 8.), Vec3::new(0.14, 1.14, 0.17), INK);
    }
    y.box_at(
        Vec3::new(0., 1.12, 8.06),
        Vec3::new(24., 0.09, 0.27),
        YELLOW,
    );
    // East-facing run finishes against a large sight mark.
    y.solid(
        Vec3::new(11.89, 1.65, 5.6),
        Vec3::new(0.22, 3.30, 3.50),
        INK,
    );
    y.box_at(
        Vec3::new(11.76, 1.65, 5.6),
        Vec3::new(0.04, 3.15, 3.32),
        TEAL,
    );
    y.sign("10 M", Vec3::new(11.725, 2.53, 5.6), Vec3::Z, 0.112, CREAM);
    y.sign(
        "SPRINT",
        Vec3::new(11.725, 0.73, 5.6),
        Vec3::Z,
        0.064,
        CREAM,
    );
    for z in [-1., 1.] {
        y.box_at(
            Vec3::new(11.72, 1.65, 5.6 + z),
            Vec3::new(0.045, 0.035, 1.18),
            YELLOW,
        );
    }
    y.cylinder(
        Vec3::new(11.72, 1.65, 5.6),
        0.29,
        0.04,
        Quat::from_rotation_z(1.5707964),
        YELLOW,
    );
    y.cylinder(
        Vec3::new(11.68, 1.65, 5.6),
        0.18,
        0.04,
        Quat::from_rotation_z(1.5707964),
        INK,
    );
    y.cylinder(
        Vec3::new(11.64, 1.65, 5.6),
        0.058,
        0.04,
        Quat::from_rotation_z(1.5707964),
        CREAM,
    );
}

fn obstacles(y: &mut Yard) {
    // A doorway centered at (0,2), opening onto the machine aisle.
    for x in [-0.72, 0.72] {
        y.solid(Vec3::new(x, 1., 2.), Vec3::new(0.44, 2., 0.35), TEAL);
        y.box_at(Vec3::new(x, 1., 2.18), Vec3::new(0.24, 1.40, 0.03), TRIM);
        for h in [0.15, 1.85] {
            y.box_at(Vec3::new(x, h, 2.), Vec3::new(0.455, 0.25, 0.39), INK);
        }
    }
    y.solid(Vec3::new(0., 2.24, 2.), Vec3::new(1.88, 0.48, 0.35), INK);
    y.sign("2.0 M", Vec3::new(0., 2.24, 2.18), Vec3::X, 0.041, YELLOW);
    for (x, h, label, c) in [(-6., 1., "1 M", TEAL), (5., 0.5, "0.5 M", CLAY)] {
        let w = if h == 1. { 1. } else { 1.6 };
        y.solid(Vec3::new(x, h * 0.5, 2.), Vec3::new(w, h, 1.), c);
        y.sign(label, Vec3::new(x, h * 0.5, 2.505), Vec3::X, 0.038, CREAM);
        y.box_at(
            Vec3::new(x, h - 0.035, 2.),
            Vec3::new(w + 0.01, 0.07, 1.01),
            YELLOW,
        );
    }
    // Half metre gap and a thin L-shaped wall.
    for x in [6., 8.] {
        y.solid(Vec3::new(x, 1.1, -5.), Vec3::new(1.5, 2.2, 0.38), CLAY);
        y.box_at(Vec3::new(x, 1.94, -4.80), Vec3::new(1.48, 0.41, 0.03), INK);
        y.sign("0.5 M", Vec3::new(x, 1.94, -4.77), Vec3::X, 0.037, CREAM);
    }
    for (p, s) in [
        (Vec3::new(9., 1., -1.), Vec3::new(0.2, 2., 3.)),
        (Vec3::new(7.4, 1., -2.4), Vec3::new(3., 2., 0.2)),
    ] {
        y.solid(p, s, 0x77868a);
        y.box_at(
            p + Vec3::Y * 0.72,
            Vec3::new(s.x + 0.008, 0.12, s.z + 0.008),
            YELLOW,
        );
    }
    for (x, h) in [(-2., 3.), (2., 2.)] {
        y.blocks
            .push(Block::new(Vec3::new(x, h / 2., -2.), Vec3::new(2., h, 2.)));
    }
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut y = Yard::default();
    obstacles(&mut y);
    perimeter(&mut y);
    machines::machines(&mut y);
    let (floor, paint) = platform::pad(&y);
    commands.spawn((
        Mesh3d(meshes.add(floor)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(paint)),
            unlit: true,
            ..default()
        })),
    ));
    y.distant = true;
    backdrop::backdrop(&mut y);
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, y.points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, y.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, y.colors);
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            cull_mode: None,
            ..default()
        })),
    ));
    commands.insert_resource(Walls(y.blocks));
}

#[cfg(test)]
pub fn test_blocks() -> Vec<Block> {
    let mut y = Yard::default();
    obstacles(&mut y);
    perimeter(&mut y);
    y.blocks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Motion;

    #[test]
    fn land_on_the_one_metre_block() {
        let blocks = test_blocks();
        let mut body = Motion::new(Vec3::new(-6., 0., 3.6));
        for i in 0..35 {
            let dir = if i < 23 { Vec3::NEG_Z } else { Vec3::ZERO };
            body.step(crate::STEP, dir, false, i == 0, &blocks);
        }
        assert!(body.grounded && (body.feet.y - 1.).abs() < 0.001);
    }

    #[test]
    fn walking_stops_at_the_hurdle_and_both_door_posts() {
        let blocks = test_blocks();
        for (x, front) in [(5., 2.5), (-0.72, 2.175), (0.72, 2.175)] {
            let mut body = Motion::new(Vec3::new(x, 0., 5.6));
            for _ in 0..60 {
                body.step(1. / 60., Vec3::NEG_Z, false, false, &blocks);
            }
            let expected = front + crate::motion::RADIUS;
            assert!(
                (body.feet.z - expected).abs() < 0.001,
                "missed obstacle at x={x}"
            );
        }
    }

    #[test]
    fn walk_actual_yard_and_check_boundaries() {
        let blocks = test_blocks();
        let run = |start: Vec3, dir: Vec3, seconds: u32| {
            let mut body = Motion::new(start);
            for _ in 0..60 * seconds {
                body.step(1. / 60., dir, false, false, &blocks);
            }
            body.feet
        };
        let end = run(SPAWN, Vec3::X, 6);
        assert!(end.x > 11. && end.x < 11.6);
        let aisle = run(Vec3::new(0., 0., 5.6), Vec3::NEG_Z, 2);
        assert!(aisle.z < -4.);
        let slot = run(Vec3::new(7., 0., -3.), Vec3::NEG_Z, 2);
        assert!(slot.z > -5. && slot.z < -4.);
        let stop = run(Vec3::new(0., 0., -2.), Vec3::X, 1);
        assert!((stop.x - 0.70).abs() < 0.001);
    }
}
