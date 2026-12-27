//! Scripted landmark tour. Visible demonstrations never run the player input systems.
use super::{geography::river, height};
use crate::playtest::{Capture, FPS, TourOutput};
use bevy::prelude::*;
const TAKE: f32 = 5.5;
const SHOTS: usize = 3;
const MOVIE_FRAMES: u32 = 16 * FPS;

#[derive(Resource)]
struct Tour {
    output: TourOutput,
    elapsed: f32,
    frame: usize,
}

pub(crate) fn install(app: &mut App, output: TourOutput) {
    app.insert_resource(Tour {
        output,
        elapsed: 0.,
        frame: 0,
    })
    .add_systems(Update, show);
}

pub(crate) fn view(shot: usize, t: f32) -> Transform {
    let pose = |from: Vec3, to: Vec3, subject: Vec3| {
        Transform::from_translation(from.lerp(to, t)).looking_at(subject, Vec3::Y)
    };
    match shot {
        // Down the river to the terrace, then the starter ore and the ford.
        0 => pose(
            Vec3::new(55., 48., 75.),
            Vec3::new(39., 31., 43.),
            Vec3::new(3., 1., -8.),
        ),
        1 => pose(
            Vec3::new(-2., 3.1, -5.5),
            Vec3::new(-3.6, 2.15, -10.),
            Vec3::new(-8., 1., -14.),
        ),
        2 => pose(
            Vec3::new(13., 2.2, 18.),
            Vec3::new(22., 1.45, 10.),
            Vec3::new(17., 1., -50.),
        ),
        // Additional boundary inspection points, excluded from the visible tour.
        3 | 4 => {
            let sign = if shot == 3 { 1. } else { -1. };
            let pos = Vec3::new(river(sign * 490.), 1.65, sign * 490.);
            pose(pos, pos, pos + Vec3::Z * sign * 40.)
        }
        _ => {
            let pos = Vec3::new(-485., height(-485., 177.) + 28., 177.);
            pose(pos, pos, pos - Vec3::X * 45. - Vec3::Y * 7.)
        }
    }
}

// Fit the same three camera moves into the 16-second video, with exact cuts.
fn movie_pose(frame: u32) -> (usize, f32) {
    let per_shot = MOVIE_FRAMES / SHOTS as u32;
    (
        (frame / per_shot) as usize,
        (frame % per_shot) as f32 / per_shot as f32,
    )
}

fn show(
    mut tour: ResMut<Tour>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut window: Single<&mut Window>,
    mut capture: Capture,
) {
    tour.frame += 1;
    let (shot, t) = match tour.output {
        TourOutput::Movie => {
            if tour.frame < 100 {
                **camera = view(0, 0.);
                return;
            }
            let Some(frame) = capture.movie_frame(MOVIE_FRAMES) else {
                return;
            };
            movie_pose(frame)
        }
        TourOutput::Stills => {
            let frame = tour.frame.saturating_sub(100);
            let i = frame / 12;
            if i >= SHOTS + 3 {
                if capture.finished() {
                    capture.exit.write(AppExit::Success);
                } else if capture.time.elapsed_secs() > 40. {
                    capture.exit.write(AppExit::error());
                }
                return;
            }
            if frame % 12 == 10 {
                capture.save(format!("valley-{i}.png"));
            }
            (i, 0.5)
        }
        TourOutput::Demo => {
            if tour.frame == 100 {
                window.visible = true;
            } else if tour.frame > 100 {
                tour.elapsed += capture.time.delta_secs().min(0.1);
            }
            let i = (tour.elapsed / TAKE) as usize;
            if i >= SHOTS {
                capture.exit.write(AppExit::Success);
                return;
            }
            (i, (tour.elapsed / TAKE).fract())
        }
    };
    **camera = view(shot, t);
}

#[cfg(test)]
#[test]
fn movie_covers_all_three_moves_and_excludes_inspection_points() {
    assert_eq!(MOVIE_FRAMES, 480);
    for shot in 0..SHOTS {
        let first = shot as u32 * 160;
        assert_eq!(movie_pose(first), (shot, 0.));
        assert_eq!(movie_pose(first + 80), (shot, 0.5));
        assert_eq!(movie_pose(first + 159), (shot, 159. / 160.));
    }
}
