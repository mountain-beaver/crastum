//! Moving the data to the folder of the renamed product (D-107). Every database here is
//! made by the test.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use atlas_store::*;
use common::*;

/// Every file under `dir` with its bytes.
fn bytes(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut open = vec![dir.to_path_buf()];
    while let Some(d) = open.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                open.push(p);
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

/// The earlier folder as a running or killed app leaves it: everything the learner did is
/// still in the write-ahead log. The files are copied while the store is open, because a
/// clean close would fold the log into the database.
fn earlier(tag: &str) -> PathBuf {
    let live = fresh_dir(&format!("{tag}-live"));
    let mut s = open(&live, at(0));
    s.thread_create(&lesson("t-1", "Sine"), at(1)).unwrap();
    s.note_save(
        &Note {
            id: "n-1".into(),
            topic: Some("sine".into()),
            thread_id: Some("t-1".into()),
            body: "keep me".into(),
            updated_utc: 0,
        },
        at(2),
    )
    .unwrap();
    s.tutor_setting_set("slots", &serde_json::json!({"cheap": "p-1"}), at(3))
        .unwrap();
    let old = fresh_dir(tag);
    for f in names(&live) {
        std::fs::copy(live.join(&f), old.join(&f)).unwrap();
    }
    let wal = std::fs::metadata(old.join(format!("{DB_FILE}-wal"))).unwrap();
    assert!(wal.len() > 0, "the data is in the log");
    std::fs::create_dir(old.join(BACKUP_DIR)).unwrap();
    std::fs::write(old.join(BACKUP_DIR).join("pre-migration-v6-1.sqlite3"), "b").unwrap();
    old
}

fn assert_has_the_data(dir: &Path) {
    let mut s = open(dir, at(10));
    let d = s.thread_open("t-1").unwrap();
    assert_eq!(d.thread.title, "Sine");
    assert_eq!(s.notes().unwrap()[0].body, "keep me");
    assert_eq!(s.tutor_settings().unwrap()["slots"]["cheap"], "p-1");
    let backup = dir.join(BACKUP_DIR).join("pre-migration-v6-1.sqlite3");
    assert_eq!(std::fs::read(backup).unwrap(), b"b");
}

#[test]
fn data_still_in_the_log_moves_and_the_earlier_folder_keeps_every_byte() {
    let (old, new) = (earlier("move-old"), fresh_dir("move-new"));
    let before = bytes(&old);
    assert_eq!(relocate(&old, &new).unwrap(), Relocation::Moved);
    assert_eq!(names(&new), [DB_FILE, BACKUP_DIR], "no working files stay");
    assert_has_the_data(&new);
    assert_eq!(bytes(&old), before);
}

#[test]
fn a_log_written_before_the_store_opens_does_not_stop_the_move() {
    let (old, new) = (earlier("logs-old"), fresh_dir("logs-new"));
    std::fs::create_dir_all(new.join("logs")).unwrap();
    std::fs::write(new.join("logs/crastum.log"), "started").unwrap();
    assert_eq!(relocate(&old, &new).unwrap(), Relocation::Moved);
    assert_has_the_data(&new);
}

#[test]
fn a_second_start_does_not_copy_again_over_newer_work() {
    let (old, new) = (earlier("again-old"), fresh_dir("again-new"));
    relocate(&old, &new).unwrap();
    let mut s = open(&new, at(20));
    s.thread_rename("t-1", "Renamed", at(21)).unwrap();
    drop(s);
    assert_eq!(relocate(&old, &new).unwrap(), Relocation::AlreadyThere);
    let mut s = open(&new, at(22));
    assert_eq!(s.thread_open("t-1").unwrap().thread.title, "Renamed");
}

#[test]
fn both_folders_with_a_database_leaves_both_alone() {
    let (old, new) = (earlier("both-old"), fresh_dir("both-new"));
    let mut s = open(&new, at(0));
    s.thread_create(&lesson("t-new", "New"), at(1)).unwrap();
    drop(s);
    let (a, b) = (bytes(&old), bytes(&new));
    assert_eq!(relocate(&old, &new).unwrap(), Relocation::AlreadyThere);
    assert_eq!((bytes(&old), bytes(&new)), (a, b));
}

#[test]
fn without_an_earlier_database_nothing_happens() {
    let new = fresh_dir("none-new");
    let missing = new.join("no-such-folder");
    assert_eq!(relocate(&missing, &new).unwrap(), Relocation::Nothing);
    let empty = fresh_dir("none-old");
    assert_eq!(relocate(&empty, &new).unwrap(), Relocation::Nothing);
    assert!(names(&new).is_empty());
}

#[test]
fn a_damaged_database_is_refused_and_never_replaced_by_an_empty_one() {
    for (tag, garbage) in [("text", false), ("pages", true)] {
        let old = earlier(&format!("bad-{tag}"));
        let db = old.join(DB_FILE);
        if garbage {
            // A whole database (the log folded in) with its pages overwritten.
            drop(open(&old, at(5)));
            let mut b = std::fs::read(&db).unwrap();
            let from = 4096 * 2;
            b[from..].iter_mut().for_each(|x| *x = 0xA5);
            std::fs::write(&db, b).unwrap();
        } else {
            std::fs::write(&db, "this is not a database, but it is long enough").unwrap();
            std::fs::remove_file(old.join(format!("{DB_FILE}-wal"))).unwrap();
        }
        let before = bytes(&old);
        let new = fresh_dir(&format!("bad-new-{tag}"));
        let e = relocate(&old, &new).unwrap_err();
        assert_eq!(e.code(), "corrupt", "{tag}");
        assert!(!e.to_string().contains('/'), "no path in the error");
        assert!(!new.join(DB_FILE).exists(), "{tag}");
        assert!(names(&new).iter().all(|n| !n.starts_with(".moving")));
        assert_eq!(bytes(&old), before, "{tag}");
    }
}

#[test]
fn a_move_that_was_cut_short_is_done_again() {
    let (old, new) = (earlier("cut-old"), fresh_dir("cut-new"));
    // What a killed move leaves: its working folder, and a backup already in place.
    let left = new.join(".moving-1");
    std::fs::create_dir(&left).unwrap();
    std::fs::write(left.join("raw.sqlite3"), "half").unwrap();
    std::fs::write(left.join(DB_FILE), "half").unwrap();
    std::fs::create_dir(new.join(BACKUP_DIR)).unwrap();
    std::fs::write(new.join(BACKUP_DIR).join("pre-migration-v6-1.sqlite3"), "b").unwrap();
    assert_eq!(relocate(&old, &new).unwrap(), Relocation::Moved);
    assert_eq!(names(&new), [DB_FILE, BACKUP_DIR]);
    assert_has_the_data(&new);
}

#[test]
fn a_newer_database_is_refused_as_on_open() {
    let old = earlier("newer-old");
    drop(open(&old, at(5)));
    let c = rusqlite::Connection::open(old.join(DB_FILE)).unwrap();
    c.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    drop(c);
    let new = fresh_dir("newer-new");
    let e = relocate(&old, &new).unwrap_err();
    assert_eq!(e.code(), "unsupported_version");
    assert!(names(&new).is_empty());
}

#[test]
fn an_older_schema_moves_and_is_upgraded_in_the_new_folder_only() {
    let old = fresh_dir("schema5-old");
    let c = rusqlite::Connection::open(old.join(DB_FILE)).unwrap();
    // Rows come in table-name order: no reference is checked while they load.
    c.execute_batch(&format!(
        "PRAGMA foreign_keys = OFF;\nBEGIN;\n{}COMMIT;",
        include_str!("fixtures/atlas-schema5.sql")
    ))
    .unwrap();
    drop(c);
    let before = bytes(&old);
    let new = fresh_dir("schema5-new");
    assert_eq!(relocate(&old, &new).unwrap(), Relocation::Moved);
    let s = Store::open(&new, at(1)).unwrap();
    assert_eq!((s.migration().from, s.migration().to), (5, SCHEMA_VERSION));
    assert!(s.migration().backup.is_some());
    assert_eq!(bytes(&old), before);
}

#[test]
fn starts_at_the_same_time_end_with_one_whole_database() {
    let (old, new) = (earlier("race-old"), fresh_dir("race-new"));
    // One process has one working folder, so the rivals here are a finished copy that
    // appears while this one works: the name is taken and nothing is overwritten.
    let rival = fresh_dir("race-rival");
    relocate(&old, &rival).unwrap();
    std::fs::copy(rival.join(DB_FILE), new.join(DB_FILE)).unwrap();
    let taken = std::fs::read(new.join(DB_FILE)).unwrap();
    assert_eq!(relocate(&old, &new).unwrap(), Relocation::AlreadyThere);
    assert_eq!(std::fs::read(new.join(DB_FILE)).unwrap(), taken);
}

#[test]
fn a_reply_that_is_still_arriving_replaces_itself_until_it_ends() {
    let mut s = mem();
    s.thread_create(&lesson("t-1", "Sine"), at(1)).unwrap();
    let part = |body: &str, status| NewMessage {
        id: "r.a".into(),
        thread_id: "t-1".into(),
        kind: MessageKind::Tutor,
        body: body.into(),
        attachment: None,
        status,
    };
    use MessageStatus::{Complete, Interrupted};
    s.message_reply_save(&part("a", Interrupted), at(2))
        .unwrap();
    s.message_reply_save(&part("a b", Interrupted), at(3))
        .unwrap();
    let end = s
        .message_reply_save(&part("a b c", Complete), at(4))
        .unwrap();
    assert_eq!((end.ordinal, end.created_utc), (1, at(2).0));
    let late = s.message_reply_save(&part("a b", Interrupted), at(5));
    assert_eq!(late.unwrap_err().code(), "conflict");
    let all = s.messages("t-1").unwrap();
    assert_eq!(all, vec![end]);
}
