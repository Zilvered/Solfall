//! Checkpoint only committed simulation ticks. Keep the current world live
//! until the entire candidate is valid and any backup has been confirmed.
mod legacy;

use super::{Field, Gameplay, HZ, PICK_USES, Player, Session, pack::layout::Layout};
use crate::{
    building::{hits_player, overlaps},
    checkpoint::{self, Checkpoints, Event, Slot},
    install::{Area, Installations, RecoveredLines},
    motion::{Motion, RADIUS},
    plant::Plant,
    site::{Ghost, Site},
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
        jobs: Checkpoints::new(root, VERSION, Snapshot::validate).with_decoder(Snapshot::decode),
        confirmation: None,
        next_auto: PERIOD,
    })
    .add_systems(
        Update,
        update
            .after(super::play)
            .before(super::guide::update)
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
    #[serde(default, deserialize_with = "read_layout")]
    pack: Layout,
    // Earlier version-one snapshots predate player-built structures.
    #[serde(default)]
    site: Site,
    // A one-time load notice. The next save contains only the current inventory.
    #[serde(skip)]
    retired_goods: bool,
    #[serde(default)]
    directed_belts: bool,
    #[serde(skip)]
    returned_belts: usize,
    #[serde(default)]
    drops: Vec<super::hands::Drop>,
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
    checked: OnceLock<(Valley, RecoveredLines)>,
}

// An invalid display preference must not prevent loading a valid factory.
fn read_layout<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Layout, D::Error> {
    let mut value = serde_json::Value::deserialize(de)?;
    legacy::clear_retired_slots(&mut value);
    let legacy = value.get("counts").is_none();
    let mut layout: Layout = serde_json::from_value(value).unwrap_or_default();
    if legacy {
        layout.migrate_references();
    }
    Ok(layout)
}

