//! Hidden deterministic game client for tools/bevy-mcp.mjs. Never enabled by a normal launch.
use super::*;
use bevy::{
    input::{
        InputSystem,
        touch::{TouchInput, TouchPhase},
    },
    remote::{
        BrpError, BrpResult, RemoteMethodSystemId, RemoteMethods, RemotePlugin,
        http::RemoteHttpPlugin,
    },
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    net::Ipv4Addr,
    time::{Duration, Instant},
};

const METHOD: &str = "solfall/test";

#[derive(Resource)]
pub(super) struct Driver {
    token: String,
    pub(super) background: bool,
    text: Option<String>,
    last_contact: Instant,
    frame: u64,
    remaining: u16,
    keys: Vec<KeyCode>,
    mouse: Vec2,
    pointer: Option<Vec2>,
    left: bool,
    right: bool,
    middle: bool,
    wheel: i8,
    tap: Option<Vec2>,
    shots: u32,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    State {},
    Step(Step),
    Tap { position: [f32; 2] },
    Capture {},
    Exit {},
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    frames: u16,
    #[serde(default)]
    background: bool,
    text: Option<String>,
    #[serde(default)]
    keys: Vec<String>,
    #[serde(default)]
    mouse: [f32; 2],
    pointer: Option<[f32; 2]>,
    #[serde(default)]
    left: bool,
    #[serde(default)]
    right: bool,
    #[serde(default)]
    middle: bool,
    #[serde(default)]
    wheel: i8,
}

impl Driver {
    fn new(token: String) -> Self {
        Self {
            token,
            background: false,
            text: None,
            last_contact: Instant::now(),
            frame: 0,
            remaining: 0,
            keys: vec![],
            mouse: Vec2::ZERO,
            pointer: None,
            tap: None,
            left: false,
            right: false,
            middle: false,
            wheel: 0,
            shots: 0,
        }
    }

    fn queue(&mut self, step: Step) -> BrpResult<()> {
        let delta = Vec2::from_array(step.mouse);
        if step
            .text
            .as_ref()
            .is_some_and(|v| v.len() > 64 || v.chars().any(char::is_control))
        {
            return Err(BrpError::internal(
                "Expected at most 64 bytes of printable text",
            ));
        }
        if !(1..=600).contains(&step.frames) || step.keys.len() > 16 || !delta.is_finite() {
            return Err(BrpError::internal("Invalid step"));
        }
        // Coordinates persist across steps, buttons (like keys) must be held explicitly.
        if step
            .pointer
            .is_some_and(|xy| !xy.into_iter().all(|v| (0.0..=1.0).contains(&v)))
        {
            return Err(BrpError::internal("Pointer must be normalized to 0..1"));
        }
        let pointer = step.pointer.map(Vec2::from_array).or(self.pointer);
        if (step.left || step.right || step.middle) && pointer.is_none() {
            return Err(BrpError::internal("Mouse button needs a pointer position"));
        }
        self.keys = step
            .keys
            .iter()
            .map(|name| key(name))
            .collect::<BrpResult<_>>()?;
        self.background = step.background;
        self.text = step.text;
        self.mouse = delta;
        self.tap = None;
        self.pointer = pointer;
        self.left = step.left;
        self.right = step.right;
        self.middle = step.middle;
        self.wheel = step.wheel;
        self.remaining = step.frames;
        Ok(())
    }
}

