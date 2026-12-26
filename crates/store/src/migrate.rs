//! Migrations: applied in order, each in its own immediate transaction together with its
//! row in `schema_migration` and `PRAGMA user_version`, so a failure leaves the previous
//! version intact. A newer database is refused before anything is written.

use std::path::Path;

use atlas_core::digest::sha256_hex;
use atlas_core::model::UtcMillis;
use rusqlite::{Connection, TransactionBehavior};
use serde::Serialize;

use crate::{BACKUP_DIR, FailPoint, StoreError};

/// One schema step.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// Version after this step (1, 2, 3, ...).
    pub version: u32,
    /// Short name.
    pub name: &'static str,
    /// SQL statements, without transaction or version lines.
    pub sql: &'static str,
}

/// Every migration, in order. Versions are 1..=N without gaps (checked by a test).
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "reference_001",
        sql: include_str!("../migrations/001_reference.sql"),
    },
    Migration {
        version: 2,
        name: "reference_002",
        sql: include_str!("../migrations/002_reference.sql"),
    },
    Migration {
        version: 3,
        name: "atlas_003",
        sql: include_str!("../migrations/003_atlas.sql"),
    },
    Migration {
        version: 4,
        name: "learning_004",
        sql: include_str!("../migrations/004_learning.sql"),
    },
    Migration {
        version: 5,
        name: "tutor_005",
        sql: include_str!("../migrations/005_tutor.sql"),
    },
    Migration {
        version: 6,
        name: "ui_state_006",
        sql: include_str!("../migrations/006_ui_state.sql"),
    },
    Migration {
        version: 7,
        name: "mvp2_007",
        sql: include_str!("../migrations/007_mvp2.sql"),
    },
    Migration {
        version: 8,
        name: "sync_008",
        sql: include_str!("../migrations/008_sync.sql"),
    },
    Migration {
        version: 9,
        name: "practice_009",
        sql: include_str!("../migrations/009_practice.sql"),
    },
    Migration {
        version: 10,
        name: "comeback_010",
        sql: include_str!("../migrations/010_comeback.sql"),
    },
    Migration {
        version: 11,
        name: "places_011",
        sql: include_str!("../migrations/011_places.sql"),
    },
    Migration {
        version: 12,
        name: "task_mark_012",
        sql: include_str!("../migrations/012_task_mark.sql"),
    },
    Migration {
        version: 13,
        name: "thread_recap_013",
        sql: include_str!("../migrations/013_thread_recap.sql"),
    },
];

/// The schema version this build creates and reads.
pub const SCHEMA_VERSION: u32 = 13;

/// What an open did to the schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MigrationReport {
    /// Version before.
    pub from: u32,
    /// Version after.
    pub to: u32,
    /// File name of the pre-migration copy in `backups/`, when a populated database was
    /// upgraded.
    pub backup: Option<String>,
}

pub(crate) fn user_version(conn: &Connection) -> Result<u32, StoreError> {
    let v: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    u32::try_from(v).map_err(|_| StoreError::Corrupt {
        detail: "the schema version is negative",
    })
}

/// Refuses a database file from a newer build before any read-write connection exists:
/// a read-write open of a WAL database checkpoints on close and may create side files,
/// which would modify a newer file. The schema version is read from the file header and,
/// when a non-empty WAL is present (a crash image may hold a newer version only there),
/// through a read-only connection, which never checkpoints.
pub(crate) fn refuse_newer_file(path: &Path) -> Result<(), StoreError> {
    use std::io::Read;
    let mut header = [0u8; 100];
    let n = match std::fs::File::open(path) {
        Ok(mut f) => f.read(&mut header).map_err(|_| StoreError::Unavailable)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(StoreError::Unavailable),
    };
    if n == header.len() && header.starts_with(b"SQLite format 3\0") {
        let v = i32::from_be_bytes([header[60], header[61], header[62], header[63]]);
        if i64::from(v) > i64::from(SCHEMA_VERSION) {
            return Err(StoreError::NewerSchema {
                found: u32::try_from(v).unwrap_or(u32::MAX),
                supported: SCHEMA_VERSION,
            });
        }
    }
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    if std::fs::metadata(&wal).is_ok_and(|m| m.len() > 0) {
        let ro = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        refuse_newer(&ro)?;
    }
    Ok(())
}

/// Refuses a database from a newer build, reading only.
pub(crate) fn refuse_newer(conn: &Connection) -> Result<(), StoreError> {
    let found = user_version(conn)?;
    if found > SCHEMA_VERSION {
        return Err(StoreError::NewerSchema {
            found,
            supported: SCHEMA_VERSION,
        });
    }
    Ok(())
}

const VERSION_TABLE: &str = "CREATE TABLE IF NOT EXISTS schema_migration(
  version INTEGER PRIMARY KEY NOT NULL,
  name TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  applied_utc INTEGER NOT NULL)";

