//! Session snapshots. Give this resource an owned value from a completed game
//! step. Apply a recovered value only after confirming the backup with the player.
use bevy::prelude::Resource;
use serde::{Serialize, de::DeserializeOwned};
use solfall::storage::{self, SaveGuard};
pub use solfall::storage::{Slot, SlotInfo};
use std::{
    env,
    io::{self, Error, ErrorKind},
    path::PathBuf,
    thread::{self, JoinHandle},
};

/// Tests use their own working directory. A portable build without Local AppData
/// keeps its saves beside the executable. Selecting a root never creates files.
pub fn root(hidden: bool) -> PathBuf {
    let working_dir = || env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if hidden {
        return working_dir().join("saves");
    }
    profile_root(
        env::var_os("LOCALAPPDATA").map(PathBuf::from),
        || {
            env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(PathBuf::from))
                .unwrap_or_else(working_dir)
        },
        cfg!(feature = "first-plate-demo"),
    )
}

fn profile_root(local: Option<PathBuf>, portable: impl FnOnce() -> PathBuf, demo: bool) -> PathBuf {
    let mut path = local
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join("Solfall"))
        .unwrap_or_else(portable);
    if demo {
        path.push("demo");
    }
    path.join("saves")
}

#[derive(Debug)]
pub enum Event<T> {
    Saved(Slot),
    /// The last field is zero for a primary or 1–2 for a recovery candidate.
    Ready(Slot, T, u8),
    Failed(Slot, String),
}

struct Job<T> {
    slot: Slot,
    worker: JoinHandle<io::Result<Event<T>>>,
}

/// One in-flight operation per session, including any pending result. A busy
/// request fails immediately so a queued autosave cannot overwrite a loaded game.
#[derive(Resource)]
pub struct Checkpoints<T> {
    root: PathBuf,
    version: u32,
    validate: fn(&T) -> Result<(), String>,
    decode: fn(&[u8]) -> serde_json::Result<T>,
    pending: Option<Job<T>>,
}

impl<T> Checkpoints<T> {
    pub fn new(root: PathBuf, version: u32, validate: fn(&T) -> Result<(), String>) -> Self
    where
        T: DeserializeOwned,
    {
        Self {
            root,
            version,
            validate,
            decode: |bytes| serde_json::from_slice(bytes),
            pending: None,
        }
    }

    /// Use the same migration path for loads and for checking backups before rotation.
    pub fn with_decoder(mut self, decode: fn(&[u8]) -> serde_json::Result<T>) -> Self {
        self.decode = decode;
        self
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    /// Read on menu open or after a completed write. Never deserialize a world
    /// to list occupied slots. A temporary file or a lock does not count.
    pub fn info(&self, slot: Slot) -> io::Result<Option<SlotInfo>> {
        check_slot(slot)?;
        if self.pending.as_ref().is_some_and(|job| job.slot == slot) {
            return Err(Error::new(ErrorKind::WouldBlock, "Save slot is busy"));
        }
        slot.info(&self.root)
    }

    pub fn poll(&mut self) -> Option<Event<T>> {
        if !self.pending.as_ref()?.worker.is_finished() {
            return None;
        }
        self.finish()
    }

    /// Only block when closing the session. Handle failures before exiting.
    pub fn finish(&mut self) -> Option<Event<T>> {
        let Job { slot, worker } = self.pending.take()?;
        Some(match worker.join() {
            Ok(Ok(event)) => event,
            Ok(Err(err)) => Event::Failed(slot, err.to_string()),
            Err(_) => Event::Failed(slot, "Save worker stopped unexpectedly".into()),
        })
    }
}

impl<T> Drop for Checkpoints<T> {
    fn drop(&mut self) {
        if let Some(Event::Failed(slot, message)) = self.finish() {
            bevy::log::error!("Could not finish {slot:?} before shutdown: {message}");
        }
    }
}

impl<T: Serialize + Send + 'static> Checkpoints<T> {
    pub fn save(&mut self, slot: Slot, snapshot: T) -> Result<(), String> {
        self.begin(slot, Some((snapshot, SaveGuard::Any)))
    }

    pub fn save_if_unchanged(
        &mut self,
        slot: Slot,
        snapshot: T,
        expected: Option<SlotInfo>,
    ) -> Result<(), String> {
        self.begin(slot, Some((snapshot, SaveGuard::Unchanged(expected))))
    }

    pub fn load(&mut self, slot: Slot) -> Result<(), String> {
        self.begin(slot, None)
    }

    fn begin(&mut self, slot: Slot, snapshot: Option<(T, SaveGuard)>) -> Result<(), String> {
        check_slot(slot).map_err(|e| e.to_string())?;
        if self.busy() {
            return Err("Another save or load is in progress".into());
        }
        let root = self.root.clone();
        let version = self.version;
        let validate = self.validate;
        let deserialize = self.decode;
        let worker = thread::Builder::new()
            .name("solfall-checkpoint".into())
            .spawn(move || {
                let decode = |bytes: &[u8]| {
                    let value =
                        deserialize(bytes).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
                    validate(&value).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
                    Ok(value)
                };
                match snapshot {
                    Some((value, guard)) => {
                        validate(&value).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
                        let bytes = serde_json::to_vec(&value)?;
                        storage::save_guarded(&root, slot, version, &bytes, guard, decode)?;
                        Ok(Event::Saved(slot))
                    }
                    None => {
                        let data = storage::load(&root, slot, version, decode)?;
                        Ok(Event::Ready(slot, data.value, data.backup))
                    }
                }
            })
            .map_err(|err| err.to_string())?;
        self.pending = Some(Job { slot, worker });
        Ok(())
    }
}

// Include session files only. Never interpret player preferences as a world.
fn check_slot(slot: Slot) -> io::Result<()> {
    match slot {
        Slot::Auto | Slot::Manual(1..=3) => Ok(()),
        _ => Err(Error::new(ErrorKind::InvalidInput, "Choose a session slot")),
    }
}

#[cfg(test)]
mod tests;
