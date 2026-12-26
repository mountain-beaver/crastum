//! Migrations: order, the reference contracts as migrations 1 and 2, populated upgrades
//! with a pre-migration copy, rollback of a failed migration, refusal of a newer schema.

mod common;

use atlas_core::digest::sha256_hex;
use atlas_store::*;
use common::*;

const REF_001: &str = include_str!("../../../reference/contracts/001.sql");
const REF_002: &str = include_str!("../../../reference/contracts/002.sql");

/// Statements of a SQL text without comments, transaction and version lines.
fn statements(sql: &str) -> Vec<String> {
    sql.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("--"))
        .filter(|l| {
            !matches!(
                *l,
                "PRAGMA foreign_keys=ON;" | "BEGIN IMMEDIATE;" | "COMMIT;"
            ) && !l.starts_with("PRAGMA user_version")
        })
        .map(str::to_owned)
        .collect()
}

/// A version-2 database built by running the reference scripts verbatim, with data in
/// every table the reference check fills (reference/contracts/check.py).
fn reference_v2(dir: &std::path::Path) {
    let c = rusqlite::Connection::open(dir.join(DB_FILE)).unwrap();
    c.execute_batch(REF_001).unwrap();
    c.execute(
        "INSERT INTO pack VALUES('atlas.sine',1,?1,?2)",
        [sine().digest(), &sine().canonical_json()],
    )
    .unwrap();
    c.execute_batch(
        "INSERT INTO attempt VALUES('a1','atlas.sine',1,'sine-30','exam','{}',1,0,1);
         INSERT INTO setting VALUES('theme','\"light\"');",
    )
    .unwrap();
    c.execute_batch(REF_002).unwrap();
    c.execute_batch(
        "INSERT INTO thread VALUES('A','Math','Test A',1,0);
         INSERT INTO thread VALUES('B','Math','Test B',2,0);
         INSERT INTO session VALUES('s','A','atlas.sine',1,'sine-30','solo','{}',0,1,'ready');
         INSERT INTO thread_state VALUES('A','s','a note','a draft','{}','{}',3);
         INSERT INTO message VALUES('m1','A',1,'learner','hello',NULL,NULL,'complete');
         INSERT INTO plan VALUES(1,NULL,'test',120,'active','{}');
         INSERT INTO assessment_run VALUES('r1','s',2,'{}',NULL);",
    )
    .unwrap();
    let v: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, 2);
}

fn version(c: &rusqlite::Connection) -> i64 {
    c.query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap()
}

fn file_digest(dir: &std::path::Path) -> String {
    sha256_hex(&std::fs::read(dir.join(DB_FILE)).unwrap())
}

#[test]
fn order_versions_are_contiguous_and_end_at_the_schema_version() {
    for (i, m) in MIGRATIONS.iter().enumerate() {
        assert_eq!(m.version as usize, i + 1, "{}", m.name);
        // The body of a trigger is written BEGIN ... END; everything else may not say it.
        let outside: String = m
            .sql
            .split("CREATE TRIGGER")
            .enumerate()
            .map(|(n, part)| match (n, part.split_once("END;")) {
                (0, _) | (_, None) => part,
                (_, Some((_, rest))) => rest,
            })
            .collect();
        assert!(
            !outside.contains("BEGIN") && !m.sql.contains("COMMIT"),
            "{} manages its own transaction",
            m.name
        );
        assert!(
            !m.sql.contains("user_version"),
            "{} sets the version",
            m.name
        );
    }
    assert_eq!(MIGRATIONS.last().unwrap().version, SCHEMA_VERSION);
}

#[test]
fn order_reference_contracts_are_migrations_one_and_two() {
    assert_eq!(statements(MIGRATIONS[0].sql), statements(REF_001));
    assert_eq!(statements(MIGRATIONS[1].sql), statements(REF_002));
}

#[test]
fn order_fresh_database_records_every_step_in_order() {
    let dir = fresh_dir("fresh");
    let s = Store::open(&dir, at(0)).unwrap();
    assert_eq!(s.migration().from, 0);
    assert_eq!(s.migration().to, SCHEMA_VERSION);
    assert_eq!(
        s.migration().backup,
        None,
        "nothing to copy in a new database"
    );
    drop(s);
    let c = raw(&dir);
    assert_eq!(version(&c), i64::from(SCHEMA_VERSION));
    let rows: Vec<(u32, String, String, i64)> = c
        .prepare("SELECT version, name, sha256, applied_utc FROM schema_migration ORDER BY rowid")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), MIGRATIONS.len());
    for (row, m) in rows.iter().zip(MIGRATIONS) {
        assert_eq!(row.0, m.version);
        assert_eq!(row.1, m.name);
        assert_eq!(row.2, sha256_hex(m.sql.as_bytes()));
        assert_eq!(row.3, at(0).0);
    }
}

