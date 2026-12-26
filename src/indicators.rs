//! Static station indicators. The caller owns station IDs, status and marker lifetime.
//! Place the lower edge at Plant::marker(id). Match the camera rotation for a
//! front-facing plate. Only replace Mesh3d when the displayed status changes.

use bevy::{
    pbr::NotShadowCaster,
    prelude::*,
    render::{render_asset::RenderAssetUsages, render_resource::PrimitiveTopology},
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Indicator {
    Running,
    WaitingTurn,
    NeedsInput,
    OutputFull,
    NeedsService,
    Warming,
    Paused,
    VentBlocked,
    Ready,
}

const STATES: [Indicator; 9] = {
    use Indicator::*;
    [
        Running,
        WaitingTurn,
        NeedsInput,
        OutputFull,
        NeedsService,
        Warming,
        Paused,
        VentBlocked,
        Ready,
    ]
};

/// Shared geometry and one unlit material keep symbols legible in cast shadows.
#[derive(Resource)]
pub struct Plates {
    faces: HashMap<Indicator, Handle<Mesh>>,
    enamel: Handle<StandardMaterial>,
}

impl Plates {
    pub fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        Self {
            faces: STATES
                .into_iter()
                .map(|state| (state, meshes.add(face(state))))
                .collect(),
            enamel: materials.add(StandardMaterial {
                unlit: true,
                ..default()
            }),
        }
    }

    pub fn mesh(&self, state: Indicator) -> Mesh3d {
        Mesh3d(self.faces[&state].clone())
    }

    pub fn marker(&self, state: Indicator, position: Vec3, camera_rotation: Quat) -> impl Bundle {
        (
            self.mesh(state),
            MeshMaterial3d(self.enamel.clone()),
            Transform::from_translation(position).with_rotation(camera_rotation),
            NotShadowCaster,
        )
    }
}

// A 575 × 450 mm chamfered field plate. The raised tab sits high during
// production, in the middle for idle states and low when intervention is due.
const UNIT: f32 = 0.025;
const INK: f32 = 0.006;
const GROUND: u32 = 0x182327;
type Stroke = [i8; 4];

// Each stroke has two endpoints on a 12-unit square. Color is redundant.
fn design(state: Indicator) -> (u32, i8, &'static [Stroke]) {
    use Indicator::*;
    match state {
        Running => (
            0xa7d19d,
            5,
            &[[-5, 5, 0, 0], [0, 0, -5, -5], [1, 5, 6, 0], [6, 0, 1, -5]],
        ),
        WaitingTurn => (
            0xa3d7df,
            0,
            &[
                [-3, 6, 3, 6],
                [3, 6, 6, 3],
                [6, 3, 6, -3],
                [6, -3, 3, -6],
                [3, -6, -3, -6],
                [-3, -6, -6, -3],
                [-6, -3, -6, 3],
                [-6, 3, -3, 6],
                [0, 3, 0, 0],
                [0, 0, 2, -1],
            ],
        ),
        NeedsInput => (
            0xe6e0cb,
            -5,
            &[
                [0, 6, 0, -1],
                [-3, 2, 0, -1],
                [3, 2, 0, -1],
                [-5, -3, -5, -6],
                [-5, -6, 5, -6],
                [5, -6, 5, -3],
            ],
        ),
        OutputFull => (
            0xefb45f,
            -5,
            &[[-6, 0, 0, 0], [-5, 5, 0, 0], [0, 0, -5, -5], [5, 5, 5, -5]],
        ),
        NeedsService => (
            0xee9372,
            -5,
            &[
                [-6, 0, -4, 0],
                [-4, -3, -4, 3],
                [4, -3, 4, 3],
                [4, 0, 6, 0],
                [-1, -6, 1, 6],
            ],
        ),
        Warming => (
            0xf3c78d,
            3,
            &[
                [-5, -5, 5, -5],
                [-5, -1, -3, 2],
                [-3, 2, -5, 5],
                [-1, -1, 1, 2],
                [1, 2, -1, 5],
                [3, -1, 5, 2],
                [5, 2, 3, 5],
            ],
        ),
        Paused => (0xd0cec3, 0, &[[-3, -5, -3, 5], [3, -5, 3, 5]]),
        VentBlocked => (
            0xfaad73,
            -5,
            &[[-5, 6, 5, 6], [-4, 2, 4, -6], [4, 2, -4, -6]],
        ),
        Ready => (0xb9d9c7, 0, &[[-5, 0, -1, -4], [-1, -4, 6, 4]]),
    }
}

fn linear(hex: u32) -> [f32; 4] {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
        .to_linear()
        .to_f32_array()
}

#[derive(Default)]
struct Plate {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Plate {
    fn fill(&mut self, shape: &[Vec2], z: f32, color: u32) {
        let color = linear(color);
        for edge in shape[1..].array_windows::<2>() {
            for p in [shape[0], edge[0], edge[1]] {
                self.points.push([p.x * UNIT, (p.y + 9.) * UNIT, z]);
                self.colors.push(color);
            }
        }
    }