/// Applies every migration above the current version.
pub(crate) fn run(
    conn: &mut Connection,
    dir: Option<&Path>,
    now: UtcMillis,
    fault: Option<FailPoint>,
) -> Result<MigrationReport, StoreError> {
    let from = user_version(conn)?;
    if from > SCHEMA_VERSION {
        return Err(StoreError::NewerSchema {
            found: from,
            supported: SCHEMA_VERSION,
        });
    }
    let mut backup = None;
    if from > 0
        && from < SCHEMA_VERSION
        && let Some(dir) = dir
    {
        backup = Some(copy_into_backups(
            conn,
            dir,
            &format!("pre-migration-v{from}"),
            now,
        )?);
    }
    for m in MIGRATIONS.iter().filter(|m| m.version > from) {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(VERSION_TABLE)?;
        // A database created by the reference scripts has a version but no version table:
        // record the adopted steps once.
        let recorded: i64 =
            tx.query_row("SELECT count(*) FROM schema_migration", [], |r| r.get(0))?;
        if recorded == 0 {
            for old in MIGRATIONS.iter().filter(|o| o.version <= from) {
                tx.execute(
                    "INSERT INTO schema_migration(version,name,sha256,applied_utc) VALUES(?1,?2,?3,0)",
                    rusqlite::params![old.version, old.name, sha256_hex(old.sql.as_bytes())],
                )?;
            }
        }
        tx.execute_batch(m.sql)?;
        if fault == Some(FailPoint::Migration(m.version)) {
            return Err(StoreError::WriteFailed);
        }
        let broken: i64 =
            tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })?;
        if broken != 0 {
            return Err(StoreError::Corrupt {
                detail: "a migration left broken references",
            });
        }
        tx.execute(
            "INSERT INTO schema_migration(version,name,sha256,applied_utc) VALUES(?1,?2,?3,?4)",
            rusqlite::params![m.version, m.name, sha256_hex(m.sql.as_bytes()), now.0],
        )?;
        tx.pragma_update(None, "user_version", m.version)?;
        tx.commit()?;
    }
    Ok(MigrationReport {
        from,
        to: user_version(conn)?,
        backup,
    })
}

/// Indexes on the two columns that name an attempt. Deleting a topic looks for each of its
/// attempts in both tables, and the foreign keys look once more: without an index each look
/// reads every message of the learner.
const ATTEMPT_INDEXES: [&str; 2] = [
    "CREATE INDEX IF NOT EXISTS message_attempt ON message(attempt_id)
       WHERE attempt_id IS NOT NULL",
    "CREATE INDEX IF NOT EXISTS answer_evidence_attempt ON answer_evidence(attempt_id)
       WHERE attempt_id IS NOT NULL",
];

/// Makes the indexes that are missing. Not a migration: they hold no data, an earlier build
/// opens the file and keeps them up to date, and a new schema version would make it refuse
/// the file and its backups. Without them the store is only slower, so a failure (a full
/// disk) does not stop the start; the next open tries again.
pub(crate) fn make_attempt_indexes(conn: &Connection) {
    for sql in ATTEMPT_INDEXES {
        if conn.execute_batch(sql).is_err() {
            eprintln!("atlas-store: an index could not be made");
        }
    }
}

/// Writes a consistent copy of the open database to `dir/backups/<prefix>-<now>.sqlite3`
/// with `VACUUM INTO` and returns the file name.
pub(crate) fn copy_into_backups(
    conn: &Connection,
    dir: &Path,
    prefix: &str,
    now: UtcMillis,
) -> Result<String, StoreError> {
    let folder = dir.join(BACKUP_DIR);
    std::fs::create_dir_all(&folder).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
            StoreError::ReadOnly
        }
        std::io::ErrorKind::StorageFull => StoreError::StorageFull,
        _ => StoreError::WriteFailed,
    })?;
    let mut n = 0u32;
    let (name, target) = loop {
        let name = if n == 0 {
            format!("{prefix}-{}.sqlite3", now.0)
        } else {
            format!("{prefix}-{}-{n}.sqlite3", now.0)
        };
        let target = folder.join(&name);
        if !target.exists() {
            break (name, target);
        }
        n += 1;
    };
    // A copy that a full disk or a kill cut short never carries the name of a whole one.
    let part = folder.join(format!("{name}.part"));
    let _ = std::fs::remove_file(&part);
    let to = part.to_str().ok_or(StoreError::Invalid {
        field: "data directory",
        reason: "is not valid UTF-8",
    })?;
    let written = conn
        .execute("VACUUM INTO ?1", [to])
        .map_err(StoreError::from)
        .and_then(|_| settle_copy(&part, &target).map_err(|_| StoreError::WriteFailed));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written.map(|()| name)
}

/// Gives a written copy its name once its bytes are on the disk.
fn settle_copy(part: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .open(part)?
        .sync_all()?;
    std::fs::rename(part, target)
}

/// Refuses an emptied database: SQLite takes a file of length 0 for a new one and deletes its
/// WAL. Copies or a WAL beside it say that there was data.
pub(crate) fn refuse_emptied_file(path: &Path, dir: &Path) -> Result<(), StoreError> {
    if !std::fs::metadata(path).is_ok_and(|m| m.len() == 0) {
        return Ok(());
    }
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let had_data = std::fs::metadata(&wal).is_ok_and(|m| m.len() > 0)
        || std::fs::read_dir(dir.join(BACKUP_DIR)).is_ok_and(|d| {
            d.flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "sqlite3"))
        });
    if had_data {
        return Err(StoreError::Corrupt {
            detail: "the database file is empty",
        });
    }
    Ok(())
}
