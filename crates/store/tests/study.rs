//! Stage 04 in the store: evidence fields, review answers under FSRS, the review queue
//! with its daily limit and the misconception repair, calibration, the knowledge map,
//! the plan graph, mixed checks, and backups of version 1 and 2.

mod common;

use std::collections::BTreeSet;

use atlas_core::assessment::AssessmentKind;
use atlas_core::evidence::AnswerEvidence;
use atlas_core::map::{MapCategory, NodeState};
use atlas_core::model::{Mode, NodeId, UtcMillis};
use atlas_core::review::{DAY_MS, Grade};
use atlas_core::schedule::{QueueReason, ReviewKind};
use atlas_store::*;
use common::*;
use serde_json::json;

fn ev(reasoning: Option<&str>, confidence: Option<i64>) -> Option<AnswerEvidence> {
    Some(AnswerEvidence {
        reasoning: reasoning.map(str::to_owned),
        confidence,
    })
}

fn num(v: f64) -> atlas_core::answer::Answer {
    answer(json!({"kind":"numeric","value":v}))
}

fn key(k: &str) -> atlas_core::answer::Answer {
    answer(json!({"kind":"choice","key":k}))
}

/// A thread and a guided session on one sine task.
fn session(s: &mut Store, id: &str, task: &str, minute: i64) {
    if s.thread_open("t-sine").is_err() {
        s.thread_create(&lesson("t-sine", "Sine as height"), at(minute))
            .unwrap();
    }
    s.session_begin(
        "t-sine",
        id,
        ("atlas.sine", 1),
        task,
        Mode::Guided,
        7,
        at(minute),
    )
    .unwrap();
}

fn review(
    task: &str,
    kind: ReviewKind,
    event: &str,
    a: atlas_core::answer::Answer,
) -> ReviewAnswerRequest {
    ReviewAnswerRequest {
        pack_id: "atlas.sine".into(),
        pack_rev: 1,
        task_id: task.into(),
        kind,
        client_event: event.into(),
        answer: a,
        evidence: None,
        variant: 0,
    }
}

#[test]
fn evidence_is_stored_apart_from_grading_and_is_part_of_the_replay_identity() {
    let mut s = mem();
    session(&mut s, "s-1", "sine-30", 1);
    let with = s
        .attempt_submit_with_evidence(
            "s-1",
            "e-1",
            num(0.866),
            ev(Some("I read the\r\nhorizontal side"), Some(5)),
            at(2),
        )
        .unwrap();
    // The same answer without evidence in another store grades identically.
    let mut b = mem();
    session(&mut b, "s-1", "sine-30", 1);
    let without = b.attempt_submit("s-1", "e-1", num(0.866), at(2)).unwrap();
    assert_eq!(with.receipt, without.receipt);
    // A replay must carry the same (normalized) evidence.
    let again = s
        .attempt_submit_with_evidence(
            "s-1",
            "e-1",
            num(0.866),
            ev(Some("I read the\nhorizontal side"), Some(5)),
            at(3),
        )
        .unwrap();
    assert!(again.replayed);
    for other in [
        None,
        ev(Some("other"), Some(5)),
        ev(Some("I read the\nhorizontal side"), Some(4)),
    ] {
        let e = s
            .attempt_submit_with_evidence("s-1", "e-1", num(0.866), other, at(3))
            .unwrap_err();
        assert_eq!(e.code(), "conflict");
    }
    // Invalid evidence is refused before anything is written.
    let rev = s.status().unwrap().data_rev;
    for bad in [
        ev(Some("tab\there"), None),
        ev(None, Some(0)),
        ev(None, Some(6)),
        ev(Some(&"x".repeat(2001)), None),
    ] {
        let e = s
            .attempt_submit_with_evidence("s-1", "e-9", num(0.5), bad, at(4))
            .unwrap_err();
        assert_eq!(e.code(), "invalid");
    }
    assert_eq!(s.status().unwrap().data_rev, rev);
    // Blank evidence is no evidence.
    let blank = s
        .attempt_submit_with_evidence("s-1", "e-2", num(0.5), ev(Some("  "), None), at(5))
        .unwrap();
    assert!(!blank.replayed);
    let cal = s.calibration().unwrap();
    assert_eq!(cal.len(), 1);
    assert_eq!(
        (cal[0].answered, cal[0].correct, cal[0].sure_but_wrong),
        (1, 0, 1)
    );
}

