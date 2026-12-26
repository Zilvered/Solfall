//! Hidden GPU check for a moving sun shadow on the real sprint lane.
use super::*;
use bevy::render::view::screenshot::ScreenshotCaptured;

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Readings>()
        .add_systems(Update, (run, camera, hud::refresh).chain());
}

#[derive(Resource, Default)]
struct Readings(Vec<[f32; 2]>);

fn run(
    mut capture: Capture,
    mut window: Single<&mut Window>,
    mut frame: Local<u32>,
    mut cube: Local<Option<Entity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    readings: Res<Readings>,
) {
    if *frame == 0 && window.resolution.size() != Vec2::new(1600., 1000.) {
        window.resolution.set(1600., 1000.);
    }
    // Hold the scene steady until each asynchronous readback has finished.
    if capture.time.elapsed_secs() < 1.2 || !capture.finished() {
        return;
    }
    *frame += 1;
    let above =
        |z| Transform::from_translation(Vec3::new(-5., 0., z) + yard::SUN * (2. / yard::SUN.y));
    match (*frame, *cube) {
        (20 | 40 | 60 | 80, _) => {
            *capture.last_request = capture.time.elapsed_secs();
            capture
                .commands
                .spawn(Screenshot::primary_window())
                .observe(readback);
        }
        (21, _) => {
            *cube = Some(
                capture
                    .commands
                    .spawn((
                        Mesh3d(meshes.add(Cuboid::new(0.45, 0.45, 0.45))),
                        MeshMaterial3d(materials.add(StandardMaterial {
                            unlit: true,
                            ..default()
                        })),
                        above(5.1),
                    ))
                    .id(),
            );
        }
        (41, Some(id)) => {
            capture.commands.entity(id).insert(above(6.1));
        }
        (61, Some(id)) => {
            capture.commands.entity(id).despawn();
        }
        (81, _) => {
            let samples = &readings.0;
            let result = if passes(samples) {
                eprintln!("Sun shadow passed. Baseline, left, right, clear: {samples:?}");
                AppExit::Success
            } else {
                error!("Sun shadow failed. Baseline, left, right, clear: {samples:?}");
                AppExit::error()
            };
            capture.exit.write(result);
        }
        _ => {}
    }
}

fn readback(shot: Trigger<ScreenshotCaptured>, mut readings: ResMut<Readings>) {
    let image = &shot.event().0;
    if image.size() != UVec2::new(1600, 1000) {
        error!("Unexpected shadow review size {:?}", image.size());
        return;
    }
    // From spawn looking +X at 70 degrees, (-5, 0, 5.1/6.1) is on plain lane paint.
    let patch = |cx: u32| -> Option<f32> {
        let mut sum = 0.;
        for y in 732..=740 {
            for x in cx - 4..=cx + 4 {
                let c = image.get_color_at(x, y).ok()?.to_srgba();
                sum += 0.2126 * c.red + 0.7152 * c.green + 0.0722 * c.blue;
            }
        }
        Some(sum / 81.)
    };
    if let (Some(a), Some(b)) = (patch(729), patch(871)) {
        readings.0.push([a, b]);
    } else {
        error!("Could not read the shadow review pixels");
    }
}

fn passes(samples: &[[f32; 2]]) -> bool {
    let [base, left, right, clear] = samples else {
        return false;
    };
    let valid = |i: usize, dark: f32, other: f32| {
        base[i] >= 0.12
            && base[i] - dark >= (0.08 * base[i]).max(0.025)
            && (base[i] - other).abs() <= 3. / 255.
            && (base[i] - clear[i]).abs() <= 3. / 255.
    };
    valid(0, left[0], right[0]) && valid(1, right[1], left[1])
}

#[test]
fn checks_both_shadows_and_both_restorations() {
    let base = [0.35, 0.38];
    let left = [0.26, 0.38];
    let right = [0.35, 0.27];
    assert!(passes(&[base, left, right, base]));
    assert!(!passes(&[base; 4]));
    assert!(!passes(&[base, right, left, base]));
    assert!(!passes(&[base, left, [0.26, 0.27], base]));
    assert!(!passes(&[base, left, right, right]));
    assert!(!passes(&[base, left, right]));
}
