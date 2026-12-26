//! Failed writes: real SQLite failures (full, read-only, busy) and injected faults in the
//! middle of a transaction. Every failure is typed, and nothing partial is kept.

mod common;

use atlas_core::model::Mode;
use atlas_store::*;
use common::*;
use serde_json::json;

fn snapshot(s: &mut Store) -> (String, StoreStatus) {
    (s.export_json(at(0)).unwrap(), s.status().unwrap())
}

#[test]
fn storage_full_is_typed_and_keeps_the_last_save() {
    let dir = fresh_dir("full");
    let mut s = open(&dir, at(0));
    s.thread_create(&own("t", "Rivers"), at(1)).unwrap();
    s.thread_state_save(&state("t", 1, "short note", "", 0), at(2))
        .unwrap();
    let before = snapshot(&mut s);
    let pages: u32 = raw(&dir)
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .unwrap();
    assert_eq!(s.limit_pages(pages).unwrap(), pages);
    let big = "x".repeat(60 * 1024);
    let err = s
        .thread_state_save(&state("t", 2, &big, "", 0), at(3))
        .unwrap_err();
    assert_eq!(err, StoreError::StorageFull);
    assert_eq!(err.code(), "storage_full");
    assert!(err.retryable());
    let after = snapshot(&mut s);
    assert_eq!(
        after, before,
        "nothing partial; the last save time is unchanged"
    );
    assert_eq!(after.1.last_saved_utc, at(2).0);
    // Space again: the same save goes through.
    s.limit_pages(1_000_000).unwrap();
    s.thread_state_save(&state("t", 2, &big, "", 0), at(4))
        .unwrap();
    assert_eq!(s.thread_state("t").unwrap().unwrap().note.len(), big.len());
}

#[cfg(unix)]
#[test]
fn read_only_database_is_typed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fresh_dir("readonly");
    {
        let mut s = open(&dir, at(0));
        s.thread_create(&own("t", "Rivers"), at(1)).unwrap();
    }
    // Checkpoint and leave rollback mode, so only the main file matters.
    {
        let c = raw(&dir);
        c.pragma_update(None, "journal_mode", "DELETE").unwrap();
    }
    let file = dir.join(DB_FILE);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let result = Store::open(&dir, at(2));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    let err = result.unwrap_err();
    assert_eq!(err, StoreError::ReadOnly);
    assert_eq!(err.code(), "read_only");
    assert!(!err.retryable());
    // The data is still there once the file is writable again.
    let mut s = open(&dir, at(3));
    assert_eq!(s.thread_list(true).unwrap().len(), 1);
}

#[test]
fn busy_database_is_typed_and_retryable() {
    let dir = fresh_dir("busy");
    let mut s = open(&dir, at(0));
    s.thread_create(&own("t", "Rivers"), at(1)).unwrap();
    let other = raw(&dir);
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let err = s
        .thread_state_save(&state("t", 1, "n", "", 0), at(2))
        .unwrap_err();
    assert_eq!(err, StoreError::Busy);
    assert!(err.retryable());
    other.execute_batch("ROLLBACK").unwrap();
    s.thread_state_save(&state("t", 1, "n", "", 0), at(3))
        .unwrap();
}