    fn stroke(&mut self, a: Vec2, b: Vec2, width: f32, z: f32, color: u32) {
        let along = (b - a).normalize() * (0.5 * width);
        let across = along.perp();
        let start = a - along;
        let end = b + along;
        self.fill(
            &[start - across, end - across, end + across, start + across],
            z,
            color,
        );
    }
}

fn face(state: Indicator) -> Mesh {
    let mut plate = Plate::default();
    for (inset, depth, color) in [(0., 0., 0x84908b), (0.65, 0.002, GROUND)] {
        let x = 11.5 - inset;
        let y = 9. - inset;
        let cut = 1.75 - inset * 0.5;
        plate.fill(
            &[
                Vec2::new(-x + cut, -y),
                Vec2::new(x - cut, -y),
                Vec2::new(x, -y + cut),
                Vec2::new(x, y - cut),
                Vec2::new(x - cut, y),
                Vec2::new(-x + cut, y),
                Vec2::new(-x, y - cut),
                Vec2::new(-x, -y + cut),
            ],
            depth,
            color,
        );
    }
    let (color, tab, lines) = design(state);
    let h = f32::from(tab);
    plate.stroke(
        Vec2::new(7.8, -5.5),
        Vec2::new(7.8, 5.5),
        2.2,
        0.003,
        0x445357,
    );
    plate.stroke(Vec2::new(6.8, h), Vec2::new(8.8, h), 2., 0.004, color);
    let point = |x: i8, y: i8| Vec2::new(f32::from(x) - 2.6, f32::from(y));
    for &[x1, y1, x2, y2] in lines {
        plate.stroke(point(x1, y1), point(x2, y2), 1.85, INK, color);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        // A later station can reuse this mesh after the first one is rendered.
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0., 0., 1.]; plate.points.len()],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, plate.points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, plate.colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[test]
    fn swapping_faces_retains_one_material_and_the_plant_anchor() {
        let mut meshes = Assets::default();
        let mut materials = Assets::default();
        let plates = Plates::new(&mut meshes, &mut materials);
        let mut world = World::new();
        let pos = Vec3::new(-2., 2.35, 4.);
        let rotation = Quat::from_rotation_y(0.67);
        let id = world
            .spawn(plates.marker(Indicator::Ready, pos, rotation))
            .id();
        let first = world.get::<Mesh3d>(id).unwrap().0.id();
        for state in STATES {
            world.entity_mut(id).insert(plates.mesh(state));
        }
        assert_eq!(first, world.get::<Mesh3d>(id).unwrap().0.id());
        assert_eq!(meshes.len(), STATES.len());
        assert_eq!(materials.len(), 1);
        assert!(world.get::<NotShadowCaster>(id).is_some());
        assert!(materials.get(&plates.enamel).unwrap().unlit);
        let transform = world.get::<Transform>(id).unwrap();
        assert_eq!(transform.translation, pos);
        assert_eq!(transform.rotation, rotation);
    }

    #[test]
    fn symbols_differ_without_color_or_tabs_at_eight_metres() {
        // Exercise 800 × 500 and 960 × 540 at 70° vertical FOV. Offsets model
        // camera motion across pixel boundaries without relying on MSAA.
        for half_height in [250., 270.] {
            let step = 8. * 35_f32.to_radians().tan() / half_height;
            for x in [-0.5, -0.25, 0., 0.25] {
                for y in [-0.5, -0.25, 0., 0.25] {
                    check_masks(step, Vec2::new(x, y));
                }
            }
        }
    }

    fn check_masks(step: f32, offset: Vec2) {
        let mut masks: Vec<Vec<bool>> = Vec::new();
        for state in STATES {
            let mesh = face(state);
            assert!(mesh.asset_usage.contains(RenderAssetUsages::MAIN_WORLD));
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing indicator geometry");
            };
            let glyph: Vec<_> = points
                .iter()
                .filter(|p| p[2] >= INK)
                .map(|p| Vec2::new(p[0], p[1]))
                .collect();
            let mut mask = Vec::new();
            for y in -9..=9 {
                for x in -9..=9 {
                    let p = Vec2::new(-2.6, 9.) * UNIT
                        + (Vec2::new(x as f32, y as f32) + offset) * step;
                    mask.push(
                        glyph.as_chunks::<3>().0.iter().any(|t| {
                            (0..3).all(|i| (t[(i + 1) % 3] - t[i]).perp_dot(p - t[i]) >= 0.)
                        }),
                    );
                }
            }
            assert!(mask.iter().filter(|&&v| v).count() >= 40, "{state:?}");
            for other in &masks {
                let changed = mask.iter().zip(other).filter(|(a, b)| a != b).count();
                assert!(changed >= 30, "{state:?} too similar");
            }
            masks.push(mask);
            let luminance = |[r, g, b, _]: [f32; 4]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let contrast =
                (luminance(linear(design(state).0)) + 0.05) / (luminance(linear(GROUND)) + 0.05);
            assert!(contrast >= 6., "{state:?} too dim");
        }
    }
}
