//! Atlas durable store (stage 03): one SQLite database per learner, migrations applied in
//! order, every write in one transaction, sessions and runs kept as `atlas-core` snapshots
//! that are re-validated on every load, JSON and Markdown export, restore with preview.
//!
//! The store never reads a clock: every write takes `now` (UTC milliseconds) from the host.
//! It never returns paths or learner text inside errors. See docs/storage.md.

#![forbid(unsafe_code)]

mod aside;
mod copies;
mod device;
mod error;
pub mod export;
mod goals;
mod learner;
mod learning;
mod markdown;
mod markdown_reply;
mod marks;
mod memory;
mod migrate;
pub mod model;
mod packs;
mod places;
mod relocate;
mod restore_session;
mod search;
mod skills;
mod study;
pub mod sync;
mod threads;
mod tutor;
mod typed;
pub mod ui_state;

use std::path::{Path, PathBuf};
use std::time::Duration;

use atlas_core::model::UtcMillis;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};

pub use aside::{AsideKey, MAX_ASIDE_BYTES};
pub use atlas_core::board::{Goal, GoalRow, GoalStepView, SkillRow, StepRow};
pub use copies::{DAILY_KEPT, daily_copy, is_database};
pub use error::StoreError;
pub use export::{
    Conflicts, EXPORT_FORMAT, EXPORT_VERSION, MAX_EXPORT_BYTES, NewPack, PLAIN_EXPORT_VERSION,
    RESERVED_PACK_PREFIX, RestoreMode, RestorePreview, RestoreReceipt, StagedRestore,
};
pub use goals::{GoalSave, GoalStepUpdate, MAX_GOALS};
pub use learner::{MissedSkill, ThreadMemory};
pub use learning::{SessionOpened, SubmitOutcome, ThreadDetail};
pub use marks::{TaskMark, TaskRef, TaskWithdraw, WithdrawnTask};
pub use migrate::{MIGRATIONS, Migration, MigrationReport, SCHEMA_VERSION};
pub use model::*;
pub use places::{
    Folder, FolderSave, Label, LabelSkip, LabelSource, MAX_FOLDERS, ThreadPlace, ThreadRow,
};
pub use relocate::{Relocation, relocate};
pub use search::{MAX_RESULTS_PER_THREAD, MAX_SEARCH_QUERY_CHARS, MAX_SEARCH_RESULTS, MessageHit};
pub use skills::QueueAsk;
pub use study::{
    EvidenceRecord, ReviewAnswerOutcome, ReviewAnswerRecord, ReviewAnswerRequest, ReviewQueueEntry,
    ReviewQueueView, review_attempt_id,
};
pub use tutor::{
    GeneratedRow, MAX_METER_LIST, MAX_RECORD_BYTES, MAX_SETTING_BYTES, MeterRow, MeterTotals,
    NewMeterRecord,
};

/// File name of the database inside the data directory.
pub const DB_FILE: &str = "atlas.sqlite3";
/// Folder (inside the data directory) for pre-migration and pre-restore copies.
pub const BACKUP_DIR: &str = "backups";
/// How long a write waits for another connection's lock before failing with `Busy`.
pub const BUSY_TIMEOUT: Duration = Duration::from_millis(2000);

/// Places where a test can make a write fail. The setter exists only in debug and test
/// builds ([`Store::inject_failure`]); release builds can never trigger one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailPoint {
    /// Inside migration `n`, after its statements ran and before it is recorded.
    Migration(u32),
    /// In `attempt_submit`, after the attempt row and before the receipt.
    AttemptInserted,
    /// In `thread_state_save`, after the row was written.
    ThreadStateWritten,
    /// In a restore, after the old data was removed and half of the new was written.
    RestoreHalfway,
    /// Just before any commit.
    BeforeCommit,
}

/// The learner's store. One writer: the host serializes access (one `Store` behind a lock).
#[derive(Debug)]
pub struct Store {
    conn: Connection,
    /// Data directory of a file-backed store (pre-migration and pre-restore copies go to
    /// its `backups/` folder). `None` for in-memory stores.
    dir: Option<PathBuf>,
    migration: MigrationReport,
    fault: Option<FailPoint>,
    /// Built-in packs this build ships (authoritative over backups).
    builtin_packs: Vec<atlas_core::pack::Pack>,
    builtins: export::Builtins,
    /// See [`Store::sync_take_unsent`].
    unsent: bool,
    /// Debug/test only: runs just before a restore's write transaction.
    #[cfg(debug_assertions)]
    restore_hook: Option<RestoreHook>,
    /// Debug/test only: runs once inside the next export's read transaction.
    #[cfg(debug_assertions)]
    export_hook: Option<RestoreHook>,
}