#[test]
fn injected_fault_inside_a_submission_rolls_back_every_row() {
    let dir = fresh_dir("fault-submit");
    let mut s = open(&dir, at(0));
    s.pack_register(&sine(), at(0)).unwrap();
    s.thread_create(&lesson("t", "Sine"), at(0)).unwrap();
    s.session_begin(
        "t",
        "s",
        ("atlas.sine", 1),
        "sine-30",
        Mode::Guided,
        1,
        at(0),
    )
    .unwrap();
    let before = snapshot(&mut s);
    for point in [FailPoint::AttemptInserted, FailPoint::BeforeCommit] {
        s.inject_failure(Some(point));
        let err = s
            .attempt_submit(
                "s",
                "e-1",
                answer(json!({"kind":"numeric","value":0.5})),
                at(1),
            )
            .unwrap_err();
        assert_eq!(err, StoreError::WriteFailed, "{point:?}");
        assert!(err.retryable());
        assert_eq!(snapshot(&mut s), before, "{point:?}: nothing partial");
    }
    drop(s);
    // Reopen after the failures: no attempt, submission, review or message row.
    let c = raw(&dir);
    for table in ["attempt", "submission", "review", "message"] {
        assert_eq!(count(&c, table), 0, "{table}");
    }
    drop(c);
    let mut s = open(&dir, at(2));
    assert_eq!(s.session_open("s").unwrap().view.attempts, 0);
    // The retry after the failure succeeds once and only once.
    let ok = s
        .attempt_submit(
            "s",
            "e-1",
            answer(json!({"kind":"numeric","value":0.5})),
            at(3),
        )
        .unwrap();
    assert!(!ok.replayed);
    assert_eq!(ok.receipt.correct, Some(true));
}

#[test]
fn injected_fault_in_a_working_state_save_keeps_the_previous_state() {
    let mut s = mem();
    s.thread_create(&own("t", "Rivers"), at(0)).unwrap();
    s.thread_state_save(&state("t", 1, "v1", "d1", 1), at(1))
        .unwrap();
    s.inject_failure(Some(FailPoint::ThreadStateWritten));
    let err = s
        .thread_state_save(&state("t", 2, "v2", "d2", 2), at(2))
        .unwrap_err();
    assert_eq!(err.code(), "write_failed");
    let st = s.thread_state("t").unwrap().unwrap();
    assert_eq!((st.seq, st.note.as_str()), (1, "v1"));
    assert_eq!(s.status().unwrap().last_saved_utc, at(1).0);
    s.inject_failure(None);
    s.thread_state_save(&state("t", 2, "v2", "d2", 2), at(3))
        .unwrap();
}

#[test]
fn injected_fault_halfway_through_a_replace_keeps_the_old_data() {
    let mut here = mem();
    populate(&mut here);
    here.thread_create(&own("t-local", "Local only"), at(30))
        .unwrap();
    let mut other = mem();
    other
        .thread_create(&own("t-other", "Other"), at(1))
        .unwrap();
    let theirs = other.export_json(at(2)).unwrap();
    let before = snapshot(&mut here);
    let staged = Store::stage_restore(&theirs, at(40)).unwrap();
    let preview = here.restore_preview(&staged).unwrap();
    here.inject_failure(Some(FailPoint::RestoreHalfway));
    let err = here
        .restore(&staged, RestoreMode::Replace, &preview.token, at(41))
        .unwrap_err();
    assert_eq!(err.code(), "write_failed");
    assert_eq!(snapshot(&mut here), before, "the old data is intact");
    here.inject_failure(None);
    here.restore(&staged, RestoreMode::Replace, &preview.token, at(42))
        .unwrap();
    assert_eq!(here.thread_list(true).unwrap().len(), 1);
}

