use super::*;
use Slot::{Auto, Manual};
use std::{
    fs,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let path = env::temp_dir().join(format!(
                "solfall-session-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }

    fn controller(&self) -> Checkpoints<u32> {
        Checkpoints::new(self.0.clone(), 1, |&coils| {
            assert_eq!(thread::current().name(), Some("solfall-checkpoint"));
            if coils > 6 {
                Err("Too many coils".into())
            } else {
                Ok(())
            }
        })
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn a_request_reserves_the_session_until_polled() {
    let dir = Temp::new();
    let mut world = bevy::prelude::World::new();
    world.insert_resource(dir.controller());
    let mut jobs = world.resource_mut::<Checkpoints<u32>>();
    assert!(!jobs.busy());
    assert!(jobs.poll().is_none());
    jobs.save(Auto, 5).unwrap();
    assert!(jobs.busy());
    assert!(jobs.save(Manual(1), 4).is_err());
    assert!(jobs.load(Auto).is_err());
    assert_eq!(jobs.info(Auto).unwrap_err().kind(), ErrorKind::WouldBlock);
    let end = Instant::now() + Duration::from_secs(10);
    let result = loop {
        if let Some(event) = jobs.poll() {
            break event;
        }
        assert!(Instant::now() < end, "Save timed out");
        thread::yield_now();
    };
    assert!(matches!(result, Event::Saved(Auto)));
    assert!(jobs.poll().is_none());
    jobs.load(Auto).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Ready(Auto, 5, 0))));
    assert!(!jobs.busy());
    assert!(jobs.info(Manual(1)).unwrap().is_none());
}

#[test]
fn all_slots_are_found_after_shutdown_and_settings_are_protected() {
    let dir = Temp::new();
    for slot in [Auto, Manual(1), Manual(2), Manual(3)] {
        let mut jobs = dir.controller();
        assert!(jobs.info(slot).unwrap().is_none());
        jobs.save(slot, 6).unwrap();
        drop(jobs);
        let mut reopened = dir.controller();
        let info = reopened.info(slot).unwrap().unwrap();
        assert_eq!(info.backup, 0);
        assert!(info.bytes > 0);
        reopened.load(slot).unwrap();
        assert!(matches!(reopened.finish(), Some(Event::Ready(s, 6, 0)) if s == slot));
    }
    let mut jobs = dir.controller();
    for slot in [Manual(0), Manual(4), Slot::Settings] {
        assert!(jobs.save(slot, 0).is_err());
        assert!(jobs.load(slot).is_err());
        assert!(jobs.info(slot).is_err());
    }
    assert!(!dir.0.join("settings.sav").exists());
}

#[test]
fn migrated_snapshots_are_validated_before_rotating_the_original() {
    let dir = Temp::new();
    storage::save(&dir.0, Auto, 1, b"[5]", |_| Ok(())).unwrap();
    let path = dir.0.join("auto.sav");
    let original = fs::read(&path).unwrap();
    let mut jobs = dir.controller().with_decoder(|bytes| {
        serde_json::from_slice(bytes)
            .or_else(|_| serde_json::from_slice::<[u32; 1]>(bytes).map(|[value]| value))
    });
    jobs.load(Auto).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Ready(Auto, 5, 0))));
    assert_eq!(fs::read(&path).unwrap(), original);
    jobs.save(Auto, 6).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Saved(Auto))));
    assert_eq!(fs::read(path.with_extension("bak1")).unwrap(), original);
    storage::save(&dir.0, Auto, 1, b"[7]", |_| Ok(())).unwrap();
    jobs.load(Auto).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Ready(Auto, 6, 1))));
}

#[test]
fn corrupt_or_missing_primary_offers_a_backup_without_writing_it_back() {
    let dir = Temp::new();
    let mut jobs = dir.controller();
    fs::write(dir.0.join("auto.tmp"), b"partial").unwrap();
    assert!(jobs.info(Auto).unwrap().is_none());
    for count in [4, 5, 6] {
        jobs.save(Auto, count).unwrap();
        assert!(matches!(jobs.finish(), Some(Event::Saved(Auto))));
    }
    let path = dir.0.join("auto.sav");
    fs::write(&path, b"broken").unwrap();
    jobs.load(Auto).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Ready(Auto, 5, 1))));
    assert_eq!(fs::read(&path).unwrap(), b"broken");
    fs::remove_file(&path).unwrap();
    fs::remove_file(dir.0.join("auto.bak1")).unwrap();
    assert_eq!(jobs.info(Auto).unwrap().unwrap().backup, 2);
    jobs.load(Auto).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Ready(Auto, 4, 2))));
    assert!(!path.exists());
}

