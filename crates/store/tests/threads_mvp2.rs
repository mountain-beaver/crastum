//! Migration 7 and what it brings: pins, the chat mode, the interface language, and the
//! deletion of a thread with everything it owns.

mod common;

use atlas_store::export::parse_export;
use atlas_store::*;
use common::*;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

fn raw(dir: &std::path::Path) -> Connection {
    Connection::open(dir.join(DB_FILE)).unwrap()
}

fn count(c: &Connection, table: &str) -> i64 {
    c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

/// A database at version 6, built by the first six migrations as shipped, with a thread.
fn version_six(dir: &std::path::Path) {
    let c = raw(dir);
    c.execute_batch(
        "CREATE TABLE schema_migration(version INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL, sha256 TEXT NOT NULL, applied_utc INTEGER NOT NULL)",
    )
    .unwrap();
    for m in &MIGRATIONS[..6] {
        c.execute_batch(m.sql).unwrap();
        c.execute(
            "INSERT INTO schema_migration VALUES(?1,?2,?3,0)",
            params![
                m.version,
                m.name,
                atlas_core::digest::sha256_hex(m.sql.as_bytes())
            ],
        )
        .unwrap();
    }
    c.pragma_update(None, "user_version", 6).unwrap();
    c.execute_batch(
        "INSERT INTO thread(id,subject,title,updated_utc,kind,created_utc) VALUES('t-old','mine','Kept',7,'own',5);
         INSERT INTO message(id,thread_id,ordinal,kind,body,status,created_utc) VALUES('m-old','t-old',1,'learner','Hello','complete',6);
         INSERT INTO setting(name,value_json) VALUES('theme','\"light\"');",
    )
    .unwrap();
}

#[test]
fn migration_seven_keeps_every_thread_and_gives_it_the_defaults() {
    let dir = fresh_dir("mvp2-from-6");
    version_six(&dir);
    let mut s = Store::open(&dir, at(0)).unwrap();
    let report = s.migration().clone();
    assert_eq!((report.from, report.to), (6, SCHEMA_VERSION));
    assert!(report.backup.is_some(), "a copy first");
    let t = s.thread_list(true).unwrap().remove(0);
    assert_eq!(
        (t.id.as_str(), t.created_utc, t.updated_utc),
        ("t-old", 5, 7)
    );
    assert_eq!((t.pinned, t.chat_mode), (false, ThreadMode::Explain));
    assert_eq!(s.messages("t-old").unwrap()[0].body, "Hello");
    let p = s.preferences().unwrap();
    assert_eq!((p.theme, p.locale), (Theme::Light, Locale::Auto));
}

#[test]
fn migration_seven_failure_rolls_back_to_version_six() {
    let dir = fresh_dir("mvp2-fault");
    version_six(&dir);
    assert!(Store::open_injecting(&dir, at(0), FailPoint::Migration(7)).is_err());
    let c = raw(&dir);
    let v: i64 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 6);
    assert!(c.prepare("SELECT pinned FROM thread").is_err());
    drop(c);
    let mut s = Store::open(&dir, at(1)).unwrap();
    assert_eq!(s.thread_list(true).unwrap().len(), 1);
}

#[test]
fn pins_come_first_and_neither_pin_nor_mode_counts_as_activity() {
    let mut s = mem();
    for (i, id) in ["t-a", "t-b", "t-c"].into_iter().enumerate() {
        s.thread_create(&own(id, id), at(i as i64)).unwrap();
    }
    let ids = |s: &mut Store| -> Vec<String> {
        let list = s.thread_list(false).unwrap();
        list.into_iter().map(|t| t.id).collect()
    };
    assert_eq!(ids(&mut s), ["t-c", "t-b", "t-a"]);
    let t = s.thread_pin("t-a", true, at(50)).unwrap();
    assert_eq!((t.pinned, t.updated_utc), (true, at(0).0));
    assert_eq!(ids(&mut s), ["t-a", "t-c", "t-b"]);
    let rev = s.status().unwrap().data_rev;
    s.thread_pin("t-a", true, at(51)).unwrap();
    assert_eq!(s.status().unwrap().data_rev, rev, "the same value again");
    let t = s.thread_set_mode("t-a", ThreadMode::Solo, at(52)).unwrap();
    assert_eq!((t.pinned, t.chat_mode), (true, ThreadMode::Solo));
    s.thread_rename("t-a", "Renamed", at(53)).unwrap();
    s.thread_pin("t-a", false, at(54)).unwrap();
    let t = s.thread_list(false).unwrap().remove(0);
    assert_eq!(
        (t.title.as_str(), t.chat_mode),
        ("Renamed", ThreadMode::Solo)
    );
    for e in [
        s.thread_pin("t-none", true, at(55)).unwrap_err(),
        s.thread_set_mode("t-none", ThreadMode::Solo, at(55))
            .unwrap_err(),
        s.thread_delete("t-none", at(55)).unwrap_err(),
    ] {
        assert_eq!(e.code(), "not_found");
    }
}

