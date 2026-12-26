//! The daily copy of the database and the ways back from a damaged one (docs/storage.md).

mod common;

use std::path::{Path, PathBuf};

use atlas_core::model::UtcMillis;
use atlas_core::review::DAY_MS;
use atlas_store::*;
use common::*;

fn day(n: i64) -> UtcMillis {
    UtcMillis(at(100).0 + n * DAY_MS)
}

fn copies(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join(BACKUP_DIR))
        .map(|d| {
            d.map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// A learner with topics, answers and a note.
fn learner(name: &str) -> (PathBuf, Store) {
    let dir = fresh_dir(name);
    let mut s = open(&dir, at(0));
    populate(&mut s);
    (dir, s)
}

/// One record that does not read; SQLite itself sees nothing wrong.
fn damage(dir: &Path) {
    let n = raw(dir)
        .execute("UPDATE session SET snapshot='{}'", [])
        .unwrap();
    assert!(n > 0);
}

fn take_back(s: &mut Store, staged: &StagedRestore) -> Result<RestoreReceipt, StoreError> {
    let p = s.restore_preview(staged)?;
    s.restore(staged, RestoreMode::Replace, &p.token, at(900))
}

fn data(s: &mut Store) -> serde_json::Value {
    let text = s.export_json(at(0)).unwrap();
    serde_json::from_str::<serde_json::Value>(&text).unwrap()["data"].take()
}

#[test]
fn one_copy_a_day_and_the_newest_seven_stay() {
    let (dir, mut s) = learner("daily");
    std::fs::create_dir_all(dir.join(BACKUP_DIR)).unwrap();
    std::fs::write(dir.join(BACKUP_DIR).join("before-restore-1.sqlite3"), b"x").unwrap();
    // The store stays open, in the middle of a write of another connection.
    let writer = raw(&dir);
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    let first = daily_copy(&dir, day(0)).unwrap().unwrap();
    writer.execute_batch("ROLLBACK").unwrap();
    assert_eq!(first, format!("daily-{}.sqlite3", day(0).0));
    // The same day again: nothing.
    let later = UtcMillis(day(0).0 + DAY_MS / 2);
    assert_eq!(daily_copy(&dir, later).unwrap(), None);
    for n in 1..=DAILY_KEPT as i64 {
        assert_eq!(copies(&dir).len() as i64, 1 + n, "day {n}");
        daily_copy(&dir, day(n)).unwrap().unwrap();
    }
    let have = copies(&dir);
    assert_eq!(have.len(), 1 + DAILY_KEPT);
    assert!(!have.contains(&first), "the oldest made room");
    assert_eq!(have[0], "before-restore-1.sqlite3", "only daily copies go");
    let copy = dir.join(BACKUP_DIR).join(have.last().unwrap());
    assert_eq!(
        data(&mut Store::open_read_only(&copy).unwrap()),
        data(&mut s)
    );
}

#[test]
fn a_store_without_work_makes_no_copy() {
    let dir = fresh_dir("daily-new");
    let _s = open(&dir, at(0));
    assert_eq!(daily_copy(&dir, day(0)), Ok(None));
    assert!(copies(&dir).is_empty());
}

/// Damage may go unseen for weeks; the good copies wait for the learner.
#[test]
fn a_damaged_store_never_pushes_a_good_copy_out() {
    let (dir, _s) = learner("daily-damaged");
    for n in 0..DAILY_KEPT as i64 {
        daily_copy(&dir, day(n)).unwrap().unwrap();
    }
    let good = copies(&dir);
    damage(&dir);
    for n in 0..20 {
        let e = daily_copy(&dir, day(10 + n)).unwrap_err();
        assert_eq!(e.code(), "corrupt");
    }
    assert_eq!(copies(&dir), good);
}

#[test]
fn a_copy_from_a_wrong_clock_does_not_stand_for_today() {
    let (dir, _s) = learner("daily-clock");
    daily_copy(&dir, day(400)).unwrap().unwrap();
    assert!(daily_copy(&dir, day(0)).unwrap().is_some());
    assert_eq!(daily_copy(&dir, UtcMillis(day(0).0 + 1)), Ok(None));
    assert!(daily_copy(&dir, day(1)).unwrap().is_some());
    // A name with any number in it is no reason to stop.
    let odd = format!("daily-{}.sqlite3", i64::MIN);
    std::fs::write(dir.join(BACKUP_DIR).join(odd), b"").unwrap();
    assert!(daily_copy(&dir, day(2)).unwrap().is_some());
}

#[test]
fn copies_of_a_clock_that_ran_ahead_do_not_take_the_places_of_real_ones() {
    let (dir, _s) = learner("daily-ahead");
    for n in 0..7 {
        daily_copy(&dir, day(1000 + n)).unwrap().unwrap();
    }
    for n in 0..9 {
        daily_copy(&dir, day(n)).unwrap().unwrap();
    }
    let all = copies(&dir);
    for n in 2..9 {
        let name = format!("daily-{}.sqlite3", day(n).0);
        assert!(all.contains(&name), "{name} is gone: {all:?}");
    }
}

#[test]
fn a_copy_that_was_cut_short_never_has_the_name_of_a_whole_one() {
    let (dir, _s) = learner("daily-part");
    let folder = dir.join(BACKUP_DIR);
    // The folder cannot be made: an error, and the store is as it was.
    std::fs::write(&folder, b"").unwrap();
    assert!(daily_copy(&dir, day(0)).is_err());
    std::fs::remove_file(&folder).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("daily-5.sqlite3.part"), b"half").unwrap();
    std::fs::write(folder.join("daily-5.sqlite3.part-journal"), b"half").unwrap();
    std::fs::write(folder.join("note.part"), b"not ours").unwrap();
    let name = daily_copy(&dir, day(0)).unwrap().unwrap();
    assert_eq!(copies(&dir), [name, "note.part".to_owned()]);
}

#[test]
fn a_copy_comes_back_through_import() {
    let (dir, mut s) = learner("back");
    let before = data(&mut s);
    let file = dir
        .join(BACKUP_DIR)
        .join(daily_copy(&dir, day(0)).unwrap().unwrap());
    let bytes = std::fs::read(&file).unwrap();
    assert!(is_database(&file).unwrap());
    damage(&dir);
    let staged = Store::stage_copy(&file, day(0), at(800)).unwrap();
    let r = take_back(&mut s, &staged).unwrap();
    assert!(r.safety_copy.is_some());
    assert_eq!(data(&mut s), before);
    assert_eq!(
        std::fs::read(&file).unwrap(),
        bytes,
        "the copy is only read"
    );
    // The file of the open store reads too: what its WAL holds is in it.
    let live = Store::stage_copy(&dir.join(DB_FILE), day(0), at(801)).unwrap();
    assert_eq!(live.incoming().threads, 2);
}

/// A copy made before an update of the app (`pre-migration-*`) has an earlier schema.
#[test]
fn a_copy_of_an_earlier_schema_comes_back() {
    let dir = fresh_dir("back-old");
    std::fs::create_dir_all(&dir).unwrap();
    let c = raw(&dir);
    c.execute_batch(
        "CREATE TABLE schema_migration(version INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL,
           sha256 TEXT NOT NULL, applied_utc INTEGER NOT NULL);",
    )
    .unwrap();
    for m in MIGRATIONS.iter().filter(|m| m.version <= 7) {
        c.execute_batch(m.sql).unwrap();
        c.execute(
            "INSERT INTO schema_migration VALUES(?1,?2,'x',1)",
            rusqlite::params![m.version, m.name],
        )
        .unwrap();
    }
    c.execute_batch(
        "INSERT INTO note(id,body,updated_utc) VALUES('n-old','from last year',5);
         PRAGMA user_version=7;",
    )
    .unwrap();
    let staged = Store::stage_copy(&dir.join(DB_FILE), at(0), at(1)).unwrap();
    let mut s = mem();
    let preview = s.restore_preview(&staged).unwrap();
    assert_eq!((preview.schema, preview.incoming.notes), (7, 1));
    take_back(&mut s, &staged).unwrap();
    assert_eq!(s.notes().unwrap()[0].body, "from last year");
    let v: u32 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, 7, "the file was only read");
}