#[test]
fn reopening_a_current_database_migrates_nothing() {
    let dir = fresh_dir("reopen-current");
    drop(Store::open(&dir, at(0)).unwrap());
    let s = Store::open(&dir, at(5)).unwrap();
    assert_eq!(
        s.migration(),
        &MigrationReport {
            from: SCHEMA_VERSION,
            to: SCHEMA_VERSION,
            backup: None
        }
    );
    assert!(!dir.join(BACKUP_DIR).exists());
}

#[test]
fn populated_reference_database_is_upgraded_with_a_copy_first() {
    let dir = fresh_dir("upgrade");
    reference_v2(&dir);
    let mut s = Store::open(&dir, at(0)).unwrap();
    let report = s.migration().clone();
    assert_eq!((report.from, report.to), (2, SCHEMA_VERSION));
    let copy = report.backup.expect("a pre-migration copy");
    assert!(copy.starts_with("pre-migration-v2-"), "{copy}");
    // Every row survived; the rebuilt tables kept their data.
    let st = s.thread_state("A").unwrap().unwrap();
    assert_eq!(
        (st.note.as_str(), st.draft.as_str(), st.seq),
        ("a note", "a draft", 3)
    );
    assert_eq!(st.session_id.as_deref(), Some("s"));
    let threads = s.thread_list(true).unwrap();
    assert_eq!(threads.len(), 2);
    assert!(threads.iter().all(|t| t.kind == ThreadKind::Lesson));
    assert_eq!(s.messages("A").unwrap()[0].body, "hello");
    assert_eq!(s.preferences().unwrap().theme, Theme::Light);
    drop(s);
    let c = raw(&dir);
    assert_eq!(count(&c, "attempt"), 1);
    assert_eq!(count(&c, "assessment_run"), 1);
    assert_eq!(count(&c, "plan"), 1);
    let adopted: Vec<(u32, i64)> = c
        .prepare("SELECT version, applied_utc FROM schema_migration ORDER BY version")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    // Versions 1 and 2 are adopted (applied_utc 0); every later one ran at the open.
    let mut expected = vec![(1, 0), (2, 0)];
    expected.extend((3..=SCHEMA_VERSION).map(|v| (v, at(0).0)));
    assert_eq!(adopted, expected);
    // The copy is a consistent version-2 database with the same data.
    let old = rusqlite::Connection::open(dir.join(BACKUP_DIR).join(&copy)).unwrap();
    assert_eq!(version(&old), 2);
    assert_eq!(count(&old, "thread"), 2);
    assert_eq!(count(&old, "thread_state"), 1);
}

#[test]
fn failed_migration_rolls_back_to_the_previous_version() {
    let dir = fresh_dir("failed-migration");
    reference_v2(&dir);
    let err = Store::open_injecting(&dir, at(0), FailPoint::Migration(3)).unwrap_err();
    assert_eq!(err, StoreError::WriteFailed);
    assert!(err.retryable());
    let c = raw(&dir);
    assert_eq!(version(&c), 2, "the version did not move");
    // thread_state still has the version-2 shape and its row.
    let cols: Vec<String> = c
        .prepare("SELECT name FROM pragma_table_info('thread_state')")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(!cols.contains(&"updated_utc".to_owned()), "{cols:?}");
    assert_eq!(count(&c, "thread_state"), 1);
    let table: i64 = c
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='schema_migration'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(table, 0, "the version table rolled back too");
    drop(c);
    // A normal open afterwards completes the upgrade.
    let s = Store::open(&dir, at(1)).unwrap();
    assert_eq!(s.migration().to, SCHEMA_VERSION);
}

