//! The screens' working state (stage MVP, migration 6, export version 3): the Studio keeps its
//! thread, notes and draft lesson here, so they survive a restart and travel with a backup.

mod common;

use atlas_store::*;
use common::*;

const THREAD: &str = "atlas.learn.wheel.v1.thread";
const NOTE: &str = "atlas.learn.wheel.v1.note";
const DRAFT: &str = "atlas.dev.sine-v3-draft";

fn restore(s: &mut Store, text: &str, mode: RestoreMode) -> RestoreReceipt {
    let staged = Store::stage_restore(text, at(50)).unwrap();
    let preview = s.restore_preview(&staged).unwrap();
    s.restore(&staged, mode, &preview.token, at(50)).unwrap()
}

#[test]
fn a_value_is_written_read_and_removed() {
    let mut s = mem();
    s.ui_state_put(THREAD, Some(r#"{"v":1,"turns":[]}"#), at(1))
        .unwrap();
    s.ui_state_put(NOTE, Some("sine is a height"), at(2))
        .unwrap();
    let all = s.ui_state_all().unwrap();
    assert_eq!(all.get(NOTE).map(String::as_str), Some("sine is a height"));
    s.ui_state_put(NOTE, Some("sine is the height of the cabin"), at(3))
        .unwrap();
    assert_eq!(
        s.ui_state_all().unwrap()[NOTE],
        "sine is the height of the cabin"
    );
    s.ui_state_put(NOTE, None, at(4)).unwrap();
    assert!(!s.ui_state_all().unwrap().contains_key(NOTE));
    assert!(s.ui_state_all().unwrap().contains_key(THREAD));
}

#[test]
fn keys_and_sizes_are_bounded() {
    let mut s = mem();
    for bad in [
        "",
        "atlas.",
        "other.key",
        "atlas.Upper",
        "atlas.sp ace",
        &format!("atlas.{}", "x".repeat(100)),
    ] {
        assert!(s.ui_state_put(bad, Some("x"), at(1)).is_err(), "{bad:?}");
    }
    let big = "x".repeat(ui_state::MAX_VALUE_BYTES + 1);
    assert!(matches!(
        s.ui_state_put(THREAD, Some(&big), at(1)),
        Err(StoreError::TooLarge { .. })
    ));
    for i in 0..ui_state::MAX_KEYS {
        s.ui_state_put(&format!("atlas.k{i}"), Some("v"), at(1))
            .unwrap();
    }
    assert!(s.ui_state_put("atlas.one-more", Some("v"), at(1)).is_err());
    // Rewriting a key that exists is not a new key.
    s.ui_state_put("atlas.k0", Some("w"), at(2)).unwrap();
    assert!(s.ui_state_all().unwrap().len() == ui_state::MAX_KEYS);
}

#[test]
fn the_state_survives_a_reopen() {
    let dir = fresh_dir("ui-state-reopen");
    {
        let mut s = open(&dir, at(1));
        s.ui_state_put(THREAD, Some(r#"{"v":1,"turns":[{"id":1}]}"#), at(1))
            .unwrap();
        s.ui_state_put(DRAFT, Some(r#"{"v":1,"sessions":[]}"#), at(1))
            .unwrap();
    }
    let mut s = open(&dir, at(2));
    let all = s.ui_state_all().unwrap();
    assert_eq!(all[THREAD], r#"{"v":1,"turns":[{"id":1}]}"#);
    assert_eq!(all[DRAFT], r#"{"v":1,"sessions":[]}"#);
}

#[test]
fn an_export_carries_the_state_and_a_replace_brings_it_into_an_empty_store() {
    let mut a = mem();
    populate(&mut a);
    a.ui_state_put(THREAD, Some("thread"), at(5)).unwrap();
    a.ui_state_put(NOTE, Some("note"), at(5)).unwrap();
    let text = a.export_json(at(6)).unwrap();
    let file = export::parse_export(&text).unwrap();
    assert_eq!(file.version, export::PLAIN_EXPORT_VERSION);
    assert_eq!(file.version, 4);
    assert_eq!(file.data.ui_state.len(), 2);

    let mut b = mem();
    b.ui_state_put(DRAFT, Some("only here"), at(5)).unwrap();
    restore(&mut b, &text, RestoreMode::Replace);
    let all = b.ui_state_all().unwrap();
    assert_eq!(all[THREAD], "thread");
    assert_eq!(all[NOTE], "note");
    assert!(
        !all.contains_key(DRAFT),
        "a replace leaves only the backup's state"
    );
}

#[test]
fn a_replace_never_switches_the_release_check_on_again() {
    let mut old = open(&fresh_dir("ui-updates-a"), at(0));
    let text = old.export_json(at(1)).unwrap();
    let mut s = open(&fresh_dir("ui-updates-b"), at(0));
    s.ui_state_put("atlas.updates.check", Some("off"), at(1))
        .unwrap();
    s.ui_state_put("atlas.learn.x", Some("1"), at(1)).unwrap();
    restore(&mut s, &text, RestoreMode::Replace);
    let all = s.ui_state_all().unwrap();
    assert_eq!(all["atlas.updates.check"], "off");
    assert!(!all.contains_key("atlas.learn.x"));
}

#[test]
fn a_merge_adds_missing_keys_and_keeps_the_local_ones() {
    let mut a = mem();
    a.ui_state_put(THREAD, Some("theirs"), at(5)).unwrap();
    a.ui_state_put(NOTE, Some("their note"), at(5)).unwrap();
    let text = a.export_json(at(6)).unwrap();
    let mut b = mem();
    b.ui_state_put(THREAD, Some("mine"), at(5)).unwrap();
    let r = restore(&mut b, &text, RestoreMode::Merge);
    assert!(r.changed);
    let all = b.ui_state_all().unwrap();
    assert_eq!(all[THREAD], "mine");
    assert_eq!(all[NOTE], "their note");
    // Merging again adds nothing.
    let r = restore(&mut b, &text, RestoreMode::Merge);
    assert!(!r.changed);
}

#[test]
fn an_export_without_state_omits_the_field_and_older_backups_still_restore() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(6)).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v["data"].get("ui_state").is_none());
    for name in ["backup-v1.json", "backup-v2.json"] {
        let old = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name),
        )
        .unwrap();
        let mut s = mem();
        restore(&mut s, &old, RestoreMode::Replace);
        assert!(s.ui_state_all().unwrap().is_empty(), "{name}");
    }
}

#[test]
fn a_damaged_key_in_a_backup_is_refused() {
    let mut a = mem();
    a.ui_state_put(THREAD, Some("x"), at(5)).unwrap();
    let text = a.export_json(at(6)).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["data"]["ui_state"] = serde_json::json!({ "Not A Key": "x" });
    let data: export::ExportData = serde_json::from_value(v["data"].clone()).unwrap();
    v["digest"] = serde_json::json!(data.digest().unwrap());
    let err = Store::stage_restore(&v.to_string(), at(7)).unwrap_err();
    assert!(matches!(err, StoreError::NotBackup { .. }), "{err:?}");
}