#[test]
fn invalid_values_and_versions_preserve_the_last_good_save() {
    let dir = Temp::new();
    let mut jobs = dir.controller();
    jobs.load(Auto).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Failed(Auto, _))));
    jobs.save(Auto, 5).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Saved(Auto))));
    jobs.save(Auto, 7).unwrap();
    assert!(
        matches!(jobs.finish(), Some(Event::Failed(Auto, msg)) if msg.contains("Too many coils"))
    );
    let mut other = Checkpoints::new(dir.0.clone(), 2, |_: &u32| Ok(()));
    other.load(Auto).unwrap();
    assert!(matches!(other.finish(), Some(Event::Failed(Auto, msg)) if msg.contains("version")));
    other.save(Auto, 6).unwrap();
    assert!(matches!(other.finish(), Some(Event::Failed(Auto, _))));
    jobs.load(Auto).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Ready(Auto, 5, 0))));
}

#[test]
fn checksum_valid_but_unplayable_snapshots_offer_the_last_valid_state() {
    let dir = Temp::new();
    let mut jobs = dir.controller();
    jobs.save(Manual(1), 4).unwrap();
    assert!(matches!(jobs.finish(), Some(Event::Saved(Manual(1)))));
    for (value, backup) in [(b"8".as_slice(), 1), (b"bad JSON".as_slice(), 2)] {
        storage::save(&dir.0, Manual(1), 1, value, |_| Ok(())).unwrap();
        jobs.load(Manual(1)).unwrap();
        assert!(matches!(jobs.finish(), Some(Event::Ready(Manual(1), 4, n)) if n == backup));
    }
}

#[test]
fn demos_keep_separate_slots_settings_and_backups_even_when_portable() {
    let base = env::current_dir().unwrap();
    for (local, expected) in [
        (Some(base.clone()), base.join("Solfall")),
        (None, base.clone()),
        (Some(PathBuf::from("relative")), base.clone()),
    ] {
        let portable = || base.clone();
        assert_eq!(
            profile_root(local.clone(), portable, false),
            expected.join("saves")
        );
        assert_eq!(
            profile_root(local, portable, true),
            expected.join("demo/saves")
        );
    }
}

#[test]
fn hidden_runs_always_use_the_test_working_directory() {
    assert_eq!(root(true), env::current_dir().unwrap().join("saves"));
}

#[test]
fn smelting_resumes_at_the_committed_tick() {
    use solfall_sim::{Factory, Item, Recipe, StationKind, Tile};
    let dir = Temp::new();
    let mut jobs = Checkpoints::new(dir.0.clone(), 1, Factory::validate);
    let mut live = Factory::default();
    for &(item, amount) in StationKind::Hearth.cost() {
        live.inventory.add(item, amount);
    }
    live.inventory.add(Item::Hammer, 1);
    let id = live
        .place(StationKind::Hearth, Tile::new(2, 0, -2))
        .unwrap();
    live.select(id, Recipe::Copper).unwrap();
    for item in [Item::Coal, Item::RawCopper] {
        live.inventory.add(item, 1);
        live.insert(id, item, 1).unwrap();
    }
    for _ in 0..25 {
        live.tick();
    }
    assert!(live.stations[&id].running);
    jobs.save(Auto, live.clone()).unwrap();
    for _ in 0..100 {
        live.tick();
    }
    assert!(matches!(jobs.finish(), Some(Event::Saved(Auto))));
    jobs.load(Auto).unwrap();
    let Some(Event::Ready(Auto, mut restored, 0)) = jobs.finish() else {
        panic!("Expected the committed primary save");
    };
    assert!(restored.stations[&id].running);
    for _ in 0..100 {
        restored.tick();
    }
    assert_eq!(restored, live);
    assert_eq!(restored.stations[&id].output.get(Item::Copper), 1);
}
