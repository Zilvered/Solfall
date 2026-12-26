//! Build the fixed workshop yard, its signs, and the distant panorama at startup.
use crate::{backdrop, machines, motion::Block, platform, signs, surface};
use bevy::{
    pbr::NotShadowCaster,
    prelude::*,
    render::{render_asset::RenderAssetUsages, render_resource::PrimitiveTopology},
};
use std::f32::consts::TAU;
pub const SPAWN: Vec3 = Vec3::new(-10., 0., 5.6);
pub const SKY: Color = Color::srgb(0.43, 0.61, 0.79);
const INK: u32 = 0x232a2e;
const TEAL: u32 = 0x315354;
const TRIM: u32 = 0x678282;
const YELLOW: u32 = 0xd1a251;
const CREAM: u32 = 0xeedac0;
const STEEL: u32 = 0x484b4e;
const CLAY: u32 = 0xac552f;
pub const SUN: Vec3 = Vec3::new(-0.94, 1.0, 0.52);

#[derive(Resource)]
pub struct Walls(pub Vec<Block>);
#[derive(Default)]
pub struct Yard {
    pub points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    normals: Vec<[f32; 3]>,
    finishes: Vec<[f32; 2]>,
    pub blocks: Vec<Block>,
    signs: Vec<signs::Sign>,
}
impl Yard {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, hex: u32) {
        let rgb = LinearRgba::from(Color::srgb_u8(
            (hex >> 16) as u8,
            (hex >> 8) as u8,
            hex as u8,
        ));
        self.finishes.extend([machines::finish(hex); 3]);
        self.scenic_tri([a, b, c], [[rgb.red, rgb.green, rgb.blue, 1.]; 3]);
    }

    pub fn scenic_tri(&mut self, [a, b, c]: [Vec3; 3], colors: [[f32; 4]; 3]) {
        let normal = (b - a).cross(c - a).normalize_or_zero().to_array();
        self.points
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.colors.extend(colors);
        self.normals.extend([normal; 3]);
    }

    pub(crate) fn into_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        // Props project grain in world space, leaving UV0 free for the finish.
        // The separately built backdrop needs no material attributes.
        if !self.finishes.is_empty() {
            debug_assert_eq!(self.finishes.len(), mesh.count_vertices());
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.finishes);
        }
        mesh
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
    fn capped_solid(&mut self, p: Vec3, size: Vec3, col: u32, cap: Vec3) {
        // Keep the full collider. End the body inside the cap so only the
        // yellow face reaches the top, even at a grazing camera angle.
        self.blocks.push(Block::new(p, size));
        let inset = Vec3::Y * (cap.y * 0.5);
        self.box_at(p - inset * 0.5, size - inset, col);
        self.box_at(p + Vec3::Y * (size.y * 0.5) - inset, cap, YELLOW);
    }
    fn sign(&mut self, text: &'static str, p: Vec3, right: Vec3, height: f32, color: u32) {
        self.signs.push(signs::Sign {
            text,
            p,
            right,
            height,
            color,
        });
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
            if i % 2 == 0 { 0x333639 } else { 0x373b3f },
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
        (0.14, 0.28, 0x636466),
        (1.65, 0.036, YELLOW),
        (3.92, 0.16, 0x71706b),
    ] {
        y.box_at(Vec3::new(0., height, -7.81), Vec3::new(24., h, 0.07), c);
    }
    y.sign("SOLFALL", Vec3::new(0., 3.01, -7.78), Vec3::X, 0.79, CREAM);
    y.sign(
        "WORKSHOP YARD",
        Vec3::new(0., 2.06, -7.78),
        Vec3::X,
        0.34,
        YELLOW,
    );
    y.sign("1.65 M", Vec3::new(-9., 1.96, -7.78), Vec3::X, 0.32, YELLOW);
    y.sign("01", Vec3::new(9., 3., -7.78), Vec3::X, 0.9, CREAM);
    for side in [-1., 1.] {
        let x = 12.1 * side;
        y.capped_solid(
            Vec3::new(x, 0.58, 0.),
            Vec3::new(0.2, 1.16, 16.),
            INK,
            Vec3::new(0.26, 0.08, 16.),
        );
        for i in -4..4 {
            y.box_at(
                Vec3::new(x, 0.56, i as f32 * 2. + 1.),
                Vec3::new(0.24, 0.9, 1.94),
                TEAL,
            );
        }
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
    y.sign("10 M", Vec3::new(11.725, 2.53, 5.6), Vec3::Z, 0.79, CREAM);
    y.sign("SPRINT", Vec3::new(11.725, 0.73, 5.6), Vec3::Z, 0.45, CREAM);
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
    y.sign("2.0 M", Vec3::new(0., 2.24, 2.18), Vec3::X, 0.28, YELLOW);
    for (x, h, label, c) in [(-6., 1., "1 M", TEAL), (5., 0.5, "0.5 M", CLAY)] {
        let w = if h == 1. { 1. } else { 1.6 };
        y.capped_solid(
            Vec3::new(x, h * 0.5, 2.),
            Vec3::new(w, h, 1.),
            c,
            Vec3::new(w + 0.01, 0.07, 1.01),
        );
        y.sign(label, Vec3::new(x, h * 0.5, 2.505), Vec3::X, 0.27, CREAM);
    }
    // Half metre gap and a thin L-shaped wall.
    for x in [6., 8.] {
        y.solid(Vec3::new(x, 1.1, -5.), Vec3::new(1.5, 2.2, 0.38), CLAY);
        y.box_at(Vec3::new(x, 1.94, -4.80), Vec3::new(1.48, 0.41, 0.03), INK);
        y.sign("0.5 M", Vec3::new(x, 1.94, -4.77), Vec3::X, 0.26, CREAM);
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
    mut finishes: ResMut<Assets<surface::Finish>>,
) {
    let mut y = Yard::default();
    obstacles(&mut y);
    perimeter(&mut y);
    let first_machine = y.points.len();
    machines::machines(&mut y);
    let clearance = crate::occlusion::clearance(&y.points[first_machine..]);
    let (floor, mut paint) = platform::pad(&y.blocks);
    surface::mipmaps(&mut paint);
    let finish = finishes.add(surface::Finish::new(paint, clearance, &mut images));
    commands.spawn((
        Mesh3d(meshes.add(floor)),
        MeshMaterial3d(finish.clone()),
        NotShadowCaster,
    ));
    let (sign_mesh, mut atlas) = signs::lettering(&y.signs);
    surface::mipmaps(&mut atlas);
    commands.spawn((
        Mesh3d(meshes.add(sign_mesh)),
        NotShadowCaster,
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(atlas)),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
    ));
    commands.insert_resource(Walls(std::mem::take(&mut y.blocks)));
    commands.spawn((Mesh3d(meshes.add(y.into_mesh())), MeshMaterial3d(finish)));

    let mut world = Yard::default();
    backdrop::backdrop(&mut world);
    commands.spawn((
        Mesh3d(meshes.add(world.into_mesh())),
        NotShadowCaster,
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            cull_mode: None,
            ..default()
        })),
    ));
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

    #[test]
    fn only_the_workshop_mesh_carries_per_vertex_finishes() {
        let mut props = Yard::default();
        obstacles(&mut props);
        perimeter(&mut props);
        machines::machines(&mut props);
        assert_eq!(props.finishes.len(), props.points.len());
        assert!(props.into_mesh().contains_attribute(Mesh::ATTRIBUTE_COLOR));
        let mut scenery = Yard::default();
        backdrop::backdrop(&mut scenery);
        assert!(scenery.finishes.is_empty());
    }

    #[test]
    fn prop_surfaces_keep_distinct_finishes_on_all_three_corners() {
        use machines::{COPPER, STEEL, TEAL};
        let mut yard = Yard::default();
        for color in [STEEL, COPPER, TEAL, CREAM] {
            yard.tri(Vec3::ZERO, Vec3::X, Vec3::Y, color);
        }
        let mesh = yard.into_mesh();
        let Some(bevy::render::mesh::VertexAttributeValues::Float32x2(data)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("missing prop finish data");
        };
        assert_eq!(data.len(), 12);
        for face in data.as_chunks::<3>().0 {
            assert_eq!(face, &[face[0]; 3]);
            assert!(face[0].iter().all(|v| (0.0..=1.0).contains(v)));
        }
        assert!(data[0][0] < data[3][0] && data[3][0] < data[6][0]);
        assert!(data[3][1] > data[6][1]);
        assert_eq!(data[9][1], 0.);
    }
    use crate::motion::Motion;

    #[test]
    fn only_one_quad_reaches_each_hurdle_and_side_wall_top() {
        let mut yard = Yard::default();
        obstacles(&mut yard);
        perimeter(&mut yard);
        for (x, z, h) in [
            (-6., 2., 1.),
            (5., 2., 0.5),
            (-12.1, 0., 1.16),
            (12.1, 0., 1.16),
        ] {
            let block = yard
                .blocks
                .iter()
                .find(|b| b.min.x < x && x < b.max.x && b.min.z < z && z < b.max.z)
                .unwrap();
            assert_eq!(block.max.y, h);
            // Include the trim overhang when counting triangles at collider height.
            let faces = yard.points.as_chunks::<3>().0.iter().filter(|tri| {
                tri.iter().all(|&[u, y, v]| {
                    (y - h).abs() < 0.0001
                        && (block.min.x - 0.04..=block.max.x + 0.04).contains(&u)
                        && (block.min.z - 0.04..=block.max.z + 0.04).contains(&v)
                })
            });
            assert_eq!(faces.count(), 2, "overlapping or missing cap at x={x}");
        }
    }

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
