//! Local snapshots. The caller owns the payload schema, including campaign metadata.
//! Decode into a temporary value, validate it, then confirm any recovery before
//! replacing live state. A decoder can also return only the summary for the slot UI.

use std::{
    fs::{self, File},
    io::{self, Error, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

const MAGIC: &[u8; 8] = b"SOLFALL\0";
const MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Auto,
    Manual(u8),
    Settings,
}

/// Metadata for the first file in a slot. Only loading verifies its contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotInfo {
    pub modified: Option<SystemTime>,
    pub bytes: u64,
    pub backup: u8,
}

/// Pause-menu consent applies only to the file (or empty slot) shown in the menu.
pub enum SaveGuard {
    Any,
    Unchanged(Option<SlotInfo>),
}

impl Slot {
    pub fn info(self, root: &Path) -> io::Result<Option<SlotInfo>> {
        let path = self.path(root)?;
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

    fn path(self, root: &Path) -> io::Result<PathBuf> {
        Ok(match self {
            Self::Auto => root.join("auto.sav"),
            Self::Manual(n @ 1..=3) => root.join(format!("manual-{n}.sav")),
            Self::Manual(_) => {
                return Err(Error::new(ErrorKind::InvalidInput, "Use manual slots 1–3"));
            }
            Self::Settings => root.join("settings.sav"),
        })
    }
}

#[derive(Debug)]
pub struct Loaded<T> {
    pub value: T,
    /// Zero for the primary. Backups 1 and 2 require player confirmation.
    pub backup: u8,
}

/// Try newest first. A decoder signals a malformed snapshot with InvalidData.
/// Incompatible versions and IO failures are surfaced instead of rolling back.
pub fn load<T>(
    root: &Path,
    slot: Slot,
    version: u32,
    decode: impl Fn(&[u8]) -> io::Result<T>,
) -> io::Result<Loaded<T>> {
    let path = slot.path(root)?;
    let mut failure = None;
    for (backup, ext) in [(0, "sav"), (1, "bak1"), (2, "bak2")] {
        match read(&path.with_extension(ext), version, &decode) {
            Ok(Some(value)) => return Ok(Loaded { value, backup }),
            Ok(None) => continue,
            Err(err) if corrupt(&err) => {
                failure.get_or_insert(err);
            }
            Err(err) => return Err(err),
        }
    }
    Err(failure.unwrap_or_else(|| Error::new(ErrorKind::NotFound, "Empty save slot")))
}

/// Write from a committed simulation step. Supply the same pure, validating
/// decoder as for loading the whole world, including when saving settings.
pub fn save<T>(
    root: &Path,
    slot: Slot,
    version: u32,
    payload: &[u8],
    decode: impl Fn(&[u8]) -> io::Result<T>,
) -> io::Result<()> {
    save_guarded(root, slot, version, payload, SaveGuard::Any, decode)
}

/// Check consent under the same lock that protects staging and rotation.
pub fn save_guarded<T>(
    root: &Path,
    slot: Slot,
    version: u32,
    payload: &[u8],
    guard: SaveGuard,
    decode: impl Fn(&[u8]) -> io::Result<T>,
) -> io::Result<()> {
    let path = slot.path(root)?;
    if payload.is_empty() || payload.len() > MAX_BYTES {
        return Err(Error::new(ErrorKind::InvalidInput, "Invalid snapshot size"));
    }
    fs::create_dir_all(root)?;
    // The OS releases the lock on process exit, even after a crash.
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("lock"))?;
    lock.try_lock()?;
    if let SaveGuard::Unchanged(expected) = guard
        && slot.info(root)? != expected
    {
        return Err(Error::other(
            "Save slot changed. Check the slots and choose again.",
        ));
    }

    // Check the whole chain before touching it. The only compatible recovery
    // point may be the oldest file, and a different version must never be
    // hidden behind a new primary or silently overwritten during rotation.
    let first = path.with_extension("bak1");
    let second = path.with_extension("bak2");
    let valid = |source: &Path| match read(source, version, &decode) {
        Err(err) if corrupt(&err) => Ok(false),
        result => result.map(|state| state.is_some()),
    };
    let move_primary = valid(&path)?;
    let move_first = valid(&first)?;
    valid(&second)?;

    let pending = path.with_extension("tmp");
    // An interrupted write is never a load candidate. Remove it only while
    // holding the slot lock, then create a new file rather than truncating it.
    if let Err(err) = fs::remove_file(&pending)
        && err.kind() != ErrorKind::NotFound
    {
        return Err(err);
    }
    let mut file = File::create_new(&pending)?;
    file.write_all(MAGIC)?;
    file.write_all(&version.to_le_bytes())?;
    file.write_all(&(payload.len() as u32).to_le_bytes())?;
    file.write_all(&checksum(version, payload).to_le_bytes())?;
    file.write_all(payload)?;
    file.sync_all()?;
    drop(file);
    read(&pending, version, &|bytes| {
        if bytes != payload {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "Save verification failed",
            ));
        }
        decode(bytes)
    })?
    .ok_or_else(|| Error::new(ErrorKind::NotFound, "Staged save disappeared"))?;

    // Never displace a healthy backup with damaged bytes or invalid game state.
    // A crash after moving the primary leaves that snapshot intact in backup 1.
    if move_primary {
        if move_first {
            fs::rename(&first, second)?;
        }
        fs::rename(&path, first)?;
    }
    fs::rename(pending, path)
}

fn corrupt(err: &Error) -> bool {
    matches!(
        err.kind(),
        ErrorKind::InvalidData | ErrorKind::UnexpectedEof
    )
}

// Stable FNV-1a for accidental corruption, including damage to the version.
fn checksum(version: u32, payload: &[u8]) -> u64 {
    version
        .to_le_bytes()
        .iter()
        .chain(payload)
        .fold(0xcbf29ce484222325, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        })
}

fn read<T>(
    path: &Path,
    expected: u32,
    decode: &impl Fn(&[u8]) -> io::Result<T>,
) -> io::Result<Option<T>> {
    let mut file = match File::open(path) {
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let mut header = [0; 24];
    file.read_exact(&mut header)?;
    let version = u32::from_le_bytes(header[8..12].try_into().unwrap());
    let size = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize;
    if &header[..8] != MAGIC
        || size == 0
        || size > MAX_BYTES
        || file.metadata()?.len() != (header.len() + size) as u64
    {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "Invalid save header or length",
        ));
    }
    let mut payload = vec![0; size];
    file.read_exact(&mut payload)?;
    if header[16..] != checksum(version, &payload).to_le_bytes() {
        return Err(Error::new(ErrorKind::InvalidData, "Damaged save data"));
    }
    if version != expected {
        return Err(Error::new(
            ErrorKind::Unsupported,
            format!(
                "Save version {version} requires a different game version (expected {expected})"
            ),
        ));
    }
    decode(&payload).map(Some)
}

#[cfg(test)]
#[path = "storage/tests.rs"]
mod tests;
