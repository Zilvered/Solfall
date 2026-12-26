#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! Solfall • First Shift. The original movement yard remains available with --yard.
mod backdrop;
pub mod building;
pub mod checkpoint;
mod hud;
#[cfg(test)]
mod input_tests;
pub mod install;
mod look;
mod machines;
#[cfg(feature = "dev-mcp")]
mod mcp;
mod motion;
mod occlusion;
pub mod plant;
mod platform;
mod playtest;
mod shift;
mod signs;
pub mod site;
mod surface;
pub mod valley;
mod yard;

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::AccumulatedMouseMotion,
    pbr::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, ShadowFilteringMethod},
    prelude::*,
    render::view::ColorGrading,
    window::{CursorGrabMode, WindowResizeConstraints, WindowResolution},
    winit::{UpdateMode, WinitSettings},
};
use motion::{EYE_HEIGHT, Motion};
use yard::{SPAWN, Walls};
const VERSION: &str = "0.0.2a";
const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Lato-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/Lato-Bold.ttf");
const STEP: f32 = 1. / 60.;

#[derive(Resource)]
pub struct Session {
    pub paused: bool,
    pub pack: bool,
    pub debug: bool,
    pub reset: bool,
    pub sensitivity: f32,
    pub fov: f32,
    pub fps: f32,
    pub position: Vec3,
    pub speed: f32,
    pub grounded: bool,
    pub lane_seconds: Option<f32>,
    pub smooth: bool,
    pub samples: look::Samples,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            paused: false,
            pack: false,
            debug: false,
            reset: false,
            sensitivity: 0.12,
            fov: 70.,
            fps: 0.,
            position: SPAWN,
            speed: 0.,
            grounded: true,
            lane_seconds: None,
            smooth: true,
            samples: default(),
        }
    }
}

#[derive(Resource)]
struct Player {
    motion: Motion,
    prior: Vec3,
    accumulator: f32,
    jump: bool,
    yaw: f32,
    pitch: f32,
    lane: Option<f32>,
    last_time: Option<f32>,
    ignore_mouse: u8,
    waiting_for_release: bool,
    mouse_filter: look::MouseFilter,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            motion: Motion::new(SPAWN),
            prior: SPAWN,
            accumulator: 0.,
            jump: false,
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: 0.,
            lane: None,
            last_time: None,
            ignore_mouse: 2,
            waiting_for_release: true,
            mouse_filter: default(),
        }
    }
}

impl Player {
    fn in_valley() -> Self {
        Self {
            motion: Motion::new(valley::SPAWN),
            prior: valley::SPAWN,
            yaw: 0.,
            ..Self::default()
        }
    }

    fn turn(&mut self, delta: Vec2, dt: f32, s: &Session) {
        let angle = self.mouse_filter.next(delta, dt, s.smooth) * s.sensitivity.to_radians();
        self.yaw = (self.yaw - angle.x).rem_euclid(std::f32::consts::TAU);
        let limit = 85_f32.to_radians();
        self.pitch = (self.pitch - angle.y).clamp(-limit, limit);
    }

    fn advance(&mut self, dt: f32, dir: Vec3, sprint: bool, jump: bool, blocks: &[motion::Block]) {
        self.accumulator += dt.min(0.1);
        self.jump |= jump;
        while self.accumulator >= STEP {
            self.prior = self.motion.feet;
            self.motion
                .step(STEP, dir, sprint, std::mem::take(&mut self.jump), blocks);
            self.accumulator -= STEP;
            let p = self.motion.feet;
            if p.y < -2. || p.x.abs() > 12.1 || p.z.abs() > 8.1 || !p.is_finite() {
                *self = Self::default();
                return;
            }
            // Interpolate the instant at which the player's center crosses each stripe.
            let old = self.prior.x;
            if (p.z - SPAWN.z).abs() > 1.35 || p.x < -6. {
                self.lane = None;
            } else {
                if old < -6. && p.x >= -6. {
                    self.lane = Some(-STEP * (-6. - old) / (p.x - old));
                }
                if let Some(t) = self.lane {
                    if old < 4. && p.x >= 4. {
                        self.last_time = Some(t + STEP * (4. - old) / (p.x - old));
                        self.lane = None;
                    } else {
                        self.lane = Some(t + STEP);
                    }
                }
            }
        }
    }
}

