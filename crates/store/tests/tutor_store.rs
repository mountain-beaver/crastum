//! Stage 05ui: migration 5 (tutor settings, the cost meter, generated packs) and the store
//! methods the desktop host's tutor commands use.

mod common;

use atlas_core::assessment::AssessmentKind;
use atlas_core::model::Mode;
use atlas_core::pack::Pack;
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

/// The sine pack under a learner identifier (a stand-in for a generated pack).
fn generated_pack(id: &str) -> Pack {
    let mut v: Value = serde_json::from_str(SINE).unwrap();
    v["id"] = json!(id);
    Pack::parse(&v.to_string()).expect("generated stand-in pack")
}

fn record_for(p: &Pack) -> String {
    json!({
        "pack_id": p.id().as_str(),
        "rev": p.rev().0,
        "digest": p.digest(),
        "generated": true,
        "origin": {"prompt_version": "pack-draft/2", "provider": "ollama", "model": "m",
                   "request_id": "r-1", "attempts": 1, "topic": "Sine"},
        "placement": null
    })
    .to_string()
}

/// A database at version 4, built by the first four migrations exactly as shipped.
fn version_four(dir: &std::path::Path) {
    let c = rusqlite::Connection::open(dir.join(DB_FILE)).unwrap();
    c.execute_batch(
        "CREATE TABLE schema_migration(version INTEGER PRIMARY KEY NOT NULL, name TEXT NOT NULL, sha256 TEXT NOT NULL, applied_utc INTEGER NOT NULL)",
    )
    .unwrap();
    for m in &MIGRATIONS[..4] {
        c.execute_batch(m.sql).unwrap();
        c.execute(
            "INSERT INTO schema_migration VALUES(?1,?2,?3,0)",
            rusqlite::params![
                m.version,
                m.name,
                atlas_core::digest::sha256_hex(m.sql.as_bytes())
            ],
        )
        .unwrap();
    }
    c.pragma_update(None, "user_version", 4).unwrap();
    c.execute(
        "INSERT INTO thread(id,subject,title,updated_utc) VALUES('t-old','math','Kept',1)",
        [],
    )
    .unwrap();
}

fn tables(c: &rusqlite::Connection) -> Vec<String> {
    c.prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn migration_five_upgrades_a_version_four_database_with_a_copy_first() {
    let dir = fresh_dir("tutor-upgrade");
    version_four(&dir);
    let mut s = Store::open(&dir, at(0)).unwrap();
    let report = s.migration().clone();
    // Opening runs every pending migration: 5 and, since stage MVP, 6.
    assert_eq!((report.from, report.to), (4, SCHEMA_VERSION));
    assert!(report.backup.unwrap().starts_with("pre-migration-v4-"));
    assert_eq!(s.thread_list(true).unwrap()[0].id, "t-old");
    drop(s);
    let c = raw(&dir);
    let t = tables(&c);
    for name in ["tutor_setting", "meter_record", "generated_pack"] {
        assert!(t.contains(&name.to_owned()), "{name} missing");
    }
}

#[test]
fn migration_five_failure_rolls_back_to_version_four() {
    let dir = fresh_dir("tutor-failed");
    version_four(&dir);
    let err = Store::open_injecting(&dir, at(0), FailPoint::Migration(5)).unwrap_err();
    assert_eq!(err, StoreError::WriteFailed);
    let c = raw(&dir);
    let v: i64 = c
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, 4);
    assert!(!tables(&c).contains(&"tutor_setting".to_owned()));
    drop(c);
    assert_eq!(
        Store::open(&dir, at(1)).unwrap().migration().to,
        SCHEMA_VERSION
    );
}

#[test]
fn tutor_settings_persist_across_reopen_and_refuse_bad_keys() {
    let dir = fresh_dir("tutor-settings");
    let mut s = open(&dir, at(0));
    s.tutor_setting_set("providers", &json!([{"id": "p-1"}]), at(1))
        .unwrap();
    s.tutor_setting_set("keyring", &json!(false), at(2))
        .unwrap();
    s.tutor_setting_set("keyring", &json!(true), at(3)).unwrap();
    assert!(
        s.tutor_setting_set("Bad Key", &json!(1), at(4)).is_err(),
        "keys are a closed alphabet"
    );
    let big = json!("x".repeat(MAX_SETTING_BYTES + 1));
    assert_eq!(
        s.tutor_setting_set("big", &big, at(4)).unwrap_err().code(),
        "invalid"
    );
    drop(s);
    let mut s = open(&dir, at(5));
    let all = s.tutor_settings().unwrap();
    assert_eq!(all["providers"], json!([{"id": "p-1"}]));
    assert_eq!(all["keyring"], json!(true));
    assert_eq!(all.len(), 2);
}