#[test]
fn newer_schema_is_refused_and_the_file_is_untouched() {
    let dir = fresh_dir("newer");
    drop(Store::open(&dir, at(0)).unwrap());
    {
        let c = raw(&dir);
        c.pragma_update(None, "journal_mode", "DELETE").unwrap();
        c.pragma_update(None, "user_version", 99).unwrap();
    }
    let before = file_digest(&dir);
    let err = Store::open(&dir, at(1)).unwrap_err();
    assert_eq!(
        err,
        StoreError::NewerSchema {
            found: 99,
            supported: SCHEMA_VERSION
        }
    );
    assert_eq!(file_digest(&dir), before, "a newer file is never written");
    assert!(!dir.join(BACKUP_DIR).exists());
    let err = Store::open_read_only(&dir.join(DB_FILE)).unwrap_err();
    assert_eq!(err.code(), "unsupported_version");
}

#[test]
fn newer_schema_error_is_typed_stable_and_safe() {
    let e = StoreError::NewerSchema {
        found: 4,
        supported: 3,
    };
    assert_eq!(e.code(), "unsupported_version");
    assert!(!e.retryable());
    let wire = serde_json::to_value(&e).unwrap();
    assert_eq!(
        wire,
        serde_json::json!({"error": "newer_schema", "found": 4, "supported": 3})
    );
    assert!(!e.to_string().contains('/'));
}

#[test]
fn reference_invariants_still_hold_after_migration_three() {
    let dir = fresh_dir("invariants");
    reference_v2(&dir);
    drop(Store::open(&dir, at(0)).unwrap());
    let c = raw(&dir);
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    for bad in [
        // Thread isolation: thread B cannot point at thread A's session.
        "INSERT INTO thread_state(thread_id,session_id,note,draft,scene_json,view_json,seq) VALUES('B','s','','','{}','{}',1)",
        // The audit skill cannot be switched off.
        "INSERT INTO skill_preference VALUES('audit',0)",
        // Solo sessions carry no hints.
        "UPDATE session SET hints=1 WHERE id='s'",
        // One active plan.
        "INSERT INTO plan VALUES(2,1,'other',120,'active','{}')",
        // Thread kinds are closed.
        "UPDATE thread SET kind='other' WHERE id='A'",
    ] {
        assert!(c.execute(bad, []).is_err(), "accepted: {bad}");
    }
    // A conversation-only thread may have a working state without a session.
    c.execute(
        "INSERT INTO thread_state(thread_id,session_id,note,draft,scene_json,view_json,seq) VALUES('B',NULL,'','','{}','{}',1)",
        [],
    )
    .unwrap();
    let broken: i64 = c
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0);
}