#[derive(Resource, Default)]
struct Graphics {
    low: bool,
}

fn setup(mut commands: Commands, graphics: Res<Graphics>, valley: Option<Res<valley::Valley>>) {
    let (msaa, filter, size) = if graphics.low {
        (Msaa::Off, ShadowFilteringMethod::Hardware2x2, 1024)
    } else {
        (Msaa::Sample4, ShadowFilteringMethod::Gaussian, 2048)
    };
    commands.insert_resource(DirectionalLightShadowMap { size });
    commands.spawn((
        DirectionalLight {
            shadows_enabled: true,
            // The narrower hardware filter needs less offset at half resolution.
            shadow_normal_bias: if graphics.low { 0.85 } else { 1.55 },
            shadow_depth_bias: 0.005,
            ..default()
        },
        Transform::default().looking_to(-yard::SUN, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: 0.035,
            first_cascade_far_bound: 8.,
            maximum_distance: 32.,
            overlap_proportion: 0.15,
        }
        .build(),
    ));
    // Keep the low preset on the direct LDR path. On the HDR path a quarter
    // stop holds midtone separation as the curve rolls off bright surfaces.
    let mut grade = ColorGrading::default();
    let tone = if graphics.low {
        Tonemapping::None
    } else {
        grade.global.exposure = 0.25;
        Tonemapping::SomewhatBoringDisplayTransform
    };
    let mut camera = commands.spawn((
        Camera3d::default(),
        Camera {
            hdr: !graphics.low,
            ..default()
        },
        tone,
        grade,
        msaa,
        filter,
        Projection::Perspective(PerspectiveProjection {
            fov: 70_f32.to_radians(),
            near: 0.035,
            far: if valley.is_some() { 4000. } else { 500. },
            ..default()
        }),
        Transform::from_translation(SPAWN + Vec3::Y * EYE_HEIGHT).looking_to(Vec3::X, Vec3::Y),
    ));
    if valley.is_some() {
        camera.insert(valley::fog());
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct PlayerInput<'w, 's> {
    console: Option<ResMut<'w, solfall::console_view::ConsoleView>>,
    guide: Option<ResMut<'w, shift::guide::Guide>>,
    saves: Option<Res<'w, shift::saves::Report>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, AccumulatedMouseMotion>,
    focus: EventReader<'w, 's, bevy::window::WindowFocused>,
    virtual_grab: Local<'s, CursorGrabMode>,
    valley: Option<Res<'w, valley::Valley>>,
    site: Option<Res<'w, site::Site>>,
    field: Option<ResMut<'w, shift::Field>>,
    nearby: Local<'s, Vec<motion::Block>>,
}

fn controls(
    mut input: PlayerInput,
    mut player: ResMut<Player>,
    mut session: ResMut<Session>,
    mut window: Single<&mut Window>,
    walls: Res<Walls>,
    time: Res<Time<Real>>,
) {
    use KeyCode::*;
    let keys = &input.keys;
    let p = &mut *player;
    let s = &mut *session;
    let dt = time.delta_secs();
    if dt > 0. {
        s.fps += ((1. / dt) - s.fps) * (5. * dt).min(1.);
    }
    let lost_focus = input.focus.read().any(|e| !e.focused);
    let in_console = input.console.as_ref().is_some_and(|view| view.is_open());
    let unfocused = window.visible && (!window.focused || lost_focus);
    let guide_input = input.guide.as_mut().is_some_and(|guide| {
        shift::guide::input(
            guide,
            keys,
            input.field.as_deref(),
            !unfocused
                && !s.paused
                && !s.pack
                && !in_console
                && input.saves.as_ref().is_none_or(|r| r.recovery == 0),
        )
    });
    if unfocused {
        if let Some(view) = input.console.as_mut() {
            view.close();
        }
        s.pack = false;
        s.paused = true;
    } else if !in_console && !guide_input {
        let cancel_tool = !s.paused
            && !s.pack
            && keys.just_pressed(Escape)
            && input
                .field
                .as_deref_mut()
                .is_some_and(shift::Field::cancel_tool);
        if s.pack && keys.just_pressed(Escape) {
            s.pack = input
                .field
                .as_deref_mut()
                .is_some_and(shift::Field::cancel_pack_gesture);
        } else if keys.just_pressed(Escape) && !cancel_tool {
            s.paused = !s.paused;
        } else if !s.paused && input.field.is_some() && keys.just_pressed(Tab) {
            s.pack = !s.pack;
            if let Some(f) = input.field.as_deref_mut() {
                f.cancel_tool();
            }
        }
        if !s.pack
            && !s.paused
            && !keys.any_just_pressed([Escape, Tab])
            && input
                .field
                .as_deref_mut()
                .is_some_and(|f| f.open_shortcut(keys))
        {
            s.pack = true;
        }
        if keys.just_pressed(F3) {
            s.debug = !s.debug;
        }
        if keys.just_pressed(F4) {
            s.smooth = !s.smooth;
            p.mouse_filter = default();
            s.samples = default();
        }
        if !s.pack && keys.just_pressed(KeyR) {
            s.reset = true;
        }
    }
    if s.reset {
        *p = if input.valley.is_some() {
            Player::in_valley()
        } else {
            Player::default()
        };
        s.reset = false;
    }
    let menu = s.paused || s.pack || in_console || input.guide.as_ref().is_some_and(|g| g.open);
    let mode = if menu {
        CursorGrabMode::None
    } else {
        CursorGrabMode::Confined
    };
    // Simulate the same capture transitions in hidden tests without touching the OS cursor.
    let current = if window.visible {
        window.cursor_options.grab_mode
    } else {
        *input.virtual_grab
    };
    if current != mode {
        if window.visible {
            window.cursor_options.grab_mode = mode;
            window.cursor_options.visible = menu;
        } else {
            *input.virtual_grab = mode;
        }
        p.ignore_mouse = 2;
        p.mouse_filter = default();
        s.samples = default();
        p.waiting_for_release = true;
        p.jump = false;
    }
    if s.paused {
        return;
    }
    if p.ignore_mouse > 0 {
        p.ignore_mouse -= 1;
    } else if !menu {
        s.samples.record(dt, input.mouse.delta.x);
        if keys.pressed(F5) && !p.waiting_for_release {
            // A constant pan bypasses both mouse sampling and the filter.
            p.mouse_filter = default();
            p.yaw = (p.yaw + 45_f32.to_radians() * dt.min(0.1)).rem_euclid(std::f32::consts::TAU);
        } else {
            p.turn(input.mouse.delta, dt, s);
        }
    }
    let movement = [KeyW, KeyS, KeyA, KeyD, Space, ShiftLeft, F5];
    p.waiting_for_release &= keys.any_pressed(movement);
    let ready = !p.waiting_for_release && !menu;
    let down = |k| f32::from((ready && keys.pressed(k)) as u8);
    let dir = Quat::from_rotation_y(p.yaw)
        * Vec3::new(down(KeyD) - down(KeyA), 0., down(KeyS) - down(KeyW));
    let sprint = ready
        && keys.pressed(ShiftLeft)
        && input.field.as_deref().is_none_or(shift::Field::can_sprint);
    let jump = ready && keys.just_pressed(Space);
    if let Some(region) = input.valley.as_deref() {
        input.nearby.clear();
        region.blocks(p.motion.feet, 2., &mut input.nearby);
        if let Some(f) = input.field.as_deref() {
            f.works.nearby_blocks(p.motion.feet, &mut input.nearby);
        }
        p.walk_valley(
            dt,
            dir,
            sprint,
            jump,
            &mut input.nearby,
            input.site.as_deref().map(site::Site::buildings),
        );
    } else {
        p.advance(dt, dir, sprint, jump, &walls.0);
    }
}

fn camera(
    player: Res<Player>,
    mut s: ResMut<Session>,
    view: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let p = &*player;
    let (mut transform, mut projection) = view.into_inner();
    let eye = p.prior.lerp(p.motion.feet, p.accumulator / STEP) + Vec3::Y * EYE_HEIGHT;
    transform.translation = eye;
    transform.rotation = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(p.pitch);
    if matches!(&*projection, Projection::Perspective(lens) if lens.fov != s.fov.to_radians())
        && let Projection::Perspective(lens) = projection.as_mut()
    {
        lens.fov = s.fov.to_radians();
    }
    s.position = p.motion.feet;
    s.speed = p.motion.velocity.xz().length();
    s.grounded = p.motion.grounded;
    s.lane_seconds = p.last_time;
}

fn main() -> AppExit {
    let mut movies = std::env::args().filter(|v| v.starts_with("--record"));
    let movie = movies.next();
    let recording = movie.is_some();
    let record = std::env::args().any(|v| v == "--playtest");
    let demo = std::env::args().any(|v| v == "--demo=valley");
    let workshop_review = std::env::args().any(|v| v == "--review-workshop");
    let workshop = workshop_review || std::env::args().any(|v| v == "--demo=workshop");
    let valley_review = std::env::args().any(|v| v == "--review-valley");
    let layout = std::env::args()
        .find_map(|v| v.strip_prefix("--valley=")?.parse::<u8>().ok())
        .filter(|n| *n < 3);
    let remote = std::env::args().any(|v| v.starts_with("--mcp-test"));
    let shadows = std::env::args().any(|v| v == "--review-shadows");
    let yard_review = shadows || std::env::args().any(|v| v == "--review");
    let review = valley_review || workshop_review;
    let test = remote || record || yard_review || review;
    // Reject malformed or conflicting captures before creating any window.
    if recording
        && (!matches!(
            movie.as_deref(),
            Some("--record=workshop" | "--record=valley")
        ) || movies.next().is_some()
            || test
            || demo
            || workshop)
    {
        eprintln!("Use --record=workshop or --record=valley without other playback modes.");
        return AppExit::error();
    }
    let test = test || recording;
    let workshop = workshop || movie.as_deref() == Some("--record=workshop");
    let tour =
        recording || (demo || valley_review || workshop) && !remote && !yard_review && !record;
    let layout = if tour && workshop {
        Some(0)
    } else if tour {
        Some(layout.unwrap_or(0))
    } else if record || yard_review || std::env::args().any(|v| v == "--yard") {
        None
    } else if remote {
        layout
    } else {
        Some(layout.unwrap_or(0))
    };
    let site = if layout.is_some() {
        "River Valley"
    } else {
        "Workshop Yard"
    };
    #[cfg(not(feature = "dev-mcp"))]
    if remote {
        std::process::exit(2);
    }
    let size = if recording {
        (1920., 1080.)
    } else if test {
        (960., 540.)
    } else {
        (1280., 720.)
    };
    let mut app = App::new();
    let plugins = DefaultPlugins.set(bevy::render::RenderPlugin {
        synchronous_pipeline_compilation: shadows || recording,
        ..default()
    });
    // Hidden tests and tours must never claim a sound device, even on startup.
    let audible = layout.is_some() && !test && !tour && !std::env::args_os().any(|s| s == "--mute");
    let plugins = if audible {
        plugins
    } else {
        plugins.disable::<bevy::audio::AudioPlugin>()
    };
    app.add_plugins(plugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: format!("Solfall {VERSION}  |  {site}"),
            present_mode: bevy::window::PresentMode::Fifo,
            visible: !test && !tour,
            focused: !test && !tour,
            skip_taskbar: test,
            resolution: WindowResolution::new(size.0, size.1).with_scale_factor_override(1.),
            resize_constraints: WindowResizeConstraints {
                min_width: 800.,
                min_height: 500.,
                ..default()
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(yard::SKY))
    .insert_resource(Graphics {
        low: (tour && workshop && !recording)
            || std::env::args_os().any(|arg| arg == "--low-graphics"),
    })
    .init_resource::<Player>()
    .init_resource::<Session>()
    .add_systems(Startup, setup);
    if let Some(n) = layout {
        app.add_plugins(valley::ValleyPlugin)
            .insert_resource(valley::Valley::new(n))
            .insert_resource(Walls(vec![]))
            .insert_resource(Player::in_valley());
        if !tour {
            app.add_plugins((site::SitePlugin, shift::ShiftPlugin));
            shift::saves::install(&mut app, n, test);
            if audible {
                shift::feedback::install(&mut app);
            }
        }
    } else {
        app.add_systems(Startup, yard::setup);
    }
    if !tour {
        app.add_systems(Startup, hud::setup);
    }
    if test || tour {
        app.insert_resource(WinitSettings {
            focused_mode: UpdateMode::Continuous,
            unfocused_mode: UpdateMode::Continuous,
        });
        if tour {
            let output = if recording {
                playtest::TourOutput::Movie
            } else if review {
                playtest::TourOutput::Stills
            } else {
                playtest::TourOutput::Demo
            };
            if workshop {
                app.add_plugins(plant::PlantPlugin);
                shift::showcase::install(&mut app, output);
            } else {
                valley::tour::install(&mut app, output);
            }
        } else if remote {
            #[cfg(feature = "dev-mcp")]
            mcp::install(&mut app);
        } else if shadows {
            playtest::shadows::install(&mut app);
        } else if record {
            app.add_systems(Update, (playtest::record, camera, hud::refresh).chain());
        } else {
            app.add_systems(Update, (playtest::review, camera, hud::refresh).chain());
        }
    } else {
        app.add_systems(
            Update,
            (hud::buttons, controls, camera, hud::refresh).chain(),
        );
    }
    surface::install(&mut app);
    app.run()
}

#[cfg(test)]
mod checks {
    use super::*;
    #[test]
    fn lane_is_independent_of_frame_rate_and_input_direction() {
        for hz in [30, 60, 144] {
            for sprint in [false, true] {
                for diagonal in [false, true] {
                    let mut p = Player::default();
                    let dir = if diagonal {
                        Quat::from_rotation_y(std::f32::consts::FRAC_PI_4) * Vec3::new(1., 0., 1.)
                    } else {
                        Vec3::X
                    };
                    for _ in 0..hz * 4 {
                        p.advance(1. / hz as f32, dir, sprint, false, &[]);
                        if p.last_time.is_some() {
                            break;
                        }
                    }
                    let target = if sprint { 1.25 } else { 2.0 };
                    assert!((p.last_time.unwrap() - target).abs() < 0.002);
                }
            }
        }
    }

    #[test]
    fn both_profiles_cover_the_yard_with_one_shadow_casting_sun() {
        use bevy::pbr::CascadeShadowConfig;
        for (low, size, filter) in [
            (true, 1024, ShadowFilteringMethod::Hardware2x2),
            (false, 2048, ShadowFilteringMethod::Gaussian),
        ] {
            let mut app = App::new();
            app.insert_resource(Graphics { low })
                .add_systems(Startup, setup);
            app.update();
            let world = app.world_mut();
            assert_eq!(world.resource::<DirectionalLightShadowMap>().size, size);
            let mut cameras = world.query_filtered::<
                (&Camera, &Tonemapping, &ColorGrading, &ShadowFilteringMethod),
                With<Camera3d>,
            >();
            let (camera, tone, grade, actual_filter) = cameras.single(world).unwrap();
            assert_eq!(*actual_filter, filter);
            assert_eq!(camera.hdr, !low);
            let expected = if low {
                Tonemapping::None
            } else {
                Tonemapping::SomewhatBoringDisplayTransform
            };
            assert_eq!(*tone, expected);
            assert_eq!(grade.global.exposure, if low { 0. } else { 0.25 });
            let mut suns = world.query::<(&DirectionalLight, &Transform, &CascadeShadowConfig)>();
            let (sun, transform, cascades) = suns.single(world).unwrap();
            assert!(sun.shadows_enabled);
            assert!(transform.back().dot(yard::SUN.normalize()) > 0.9999);
            assert_eq!(cascades.bounds.len(), 2);
            assert!(cascades.bounds[0] > 5.);
            assert!(cascades.bounds[1] >= Vec3::new(24., 4., 16.).length());
        }
    }
}
