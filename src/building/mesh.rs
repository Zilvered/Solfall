//! Batch a room or an entire site into one opaque mesh plus optional glass
//! and lettering. All positions are in world space. Rebuild on edits only.
use super::*;
use crate::{signs, surface, yard};
use bevy::render::{
    mesh::Indices, render_asset::RenderAssetUsages, render_resource::PrimitiveTopology,
};

pub fn solid_material() -> StandardMaterial {
    StandardMaterial {
        unlit: true,
        ..default()
    }
}

pub fn glass_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.64, 0.83, 0.86, 0.29),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..solid_material()
    }
}

pub fn ghost_material(valid: bool) -> StandardMaterial {
    StandardMaterial {
        base_color: if valid {
            Color::srgba(0.38, 0.87, 0.71, 0.46)
        } else {
            Color::srgba(1.0, 0.36, 0.24, 0.48)
        },
        alpha_mode: AlphaMode::Blend,
        ..solid_material()
    }
}

pub fn letter_material(atlas: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(atlas),
        alpha_mode: AlphaMode::Blend,
        ..solid_material()
    }
}

pub struct MeshBatch {
    pub solid: Mesh,
    pub glass: Option<Mesh>,
    /// The generated label texture already includes filtered mip levels.
    pub lettering: Option<(Mesh, Image)>,
}

impl MeshBatch {
    pub fn new<'a>(pieces: impl IntoIterator<Item = &'a Piece>) -> Self {
        let pieces: Vec<_> = pieces.into_iter().collect();
        let mut batch = Self::surfaces(pieces.iter().copied());
        batch.lettering = Self::labels(pieces);
        batch
    }

    /// Geometry can be rebuilt independently of the cached site-wide atlas.
    pub fn surfaces<'a>(pieces: impl IntoIterator<Item = &'a Piece>) -> Self {
        let mut solid = Faces::default();
        let mut glass = Faces::default();
        for piece in pieces {
            let p = &piece.plan;
            form(&mut solid, piece);
            if p.shape == Shape::Window {
                pane(&mut glass, p);
            }
        }
        Self {
            solid: solid.mesh(),
            glass: (!glass.positions.is_empty()).then(|| glass.mesh()),
            lettering: None,
        }
    }

    pub fn labels<'a>(pieces: impl IntoIterator<Item = &'a Piece>) -> Option<(Mesh, Image)> {
        let mut names = Vec::new();
        for piece in pieces {
            let p = &piece.plan;
            if p.shape == Shape::Sign {
                let label = match p.sign.as_ref().filter(|s| s.valid()) {
                    Some(Sign::Label(s)) => s.clone(),
                    Some(Sign::FirstPlate(n)) => format!("FIRST PLATE  {n:04}"),
                    Some(Sign::ExitStamp(s)) => format!("FIRST SHIFT  {s}"),
                    None => "WORKSHOP".to_owned(),
                };
                names.push((p, label));
            }
        }
        (!names.is_empty()).then(|| {
            let labels: Vec<_> = names
                .iter()
                .map(|(p, label)| signs::Sign {
                    text: label,
                    p: p.point(0., 3.35, -1.185),
                    // Forward is -Z, so the reader's right is local -X.
                    right: -p.right(),
                    height: 0.197,
                    color: 0xf4e4c2,
                })
                .collect();
            let (mesh, mut atlas) = signs::plaques(&labels, 1.32);
            surface::mipmaps(&mut atlas);
            (mesh, atlas)
        })
    }
}

impl Piece {
    /// Use the real construction mesh and finishes for build shortcuts.
    pub(crate) fn icon(plan: Plan) -> Image {
        let mut faces = Faces::default();
        let piers = if plan.shape == Shape::Foundation {
            [0.8; 4]
        } else {
            [0.; 4]
        };
        form(
            &mut faces,
            &Piece {
                plan,
                open: false,
                piers,
            },
        );
        solfall::pictograms::model_icon(faces.indices.as_chunks::<3>().0.iter().map(|tri| {
            let points = tri.map(|i| faces.positions[i as usize]);
            let [r, g, b, _] = faces.colors[tri[0] as usize];
            let [r, g, b, _] = Srgba::from(LinearRgba::rgb(r, g, b)).to_u8_array();
            (points, u32::from_be_bytes([0, r, g, b]))
        }))
    }