#[test]
fn a_file_that_is_no_whole_copy_is_refused() {
    let (dir, _s) = learner("back-bad");
    let file = dir
        .join(BACKUP_DIR)
        .join(daily_copy(&dir, day(0)).unwrap().unwrap());
    let whole = std::fs::read(&file).unwrap();
    let code = |bytes: &[u8]| {
        let f = dir.join("chosen.sqlite3");
        std::fs::write(&f, bytes).unwrap();
        Store::stage_copy(&f, day(0), at(1)).unwrap_err().code()
    };
    assert_eq!(code(&whole[..whole.len() / 2]), "not_backup");
    assert_eq!(code(&whole[..50]), "not_backup");
    assert_eq!(code(b""), "not_backup");
    assert_eq!(code(b"SQLite format 3\0 and nothing"), "not_backup");
    let mut newer = whole.clone();
    newer[60..64].copy_from_slice(&(SCHEMA_VERSION + 1).to_be_bytes());
    assert_eq!(code(&newer), "unsupported_version");
    let mut foreign = whole.clone();
    foreign[60..64].copy_from_slice(&[0; 4]);
    assert_eq!(code(&foreign), "not_backup");
    let none = Store::stage_copy(&dir.join("none"), day(0), at(1)).unwrap_err();
    assert_eq!(none.code(), "not_found");
}

