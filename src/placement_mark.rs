//! Reusable survey marker for a snapped construction ghost. Cache two meshes
//! and one material. The caller owns the final placement verdict and position.
//! Spawn with NotShadowCaster. Hide it when there is no resolved surface.

use bevy::{
    prelude::*,
    render::{render_asset::RenderAssetUsages, render_resource::PrimitiveTopology},
};

/// A local -Z pointer follows the horizontal build direction. Scale 1 is 0.8 m wide.
pub fn transform(position: Vec3, forward: Vec3, scale: f32) -> Transform {
    let heading = Vec3::new(forward.x, 0., forward.z)
        .try_normalize()
        .unwrap_or(Vec3::NEG_Z);
    let scale = if scale.is_finite() && scale > 0. {
        scale
    } else {
        1.
    };
    Transform {
        translation: position,
        rotation: Quat::from_rotation_y((-heading.x).atan2(-heading.z)),
        scale: Vec3::splat(scale),
    }
}

/// Resolve a separate marker on the player's side of the preview and any
/// occupied world-space boxes between it and the eye. Pass (min, max) pairs
/// from the piece footprint or station hitbox and nearby solid objects.
///
/// A virtual marker on the ground is pulled toward the eye and scaled by the
/// same fraction. Its screen position, size and facing stay put as blockers
/// enter or leave the sightline. Never use the result for a placement check.
/// Hide the marker if the eye is inside a box or there is no room to draw it.
pub fn viewer_side(
    eye: Vec3,
    anchor: Vec3,
    forward: Vec3,
    scale: f32,
    preview: (Vec3, Vec3),
    occupied: impl IntoIterator<Item = (Vec3, Vec3)>,
) -> Option<Transform> {
    let mut pose = transform(anchor, forward, scale);
    let size = pose.scale.x;
    // Keep a floor mark on its bay. For upright pieces, place it near the
    // player-facing edge, below the reticle, regardless of quarter-turn.
    if preview.1.y > anchor.y + 0.02 {
        pose.translation += ((eye - anchor).with_y(0.) * 0.27).clamp_length_max(1.45 * size);
    }
    let ray = pose.translation - eye;
    if !ray.is_finite() {
        return None;
    }
    // Bound every yaw, including the arrow tip. The box grows from the eye
    // to full size at t=1. Clip its six moving planes against each obstacle.
    let low = ray - Vec3::new(0.69, 0., 0.69) * size;
    let high = ray + Vec3::new(0.69, 0.56, 0.69) * size;
    let mut fraction: f32 = 1.;
    for (min, max) in std::iter::once(preview).chain(occupied) {
        if !min.is_finite() || !max.is_finite() || min.cmpgt(max).any() {
            return None;
        }
        let mut enter: f32 = 0.;
        let mut leave = fraction;
        let pad = Vec3::splat(0.025);
        for (gap, speed) in [(min - eye - pad, high), (eye - max - pad, -low)] {
            for i in 0..3 {
                // Overlap requires t * speed >= gap on each plane.
                if speed[i] > 0. {
                    enter = enter.max(gap[i] / speed[i]);
                } else if speed[i] < 0. {
                    leave = leave.min(gap[i] / speed[i]);
                } else if gap[i] > 0. {
                    leave = -1.;
                }
            }
        }
        if enter <= leave {
            fraction = enter;
        }
    }
    // Leave a margin beyond the near plane even at a grazing angle.
    if fraction * (ray.length() - 0.9 * size) < 0.07 {
        return None;
    }
    pose.translation = eye + ray * fraction;
    pose.scale *= fraction;
    Some(pose)
}

/// Opaque ink and markings stay readable over a blended ghost.
pub fn material() -> StandardMaterial {
    StandardMaterial {
        unlit: true,
        ..default()
    }
}

type Tint = [f32; 4];

fn tint(r: u8, g: u8, b: u8) -> Tint {
    let c = LinearRgba::from(Color::srgb_u8(r, g, b));
    [c.red, c.green, c.blue, 1.]
}

#[derive(Default)]
struct Faces {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<Tint>,
}