    /// Preview geometry contains opaque and glazed surfaces in a single,
    /// neutral vertex tint. Changing validity only needs a material swap.
    pub fn ghost(&self) -> Mesh {
        let mut faces = Faces {
            neutral: true,
            ..default()
        };
        form(&mut faces, self);
        if self.plan.shape == Shape::Window {
            pane(&mut faces, &self.plan);
        }
        faces.mesh()
    }
}

#[derive(Default)]
struct Faces {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    neutral: bool,
}

impl Faces {
    fn face(&mut self, vertices: [Vec3; 4], color: u32) {
        let index = self.positions.len() as u32;
        let [a, b, c, _] = vertices;
        let normal = (b - a).cross(c - a).normalize();
        let tint = if self.neutral {
            [1.; 4]
        } else {
            // Warm sun and blue skylight, baked per facet. Matte surfaces
            // retain a readable profile even with all lighting effects off.
            let base = LinearRgba::from(Color::srgb_u8(
                (color >> 16) as u8,
                (color >> 8) as u8,
                color as u8,
            ));
            let sun = normal.dot(yard::SUN.normalize()).max(0.);
            let sky = 0.46 + normal.y * 0.18;
            [
                base.red * (sky + 0.69 * sun),
                base.green * (sky + 0.03 + 0.61 * sun),
                base.blue * (sky + 0.10 + 0.49 * sun),
                1.,
            ]
        };
        self.positions.extend(vertices.map(|v| v.to_array()));
        self.normals.extend([normal.to_array(); 4]);
        self.colors.extend([tint; 4]);
        self.indices
            .extend([index, index + 1, index + 2, index, index + 2, index + 3]);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

const IRON: u32 = 0x30393b;
const EDGE: u32 = 0x697576;
const COPPER: u32 = 0xb47242;
const STONE: u32 = 0x88857a;
const CREAM: u32 = 0xffdb91;

struct Frame<'a> {
    faces: &'a mut Faces,
    plan: &'a Plan,
    skin: [u32; 3],
    beam: u32,
}

fn pane(faces: &mut Faces, p: &Plan) {
    faces.face(
        [
            p.point(-0.87, 1.05, -1.),
            p.point(-0.87, 2.93, -1.),
            p.point(0.87, 2.93, -1.),
            p.point(0.87, 1.05, -1.),
        ],
        0xffffff,
    );
}

fn form(faces: &mut Faces, piece: &Piece) {
    let p = &piece.plan;
    let (skin, beam) = match p.finish {
        Finish::Timber => ([0x9e724d, 0xa87951, 0x956944], 0x67462f),
        Finish::Metal => ([0x426768, 0x456b6b, 0x3d6162], 0x2d4647),
    };
    let mut frame = Frame {
        faces,
        plan: p,
        skin,
        beam,
    };
    match p.shape {
        Shape::Foundation | Shape::Floor | Shape::FlatRoof => frame.deck(piece.piers),
        Shape::Wall | Shape::Window | Shape::Doorway => frame.wall(piece.open),
        Shape::PitchedRoof => frame.roof(),
        Shape::Stair => frame.stair(),
        Shape::Railing => frame.railing(),
        Shape::Column => frame.column(),
        Shape::Lamp => frame.lamp(),
        Shape::Sign => frame.sign(),
    }
}

impl Frame<'_> {
    fn block(&mut self, center: [f32; 3], size: [f32; 3], color: u32) {
        self.prism(center, size, Quat::IDENTITY, color);
    }

    fn prism(&mut self, [x, y, z]: [f32; 3], size: [f32; 3], rotation: Quat, color: u32) {
        let p = self.plan.point(x, y, z);
        let axes = [self.plan.right(), Vec3::Y, -self.plan.forward()];
        let basis = Mat3::from_cols(axes[0], axes[1], axes[2]) * Mat3::from_quat(rotation);
        let x = basis.x_axis * (size[0] / 2.);
        let y = basis.y_axis * (size[1] / 2.);
        let z = basis.z_axis * (size[2] / 2.);
        for (a, b, c) in [(x, y, z), (y, z, x), (z, x, y)] {
            self.faces.face(
                [p + a - b - c, p + a + b - c, p + a + b + c, p + a - b + c],
                color,
            );
            self.faces.face(
                [p - a - b - c, p - a - b + c, p - a + b + c, p - a + b - c],
                color,
            );
        }
    }