#[test]
fn review_answers_are_idempotent_and_move_fsrs_memory() {
    let mut s = mem();
    session(&mut s, "s-1", "sine-30", 1);
    s.attempt_submit("s-1", "e-1", num(0.5), at(2)).unwrap();
    let opened = s.session_open("s-1").unwrap();
    let _ = opened;
    // The session's first-try success seeds FSRS memory.
    let q = s.review_queue(None, None, at(3)).unwrap();
    assert!(q.items.is_empty(), "nothing is due yet");
    let due = q.next_due_utc.expect("a next due time");
    assert!(due.0 >= at(2).0 + DAY_MS, "at least a day: {due:?}");
    // Two days later the review is due, then a delayed transfer replaces it.
    let later = UtcMillis(at(2).0 + 10 * DAY_MS);
    let q = s.review_queue(None, None, later).unwrap();
    assert_eq!(q.items.len(), 1);
    let item = &q.items[0];
    assert_eq!(item.item.kind, ReviewKind::DelayedTransfer);
    assert_eq!(item.pack_rev, 1);
    assert!(
        !serde_json::to_string(&item.task_view)
            .unwrap()
            .contains("\"value\":0.5")
    );
    let mut req = review("sine-30", ReviewKind::DelayedTransfer, "r-1", num(0.5));
    req.evidence = ev(Some("half the radius"), Some(4));
    let first = s.review_answer(req.clone(), later).unwrap();
    assert!(!first.replayed);
    assert_eq!(first.receipt.grade, Grade::DelayedTransfer);
    assert!(first.receipt.due_utc.0 > later.0 + DAY_MS);
    let again = s
        .review_answer(req.clone(), UtcMillis(later.0 + 5))
        .unwrap();
    assert!(again.replayed);
    assert_eq!(again.receipt, first.receipt);
    let mut other = req.clone();
    other.answer = num(0.4);
    assert_eq!(
        s.review_answer(other, later).unwrap_err().code(),
        "conflict"
    );
    let mut other = req;
    other.evidence = None;
    assert_eq!(
        s.review_answer(other, later).unwrap_err().code(),
        "conflict"
    );
    // The queue counts today's answers against the limit.
    let q = s
        .review_queue(Some(1), None, UtcMillis(later.0 + 10))
        .unwrap();
    assert_eq!((q.answered_today, q.remaining_today), (1, 0));
    // A delayed transfer of a picking task is refused; a wrong answer is graded.
    let e = s
        .review_answer(
            review("sign-210", ReviewKind::DelayedTransfer, "r-2", key("neg")),
            later,
        )
        .unwrap_err();
    assert_eq!(e.code(), "invalid");
    let wrong = s
        .review_answer(
            review("sine-210", ReviewKind::Review, "r-3", num(0.5)),
            later,
        )
        .unwrap();
    assert_eq!(wrong.receipt.grade, Grade::NotYet);
    assert_eq!(
        wrong.receipt.misconception.map(|m| m.tag),
        Some("quadrant-sign".into())
    );
    // Bad requests.
    let e = s
        .review_answer(review("nope", ReviewKind::Review, "r-4", num(1.0)), later)
        .unwrap_err();
    assert_eq!(e.code(), "not_found");
    let e = s.review_queue(Some(500), None, later).unwrap_err();
    assert_eq!(e.code(), "invalid");
    let e = s
        .review_queue(None, Some(UtcMillis(later.0 + 1)), later)
        .unwrap_err();
    assert_eq!(e.code(), "invalid");
}

