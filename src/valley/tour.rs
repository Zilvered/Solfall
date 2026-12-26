//! Scripted landmark tour. Visible demonstrations never run the player input systems.
use super::{geography::river, height};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
const TAKE: f32 = 5.5;
const SHOTS: usize = 3;

#[derive(Resource)]
struct Tour {
    stills: bool,
    elapsed: f32,
    frame: usize,
}

pub(crate) fn install(app: &mut App, stills: bool) {
    app.insert_resource(Tour {
        stills,
        elapsed: 0.,
        frame: 0,
    })
    .add_systems(Update, show);
}

fn view(shot: usize, t: f32) -> Transform {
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

fn show(
    mut tour: ResMut<Tour>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut window: Single<&mut Window>,
    mut commands: Commands,
    pending: Query<(), With<Screenshot>>,
    time: Res<Time<Real>>,
    mut exit: EventWriter<AppExit>,
) {
    tour.frame += 1;
    let (shot, t) = if tour.stills {
        let frame = tour.frame.saturating_sub(100);
        let i = frame / 12;
        if i >= SHOTS + 3 {
            if pending.is_empty() {
                exit.write(AppExit::Success);
            } else if time.elapsed_secs() > 40. {
                exit.write(AppExit::error());
            }
            return;
        }
        if frame % 12 == 10 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("valley-{i}.png")));
        }
        (i, 0.5)
    } else {
        if tour.frame == 100 {
            window.visible = true;
        } else if tour.frame > 100 {
            tour.elapsed += time.delta_secs().min(0.1);
        }
        let i = (tour.elapsed / TAKE) as usize;
        if i >= SHOTS {
            exit.write(AppExit::Success);
            return;
        }
        (i, (tour.elapsed / TAKE).fract())
    };
    **camera = view(shot, t);
}
