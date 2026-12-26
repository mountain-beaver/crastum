//! Moving the learner's data to the folder of the renamed product (D-107): the database and
//! its `backups/` are copied from the earlier folder into the new one, once.
//!
//! The earlier folder is only ever read, byte by byte. SQLite never opens it: even a
//! read-only connection to a WAL database creates or changes the `-shm` and `-wal` files
//! beside it. The database file and its log are copied together, compared with the
//! originals afterwards (a program still writing there makes the copy start again), and
//! SQLite recovers the log inside the copy. What becomes the new database is a fresh
//! `VACUUM INTO` of that copy, checked before it gets its name.
//!
//! The database is the last thing to appear, in one step. Until then the new folder has no
//! database, so a move that was cut short is simply done again at the next start.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::{BACKUP_DIR, DB_FILE, StoreError, migrate};

/// Prefix of the working folder inside the new data folder.
const STAGING_PREFIX: &str = ".moving-";
/// Files that belong to the database: itself, the write-ahead log, a rollback journal.
const PARTS: [&str; 3] = ["", "-wal", "-journal"];
/// Copies tried while another program keeps writing to the earlier database.
const TRIES: u32 = 4;

/// What [`relocate`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relocation {
    /// There is no earlier database.
    Nothing,
    /// The new folder already has a database; the earlier one was not looked at.
    AlreadyThere,
    /// The data was copied.
    Moved,
}

fn io_error(e: &io::Error) -> StoreError {
    match e.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => StoreError::ReadOnly,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => StoreError::StorageFull,
        _ => StoreError::WriteFailed,
    }
}

/// The earlier data cannot be read: retrying helps when the cause was passing, and the
/// learner never gets an empty app instead of their topics.
fn source_error(_: io::Error) -> StoreError {
    StoreError::Unavailable
}

const DAMAGED: StoreError = StoreError::Corrupt {
    detail: "the database of the earlier version is damaged",
};

fn part(file: &Path, suffix: &str) -> PathBuf {
    let mut p = file.as_os_str().to_owned();
    p.push(suffix);
    PathBuf::from(p)
}

/// Whether two files hold the same bytes (`None` for a missing one).
fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    let open = |p: &Path| match File::open(p) {
        Ok(f) => Ok(Some(f)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    };
    let (mut a, mut b) = match (open(a)?, open(b)?) {
        (None, None) => return Ok(true),
        (Some(a), Some(b)) => (a, b),
        _ => return Ok(false),
    };
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut x, mut y) = (vec![0u8; 64 * 1024], Vec::new());
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            // The other file may have grown since its length was read.
            return Ok(b.read(&mut x)? == 0);
        }
        y.resize(n, 0);
        match b.read_exact(&mut y) {
            Ok(()) if x[..n] == y[..] => {}
            Ok(()) => return Ok(false),
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(e) => return Err(e),
        }
    }
}

/// Copies the database files; true when the originals did not change meanwhile.
fn copy_parts(from: &Path, to: &Path) -> Result<bool, StoreError> {
    for s in PARTS {
        let (src, dst) = (part(from, s), part(to, s));
        match File::open(&src) {
            Ok(mut r) => {
                let mut w = File::create(&dst).map_err(|e| io_error(&e))?;
                io::copy(&mut r, &mut w).map_err(|e| io_error(&e))?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // Left by the previous try, when the original still had it.
                match fs::remove_file(&dst) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(io_error(&e)),
                    _ => {}
                }
            }
            Err(e) => return Err(source_error(e)),
        }
    }
    for s in PARTS {
        if !same_bytes(&part(from, s), &part(to, s)).map_err(source_error)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Copies the backups that are not in the new folder yet, each under its final name only
/// once it is complete.
fn copy_backups(from: &Path, to: &Path, staging: &Path) -> Result<(), StoreError> {
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(source_error(e)),
    };
    fs::create_dir_all(to).map_err(|e| io_error(&e))?;
    let tmp = staging.join("backup");
    for entry in entries {
        let entry = entry.map_err(source_error)?;
        let target = to.join(entry.file_name());
        // Only plain files are backups; a link is not followed out of the folder.
        if !entry.file_type().map_err(source_error)?.is_file() || target.exists() {
            continue;
        }
        let mut r = File::open(entry.path()).map_err(source_error)?;
        let mut w = File::create(&tmp).map_err(|e| io_error(&e))?;
        io::copy(&mut r, &mut w)
            .and_then(|_| w.sync_all())
            .map_err(|e| io_error(&e))?;
        drop(w);
        fs::rename(&tmp, &target).map_err(|e| io_error(&e))?;
    }
    Ok(())
}