impl Faces {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Tint) {
        let normal = (b - a).cross(c - a).normalize();
        self.positions
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.normals.extend([normal.to_array(); 3]);
        self.colors.extend([color; 3]);
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Tint) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    // Both symbols survive reflection and a grayscale view. Repeat on each face
    // so looking along the floor or up at a roof still exposes a verdict.
    fn stamp(&mut self, center: Vec3, right: Vec3, up: Vec3, allowed: bool) {
        let middle = center + right.cross(up) * 0.004;
        if allowed {
            let mint = tint(163, 236, 209);
            let spoke = |i: i32| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 12.).sin_cos();
                right * c + up * s
            };
            for i in 0..12 {
                let a = spoke(i);
                let b = spoke((i + 1) % 12);
                self.quad(
                    middle + a * 0.124,
                    middle + b * 0.124,
                    middle + b * 0.067,
                    middle + a * 0.067,
                    mint,
                );
            }
        } else {
            let orange = tint(255, 160, 107);
            // Four arms of an X. The shared center avoids overlapping faces.
            for (x, y) in [(right, up), (up, -right), (-right, -up), (-up, right)] {
                let a = middle + x * 0.043;
                let b = middle + x * 0.11 + y * 0.067;
                let c = middle + x * 0.067 + y * 0.11;
                let d = middle + y * 0.043;
                self.tri(middle, a, b, orange);
                self.tri(middle, b, c, orange);
                self.tri(middle, c, d, orange);
            }
        }
    }
}

/// Create only at setup. Swap the cached handle when the verdict changes.
pub fn mesh(allowed: bool) -> Mesh {
    let mut faces = Faces::default();
    let ink = tint(19, 31, 35);
    let trim = tint(255, 238, 198);
    let low = Vec3::Y * 0.024;
    let high = Vec3::Y * 0.344;
    for normal in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
        let right = Vec3::Y.cross(normal);
        let a = low + normal * 0.22;
        let b = high + normal * 0.17;
        let foot = right * 0.22;
        let cap = right * 0.17;
        faces.quad(a - foot, a + foot, b + cap, b - cap, ink);
        faces.stamp((a + b) * 0.5, right, (b - a).normalize(), allowed);
    }
    for (center, depth, width) in [(high, Vec3::NEG_Z, 0.17), (low, Vec3::Z, 0.22)] {
        let u = Vec3::X * width;
        let v = depth * width;
        faces.quad(
            center - u - v,
            center + u - v,
            center + u + v,
            center - u + v,
            ink,
        );
        faces.stamp(center, Vec3::X, depth, allowed);
    }

    // A separate ivory pointer always means facing, including on blocked sites.
    let arrow = [
        Vec3::new(-0.4, 0., -0.245),
        Vec3::new(0.4, 0., -0.245),
        Vec3::new(0., 0., -0.68),
    ];
    let top = Vec3::Y * 0.105;
    let [a, b, c] = arrow;
    faces.tri(a + top, b + top, c + top, ink);
    faces.tri(a + low, c + low, b + low, ink);
    faces.quad(a + low, b + low, b + top, a + top, ink);
    for (p, q) in [(b, c), (c, a)] {
        faces.quad(p + low, q + low, q + top, p + top, ink);
        // Keep the leading edges readable when the top is nearly edge-on.
        let normal = (q - p).cross(Vec3::Y).normalize();
        let left = p.lerp(q, 0.06) + normal * 0.004;
        let right = p.lerp(q, 0.94) + normal * 0.004;
        let bottom = Vec3::Y * 0.039;
        let upper = Vec3::Y * 0.09;
        faces.quad(
            left + bottom,
            right + bottom,
            right + upper,
            left + upper,
            trim,
        );
    }
    let l = Vec3::new(-0.3, 0., -0.282);
    let r = Vec3::new(0.3, 0., -0.282);
    let tip = Vec3::new(0., 0., -0.61);
    let above = top + Vec3::Y * 0.004;
    let below = low - Vec3::Y * 0.004;
    faces.tri(l + above, r + above, tip + above, trim);
    faces.tri(l + below, tip + below, r + below, trim);

    finish(faces)
}

/// A single, upright verdict. Keep this independent of bearing so that
/// rotating the arrow never turns the rejection X into a plus sign.
pub fn facing_verdict(allowed: bool) -> Mesh {
    let mut faces = Faces::default();
    let ink = tint(19, 31, 35);
    let rim = |n: u8| {
        let (s, c) = (f32::from(n) * std::f32::consts::TAU / 16.).sin_cos();
        Vec3::new(c, s, 0.) * 0.144
    };
    for n in 0..16 {
        faces.tri(Vec3::ZERO, rim(n), rim(n + 1), ink);
    }
    faces.stamp(Vec3::ZERO, Vec3::X * 0.80, Vec3::Y * 0.80, allowed);
    finish(faces)
}

/// The tip points along local +Y. The entire face fits inside radius 0.28
/// so it can share the existing swept bounds of the survey marker.
pub fn facing_arrow() -> Mesh {
    let mut faces = Faces::default();
    let left = Vec3::new(-0.108, 0.149, 0.);
    let right = Vec3::new(0.108, 0.149, 0.);
    let tip = Vec3::new(0., 0.276, 0.);
    faces.tri(left, right, tip, tint(19, 31, 35));
    let inset = |p: Vec3| p.lerp(Vec3::Y * 0.191, 0.33) + Vec3::Z * 0.003;
    faces.tri(inset(left), inset(right), inset(tip), tint(255, 238, 198));
    finish(faces)
}