#[test]
fn a_repeated_misconception_brings_a_repair_forward() {
    let mut s = mem();
    session(&mut s, "s-1", "sign-210", 1);
    s.attempt_submit("s-1", "e-1", key("pos"), at(2)).unwrap();
    let q = s.review_queue(None, None, at(3)).unwrap();
    assert!(
        q.items
            .iter()
            .all(|i| !matches!(i.item.reason, QueueReason::Repair { .. })),
        "one occurrence is not a pattern"
    );
    session(&mut s, "s-2", "sine-210", 4);
    s.attempt_submit("s-2", "e-2", num(0.5), at(5)).unwrap();
    // Missed a minute ago: not asked again today (D-113), but first thing tomorrow.
    let q = s.review_queue(None, None, at(6)).unwrap();
    assert_eq!(q.items, []);
    let tomorrow = |m: i64| UtcMillis(at(m).0 + DAY_MS);
    let q = s.review_queue(None, None, tomorrow(6)).unwrap();
    let first = &q.items[0];
    match &first.item.reason {
        QueueReason::Repair { tag, occurrences } => {
            assert_eq!(tag, "quadrant-sign");
            assert_eq!(*occurrences, 2);
        }
        other => panic!("{other:?}"),
    }
    // A correct independent answer on the target resolves it.
    let task = first.item.task.as_str().to_owned();
    let a = if task == "sign-210" {
        key("neg")
    } else {
        num(-0.5)
    };
    // Missed again: it waits for the next day once more.
    let miss = review("sine-210", ReviewKind::Review, "r-0", num(0.5));
    s.review_answer(miss, tomorrow(6)).unwrap();
    let q = s.review_queue(None, None, tomorrow(7)).unwrap();
    assert!(q.items.iter().all(|i| i.item.task.as_str() != "sine-210"));
    assert_eq!(q.answered_today, 1);
    let after = UtcMillis(tomorrow(7).0 + DAY_MS);
    assert!(!s.review_queue(None, None, after).unwrap().items.is_empty());
    s.review_answer(review(&task, ReviewKind::Review, "r-1", a), after)
        .unwrap();
    let q = s
        .review_queue(None, None, UtcMillis(after.0 + 60_000))
        .unwrap();
    assert!(
        q.items
            .iter()
            .all(|i| !matches!(i.item.reason, QueueReason::Repair { .. }))
    );
}

/// The clock was a month ahead (a wrong date), twenty reviews were answered, then it was set
/// right: none of the days until then is used up.
#[test]
fn answers_dated_in_the_future_do_not_use_up_today() {
    let mut s = mem();
    let ahead = UtcMillis(at(0).0 + 30 * DAY_MS);
    for i in 0..20 {
        let r = review("sine-210", ReviewKind::Review, &format!("f-{i}"), num(-0.5));
        s.review_answer(r, ahead).unwrap();
    }
    s.review_answer(
        review("sine-30", ReviewKind::Review, "e-1", num(0.1)),
        at(1),
    )
    .unwrap();
    let q = s.review_queue(None, None, at(2)).unwrap();
    assert_eq!(
        q.answered_today, 1,
        "the one of today counts, also at this minute"
    );
    for day in 1..29 {
        let now = UtcMillis(at(60).0 + day * DAY_MS);
        let q = s.review_queue(None, None, now).unwrap();
        assert_eq!((q.items.len(), q.answered_today), (1, 0), "day {day}");
    }
    // On that day they are real answers of the day.
    let q = s.review_queue(None, None, ahead).unwrap();
    assert_eq!((q.items.len(), q.answered_today), (0, 20));
}