#[test]
fn the_interface_language_is_a_preference() {
    let dir = fresh_dir("mvp2-locale");
    let mut s = open(&dir, at(0));
    let patch = PreferencePatch {
        locale: Some(Locale::Ru),
        ..Default::default()
    };
    assert_eq!(
        s.preferences_update(&patch, at(1)).unwrap().locale,
        Locale::Ru
    );
    drop(s);
    assert_eq!(open(&dir, at(2)).preferences().unwrap().locale, Locale::Ru);
    assert!(serde_json::from_value::<PreferencePatch>(json!({"locale": "de"})).is_err());
}

#[test]
fn a_reply_with_visuals_fits_in_its_attachment() {
    let mut s = mem();
    s.thread_create(&own("t", "T"), at(0)).unwrap();
    let mut m = NewMessage {
        id: "m".into(),
        thread_id: "t".into(),
        kind: MessageKind::Tutor,
        body: "x".into(),
        attachment: Some(json!({"visuals": "v".repeat(100 * 1024)})),
        status: MessageStatus::Complete,
    };
    s.message_append(&m, at(1)).unwrap();
    m.id = "m2".into();
    m.attachment = Some(json!({"visuals": "v".repeat(MAX_ATTACHMENT_BYTES)}));
    assert_eq!(s.message_append(&m, at(2)).unwrap_err().code(), "invalid");
}

fn reviews(text: &str) -> Value {
    serde_json::from_str::<Value>(text).unwrap()["data"]["reviews"].clone()
}

fn restore(s: &mut Store, text: &str, mode: RestoreMode) -> RestoreReceipt {
    let staged = Store::stage_restore(text, at(100)).unwrap();
    let preview = s.restore_preview(&staged).unwrap();
    s.restore(&staged, mode, &preview.token, at(100)).unwrap()
}

#[test]
fn deleting_a_thread_takes_what_it_owns_and_keeps_notes_and_review_cards() {
    let dir = fresh_dir("mvp2-delete");
    let mut s = open(&dir, at(0));
    populate(&mut s);
    s.note_save(
        &Note {
            id: "n-linked".into(),
            topic: None,
            thread_id: Some("t-sine".into()),
            body: "mine".into(),
            updated_utc: 0,
        },
        at(20),
    )
    .unwrap();
    let with_thread = s.export_json(at(21)).unwrap();
    let cards = reviews(&with_thread);
    assert_eq!(cards.as_array().unwrap().len(), 1, "the lesson made a card");

    s.thread_delete("t-sine", at(30)).unwrap();
    assert_eq!(
        s.thread_delete("t-sine", at(31)).unwrap_err().code(),
        "not_found"
    );
    let threads = s.thread_list(true).unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].id, "t-own");
    let notes = s.notes().unwrap();
    assert_eq!(notes.len(), 2);
    assert!(notes.iter().all(|n| n.thread_id.is_none()));
    drop(s);
    let c = raw(&dir);
    for table in [
        "message",
        "session",
        "submission",
        "assessment_run",
        "answer_evidence",
    ] {
        assert_eq!(count(&c, table), 0, "{table}");
    }
    assert_eq!((count(&c, "thread_state"), count(&c, "attempt")), (1, 1));
    assert_eq!(count(&c, "pragma_foreign_key_check"), 0);
    drop(c);

    // The card, with the attempt it names, goes through a backup.
    let mut s = open(&dir, at(40));
    let text = s.export_json(at(41)).unwrap();
    assert_eq!(reviews(&text), cards);
    let file = parse_export(&text).unwrap();
    assert_eq!(file.data.kept_attempts.len(), 1);
    assert_eq!(file.data.packs.len(), 1);
    for mode in [RestoreMode::Merge, RestoreMode::Replace] {
        let mut into = mem();
        restore(&mut into, &text, mode);
        let again = into.export_json(at(42)).unwrap();
        assert_eq!(parse_export(&again).unwrap().data, file.data, "{mode:?}");
    }

    // An older backup brings the thread back: the kept attempt becomes the session's again.
    let receipt = restore(&mut s, &with_thread, RestoreMode::Merge);
    assert!(receipt.changed);
    let back = parse_export(&s.export_json(at(43)).unwrap()).unwrap().data;
    assert!(back.kept_attempts.is_empty());
    assert_eq!(back.sessions.len(), 1);
    assert_eq!(back.reviews.len(), 1);
}