#[test]
fn injected_fault_in_every_kind_of_write_is_atomic() {
    let mut s = mem();
    populate(&mut s);
    // Every write below must reach its commit: an unsolved session with hints left, two
    // plan revisions to undo, a fresh proposal to apply.
    s.session_begin(
        "t-own",
        "s-open",
        ("atlas.sine", 1),
        "highest-point",
        Mode::Guided,
        1,
        at(40),
    )
    .unwrap();
    let proposal = s
        .plan_propose(
            "Trigonometry, faster",
            atlas_core::plan::StudyConstraints {
                days_per_week: 5,
                minutes_per_session: 45,
                weeks: 3,
            },
            plan_nodes(),
        )
        .unwrap();
    s.plan_apply(proposal, &Default::default(), at(41)).unwrap();
    let next = s
        .plan_propose(
            "Trigonometry, slower",
            atlas_core::plan::StudyConstraints {
                days_per_week: 3,
                minutes_per_session: 30,
                weeks: 6,
            },
            plan_nodes(),
        )
        .unwrap();
    let exam = s.run_status("r-exam").unwrap();
    let before = snapshot(&mut s);
    s.inject_failure(Some(FailPoint::BeforeCommit));
    let n = Note {
        id: "n-2".into(),
        topic: None,
        thread_id: None,
        body: "x".into(),
        updated_utc: 0,
    };
    let m = NewMessage {
        id: "m-new".into(),
        thread_id: "t-own".into(),
        kind: MessageKind::Learner,
        body: "x".into(),
        attachment: None,
        status: MessageStatus::Complete,
    };
    let scene: atlas_core::scene::SceneState =
        serde_json::from_value(json!({"kind":"unit_circle","values":[58]})).unwrap();
    let results = [
        (
            "thread_create",
            s.thread_create(&own("t-new", "New"), at(50)).map(|_| ()),
        ),
        (
            "thread_rename",
            s.thread_rename("t-own", "Renamed", at(50)).map(|_| ()),
        ),
        (
            "thread_archive",
            s.thread_archive("t-own", true, at(50)).map(|_| ()),
        ),
        (
            "thread_pin",
            s.thread_pin("t-own", true, at(50)).map(|_| ()),
        ),
        (
            "thread_set_mode",
            s.thread_set_mode("t-own", ThreadMode::Solo, at(50))
                .map(|_| ()),
        ),
        ("thread_delete", s.thread_delete("t-own", at(50))),
        (
            "thread_state_save",
            s.thread_state_save(&state("t-own", 99, "n", "d", 10), at(50))
                .map(|_| ()),
        ),
        ("message_append", s.message_append(&m, at(50)).map(|_| ())),
        ("note_save", s.note_save(&n, at(50)).map(|_| ())),
        ("note_delete", s.note_delete("n-1", at(50))),
        (
            "preferences_update",
            s.preferences_update(
                &PreferencePatch {
                    grid: Some(false),
                    ..Default::default()
                },
                at(50),
            )
            .map(|_| ()),
        ),
        (
            "session_begin",
            s.session_begin(
                "t-own",
                "s-new",
                ("atlas.sine", 1),
                "sine-30",
                Mode::Solo,
                1,
                at(50),
            )
            .map(|_| ()),
        ),
        (
            "draft_save",
            s.draft_save("s-open", 5, scene, at(50)).map(|_| ()),
        ),
        (
            "hint_request",
            s.hint_request("s-open", "h-1", at(50)).map(|_| ()),
        ),
        (
            "attempt_submit",
            s.attempt_submit(
                "s-open",
                "e-new",
                answer(json!({"kind":"unit_circle","values":[45]})),
                at(50),
            )
            .map(|_| ()),
        ),
        (
            "run_start",
            s.run_start(
                "r-new",
                None,
                atlas_core::assessment::AssessmentKind::QuickCheck,
                ("atlas.sine", 1),
                1,
                at(50),
            )
            .map(|_| ()),
        ),
        (
            "run_pending_save",
            s.run_pending_save("r-exam", "0.9", at(50)).map(|_| ()),
        ),
        (
            "run_answer",
            s.run_answer("r-exam", any_answer_for(&exam), at(50))
                .map(|_| ()),
        ),
        (
            "plan_apply",
            s.plan_apply(next, &Default::default(), at(50)).map(|_| ()),
        ),
        ("plan_undo", s.plan_undo(at(50)).map(|_| ())),
    ];
    for (name, r) in &results {
        let e = r.as_ref().unwrap_err();
        assert_eq!(
            e.code(),
            "write_failed",
            "{name} must reach its commit: {e:?}"
        );
    }
    assert_eq!(snapshot(&mut s), before);
}