/// A debug/test hook (see [`Store::on_before_restore_write`] and [`Store::on_mid_export`]).
#[cfg(debug_assertions)]
pub(crate) struct RestoreHook(pub(crate) Box<dyn FnMut() + Send>);

#[cfg(debug_assertions)]
impl std::fmt::Debug for RestoreHook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RestoreHook")
    }
}

/// A write transaction with the injected fault, if any.
pub(crate) struct Tx<'c> {
    pub(crate) tx: Transaction<'c>,
    fault: Option<FailPoint>,
    changed: std::cell::Cell<bool>,
    quiet: std::cell::Cell<bool>,
}

impl Tx<'_> {
    /// Fails here if a test armed this point.
    pub(crate) fn hit(&self, point: FailPoint) -> Result<(), StoreError> {
        if self.fault == Some(point) {
            return Err(StoreError::WriteFailed);
        }
        Ok(())
    }

    /// Commits without moving the change counter: only the sync's bookkeeping changed.
    pub(crate) fn quiet(&self) {
        self.quiet.set(true);
    }

    /// Marks the transaction as a no-op (a replay): no change counter bump.
    pub(crate) fn unchanged(&self) {
        self.changed.set(false);
    }
}

impl std::ops::Deref for Tx<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.tx
    }
}

fn configure(conn: &Connection) -> Result<(), StoreError> {
    conn.busy_timeout(BUSY_TIMEOUT)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

impl Store {
    /// Opens (or creates) the database `DB_FILE` in `dir` and applies pending migrations.
    /// A database written by a newer Atlas is refused with [`StoreError::NewerSchema`] and
    /// left untouched. Before upgrading a populated database, a consistent copy is written
    /// to `dir/backups/`.
    pub fn open(dir: &Path, now: UtcMillis) -> Result<Store, StoreError> {
        Self::open_with(dir, now, None)
    }

    /// [`Store::open`] with a fault armed from the start (migration failures).
    #[cfg(debug_assertions)]
    pub fn open_injecting(
        dir: &Path,
        now: UtcMillis,
        point: FailPoint,
    ) -> Result<Store, StoreError> {
        Self::open_with(dir, now, Some(point))
    }

    fn open_with(
        dir: &Path,
        now: UtcMillis,
        fault: Option<FailPoint>,
    ) -> Result<Store, StoreError> {
        let path = dir.join(DB_FILE);
        // First of all: any connection to an emptied file deletes the WAL beside it.
        migrate::refuse_emptied_file(&path, dir)?;
        // Nothing may open a newer file read-write (see `refuse_newer_file`).
        migrate::refuse_newer_file(&path)?;
        let mut conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        configure(&conn)?;
        // The version check reads only; nothing is written to a newer file.
        migrate::refuse_newer(&conn)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        let migration = migrate::run(&mut conn, Some(dir), now, fault)?;
        sync::places::settle_after_update(&mut conn)?;
        sync::marks::settle_after_update(&mut conn)?;
        migrate::make_attempt_indexes(&conn);
        Ok(Store {
            conn,
            dir: Some(dir.to_path_buf()),
            migration,
            fault: None,
            builtin_packs: Vec::new(),
            builtins: Default::default(),
            unsent: false,
            #[cfg(debug_assertions)]
            restore_hook: None,
            #[cfg(debug_assertions)]
            export_hook: None,
        })
    }

    /// An in-memory store (tests and restore staging), fully migrated.
    pub fn open_in_memory(now: UtcMillis) -> Result<Store, StoreError> {
        Self::in_memory(Connection::open_in_memory()?, now)
    }

    /// The in-memory store of `conn`, which may hold a copy of an earlier database.
    pub(crate) fn in_memory(mut conn: Connection, now: UtcMillis) -> Result<Store, StoreError> {
        configure(&conn)?;
        let migration = migrate::run(&mut conn, None, now, None)?;
        sync::places::settle_after_update(&mut conn)?;
        sync::marks::settle_after_update(&mut conn)?;
        migrate::make_attempt_indexes(&conn);
        Ok(Store {
            conn,
            dir: None,
            migration,
            fault: None,
            builtin_packs: Vec::new(),
            builtins: Default::default(),
            unsent: false,
            #[cfg(debug_assertions)]
            restore_hook: None,
            #[cfg(debug_assertions)]
            export_hook: None,
        })
    }

    /// Opens an existing database read-only (inspection tools). It must already be at
    /// [`SCHEMA_VERSION`]; nothing is migrated.
    pub fn open_read_only(file: &Path) -> Result<Store, StoreError> {
        let conn = Connection::open_with_flags(
            file,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        configure(&conn)?;
        migrate::refuse_newer(&conn)?;
        let version = migrate::user_version(&conn)?;
        if version != SCHEMA_VERSION {
            return Err(StoreError::Corrupt {
                detail: "the database is not at the current schema",
            });
        }
        Ok(Store {
            conn,
            dir: None,
            migration: MigrationReport {
                from: version,
                to: version,
                backup: None,
            },
            fault: None,
            builtin_packs: Vec::new(),
            builtins: Default::default(),
            unsent: false,
            #[cfg(debug_assertions)]
            restore_hook: None,
            #[cfg(debug_assertions)]
            export_hook: None,
        })
    }

    /// Arms a failure at `point` for the following writes (debug and test builds only).
    /// `None` disarms it.
    #[cfg(debug_assertions)]
    pub fn inject_failure(&mut self, point: Option<FailPoint>) {
        self.fault = point;
    }

    /// Limits the database to `pages` pages (debug and test builds only), so a write can
    /// fail with a real `SQLITE_FULL`.
    #[cfg(debug_assertions)]
    pub fn limit_pages(&mut self, pages: u32) -> Result<u32, StoreError> {
        Ok(self
            .conn
            .pragma_update_and_check(None, "max_page_count", pages, |r| r.get(0))?)
    }

    /// Registers the built-in packs this build ships. They are stored like any pack and
    /// become authoritative: a restore can never replace them or claim their namespace
    /// ([`RESERVED_PACK_PREFIX`]). Another body stored at a shipped revision is a conflict.
    /// The core's solids lab pack (`atlas.solids`, stage 04) is always registered with
    /// them, so every host has it without listing it.
    pub fn register_builtin_packs(
        &mut self,
        packs: &[atlas_core::pack::Pack],
        now: UtcMillis,
    ) -> Result<usize, StoreError> {
        let mut packs = packs.to_vec();
        if let Ok(lab) = atlas_core::lab::solids_pack()
            && !packs.iter().any(|p| p.id() == lab.id())
        {
            packs.push(lab);
        }
        let packs = packs.as_slice();
        if packs
            .iter()
            .any(|p| !p.id().as_str().starts_with(RESERVED_PACK_PREFIX))
        {
            return Err(StoreError::Invalid {
                field: "pack",
                reason: "a built-in pack must use the reserved namespace",
            });
        }
        let added = self.write(now, |w| {
            let mut added = 0;
            for p in packs {
                added += usize::from(learning::put_pack(w, p)?);
            }
            if added == 0 {
                w.unchanged();
            }
            Ok(added)
        })?;
        for p in packs {
            self.builtins
                .entry(p.id().as_str().to_owned())
                .or_default()
                .insert(p.rev().0, p.digest().to_owned());
            self.builtin_packs.push(p.clone());
        }
        Ok(added)
    }

    /// Records digests of retired built-in revisions this build no longer ships, so a
    /// backup whose sessions are pinned to one can still be restored, and only with the
    /// genuine body (the digest must match).
    pub fn register_retired_builtins(&mut self, retired: &[(&str, u32, &str)]) {
        for (id, rev, digest) in retired {
            if id.starts_with(RESERVED_PACK_PREFIX) {
                self.builtins
                    .entry((*id).to_owned())
                    .or_default()
                    .entry(*rev)
                    .or_insert_with(|| (*digest).to_owned());
            }
        }
    }

    /// Debug/test builds only: runs `f` after a restore's checks outside the transaction
    /// (and the safety copy) and just before its write transaction, to simulate another
    /// process committing in that window.
    #[cfg(debug_assertions)]
    pub fn on_before_restore_write(&mut self, f: impl FnMut() + Send + 'static) {
        self.restore_hook = Some(RestoreHook(Box::new(f)));
    }

    /// Debug/test builds only: runs `f` once in the middle of the next export, after its first
    /// read. [`Store::export_source`] hands the hook over to the connection it opens.
    #[cfg(debug_assertions)]
    pub fn on_mid_export(&mut self, f: impl FnMut() + Send + 'static) {
        self.export_hook = Some(RestoreHook(Box::new(f)));
    }

    /// What the last open migrated.
    pub fn migration(&self) -> &MigrationReport {
        &self.migration
    }

    /// The schema version of the open database.
    pub fn schema_version(&self) -> Result<u32, StoreError> {
        migrate::user_version(&self.conn)
    }

    /// Runs `f` in one immediate transaction. On success bumps the change counter and the
    /// last-saved time and commits; on any error everything rolls back.
    pub(crate) fn write<T>(
        &mut self,
        now: UtcMillis,
        f: impl FnOnce(&Tx<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let fault = self.fault;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let w = Tx {
            tx,
            fault,
            changed: std::cell::Cell::new(true),
            quiet: std::cell::Cell::new(false),
        };
        let out = f(&w)?;
        if w.changed.get() {
            sync::journal::record(&w, now)?;
            let unsent = sync::link::unsent_since(&w, now)?;
            if w.quiet.get() {
                w.hit(FailPoint::BeforeCommit)?;
                w.tx.commit()?;
                self.unsent |= unsent;
                return Ok(out);
            }
            w.tx.execute(
                "UPDATE store_meta SET value=value+1 WHERE key='data_rev'",
                [],
            )?;
            w.tx.execute(
                "UPDATE store_meta SET value=?1 WHERE key='last_saved_utc'",
                [now.0],
            )?;
            w.hit(FailPoint::BeforeCommit)?;
            w.tx.commit()?;
            self.unsent |= unsent;
        }
        // An unchanged (replay) transaction is dropped, which rolls it back: nothing to keep.
        Ok(out)
    }

    /// Reads inside a deferred transaction, so every query sees one consistent state.
    pub(crate) fn read<T>(
        &mut self,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Deferred)?;
        let out = f(&tx)?;
        tx.finish()?;
        Ok(out)
    }

    /// Writes a consistent copy of the whole database into `backups/` (file-backed stores
    /// only) and returns the file name. Used before a replace restore.
    pub(crate) fn safety_copy(
        &self,
        prefix: &str,
        now: UtcMillis,
    ) -> Result<Option<String>, StoreError> {
        match &self.dir {
            Some(dir) => migrate::copy_into_backups(&self.conn, dir, prefix, now).map(Some),
            None => Ok(None),
        }
    }

    /// Status for the status line: versions, change counter, last save and counts.
    pub fn status(&mut self) -> Result<StoreStatus, StoreError> {
        let schema_version = self.schema_version()?;
        self.read(|c| {
            let meta = |key: &str| -> Result<i64, StoreError> {
                Ok(
                    c.query_row("SELECT value FROM store_meta WHERE key=?1", [key], |r| {
                        r.get(0)
                    })?,
                )
            };
            Ok(StoreStatus {
                schema_version,
                supported_version: SCHEMA_VERSION,
                data_rev: u64::try_from(meta("data_rev")?).unwrap_or(0),
                last_saved_utc: meta("last_saved_utc")?,
                inventory: inventory(c)?,
            })
        })
    }
}

/// Counts of everything the store holds.
pub(crate) fn inventory(c: &Connection) -> Result<Inventory, StoreError> {
    let n = |sql: &str| -> Result<u32, StoreError> {
        let v: i64 = c.query_row(sql, [], |r| r.get(0))?;
        Ok(u32::try_from(v).unwrap_or(u32::MAX))
    };
    Ok(Inventory {
        threads: n("SELECT count(*) FROM thread")?,
        thread_states: n("SELECT count(*) FROM thread_state")?,
        messages: n("SELECT count(*) FROM message")?,
        notes: n("SELECT count(*) FROM note")?,
        sessions: n("SELECT count(*) FROM session")?,
        // An opened solution behind a card is not an answer.
        attempts: n("SELECT count(*) FROM attempt WHERE state_json<>'null'")?,
        assessment_runs: n("SELECT count(*) FROM assessment_run")?,
        open_runs: n("SELECT count(*) FROM assessment_run WHERE finished_utc IS NULL")?,
        plan_revisions: n("SELECT count(*) FROM plan")?,
        preferences: n(
            "SELECT (SELECT count(*) FROM setting) + (SELECT count(*) FROM skill_preference)",
        )?,
        folders: n("SELECT count(*) FROM folder WHERE deleted=0")?,
        goals: n("SELECT count(*) FROM goal")?,
    })
}
