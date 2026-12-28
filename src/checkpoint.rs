//! Session snapshots. Give this resource an owned value from a completed game
//! step. Apply a recovered value only after confirming the backup with the player.
use bevy::prelude::Resource;
use serde::{Serialize, de::DeserializeOwned};
use solfall::storage;
pub use solfall::storage::Slot;
use std::{
    env, fs,
    io::{self, Error, ErrorKind},
    path::PathBuf,
    thread::{self, JoinHandle},
    time::SystemTime,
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

/// Metadata for the first file in a slot. Only loading verifies its contents.
#[derive(Debug, PartialEq, Eq)]
pub struct SlotInfo {
    pub modified: Option<SystemTime>,
    pub bytes: u64,
    pub backup: u8,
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
        let path = self.root.join(session_name(slot)?);
        if self.pending.as_ref().is_some_and(|job| job.slot == slot) {
            return Err(Error::new(ErrorKind::WouldBlock, "Save slot is busy"));
        }
        for (backup, extension) in [(0, "sav"), (1, "bak1"), (2, "bak2")] {
            let metadata = match fs::metadata(path.with_extension(extension)) {
                Ok(data) if data.is_file() => data,
                Ok(_) => return Err(Error::other("Expected a save file")),
                Err(err) if err.kind() == ErrorKind::NotFound => continue,
                Err(err) => return Err(err),
            };
            return Ok(Some(SlotInfo {
                modified: metadata.modified().ok(),
                bytes: metadata.len(),
                backup,
            }));
        }
        Ok(None)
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
        self.begin(slot, Some(snapshot))
    }

    pub fn load(&mut self, slot: Slot) -> Result<(), String> {
        self.begin(slot, None)
    }

    fn begin(&mut self, slot: Slot, snapshot: Option<T>) -> Result<(), String> {
        session_name(slot).map_err(|e| e.to_string())?;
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
                    Some(value) => {
                        validate(&value).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
                        let bytes = serde_json::to_vec(&value)?;
                        storage::save(&root, slot, version, &bytes, decode)?;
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
fn session_name(slot: Slot) -> io::Result<&'static str> {
    match slot {
        Slot::Auto => Ok("auto"),
        Slot::Manual(1) => Ok("manual-1"),
        Slot::Manual(2) => Ok("manual-2"),
        Slot::Manual(3) => Ok("manual-3"),
        _ => Err(Error::new(ErrorKind::InvalidInput, "Choose a session slot")),
    }
}

#[cfg(test)]
mod tests;