impl Snapshot {
    fn capture(layout: u8, field: &Field, valley: &Valley, player: &Player, site: &Site) -> Self {
        Self {
            layout,
            harvest: valley.state().clone(),
            works: field.works.clone(),
            pack: field.pack.layout.clone(),
            site: site.clone(),
            retired_goods: false,
            directed_belts: true,
            returned_belts: 0,
            wear: 0,
            drops: field.drops.clone(),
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
        if self.drops.len() > 512 || self.drops.iter().any(|d| !d.valid()) {
            return Err("Invalid dropped items".into());
        }
        if self.wear >= PICK_USES
            || (self.wear != 0 && self.works.factory.inventory.get(Item::Pick) == 0)
            || !(0.0..1.0).contains(&self.remainder)
        {
            return Err("Invalid pick wear or simulation time".into());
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
        if !self.drops.is_empty() {
            self.works
                .factory
                .validate_with_drops(self.drops.iter().map(|d| &d.stock))?;
        }
        let mut region = Valley::restore(self.layout, self.harvest.clone())?;
        let pieces = self.site.buildings();
        if pieces.occupies_player(feet) {
            return Err("Player intersects a building".into());
        }
        let recover = self.works.validate(
            &mut region,
            Area {
                feet,
                ground: &|p| pieces.support_height(p, valley::height(p.x, p.z)),
                blocked: &|b| crate::install::blocks_spawn(b) || pieces.intersects(b),
            },
        )?;
        let mut nearby = Vec::new();
        region.blocks(feet, 2., &mut nearby);
        if nearby.iter().any(|&b| hits_player(b, feet)) {
            return Err("Player intersects a resource".into());
        }
        self.site
            .validate(&self.works.factory, valley::height, |b| {
                // works.validate already checked every station and run
                // against these pieces, including older support layouts.
                if crate::install::blocks_spawn(b)
                    || super::construction::reserved_seam(&self.works, &region, b)
                {
                    return true;
                }
                // Match the preview's solid-resource test, including outcrops that
                // are normally hidden by a drill and may return when it is removed.
                nearby.clear();
                let centre = (b.min + b.max) * 0.5;
                region.blocks(centre, b.max.xz().distance(centre.xz()), &mut nearby);
                nearby.iter().any(|&other| overlaps(b, other))
            })
            .map_err(|err| err.to_string())?;
        let _ = self.checked.set((region, recover));
        Ok(())
    }
}

#[derive(SystemParam)]
struct Live<'w> {
    console: Option<ResMut<'w, solfall::console_view::ConsoleView>>,
    field: ResMut<'w, Field>,
    valley: ResMut<'w, Valley>,
    plant: ResMut<'w, Plant>,
    site: ResMut<'w, Site>,
    ghost: ResMut<'w, Ghost>,
    player: ResMut<'w, Player>,
    session: ResMut<'w, Session>,
}

impl Live<'_> {
    fn restore(
        &mut self,
        mut snapshot: Snapshot,
        report: &mut Report,
        files: &mut Files,
    ) -> Result<String, String> {
        let (region, recover) = snapshot
            .checked
            .into_inner()
            .ok_or("Save validation incomplete")?;
        // A past route may now hit the side of a building or share a
        // socket. Return only those sections on the validated, in-memory
        // copy, before reconciling the pack or replacing the live world.
        for &(from, to, kind) in &recover {
            snapshot.works.factory.disconnect(from, to, kind)?;
        }
        // Valley restoration also discards changes to retired food nodes.
        let notice = if !recover.is_empty() && snapshot.returned_belts != 0 {
            "   ·   Old belts, cargo and blocked lines returned to pack"
        } else if !recover.is_empty() {
            "   ·   Blocked pipe or cable sections returned to pack"
        } else if snapshot.returned_belts != 0 {
            "   ·   Old conveyors and cargo returned to pack"
        } else if snapshot.retired_goods || region.state() != &snapshot.harvest {
            "   ·   Food removed"
        } else {
            ""
        };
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
        self.ghost.clear();
        *self.site = snapshot.site;
        self.plant.clear();
        if let Some(view) = self.console.as_mut() {
            view.close();
        }
        super::vents::refresh(&mut snapshot.works, self.site.buildings());
        snapshot.works.sync(&mut self.plant);
        let mut layout = snapshot.pack;
        layout.reconcile(&snapshot.works.factory.inventory);
        if snapshot.wear != 0
            && let Some(i) = layout.find(Item::Pick)
        {
            layout.damage(i, snapshot.wear);
        }
        *self.field = Field {
            works: snapshot.works,
            drops: snapshot.drops,
            remainder: snapshot.remainder,
            revision: self.field.revision,
            ..default()
        };
        self.field.pack.layout = layout;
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
            "Loaded {}   ·   Valley {}{notice}",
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
            Snapshot::capture(
                report.layout,
                &live.field,
                &live.valley,
                &live.player,
                &live.site,
            ),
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
    mod migration;
    mod valley_load;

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
            .init_resource::<Site>()
            .init_resource::<Ghost>()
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
        let factory = field.works.factory.clone();
        field.pack.layout.reconcile(&factory.inventory);
        assert!(field.pack.layout.move_slot(0, 59));
        field.pack.layout.toggle_lock(59);
        let pick = field.pack.layout.find(Item::Pick).unwrap();
        let slot = super::super::pack::layout::BAR + 9;
        assert!(field.pack.layout.move_slot(pick, slot));
        field.pack.layout.damage(slot, 7);
        field.pack.layout.pinned = Some(solfall_sim::Recipe::Pick);
        let layout = field.pack.layout.clone();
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
        assert_eq!((f.pack.layout.wear(slot), f.remainder), (7, 0.375));
        assert_eq!(f.message, "Loaded Slot 1   ·   Valley 3");
        assert_eq!(
            (p.motion.feet, p.yaw, p.pitch),
            (Vec3::new(-8., 0., 4.), 1.27, -0.19)
        );
        assert_eq!(f.works.factory, factory);
        assert_eq!(f.pack.layout, layout);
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
        for remainder in [0.125, 0.5] {
            app.world_mut().resource_mut::<Field>().remainder = remainder;
            tap(&mut app, F6);
        }
        let path = dir.0.join("manual-1.sav");
        fs::write(&path, b"broken").unwrap();
        app.world_mut().resource_mut::<Field>().remainder = 0.75;
        tap(&mut app, F9);
        assert_eq!(app.world().resource::<Report>().recovery, 1);
        app.world_mut().resource_mut::<Field>().message.clear();
        app.world_mut().resource_mut::<Field>().works.factory.ticks = PERIOD;
        tap(&mut app, F6);
        let f = app.world().resource::<Field>();
        assert_eq!(f.remainder, 0.75);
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
        assert_eq!(app.world().resource::<Field>().remainder, 0.125);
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
        app.world_mut().resource_mut::<Field>().works.factory.ticks = 0;
        tap(&mut app, F9);
        assert_eq!(app.world().resource::<Field>().works.factory.ticks, PERIOD);
        app.update();
        assert!(!app.world().resource::<Report>().busy);
        tap(&mut app, F7);
        assert_eq!(app.world().resource::<Report>().slot, 1);
    }

    #[test]
    fn malformed_snapshots_leave_the_running_world_intact() {
        let (dir, mut app) = rig();
        let mut bad = Snapshot::capture(
            2,
            &Field::default(),
            &Valley::new(2),
            &Player::in_valley(),
            &Site::default(),
        );
        bad.wear = PICK_USES;
        assert!(bad.validate().is_err());
        bad.wear = 1;
        assert!(bad.validate().is_err());
        bad.wear = 0;
        bad.remainder = 1.;
        assert!(bad.validate().is_err());
        bad.remainder = 0.;
        bad.feet[0] = valley::LIMIT;
        solfall::storage::save(
            &dir.0,
            Slot::Manual(1),
            VERSION,
            &serde_json::to_vec(&bad).unwrap(),
            |_| Ok(()),
        )
        .unwrap();
        app.world_mut().resource_mut::<Field>().remainder = 0.25;
        tap(&mut app, F9);
        assert_eq!(app.world().resource::<Field>().remainder, 0.25);
        assert_eq!(app.world().resource::<Report>().restores, 0);
        assert!(app.world().resource::<Field>().message.contains("position"));
    }

