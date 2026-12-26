//! Copies of the whole database in `backups/` (docs/storage.md, "Backup"): the one of every
//! day, and reading any of them back for a restore.

use std::path::Path;
use std::time::Duration;

use atlas_core::model::UtcMillis;
use rusqlite::{Connection, OpenFlags, backup::Backup};

use crate::{BACKUP_DIR, DB_FILE, SCHEMA_VERSION, Store, StoreError, export, migrate};

/// Daily copies kept in `backups/`; older ones are removed after a new one is written.
pub const DAILY_KEPT: usize = 7;
/// Less than a day, so that a learner who starts a little earlier every evening gets a copy
/// every evening.
const DAILY_EVERY_MS: u64 = 20 * 60 * 60 * 1000;
/// Largest copy read back: it is held in memory twice while it is checked.
const MAX_COPY_BYTES: u64 = 512 * 1024 * 1024;
const MAGIC: &[u8] = b"SQLite format 3\0";

/// The time in the name of a daily copy.
fn daily_time(name: &str) -> Option<i64> {
    let ms = name.strip_prefix("daily-")?.strip_suffix(".sqlite3")?;
    ms.parse().ok()
}

fn names(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect()
}

/// Writes `backups/daily-<time>.sqlite3` of the database in `dir` unless there is one from
/// this day, and keeps the newest [`DAILY_KEPT`]. `None` when it is not due or there is no
/// work of the learner yet.
///
/// Uses a connection of its own that only reads, so it runs beside the open store and holds
/// nobody up. Every record is read first: a database that is damaged anywhere makes no copy
/// (`Corrupt`) and removes none, so the good ones stay however long the damage goes unseen.
pub fn daily_copy(dir: &Path, now: UtcMillis) -> Result<Option<String>, StoreError> {
    let folder = dir.join(BACKUP_DIR);
    let mut have: Vec<i64> = names(&folder)
        .iter()
        .filter_map(|n| daily_time(n))
        .collect();
    // A copy dated in the future (the clock was wrong) does not stand for today.
    if have.iter().any(|t| t.abs_diff(now.0) < DAILY_EVERY_MS) {
        return Ok(None);
    }
    let mut store = Store::open_read_only(&dir.join(DB_FILE))?;
    if !store.read(sound)? {
        return Ok(None);
    }
    // What a copy left that was stopped halfway.
    for n in names(&folder) {
        let part = n
            .strip_suffix("-journal")
            .unwrap_or(&n)
            .strip_suffix(".part");
        if part.and_then(daily_time).is_some() {
            let _ = std::fs::remove_file(folder.join(n));
        }
    }
    let name = migrate::copy_into_backups(&store.conn, dir, "daily", now)?;
    // Copies of a clock that ran ahead must not take the places of the real ones.
    have.retain(|t| *t <= now.0);
    have.sort_unstable();
    let old = (have.len() + 1).saturating_sub(DAILY_KEPT);
    for t in have.iter().take(old) {
        let _ = std::fs::remove_file(folder.join(format!("daily-{t}.sqlite3")));
    }
    Ok(Some(name))
}

/// Whether there is work worth a copy. Damage is an error: pages that do not fit together,
/// or a record a backup could not read.
fn sound(c: &Connection) -> Result<bool, StoreError> {
    let any: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM thread) OR EXISTS(SELECT 1 FROM note)
             OR EXISTS(SELECT 1 FROM review_answer)",
        [],
        |r| r.get(0),
    )?;
    if !any {
        return Ok(false);
    }
    let pages: String = c.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if pages != "ok" {
        return Err(StoreError::Corrupt {
            detail: "the database file is damaged",
        });
    }
    export::collect(c).map(|_| true)
}

/// Whether the file starts like a database, so that Import can tell a copy from a JSON backup.
pub fn is_database(file: &Path) -> std::io::Result<bool> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(file)?
        .take(MAGIC.len() as u64)
        .read_to_end(&mut head)?;
    Ok(head == MAGIC)
}

/// The message for a file the learner chose: the damage is in it, not in their data.
pub(crate) fn not_a_copy(e: StoreError) -> StoreError {
    match e {
        StoreError::NewerSchema { found, supported } => {
            StoreError::NewerBackup { found, supported }
        }
        StoreError::Corrupt { .. }
        | StoreError::WriteFailed
        | StoreError::Unavailable
        | StoreError::ReadOnly => StoreError::NotBackup {
            detail: "the copy of the database is damaged",
        },
        e => e,
    }
}

/// Reads a copy into memory and brings it to this build's schema there; also returns the
/// schema it had. Nothing is written beside the file.
pub(crate) fn in_memory(file: &Path, now: UtcMillis) -> Result<(Store, u32), StoreError> {
    let len = std::fs::metadata(file)
        .map_err(|_| StoreError::NotFound { what: "copy" })?
        .len();
    if len > MAX_COPY_BYTES {
        return Err(StoreError::NotBackup {
            detail: "the file is larger than any backup can be",
        });
    }
    load(file, now).map_err(not_a_copy)
}

fn load(file: &Path, now: UtcMillis) -> Result<(Store, u32), StoreError> {
    migrate::refuse_newer_file(file)?;
    let from = Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let schema: u32 = from.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if !(1..=SCHEMA_VERSION).contains(&schema) {
        return Err(StoreError::NotBackup {
            detail: "the database is not from Crastum",
        });
    }
    let mut conn = Connection::open_in_memory()?;
    // The file may come from anywhere: its schema may not call anything with effects.
    conn.pragma_update(None, "trusted_schema", "OFF")?;
    Backup::new(&from, &mut conn)?.run_to_completion(1024, Duration::ZERO, None)?;
    let pages: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if pages != "ok" {
        return Err(StoreError::Corrupt {
            detail: "the database file is damaged",
        });
    }
    Ok((Store::in_memory(conn, now)?, schema))
}