#[test]
fn a_failed_delete_changes_nothing() {
    let mut s = mem();
    populate(&mut s);
    let before = s.export_json(at(20)).unwrap();
    s.inject_failure(Some(FailPoint::BeforeCommit));
    assert!(s.thread_delete("t-sine", at(30)).is_err());
    s.inject_failure(None);
    assert_eq!(s.export_json(at(20)).unwrap(), before);
}

#[test]
fn a_forged_kept_attempt_is_refused() {
    let mut s = mem();
    populate(&mut s);
    s.thread_delete("t-sine", at(30)).unwrap();
    let file = parse_export(&s.export_json(at(31)).unwrap()).unwrap();
    let forge = |change: &dyn Fn(&mut export::KeptAttempt)| {
        let mut f = file.clone();
        change(&mut f.data.kept_attempts[0]);
        f.digest = f.data.digest().unwrap();
        Store::stage_restore(&serde_json::to_string(&f).unwrap(), at(32))
            .map(|_| ())
            .unwrap_err()
            .code()
            .to_owned()
    };
    assert_eq!(forge(&|a| a.task = "no-such-task".into()), "not_backup");
    assert_eq!(forge(&|a| a.mode = "cheat".into()), "not_backup");
    assert_eq!(forge(&|a| a.answer = json!({"kind": "x"})), "not_backup");
    // Without its attempt the card has nothing to refer to.
    let mut f = file.clone();
    f.data.kept_attempts.clear();
    f.digest = f.data.digest().unwrap();
    assert!(Store::stage_restore(&serde_json::to_string(&f).unwrap(), at(32)).is_err());
}

#[test]
fn backups_carry_pins_modes_and_language_and_old_ones_read_without_them() {
    let mut s = mem();
    populate(&mut s);
    // Nothing set: the data has no new names, exactly as earlier builds wrote it.
    let plain = s.export_json(at(20)).unwrap();
    for name in ["pinned", "chat_mode", "locale", "kept_attempts"] {
        assert!(!plain.contains(&format!("\"{name}\"")), "{name}");
    }
    s.thread_pin("t-own", true, at(21)).unwrap();
    s.thread_set_mode("t-own", ThreadMode::Guided, at(22))
        .unwrap();
    let locale = PreferencePatch {
        locale: Some(Locale::En),
        ..Default::default()
    };
    s.preferences_update(&locale, at(23)).unwrap();
    let text = s.export_json(at(24)).unwrap();
    let mut into = mem();
    restore(&mut into, &text, RestoreMode::Replace);
    let t = into.thread_list(false).unwrap().remove(0);
    assert_eq!(
        (t.id.as_str(), t.pinned, t.chat_mode),
        ("t-own", true, ThreadMode::Guided)
    );
    assert_eq!(into.preferences().unwrap().locale, Locale::En);
    // The same data as the previous build wrote it (version 3, schema 6) gets the defaults.
    let mut old: Value = serde_json::from_str(&plain).unwrap();
    old["schema"] = json!(6);
    old["version"] = json!(3);
    let mut into = mem();
    restore(&mut into, &old.to_string(), RestoreMode::Replace);
    assert!(into.thread_list(true).unwrap().iter().all(|t| !t.pinned));
    assert_eq!(into.preferences().unwrap().locale, Locale::Auto);
}
