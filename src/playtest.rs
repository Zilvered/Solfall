//! Scripted route rendered inside the game. No desktop capture, real input or audio.
use super::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use std::{
    f32::consts::FRAC_PI_2,
    fs,
    io::{self, Seek, Write},
    path::Path,
};

pub(super) mod shadows;

pub(super) const FPS: u32 = 30;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum TourOutput {
    Demo,
    Stills,
    Movie,
}

// Bevy removes each Screenshot after its readback observer runs.
// Every hidden mode must wait for the actual captures, even on a slow GPU.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Capture<'w, 's> {
    commands: Commands<'w, 's>,
    pending: Query<'w, 's, (), With<Screenshot>>,
    pub(super) time: Res<'w, Time<Real>>,
    last_request: Local<'s, f32>,
    movie_index: Local<'s, u32>,
    pub(super) exit: EventWriter<'w, AppExit>,
}

impl Capture<'_, '_> {
    pub(super) fn save(&mut self, path: String) {
        *self.last_request = self.time.elapsed_secs();
        self.commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }

    pub(super) fn finished(&mut self) -> bool {
        if self.pending.is_empty() {
            return true;
        }
        if self.time.elapsed_secs() - *self.last_request > 30. {
            error!("Timed out waiting for game screenshots");
            self.exit.write(AppExit::error());
        }
        false
    }

    /// Only advance the tour when the previous frame has reached disk.
    /// One outstanding screenshot bounds memory even if a GPU or disk stalls.
    pub(super) fn movie_frame(&mut self, count: u32) -> Option<u32> {
        if !self.finished() {
            return None;
        }
        let path = |i| format!("frame-{i:04}.png");
        let i = *self.movie_index;
        if i == 0 && (0..count).any(|n| fs::symlink_metadata(path(n)).is_ok()) {
            error!("Record the tour in a new directory to avoid replacing frames");
            self.exit.write(AppExit::error());
            return None;
        }
        if i == count {
            self.exit.write(AppExit::Success);
            return None;
        }
        *self.last_request = self.time.elapsed_secs();
        let name = path(i);
        self.commands.spawn(Screenshot::primary_window()).observe(
            move |frame: Trigger<ScreenshotCaptured>, mut exit: EventWriter<AppExit>| {
                if let Err(e) = save_frame(Path::new(&name), &frame.event().0) {
                    error!("Cannot save {name}: {e}");
                    exit.write(AppExit::error());
                }
            },
        );
        *self.movie_index += 1;
        Some(i)
    }
}

fn save_frame(path: &Path, frame: &Image) -> io::Result<()> {
    // A file or link can appear after the initial directory check.
    let file = fs::File::create_new(path)?;
    encode_frame(frame, io::BufWriter::new(file))
}

fn encode_frame(frame: &Image, mut writer: impl Write + Seek) -> io::Result<()> {
    // Bevy stores brightness in HDR alpha. Match its still exporter by dropping it.
    let rgb = frame
        .clone()
        .try_into_dynamic()
        .map_err(io::Error::other)?
        .into_rgb8();
    let png = bevy::image::ImageFormat::Png
        .as_image_crate_format()
        .ok_or_else(|| io::Error::other("PNG encoder unavailable"))?;
    rgb.write_to(&mut writer, png).map_err(io::Error::other)?;
    writer.flush()
}

