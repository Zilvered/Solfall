use super::*;
use Slot::{Auto, Manual, Settings};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("solfall-save-{}-{id}", std::process::id()));
            match fs::create_dir(&dir) {
                Ok(()) => return Self(dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("Cannot create test directory: {err}"),
            }
        }
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

// A stand-in for the game's decoder and campaign invariants.
fn coils(bytes: &[u8]) -> io::Result<u8> {
    match bytes {
        [n @ 0..=6] => Ok(*n),
        _ => Err(Error::new(ErrorKind::InvalidData, "Invalid coil count")),
    }
}

#[test]
fn autosave_settings_and_manual_slots_are_independent() {
    let dir = Temp::new();
    let root = dir.0.join("new player");
    let slots = [Auto, Manual(1), Manual(2), Manual(3), Settings];
    for (i, slot) in slots.into_iter().enumerate() {
        assert_eq!(
            load(&root, slot, 1, coils).unwrap_err().kind(),
            ErrorKind::NotFound
        );
        save(&root, slot, 1, &[i as u8], coils).unwrap();
    }
    for (i, slot) in slots.into_iter().enumerate() {
        let state = load(&root, slot, 1, coils).unwrap();
        assert_eq!((state.backup, state.value), (0, i as u8));
    }
    for slot in [Manual(0), Manual(4)] {
        assert_eq!(
            save(&root, slot, 1, &[0], coils).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }
}

#[test]
fn restart_at_five_coils_then_recover_the_two_latest_backups() {
    let dir = Temp::new();
    let root = &dir.0;
    for n in 0..=5 {
        save(root, Auto, 1, &[n], coils).unwrap();
    }
    let state = load(root, Auto, 1, coils).unwrap();
    assert_eq!((state.backup, state.value), (0, 5));
    save(root, Auto, 1, &[state.value + 1], coils).unwrap();

    let path = Auto.path(root).unwrap();
    let mut broken = fs::read(&path).unwrap();
    *broken.last_mut().unwrap() ^= 1;
    fs::write(&path, &broken).unwrap();
    let offer = load(root, Auto, 1, coils).unwrap();
    assert_eq!((offer.backup, offer.value), (1, 5));
    assert_eq!(fs::read(&path).unwrap(), broken, "No automatic repair");

    fs::write(path.with_extension("bak1"), b"short").unwrap();
    let offer = load(root, Auto, 1, coils).unwrap();
    assert_eq!((offer.backup, offer.value), (2, 4));
    save(root, Auto, 1, &[offer.value], coils).unwrap();
    save(root, Auto, 1, &[5], coils).unwrap();
    assert_eq!(load(root, Auto, 1, coils).unwrap().value, 5);
    // Saving over a damaged primary and then a damaged backup must preserve
    // the last verified copy, even if the two new files are both lost.
    fs::remove_file(&path).unwrap();
    fs::remove_file(path.with_extension("bak1")).unwrap();
    assert_eq!(load(root, Auto, 1, coils).unwrap().value, 4);
}

#[test]
fn game_validation_rejects_bad_writes_and_skips_bad_snapshots() {
    let dir = Temp::new();
    let root = &dir.0;
    save(root, Auto, 1, &[3], coils).unwrap();
    save(root, Auto, 1, &[4], coils).unwrap();
    assert_eq!(
        save(root, Auto, 1, &[7], coils).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
    assert_eq!(load(root, Auto, 1, coils).unwrap().value, 4);
    // Simulate a previous build that accepted a logically impossible order.
    save(root, Auto, 1, &[99], |_| Ok(())).unwrap();
    let offer = load(root, Auto, 1, coils).unwrap();
    assert_eq!((offer.backup, offer.value), (1, 4));
    save(root, Auto, 1, &[5], coils).unwrap();
    fs::remove_file(Auto.path(root).unwrap()).unwrap();
    let offer = load(root, Auto, 1, coils).unwrap();
    assert_eq!((offer.backup, offer.value), (1, 4));
}

#[test]
fn version_mismatch_blocks_loading_and_overwriting() {
    let dir = Temp::new();
    let root = &dir.0;
    save(root, Manual(2), 12, &[5], coils).unwrap();
    let err = load(root, Manual(2), 3, coils).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);
    assert!(err.to_string().contains("12"));
    assert_eq!(
        save(root, Manual(2), 3, &[0], coils).unwrap_err().kind(),
        ErrorKind::Unsupported
    );
    assert_eq!(load(root, Manual(2), 12, coils).unwrap().value, 5);
}

#[test]
fn incompatible_recovery_is_protected_even_when_newer_files_are_missing_or_corrupt() {
    for backup in [1, 2] {
        for broken in [false, true] {
            let dir = Temp::new();
            let root = &dir.0;
            let path = Auto.path(root).unwrap();
            save(root, Auto, 12, &[5], coils).unwrap();
            fs::rename(&path, path.with_extension(format!("bak{backup}"))).unwrap();
            if broken {
                fs::write(&path, b"torn").unwrap();
                if backup == 2 {
                    fs::write(path.with_extension("bak1"), b"torn").unwrap();
                }
            }
            assert_eq!(
                load(root, Auto, 3, coils).unwrap_err().kind(),
                ErrorKind::Unsupported
            );
            assert_eq!(
                save(root, Auto, 3, &[0], coils).unwrap_err().kind(),
                ErrorKind::Unsupported
            );
            let offer = load(root, Auto, 12, coils).unwrap();
            assert_eq!((offer.backup, offer.value), (backup, 5));
            save(root, Auto, 12, &[6], coils).unwrap();
            assert_eq!(load(root, Auto, 12, coils).unwrap().value, 6);
        }
    }
}

#[test]
fn mixed_versions_never_rotate_away_an_incompatible_backup() {
    let dir = Temp::new();
    let root = &dir.0;
    let path = Auto.path(root).unwrap();
    save(root, Auto, 3, &[2], coils).unwrap();
    save(root, Auto, 3, &[3], coils).unwrap();
    save(root, Manual(1), 12, &[6], coils).unwrap();
    let old = path.with_extension("bak2");
    fs::copy(Manual(1).path(root).unwrap(), &old).unwrap();
    assert_eq!(
        save(root, Auto, 3, &[4], coils).unwrap_err().kind(),
        ErrorKind::Unsupported
    );
    assert_eq!(load(root, Auto, 3, coils).unwrap().value, 3);
    assert_eq!(read(&old, 12, &coils).unwrap(), Some(6));
}

#[test]
fn interruption_at_each_rename_boundary_leaves_a_loadable_copy() {
    let dir = Temp::new();
    let root = &dir.0;
    for n in 1..=3 {
        save(root, Auto, 1, &[n], coils).unwrap();
    }
    let path = Auto.path(root).unwrap();
    fs::write(path.with_extension("tmp"), b"unfinished").unwrap();
    assert_eq!(load(root, Auto, 1, coils).unwrap().value, 3);
    fs::rename(path.with_extension("bak1"), path.with_extension("bak2")).unwrap();
    assert_eq!(load(root, Auto, 1, coils).unwrap().value, 3);
    fs::rename(&path, path.with_extension("bak1")).unwrap();
    let offer = load(root, Auto, 1, coils).unwrap();
    assert_eq!((offer.backup, offer.value), (1, 3));
    save(root, Auto, 1, &[4], coils).unwrap();
    assert_eq!(load(root, Auto, 1, coils).unwrap().value, 4);
}

#[test]
fn a_stale_slot_is_rejected_under_lock_before_staging_or_rotation() {
    let dir = Temp::new();
    let root = &dir.0;
    let slot = Manual(2);
    for payload in ["one", "two", "three"] {
        save(root, slot, 1, payload.as_bytes(), |_| Ok(())).unwrap();
    }
    let scanned = slot.info(root).unwrap();
    // A second instance commits after the menu opened. Different lengths
    // guarantee a detectable change even on a coarse filesystem clock.
    save(root, slot, 1, b"another shift", |_| Ok(())).unwrap();
    let path = slot.path(root).unwrap();
    fs::write(path.with_extension("tmp"), b"unfinished").unwrap();
    let contents = || {
        ["sav", "bak1", "bak2", "tmp"].map(|ext| {
            let file = path.with_extension(ext);
            (
                fs::read(&file).unwrap(),
                fs::metadata(file).unwrap().modified().ok(),
            )
        })
    };
    let before = contents();
    let overwrite = || {
        save_guarded(
            root,
            slot,
            1,
            b"stale",
            SaveGuard::Unchanged(scanned),
            |_| -> io::Result<()> { panic!("stale writes must fail before decoding") },
        )
    };

    // Lock contention takes precedence even though the metadata is stale.
    let lock = File::open(path.with_extension("lock")).unwrap();
    lock.try_lock().unwrap();
    assert_eq!(overwrite().unwrap_err().kind(), ErrorKind::WouldBlock);
    drop(lock);
    let reason = overwrite().unwrap_err().to_string();
    assert!(reason.contains("changed") && reason.contains("choose again"));
    assert_eq!(contents(), before);
}

#[test]
fn a_busy_writer_cannot_be_displaced_by_another_save() {
    let dir = Temp::new();
    let root = &dir.0;
    save(root, Auto, 1, &[1], coils).unwrap();
    let path = Auto.path(root).unwrap();
    let lock = File::open(path.with_extension("lock")).unwrap();
    lock.try_lock().unwrap();
    fs::write(path.with_extension("tmp"), b"writing").unwrap();
    assert_eq!(
        save(root, Auto, 1, &[2], coils).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    assert_eq!(fs::read(path.with_extension("tmp")).unwrap(), b"writing");
    assert_eq!(load(root, Auto, 1, coils).unwrap().value, 1);
    drop(lock);
    save(root, Auto, 1, &[2], coils).unwrap();
}

#[test]
fn malformed_headers_and_trailing_bytes_never_reach_game_code() {
    let dir = Temp::new();
    let root = &dir.0;
    save(root, Auto, 1, &[4], coils).unwrap();
    let path = Auto.path(root).unwrap();
    let bytes = fs::read(&path).unwrap();
    for index in 0..bytes.len() {
        let mut damaged = bytes.clone();
        damaged[index] ^= 0x80;
        fs::write(&path, damaged).unwrap();
        assert_eq!(
            load(root, Auto, 1, |_| -> io::Result<()> {
                panic!("decoded damaged file")
            })
            .unwrap_err()
            .kind(),
            ErrorKind::InvalidData
        );
    }
    let mut long = bytes;
    long.push(0);
    fs::write(path, long).unwrap();
    assert_eq!(
        load(root, Auto, 1, coils).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
}