    fn deck(&mut self, piers: [f32; 4]) {
        let top = if self.plan.shape == Shape::FlatRoof {
            STORY as f32
        } else {
            0.
        };
        self.block([0., top - 0.085, 0.], [1.994, 0.15, 1.994], self.beam);
        let count = if self.plan.finish == Finish::Timber {
            8
        } else {
            4
        };
        let spacing = BAY / count as f32;
        for i in 0..count {
            self.block(
                [0., top - 0.008, (i as f32 + 0.5) * spacing - 1.],
                [1.989, 0.046, spacing - 0.009],
                self.skin[i % 3],
            );
        }
        for side in [-1., 1.] {
            self.block([side * 0.942, top - 0.145, 0.], [0.11, 0.07, 1.992], IRON);
        }
        for (depth, (x, z)) in piers.into_iter().zip(space::CORNERS) {
            if depth <= SLAB {
                continue;
            }
            // Extend a little below the footing to meet a sloping surface.
            let height = depth - 0.08;
            self.block([x, -0.15 - height / 2., z], [0.24, height, 0.24], self.beam);
            self.block([x, -depth + 0.025, z], [0.35, 0.19, 0.35], STONE);
            self.block([x, -0.22, z], [0.30, 0.115, 0.30], IRON);
        }
    }

    fn wall(&mut self, open: bool) {
        let wall = STORY as f32 - SLAB;
        for s in [-1., 1.] {
            self.block([s * 0.93, wall / 2., -1.], [0.136, wall, 0.17], self.beam);
            self.block([s * 0.93, 0.105, -1.], [0.14, 0.21, 0.18], IRON);
        }
        self.block([0., wall - 0.065, -1.], [1.99, 0.13, 0.18], IRON);
        self.panels(2.93, wall - 0.13);
        self.block([0., 2.93, -1.], [1.81, 0.105, 0.16], self.beam);
        match self.plan.shape {
            Shape::Window => {
                self.panels(0., 1.05);
                self.block([0., 1.05, -1.], [1.80, 0.084, 0.18], IRON);
                self.block([0., 2.03, -1.], [1.72, 0.05, 0.08], self.beam);
                self.block([0., 1.99, -1.], [0.06, 1.86, 0.08], self.beam);
            }
            Shape::Doorway => self.shutter(open),
            _ => self.panels(0., 2.93),
        }
    }

    fn panels(&mut self, low: f32, high: f32) {
        let n = if self.plan.finish == Finish::Timber {
            8
        } else {
            4
        };
        let pitch = 1.73 / n as f32;
        let height = high - low;
        self.block([0., low + height / 2., -1.], [1.73, height, 0.065], IRON);
        for i in 0..n {
            self.block(
                [(i as f32 + 0.5) * pitch - 0.865, low + height / 2., -1.],
                [pitch - 0.009, height, 0.107],
                self.skin[i % 3],
            );
        }
    }

    fn shutter(&mut self, open: bool) {
        for s in [-1., 1.] {
            self.block(
                [s * 0.812, DOOR_HEIGHT / 2., -1.],
                [0.104, DOOR_HEIGHT, 0.18],
                IRON,
            );
            for h in [0.27, 2.16] {
                self.block([s * 0.81, h, -1.], [0.067, 0.118, 0.188], COPPER);
            }
        }
        self.block(
            [0., 2.687, -1.],
            [1.74, 2.934 - DOOR_HEIGHT, 0.152],
            self.beam,
        );
        self.block([0., 2.505, -1.], [1.70, 0.125, 0.18], EDGE);
        if open {
            return;
        }
        self.block(
            [0., DOOR_HEIGHT / 2., -1.],
            [DOOR_WIDTH, DOOR_HEIGHT, 0.043],
            IRON,
        );
        for i in 0..10 {
            let pitch = DOOR_HEIGHT / 10.;
            self.block(
                [0., (i as f32 + 0.5) * pitch, -1.],
                [DOOR_WIDTH, pitch - 0.012, 0.079],
                self.skin[i % 3],
            );
        }
        self.block([0., 0.046, -1.], [DOOR_WIDTH, 0.091, 0.113], IRON);
        for s in [-1., 1.] {
            self.block([0., 0.91, -1. + s * 0.061], [0.37, 0.066, 0.045], COPPER);
        }
    }