#[test]
fn knowledge_map_plan_graph_and_calibration_read_the_stored_evidence() {
    let mut s = mem();
    populate(&mut s);
    let m = s.knowledge_map("atlas.sine", 1).unwrap();
    let node = m.nodes.iter().find(|n| n.id.as_str() == "sine-30").unwrap();
    assert_eq!(
        node.category,
        MapCategory::Assisted,
        "a hint before the success"
    );
    assert!(
        m.nodes
            .iter()
            .filter(|n| n.id.as_str() != "sine-30")
            .all(|n| n.category == MapCategory::Unknown)
    );
    assert_eq!(
        s.knowledge_map("atlas.sine", 9).unwrap_err().code(),
        "not_found"
    );
    let g = s.plan_graph(&BTreeSet::new()).unwrap();
    assert_eq!(g.nodes.len(), 3);
    assert_eq!(g.current.as_ref().map(NodeId::as_str), Some("unit-circle"));
    let done: BTreeSet<NodeId> = [NodeId::new("unit-circle").unwrap()].into();
    let g = s.plan_graph(&done).unwrap();
    let state = |id: &str| g.nodes.iter().find(|n| n.id.as_str() == id).unwrap().state;
    assert_eq!(
        (state("unit-circle"), state("sine"), state("waves")),
        (NodeState::Done, NodeState::Current, NodeState::Locked)
    );
    assert_eq!(
        mem().plan_graph(&BTreeSet::new()).unwrap_err().code(),
        "not_found"
    );
}

#[test]
fn mixed_checks_are_idempotent_and_reveal_nothing_until_finished() {
    let mut s = mem();
    let packs = [
        ("atlas.sine".to_owned(), 1),
        ("atlas.parabola".to_owned(), 1),
    ];
    let a = s
        .mixed_check_start(
            "m-1",
            None,
            AssessmentKind::QuickCheck,
            &packs,
            Some(2),
            5,
            at(1),
        )
        .unwrap();
    assert_eq!(a.total, 4);
    let b = s
        .mixed_check_start(
            "m-1",
            None,
            AssessmentKind::QuickCheck,
            &packs,
            Some(2),
            5,
            at(2),
        )
        .unwrap();
    assert_eq!(a, b);
    let e = s
        .mixed_check_start(
            "m-1",
            None,
            AssessmentKind::QuickCheck,
            &packs,
            Some(2),
            6,
            at(2),
        )
        .unwrap_err();
    assert_eq!(e.code(), "conflict");
    let e = s
        .mixed_check_start("m-2", None, AssessmentKind::QuickCheck, &[], None, 5, at(2))
        .unwrap_err();
    assert_eq!(e.code(), "assessment", "no packs, no items");
    let twice = [packs[0].clone(), packs[0].clone()];
    let e = s
        .mixed_check_start(
            "m-2",
            None,
            AssessmentKind::QuickCheck,
            &twice,
            None,
            5,
            at(2),
        )
        .unwrap_err();
    assert_eq!(e.code(), "assessment", "a pack twice");
    let mut status = a;
    let mut n = 0;
    while !status.finished && status.current.is_some() {
        status = s
            .run_answer_with_evidence("m-1", any_answer_for(&status), ev(None, Some(3)), at(3 + n))
            .unwrap();
        n += 1;
    }
    // Before the finish the calibration sees nothing of the run.
    assert!(s.calibration().unwrap().is_empty());
    let result = s.run_finish("m-1", at(10)).unwrap();
    assert_eq!(result.items.len(), 4);
    let cal = s.calibration().unwrap();
    let topics: Vec<&str> = cal.iter().map(|c| c.topic.as_str()).collect();
    assert_eq!(topics, ["atlas.parabola", "atlas.sine"]);
    assert_eq!(cal.iter().map(|c| c.answered).sum::<u32>(), 4);
}

fn restore_replace(into: &mut Store, text: &str, now: UtcMillis) -> RestoreReceipt {
    let staged = Store::stage_restore(text, now).unwrap();
    let p = into.restore_preview(&staged).unwrap();
    into.restore(&staged, RestoreMode::Replace, &p.token, now)
        .unwrap()
}

