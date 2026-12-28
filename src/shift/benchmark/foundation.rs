//! The stress fixture bypasses normal site selection. Give its entire grid a
//! cleared, level deck so the same layout works across the river and bluff.
use super::factory;
use crate::{
    valley::{self, GRID, Valley},
    yard::Yard,
};
use bevy::prelude::*;

#[derive(Resource)]
pub(super) struct Pad {
    half: Vec2,
    pub top: f32,
}

impl Pad {
    pub fn prepare(count: u32, valley: &mut Valley) -> Self {
        // Each repeating cell spans six two-metre bays on both axes.
        let (columns, rows) = factory::dimensions(count);
        let half = Vec2::new(columns as f32, rows as f32) * 6. + 2.;
        // Terrain triangles have their maxima at lattice points. Include
        // the grid line outside each edge and allow for grass and reeds.
        let grid = (half / GRID).ceil().as_ivec2();
        let mut peak = 0_f32;
        for x in -grid.x..=grid.x {
            for z in -grid.y..=grid.y {
                peak = peak.max(valley::height(x as f32 * GRID, z as f32 * GRID));
            }
        }
        // This valley belongs only to the offline stage. Clear an extra
        // strip so tree canopies cannot reach over the perimeter.
        let clear: Vec<_> = valley
            .nodes()
            .iter()
            .filter(|n| n.position.xz().abs().cmple(half + 6.).all())
            .map(|n| n.id)
            .collect();
        for id in clear {
            valley.harvest(id, u32::MAX, 0);
        }
        Self {
            half,
            top: peak + 1.,
        }
    }
}

// One static mesh, including the paint along the access aisles.
pub(super) fn draw(
    mut commands: Commands,
    pad: Res<Pad>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut yard = Yard::default();
    let [x, z] = pad.half.to_array();
    let depth = pad.top + 3.;
    yard.box_at(
        Vec3::Y * (pad.top - depth * 0.5),
        Vec3::new(2. * x, depth, 2. * z),
        0x515f61,
    );
    let mut lane = -z + 1.;
    while lane < z {
        yard.box_at(
            Vec3::new(0., pad.top, lane),
            Vec3::new(2. * x, 0.012, 1.7),
            0x37454a,
        );
        for side in [-0.77, 0.77] {
            yard.box_at(
                Vec3::new(0., pad.top + 0.006, lane + side),
                Vec3::new(2. * x, 0.015, 0.075),
                0xdeb567,
            );
        }
        lane += 12.;
    }
    commands.spawn((
        Mesh3d(meshes.add(yard.into_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            ..default()
        })),
        bevy::pbr::NotShadowCaster,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_powered_stage_clears_terrain_and_live_resources() {
        for count in [50, 250, 1000, 5000] {
            let mut valley = Valley::new(0);
            let pad = Pad::prepare(count, &mut valley);
            let edge = pad.half.as_ivec2();
            for x in (-edge.x..=edge.x).step_by(2) {
                for z in (-edge.y..=edge.y).step_by(2) {
                    assert!(valley::height(x as f32, z as f32) < pad.top);
                }
            }
            assert!(valley.nodes().iter().all(|n| {
                valley.remaining(n.id) == 0
                    || (n.position.xz().abs() - n.radius).cmpgt(pad.half).any()
            }));
        }
    }
}