#[cfg(test)]
#[test]
fn movie_writer_rejects_an_occupied_path_and_propagates_io_failures() {
    let path = std::env::temp_dir().join(format!("solfall-frame-{}.png", std::process::id()));
    let image = Image::default();
    save_frame(&path, &image).unwrap();
    let original = fs::read(&path).unwrap();
    assert!(original.starts_with(b"\x89PNG\r\n\x1a\n"));
    let err = save_frame(&path, &image).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
    assert!(encode_frame(&image, io::Cursor::new(&mut [0u8; 8][..])).is_err());
    // Buffer the tiny image so the read-only handle fails at the final flush.
    let read_only = fs::File::open(&path).unwrap();
    assert!(encode_frame(&image, io::BufWriter::new(read_only)).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_file(path).unwrap();
}

// Developer-only visual checks use an invisible, unfocused window. Never grab the mouse.
pub(super) fn review(
    mut capture: Capture,
    mut frame: Local<u32>,
    mut p: ResMut<Player>,
    mut s: ResMut<Session>,
    mut window: Single<&mut Window>,
) {
    let dt = capture.time.delta_secs();
    if dt > 0. {
        s.fps += ((1. / dt) - s.fps) * (5. * dt).min(1.);
    }
    if capture.time.elapsed_secs() < 1.2 {
        return;
    }
    *frame += 1;
    match *frame {
        35 => {
            p.motion.feet = Vec3::new(0., 0., 1.79);
            p.prior = p.motion.feet;
            p.yaw = 0.;
            p.pitch = -0.032;
        }
        55 => {
            p.motion.feet = Vec3::new(0.69, 0., -2.);
            p.prior = p.motion.feet;
            p.yaw = std::f32::consts::FRAC_PI_2;
            p.pitch = -0.14;
            s.debug = true;
        }
        75 => {
            s.paused = true;
            s.debug = false;
            window.resolution.set(800., 500.);
        }
        100 => {
            window.resolution.set(1600., 1000.);
            p.motion.feet = Vec3::new(0., 0., 1.79);
            p.prior = p.motion.feet;
            p.yaw = 0.;
            p.pitch = -0.032;
        }
        122.. if capture.finished() => {
            capture.exit.write(AppExit::Success);
        }
        _ => {}
    }
    let name = match *frame {
        30 => "lane",
        50 => "workshop",
        70 => "gauge",
        94 => "menu",
        120 => "menu-workshop",
        _ => return,
    };
    capture.save(format!("solfall-{name}.png"));
}

const STEP_VIDEO: f32 = 1. / FPS as f32;
const FRAMES: u32 = 450;
#[derive(Default)]
pub struct Run {
    frame: u32,
    requested: Vec2,
    lane: f32,
    peak: f32,
    hurdle: bool,
    doorway: bool,
    settled: bool,
    right_turn: bool,
    resized: bool,
}
fn curve(i: u32, start: u32, end: u32) -> f32 {
    let t = (i.saturating_sub(start) as f32 / (end - start) as f32).min(1.);
    t * t * (3. - 2. * t)
}
impl Run {
    fn frame_step(&mut self, p: &mut Player, s: &Session, blocks: &[motion::Block]) {
        let i = self.frame;
        // Two takes, both following the regular controller's fixed steps, collisions and look filter.
        if i == 0 || i == 165 {
            *p = Player::default();
            if i == 165 {
                p.motion = Motion::new(Vec3::new(0., 0., 5.6));
                p.prior = p.motion.feet;
                p.yaw = 0.;
            }
            self.requested = Vec2::new(p.yaw, p.pitch);
        }
        let aim = if i < 165 {
            Vec2::new(
                -FRAC_PI_2 * (1. - curve(i, 75, 112)),
                -0.10 * curve(i, 2, 28) - 0.26 * curve(i, 77, 115) + 0.25 * curve(i, 135, 163),
            )
        } else {
            Vec2::new(
                FRAC_PI_2 * (curve(i, 263, 310) - 2. * curve(i, 330, 414)),
                -0.045 * curve(i, 165, 196) - 0.18 * curve(i, 254, 311) - 0.11 * curve(i, 342, 414),
            )
        };
        let delta = (self.requested - aim) / s.sensitivity.to_radians();
        p.turn(delta, STEP_VIDEO, s);
        self.requested = aim;
        let sprint = (15..72).contains(&i);
        let moving =
            sprint || (120..155).contains(&i) || (176..199).contains(&i) || (237..259).contains(&i);
        let dir = if moving {
            Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z
        } else {
            Vec3::ZERO
        };
        p.advance(STEP_VIDEO, dir, sprint, i == 133, blocks);
        if let Some(seconds) = p.last_time {
            self.lane = seconds;
        }
        // Include both physics samples per video frame. The apex can fall between frames.
        self.peak = self.peak.max(p.prior.y).max(p.motion.feet.y);
        if i == 164 {
            self.hurdle = p.motion.feet.z < 0.8 && p.motion.grounded;
        }
        if i == 230 {
            self.doorway = p.motion.feet.z < 1.8 && p.motion.feet.x.abs() < 0.1;
        }
        if i == 325 {
            self.settled = (p.yaw - FRAC_PI_2).abs() < 0.001 && (p.motion.feet.z + 1.9).abs() < 0.1;
        }
        if i == 449 {
            self.right_turn = (p.yaw - 3. * FRAC_PI_2).abs() < 0.001;
        }
        self.frame += 1;
    }
    fn passed(&self) -> bool {
        (self.lane - 1.25).abs() < 0.01
            && (self.peak - 1.00).abs() < 0.005
            && self.hurdle
            && self.doorway
            && self.settled
            && self.right_turn
    }
}

pub(super) fn record(
    mut capture: Capture,
    mut run: Local<Run>,
    mut window: Single<&mut Window>,
    mut p: ResMut<Player>,
    s: Res<Session>,
    walls: Res<Walls>,
) {
    if !run.resized {
        if std::path::Path::new("report.txt").exists()
            || (0..FRAMES).any(|i| std::path::Path::new(&format!("frame-{i:04}.png")).exists())
        {
            capture.exit.write(AppExit::error());
            return;
        }
        window.resolution.set(1280., 720.);
        run.resized = true;
    }
    if capture.time.elapsed_secs() < 1.4 {
        return;
    }
    let i = run.frame;
    if i < FRAMES {
        run.frame_step(&mut p, &s, &walls.0);
        capture.save(format!("frame-{i:04}.png"));
    } else if capture.finished() {
        let ok = run.passed();
        let report = format!(
            "PLAYTEST {}\nSolfall {VERSION} / scripted, 30 fps / {FRAMES} frames\nSprint {:.3} s\nJump peak {:.3} m\nHurdle {}\nDoorway {}\nBoiler turn {}\nCrusher turn {}\n",
            if ok { "PASS" } else { "FAIL" },
            run.lane,
            run.peak,
            run.hurdle,
            run.doorway,
            run.settled,
            run.right_turn
        );
        let saved = fs::write("report.txt", report).is_ok();
        capture.exit.write(if ok && saved {
            AppExit::Success
        } else {
            AppExit::error()
        });
    }
}

#[cfg(test)]
#[test]
fn recorded_route_clears_the_real_obstacles() {
    let mut run = Run::default();
    let mut p = Player::default();
    let s = Session::default();
    let blocks = yard::test_blocks();
    for _ in 0..FRAMES {
        run.frame_step(&mut p, &s, &blocks);
    }
    assert!(
        run.passed(),
        "lane {}, peak {}, hurdle {}, door {}, turn {}, end {}",
        run.lane,
        run.peak,
        run.hurdle,
        run.doorway,
        run.settled,
        run.right_turn
    );
}
