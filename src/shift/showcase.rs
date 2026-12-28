//! A self-contained workshop tour. Neither player controls nor live saves run here.
use crate::{
    install::{Area, Installations, blocks_spawn},
    plant::Plant,
    playtest::{Capture, FPS, TourOutput},
    valley::{self, Valley},
};
use bevy::prelude::*;
use solfall_sim::{HZ, Item, LinkKind, StationKind, Study};

const LENGTH: f32 = 12.;
const WARMUP: u32 = 100;
const STILLS: [f32; 4] = [0., 4.3, 8.7, 11.2];

#[derive(Resource)]
struct Showcase {
    works: Installations,
    start: u64,
    output: TourOutput,
    frame: u32,
    elapsed: f32,
}

pub(crate) fn install(app: &mut App, output: TourOutput) {
    let works = workshop().expect("the workshop tour must fit the home terrace");
    let mut plant = app.world_mut().resource_mut::<Plant>();
    plant.placeholders(false);
    works.sync(&mut plant);
    app.insert_resource(Showcase {
        start: works.factory.ticks,
        works,
        output,
        frame: 0,
        elapsed: 0.,
    })
    .add_systems(Update, show)
    .add_systems(
        PostUpdate,
        super::cargo
            .before(bevy::transform::TransformSystem::TransformPropagate)
            .before(bevy::render::view::VisibilitySystems::CalculateBounds),
    );
}

pub(super) fn workshop() -> Result<Installations, String> {
    use Item::*;
    use StationKind::*;
    let mut valley = Valley::new(0);
    let mut works = Installations::default();
    let f = &mut works.factory;
    f.progress.copper_trial = true;
    f.progress.electric_plates = 1;
    f.progress.studies.extend(Study::ALL);
    for (item, count) in [
        (Wood, 4),
        (Stone, 18),
        (Casing, 2),
        (Valve, 1),
        (Gear, 2),
        (Plank, 8),
        (SteelPlate, 2),
        (Belt, 8),
        (Pipe, 2),
        (RawCopper, 16),
        (Coal, 3),
        (Water, 2),
    ] {
        f.inventory.add(item, count);
    }
    let area = Area {
        feet: Vec3::new(-10., 0., 4.),
        ground: &|p| valley::height(p.x, p.z),
        blocked: &blocks_spawn,
    };
    let mut place = |kind, x, z| works.place(&mut valley, area, kind, Vec3::new(x, 0., z), 2);
    place(Workbench, -8., -2.)?;
    let boiler = place(Boiler, -12., -2.)?;
    let crusher = place(Crusher, -14., 0.)?;
    let hearth = place(Hearth, -6., 0.)?;
    let outlet = place(IndustrialCrate, -14., 2.)?;
    let inlet = place(IndustrialCrate, -6., 2.)?;
    works.connect(&valley, area, boiler, crusher, LinkKind::Steam)?;
    works.factory.insert(boiler, Water, 2)?;
    works.factory.insert(boiler, Coal, 2)?;
    works.factory.insert(crusher, RawCopper, 8)?;
    // Prime the manual machines. Only the two industrial storage units
    // have belt ports; the crusher's first four pairs are moved by hand.
    for _ in 0..160 * HZ {
        works.tick(&mut valley);
    }
    works.factory.collect(crusher)?;
    works.factory.insert(outlet, CrushedCopper, 8)?;
    works.factory.insert(hearth, RawCopper, 8)?;
    works.factory.insert(hearth, Coal, 1)?;
    works.connect(&valley, area, outlet, inlet, LinkKind::Belt)?;
    for _ in 0..4 * HZ + HZ / 2 {
        works.tick(&mut valley);
    }
    works.validate(&mut valley, area)?;
    Ok(works)
}