/// Names and SHA-256 of every file in a folder.
fn folder_state(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            let bytes = std::fs::read(e.path()).unwrap_or_default();
            (
                e.file_name().to_string_lossy().into_owned(),
                sha256_hex(&bytes),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn newer_schema_in_wal_mode_is_refused_without_touching_the_folder() {
    // A newer Atlas leaves its database in WAL mode, as this one does.
    let dir = fresh_dir("newer-wal");
    drop(Store::open(&dir, at(0)).unwrap());
    {
        let c = raw(&dir);
        assert_eq!(
            c.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "wal"
        );
        c.pragma_update(None, "user_version", 99).unwrap();
    }
    let before = folder_state(&dir);
    let err = Store::open(&dir, at(1)).unwrap_err();
    assert_eq!(err.code(), "unsupported_version");
    assert_eq!(folder_state(&dir), before, "no file changed or created");
}

#[test]
fn newer_schema_still_in_the_wal_after_a_crash_is_refused_untouched() {
    // Crash image: the newer version sits only in the uncheckpointed WAL.
    let live = fresh_dir("newer-wal-live");
    drop(Store::open(&live, at(0)).unwrap());
    let c = raw(&live);
    c.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    c.pragma_update(None, "user_version", 100).unwrap();
    let image = fresh_dir("newer-wal-image");
    std::fs::create_dir_all(&image).unwrap();
    for suffix in ["", "-wal", "-shm"] {
        let name = format!("{DB_FILE}{suffix}");
        std::fs::copy(live.join(&name), image.join(&name)).unwrap();
    }
    drop(c);
    let wal_len = std::fs::metadata(image.join(format!("{DB_FILE}-wal")))
        .unwrap()
        .len();
    assert!(wal_len > 0, "the image holds an uncheckpointed WAL");
    let main_before = sha256_hex(&std::fs::read(image.join(DB_FILE)).unwrap());
    let wal_before = sha256_hex(&std::fs::read(image.join(format!("{DB_FILE}-wal"))).unwrap());
    let err = Store::open(&image, at(1)).unwrap_err();
    assert_eq!(err.code(), "unsupported_version");
    assert_eq!(
        sha256_hex(&std::fs::read(image.join(DB_FILE)).unwrap()),
        main_before,
        "the main file was not checkpointed into"
    );
    assert_eq!(
        sha256_hex(&std::fs::read(image.join(format!("{DB_FILE}-wal"))).unwrap()),
        wal_before,
        "the WAL is kept"
    );
}

/// Names of the indexes of migration 12 that are there.
fn attempt_indexes(c: &rusqlite::Connection) -> Vec<String> {
    c.prepare("SELECT name FROM sqlite_master WHERE type='index' AND name LIKE '%\\_attempt' ESCAPE '\\' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// Takes the indexes out: a file of this version as an earlier build left it.
const NO_INDEXES: &str = "DROP INDEX message_attempt; DROP INDEX answer_evidence_attempt;";

#[test]
fn a_file_of_the_same_version_gets_the_attempt_indexes() {
    let dir = fresh_dir("attempt-indexes");
    let mut s = open(&dir, at(0));
    populate(&mut s);
    let before = s.export_json(at(20)).unwrap();
    drop(s);
    raw(&dir).execute_batch(NO_INDEXES).unwrap();
    assert!(attempt_indexes(&raw(&dir)).is_empty());
    // Twice: the second open finds them there.
    for minute in [30, 31] {
        let mut s = Store::open(&dir, at(minute)).unwrap();
        let report = s.migration().clone();
        assert_eq!((report.from, report.to), (SCHEMA_VERSION, SCHEMA_VERSION));
        assert_eq!(report.backup, None, "no migration, no copy");
        assert_eq!(s.export_json(at(20)).unwrap(), before);
        drop(s);
        let c = raw(&dir);
        assert_eq!(
            version(&c),
            i64::from(SCHEMA_VERSION),
            "an earlier build still opens the file"
        );
        assert_eq!(
            attempt_indexes(&c),
            ["answer_evidence_attempt", "message_attempt"]
        );
    }
    let mut ro = Store::open_read_only(&dir.join(DB_FILE)).unwrap();
    assert_eq!(ro.export_json(at(20)).unwrap(), before);
    // A copy made while they were there restores.
    let staged = Store::stage_restore(&before, at(40)).unwrap();
    let mut other = mem();
    let token = other.restore_preview(&staged).unwrap().token;
    other
        .restore(&staged, RestoreMode::Replace, &token, at(41))
        .unwrap();
    assert_eq!(
        other.thread_list(true).unwrap(),
        ro.thread_list(true).unwrap()
    );
}

#[test]
fn the_store_opens_and_deletes_without_its_attempt_indexes() {
    let dir = fresh_dir("no-attempt-indexes");
    let mut s = open(&dir, at(0));
    populate(&mut s);
    drop(s);
    // The name is taken, so this index cannot be made; the other one is.
    let c = raw(&dir);
    c.execute_batch(NO_INDEXES).unwrap();
    c.execute_batch("CREATE TABLE message_attempt(x)").unwrap();
    drop(c);
    let mut s = Store::open(&dir, at(30)).unwrap();
    assert_eq!(attempt_indexes(&raw(&dir)), ["answer_evidence_attempt"]);
    s.thread_delete("t-sine", at(31)).unwrap();
    assert!(
        !s.thread_list(true)
            .unwrap()
            .iter()
            .any(|t| t.id == "t-sine")
    );
}

/// What deleting a topic asks once for every attempt, the look of the foreign keys included.
#[test]
fn deleting_a_topic_uses_the_attempt_indexes() {
    let dir = fresh_dir("attempt-plan");
    drop(open(&dir, at(0)));
    let c = raw(&dir);
    c.pragma_update(None, "foreign_keys", true).unwrap();
    for sql in [
        "UPDATE message SET attempt_id=NULL WHERE attempt_id=?1",
        "DELETE FROM answer_evidence WHERE attempt_id=?1",
        "SELECT digest FROM answer_evidence WHERE attempt_id=?1",
        "DELETE FROM attempt WHERE id=?1",
    ] {
        let plan: Vec<String> = c
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap()
            .query_map(["a"], |r| r.get(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for table in ["message", "answer_evidence"] {
            let scan = format!("SCAN {table}");
            assert!(
                !plan.iter().any(|l| l.starts_with(&scan)),
                "{sql}: {plan:?}"
            );
        }
        assert!(
            plan.iter().any(|l| l.starts_with("SEARCH")),
            "{sql}: {plan:?}"
        );
    }
}