fn finish(faces: Faces) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        // Re-entering placement mode needs the mesh to calculate new entity bounds.
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, faces.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, faces.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, faces.colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[test]
    fn marker_follows_the_resolved_position_and_horizontal_heading() {
        let anchor = Vec3::new(4., 3.35, -1.);
        for facing in [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X] {
            let t = transform(anchor, facing + Vec3::Y, 0.5);
            assert_eq!(t.translation, anchor);
            assert!((t.rotation * Vec3::NEG_Z).distance(facing) < 1e-5);
            assert_eq!(t.scale, Vec3::splat(0.5));
        }
        let fallback = transform(anchor, Vec3::Y, 0.);
        assert_eq!(fallback.scale, Vec3::ONE);
        assert!((fallback.rotation * Vec3::NEG_Z).distance(Vec3::NEG_Z) < 1e-5);
    }

    #[test]
    fn preview_and_occupied_boxes_keep_the_marker_on_the_eye_side() {
        let eye = Vec3::new(0., 1.65, 1.79);
        let boiler = (Vec3::new(-3., 0., -3.), Vec3::new(-1., 3., -1.));
        let crusher = (Vec3::new(1., 0., -3.), Vec3::new(3., 2., -1.));
        for yaw in [0_f32, 6., 16.5] {
            let aim = Quat::from_rotation_y(yaw.to_radians()) * Vec3::NEG_Z;
            let base = ((eye.with_y(0.) + aim * 5.3) * 2.).round() * 0.5;
            let press = (
                base - Vec3::new(0.8, 0., 0.8),
                base + Vec3::new(0.8, 1.6, 0.8),
            );
            for dir in [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X] {
                let full = viewer_side(eye, base, dir, 1., press, []).unwrap();
                let pose = viewer_side(eye, base, dir, 1., press, [boiler, crusher]).unwrap();
                assert_eq!(
                    pose,
                    viewer_side(eye, base, dir, 1., press, [crusher, boiler]).unwrap()
                );
                assert!((pose.rotation * Vec3::NEG_Z).distance(dir) < 1e-5);
                assert!(pose.scale.x > 0. && pose.scale.x <= full.scale.x);
                if yaw > 10. {
                    assert!(pose.scale.x < full.scale.x);
                }
                for allowed in [true, false] {
                    let marker = mesh(allowed);
                    let Some(VertexAttributeValues::Float32x3(vertices)) =
                        marker.attribute(Mesh::ATTRIBUTE_POSITION)
                    else {
                        unreachable!()
                    };
                    for &point in vertices {
                        let local = Vec3::from_array(point);
                        let pos = pose.transform_point(local);
                        assert!(pos.z > press.1.z);
                        if yaw > 10. {
                            assert!(pos.z > boiler.1.z);
                        }
                        let start = full.transform_point(local) - eye;
                        assert!((pos - eye).normalize().distance(start.normalize()) < 1e-5);
                    }
                }
            }
        }
    }

    #[test]
    fn viewer_side_fails_closed_when_the_eye_is_blocked() {
        let bounds = (Vec3::splat(-1.), Vec3::ONE);
        let pose = |eye, blocks: [(Vec3, Vec3); 1]| {
            viewer_side(eye, Vec3::ZERO, Vec3::NEG_Z, 1., bounds, blocks)
        };
        assert!(pose(Vec3::ZERO, [bounds]).is_none());
        assert!(pose(Vec3::NAN, [bounds]).is_none());
        assert!(pose(Vec3::Z * 4., [(Vec3::ONE, Vec3::NEG_ONE)]).is_none());
        assert!(pose(Vec3::Z * 4., [(Vec3::Z * 3., Vec3::Z * 5.)]).is_none());
    }

    #[test]
    fn verdict_changes_geometry_and_keeps_the_pointer() {
        assert!(material().unlit);
        for allowed in [true, false] {
            let marker = mesh(allowed);
            assert!(marker.asset_usage.contains(RenderAssetUsages::MAIN_WORLD));
            let Some(VertexAttributeValues::Float32x3(points)) =
                marker.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("Placement marker must have positions");
            };
            assert!(points.len() <= 3 * 180 && points.len().is_multiple_of(3));
            assert!(points.iter().any(|p| p[2] < -0.65 && p[0] == 0.));
            let center_filled = points
                .iter()
                .any(|p| p[1] > 0.345 && p[0] == 0. && p[2] == 0.);
            assert_eq!(center_filled, !allowed);
            for tri in points.as_chunks::<3>().0 {
                let a = Vec3::from_array(tri[0]);
                let b = Vec3::from_array(tri[1]);
                let c = Vec3::from_array(tri[2]);
                assert!((b - a).cross(c - a).length() > 1e-6);
            }
        }
    }
}
