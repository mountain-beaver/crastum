//! Durable work: reopen after saving, duplicate delivery, re-validation on load, plan
//! book, preferences, own topics.

mod common;

use atlas_core::assessment::AssessmentKind;
use atlas_core::model::Mode;
use atlas_store::*;
use common::*;
use serde_json::json;

#[test]
fn reopen_after_two_threads_a_note_an_interrupted_exam_and_a_draft() {
    let dir = fresh_dir("reopen");
    let (threads, sine_state, own_state, notes, run, session, status) = {
        let mut s = open(&dir, at(0));
        populate(&mut s);
        (
            s.thread_list(false).unwrap(),
            s.thread_state("t-sine").unwrap().unwrap(),
            s.thread_state("t-own").unwrap().unwrap(),
            s.notes().unwrap(),
            s.run_status("r-exam").unwrap(),
            s.session_open("s-1").unwrap(),
            s.status().unwrap(),
        )
    };
    // The process ends here (store dropped); a new one opens the same file.
    let mut s = open(&dir, at(100));
    assert_eq!(s.migration().from, SCHEMA_VERSION, "no migration on reopen");
    let listed = s.thread_list(false).unwrap();
    assert_eq!(listed, threads);
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .any(|t| t.kind == ThreadKind::Own && t.topic.is_none())
    );
    // Private note and draft of the lesson thread, draft of the own topic.
    let st = s.thread_state("t-sine").unwrap().unwrap();
    assert_eq!(st, sine_state);
    assert_eq!(st.note, "sin is the height");
    assert_eq!(st.draft, "why 0.5?");
    assert_eq!(st.scene, json!({"angle": 58}));
    assert_eq!(st.session_id.as_deref(), Some("s-1"));
    assert_eq!(s.thread_state("t-own").unwrap().unwrap(), own_state);
    assert_eq!(s.notes().unwrap(), notes);
    // The interrupted exam resumes at the same item with the partial input.
    let resumed = s.run_status("r-exam").unwrap();
    assert_eq!(resumed, run);
    assert_eq!(resumed.cursor, 1);
    assert!(!resumed.finished);
    assert_eq!(resumed.kind, AssessmentKind::Exam);
    assert_eq!(resumed.current.as_ref().unwrap().pending, "0.4");
    assert_eq!(s.runs_open().unwrap(), vec![run]);
    // The session comes back re-validated, with its attempts and hint.
    let reopened = s.session_open("s-1").unwrap();
    assert_eq!(reopened, session);
    assert_eq!(reopened.view.attempts, 2);
    assert_eq!(reopened.view.hints_used, 1);
    assert_eq!(reopened.view.solved, Some(true));
    let now = s.status().unwrap();
    assert_eq!(now.inventory, status.inventory);
    assert_eq!(now.data_rev, status.data_rev);
    assert_eq!(s.preferences().unwrap().theme, Theme::Light);
    assert_eq!(s.plan_book().unwrap().revisions().len(), 1);
}

#[test]
fn reopen_thread_detail_holds_everything_the_view_needs() {
    let dir = fresh_dir("reopen-detail");
    drop({
        let mut s = open(&dir, at(0));
        populate(&mut s);
        s
    });
    let mut s = open(&dir, at(50));
    let d = s.thread_open("t-sine").unwrap();
    assert_eq!(d.thread.title, "Sine as height");
    assert_eq!(d.state.as_ref().unwrap().note, "sin is the height");
    assert_eq!(d.session_error, None);
    let session = d.session.as_ref().unwrap();
    assert_eq!(session.view.task.as_str(), "sine-30");
    // Two conversation messages and two attempt messages, in order.
    let ordinals: Vec<u32> = d.messages.iter().map(|m| m.ordinal).collect();
    assert_eq!(ordinals, vec![1, 2, 3, 4]);
    assert_eq!(d.messages[1].status, MessageStatus::Interrupted);
    assert_eq!(d.messages[0].attachment, Some(json!({"angle": 30})));
    assert!(d.messages[2].attempt_id.is_some());
    assert_eq!(d.runs.len(), 1);
    let own = s.thread_open("t-own").unwrap();
    assert!(own.session.is_none() && own.runs.is_empty());
    assert_eq!(own.state.unwrap().draft, "where do they go");
}