#[test]
fn several_tutor_settings_are_written_together_or_not_at_all() {
    let dir = fresh_dir("tutor-settings-batch");
    let mut s = open(&dir, at(0));
    s.tutor_settings_set(
        &[("providers", json!([1])), ("reported_models", json!({}))],
        at(1),
    )
    .unwrap();
    s.tutor_settings_set(&[], at(2)).unwrap();
    let big = json!("x".repeat(MAX_SETTING_BYTES + 1));
    for bad in [("big", big), ("Bad Key", json!(1))] {
        let batch = [("providers", json!([2])), bad];
        assert_eq!(
            s.tutor_settings_set(&batch, at(3)).unwrap_err().code(),
            "invalid"
        );
    }
    let all = s.tutor_settings().unwrap();
    assert_eq!(all["providers"], json!([1]), "nothing of a refused batch");
    assert_eq!(all.len(), 2);
}

fn meter(id: &str, cost: Value, usage: Value) -> NewMeterRecord {
    NewMeterRecord {
        request_id: id.into(),
        skill: "hint".into(),
        provider: "anthropic".into(),
        model: "claude-haiku-5-5".into(),
        outcome: "valid".into(),
        code: "valid".into(),
        duration_ms: 1200,
        usage,
        cost,
    }
}

#[test]
fn meter_rows_list_newest_first_and_total_with_unknown_costs_apart() {
    let mut s = mem();
    s.meter_insert(
        &meter(
            "r-1",
            json!({"kind": "estimated", "usd": 0.25, "table_date": "2026-12-16", "source": "x"}),
            json!({"input_tokens": 100, "output_tokens": 10, "cache_read_tokens": 5}),
        ),
        at(1),
    )
    .unwrap();
    s.meter_insert(
        &meter(
            "r-2",
            json!({"kind": "unknown", "reason": "cli_subscription"}),
            json!({"input_tokens": null, "output_tokens": 7}),
        ),
        at(2),
    )
    .unwrap();
    s.meter_insert(&meter("r-3", json!({"kind": "local"}), json!({})), at(3))
        .unwrap();
    let rows = s.meter_recent(2).unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r.request_id.as_str()).collect();
    assert_eq!(ids, ["r-3", "r-2"]);
    assert_eq!(rows[0].created_utc, at(3).0);
    let t = s.meter_totals().unwrap();
    assert_eq!(t.requests, 3);
    assert_eq!(t.input_tokens, 105);
    assert_eq!(t.output_tokens, 17);
    assert!((t.estimated_usd - 0.25).abs() < 1e-12);
    assert_eq!(t.unknown_cost_requests, 1);
    // Bad rows are refused before anything is written.
    let mut bad = meter("bad id with spaces", json!({}), json!({}));
    assert_eq!(s.meter_insert(&bad, at(4)).unwrap_err().code(), "invalid");
    bad.request_id = "r-4".into();
    bad.model = "m\u{7}".into();
    assert_eq!(s.meter_insert(&bad, at(4)).unwrap_err().code(), "invalid");
    assert_eq!(s.meter_totals().unwrap().requests, 3);
}

#[test]
fn meter_totals_saturate_on_huge_token_counts_instead_of_failing() {
    let mut s = mem();
    let huge =
        json!({"input_tokens": i64::MAX, "output_tokens": u64::MAX, "cache_read_tokens": i64::MAX});
    for id in ["r-1", "r-2"] {
        s.meter_insert(&meter(id, json!({"kind": "local"}), huge.clone()), at(1))
            .unwrap();
    }
    s.meter_insert(
        &meter(
            "r-3",
            json!({"kind": "unknown", "reason": "x"}),
            json!({"input_tokens": 1e30, "output_tokens": -5}),
        ),
        at(2),
    )
    .unwrap();
    let t = s.meter_totals().unwrap();
    assert_eq!(t.requests, 3);
    assert_eq!(t.input_tokens, u64::MAX);
    assert_eq!(t.output_tokens, u64::MAX);
    assert_eq!(t.unknown_cost_requests, 1);
    // Later rows and calls keep working.
    s.meter_insert(&meter("r-4", json!({"kind": "local"}), json!({})), at(3))
        .unwrap();
    assert_eq!(s.meter_totals().unwrap().requests, 4);
}