pub(super) fn install(app: &mut App) {
    let port = std::env::args().find_map(|s| s.strip_prefix("--mcp-test=")?.parse::<u16>().ok());
    let token = std::env::var("SOLFALL_MCP_TOKEN").unwrap_or_default();
    let Some(port) = port.filter(|n| *n >= 1024 && token.len() >= 32) else {
        std::process::exit(2);
    };
    // Reapply every replay size after Windows applies its startup DPI.
    // Otherwise even a hidden 960 x 540 window can begin at 1200 x 750,
    // moving pointer targets relative to their recorded coordinates.
    let size = if std::env::var("SOLFALL_MCP_720").as_deref() == Ok("1") {
        (1280., 720.)
    } else if std::env::var("SOLFALL_MCP_SMALL").as_deref() == Ok("1") {
        (800., 500.)
    } else {
        (960., 540.)
    };
    app.add_systems(Startup, move |mut window: Single<&mut Window>| {
        window.resolution.set(size.0, size.1);
    });
    install_inputs(app);
    app.insert_resource(Driver::new(token))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )))
        .add_plugins(RemotePlugin::default());

    allow_only_test_method(app);
    app.add_plugins(
        RemoteHttpPlugin::default()
            .with_address(Ipv4Addr::LOCALHOST)
            .with_port(port),
    )
    .add_systems(PreUpdate, tap.before(InputSystem))
    .add_systems(Update, watchdog)
    .configure_sets(
        Update,
        (shift::Gameplay, crate::launch::Input).run_if(|d: Res<Driver>| d.remaining > 0),
    )
    .add_systems(
        Update,
        (
            hud::buttons,
            controls,
            graphics::interact,
            camera,
            hud::refresh,
            finish,
        )
            .chain()
            .run_if(|d: Res<Driver>| d.remaining > 0),
    );
}

// Replace the built-in methods before starting the transport. The driver has no
// arbitrary ECS, file path, or shell access.
fn allow_only_test_method(app: &mut App) {
    let mut allowed = RemoteMethods::new();
    allowed.insert(
        METHOD,
        RemoteMethodSystemId::Instant(app.world_mut().register_system(request)),
    );
    app.insert_resource(allowed);
}

#[derive(bevy::ecs::system::SystemParam)]
struct View<'w, 's> {
    console: Option<Res<'w, solfall::console_view::ConsoleView>>,
    guide: Option<Res<'w, shift::guide::Guide>>,
    field: Option<Res<'w, shift::Field>>,
    field_layers: Query<'w, 's, (&'static shift::FieldLayer, &'static Node)>,
    site: Option<Res<'w, site::Site>>,
    saves: Option<Res<'w, shift::saves::Report>>,
    title: Option<Res<'w, crate::launch::Presentation>>,
    valley: Option<Res<'w, valley::Valley>>,
    player: Res<'w, Player>,
    session: Res<'w, Session>,
    windows: Query<'w, 's, &'static Window>,
    graphics: graphics::report::View<'w, 's>,
}

fn watchdog(d: Res<Driver>, mut exit: EventWriter<AppExit>) {
    if d.last_contact.elapsed() > Duration::from_secs(60) {
        exit.write(AppExit::error());
    }
}

fn key(name: &str) -> BrpResult<KeyCode> {
    use KeyCode::*;
    Ok(match name {
        "A" => KeyA,
        "B" => KeyB,
        "C" => KeyC,
        "D" => KeyD,
        "E" => KeyE,
        "F" => KeyF,
        "G" => KeyG,
        "H" => KeyH,
        "I" => KeyI,
        "J" => KeyJ,
        "K" => KeyK,
        "L" => KeyL,
        "M" => KeyM,
        "N" => KeyN,
        "O" => KeyO,
        "P" => KeyP,
        "Q" => KeyQ,
        "R" => KeyR,
        "S" => KeyS,
        "T" => KeyT,
        "U" => KeyU,
        "V" => KeyV,
        "W" => KeyW,
        "X" => KeyX,
        "Y" => KeyY,
        "Z" => KeyZ,
        "Tab" => Tab,
        "Home" => Home,
        "Backspace" => Backspace,
        "0" => Digit0,
        "1" => Digit1,
        "2" => Digit2,
        "3" => Digit3,
        "4" => Digit4,
        "5" => Digit5,
        "6" => Digit6,
        "7" => Digit7,
        "8" => Digit8,
        "9" => Digit9,
        "Up" => ArrowUp,
        "Down" => ArrowDown,
        "Left" => ArrowLeft,
        "Right" => ArrowRight,
        "Enter" => Enter,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "Plus" => Equal,
        "Minus" => Minus,
        "Next" => BracketRight,
        "Prev" => BracketLeft,
        "Space" => Space,
        "Shift" => ShiftLeft,
        "Ctrl" => ControlLeft,
        "Escape" => Escape,
        "F2" => F2,
        "F3" => F3,
        "F4" => F4,
        "F5" => F5,
        "F6" => F6,
        "F7" => F7,
        "F9" => F9,
        "F10" => F10,
        _ => return Err(BrpError::internal("Unknown test key")),
    })
}