#[test]
fn duplicate_event_records_one_attempt_and_returns_the_same_receipt() {
    let mut s = mem();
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
    let a = answer(json!({"kind":"numeric","value":0.7}));
    let first = s.attempt_submit("s", "e-1", a.clone(), at(1)).unwrap();
    let rev = s.status().unwrap().data_rev;
    let again = s.attempt_submit("s", "e-1", a, at(2)).unwrap();
    assert!(!first.replayed);
    assert!(again.replayed);
    assert_eq!(again.receipt, first.receipt);
    let st = s.status().unwrap();
    assert_eq!(st.inventory.attempts, 1);
    assert_eq!(st.inventory.messages, 1);
    assert_eq!(st.data_rev, rev, "a replay writes nothing");
}

#[test]
fn duplicate_event_with_another_answer_is_a_conflict() {
    let mut s = mem();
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
    s.attempt_submit(
        "s",
        "e-1",
        answer(json!({"kind":"numeric","value":0.7})),
        at(1),
    )
    .unwrap();
    let err = s
        .attempt_submit(
            "s",
            "e-1",
            answer(json!({"kind":"numeric","value":0.5})),
            at(2),
        )
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    assert!(!err.retryable());
    assert_eq!(s.status().unwrap().inventory.attempts, 1);
}

#[test]
fn duplicate_event_after_a_restart_is_still_a_replay() {
    let dir = fresh_dir("dup-restart");
    let first = {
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
        s.attempt_submit(
            "s",
            "e-1",
            answer(json!({"kind":"numeric","value":0.5})),
            at(1),
        )
        .unwrap()
        // The response is lost: the process ends before the view sees it.
    };
    let mut s = open(&dir, at(10));
    let again = s
        .attempt_submit(
            "s",
            "e-1",
            answer(json!({"kind":"numeric","value":0.5})),
            at(11),
        )
        .unwrap();
    assert!(again.replayed);
    assert_eq!(again.receipt, first.receipt);
    assert_eq!(s.status().unwrap().inventory.attempts, 1);
}

#[test]
fn duplicate_event_reused_in_another_session_is_a_conflict() {
    let mut s = mem();
    s.pack_register(&sine(), at(0)).unwrap();
    s.thread_create(&lesson("t", "Sine"), at(0)).unwrap();
    s.thread_create(&lesson("u", "Sine again"), at(0)).unwrap();
    s.session_begin(
        "t",
        "s1",
        ("atlas.sine", 1),
        "sine-30",
        Mode::Guided,
        1,
        at(0),
    )
    .unwrap();
    s.session_begin(
        "u",
        "s2",
        ("atlas.sine", 1),
        "sine-30",
        Mode::Guided,
        1,
        at(0),
    )
    .unwrap();
    s.attempt_submit(
        "s1",
        "e-1",
        answer(json!({"kind":"numeric","value":0.5})),
        at(1),
    )
    .unwrap();
    let err = s
        .attempt_submit(
            "s2",
            "e-1",
            answer(json!({"kind":"numeric","value":0.5})),
            at(2),
        )
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    assert_eq!(s.status().unwrap().inventory.attempts, 1);
    assert_eq!(
        s.session_open("s2").unwrap().view.attempts,
        0,
        "nothing partial"
    );
}

#[test]
fn duplicate_message_and_thread_deliveries_are_idempotent() {
    let mut s = mem();
    let t = lesson("t", "Sine");
    let a = s.thread_create(&t, at(0)).unwrap();
    assert_eq!(s.thread_create(&t, at(5)).unwrap(), a);
    let err = s
        .thread_create(
            &NewThread {
                title: "Other".into(),
                ..t.clone()
            },
            at(6),
        )
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    let m = NewMessage {
        id: "m".into(),
        thread_id: "t".into(),
        kind: MessageKind::Learner,
        body: "hi".into(),
        attachment: None,
        status: MessageStatus::Complete,
    };
    let first = s.message_append(&m, at(1)).unwrap();
    assert_eq!(s.message_append(&m, at(2)).unwrap(), first);
    assert_eq!(s.messages("t").unwrap().len(), 1);
    let err = s
        .message_append(
            &NewMessage {
                body: "changed".into(),
                ..m
            },
            at(3),
        )
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
}