/// Gives the finished database its name, never over an existing one: another start of the
/// app may have finished first. True when this copy became the database.
fn publish(copy: &Path, target: &Path) -> Result<bool, StoreError> {
    match fs::hard_link(copy, target) {
        Ok(()) => Ok(true),
        Err(_) if target.exists() => Ok(false),
        // A file system without hard links.
        Err(_) => fs::rename(copy, target)
            .map(|()| true)
            .map_err(|e| io_error(&e)),
    }
}

/// Removes the working folders, also those of a move that was cut short.
fn clean(to: &Path) {
    for entry in fs::read_dir(to).into_iter().flatten().flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(STAGING_PREFIX))
            && entry.file_type().is_ok_and(|t| t.is_dir())
        {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Copies the data in `from` to `to`, unless `to` already has a database or `from` has
/// none. `to` must exist. `from` is never changed. On an error `to` has no database, so
/// the next call starts again.
pub fn relocate(from: &Path, to: &Path) -> Result<Relocation, StoreError> {
    let (old, new) = (from.join(DB_FILE), to.join(DB_FILE));
    if new.try_exists().map_err(|_| StoreError::Unavailable)? {
        return Ok(Relocation::AlreadyThere);
    }
    if !old.try_exists().map_err(source_error)? {
        return Ok(Relocation::Nothing);
    }
    let staging = to.join(format!("{STAGING_PREFIX}{}", std::process::id()));
    match fs::remove_dir_all(&staging) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(io_error(&e)),
        _ => {}
    }
    fs::create_dir(&staging).map_err(|e| io_error(&e))?;
    let moved = copy_into(from, &old, to, &new, &staging);
    match moved {
        // Finished: this folder and any left by a move that was cut short.
        Ok(_) => clean(to),
        // Only this one: another start may be copying beside it.
        Err(_) => drop(fs::remove_dir_all(&staging)),
    }
    match moved? {
        true => Ok(Relocation::Moved),
        false => Ok(Relocation::AlreadyThere),
    }
}

fn copy_into(
    from: &Path,
    old: &Path,
    to: &Path,
    new: &Path,
    staging: &Path,
) -> Result<bool, StoreError> {
    let raw = staging.join("raw.sqlite3");
    let mut tries = 0;
    while !copy_parts(old, &raw)? {
        tries += 1;
        if tries == TRIES {
            // The earlier app is open and writing: say so and try again later.
            return Err(StoreError::Busy);
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    migrate::refuse_newer_file(&raw)?;
    let fresh = staging.join(DB_FILE);
    let fresh_name = fresh.to_str().ok_or(StoreError::Invalid {
        field: "data directory",
        reason: "is not valid UTF-8",
    })?;
    // Opening the copy recovers its log. A damaged index is rebuilt by VACUUM; damaged data
    // makes it fail.
    let checked = || -> rusqlite::Result<bool> {
        let c = Connection::open_with_flags(
            &raw,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        c.execute("VACUUM INTO ?1", [fresh_name])?;
        let c = Connection::open_with_flags(
            &fresh,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let sound: String = c.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
        let version: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0))?;
        Ok(sound == "ok" && version > 0)
    };
    match checked() {
        Ok(true) => {}
        Ok(false) => return Err(DAMAGED),
        Err(e) => {
            return Err(match StoreError::from(e) {
                StoreError::Corrupt { .. } => DAMAGED,
                passing => passing,
            });
        }
    }
    copy_backups(&from.join(BACKUP_DIR), &to.join(BACKUP_DIR), staging)?;
    // Windows flushes only a handle that may write.
    std::fs::OpenOptions::new()
        .write(true)
        .open(&fresh)
        .and_then(|f| f.sync_all())
        .map_err(|e| io_error(&e))?;
    publish(&fresh, new)
}
