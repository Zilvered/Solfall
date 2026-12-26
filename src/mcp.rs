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
struct Driver {
    token: String,
    last_contact: Instant,
    frame: u64,
    remaining: u16,
    keys: Vec<KeyCode>,
    mouse: Vec2,
    tap: Option<Vec2>,
    shots: u32,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    State {},
    Step {
        frames: u16,
        #[serde(default)]
        keys: Vec<String>,
        #[serde(default)]
        mouse: [f32; 2],
    },
    Tap {
        position: [f32; 2],
    },
    Capture {},
    Exit {},
}

pub(super) fn install(app: &mut App) {
    let port = std::env::args().find_map(|s| s.strip_prefix("--mcp-test=")?.parse::<u16>().ok());
    let token = std::env::var("SOLFALL_MCP_TOKEN").unwrap_or_default();
    let Some(port) = port.filter(|n| *n >= 1024 && token.len() >= 32) else {
        std::process::exit(2);
    };
    // Test the minimum playable layout after Windows applies its startup DPI.
    if std::env::var("SOLFALL_MCP_720").as_deref() == Ok("1") {
        app.add_systems(Startup, |mut window: Single<&mut Window>| {
            window.resolution.set(1280., 720.);
        });
    } else if std::env::var("SOLFALL_MCP_SMALL").as_deref() == Ok("1") {
        app.add_systems(Startup, |mut window: Single<&mut Window>| {
            window.resolution.set(800., 500.);
        });
    }
    app.insert_resource(Driver {
        token,
        last_contact: Instant::now(),
        frame: 0,
        remaining: 0,
        keys: vec![],
        mouse: Vec2::ZERO,
        tap: None,
        shots: 0,
    })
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
        shift::Gameplay.run_if(|d: Res<Driver>| d.remaining > 0),
    )
    .add_systems(
        Update,
        (
            inject,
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
    site: Option<Res<'w, site::Site>>,
    saves: Option<Res<'w, shift::saves::Report>>,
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
        "W" => KeyW,
        "Tab" => Tab,
        "J" => KeyJ,
        "Home" => Home,
        "Backspace" => Backspace,
        "E" => KeyE,
        "G" => KeyG,
        "C" => KeyC,
        "1" => Digit1,
        "2" => Digit2,
        "3" => Digit3,
        "4" => Digit4,
        "5" => Digit5,
        "6" => Digit6,
        "7" => Digit7,
        "8" => Digit8,
        "9" => Digit9,
        "B" => KeyB,
        "F" => KeyF,
        "Up" => ArrowUp,
        "Down" => ArrowDown,
        "Left" => ArrowLeft,
        "Right" => ArrowRight,
        "Enter" => Enter,
        "H" => KeyH,
        "PageUp" => PageUp,
        "PageDown" => PageDown,
        "Plus" => Equal,
        "Minus" => Minus,
        "Q" => KeyQ,
        "V" => KeyV,
        "Z" => KeyZ,
        "U" => KeyU,
        "X" => KeyX,
        "P" => KeyP,
        "Next" => BracketRight,
        "Prev" => BracketLeft,
        "A" => KeyA,
        "S" => KeyS,
        "D" => KeyD,
        "R" => KeyR,
        "Space" => Space,
        "Shift" => ShiftLeft,
        "Escape" => Escape,
        "F3" => F3,
        "F4" => F4,
        "F5" => F5,
        "F6" => F6,
        "F7" => F7,
        "F9" => F9,
        "F10" => F10,
        "T" => KeyT,
        "0" => Digit0,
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
            d.mouse = Vec2::ZERO;
            d.tap = Some(p);
            d.remaining = 2;
            busy = true;
        }
        Action::Step {
            frames,
            keys,
            mouse,
        } => {
            let delta = Vec2::from_array(mouse);
            if !(1..=600).contains(&frames) || keys.len() > 16 || !delta.is_finite() {
                return Err(BrpError::internal("Invalid step"));
            }
            d.keys = keys
                .iter()
                .map(|name| key(name))
                .collect::<BrpResult<_>>()?;
            d.mouse = delta;
            d.tap = None;
            d.remaining = frames;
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
        "field": view.field.as_deref().map(shift::Field::report),
        "site": view.site.as_deref().zip(view.field.as_deref()).map(|(site,field)|field.site_report(site)),
        "saves": view.saves.as_deref(),
        "copper": copper,
        "hidden": !window.visible && window.cursor_options.grab_mode == CursorGrabMode::None,
        "low": view.graphics.low(),
        "samples": graphics["samples"],
        "graphics":graphics,
        "frame": d.frame, "busy": busy, "shots": d.shots,
        "feet": p.motion.feet.to_array(), "grounded": p.motion.grounded,
        "yaw": p.yaw.to_degrees(), "pitch": p.pitch.to_degrees(), "speed": s.speed,
        "paused": s.paused, "smooth": s.smooth, "debug": s.debug, "lane": s.lane_seconds
    }))
}

// Exercise Bevy's real UI hit tests. Touch events stay in the hidden ECS world
// and never move the desktop cursor or invoke a widget's action directly.
fn tap(d: Res<Driver>, window: Single<Entity, With<Window>>, mut events: EventWriter<TouchInput>) {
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
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<AccumulatedMouseMotion>,
) {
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
}

fn finish(mut d: ResMut<Driver>) {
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
}