#[test]
fn a_version_1_backup_still_restores() {
    let text = include_str!("fixtures/backup-v1.json");
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(
        (v["version"].as_u64(), v["schema"].as_u64()),
        (Some(1), Some(3))
    );
    assert!(v["data"].get("evidence").is_none());
    let mut s = mem();
    let r = restore_replace(&mut s, text, at(30));
    assert_eq!(r.inventory.sessions, 1);
    // The fixed-delay review memory of stage 03 is kept and moves on under FSRS.
    let again = s.export_json(at(31)).unwrap();
    let w: serde_json::Value = serde_json::from_str(&again).unwrap();
    assert_eq!(w["version"], atlas_store::export::PLAIN_EXPORT_VERSION); // today's version (2 when written)
    assert_eq!(
        w["data"]["reviews"][0]["memory"]["scheduler"]["name"],
        "fixed_delay"
    );
    assert!(
        w["data"].get("review_answers").is_none(),
        "empty lists are omitted"
    );
    let later = UtcMillis(at(30).0 + 5 * DAY_MS);
    let q = s.review_queue(None, None, later).unwrap();
    assert_eq!(q.items.len(), 1);
    let out = s
        .review_answer(
            review("sine-30", ReviewKind::Review, "r-1", num(0.5)),
            later,
        )
        .unwrap();
    assert_eq!(out.receipt.grade, Grade::FirstTry);
}

#[test]
fn a_version_2_backup_round_trips_review_answers_evidence_and_mixed_checks() {
    let mut a = mem();
    populate(&mut a);
    session(&mut a, "s-2", "sine-210", 20);
    a.attempt_submit_with_evidence(
        "s-2",
        "e-3",
        num(0.5),
        ev(Some("same size"), Some(4)),
        at(21),
    )
    .unwrap();
    a.review_answer(
        ReviewAnswerRequest {
            evidence: ev(None, Some(2)),
            ..review("sine-30", ReviewKind::Review, "r-1", num(0.5))
        },
        at(22),
    )
    .unwrap();
    let packs = [
        ("atlas.sine".to_owned(), 1),
        ("atlas.parabola".to_owned(), 1),
    ];
    let st = a
        .mixed_check_start(
            "m-1",
            None,
            AssessmentKind::QuickCheck,
            &packs,
            Some(1),
            3,
            at(23),
        )
        .unwrap();
    a.run_answer_with_evidence(
        "m-1",
        any_answer_for(&st),
        ev(Some("guess"), Some(1)),
        at(24),
    )
    .unwrap();
    let text = a.export_json(at(25)).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["version"], atlas_store::export::PLAIN_EXPORT_VERSION); // today's version (2 when written)
    assert_eq!(v["data"]["review_answers"].as_array().unwrap().len(), 1);
    assert_eq!(v["data"]["evidence"].as_array().unwrap().len(), 3);
    let ids: Vec<&str> = v["data"]["packs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["atlas.parabola", "atlas.sine"],
        "a mixed check brings its packs"
    );
    // Replace into an empty store: the same export comes back.
    let mut b = mem();
    restore_replace(&mut b, &text, at(26));
    let back = b.export_json(at(25)).unwrap();
    assert_eq!(back, text);
    assert_eq!(b.calibration().unwrap(), a.calibration().unwrap());
    // A retry of a restored review answer with its evidence still replays.
    let retry = b
        .review_answer(
            ReviewAnswerRequest {
                evidence: ev(None, Some(2)),
                ..review("sine-30", ReviewKind::Review, "r-1", num(0.5))
            },
            at(27),
        )
        .unwrap();
    assert!(retry.replayed);
    assert_eq!(
        b.review_queue(None, None, at(40)).unwrap().items.len(),
        a.review_queue(None, None, at(40)).unwrap().items.len()
    );
    // Merge into a store that has none of it adds everything, once.
    let mut c = mem();
    let staged = Store::stage_restore(&text, at(27)).unwrap();
    let p = c.restore_preview(&staged).unwrap();
    c.restore(&staged, RestoreMode::Merge, &p.token, at(27))
        .unwrap();
    let merged: serde_json::Value = serde_json::from_str(&c.export_json(at(25)).unwrap()).unwrap();
    assert_eq!(merged["data"]["evidence"], v["data"]["evidence"]);
    assert_eq!(
        merged["data"]["review_answers"],
        v["data"]["review_answers"]
    );
    let staged = Store::stage_restore(&text, at(28)).unwrap();
    let p = c.restore_preview(&staged).unwrap();
    assert_eq!(
        p.merge_adds,
        Inventory::default(),
        "a second merge adds nothing"
    );
    // Tampered evidence is refused: out of range, or not in its stored form.
    for (path, value) in [
        ("confidence", json!(9)),
        ("reasoning", json!("a\u{7}b")),
        ("reasoning", json!("")),
    ] {
        let mut t = v.clone();
        t["data"]["evidence"][0][path] = value;
        t["digest"] = json!(
            serde_json::from_value::<atlas_store::export::ExportData>(t["data"].clone())
                .unwrap()
                .digest()
                .unwrap()
        );
        let e = Store::stage_restore(&t.to_string(), at(29)).unwrap_err();
        assert_eq!(e.code(), "not_backup", "{path}");
    }
    // A review skill that is not pack/task is refused.
    let mut t = v.clone();
    t["data"]["reviews"][0]["skill"] = json!("garbage");
    t["digest"] = json!(
        serde_json::from_value::<atlas_store::export::ExportData>(t["data"].clone())
            .unwrap()
            .digest()
            .unwrap()
    );
    assert_eq!(
        Store::stage_restore(&t.to_string(), at(29))
            .unwrap_err()
            .code(),
        "not_backup"
    );
    // A review answer whose grade does not fit its answer is refused.
    let mut t = v.clone();
    t["data"]["review_answers"][0]["grade"] = json!("not_yet");
    t["digest"] = json!(
        serde_json::from_value::<atlas_store::export::ExportData>(t["data"].clone())
            .unwrap()
            .digest()
            .unwrap()
    );
    assert_eq!(
        Store::stage_restore(&t.to_string(), at(29))
            .unwrap_err()
            .code(),
        "not_backup"
    );
}

