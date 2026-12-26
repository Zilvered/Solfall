//! Checkpoint only committed simulation ticks. Keep the current world live
//! until the entire candidate is valid and any backup has been confirmed.
use super::{FULL, Field, Gameplay, HZ, PICK_USES, Player, Session};
use crate::{
    checkpoint::{self, Checkpoints, Event, Slot},
    install::{Area, Installations},
    motion::{HEIGHT, Motion, RADIUS},
    plant::Plant,
    valley::{self, HarvestState, Valley},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use serde::{Deserialize, Serialize};
use solfall_sim::Item;
use std::{path::PathBuf, sync::OnceLock};

const VERSION: u32 = 1;
const PERIOD: u64 = 5 * 60 * HZ as u64;

/// Read-only save status for the interface and deterministic gameplay checks.
#[derive(Resource, Serialize)]
pub struct Report {
    /// Zero selects the automatic slot. Manual slots are 1 through 3.
    pub slot: u8,
    pub layout: u8,
    pub busy: bool,
    pub saved: u64,
    pub restores: u64,
    /// Zero when no confirmation is required, otherwise the backup index.
    pub recovery: u8,
}

#[derive(Resource)]
struct Files {
    jobs: Checkpoints<Snapshot>,
    confirmation: Option<Snapshot>,
    next_auto: u64,
}

pub fn install(app: &mut App, layout: u8, hidden: bool) {
    configure(app, layout, checkpoint::root(hidden));
}

fn configure(app: &mut App, layout: u8, root: PathBuf) {
    app.insert_resource(Report {
        slot: 1,
        layout,
        busy: false,
        saved: 0,
        restores: 0,
        recovery: 0,
    })
    .insert_resource(Files {
        jobs: Checkpoints::new(root, VERSION, Snapshot::validate),
        confirmation: None,
        next_auto: PERIOD,
    })
    .add_systems(
        Update,
        update
            .after(super::play)
            .before(super::interface::refresh)
            .before(crate::camera)
            .in_set(Gameplay),
    );
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    layout: u8,
    harvest: HarvestState,
    works: Installations,
    food: u32,
    wear: u32,
    remainder: f64,
    feet: [f32; 3],
    velocity: [f32; 3],
    grounded: bool,
    yaw: f32,
    pitch: f32,
    // The worker validates and reconstructs all claims. Transfer that exact
    // terrain to the game thread instead of rebuilding it during a frame.
    #[serde(skip)]
    checked: OnceLock<Valley>,
}

impl Snapshot {
    fn capture(layout: u8, field: &Field, valley: &Valley, player: &Player) -> Self {
        Self {
            layout,
            harvest: valley.state().clone(),
            works: field.works.clone(),
            food: field.food,
            wear: field.wear,
            remainder: field.remainder,
            feet: player.motion.feet.to_array(),
            velocity: player.motion.velocity.to_array(),
            grounded: player.motion.grounded,
            yaw: player.yaw,
            pitch: player.pitch,
            checked: OnceLock::new(),
        }
    }

    fn validate(&self) -> Result<(), String> {
        if self.food > FULL
            || self.wear >= PICK_USES
            || (self.wear != 0 && self.works.factory.inventory.get(Item::Pick) == 0)
            || !(0.0..1.0).contains(&self.remainder)
        {
            return Err("Invalid hunger, pick wear or simulation time".into());
        }
        let feet = Vec3::from_array(self.feet);
        let velocity = Vec3::from_array(self.velocity);
        if !feet.is_finite()
            || !velocity.is_finite()
            || feet.xz().abs().max_element() > valley::LIMIT - RADIUS
            || feet.y < valley::height(feet.x, feet.z) - 0.002
            || feet.y > valley::LIMIT + 8.
            || velocity.length_squared() > 256. * 256.
            || !self.yaw.is_finite()
            || !self.pitch.is_finite()
            || self.pitch.abs() > 85f32.to_radians()
        {
            return Err("Invalid player position or camera".into());
        }
        let mut region = Valley::restore(self.layout, self.harvest.clone())?;
        self.works.validate(
            &mut region,
            Area {
                feet,
                ground: &|p| valley::height(p.x, p.z),
                blocked: &crate::install::blocks_spawn,
            },
        )?;
        let mut blocks = Vec::new();
        region.blocks(feet, 2., &mut blocks);
        if blocks.iter().any(|b| {
            feet.y < b.max.y - 0.002
                && feet.y + HEIGHT > b.min.y + 0.002
                && feet
                    .xz()
                    .distance_squared(feet.xz().clamp(b.min.xz(), b.max.xz()))
                    < (RADIUS - 0.002).powi(2)
        }) {
            return Err("Player intersects a resource".into());
        }
        let _ = self.checked.set(region);
        Ok(())
    }
}

#[derive(SystemParam)]
struct Live<'w> {
    console: Option<ResMut<'w, solfall::console_view::ConsoleView>>,
    field: ResMut<'w, Field>,
    valley: ResMut<'w, Valley>,
    plant: ResMut<'w, Plant>,
    player: ResMut<'w, Player>,
    session: ResMut<'w, Session>,
}