pub(super) fn view(seconds: f32) -> Transform {
    let t = seconds / LENGTH;
    let x = t * t * (3. - 2. * t) * 2. - 1.;
    Transform::from_xyz(-10. + x * 1.45, 2.55 - x * 0.45, 5.75 + 0.22 * x * x)
        .looking_at(Vec3::new(-10. + 0.45 * x, 1.12, 0.), Vec3::Y)
}

fn movie_time(frame: u32) -> (f32, u64) {
    // Derive the exact 20 Hz factory tick without rounding through seconds.
    (frame as f32 / FPS as f32, u64::from(frame * HZ / FPS))
}

fn show(
    (mut tour, mut plant): (ResMut<Showcase>, ResMut<Plant>),
    mut camera: Single<&mut Transform, With<Camera3d>>,
    mut window: Single<&mut Window>,
    mut capture: Capture,
) {
    tour.frame += 1;
    if tour.output != TourOutput::Movie && capture.time.elapsed_secs() > 45. {
        capture.exit.write(AppExit::error());
        return;
    }
    if tour.frame < WARMUP {
        **camera = view(0.);
        return;
    }
    let ticks = match tour.output {
        TourOutput::Movie => {
            let Some(frame) = capture.movie_frame(LENGTH as u32 * FPS) else {
                return;
            };
            let (seconds, ticks) = movie_time(frame);
            tour.elapsed = seconds;
            ticks
        }
        TourOutput::Stills => {
            // Hold the exact same simulation tick and pose while the renderer settles.
            let frame = tour.frame - WARMUP;
            let i = (frame / 12) as usize;
            let Some(&seconds) = STILLS.get(i) else {
                if capture.finished() {
                    capture.exit.write(AppExit::Success);
                }
                return;
            };
            tour.elapsed = seconds;
            if frame % 12 == 8 {
                capture.save(format!("workshop-{i}.png"));
            }
            (seconds * HZ as f32) as u64
        }
        TourOutput::Demo => {
            if tour.frame == WARMUP {
                window.visible = true;
            } else {
                tour.elapsed += capture.time.delta_secs();
                if tour.elapsed >= LENGTH {
                    capture.exit.write(AppExit::Success);
                    return;
                }
            }
            (tour.elapsed * HZ as f32) as u64
        }
    };
    **camera = view(tour.elapsed);
    let target = tour.start + ticks;
    // This line has no drills, so its fixed ticks never touch the live valley.
    if tour.works.factory.ticks < target {
        while tour.works.factory.ticks < target {
            tour.works.factory.tick();
        }
        tour.works.sync(&mut plant);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movie_samples_every_factory_tick_without_rounding_drift() {
        let frames = LENGTH as u32 * FPS;
        assert_eq!(frames, 360);
        let mut last_tick = 0;
        for i in 0..frames {
            let (seconds, tick) = movie_time(i);
            assert!(seconds < LENGTH && (seconds * FPS as f32 - i as f32).abs() < 0.001);
            assert!((last_tick..=last_tick + 1).contains(&tick));
            last_tick = tick;
        }
        assert_eq!(last_tick + 1, u64::from(LENGTH as u32 * HZ));
    }

    #[test]
    fn the_entire_take_has_moving_copper_and_three_active_machines() {
        let mut works = workshop().unwrap();
        let mut plant = Plant::default();
        let mut last = None;
        let mut crossings = 0;
        for _ in 0..(LENGTH as u32 * HZ) {
            assert_eq!(
                works
                    .factory
                    .stations
                    .values()
                    // The two stores also pulse when freight changes hands.
                    .filter(|s| s.running && !s.kind.storage())
                    .count(),
                3
            );
            works.sync(&mut plant);
            let (item, pose) = plant.cargo_poses().next().unwrap();
            assert_eq!(item, Item::CrushedCopper);
            let x = pose.translation.x;
            if let Some(prev) = last {
                assert_ne!(prev, x);
                crossings += u32::from(x < prev);
            }
            last = Some(x);
            works.factory.tick();
        }
        assert_eq!(crossings, 6);
        works.factory.validate().unwrap();
    }
}
