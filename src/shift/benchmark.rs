//! Offline benchmark binary. No controller, player saves, networking or sound.
mod factory;
mod foundation;
use super::showcase;
use crate::{
    Graphics,
    install::Installations,
    plant::{Plant, PlantPlugin},
    valley,
};
use bevy::{
    prelude::*,
    window::{MonitorSelection, PresentMode, WindowMode},
    winit::{UpdateMode, WinitSettings},
};
use solfall_sim::{HZ, StationKind};
use std::{fs::OpenOptions, path::PathBuf, time::Instant};

#[derive(Resource)]
struct Route {
    stage: String,
    count: u32,
    duration: u32,
    elevation: f32,
    works: Installations,
    first_tick: u64,
    workshop_start: Vec<(solfall_sim::Id, u64, u64)>,
    display: DisplayCheck,
    start: Option<Instant>,
    loaded: Instant,
    frames: Vec<f64>,
    last: Option<Instant>,
    result: PathBuf,
    label_second: u32,
    finished: Option<Instant>,
    final_stage: bool,
}
struct DisplayCheck {
    hidden: bool,
    size: Option<UVec2>,
    valid: bool,
}

impl DisplayCheck {
    fn observe(&mut self, size: UVec2, focused: bool) {
        self.valid &= size.min_element() > 0
            && *self.size.get_or_insert(size) == size
            && (self.hidden || focused);
    }
}

fn workshop_counters(f: &solfall_sim::Factory) -> Vec<(solfall_sim::Id, u64, u64)> {
    f.stations
        .values()
        .filter(|s| {
            matches!(
                s.kind,
                StationKind::Boiler | StationKind::Crusher | StationKind::Hearth
            )
        })
        .map(|s| (s.id, s.steps_running, s.produced))
        .collect()
}

fn workshop_result(
    f: &solfall_sim::Factory,
    start: &[(solfall_sim::Id, u64, u64)],
    ticks: u64,
) -> (u32, u64, &'static str, bool) {
    let mut active = 0;
    let mut ingots = 0;
    for &(id, steps, produced) in start {
        let s = &f.stations[&id];
        if ticks > 0 && s.steps_running == steps + ticks {
            active += 1;
        }
        if s.kind == StationKind::Hearth {
            ingots += s.produced - produced;
        }
    }
    (active, ingots, "ingots", active == 3 && ingots == 6)
}

fn stage(name: &str) -> Option<(u32, u32)> {
    Some(match name {
        "valley" => (0, 30),
        "workshop" => (3, 30),
        "50" => (50, 30),
        "250" => (250, 45),
        "1000" => (1000, 45),
        "5000" => (5000, 30),
        _ => return None,
    })
}
pub(crate) fn run() -> AppExit {
    let arg =
        |prefix: &str| std::env::args().find_map(|s| s.strip_prefix(prefix).map(str::to_owned));
    let Some(name) = arg("--benchmark-stage=") else {
        return AppExit::error();
    };
    let Some((count, duration)) = stage(&name) else {
        return AppExit::error();
    };
    let Some(result) = std::env::var_os("SOLFALL_RESULT") else {
        return AppExit::error();
    };
    let hidden = std::env::args().any(|a| a == "--benchmark-hidden");
    let mut app = App::new();
    // The shared renderer also sets the window mode during startup.
    let mut graphics = Graphics::for_launch(true);
    graphics.active.vsync = false;
    app.add_plugins(
        DefaultPlugins
            .build()
            .disable::<bevy::audio::AudioPlugin>()
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: format!("Solfall   /   Powered lines   •   {name}   /   Esc to stop"),
                    mode: if hidden {
                        WindowMode::Windowed
                    } else {
                        WindowMode::BorderlessFullscreen(MonitorSelection::Primary)
                    },
                    present_mode: PresentMode::AutoNoVsync,
                    resizable: false,
                    visible: !hidden,
                    focused: !hidden,
                    skip_taskbar: hidden,
                    ..default()
                }),
                ..default()
            }),
    )
    .insert_resource(WinitSettings {
        focused_mode: UpdateMode::Continuous,
        unfocused_mode: UpdateMode::Continuous,
    })
    .insert_resource(graphics)
    .insert_resource(ClearColor(crate::yard::SKY))
    .add_plugins(valley::ValleyPlugin)
    .insert_resource(valley::Valley::new(0))
    .add_systems(Startup, (crate::setup, overlay));
    crate::surface::install(&mut app);
    let mut works = Installations::default();
    let mut elevation = 0.;
    if count > 0 {
        app.add_plugins(PlantPlugin);
        if count == 3 {
            works = showcase::workshop().expect("workshop fixture");
        } else {
            works.factory = factory::powered(count);
            let pad = foundation::Pad::prepare(
                count,
                &mut app.world_mut().resource_mut::<valley::Valley>(),
            );
            elevation = pad.top;
            app.insert_resource(pad)
                .add_systems(Startup, foundation::draw);
            for &id in works.factory.stations.keys() {
                works.turns.insert(id, 2);
                works.levels.insert(id, elevation);
            }
        }
        let mut plant = app.world_mut().resource_mut::<Plant>();
        plant.placeholders(false);
        works.sync(&mut plant);
        app.add_systems(
            PostUpdate,
            super::cargo
                .before(bevy::transform::TransformSystem::TransformPropagate)
                .before(bevy::render::view::VisibilitySystems::CalculateBounds),
        );
    }
    app.insert_resource(Route {
        stage: name,
        count,
        duration,
        elevation,
        first_tick: works.factory.ticks,
        workshop_start: if count == 3 {
            workshop_counters(&works.factory)
        } else {
            Vec::new()
        },
        display: DisplayCheck {
            hidden,
            size: None,
            valid: true,
        },
        works,
        start: None,
        loaded: Instant::now(),
        frames: Vec::with_capacity(30000),
        last: None,
        result: result.into(),
        label_second: u32::MAX,
        finished: None,
        final_stage: std::env::args().any(|a| a == "--benchmark-final"),
    })
    .add_systems(Update, measure)
    .run()
}