    fn deck(field: &mut Field, x: i32, z: i32) -> Site {
        use crate::building::{Finish, Plan, Shape};
        let mut site = Site::default();
        let plan = Plan::new(Shape::Foundation, Finish::Timber, x, 1, z, 0);
        for (item, amount) in crate::site::bill(&plan) {
            field.works.factory.inventory.add(item, amount);
        }
        site.place(
            &mut field.works.factory,
            plan,
            valley::height,
            Vec3::new(-30., 0., 4.),
            |_| false,
        )
        .unwrap();
        site
    }

    #[test]
    fn raised_workshop_and_mid_smelt_progress_restore_without_a_second_charge() {
        use solfall_sim::Recipe;
        let (_dir, mut app) = rig();
        let mut field = Field::default();
        let site = deck(&mut field, -8, 0);
        let mut valley = Valley::new(2);
        let base = Vec3::new(-16., 1., 0.);
        let area = Area {
            feet: base + Vec3::Z * 3.,
            ground: &|p| site.buildings().support_height(p, valley::height(p.x, p.z)),
            blocked: &|b| crate::install::blocks_spawn(b) || site.buildings().intersects(b),
        };
        for &(item, count) in StationKind::Hearth.cost() {
            field.works.factory.inventory.add(item, count);
        }
        let id = field
            .works
            .place(&mut valley, area, StationKind::Hearth, base, 1)
            .unwrap();
        let factory = &mut field.works.factory;
        factory.select(id, Recipe::Copper).unwrap();
        for item in [Item::Coal, Item::RawCopper] {
            factory.inventory.add(item, 1);
            factory.insert(id, item, 1).unwrap();
        }
        for _ in 0..35 {
            field.works.tick(&mut valley);
        }
        assert!(field.works.factory.stations[&id].running);
        let before = field.works.clone();
        app.insert_resource(field)
            .insert_resource(valley)
            .insert_resource(site.clone());
        tap(&mut app, F6);
        assert_eq!(
            app.world().resource::<Report>().saved,
            1,
            "{}",
            app.world().resource::<Field>().message
        );
        app.insert_resource(Site::default())
            .insert_resource(Field::default());
        tap(&mut app, F9);
        let loaded = app.world().resource::<Site>();
        assert_eq!(loaded, &site);
        assert_ne!(loaded.generation(), site.generation());
        let mut field = app.world_mut().resource_mut::<Field>();
        assert_eq!(field.works, before);
        assert_eq!(field.works.pose(id), Some((base, 1)));
        for _ in 0..100 {
            field.works.factory.tick();
        }
        assert_eq!(
            field.works.factory.stations[&id].output.get(Item::Copper),
            1
        );
    }

    #[test]
    fn restore_rejects_blocked_spawn_embedded_player_and_covered_outcrop() {
        for (x, z) in [(0, 0), (-8, 0), (-4, -7)] {
            let mut field = Field::default();
            let site = deck(&mut field, x, z);
            let mut player = Player::in_valley();
            player.motion.feet = Vec3::new(-16., 0., 0.);
            let bad = Snapshot::capture(0, &field, &Valley::new(0), &player, &site);
            assert!(
                bad.validate().is_err(),
                "Unexpectedly allowed obstruction at ({x}, {z})"
            );
        }
    }

    #[test]
    fn missing_or_malformed_pack_rebuilds_from_saved_inventory() {
        let (dir, mut app) = rig();
        let mut field = Field::default();
        field.works.factory.inventory.add(Item::Wood, 7);
        let mut data = serde_json::to_value(Snapshot::capture(
            2,
            &field,
            &Valley::new(2),
            &Player::in_valley(),
            &Site::default(),
        ))
        .unwrap();
        data.as_object_mut().unwrap().remove("pack");
        for restores in 1..=2 {
            solfall::storage::save(
                &dir.0,
                Slot::Manual(1),
                VERSION,
                &serde_json::to_vec(&data).unwrap(),
                |bytes| Ok(serde_json::from_slice::<Snapshot>(bytes)?),
            )
            .unwrap();
            app.insert_resource(Field::default());
            tap(&mut app, F9);
            assert_eq!(app.world().resource::<Report>().restores, restores);
            let restored = app.world().resource::<Field>();
            assert_eq!(
                restored.works.factory.inventory,
                field.works.factory.inventory
            );
            assert_eq!(restored.pack.layout.item(0), Some(Item::Wood));
            data["pack"] = serde_json::json!({"slots": ["UnknownItem"]});
        }
    }

    #[test]
    fn preconstruction_snapshots_still_load_into_an_empty_site() {
        let mut data = serde_json::to_value(Snapshot::capture(
            2,
            &Field::default(),
            &Valley::new(2),
            &Player::in_valley(),
            &Site::default(),
        ))
        .unwrap();
        data.as_object_mut().unwrap().remove("site");
        let snapshot: Snapshot = serde_json::from_value(data).unwrap();
        snapshot.validate().unwrap();
        assert_eq!(snapshot.site.buildings().iter().len(), 0);
    }
}
