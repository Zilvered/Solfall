//! Checkpoint only committed simulation ticks. Keep the current world live
//! until the entire candidate is valid and any backup has been confirmed.
pub mod launch;
mod legacy;
pub mod paused;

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
    pub machine_tour: bool,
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
    // The title swaps these only while both workers are idle.
    alternate: Option<Checkpoints<Snapshot>>,
    confirmation: Option<Snapshot>,
    next_auto: u64,
}

pub fn install(app: &mut App, layout: u8, hidden: bool) {
    configure(app, layout, checkpoint::root(hidden));
}

fn configure(app: &mut App, layout: u8, root: PathBuf) {
    // Validate before the worker offers a backup or changes a running valley.
    let validate: fn(&Snapshot) -> Result<(), String> =
        if app.world().resource::<Field>().works.factory.is_demo() {
            |s| s.validate_for(true)
        } else {
            |s| s.validate_for(false)
        };
    let alternate = (cfg!(feature = "machine-tour")
        && app.world().resource::<Field>().works.factory.is_demo())
    .then(|| {
        Checkpoints::new(root.join("machine-tour"), VERSION, Snapshot::validate_tour)
            .with_decoder(Snapshot::decode)
    });
    app.insert_resource(Report {
        slot: 1,
        machine_tour: false,
        layout,
        busy: false,
        saved: 0,
        restores: 0,
        recovery: 0,
    })
    .init_resource::<paused::Desk>()
    .insert_resource(Files {
        alternate,
        jobs: Checkpoints::new(root, VERSION, validate).with_decoder(Snapshot::decode),
        confirmation: None,
        next_auto: PERIOD,
    })
    .add_systems(
        Update,
        launch::update.run_if(resource_exists::<launch::Gateway>),
    )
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    machine_tour: bool,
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
    #[serde(default)]
    extended_tool_life: bool,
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
            machine_tour: field.machine_tour,
            harvest: valley.state().clone(),
            works: field.works.clone(),
            pack: field.pack.layout.clone(),
            site: site.clone(),
            retired_goods: false,
            directed_belts: true,
            returned_belts: 0,
            extended_tool_life: true,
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

    fn validate_tour(&self) -> Result<(), String> {
        if !self.machine_tour || self.works.factory.is_demo() || self.layout != 0 {
            return Err("Choose a Machine tour save".into());
        }
        self.validate()
    }

    fn validate_for(&self, demo: bool) -> Result<(), String> {
        if self.machine_tour {
            return Err("Open this save from Machine tour".into());
        }
        let f = &self.works.factory;
        if demo != f.is_demo() {
            return Err("The demo and full game use separate saves".into());
        }
        if demo && (self.pack.pinned.is_some_and(|recipe| !f.allows_recipe(recipe))
            || self.pack.shortcuts.iter().flatten().any(|&item| !f.allows_item(item))
            || self.pack.builds.iter().flatten().any(|b| {
                matches!(b, super::build_menu::Blueprint::Station(kind) if !f.allows_station(*kind))
            })) {
            return Err("This shortcut requires the full game".into());
        }
        self.validate()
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
        // Upgrade old finite deep claims only after the entire save passed
        // validation. Surface seams keep their exact remaining stock.
        for (&id, &seam) in &snapshot.works.deposits {
            let drill = snapshot.works.factory.stations.get_mut(&id).unwrap();
            drill.deposit.as_mut().unwrap().1 = region.drill_reserve(seam);
        }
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

        let mut field = Field {
            machine_tour: snapshot.machine_tour,
            works: snapshot.works,
            drops: snapshot.drops,
            remainder: snapshot.remainder,
            revision: self.field.revision,
            ..default()
        };
        field.pack.layout = snapshot.pack;
        field.pack.layout.reconcile(&field.works.factory.inventory);
        if snapshot.wear != 0
            && let Some(i) = field.pack.layout.find(Item::Pick)
        {
            field.pack.layout.damage(i, snapshot.wear);
        }
        self.enter(field, region, player, snapshot.site, files);
        report.layout = snapshot.layout;
        report.restores += 1;
        report.recovery = 0;
        Ok(format!(
            "Loaded {}   ·   Valley {}{notice}",
            label(report.slot),
            snapshot.layout + 1
        ))
    }

    // Commit only after validation and any recovery confirmation. Keep the
    // player's app settings when replacing the world or starting a new one.
    fn enter(
        &mut self,
        mut field: Field,
        region: Valley,
        player: Player,
        site: Site,
        files: &mut Files,
    ) {
        self.ghost.clear();
        *self.site = site;
        self.plant.clear();
        if let Some(view) = self.console.as_mut() {
            view.close();
        }
        super::vents::refresh(&mut field.works, self.site.buildings());
        field.works.sync(&mut self.plant);
        *self.field = field;
        *self.valley = region;
        *self.player = player;
        self.session.position = self.player.motion.feet;
        self.session.grounded = self.player.motion.grounded;
        self.session.speed = self.player.motion.velocity.xz().length();
        self.session.lane_seconds = None;
        self.session.pack = false;
        self.session.reset = false;
        self.session.samples = default();
        files.next_auto = self.field.works.factory.ticks + PERIOD;
    }

    fn capture(&self, layout: u8) -> Snapshot {
        Snapshot::capture(layout, &self.field, &self.valley, &self.player, &self.site)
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
    mut desk: ResMut<paused::Desk>,
) {
    use KeyCode::{F6, F7, F9, F10};
    // Consume requests before polling. A click made while a previous job was
    // busy cannot start a new write on the frame that job completes.
    if let Some(request) = desk.request {
        desk.request = None;
        if desk.phase != paused::Phase::Saving {
            desk.submit(request, &live, &mut files, &mut report);
            if desk.phase == paused::Phase::Saving {
                return;
            }
        }
    }
    if let Some(event) = files.jobs.poll() {
        report.busy = false;
        let message = match event {
            Event::Saved(slot) => {
                report.saved += 1;
                if desk.phase == paused::Phase::Saving
                    && let Slot::Manual(n) = slot
                {
                    report.slot = n;
                    desk.finish(Ok(n));
                    return;
                }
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
            Event::Failed(Slot::Manual(_), reason) if desk.phase == paused::Phase::Saving => {
                desk.finish(Err(reason));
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
        files.jobs.save(dest, live.capture(report.layout))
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
    use launch::{Gateway, Phase, Request};
    use paused::{
        Desk, Phase as SavePhase,
        Request::{Save, Scan},
    };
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

    fn title(app: &mut App) {
        app.configure_sets(
            Update,
            Gameplay.run_if(|gate: Option<Res<Gateway>>| gate.is_none()),
        )
        .init_resource::<Gateway>();
        app.update();
        assert_eq!(app.world().resource::<Gateway>().phase, Phase::Ready);
    }

    fn request(app: &mut App, request: Request) -> Phase {
        app.world_mut().resource_mut::<Gateway>().request = Some(request);
        app.update();
        settle(app);
        app.world().resource::<Gateway>().phase
    }

    #[test]
    fn demo_saves_refuse_cross_edition_loads_and_late_shortcuts() {
        use super::super::build_menu::Blueprint;
        use solfall_sim::{Recipe, StationKind};
        let snapshot = |demo| {
            Snapshot::capture(
                0,
                &Field::new_shift(demo),
                &Valley::new(0),
                &Player::in_valley(),
                &Site::default(),
            )
        };
        assert!(snapshot(false).validate_for(true).is_err());
        let mut demo = snapshot(true);
        assert!(demo.validate_for(false).is_err());
        demo.pack.pinned = Some(Recipe::GreenSample);
        assert!(demo.validate_for(true).is_err());
        demo.pack.pinned = None;
        demo.pack.builds[0] = Some(Blueprint::Station(StationKind::Drill));
        assert!(demo.validate_for(true).is_err());
        demo.pack.builds[0] = Some(Blueprint::Station(StationKind::Bender));
        demo.validate_for(true).unwrap();
    }

    #[test]
    fn tour_saves_are_exclusive_to_the_tour_and_its_terrain() {
        let (field, valley, player) = super::super::tour::build().unwrap();
        let mut save = Snapshot::capture(0, &field, &valley, &player, &Site::default());
        assert!(save.validate_for(true).is_err());
        assert!(save.validate_for(false).is_err());
        save.validate_tour().unwrap();
        save.layout = 1;
        assert!(save.validate_tour().is_err());
        for demo in [true, false] {
            let mut ordinary = Snapshot::capture(
                0,
                &Field::new_shift(demo),
                &Valley::new(0),
                &Player::in_valley(),
                &Site::default(),
            );
            assert!(ordinary.validate_tour().is_err());
            ordinary.validate_for(demo).unwrap();
            if demo {
                ordinary.machine_tour = true;
                assert!(ordinary.validate_tour().is_err());
            }
        }
    }

    #[test]
    fn new_shift_rechecks_changed_files_before_committing_to_a_slot() {
        for name in ["manual-1.sav", "auto.sav"] {
            let (dir, mut app) = rig();
            title(&mut app);
            let original = app.world().resource::<Report>().layout;
            let path = dir.0.join(name);
            fs::write(&path, b"another workshop").unwrap();
            let next = Request::New(1, (original + 1) % 3);
            assert_eq!(request(&mut app, next), Phase::Ready);
            assert!(app.world().resource::<Gateway>().error.contains("changed"));
            assert_eq!(app.world().resource::<Report>().layout, original);
            assert_eq!(fs::read(path).unwrap(), b"another workshop");
        }
    }

    #[test]
    fn launch_new_resets_each_valley_and_defers_writing_until_f6() {
        for layout in 0..=2 {
            let (dir, mut app) = rig();
            let slot = layout + 1;
            let manual = dir.0.join(format!("manual-{slot}.sav"));
            let auto = dir.0.join("auto.sav");
            fs::write(&auto, b"existing auto").unwrap();
            app.world_mut()
                .resource_mut::<Session>()
                .mix
                .footstep_volume = 0.17;
            app.world_mut().resource_mut::<Field>().works.factory.ticks = PERIOD;
            app.world_mut().resource_mut::<Player>().yaw = 1.;
            title(&mut app);
            assert_eq!(
                request(&mut app, Request::New(slot, layout)),
                Phase::Entering
            );
            let world = app.world();
            let report = world.resource::<Report>();
            assert_eq!((report.slot, report.layout), (slot, layout));
            assert_eq!((report.saved, report.restores), (0, 0));
            assert_eq!(
                world.resource::<Valley>().state(),
                Valley::new(layout).state()
            );
            assert_eq!(world.resource::<Field>().works.factory.ticks, 0);
            assert_eq!(world.resource::<Player>().yaw, Player::in_valley().yaw);
            assert_eq!(world.resource::<Session>().mix.footstep_volume, 0.17);
            assert_eq!(world.resource::<Files>().next_auto, PERIOD);
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
            assert_eq!(fs::read(&auto).unwrap(), b"existing auto");
            app.world_mut().remove_resource::<Gateway>();
            tap(&mut app, F6);
            assert!(manual.is_file());
            assert_eq!(fs::read(&auto).unwrap(), b"existing auto");
        }
    }

    #[test]
    fn launch_preserves_live_state_on_errors_then_continues_auto_as_read_only_for_f6() {
        let (dir, mut app) = rig();
        app.world_mut().resource_mut::<Field>().works.factory.ticks = PERIOD;
        app.update();
        settle(&mut app);
        let auto = dir.0.join("auto.sav");
        let original = fs::read(&auto).unwrap();
        fs::write(dir.0.join("manual-1.sav"), b"broken").unwrap();
        fs::create_dir(dir.0.join("manual-3.sav")).unwrap();
        app.world_mut().resource_mut::<Field>().works.factory.ticks = 7;
        title(&mut app);
        let slots = &app.world().resource::<Gateway>().slots;
        assert!(matches!(slots[0], Ok(Some(_))));
        assert!(matches!(slots[1], Ok(Some(_))));
        assert!(matches!(slots[2], Ok(None)));
        assert!(slots[3].is_err());
        for invalid in [
            Request::New(0, 0),
            Request::New(1, 3),
            Request::New(3, 0),
            Request::Load(4),
            Request::Load(1),
        ] {
            assert_eq!(request(&mut app, invalid), Phase::Ready);
            assert!(!app.world().resource::<Gateway>().error.is_empty());
            assert_eq!(app.world().resource::<Field>().works.factory.ticks, 7);
            assert_eq!(app.world().resource::<Report>().restores, 0);
        }
        assert_eq!(request(&mut app, Request::Load(0)), Phase::Entering);
        let report = app.world().resource::<Report>();
        assert_eq!((report.slot, report.restores), (0, 1));
        assert!(app.world().resource::<Gateway>().error.is_empty());
        assert_eq!(app.world().resource::<Field>().works.factory.ticks, PERIOD);
        assert_eq!(app.world().resource::<Files>().next_auto, 2 * PERIOD);
        app.world_mut().remove_resource::<Gateway>();
        tap(&mut app, F6);
        assert_eq!(app.world().resource::<Report>().saved, 1);
        assert_eq!(fs::read(auto).unwrap(), original);
    }

    #[test]
    fn launch_requires_fresh_confirmation_for_a_backup_even_after_cancellation() {
        let (dir, mut app) = rig();
        for remainder in [0.125, 0.5, 0.625] {
            app.world_mut().resource_mut::<Field>().remainder = remainder;
            tap(&mut app, F6);
        }
        let path = dir.0.join("manual-1.sav");
        fs::write(&path, b"broken").unwrap();
        fs::write(path.with_extension("bak1"), b"also broken").unwrap();
        app.world_mut().resource_mut::<Field>().remainder = 0.75;
        title(&mut app);
        app.world_mut().resource_mut::<Gateway>().request = Some(Request::Load(1));
        app.update();
        assert_eq!(app.world().resource::<Gateway>().phase, Phase::Loading);
        // An early click during loading must not authorize a future prompt.
        assert_eq!(request(&mut app, Request::Recover), Phase::Recovery(2));
        assert_eq!(request(&mut app, Request::Cancel), Phase::Ready);
        assert!(app.world().resource::<Files>().confirmation.is_none());
        assert_eq!(app.world().resource::<Report>().recovery, 0);
        assert_eq!(request(&mut app, Request::Load(1)), Phase::Recovery(2));
        assert_eq!(app.world().resource::<Report>().restores, 0);
        assert_eq!(app.world().resource::<Field>().remainder, 0.75);
        assert_eq!(request(&mut app, Request::Recover), Phase::Entering);
        assert_eq!(app.world().resource::<Field>().remainder, 0.125);
        assert_eq!(app.world().resource::<Report>().restores, 1);
        assert_eq!(fs::read(path).unwrap(), b"broken");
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

    fn pause_request(app: &mut App, request: paused::Request) -> SavePhase {
        app.world_mut().resource_mut::<Desk>().request = Some(request);
        app.update();
        app.world().resource::<Desk>().phase
    }

    #[test]
    fn paused_save_commits_the_selected_slot_once_and_keeps_simulation_time() {
        let (dir, mut app) = rig();
        app.world_mut().resource_mut::<Session>().paused = true;
        app.world_mut().resource_mut::<Field>().works.factory.ticks = PERIOD;
        assert_eq!(pause_request(&mut app, Scan), SavePhase::Ready);
        app.update();
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
        assert_eq!(pause_request(&mut app, Save(2)), SavePhase::Saving);
        let report = app.world().resource::<Report>();
        assert!(report.busy);
        assert_eq!((report.slot, report.saved), (1, 0));
        // A second click during the write must not queue another snapshot.
        pause_request(&mut app, Save(3));
        settle(&mut app);
        assert_eq!(app.world().resource::<Desk>().phase, SavePhase::Saved);
        let path = dir.0.join("manual-2.sav");
        let original = fs::read(&path).unwrap();
        assert!(!dir.0.join("manual-3.sav").exists());
        app.world_mut().resource_mut::<Field>().remainder = 0.375;
        assert_eq!(pause_request(&mut app, Scan), SavePhase::Ready);
        assert!(matches!(
            app.world().resource::<Desk>().slots[1],
            Ok(Some(_))
        ));
        assert_eq!(pause_request(&mut app, Save(2)), SavePhase::Saving);
        settle(&mut app);
        assert_eq!(fs::read(path.with_extension("bak1")).unwrap(), original);
        assert_ne!(fs::read(path).unwrap(), original);
        let report = app.world().resource::<Report>();
        assert_eq!((report.slot, report.saved), (2, 2));
        assert!(app.world().resource::<Session>().paused);
        assert_eq!(app.world().resource::<Field>().works.factory.ticks, PERIOD);
        assert_eq!(app.world().resource::<Files>().next_auto, PERIOD);
        assert!(!dir.0.join("auto.sav").exists());
    }

    #[test]
    fn paused_save_requires_a_fresh_readable_manual_slot() {
        let (dir, mut app) = rig();
        app.world_mut().resource_mut::<Session>().paused = true;
        assert_eq!(pause_request(&mut app, Save(1)), SavePhase::Failed);
        for slot in [0, 4] {
            pause_request(&mut app, Scan);
            assert_eq!(pause_request(&mut app, Save(slot)), SavePhase::Failed);
        }
        pause_request(&mut app, Scan);
        app.world_mut().resource_mut::<Session>().title = true;
        assert_eq!(pause_request(&mut app, Save(1)), SavePhase::Failed);
        app.world_mut().resource_mut::<Session>().title = false;
        pause_request(&mut app, Scan);
        app.world_mut().resource_mut::<Session>().paused = false;
        assert_eq!(pause_request(&mut app, Save(1)), SavePhase::Failed);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
        app.world_mut().resource_mut::<Session>().paused = true;
        fs::create_dir(dir.0.join("manual-1.sav")).unwrap();
        pause_request(&mut app, Scan);
        assert!(app.world().resource::<Desk>().slots[0].is_err());
        assert_eq!(pause_request(&mut app, Save(1)), SavePhase::Failed);
        for file in ["manual-3.bak2", "manual-3.bak1", "manual-3.sav"] {
            pause_request(&mut app, Scan);
            let scanned = app.world().resource::<Desk>().slots[2].clone();
            let path = dir.0.join(file);
            fs::write(&path, b"another shift").unwrap();
            assert_eq!(pause_request(&mut app, Save(3)), SavePhase::Saving);
            settle(&mut app);
            let desk = app.world().resource::<Desk>();
            assert_eq!(desk.phase, SavePhase::Failed);
            assert!(desk.message.contains("changed"));
            assert_eq!(desk.slots[2], scanned);
            assert_eq!(fs::read(path).unwrap(), b"another shift");
        }
        assert_eq!(app.world().resource::<Report>().saved, 0);
    }

    #[test]
    fn paused_save_failure_preserves_the_previous_file_and_selection() {
        let (dir, mut app) = rig();
        tap(&mut app, F6);
        let path = dir.0.join("manual-1.sav");
        let original = fs::read(&path).unwrap();
        tap(&mut app, F7);
        app.world_mut().resource_mut::<Session>().paused = true;
        // Invalid simulation time is rejected by the real checkpoint worker.
        app.world_mut().resource_mut::<Field>().remainder = 1.;
        pause_request(&mut app, Scan);
        assert_eq!(pause_request(&mut app, Save(1)), SavePhase::Saving);
        settle(&mut app);
        let desk = app.world().resource::<Desk>();
        assert_eq!(desk.phase, SavePhase::Failed);
        assert!(!desk.message.is_empty());
        let report = app.world().resource::<Report>();
        assert_eq!((report.slot, report.saved, report.busy), (2, 1, false));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!path.with_extension("bak1").exists());
    }

    #[test]
    fn paused_save_defers_to_pending_auto_load_and_recovery() {
        let (dir, mut app) = rig();
        tap(&mut app, F6);
        let path = dir.0.join("manual-1.sav");
        fs::rename(&path, path.with_extension("bak1")).unwrap();
        app.world_mut().resource_mut::<Field>().works.factory.ticks = PERIOD;
        app.update();
        app.world_mut().resource_mut::<Session>().paused = true;
        assert_eq!(pause_request(&mut app, Scan), SavePhase::Failed);
        settle(&mut app);
        assert!(dir.0.join("auto.sav").is_file());
        assert_eq!(app.world().resource::<Report>().saved, 2);
        pause_request(&mut app, Scan);
        app.world_mut().resource_mut::<Session>().paused = false;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(F9);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut().resource_mut::<Session>().paused = true;
        assert_eq!(pause_request(&mut app, Save(2)), SavePhase::Failed);
        settle(&mut app);
        assert_eq!(app.world().resource::<Report>().recovery, 1);
        assert_eq!(pause_request(&mut app, Scan), SavePhase::Failed);
        assert!(!dir.0.join("manual-2.sav").exists());
        app.world_mut().resource_mut::<Session>().paused = false;
        tap(&mut app, F10);
        assert_eq!(app.world().resource::<Report>().restores, 1);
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