#[test]
fn merging_a_conflicting_run_keeps_its_local_evidence() {
    let packs = [
        ("atlas.sine".to_owned(), 1),
        ("atlas.parabola".to_owned(), 1),
    ];
    let start = |s: &mut Store| {
        s.mixed_check_start(
            "m-1",
            None,
            AssessmentKind::QuickCheck,
            &packs,
            Some(2),
            5,
            at(1),
        )
        .unwrap()
    };
    // Device A answered one item, device B two, both with evidence.
    let mut a = mem();
    let st = start(&mut a);
    a.run_answer_with_evidence("m-1", any_answer_for(&st), ev(None, Some(2)), at(2))
        .unwrap();
    let mut b = mem();
    let mut st = start(&mut b);
    for i in 0..2 {
        st = b
            .run_answer_with_evidence("m-1", any_answer_for(&st), ev(None, Some(4)), at(2 + i))
            .unwrap();
    }
    let text = b.export_json(at(5)).unwrap();
    let staged = Store::stage_restore(&text, at(6)).unwrap();
    let p = a.restore_preview(&staged).unwrap();
    assert_eq!(p.conflicts.runs, ["m-1"]);
    a.restore(&staged, RestoreMode::Merge, &p.token, at(6))
        .unwrap();
    let mine: serde_json::Value = serde_json::from_str(&a.export_json(at(7)).unwrap()).unwrap();
    let evidence = mine["data"]["evidence"].as_array().unwrap();
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0]["confidence"], 2);
}