#[derive(Component)]
struct Status;
#[derive(Component)]
struct Panel;
fn overlay(mut commands: Commands) {
    commands
        .spawn((
            Panel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(22.),
                top: Val::Px(22.),
                padding: UiRect::axes(Val::Px(18.), Val::Px(12.)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.025, 0.08, 0.09, 0.94)),
        ))
        .with_children(|p| {
            p.spawn((
                Status,
                Text::new("SOLFALL   /   Warming up..."),
                TextFont {
                    font_size: 19.,
                    ..default()
                },
                TextColor(Color::srgb(1., 0.81, 0.49)),
            ));
        });
}
fn pose(route: &Route, t: f32) -> Transform {
    match route.count {
        0 => valley::tour::view(((t * 3.) as usize).min(2), (t * 3.).fract()),
        3 => showcase::view(t * 12.),
        _ => {
            let scale = (route.count as f32 / 50.).sqrt();
            let a = t * 1.4 - 0.7;
            Transform::from_xyz(
                a.sin() * 14. * scale,
                route.elevation + 7. * scale,
                a.cos() * 14. * scale,
            )
            .looking_at(Vec3::Y * (route.elevation + 1.), Vec3::Y)
        }
    }
}
type Overlay<'w> = (
    Single<'w, &'static mut Text, With<Status>>,
    Single<'w, &'static mut Node, With<Panel>>,
);
fn measure(
    mut route: ResMut<Route>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    (window, mut focus): (Single<&Window>, EventReader<bevy::window::WindowFocused>),
    (mut status, mut panel): Overlay,
    keys: Res<ButtonInput<KeyCode>>,
    plant: Option<ResMut<Plant>>,
    mut exit: EventWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    let r = &mut *route;
    let now = Instant::now();
    if let Some(finished) = r.finished {
        if finished.elapsed().as_secs_f64() >= 3.0 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let lost_focus = focus.read().any(|event| !event.focused);
    let size = UVec2::new(window.physical_width(), window.physical_height());
    let Some(start) = r.start else {
        **camera = pose(r, 0.);
        // Begin warm-up only after the first update, excluding world generation.
        if r.last.is_none() {
            r.loaded = now;
            r.last = Some(now);
        }
        if now.duration_since(r.loaded).as_secs_f64() >= 4. {
            r.display.observe(size, window.focused && window.visible);
            r.start = Some(now);
            r.last = Some(now);
        }
        return;
    };
    r.display
        .observe(size, window.focused && window.visible && !lost_focus);
    let elapsed = now.duration_since(start).as_secs_f64();
    r.frames.push(
        now.duration_since(r.last.replace(now).unwrap())
            .as_secs_f64(),
    );
    let duration = f64::from(r.duration);
    **camera = pose(r, (elapsed / duration).min(0.999999) as f32);
    let target = (elapsed.min(duration) * f64::from(HZ)) as u64;
    if let Some(mut plant) = plant {
        let f = &mut r.works.factory;
        let before = f.ticks;
        // Bound catch-up so a slow machine can still process Escape and window events.
        while f.ticks < r.first_tick + target && f.ticks - before < 5 {
            f.tick();
        }
        if f.ticks != before {
            r.works.sync(&mut plant);
        }
    }
    if r.label_second != elapsed as u32 {
        r.label_second = elapsed as u32;
        let label = match r.count {
            0 => "River valley".into(),
            3 => "Steam workshop".into(),
            n => format!("{n} machines"),
        };
        status.0 = format!(
            "SOLFALL   /   {label}    •    {} s left    /    Esc to stop",
            r.duration.saturating_sub(r.label_second)
        );
    }
    if elapsed >= duration {
        let report = r.report(elapsed, window.physical_width(), window.physical_height());
        let ok = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&r.result)
            .is_ok_and(|file| serde_json::to_writer_pretty(file, &report).is_ok());
        if ok && r.final_stage && report["verified"] == true {
            panel.left = Val::Px(0.);
            panel.top = Val::Px(0.);
            panel.width = Val::Percent(100.);
            panel.height = Val::Percent(100.);
            panel.align_items = AlignItems::Center;
            panel.justify_content = JustifyContent::Center;
            status.0 = "Benchmark completed".into();
            r.finished = Some(Instant::now());
            return;
        }
        exit.write(if ok {
            AppExit::Success
        } else {
            AppExit::error()
        });
    }
}
fn cadence(samples: &mut [f64]) -> (f64, f64, f64) {
    samples.sort_unstable_by(f64::total_cmp);
    let n = samples.len();
    let tail = n.div_ceil(100);
    (
        n as f64 / samples.iter().sum::<f64>(),
        tail as f64 / samples[n - tail..].iter().sum::<f64>(),
        samples[n - 1] * 1000.,
    )
}
impl Route {
    fn report(&mut self, elapsed: f64, width: u32, height: u32) -> serde_json::Value {
        let (fps, low, worst) = cadence(&mut self.frames);
        let f = &self.works.factory;
        let ticks = f.ticks - self.first_tick;
        let (active, units, unit, verified) = match self.count {
            0 => (0, 0, "none", true),
            3 => workshop_result(f, &self.workshop_start, ticks),
            count => {
                use StationKind::*;
                let active = f
                    .stations
                    .values()
                    .filter(|s| {
                        matches!(
                            s.kind,
                            Hearth | Wiremill | FirebrickFurnace | Bender | Assembler
                        ) && s.steps_running == ticks + 110
                    })
                    .count() as u32;
                let units = f
                    .stations
                    .values()
                    .filter(|s| s.kind == Assembler)
                    .map(|s| s.produced)
                    .sum::<u64>();
                (
                    active,
                    units,
                    "coils",
                    active == count
                        && units == u64::from(count / 5) * ((ticks + 110) / 200)
                        && f.links.iter().all(|l| l.transfers > 0),
                )
            }
        };
        serde_json::json!({"stage":self.stage,"width":width,"height":height,"seconds":elapsed,"warmup_seconds":self.start.unwrap().duration_since(self.loaded).as_secs_f64(),"engine_fps":fps,"low_1_fps":low,"worst_ms":worst,"ticks":ticks,"steps_per_second":(self.count>0).then_some(ticks as f64/elapsed),"active_machines":active,"units":units,"unit_name":unit,"verified":self.display.valid && verified && self.frames.len()>=2 && (self.count==0 || ticks==u64::from(self.duration*HZ))})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_tail_counts_the_longest_intervals() {
        let mut t = vec![0.01; 100];
        t.push(0.09);
        let (avg, low, worst) = cadence(&mut t);
        assert!((avg - 101. / 1.09).abs() < 0.001 && (low - 20.).abs() < 0.001 && worst == 90.);
    }
    #[test]
    fn workshop_requires_all_three_machines_and_six_new_ingots() {
        let mut f = showcase::workshop().unwrap().factory;
        let start = workshop_counters(&f);
        for _ in 0..600 {
            f.tick();
        }
        assert_eq!(workshop_result(&f, &start, 600), (3, 6, "ingots", true));
        let hearth = f
            .stations
            .values_mut()
            .find(|s| s.kind == StationKind::Hearth)
            .unwrap();
        hearth.produced -= 1;
        assert_eq!(workshop_result(&f, &start, 600), (3, 5, "ingots", false));
        f.stations.get_mut(&start[0].0).unwrap().steps_running -= 1;
        assert_eq!(workshop_result(&f, &start, 600).0, 2);
    }

    #[test]
    fn display_changes_invalidate_until_the_end_of_the_stage() {
        let size = UVec2::new(1920, 1080);
        for hidden in [true, false] {
            let mut display = DisplayCheck {
                hidden,
                size: None,
                valid: true,
            };
            display.observe(size, true);
            display.observe(size, false);
            display.observe(size, true);
            assert_eq!(display.valid, hidden);
            let mut display = DisplayCheck {
                hidden,
                size: None,
                valid: true,
            };
            display.observe(size, true);
            display.observe(size / 2, true);
            display.observe(size, true);
            assert!(!display.valid);
        }
    }

    #[test]
    #[ignore = "manual release measurement of the 5,000-processor benchmark"]
    fn powered_5000() {
        use StationKind::*;
        let (count, seconds) = stage("5000").unwrap();
        let mut f = factory::powered(count);
        let ticks = seconds * HZ;
        let mut samples = Vec::with_capacity(ticks as usize);
        for _ in 0..ticks {
            let start = Instant::now();
            f.tick();
            samples.push(start.elapsed().as_nanos());
        }
        f.validate_reference().unwrap();
        let steps = u64::from(ticks) + 110;
        let mut active = 0;
        let mut coils = 0;
        for s in f.stations.values() {
            match s.kind {
                Hearth | Wiremill | FirebrickFurnace | Bender | Assembler => {
                    assert_eq!(s.steps_running, steps);
                    active += 1;
                    if s.kind == Assembler {
                        coils += s.produced;
                    }
                }
                Turbine => {
                    assert_eq!(s.power_used, steps * 32);
                    assert_eq!(s.steam_used, steps * 10);
                }
                _ => {}
            }
        }
        assert_eq!((active, coils), (5000, 3000));
        assert_eq!(f.links.len(), 10_000);
        // Verify the stress layout outside the timed loop. Each physical
        // service outlet and inlet must meet its own fitting exactly once.
        let mut plant = Plant::default();
        plant.sync(&f);
        for (&id, station) in &f.stations {
            let tile = station.tile;
            plant.pose(id, Vec3::new(tile.x as f32 * 2., 0., tile.z as f32 * 2.), 2);
        }
        let mut used = std::collections::BTreeSet::new();
        for link in &f.links {
            if link.kind == solfall_sim::LinkKind::Belt {
                assert!(link.transfers > 0);
            } else {
                assert_eq!((link.transfers, link.last_tick), (steps, f.ticks));
                let (a, b) = plant.endpoints(link.from, link.to, link.kind).unwrap();
                for (id, socket) in [(link.from, a), (link.to, b)] {
                    let station = &f.stations[&id];
                    let tile = station.tile;
                    let base = Vec3::new(tile.x as f32 * 2., 0., tile.z as f32 * 2.);
                    let mount = crate::plant::utility::mounts(station.kind)
                        .find(|m| m.kind == link.kind && base + m.face == socket)
                        .expect("service endpoint must meet a physical port");
                    assert_eq!(mount.outlet, id == link.from);
                    assert!(used.insert((id, link.kind, mount.normal.as_ivec3().to_array())));
                }
            }
        }
        assert_eq!(used.len(), 10_000);
        samples.sort_unstable();
        let mean = samples.iter().sum::<u128>() as f64 / samples.len() as f64;
        let p95 = samples[(95 * samples.len()).div_ceil(100) - 1];
        println!(
            "5,000 processors, {ticks} ticks, {coils} coils. Mean {:.3} ms, p95 {:.3} ms",
            mean / 1e6,
            p95 as f64 / 1e6
        );
    }

    #[test]
    fn powered_lines_keep_their_sections_and_clear_other_machines() {
        use solfall_sim::LinkKind::*;
        let f = factory::powered(50);
        let mut plant = Plant::default();
        plant.sync(&f);
        for (&id, station) in &f.stations {
            let tile = station.tile;
            plant.pose(id, Vec3::new(tile.x as f32 * 2., 0., tile.z as f32 * 2.), 2);
        }
        let mut sections = [0; 3];
        for link in &f.links {
            sections[match link.kind {
                Steam => 0,
                Power => 1,
                Belt => 2,
                Water => unreachable!(),
            }] += link.sections;
            let (a, b) = plant.endpoints(link.from, link.to, link.kind).unwrap();
            // Axis-aligned corridors in plan, independent of terrain height.
            assert!(a.x == b.x || a.z == b.z);
            let margin = if link.kind == Belt { 0.30 } else { 0.15 };
            for (&id, station) in &f.stations {
                if id == link.from || id == link.to {
                    continue;
                }
                let base = Vec3::new(station.tile.x as f32 * 2., 0., station.tile.z as f32 * 2.);
                let bounds = crate::plant::hitbox(station.kind, base, 2);
                assert!(
                    (a.min(b).xz() - margin).cmpge(bounds.max.xz()).any()
                        || (a.max(b).xz() + margin).cmple(bounds.min.xz()).any(),
                    "{link:?} crosses {id}"
                );
            }
        }
        assert_eq!(sections, [40, 30, 50]);
    }

    #[test]
    fn route_contract() {
        assert_eq!(stage("5000"), Some((5000, 30)));
        assert_eq!(stage("5001"), None);
        let mut f = factory::powered(50);
        for _ in 0..900 {
            f.tick();
        }
        assert_eq!(
            f.stations
                .values()
                .filter(|s| s.kind == StationKind::Assembler)
                .map(|s| s.produced)
                .sum::<u64>(),
            50
        );
        assert!(f.links.iter().all(|l| l.transfers > 0));
        f.validate_reference().unwrap();
    }
}