#[test]
fn generated_save_writes_pack_and_record_together_and_refuses_a_digest_mismatch() {
    let mut s = mem();
    let p = generated_pack("gen.test-1");
    let row = s.generated_save(&p, &record_for(&p), at(1)).unwrap();
    assert_eq!(
        (row.pack_id.as_str(), row.rev, row.digest.as_str()),
        ("gen.test-1", 1, p.digest())
    );
    assert_eq!(row.record["generated"], true);
    assert_eq!(row.summary.title, p.title());
    // The same save again is a no-op that keeps the stored record.
    let rev_before = s.status().unwrap().data_rev;
    assert_eq!(s.generated_save(&p, &record_for(&p), at(2)).unwrap(), row);
    assert_eq!(s.status().unwrap().data_rev, rev_before);

    // A record naming another digest is refused and nothing is written.
    let q = generated_pack("gen.test-2");
    let mut wrong: Value = serde_json::from_str(&record_for(&q)).unwrap();
    wrong["digest"] = json!("0".repeat(64));
    let err = s.generated_save(&q, &wrong.to_string(), at(3)).unwrap_err();
    assert_eq!(err.code(), "invalid");
    assert_eq!(s.generated_list().unwrap().len(), 1);
    assert_eq!(
        s.pack_get("gen.test-2", 1).unwrap_err().code(),
        "not_found",
        "the pack body was not written without its record"
    );
    // A built-in identifier can never be saved as generated.
    let builtin = sine();
    assert_eq!(
        s.generated_save(&builtin, &record_for(&builtin), at(3))
            .unwrap_err()
            .code(),
        "invalid"
    );
}

#[test]
fn generated_record_updates_keep_the_digest_and_survive_reopen() {
    let dir = fresh_dir("tutor-generated");
    let mut s = open(&dir, at(0));
    let p = generated_pack("gen.test-3");
    s.generated_save(&p, &record_for(&p), at(1)).unwrap();
    let mut cleared: Value = serde_json::from_str(&record_for(&p)).unwrap();
    cleared["generated"] = json!(false);
    let row = s
        .generated_update("gen.test-3", 1, &cleared.to_string(), at(2))
        .unwrap();
    assert_eq!(row.record["generated"], false);
    assert_eq!(row.updated_utc, at(2).0);
    let mut other = cleared.clone();
    other["digest"] = json!("f".repeat(64));
    assert_eq!(
        s.generated_update("gen.test-3", 1, &other.to_string(), at(3))
            .unwrap_err()
            .code(),
        "invalid"
    );
    drop(s);
    let mut s = open(&dir, at(4));
    let (pack, row) = s.generated_get("gen.test-3").unwrap();
    assert_eq!(pack.digest(), p.digest());
    assert_eq!(row.record["generated"], false);
    assert_eq!(s.generated_get("gen.none").unwrap_err().code(), "not_found");
}

#[test]
fn a_saved_generated_pack_runs_sessions_and_placement() {
    let mut s = mem();
    let p = generated_pack("gen.test-4");
    s.generated_save(&p, &record_for(&p), at(1)).unwrap();
    s.thread_create(&lesson("t-gen", "Generated"), at(2))
        .unwrap();
    s.session_begin(
        "t-gen",
        "s-gen",
        ("gen.test-4", 1),
        "sine-30",
        Mode::Guided,
        1,
        at(3),
    )
    .unwrap();
    let (session, pack) = s.session_with_pack("s-gen").unwrap();
    assert_eq!(session.task_id().as_str(), "sine-30");
    assert_eq!(pack.id().as_str(), "gen.test-4");
    let st = s
        .run_start(
            "run-gen",
            Some("t-gen"),
            AssessmentKind::Placement,
            ("gen.test-4", 1),
            5,
            at(4),
        )
        .unwrap();
    assert!(st.total > 0);
    let (run, ident) = s.assessment_run("run-gen").unwrap();
    assert_eq!(run.kind(), AssessmentKind::Placement);
    assert_eq!(ident, Some(("gen.test-4".to_owned(), 1)));
}

#[test]
fn backups_carry_no_tutor_settings_meter_rows_or_generated_records() {
    let mut s = mem();
    s.tutor_setting_set("providers", &json!([{"label": "PLANTED-LABEL-41"}]), at(1))
        .unwrap();
    s.meter_insert(
        &meter("r-planted-42", json!({"kind": "local"}), json!({})),
        at(2),
    )
    .unwrap();
    let p = generated_pack("gen.planted-43");
    s.generated_save(&p, &record_for(&p), at(3)).unwrap();
    let text = s.export_json(at(4)).unwrap();
    for planted in ["PLANTED-LABEL-41", "r-planted-42", "gen.planted-43"] {
        assert!(!text.contains(planted), "{planted} exported");
    }
    // A replace restore keeps them (they are not part of the backup's state).
    let staged = Store::stage_restore(&text, at(5)).unwrap();
    let preview = s.restore_preview(&staged).unwrap();
    s.restore(&staged, RestoreMode::Replace, &preview.token, at(6))
        .unwrap();
    assert_eq!(s.generated_list().unwrap().len(), 1);
    assert_eq!(s.meter_totals().unwrap().requests, 1);
    assert!(s.tutor_settings().unwrap().contains_key("providers"));
}