// Bevy processes requests in RemoteLast, after the current frame is complete.
fn request(
    In(params): In<Option<Value>>,
    mut d: ResMut<Driver>,
    mut commands: Commands,
    pending: Query<(), With<Screenshot>>,
    mut exit: EventWriter<AppExit>,
    view: View,
) -> BrpResult {
    let args = params.ok_or_else(|| BrpError::internal("Missing test arguments"))?;
    if args["token"].as_str() != Some(d.token.as_str()) {
        return Err(BrpError::internal("Invalid test token"));
    }
    d.last_contact = Instant::now();
    let action = serde_json::from_value(args["action"].clone()).map_err(BrpError::internal)?;
    let mut busy = d.remaining > 0 || !pending.is_empty();
    let window = view.windows.single().map_err(BrpError::internal)?;
    match action {
        Action::State {} => {}
        Action::Exit {} => {
            exit.write(AppExit::Success);
        }
        _ if busy => return Err(BrpError::internal("Wait for the previous operation")),
        Action::Tap { position } => {
            let p = Vec2::from_array(position);
            if window.visible
                || !p.is_finite()
                || p.min_element() < 0.
                || p.cmpge(window.size()).any()
            {
                return Err(BrpError::internal("Tap outside the hidden game"));
            }
            d.keys.clear();
            d.background = false;
            d.mouse = Vec2::ZERO;
            d.pointer = None;
            d.left = false;
            d.right = false;
            d.middle = false;
            d.wheel = 0;
            d.tap = Some(p);
            d.remaining = 2;
            busy = true;
        }
        Action::Step(step) => {
            d.queue(step)?;
            busy = true;
        }
        Action::Capture {} => {
            d.shots += 1;
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("frame-{}.png", d.shots)));
            busy = true;
        }
    }
    let (p, s) = (&view.player, &view.session);
    let graphics = view.graphics.report(window).map_err(BrpError::internal)?;
    let copper = view
        .valley
        .as_deref()
        .and_then(|world| world.nearest(valley::ResourceKind::Copper, valley::SPAWN))
        .map(|node| node.position.xz().to_array());
    Ok(json!({
        "pack": s.pack,
        "guide": view.guide.as_deref().map(shift::guide::Guide::report),
        "console":view.console.as_ref().map(|v|json!({"open":v.is_open(),"tab":v.tab().map(|t|format!("{t:?}")),"row":v.row(),"notice":v.notice(),"hint":v.hint(),"id":v.id()})),
        "field": view.field.as_deref().map(|field| field.report(&view.field_layers)),
        "site": view.site.as_deref().zip(view.field.as_deref()).map(|(site,field)|field.site_report(site)),
        "saves": view.saves.as_deref(),
        "title": view.title.as_deref().filter(|menu| menu.visible && view.session.title),
        "saveMenu": view.title.as_deref().filter(|menu| menu.visible && view.session.save_menu),
        "controlsMenu": view.title.as_deref().filter(|menu| menu.visible && view.session.controls_menu),
        "audioMenu": s.audio_menu, "audio":s.mix,
        "copper": copper,
        "hidden": !window.visible && window.cursor_options.grab_mode == CursorGrabMode::None,
        "low": view.graphics.low(),
        "samples": graphics["samples"],
        "graphics":graphics,
        "frame": d.frame, "busy": busy, "shots": d.shots,
        "feet": p.motion.feet.to_array(), "grounded": p.motion.grounded,
        "yaw": p.yaw.to_degrees(), "pitch": p.pitch.to_degrees(), "speed": s.speed,
        "paused": s.paused, "background":s.background, "pauseOnFocusLoss":s.pause_on_focus_loss, "footsteps":s.mix.footstep_volume, "tutorial":s.tutorial, "smooth": s.smooth, "debug": s.debug, "lane": s.lane_seconds
    }))
}