    fn roof(&mut self) {
        let base = STORY as f32;
        let slope = RIDGE.atan();
        let run = 1.0_f32.hypot(RIDGE);
        for side in [-1., 1.] {
            let angle = Quat::from_rotation_z(-side * slope);
            self.prism(
                [side * 0.5, base + RIDGE / 2. - 0.085, 0.],
                [run, 0.135, 1.99],
                angle,
                self.skin[0],
            );
            for z in [-0.94, -0.47, 0., 0.47, 0.94] {
                self.prism(
                    [side * 0.5, base + RIDGE / 2. + 0.005, z],
                    [run, 0.038, 0.047],
                    angle,
                    self.beam,
                );
            }
            self.block(
                [side * 0.964, base - 0.082, 0.],
                [0.085, 0.173, 1.994],
                IRON,
            );
        }
        self.block([0., base + RIDGE - 0.019, 0.], [0.14, 0.084, 1.995], EDGE);
    }

    fn stair(&mut self) {
        let tread = BAY / RISERS as f32;
        for i in 0..RISERS {
            let z = 1. - (i as f32 + 0.5) * tread;
            let top = (i + 1) as f32 / RISERS as f32;
            self.block(
                [0., top - 0.036, z],
                [1.96, 0.072, tread - 0.008],
                self.skin[i % 3],
            );
            self.block(
                [0., top - 0.103, z + tread / 2. - 0.032],
                [1.93, 0.12, 0.046],
                self.beam,
            );
            self.block(
                [0., top - 0.03, z + tread / 2. - 0.027],
                [1.97, 0.064, 0.054],
                EDGE,
            );
        }
        for side in [-1., 1.] {
            self.prism(
                [side * 0.823, 0.447, 0.],
                [0.106, 0.151, 2.196],
                Quat::from_rotation_x(0.5_f32.atan()),
                IRON,
            );
        }
    }

    fn railing(&mut self) {
        for side in [-1., 1.] {
            self.block([side * 0.894, 0.524, -1.], [0.074, 1.048, 0.086], self.beam);
            self.block([side * 0.894, 0.047, -1.], [0.137, 0.093, 0.118], IRON);
        }
        self.block([0., 1.056, -1.], [1.995, 0.088, 0.12], self.skin[1]);
        self.block([0., 0.568, -1.], [1.986, 0.063, 0.076], self.beam);
        self.block([0., 0.113, -1.], [1.975, 0.135, 0.055], self.skin[2]);
    }

    fn column(&mut self) {
        let wall = STORY as f32 - SLAB;
        self.block([-1., wall / 2., -1.], [0.19, wall, 0.19], self.skin[1]);
        for h in [0.108, wall - 0.108] {
            self.block([-1., h, -1.], [0.24, 0.216, 0.24], IRON);
            self.block([-1., h, -1.], [0.247, 0.028, 0.247], EDGE);
        }
    }

    fn sign(&mut self) {
        let plaque = match self.plan.sign {
            Some(Sign::FirstPlate(_)) => 0x394244,
            Some(Sign::ExitStamp(_)) => 0x234548,
            _ => self.beam,
        };
        let trim = if matches!(
            self.plan.sign,
            Some(Sign::FirstPlate(_) | Sign::ExitStamp(_))
        ) {
            COPPER
        } else {
            self.skin[1]
        };
        self.block([0., 3.35, -1.13], [1.58, 0.5, 0.081], trim);
        self.block([0., 3.35, -1.171], [1.514, 0.428, 0.022], plaque);
        for side in [-1., 1.] {
            self.block([side * 0.718, 3.35, -1.181], [0.04, 0.04, 0.014], EDGE);
        }
    }

    fn lamp(&mut self) {
        self.block([-0.60, 2.96, -1.135], [0.126, 0.226, 0.094], self.beam);
        self.block([-0.60, 3.02, -1.262], [0.061, 0.071, 0.265], IRON);
        self.block([-0.60, 2.954, -1.307], [0.257, 0.081, 0.243], self.skin[0]);
        self.block([-0.60, 2.80, -1.307], [0.168, 0.242, 0.161], CREAM);
        self.block([-0.60, 2.681, -1.307], [0.202, 0.058, 0.194], IRON);
        for side in [-1., 1.] {
            self.block(
                [-0.60 + side * 0.089, 2.81, -1.39],
                [0.018, 0.226, 0.026],
                IRON,
            );
        }
    }
}