#[test]
fn stale_working_state_never_overwrites_newer_work() {
    let mut s = mem();
    s.thread_create(&own("t", "Rivers"), at(0)).unwrap();
    s.thread_state_save(&state("t", 5, "n5", "d5", 1), at(1))
        .unwrap();
    for seq in [5, 4, 0] {
        let err = s
            .thread_state_save(&state("t", seq, "old", "old", 0), at(2))
            .unwrap_err();
        assert_eq!(err, StoreError::Stale { current: 5 });
    }
    assert_eq!(s.thread_state("t").unwrap().unwrap().note, "n5");
}

#[test]
fn tampered_session_snapshot_is_refused_on_load_but_the_thread_still_opens() {
    let dir = fresh_dir("tamper-session");
    drop({
        let mut s = open(&dir, at(0));
        populate(&mut s);
        s
    });
    {
        // Flip the stored correctness of the first (wrong) attempt.
        let c = raw(&dir);
        let snap: String = c
            .query_row("SELECT snapshot FROM session WHERE id='s-1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&snap).unwrap();
        v["attempts"][0]["correct"] = json!(true);
        c.execute(
            "UPDATE session SET snapshot=?1 WHERE id='s-1'",
            [v.to_string()],
        )
        .unwrap();
    }
    let mut s = open(&dir, at(1));
    let err = s.session_open("s-1").unwrap_err();
    assert_eq!(err.code(), "corrupt");
    let err = s
        .attempt_submit(
            "s-1",
            "e-9",
            answer(json!({"kind":"numeric","value":0.5})),
            at(2),
        )
        .unwrap_err();
    assert_eq!(
        err.code(),
        "corrupt",
        "no input is accepted for an invalid session"
    );
    let d = s.thread_open("t-sine").unwrap();
    assert!(d.session.is_none());
    assert_eq!(d.session_error, Some("corrupt"));
    assert_eq!(d.state.unwrap().note, "sin is the height");
}

#[test]
fn session_whose_pack_changed_is_refused() {
    let dir = fresh_dir("tamper-pack");
    drop({
        let mut s = open(&dir, at(0));
        populate(&mut s);
        s
    });
    {
        let c = raw(&dir);
        c.execute("UPDATE pack SET digest='0000' WHERE id='atlas.sine'", [])
            .unwrap();
    }
    let mut s = Store::open(&dir, at(1)).unwrap();
    assert_eq!(s.session_open("s-1").unwrap_err().code(), "corrupt");
    // The host registers its built-in packs at startup: the changed row is reported.
    let err = s.register_builtin_packs(&builtins(), at(2)).unwrap_err();
    assert_eq!(err.code(), "conflict");
    let err = s.pack_register(&sine(), at(2)).unwrap_err();
    assert_eq!(
        err.code(),
        "conflict",
        "another digest at the same revision"
    );
}

#[test]
fn exam_session_withholds_correctness_and_takes_one_answer() {
    let mut s = mem();
    s.pack_register(&sine(), at(0)).unwrap();
    s.thread_create(&lesson("t", "Sine"), at(0)).unwrap();
    s.session_begin("t", "x", ("atlas.sine", 1), "sine-30", Mode::Exam, 1, at(0))
        .unwrap();
    let out = s
        .attempt_submit(
            "x",
            "e-1",
            answer(json!({"kind":"numeric","value":0.5})),
            at(1),
        )
        .unwrap();
    assert_eq!(out.receipt.correct, None);
    assert_eq!(out.next, None);
    let err = s
        .attempt_submit(
            "x",
            "e-2",
            answer(json!({"kind":"numeric","value":0.4})),
            at(2),
        )
        .unwrap_err();
    assert_eq!(err.code(), "session");
    let err = s.hint_request("x", "h-1", at(3)).unwrap_err();
    assert_eq!(err.code(), "session");
    let md = s.thread_markdown("t", at(4)).unwrap();
    assert!(md.contains("recorded (shown after the run)"), "{md}");
    assert!(!md.contains("| correct |"), "{md}");
}

#[test]
fn assessment_run_finishes_once_and_keeps_its_order() {
    let mut s = mem();
    s.pack_register(&sine(), at(0)).unwrap();
    let start = s
        .run_start(
            "r",
            None,
            AssessmentKind::QuickCheck,
            ("atlas.sine", 1),
            3,
            at(0),
        )
        .unwrap();
    assert!(start.total >= 2);
    let mut prompts = Vec::new();
    let mut status = start;
    while let Some(item) = status.current.clone() {
        prompts.push(item.prompt.clone());
        status = s.run_answer("r", any_answer_for(&status), at(1)).unwrap();
    }
    let result = s.run_finish("r", at(2)).unwrap();
    assert_eq!(result.total as usize, prompts.len());
    assert_eq!(
        s.run_finish("r", at(9)).unwrap(),
        result,
        "finishing again keeps the first"
    );
    assert!(s.runs_open().unwrap().is_empty());
    // The same seed gives the same order in a fresh run.
    let again = s
        .run_start(
            "r2",
            None,
            AssessmentKind::QuickCheck,
            ("atlas.sine", 1),
            3,
            at(3),
        )
        .unwrap();
    assert_eq!(again.current.as_ref().unwrap().prompt, prompts[0]);
    // A retried delivery of the same request returns the stored run, unchanged.
    let rev = s.status().unwrap().data_rev;
    let retried = s
        .run_start(
            "r2",
            None,
            AssessmentKind::QuickCheck,
            ("atlas.sine", 1),
            3,
            at(4),
        )
        .unwrap();
    assert_eq!(retried, again);
    assert_eq!(s.status().unwrap().data_rev, rev, "nothing written");
    // Another request under the same identifier is a conflict.
    assert_eq!(
        s.run_start(
            "r2",
            None,
            AssessmentKind::Exam,
            ("atlas.sine", 1),
            3,
            at(5)
        )
        .unwrap_err()
        .code(),
        "conflict"
    );
    assert_eq!(
        s.run_start(
            "r2",
            Some("t-none"),
            AssessmentKind::QuickCheck,
            ("atlas.sine", 1),
            3,
            at(5)
        )
        .unwrap_err()
        .code(),
        "not_found",
        "an unknown thread is refused first"
    );
}

#[test]
fn plan_book_apply_and_undo_survive_a_restart() {
    let dir = fresh_dir("plan");
    {
        let mut s = open(&dir, at(0));
        let c = atlas_core::plan::StudyConstraints {
            days_per_week: 4,
            minutes_per_session: 30,
            weeks: 4,
        };
        let p1 = s.plan_propose("Trig", c, plan_nodes()).unwrap();
        assert_eq!(p1.budget.total_minutes, 480);
        s.plan_apply(p1.clone(), &Default::default(), at(1))
            .unwrap();
        // A stale proposal (computed before the first apply) is refused.
        let err = s.plan_apply(p1, &Default::default(), at(2)).unwrap_err();
        assert_eq!(err.code(), "conflict");
        let p2 = s
            .plan_propose_placement(&[serde_json::from_value(json!("unit-circle")).unwrap()])
            .unwrap();
        s.plan_apply(p2, &Default::default(), at(3)).unwrap();
        assert_eq!(s.plan_book().unwrap().active().unwrap().rev.0, 2);
        s.plan_undo(at(4)).unwrap();
    }
    let mut s = open(&dir, at(5));
    let book = s.plan_book().unwrap();
    assert_eq!(book.revisions().len(), 2);
    assert_eq!(book.active().unwrap().rev.0, 1);
    let c = raw(&dir);
    let active: i64 = c
        .query_row("SELECT count(*) FROM plan WHERE status='active'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(active, 1);
    assert_eq!(count(&c, "plan_node"), 6);
}

#[test]
fn preferences_are_whitelisted_and_persist() {
    let dir = fresh_dir("prefs");
    {
        let mut s = open(&dir, at(0));
        assert_eq!(s.preferences().unwrap(), Preferences::default());
        let p = s
            .preferences_update(
                &PreferencePatch {
                    grid: Some(false),
                    mode: Some(StudyMode::Solo),
                    skills_off: Some(vec!["hints".into(), "hints".into()]),
                    plan_view: Some(PlanView::Graph),
                    ..Default::default()
                },
                at(1),
            )
            .unwrap();
        assert_eq!(p.skills_off, vec!["hints".to_owned()]);
        let err = s
            .preferences_update(
                &PreferencePatch {
                    skills_off: Some(vec!["audit".into()]),
                    ..Default::default()
                },
                at(2),
            )
            .unwrap_err();
        assert_eq!(err.code(), "invalid");
        // Unknown fields never reach the store.
        assert!(serde_json::from_value::<PreferencePatch>(json!({"api_key": "x"})).is_err());
    }
    let mut s = open(&dir, at(3));
    let p = s.preferences().unwrap();
    assert_eq!(
        (p.grid, p.mode, p.theme),
        (false, StudyMode::Solo, Theme::Dark)
    );
    // Stage 04: the curriculum view is a preference and survives a reopen.
    assert_eq!(p.plan_view, PlanView::Graph);
}

#[test]
fn own_topics_and_lessons_follow_their_rules() {
    let mut s = mem();
    s.thread_create(&own("o", "Bird migration"), at(0)).unwrap();
    let bad = [
        NewThread {
            topic: Some("sine".into()),
            ..own("o2", "x")
        },
        NewThread {
            topic: None,
            ..lesson("l", "x")
        },
        NewThread {
            title: "  ".into(),
            ..own("o3", "x")
        },
        NewThread {
            title: "a\u{0}b".into(),
            ..own("o4", "x")
        },
        NewThread {
            id: "has space".into(),
            ..own("x", "x")
        },
        NewThread {
            title: "x".repeat(MAX_TITLE_CHARS + 1),
            ..own("o5", "x")
        },
    ];
    for t in bad {
        assert_eq!(
            s.thread_create(&t, at(1)).unwrap_err().code(),
            "invalid",
            "{t:?}"
        );
    }
    let err = s
        .thread_state_save(
            &ThreadStateSave {
                note: "x".repeat(MAX_TEXT_BYTES + 1),
                ..state("o", 1, "", "", 0)
            },
            at(2),
        )
        .unwrap_err();
    assert_eq!(err.code(), "invalid");
    let deep = (0..20).fold(json!(1), |v, _| json!([v]));
    let err = s
        .thread_state_save(
            &ThreadStateSave {
                scene: deep,
                ..state("o", 1, "", "", 0)
            },
            at(2),
        )
        .unwrap_err();
    assert_eq!(err.code(), "invalid");
    assert_eq!(s.thread_state("o").unwrap(), None, "nothing partial");
    assert_eq!(
        s.thread_state_save(&state("missing", 1, "", "", 0), at(3))
            .unwrap_err()
            .code(),
        "not_found"
    );
}

#[test]
fn draft_and_hint_are_recorded_in_the_session_snapshot() {
    let dir = fresh_dir("draft");
    {
        let mut s = open(&dir, at(0));
        s.pack_register(&sine(), at(0)).unwrap();
        s.thread_create(&lesson("t", "Sine"), at(0)).unwrap();
        let opened = s
            .session_begin(
                "t",
                "s",
                ("atlas.sine", 1),
                "highest-point",
                Mode::Guided,
                1,
                at(0),
            )
            .unwrap();
        assert!(opened.view.scene.is_some());
        let scene = serde_json::from_value(json!({"kind":"unit_circle","values":[58]})).unwrap();
        s.draft_save("s", 1, scene, at(1)).unwrap();
        let stale = serde_json::from_value(json!({"kind":"unit_circle","values":[10]})).unwrap();
        assert_eq!(
            s.draft_save("s", 1, stale, at(2)).unwrap_err().code(),
            "conflict"
        );
        s.hint_request("s", "h-1", at(3)).unwrap();
        // Beginning the same session again returns it unchanged.
        let same = s
            .session_begin(
                "t",
                "s",
                ("atlas.sine", 1),
                "highest-point",
                Mode::Guided,
                1,
                at(4),
            )
            .unwrap();
        assert_eq!(same.view.draft_seq, 1);
        let err = s
            .session_begin(
                "t",
                "s",
                ("atlas.sine", 1),
                "sine-30",
                Mode::Guided,
                1,
                at(4),
            )
            .unwrap_err();
        assert_eq!(err.code(), "conflict");
    }
    let mut s = open(&dir, at(5));
    let v = s.session_open("s").unwrap().view;
    assert_eq!(v.draft_seq, 1);
    assert_eq!(v.hints_used, 1);
    assert_eq!(
        serde_json::to_value(v.scene.unwrap()).unwrap(),
        json!({"kind":"unit_circle","values":[58]})
    );
}

#[test]
fn duplicate_message_id_in_another_thread_is_a_conflict() {
    let mut s = mem();
    s.thread_create(&lesson("t-a", "A"), at(0)).unwrap();
    s.thread_create(&own("t-b", "B"), at(0)).unwrap();
    let m = NewMessage {
        id: "m-shared".into(),
        thread_id: "t-a".into(),
        kind: MessageKind::Learner,
        body: "same text".into(),
        attachment: None,
        status: MessageStatus::Complete,
    };
    s.message_append(&m, at(1)).unwrap();
    let rev = s.status().unwrap().data_rev;
    let err = s
        .message_append(
            &NewMessage {
                thread_id: "t-b".into(),
                ..m.clone()
            },
            at(2),
        )
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    assert!(s.messages("t-b").unwrap().is_empty());
    assert_eq!(s.status().unwrap().data_rev, rev, "nothing written");
}

#[test]
fn duplicate_session_begin_selects_the_session_again() {
    let mut s = mem();
    s.thread_create(&lesson("t", "Sine"), at(0)).unwrap();
    let begin = |s: &mut Store, id: &str, task: &str, seed: u64| {
        s.session_begin("t", id, ("atlas.sine", 1), task, Mode::Guided, seed, at(1))
    };
    begin(&mut s, "s1", "sine-30", 1).unwrap();
    begin(&mut s, "s2", "sine-210", 1).unwrap();
    let current = |s: &mut Store| {
        s.thread_open("t")
            .unwrap()
            .session
            .unwrap()
            .view
            .session_id
            .as_str()
            .to_owned()
    };
    assert_eq!(current(&mut s), "s2");
    // Beginning s1 again (a retry, or the learner going back) selects it.
    begin(&mut s, "s1", "sine-30", 1).unwrap();
    assert_eq!(current(&mut s), "s1");
    // Already selected: nothing is written.
    let rev = s.status().unwrap().data_rev;
    begin(&mut s, "s1", "sine-30", 1).unwrap();
    assert_eq!(s.status().unwrap().data_rev, rev);
    // The seed is part of the session's identity.
    assert_eq!(
        begin(&mut s, "s1", "sine-30", 2).unwrap_err().code(),
        "conflict"
    );
}

#[test]
fn a_corrupt_run_is_reported_and_the_thread_still_opens() {
    let dir = fresh_dir("tamper-run");
    drop({
        let mut s = open(&dir, at(0));
        populate(&mut s);
        s
    });
    raw(&dir)
        .execute(
            "UPDATE assessment_run SET state_json='{\"not\":\"a run\"}' WHERE id='r-exam'",
            [],
        )
        .unwrap();
    let mut s = open(&dir, at(1));
    let d = s.thread_open("t-sine").unwrap();
    assert_eq!(d.run_errors, vec!["r-exam".to_owned()]);
    assert!(d.runs.is_empty());
    assert!(d.session.is_some(), "the valid session still opens");
    assert_eq!(d.state.unwrap().note, "sin is the height");
}

#[test]
fn plan_node_titles_and_prerequisites_are_bounded() {
    let mut s = mem();
    let constraints = atlas_core::plan::StudyConstraints {
        days_per_week: 4,
        minutes_per_session: 30,
        weeks: 4,
    };
    let mut nodes = plan_nodes();
    nodes[0].title = "x".repeat(MAX_TITLE_CHARS + 1);
    let err = s.plan_propose("Goal", constraints, nodes).unwrap_err();
    assert_eq!(err.code(), "invalid");
    let mut nodes = plan_nodes();
    nodes[0].title = "line\nbreak".into();
    assert_eq!(
        s.plan_propose("Goal", constraints, nodes)
            .unwrap_err()
            .code(),
        "invalid"
    );
    let mut nodes = plan_nodes();
    let any = nodes[0].id.clone();
    nodes[1].requires = vec![any; atlas_core::plan::MAX_NODES + 1];
    assert_eq!(
        s.plan_propose("Goal", constraints, nodes)
            .unwrap_err()
            .code(),
        "invalid"
    );
    assert!(s.plan_propose("Goal", constraints, plan_nodes()).is_ok());
}