fn install_inputs(app: &mut App) {
    app.add_systems(
        PreUpdate,
        inject
            .after(bevy::input::InputSystem)
            .before(bevy::ui::UiSystem::Focus),
    )
    .add_systems(PostUpdate, clear_pointer);
}

// Exercise Bevy's real UI hit tests. Touch events stay in the hidden ECS world
// and never move the desktop cursor or invoke a widget's action directly.
fn tap(
    mut d: ResMut<Driver>,
    window: Single<Entity, With<Window>>,
    mut events: EventWriter<TouchInput>,
    mut typed: EventWriter<bevy::input::keyboard::KeyboardInput>,
) {
    if let Some(text) = d.text.take() {
        use bevy::input::{
            ButtonState,
            keyboard::{Key, KeyboardInput, NativeKeyCode},
        };
        for state in [ButtonState::Pressed, ButtonState::Released] {
            typed.write(KeyboardInput {
                key_code: KeyCode::Unidentified(NativeKeyCode::Unidentified),
                logical_key: Key::Character(text.as_str().into()),
                text: state.is_pressed().then(|| text.as_str().into()),
                state,
                window: *window,
                repeat: false,
            });
        }
    }
    if let Some(position) = d.tap
        && d.remaining > 0
    {
        events.write(TouchInput {
            phase: if d.remaining == 2 {
                TouchPhase::Started
            } else {
                TouchPhase::Ended
            },
            position,
            window: *window,
            force: None,
            id: 0,
        });
    }
}

fn inject(
    d: Res<Driver>,
    mut window: Single<&mut Window>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<AccumulatedMouseMotion>,
    mut scroll: ResMut<bevy::input::mouse::AccumulatedMouseScroll>,
) {
    // Frozen frames still run UI focus. Keep hover stable without replaying clicks.
    if window.visible {
        return;
    }
    if let Some(pos) = d.pointer {
        let size = window.physical_size().as_vec2();
        // Bevy excludes the right and bottom edges from the window.
        let pixel = (size * pos).min((size - Vec2::ONE).max(Vec2::ZERO));
        window
            .bypass_change_detection()
            .set_physical_cursor_position(Some(pixel.as_dvec2()));
    }
    if d.remaining == 0 {
        return;
    }
    for (button, down) in [
        (MouseButton::Left, d.left),
        (MouseButton::Right, d.right),
        (MouseButton::Middle, d.middle),
    ] {
        if down {
            buttons.press(button);
        } else {
            buttons.release(button);
        }
    }
    let released: Vec<_> = keys
        .get_pressed()
        .copied()
        .filter(|k| !d.keys.contains(k))
        .collect();
    for k in released {
        keys.release(k);
    }
    for &k in &d.keys {
        keys.press(k);
    }
    mouse.delta = d.mouse;
    scroll.delta.y = f32::from(d.wheel);
}

// Winit forwards changes to the desktop cursor in Last. Keep the virtual
// position entirely inside Bevy, even when other systems mark Window changed.
fn clear_pointer(d: Res<Driver>, mut window: Single<&mut Window>) {
    if d.pointer.is_some() && !window.visible {
        window
            .bypass_change_detection()
            .set_physical_cursor_position(None);
    }
}