/// One unreadable record: a merge would lose sight of what is here, a replace is the way out.
#[test]
fn a_good_backup_replaces_damaged_data() {
    let (dir, mut s) = learner("replace");
    let before = data(&mut s);
    let good = s.export_json(at(700)).unwrap();
    damage(&dir);
    assert_eq!(s.export_json(at(701)).unwrap_err().code(), "corrupt");
    let staged = Store::stage_restore(&good, at(702)).unwrap();
    let p = s.restore_preview(&staged).unwrap();
    let merge = s.restore(&staged, RestoreMode::Merge, &p.token, at(703));
    assert_eq!(merge.unwrap_err().code(), "corrupt");
    let r = s
        .restore(&staged, RestoreMode::Replace, &p.token, at(704))
        .unwrap();
    assert_eq!(copies(&dir), [r.safety_copy.unwrap()]);
    assert_eq!(data(&mut s), before);
}

/// SQLite takes a file of length 0 for a new database and deletes the WAL beside it.
#[test]
fn an_emptied_database_is_not_taken_for_a_new_learner() {
    let (dir, s) = learner("emptied");
    daily_copy(&dir, day(0)).unwrap().unwrap();
    drop(s);
    std::fs::write(dir.join(DB_FILE), b"").unwrap();
    assert_eq!(Store::open(&dir, day(1)).unwrap_err().code(), "corrupt");
    std::fs::remove_file(dir.join(BACKUP_DIR).join(copies(&dir).remove(0))).unwrap();
    std::fs::write(dir.join(format!("{DB_FILE}-wal")), b"pages").unwrap();
    assert_eq!(Store::open(&dir, day(1)).unwrap_err().code(), "corrupt");
    assert!(
        dir.join(format!("{DB_FILE}-wal")).exists(),
        "left for a rescue"
    );
    // Without any sign of earlier data it is a new store, as after a kill at the first start.
    std::fs::remove_file(dir.join(format!("{DB_FILE}-wal"))).unwrap();
    assert!(Store::open(&dir, day(1)).is_ok());
}