impl Live<'_> {
    fn restore(
        &mut self,
        snapshot: Snapshot,
        report: &mut Report,
        files: &mut Files,
    ) -> Result<String, String> {
        let region = snapshot
            .checked
            .into_inner()
            .ok_or("Save validation incomplete")?;
        let feet = Vec3::from_array(snapshot.feet);
        let mut player = Player::in_valley();
        player.motion = Motion::new(feet);
        player.motion.velocity = Vec3::from_array(snapshot.velocity);
        player.motion.grounded = snapshot.grounded;
        player.prior = feet;
        player.yaw = snapshot.yaw;
        player.pitch = snapshot.pitch;

        // No fallible steps after this point. Discard the previous world's
        // placement ghosts, queued interactions, UI selection and input edges.
        self.plant.clear();
        if let Some(view) = self.console.as_mut() {
            view.close();
        }
        snapshot.works.sync(&mut self.plant);
        *self.field = Field {
            works: snapshot.works,
            food: snapshot.food,
            wear: snapshot.wear,
            remainder: snapshot.remainder,
            revision: self.field.revision,
            ..default()
        };
        *self.valley = region;
        *self.player = player;
        self.session.position = feet;
        self.session.grounded = snapshot.grounded;
        self.session.speed = self.player.motion.velocity.xz().length();
        self.session.lane_seconds = None;
        self.session.pack = false;
        self.session.reset = false;
        self.session.samples = default();
        files.next_auto = self.field.works.factory.ticks + PERIOD;
        report.layout = snapshot.layout;
        report.restores += 1;
        report.recovery = 0;
        Ok(format!(
            "Loaded {}   ·   Valley {}",
            label(report.slot),
            snapshot.layout + 1
        ))
    }

    fn tell(&mut self, message: Result<String, String>) {
        self.field.message_in_pack = self.session.pack;
        self.field.tell(message);
    }

    fn prompt_recovery(&mut self, backup: u8) {
        if let Some(view) = self.console.as_mut() {
            view.close();
        }
        let message = if backup == 1 {
            "Backup 1 · F10 recover · F7 cancel · Autosave paused"
        } else {
            "Backup 2 · F10 recover · F7 cancel · Autosave paused"
        };
        if self.field.message != message {
            self.tell(Ok(message.into()));
            self.field.message_until = u64::MAX;
        }
    }
}

fn label(slot: u8) -> &'static str {
    match slot {
        1 => "Slot 1",
        2 => "Slot 2",
        3 => "Slot 3",
        _ => "Auto",
    }
}

fn selected(slot: u8) -> Slot {
    if slot == 0 {
        Slot::Auto
    } else {
        Slot::Manual(slot)
    }
}

fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mut files: ResMut<Files>,
    mut report: ResMut<Report>,
    mut live: Live,
) {
    use KeyCode::{F6, F7, F9, F10};
    if let Some(event) = files.jobs.poll() {
        report.busy = false;
        let message = match event {
            Event::Saved(slot) => {
                report.saved += 1;
                if slot == Slot::Auto {
                    Ok("Autosaved   ·   F7 change slot".into())
                } else {
                    Ok(format!(
                        "Saved {}   ·   F7 change slot   ·   F9 load",
                        label(report.slot)
                    ))
                }
            }
            Event::Ready(_, snapshot, 0) => live.restore(snapshot, &mut report, &mut files),
            Event::Ready(_, snapshot, backup) => {
                files.confirmation = Some(snapshot);
                report.recovery = backup;
                live.prompt_recovery(backup);
                return;
            }
            Event::Failed(_, reason) => Err(reason),
        };
        live.tell(message);
        return;
    }
    if live.session.paused {
        return;
    }
    let request = keys.any_just_pressed([F6, F7, F9, F10]);
    // The save slot and any errors are displayed on the field HUD.
    if request && let Some(view) = live.console.as_mut() {
        view.close();
    }
    if files.jobs.busy() {
        if request {
            live.tell(Err("Save slot busy".into()));
        }
        return;
    }
    // Keep the prompt visible until recovery is confirmed or cancelled. No
    // save can rotate backups or change the selected slot during this decision.
    if files.confirmation.is_some() {
        if keys.just_pressed(F7) {
            files.confirmation = None;
            report.recovery = 0;
            live.tell(Ok(format!(
                "Recovery cancelled · {} selected",
                label(report.slot)
            )));
        } else if keys.just_pressed(F10) {
            let snapshot = files.confirmation.take().expect("pending recovery");
            let result = live.restore(snapshot, &mut report, &mut files);
            live.tell(result);
        } else {
            live.prompt_recovery(report.recovery);
        }
        return;
    }
    if keys.just_pressed(F7) {
        report.slot = (report.slot + 1) % 4;
        let slot = selected(report.slot);
        let hint = if slot == Slot::Auto {
            "F9 load"
        } else {
            "F6 save   ·   F9 load"
        };
        let message = files
            .jobs
            .info(slot)
            .map(|info| {
                let state = match info {
                    None => "empty",
                    Some(info) if info.backup > 0 => "backup",
                    Some(_) => "occupied",
                };
                format!("{}   ·   {state}   ·   {hint}", label(report.slot))
            })
            .map_err(|err| err.to_string());
        live.tell(message);
        return;
    }
    let slot = selected(report.slot);
    let ticks = live.field.works.factory.ticks;
    let started = if keys.just_pressed(F9) {
        files.jobs.load(slot)
    } else if keys.just_pressed(F6) || ticks >= files.next_auto {
        let dest = if keys.just_pressed(F6) {
            if slot == Slot::Auto {
                live.tell(Err("Auto slot   ·   F7 selects a manual slot".into()));
                return;
            }
            slot
        } else {
            files.next_auto = ticks + PERIOD;
            Slot::Auto
        };
        files.jobs.save(
            dest,
            Snapshot::capture(report.layout, &live.field, &live.valley, &live.player),
        )
    } else {
        return;
    };
    match started {
        Ok(()) => report.busy = true,
        Err(reason) => live.tell(Err(reason)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::keyboard::KeyCode::{F6, F7, F9, F10};
    use solfall_sim::{StationKind, Study};
    use std::{
        fs,
        io::ErrorKind,
        sync::atomic::{AtomicU32, Ordering},
        time::{Duration, Instant},
    };

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn rig() -> (Temp, App) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = loop {
            let path = std::env::temp_dir().join(format!(
                "solfall-shift-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break Temp(path),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        };
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Session>()
            .init_resource::<Field>()
            .init_resource::<Plant>()
            .insert_resource(Player::in_valley())
            .insert_resource(Valley::new(2));
        configure(&mut app, 2, dir.0.clone());
        (dir, app)
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        settle(app);
    }

    #[test]
    fn slot_selection_reveals_field_feedback() {
        let (_dir, mut app) = rig();
        let mut factory = solfall_sim::Factory::default();
        factory.inventory.add(Item::Wood, 4);
        let id = factory
            .place(StationKind::Workbench, solfall_sim::Tile::default())
            .unwrap();
        let mut console = solfall::console_view::ConsoleView::default();
        console.open(&factory, id).unwrap();
        app.insert_resource(console);
        tap(&mut app, F7);
        assert_eq!(app.world().resource::<Report>().slot, 2);
        assert!(
            !app.world()
                .resource::<solfall::console_view::ConsoleView>()
                .is_open()
        );
        assert!(!app.world().resource::<Field>().message.is_empty());
    }

    fn settle(app: &mut App) {
        let end = Instant::now() + Duration::from_secs(10);
        while app.world().resource::<Report>().busy {
            assert!(Instant::now() < end, "Timed out polling checkpoint");
            std::thread::yield_now();
            app.update();
        }
    }

    #[test]
    fn manual_save_restores_camera_inventory_and_a_finite_drill_claim() {
        let (_dir, mut app) = rig();
        let mut region = Valley::new(2);
        let ore = *region
            .nearest(valley::ResourceKind::Copper, Vec3::ZERO)
            .unwrap();
        region.harvest(ore.id, 7, 0);
        let mut field = Field {
            food: 431,
            wear: 7,
            remainder: 0.375,
            ..default()
        };
        for &item in Item::ALL {
            field.works.factory.inventory.add(item, 1000);
        }
        let progress = &mut field.works.factory.progress;
        progress.studies.extend(Study::ALL);
        progress.copper_trial = true;
        progress.electric_plates = 1;
        let id = field
            .works
            .place(
                &mut region,
                Area {
                    feet: ore.position + Vec3::Z * 3.,
                    ground: &|p| valley::height(p.x, p.z),
                    blocked: &crate::install::blocks_spawn,
                },
                StationKind::Drill,
                ore.position,
                2,
            )
            .unwrap();
        let mut player = Player::in_valley();
        player.motion.feet = Vec3::new(-8., 0., 4.);
        player.pitch = -0.19;
        player.yaw = 1.27;
        app.insert_resource(region)
            .insert_resource(field)
            .insert_resource(player);
        tap(&mut app, F6);
        assert_eq!(
            app.world().resource::<Report>().saved,
            1,
            "{}",
            app.world().resource::<Field>().message
        );

        let mut console = solfall::console_view::ConsoleView::default();
        console
            .open(&app.world().resource::<Field>().works.factory, id)
            .unwrap();
        app.insert_resource(console)
            .insert_resource(Valley::new(0))
            .insert_resource(Field::default())
            .insert_resource(Player::in_valley());
        app.world_mut().resource_mut::<Report>().layout = 0;
        app.world_mut().resource_mut::<Session>().pack = true;
        tap(&mut app, F9);
        let w = app.world();
        assert!(!w.resource::<solfall::console_view::ConsoleView>().is_open());
        let f = w.resource::<Field>();
        let p = w.resource::<Player>();
        let v = w.resource::<Valley>();
        assert_eq!(
            (
                w.resource::<Report>().restores,
                w.resource::<Report>().layout
            ),
            (1, 2),
            "{}",
            f.message
        );
        assert_eq!((f.food, f.wear, f.remainder), (431, 7, 0.375));
        assert_eq!(
            (p.motion.feet, p.yaw, p.pitch),
            (Vec3::new(-8., 0., 4.), 1.27, -0.19)
        );
        assert_eq!(p.prior, p.motion.feet);
        assert!(!w.resource::<Session>().pack);
        assert_eq!(v.remaining(ore.id), ore.capacity - 7);
        assert!(v.drill_site(ore.position.x, ore.position.z).is_none());
        assert_eq!(
            f.works.factory.stations[&id].deposit,
            Some((Item::RawCopper, ore.capacity - 7))
        );
        assert!(w.resource::<Plant>().marker(id).is_some());
    }

    #[test]
    fn a_pending_backup_requires_approval_and_cancellation_preserves_the_slot() {
        let (dir, mut app) = rig();
        for food in [500, 700] {
            app.world_mut().resource_mut::<Field>().food = food;
            tap(&mut app, F6);
        }
        let path = dir.0.join("manual-1.sav");
        fs::write(&path, b"broken").unwrap();
        app.world_mut().resource_mut::<Field>().food = 900;
        tap(&mut app, F9);
        assert_eq!(app.world().resource::<Report>().recovery, 1);
        app.world_mut().resource_mut::<Field>().message.clear();
        app.world_mut().resource_mut::<Field>().works.factory.ticks = PERIOD;
        tap(&mut app, F6);
        let f = app.world().resource::<Field>();
        assert_eq!(f.food, 900);
        assert!(f.message.contains("F10") && f.message.contains("F7"));
        assert!(!dir.0.join("auto.sav").exists());
        tap(&mut app, F7);
        let report = app.world().resource::<Report>();
        assert_eq!((report.slot, report.recovery, report.restores), (1, 0, 0));
        app.update();
        settle(&mut app);
        assert!(dir.0.join("auto.sav").exists());
        tap(&mut app, F9);
        tap(&mut app, F10);
        assert_eq!(app.world().resource::<Field>().food, 500);
        assert_eq!(app.world().resource::<Report>().restores, 1);
        assert_eq!(fs::read(path).unwrap(), b"broken");
    }

    #[test]
    fn automatic_slot_uses_simulation_time_and_rejects_manual_writes() {
        let (dir, mut app) = rig();
        for expected in [2, 3, 0] {
            tap(&mut app, F7);
            assert_eq!(app.world().resource::<Report>().slot, expected);
        }
        tap(&mut app, F6);
        assert!(!dir.0.join("auto.sav").exists());
        app.world_mut().resource_mut::<Field>().works.factory.ticks = PERIOD;
        app.update();
        settle(&mut app);
        assert_eq!(app.world().resource::<Report>().saved, 1);
        app.world_mut().resource_mut::<Field>().food = 0;
        tap(&mut app, F9);
        assert_eq!(app.world().resource::<Field>().food, FULL);
        app.update();
        assert!(!app.world().resource::<Report>().busy);
        tap(&mut app, F7);
        assert_eq!(app.world().resource::<Report>().slot, 1);
    }

    #[test]
    fn malformed_snapshots_leave_the_running_world_intact() {
        let (dir, mut app) = rig();
        let mut bad =
            Snapshot::capture(2, &Field::default(), &Valley::new(2), &Player::in_valley());
        bad.wear = PICK_USES;
        assert!(bad.validate().is_err());
        bad.wear = 1;
        assert!(bad.validate().is_err());
        bad.wear = 0;
        bad.food = FULL + 1;
        assert!(bad.validate().is_err());
        bad.food = FULL;
        bad.feet[0] = valley::LIMIT;
        solfall::storage::save(
            &dir.0,
            Slot::Manual(1),
            VERSION,
            &serde_json::to_vec(&bad).unwrap(),
            |_| Ok(()),
        )
        .unwrap();
        app.world_mut().resource_mut::<Field>().food = 300;
        tap(&mut app, F9);
        assert_eq!(app.world().resource::<Field>().food, 300);
        assert_eq!(app.world().resource::<Report>().restores, 0);
        assert!(app.world().resource::<Field>().message.contains("position"));
    }
}