fn finish(mut d: ResMut<Driver>) {
    d.wheel = 0;
    d.frame += 1;
    d.remaining -= 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_has_no_generic_ecs_or_filesystem_methods() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(RemotePlugin::default());
        allow_only_test_method(&mut app);
        assert_eq!(app.world().resource::<RemoteMethods>().methods(), [METHOD]);
        assert!(serde_json::from_value::<Action>(json!({"op":"capture","path":"foo"})).is_err());
    }

    #[test]
    fn search_keys_and_shortcuts_are_available() {
        for letter in 'A'..='Z' {
            assert_eq!(
                format!("{:?}", key(&letter.to_string()).unwrap()),
                format!("Key{letter}")
            );
        }
        for name in ["Space", "Backspace", "Shift", "0", "1", "9"] {
            assert!(key(name).is_ok());
        }
    }

    #[test]
    fn invalid_pointer_does_not_queue_input() {
        let mut driver = Driver::new(String::new());
        for x in [-0.01, 1.01, f32::INFINITY, f32::NAN] {
            let mut step: Step = serde_json::from_value(json!({"frames":1})).unwrap();
            step.pointer = Some([0.5, x]);
            assert!(driver.queue(step).is_err());
        }
        let click = serde_json::from_value(json!({"frames":1,"left":true})).unwrap();
        assert!(driver.queue(click).is_err());
        assert_eq!(driver.pointer, None);
        assert_eq!(driver.remaining, 0);
        assert!(
            serde_json::from_value::<Action>(json!({"op":"step","frames":1,"pointer":[0]}))
                .is_err()
        );
    }

    #[test]
    fn ui_sees_one_press_and_release_across_frozen_frames() {
        fn observe(
            window: Single<&Window>,
            buttons: Res<ButtonInput<MouseButton>>,
            keys: Res<ButtonInput<KeyCode>>,
            mut frame: Local<u32>,
        ) {
            let xy = if *frame < 2 {
                Vec2::new(100., 125.)
            } else {
                Vec2::new(399.5, 0.)
            };
            assert_eq!(window.cursor_position(), Some(xy));
            for button in [MouseButton::Left, MouseButton::Right] {
                assert_eq!(buttons.just_pressed(button), *frame == 0);
                assert_eq!(buttons.pressed(button), *frame < 3);
                assert_eq!(buttons.just_released(button), *frame == 3);
            }
            assert_eq!(keys.pressed(KeyCode::ShiftLeft), *frame < 2);
            *frame += 1;
        }

        let mut app = App::new();
        app.add_plugins(bevy::input::InputPlugin)
            .insert_resource(Driver::new(String::new()))
            .add_systems(PreUpdate, observe.in_set(bevy::ui::UiSystem::Focus))
            .add_systems(Update, finish.run_if(|d: Res<Driver>| d.remaining > 0));
        install_inputs(&mut app);
        let id = app
            .world_mut()
            .spawn(Window {
                visible: false,
                resolution: WindowResolution::new(800., 500.).with_scale_factor_override(2.),
                ..default()
            })
            .id();
        for action in [
            Some(
                json!({"op":"step","frames":1,"pointer":[0.25,0.5],"left":true,"right":true,"keys":["Shift"]}),
            ),
            None, // no step during a capture or a pause between requests
            Some(json!({"op":"step","frames":1,"pointer":[1.,0.],"left":true,"right":true})),
            Some(json!({"op":"step","frames":1})),
            None,
        ] {
            if let Some(value) = action {
                let Action::Step(step) = serde_json::from_value(value).unwrap() else {
                    unreachable!()
                };
                app.world_mut()
                    .resource_mut::<Driver>()
                    .queue(step)
                    .unwrap();
            }
            app.update();
            assert_eq!(
                app.world().get::<Window>(id).unwrap().cursor_position(),
                None
            );
        }
    }
}