#[test]
fn merging_a_different_review_answer_under_the_same_event_keeps_its_evidence_out() {
    // Device A answered event r-x without evidence; a crafted backup B holds another answer
    // under the same event with a confidence. The merge keeps A's answer and must not pair
    // B's confidence with it.
    let mut a = mem();
    populate(&mut a);
    a.review_answer(
        review("sine-30", ReviewKind::Review, "r-x", num(0.5)),
        at(22),
    )
    .unwrap();
    let mut b = mem();
    populate(&mut b);
    b.review_answer(
        ReviewAnswerRequest {
            evidence: ev(None, Some(5)),
            ..review("sine-30", ReviewKind::Review, "r-x", num(0.9))
        },
        at(22),
    )
    .unwrap();
    let attempt = atlas_core::history::review_attempt_id("r-x");
    let has = |s: &mut Store| {
        let v: serde_json::Value = serde_json::from_str(&s.export_json(at(25)).unwrap()).unwrap();
        v["data"]["evidence"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .any(|e| e["attempt_id"] == attempt.as_str() && e["confidence"] == 5)
    };
    let text = b.export_json(at(23)).unwrap();
    let staged = Store::stage_restore(&text, at(24)).unwrap();
    let p = a.restore_preview(&staged).unwrap();
    // The different answer under one event is a reported conflict (review 04ui S3).
    assert_eq!(p.conflicts.review_answers, ["r-x"]);
    assert!(p.conflicts.evidence.is_empty());
    assert_eq!(p.conflicts.total, 1);
    a.restore(&staged, RestoreMode::Merge, &p.token, at(24))
        .unwrap();
    assert!(
        !has(&mut a),
        "the backup's confidence was paired with the local answer"
    );
    // A store without that event takes the answer and its evidence, with no conflict.
    let mut c = mem();
    populate(&mut c);
    let staged = Store::stage_restore(&text, at(24)).unwrap();
    let p = c.restore_preview(&staged).unwrap();
    assert!(p.conflicts.review_answers.is_empty() && p.conflicts.evidence.is_empty());
    c.restore(&staged, RestoreMode::Merge, &p.token, at(24))
        .unwrap();
    assert!(has(&mut c));
}

#[test]
fn the_same_review_answer_with_other_evidence_is_one_evidence_conflict() {
    // Both devices hold the same record; only the confidence differs. The local evidence
    // stays and the preview names the evidence, not the answer.
    let answered = |confidence| {
        let mut s = mem();
        populate(&mut s);
        s.review_answer(
            ReviewAnswerRequest {
                evidence: ev(None, Some(confidence)),
                ..review("sine-30", ReviewKind::Review, "r-x", num(0.5))
            },
            at(22),
        )
        .unwrap();
        s
    };
    let mut a = answered(2);
    let mut b = answered(5);
    let text = b.export_json(at(23)).unwrap();
    let staged = Store::stage_restore(&text, at(24)).unwrap();
    let p = a.restore_preview(&staged).unwrap();
    let attempt = atlas_core::history::review_attempt_id("r-x");
    assert!(p.conflicts.review_answers.is_empty());
    assert_eq!(p.conflicts.evidence, [format!("attempt:{attempt}")]);
    assert_eq!(p.conflicts.total, 1);
    a.restore(&staged, RestoreMode::Merge, &p.token, at(24))
        .unwrap();
    let v: serde_json::Value = serde_json::from_str(&a.export_json(at(25)).unwrap()).unwrap();
    let kept: Vec<_> = v["data"]["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["attempt_id"] == attempt.as_str())
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["confidence"], 2);
}

#[test]
fn the_right_answer_reaches_the_learner_and_no_stored_or_exported_format() {
    let dir = fresh_dir("right-answer");
    let mut s = open(&dir, at(0));
    let req = review("sine-210", ReviewKind::Review, "r-1", num(0.5));
    let first = s.review_answer(req.clone(), at(1)).unwrap();
    assert!(!first.receipt.correct);
    assert_eq!(first.receipt.expected, Some(num(-0.5)));
    // A retried delivery, also after a restart, shows the same.
    drop(s);
    let mut s = open(&dir, at(2));
    let again = s.review_answer(req.clone(), at(3)).unwrap();
    assert!(again.replayed);
    assert_eq!(again.receipt, first.receipt);
    let export = s.export_json(at(4)).unwrap();
    assert!(!export.contains("expected"), "not in a backup");
    let kept: String = raw(&dir)
        .query_row("SELECT receipt_json FROM review_answer", [], |r| r.get(0))
        .unwrap();
    assert!(!kept.contains("expected"), "not in the database: {kept}");
    // A restored answer is stored the same way and still replays with it.
    let mut b = mem();
    restore_replace(&mut b, &export, at(5));
    let restored = b.review_answer(req, at(6)).unwrap();
    assert!(restored.replayed);
    assert_eq!(restored.receipt, first.receipt);
    // A right answer carries none.
    let right = review("sine-30", ReviewKind::Review, "r-2", num(0.5));
    assert_eq!(
        b.review_answer(right, at(7)).unwrap().receipt.expected,
        None
    );
}
