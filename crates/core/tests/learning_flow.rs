//! End-to-end learning rules on the reference pack: the wrong-answer path, assistance and
//! evidence, exam restrictions, drafts, review scheduling and plan revisions.

use atlas_core::answer::{Answer, Feedback};
use atlas_core::assessment::{AssessmentError, AssessmentKind, AssessmentRun, items_from_pack};
use atlas_core::model::{
    AttemptId, ClientEventId, Mode, NodeId, RunId, SessionId, TaskId, UtcMillis,
};
use atlas_core::pack::Pack;
use atlas_core::plan::{
    Change, PlanBook, PlanError, PlanNode, PlanRev, StudyConstraints, budget, order_nodes,
};
use atlas_core::review::{DAY_MS, FixedDelay, ReviewScheduler, is_due};
use atlas_core::scene::{SceneKind, SceneState};
use atlas_core::session::{Evidence, HintContent, HintLevel, Session, SessionError};
use std::collections::BTreeSet;

const PACK: &str = include_str!("../../../reference/contracts/parabola.json");

fn pack() -> Pack {
    Pack::parse(PACK).expect("valid pack")
}

fn vf(v: [i32; 3]) -> Answer {
    Answer::Scene(SceneState::new(SceneKind::VertexForm, &v).expect("in domain"))
}

fn ev(s: &str) -> ClientEventId {
    ClientEventId::new(s).expect("id")
}

fn aid(s: &str) -> AttemptId {
    AttemptId::new(s).expect("id")
}

fn session(mode: Mode) -> Session {
    Session::begin(
        SessionId::new("s1").expect("id"),
        &pack(),
        &TaskId::new("shift").expect("id"),
        mode,
        42,
    )
    .expect("session")
}

#[test]
fn wrong_answer_names_the_first_error_without_revealing_the_goal() {
    let mut s = session(Mode::Guided);
    let wrong = s
        .submit(ev("e1"), vf([2, 0, 0]), aid("a1"), UtcMillis(10))
        .expect("graded");
    let r = &wrong.receipt;
    assert_eq!(r.correct, Some(false));
    assert_eq!(r.solved, Some(false));
    assert_eq!(
        r.feedback,
        Some(Feedback::CheckParameter { param: "h".into() })
    );
    let view = s.view();
    assert!(view.can_submit && view.solved == Some(false));
    // Neither the receipt nor the view contains the goal [2, 2, -1].
    let json = format!(
        "{}{}",
        serde_json::to_string(r).expect("ser"),
        serde_json::to_string(&view).expect("ser")
    );
    assert!(!json.contains("goal") && !json.contains("2,2,-1"), "{json}");
    assert_eq!(s.evidence(), Evidence::NotYet);
}

#[test]
fn wrong_answer_then_hint_then_success_is_assisted() {
    let mut s = session(Mode::Guided);
    s.submit(ev("e1"), vf([2, 0, 0]), aid("a1"), UtcMillis(10))
        .expect("graded");
    let hint = s
        .hint(ev("h1"), UtcMillis(11), false)
        .expect("guided allows hints");
    assert_eq!(
        (hint.level, hint.content),
        (
            HintLevel::Focus,
            HintContent::Focus {
                param: Some("h".into()),
                text: None,
            }
        ),
        "draft is still the start state"
    );
    let hint = s.hint(ev("h2"), UtcMillis(12), false).expect("hint");
    assert_eq!(hint.level, HintLevel::Principle);
    assert!(matches!(hint.content, HintContent::Text { ref text } if text.starts_with("At x = h")));
    let ok = s
        .submit(ev("e2"), vf([2, 2, -1]), aid("a2"), UtcMillis(20))
        .expect("graded");
    assert_eq!(ok.receipt.correct, Some(true));
    assert_eq!(ok.receipt.hints_at_submission, 2);
    assert_eq!(s.evidence(), Evidence::Assisted);
    // Help after success is refused, so it can never be counted retroactively.
    assert_eq!(
        s.hint(ev("h3"), UtcMillis(21), false),
        Err(SessionError::AlreadySolved)
    );
    assert_eq!(
        s.attempts()[0].hints,
        0,
        "first attempt keeps its zero hints"
    );
    assert_eq!(
        s.submit(ev("e3"), vf([2, 2, -1]), aid("a3"), UtcMillis(22)),
        Err(SessionError::AlreadySolved)
    );
}

#[test]
fn wrong_answer_retries_in_solo_without_help_count_as_after_retries() {
    let mut s = session(Mode::Solo);
    assert_eq!(
        s.hint(ev("h1"), UtcMillis(1), false),
        Err(SessionError::HintsUnavailable { mode: Mode::Solo })
    );
    s.submit(ev("e1"), vf([2, 1, -1]), aid("a1"), UtcMillis(2))
        .expect("graded");
    s.submit(ev("e2"), vf([2, 2, -1]), aid("a2"), UtcMillis(3))
        .expect("graded");
    assert_eq!(s.evidence(), Evidence::AfterRetries);
    assert!(s.hints().is_empty());
}

#[test]
fn wrong_answer_of_another_kind_records_nothing() {
    let mut s = session(Mode::Guided);
    let line = Answer::Scene(SceneState::new(SceneKind::Line, &[1, 1]).expect("valid"));
    assert!(matches!(
        s.submit(ev("e1"), line, aid("a1"), UtcMillis(1)),
        Err(SessionError::InvalidAnswer { .. })
    ));
    assert!(s.attempts().is_empty());
    assert_eq!(s.evidence(), Evidence::Unknown);
}

/// The shown solution finishes the task: the outcome is "solution viewed", and typing the
/// shown answer afterwards is not accepted as a result of the learner's own.
#[test]
fn a_shown_solution_finishes_the_task() {
    let mut s = session(Mode::Guided);
    s.hint(ev("h1"), UtcMillis(1), false).expect("focus");
    s.hint(ev("h2"), UtcMillis(1), false).expect("principle");
    s.offer_solution(false).expect("lower levels shown");
    let hint = s
        .confirm_solution(ev("h3"), UtcMillis(1), false)
        .expect("hint");
    assert!(matches!(hint.content, HintContent::Solution { .. }));
    assert_eq!(
        s.submit(ev("e1"), vf([2, 2, -1]), aid("a1"), UtcMillis(2)),
        Err(SessionError::EpisodeDone)
    );
    assert!(s.attempts().is_empty() && !s.view().can_submit);
    assert_eq!(
        s.outcome(),
        Some(atlas_core::pedagogy::episode::Outcome::SolutionViewed)
    );
}

#[test]
fn first_try_without_help() {
    let mut s = session(Mode::Guided);
    s.submit(ev("e1"), vf([2, 2, -1]), aid("a1"), UtcMillis(2))
        .expect("graded");
    assert_eq!(s.evidence(), Evidence::FirstTry);
    assert!(!s.is_weak_evidence());
}

#[test]
fn exam_session_refuses_help_withholds_feedback_and_takes_one_answer() {
    let mut s = session(Mode::Exam);
    assert_eq!(
        s.hint(ev("h1"), UtcMillis(1), false),
        Err(SessionError::HintsUnavailable { mode: Mode::Exam })
    );
    let view = s.view();
    assert!(!view.policy.hints && !view.policy.tutor && !view.policy.retries);
    let sub = s
        .submit(ev("e1"), vf([2, 0, 0]), aid("a1"), UtcMillis(2))
        .expect("recorded");
    assert_eq!(
        (
            sub.receipt.correct,
            sub.receipt.feedback.clone(),
            sub.receipt.solved
        ),
        (None, None, None)
    );
    assert_eq!(s.view().solved, None, "the view does not leak correctness");
    assert!(!s.view().can_submit);
    assert_eq!(
        s.submit(ev("e2"), vf([2, 2, -1]), aid("a2"), UtcMillis(3)),
        Err(SessionError::ExamAnswerLocked)
    );
    // A network retry of the same submission returns the same withheld receipt.
    let replay = s
        .submit(ev("e1"), vf([2, 0, 0]), aid("a9"), UtcMillis(4))
        .expect("replay");
    assert!(replay.replayed && replay.receipt == sub.receipt);
    assert_eq!(s.attempts().len(), 1);
    assert_eq!(s.attempts()[0].hints, 0);
    assert!(!s.attempts()[0].correct, "stored for grading after the run");
}

#[test]
fn exam_snapshot_with_hints_or_retries_is_refused() {
    let mut s = session(Mode::Exam);
    s.submit(ev("e1"), vf([2, 0, 0]), aid("a1"), UtcMillis(2))
        .expect("recorded");
    let mut json = serde_json::to_value(&s).expect("ser");
    json["hints"] = serde_json::json!([{"level": "principle", "at": 1, "after_attempts": 0}]);
    let err = serde_json::from_value::<Session>(json).expect_err("refused");
    assert!(
        err.to_string()
            .contains("hints recorded in a mode without hints"),
        "{err}"
    );

    let mut json = serde_json::to_value(&s).expect("ser");
    let a = json["attempts"][0].clone();
    let mut b = a.clone();
    b["ordinal"] = 2.into();
    b["client_event"] = "e2".into();
    b["id"] = "a2".into();
    json["attempts"] = serde_json::json!([a, b]);
    assert!(serde_json::from_value::<Session>(json).is_err());

    let back: Session =
        serde_json::from_value(serde_json::to_value(&s).expect("ser")).expect("valid snapshot");
    assert_eq!(back, s);
}

#[test]
fn snapshot_with_a_tampered_goal_is_refused() {
    let s = session(Mode::Guided);
    // The task lives in the snapshot as `scene.start` and `answer.goal` (schema 2 shape).
    let json = serde_json::to_value(&s).expect("ser");
    assert!(
        json["task"]["scene"]["start"].is_object() && json["task"]["answer"]["goal"].is_object()
    );
    let mut json = serde_json::to_value(&s).expect("ser");
    json["task"]["answer"]["goal"] = json["task"]["scene"]["start"].clone();
    assert!(
        matches!(
            serde_json::from_value::<Session>(json),
            Err(e) if e.to_string().contains("task goal is not a valid goal")
        ),
        "start equals goal"
    );
    let mut json = serde_json::to_value(&s).expect("ser");
    json["task"]["answer"]["goal"]["values"] = serde_json::json!([0, 2, -1]);
    assert!(
        matches!(
            serde_json::from_value::<Session>(json),
            Err(e) if e.to_string().contains("task goal is not a valid goal")
        ),
        "degenerate goal"
    );
    let mut json = serde_json::to_value(&s).expect("ser");
    json["task"]["goal"] = serde_json::json!({"kind": "vertex_form", "values": [2, 2, -1]});
    assert!(
        serde_json::from_value::<Session>(json).is_err(),
        "the old field is unknown"
    );
}

#[test]
fn exam_run_pins_order_locks_help_and_resumes_after_interruption() {
    let p = pack();
    let id = RunId::new("run1").expect("id");
    let mut run = AssessmentRun::start(
        id.clone(),
        AssessmentKind::Exam,
        items_from_pack(&p),
        99,
        UtcMillis(0),
    )
    .expect("run");
    let same = AssessmentRun::start(
        id,
        AssessmentKind::Exam,
        items_from_pack(&p),
        99,
        UtcMillis(0),
    )
    .expect("run");
    assert_eq!(run.order(), same.order(), "seeded order is reproducible");

    let first = run.current().expect("item");
    assert_eq!(
        (first.index, first.total, first.answer_kind),
        (0, 4, "vertex_form")
    );
    let view_json = serde_json::to_string(&first).expect("ser");
    assert!(
        !view_json.contains("expected") && !view_json.contains("explanation"),
        "{view_json}"
    );
    assert_eq!(run.request_help(), Err(AssessmentError::HelpLocked));
    assert_eq!(run.result(), Err(AssessmentError::NotFinished));

    // Answer the first item correctly, type into the second, then interrupt.
    let order: Vec<TaskId> = run.order().into_iter().cloned().collect();
    let goal = |t: &TaskId| Answer::Scene(p.task(t).expect("task").goal().expect("goal").clone());
    assert_eq!(run.submit(goal(&order[0])), Ok(1));
    run.save_pending("a2 = 4").expect("pending");
    let saved = serde_json::to_string(&run).expect("ser");
    let mut resumed: AssessmentRun = serde_json::from_str(&saved).expect("resume");
    assert_eq!(resumed, run);
    assert_eq!(resumed.current().expect("item").pending, "a2 = 4");
    assert_eq!(resumed.cursor(), 1);

    assert_eq!(
        resumed.finish(UtcMillis(5)),
        Err(AssessmentError::Incomplete { remaining: 3 })
    );
    resumed.submit(vf([1, 1, 1])).expect("wrong but recorded");
    resumed.submit(goal(&order[2])).expect("recorded");
    resumed.submit(goal(&order[3])).expect("recorded");
    assert!(resumed.current().is_none());
    let line = Answer::Scene(SceneState::new(SceneKind::Line, &[0, 0]).expect("valid"));
    assert_eq!(resumed.submit(line), Err(AssessmentError::NoCurrentItem));

    let result = resumed.finish(UtcMillis(100)).expect("finished");
    assert_eq!((result.score, result.total), (3, 4));
    assert!(!result.items[1].correct && !result.items[1].explanation.is_empty());
    assert_eq!(resumed.request_help(), Ok(()));
    assert_eq!(
        resumed
            .finish(UtcMillis(200))
            .expect("idempotent")
            .finished_utc,
        UtcMillis(100)
    );
    assert_eq!(
        resumed.submit(vf([2, 2, -1])),
        Err(AssessmentError::Finished)
    );
    assert_eq!(resumed.save_pending("x"), Err(AssessmentError::Finished));
}

#[test]
fn committed_attempt_keeps_its_snapshot_after_the_draft_moves() {
    // TESTING.md: attach 55°, move to 56°, the committed attachment stays 55°.
    let mut s = session(Mode::Guided);
    let draft = SceneState::new(SceneKind::VertexForm, &[2, 1, -1]).expect("valid");
    s.save_draft(1, draft.clone()).expect("draft");
    s.submit(ev("e1"), Answer::Scene(draft), aid("a1"), UtcMillis(1))
        .expect("graded");
    s.save_draft(
        2,
        SceneState::new(SceneKind::VertexForm, &[2, 2, -1]).expect("valid"),
    )
    .expect("draft");
    assert_eq!(s.attempts()[0].answer, vf([2, 1, -1]));
    assert_eq!(s.view().scene.expect("scene").values(), &[2, 2, -1]);
    assert_eq!(
        s.save_draft(
            2,
            SceneState::new(SceneKind::VertexForm, &[1, 1, 1]).expect("valid")
        ),
        Err(SessionError::StaleDraft { current: 2, got: 2 })
    );
    assert_eq!(
        s.save_draft(3, SceneState::new(SceneKind::Line, &[1, 1]).expect("valid")),
        Err(SessionError::DraftKindMismatch)
    );
}

#[test]
fn review_scheduling_uses_injected_time() {
    let mut s = session(Mode::Review);
    s.submit(ev("e1"), vf([2, 2, -1]), aid("a1"), UtcMillis(1_000))
        .expect("graded");
    let outcome = atlas_core::review::Grade::from_session(&s)
        .map(atlas_core::review::Grade::outcome)
        .expect("attempted");
    let scheduler = FixedDelay::default();
    let state = scheduler.next(None, outcome, UtcMillis(1_000));
    assert!(!is_due(&state, UtcMillis(1_000 + DAY_MS - 1)));
    assert!(is_due(&state, UtcMillis(1_000 + DAY_MS)));
    assert_eq!(state.scheduler.name, "fixed_delay");
}

fn node(id: &str, requires: &[&str], minutes: u32) -> PlanNode {
    PlanNode {
        id: NodeId::new(id).expect("id"),
        title: id.to_uppercase(),
        requires: requires
            .iter()
            .map(|r| NodeId::new(*r).expect("id"))
            .collect(),
        minutes,
    }
}

fn nid(s: &str) -> NodeId {
    NodeId::new(s).expect("id")
}

const FOUR_BY_THIRTY: StudyConstraints = StudyConstraints {
    days_per_week: 4,
    minutes_per_session: 30,
    weeks: 4,
};

#[test]
fn plan_budget_matches_the_worked_example() {
    let b = budget(&FOUR_BY_THIRTY).expect("valid");
    assert_eq!(b.total_minutes, 480);
    assert_eq!(b.reserve_minutes, 72);
    assert_eq!(b.weekly_study_minutes, 102);
    assert_eq!(b.blocks, vec![25, 25, 25, 27]);
    assert_eq!(b.study_minutes, 408);
    let bad = StudyConstraints {
        days_per_week: 0,
        ..FOUR_BY_THIRTY
    };
    assert_eq!(
        budget(&bad),
        Err(PlanError::Constraint {
            field: "days_per_week"
        })
    );
}

#[test]
fn plan_revisions_apply_place_conflict_and_undo() {
    let mut book = PlanBook::new();
    let nodes = vec![
        node("wave", &["angles"], 60),
        node("angles", &[], 50),
        node("slope", &[], 40),
    ];
    let p1 = book
        .propose("Math for robotics", FOUR_BY_THIRTY, nodes.clone())
        .expect("proposal");
    assert_eq!(
        p1.content.order(),
        [nid("angles"), nid("wave"), nid("slope")],
        "prerequisites first"
    );
    assert_eq!(p1.base, None);
    assert_eq!(p1.schedule.gap_minutes, 0);
    let stale = p1.clone();
    assert_eq!(book.apply(p1, &BTreeSet::new()), Ok(PlanRev(1)));
    assert!(book.active().is_some());

    // The old proposal was computed against "no plan": now it conflicts and changes nothing.
    assert_eq!(
        book.apply(stale, &BTreeSet::new()),
        Err(PlanError::Conflict {
            base: None,
            active: Some(PlanRev(1))
        })
    );
    assert_eq!(book.revisions().len(), 1);

    // Placement: passed topics move to the end; nothing else changes.
    let placement = book.propose_placement(&[nid("angles")]).expect("proposal");
    assert_eq!(
        placement.content.order(),
        [nid("wave"), nid("slope"), nid("angles")]
    );
    assert!(placement.diff.contains(&Change::Moved {
        node: nid("angles"),
        from: 0,
        to: 2
    }));
    assert_eq!(
        book.active().expect("active").rev,
        PlanRev(1),
        "preview does not mutate"
    );
    assert_eq!(book.apply(placement, &BTreeSet::new()), Ok(PlanRev(2)));

    // Undo returns to revision 1 and keeps revision 2 in history.
    assert_eq!(book.undo(), Ok(PlanRev(1)));
    assert_eq!(
        book.active().expect("active").content.order(),
        [nid("angles"), nid("wave"), nid("slope")]
    );
    assert_eq!(book.revisions().len(), 2);
    assert_eq!(book.undo(), Err(PlanError::NothingToUndo));

    // A proposal that silently drops completed work is refused.
    let smaller = book
        .propose(
            "Math for robotics",
            FOUR_BY_THIRTY,
            vec![node("slope", &[], 40)],
        )
        .expect("proposal");
    assert!(
        smaller
            .diff
            .iter()
            .any(|c| matches!(c, Change::Removed { .. }))
    );
    let completed: BTreeSet<NodeId> = [nid("angles")].into();
    assert!(matches!(
        book.apply(smaller, &completed),
        Err(PlanError::RemovesCompleted { .. })
    ));

    // Snapshot round trip.
    let back: PlanBook =
        serde_json::from_str(&serde_json::to_string(&book).expect("ser")).expect("valid");
    assert_eq!(back, book);
}

#[test]
fn plan_reports_cycles_unknown_prerequisites_and_gaps() {
    assert!(matches!(
        order_nodes(vec![node("a", &["b"], 10), node("b", &["a"], 10)]),
        Err(PlanError::Cycle { .. })
    ));
    assert!(matches!(
        order_nodes(vec![node("a", &["zzz"], 10)]),
        Err(PlanError::UnknownPrerequisite { .. })
    ));
    assert!(matches!(
        order_nodes(vec![node("a", &[], 0)]),
        Err(PlanError::ZeroMinutes { .. })
    ));
    assert!(matches!(
        order_nodes(vec![node("a", &[], 5), node("a", &[], 5)]),
        Err(PlanError::DuplicateNode { .. })
    ));
    let tight = StudyConstraints {
        days_per_week: 1,
        minutes_per_session: 30,
        weeks: 1,
    };
    let p = PlanBook::new()
        .propose(
            "Too much",
            tight,
            vec![node("a", &[], 20), node("b", &[], 20)],
        )
        .expect("proposal");
    assert_eq!(p.budget.study_minutes, 25);
    assert_eq!(p.schedule.gap_minutes, 15);
    assert_eq!(p.schedule.unscheduled, vec![nid("b")]);
    let next = p.content.next_after(&nid("a"), &BTreeSet::new());
    assert_eq!(next, Some(&nid("b")));
}

// Review 01 (security #1): stored grading and assistance are recomputed on restore.
#[test]
fn snapshot_with_forged_grading_or_hints_is_refused() {
    let mut s = session(Mode::Solo);
    s.submit(ev("e1"), vf([2, 0, 0]), aid("a1"), UtcMillis(1))
        .expect("graded");
    let base = serde_json::to_value(&s).expect("ser");

    let mut forged = base.clone();
    forged["attempts"][0]["correct"] = true.into();
    forged["attempts"][0]["feedback"] = serde_json::json!({"kind": "correct"});
    let err = serde_json::from_value::<Session>(forged).expect_err("forged success");
    assert!(err.to_string().contains("recomputed grading"), "{err}");

    let mut forged = base.clone();
    forged["attempts"][0]["hints"] = 3.into();
    assert!(
        serde_json::from_value::<Session>(forged).is_err(),
        "hints in solo"
    );

    let mut forged = base.clone();
    forged["attempts"][0]["solution_seen"] = true.into();
    assert!(
        serde_json::from_value::<Session>(forged).is_err(),
        "solution flag without hint"
    );

    let mut g = session(Mode::Guided);
    g.hint(ev("h1"), UtcMillis(1), false).expect("hint");
    g.submit(ev("e1"), vf([2, 2, -1]), aid("a1"), UtcMillis(2))
        .expect("graded");
    let mut forged = serde_json::to_value(&g).expect("ser");
    forged["attempts"][0]["hints"] = 0.into();
    assert!(
        serde_json::from_value::<Session>(forged).is_err(),
        "help erased from the attempt"
    );
    let back: Session =
        serde_json::from_value(serde_json::to_value(&g).expect("ser")).expect("valid");
    assert_eq!(back, g);
}

#[test]
fn restored_session_must_match_its_pack() {
    let p = pack();
    let s = session(Mode::Guided);
    assert_eq!(s.verify_against(&p), Ok(()));
    let mut json = serde_json::to_value(&s).expect("ser");
    json["task"]["answer"]["goal"]["values"] = serde_json::json!([4, 2, -1]);
    let tampered: Session = serde_json::from_value(json).expect("internally consistent");
    assert!(matches!(
        tampered.verify_against(&p),
        Err(SessionError::InvalidSnapshot { .. })
    ));
    let other = Pack::parse(&PACK.replace("Moving a parabola", "Other title")).expect("valid");
    assert!(s.verify_against(&other).is_err(), "digest differs");
}

// Review 01 (security #2): plan content is validated on restore and on apply.
#[test]
fn plan_snapshot_and_forged_proposal_are_validated() {
    let bad = r#"{"revisions":[{"rev":1,"parent":null,"content":{"goal":"","constraints":{"days_per_week":0,"minutes_per_session":5,"weeks":1},"nodes":[],"placed":[]}}],"active":1}"#;
    assert!(serde_json::from_str::<PlanBook>(bad).is_err());

    let mut book = PlanBook::new();
    let mut p = book
        .propose(
            "Goal",
            FOUR_BY_THIRTY,
            vec![node("a", &[], 10), node("b", &["a"], 10)],
        )
        .expect("proposal");
    p.content.nodes.reverse(); // b before its prerequisite a
    assert_eq!(
        book.apply(p.clone(), &BTreeSet::new()),
        Err(PlanError::OrderViolation { node: nid("b") })
    );
    p.content.nodes[0].requires = vec![nid("b")]; // b requires itself: a cycle
    assert!(matches!(
        book.apply(p, &BTreeSet::new()),
        Err(PlanError::Cycle { .. })
    ));
    assert!(book.revisions().is_empty());

    // A placed prerequisite may come after its dependent.
    let ok = book
        .propose(
            "Goal",
            FOUR_BY_THIRTY,
            vec![node("a", &[], 10), node("b", &["a"], 10)],
        )
        .expect("proposal");
    book.apply(ok, &BTreeSet::new()).expect("applied");
    let placed = book.propose_placement(&[nid("a")]).expect("proposal");
    assert_eq!(placed.content.order(), [nid("b"), nid("a")]);
    book.apply(placed, &BTreeSet::new())
        .expect("placement keeps the invariants");
}

// Review 01 (ux #3): every valid pack fits into one assessment run.
#[test]
fn exam_run_accepts_the_largest_valid_pack() {
    let tasks: Vec<serde_json::Value> = (0..atlas_core::limits::MAX_TASKS)
        .map(|i| {
            serde_json::json!({"id": format!("t{i}"), "requires": [], "start": [2, -1, 1],
            "goal": [2, 2, -1], "title": "T", "prompt": "P", "hint": "H"})
        })
        .collect();
    let mut v: serde_json::Value = serde_json::from_str(PACK).expect("json");
    v["tasks"] = serde_json::json!(tasks);
    let big = Pack::parse(&v.to_string()).expect("100 tasks are valid");
    let run = AssessmentRun::start(
        RunId::new("r").expect("id"),
        AssessmentKind::Exam,
        items_from_pack(&big),
        1,
        UtcMillis(0),
    )
    .expect("starts");
    assert_eq!(run.order().len(), 100);
}

// Review 01 (correctness #1): a second exam submission gets the same refusal whether the
// first answer was right or wrong, so the error cannot leak correctness.
#[test]
fn exam_second_submission_does_not_reveal_correctness() {
    let mut right = session(Mode::Exam);
    right
        .submit(ev("e1"), vf([2, 2, -1]), aid("a1"), UtcMillis(1))
        .expect("recorded");
    let mut wrong = session(Mode::Exam);
    wrong
        .submit(ev("e1"), vf([2, 0, 0]), aid("a1"), UtcMillis(1))
        .expect("recorded");
    let again = |s: &mut Session| s.submit(ev("e2"), vf([1, 1, 1]), aid("a2"), UtcMillis(2));
    assert_eq!(again(&mut right), Err(SessionError::ExamAnswerLocked));
    assert_eq!(again(&mut wrong), Err(SessionError::ExamAnswerLocked));
}

// Review 01 (correctness #2): consecutive placements keep a valid, applicable order.
#[test]
fn consecutive_placements_stay_valid() {
    let mut book = PlanBook::new();
    let p = book
        .propose(
            "Goal",
            FOUR_BY_THIRTY,
            vec![
                node("a", &[], 10),
                node("b", &["a"], 10),
                node("c", &[], 10),
            ],
        )
        .expect("proposal");
    book.apply(p, &BTreeSet::new()).expect("applied");
    let first = book.propose_placement(&[nid("a")]).expect("proposal");
    assert_eq!(first.content.order(), [nid("b"), nid("c"), nid("a")]);
    book.apply(first, &BTreeSet::new()).expect("applied");
    // A later placement that passes only c: a is no longer placed and returns before b.
    let second = book
        .propose_placement(&[nid("c")])
        .expect("proposal is valid");
    assert_eq!(second.content.order(), [nid("a"), nid("b"), nid("c")]);
    assert_eq!(second.content.placed, vec![nid("c")]);
    book.apply(second, &BTreeSet::new()).expect("applies");
    let none = book.propose_placement(&[]).expect("empty placement");
    book.apply(none, &BTreeSet::new()).expect("applies");
}

// Review 01 (correctness #7): the reported duplicate is the repeated node.
#[test]
fn duplicate_placed_node_is_named() {
    let book = PlanBook::new();
    let mut p = book
        .propose(
            "Goal",
            FOUR_BY_THIRTY,
            vec![node("a", &[], 10), node("b", &[], 10)],
        )
        .expect("proposal");
    p.content.placed = vec![nid("a"), nid("b"), nid("b")];
    assert_eq!(
        atlas_core::plan::validate_content(&p.content),
        Err(PlanError::DuplicateNode { node: nid("b") })
    );
}

// Review 01 (correctness #3, #4): every error type serializes to JSON with one tag.
#[test]
fn errors_serialize_for_localization() {
    let issues = match Pack::parse(&PACK.replace("\"rev\":1", "\"rev\":0")) {
        Err(e) => serde_json::to_value(&e).expect("PackError::Invalid serializes"),
        Ok(_) => panic!("rev 0 is invalid"),
    };
    assert_eq!(issues["error"], "invalid");
    assert_eq!(issues["issues"][0]["kind"]["issue"], "zero_revision");

    let mut s = session(Mode::Guided);
    let line = Answer::Scene(SceneState::new(SceneKind::Line, &[1, 1]).expect("valid"));
    let err = s
        .submit(ev("e1"), line, aid("a1"), UtcMillis(1))
        .expect_err("kind mismatch");
    let text = serde_json::to_string(&err).expect("ser");
    // The outer and inner reasons live at different levels, never as duplicate keys.
    assert!(
        text.starts_with("{\"reason\":\"invalid_answer\",\"error\":{\"reason\":"),
        "{text}"
    );
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(v["reason"], "invalid_answer");
    assert_eq!(v["error"]["reason"], "kind_mismatch");

    let nan = Answer::Numeric { value: f64::NAN };
    assert!(matches!(
        s.submit(ev("e2"), nan, aid("a2"), UtcMillis(2)),
        Err(SessionError::InvalidAnswer { .. })
    ));
    assert!(s.attempts().is_empty());
}

// Baseline tests of the tutor pedagogy work (docs/proposals/atlas-tutor, package WP-00).
// Each one asserts TODAY's behaviour of a known defect and carries its fact number, so the
// package that fixes the defect changes the expectation under the same test number (the
// words after the number say what the test now asserts: TST-00a was renamed by WP-01).

const SINE: &str = include_str!("../../../packs/sine.json");

fn sign_210(id: &str) -> Session {
    Session::begin(
        SessionId::new(id).expect("id"),
        &Pack::parse(SINE).expect("valid pack"),
        &TaskId::new("sign-210").expect("id"),
        Mode::Guided,
        1,
    )
    .expect("session")
}

fn key(k: &str) -> Answer {
    Answer::Key { key: k.into() }
}

/// TST-00a, fact F-08 (fixed by WP-01; before it this trace was graded "after retries",
/// an independent success that started the delayed-transfer clock): picking the options
/// one after another until the right one is not an independent success. Only the first
/// submission of a finite answer is graded; the correction is kept as learning.
#[test]
fn tst_00a_option_elimination_is_not_an_independent_success() {
    use atlas_core::review::Grade;
    use atlas_core::schedule::Fsrs;
    let mut s = sign_210("s-00a");
    let wrong = s
        .submit(ev("e1"), key("pos"), aid("a1"), UtcMillis(10))
        .expect("graded");
    assert_eq!(wrong.receipt.correct, Some(false));
    let right = s
        .submit(ev("e2"), key("neg"), aid("a2"), UtcMillis(20))
        .expect("graded");
    assert_eq!(right.receipt.correct, Some(true));
    // The correction is kept: the task is solved, both attempts are on record.
    assert!(s.is_solved());
    assert_eq!(s.attempts().len(), 2);
    // The category: solved by elimination, without a word about help.
    assert_eq!(s.evidence(), Evidence::Eliminated);
    assert!(s.is_weak_evidence(), "the answer was picked");
    let grade = Grade::from_session(&s).expect("a grade");
    assert_eq!(grade, Grade::NotYet);
    assert!(!grade.is_independent_success());
    // The consequence in the schedule: no card is created, so no clock starts.
    assert_eq!(session_review(&Fsrs::default(), &s, None), None);
}

/// TST-00b, fact F-03 (the display is fixed by WP-05; the receipt stays as it is): a wrong
/// answer with a catalogued misconception carries the repair rule in the receipt and no
/// help is counted for it. Two facts: the receipt text and the help count. The category
/// of the corrected answer is a third, separate fact: TST-00a.
#[test]
fn tst_00b_repair_text_rides_the_receipt_without_counting_as_help() {
    let mut s = sign_210("s-00b");
    let wrong = s
        .submit(ev("e1"), key("pos"), aid("a1"), UtcMillis(10))
        .expect("graded");
    // 1. The receipt text.
    assert_eq!(wrong.receipt.feedback, Some(Feedback::WrongChoice));
    let repair = wrong.receipt.misconception.expect("a repair");
    assert_eq!(repair.tag, "quadrant-sign");
    // The text is the pack's own repair for that tag, whatever its wording.
    let pack: serde_json::Value = serde_json::from_str(SINE).expect("json");
    let task = pack["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .find(|t| t["id"] == "sign-210")
        .expect("task");
    let expected = task["misconceptions"][0]["repair"].as_str().expect("text");
    assert_eq!(task["misconceptions"][0]["tag"], "quadrant-sign");
    assert!(!expected.is_empty());
    assert_eq!(repair.repair, expected);
    // 2. No help is counted, on the wrong answer or on the corrected one.
    assert_eq!(wrong.receipt.hints_at_submission, 0);
    assert!(s.hints().is_empty());
    let right = s
        .submit(ev("e2"), key("neg"), aid("a2"), UtcMillis(20))
        .expect("graded");
    assert_eq!(right.receipt.hints_at_submission, 0);
    assert!(s.hints().is_empty());
    assert_ne!(s.evidence(), Evidence::Assisted);
}

/// TST-00f (new expectation since WP-03a; before it, a request for the third level
/// handed out the key `neg` in a fresh session). The solution of the task is not given
/// before the lower levels the task has were shown and the learner confirmed it: every
/// shortcut is refused and records nothing.
#[test]
fn tst_00f_solution_needs_the_lower_levels_and_a_confirmation() {
    let mut s = sign_210("s-00f");
    assert!(s.attempts().is_empty());
    assert!(s.hints().is_empty());
    // No lower level shown yet: neither the offer nor the confirmation goes through.
    assert_eq!(
        s.offer_solution(false),
        Err(SessionError::LowerLevelsFirst {
            next: HintLevel::Principle
        })
    );
    assert_eq!(
        s.confirm_solution(ev("x1"), UtcMillis(1), false),
        Err(SessionError::LowerLevelsFirst {
            next: HintLevel::Principle
        })
    );
    assert!(s.hints().is_empty(), "a refusal is not help");
    // The lower level, then a hint request: it never turns into the solution.
    let first = s.hint(ev("h1"), UtcMillis(2), false).expect("granted");
    assert_eq!(first.level, HintLevel::Principle);
    assert_eq!(
        s.hint(ev("h2"), UtcMillis(3), false),
        Err(SessionError::SolutionNeedsConfirmation)
    );
    // A confirmation without the offer is refused as well.
    assert_eq!(
        s.confirm_solution(ev("x2"), UtcMillis(4), false),
        Err(SessionError::SolutionNotOffered)
    );
    assert_eq!(s.hints().len(), 1);
    // Offer, then the one confirmation: now the key is shown, without any attempt.
    s.offer_solution(false).expect("lower levels shown");
    let shown = s
        .confirm_solution(ev("x3"), UtcMillis(5), false)
        .expect("shown");
    assert_eq!(shown.level, HintLevel::Solution);
    match shown.content {
        HintContent::Answer { answer, .. } => assert_eq!(
            serde_json::to_value(&answer).expect("json")["key"],
            serde_json::json!("neg")
        ),
        other => panic!("expected the answer, got {other:?}"),
    }
    assert!(s.attempts().is_empty(), "no attempt was needed");
    assert_eq!(s.hints().len(), 2);
}

/// The memory a session of a store without a counted miss writes now.
fn session_review(
    scheduler: &dyn atlas_core::review::ReviewScheduler,
    session: &Session,
    previous: Option<&atlas_core::review::ReviewState>,
) -> Option<atlas_core::review::ReviewState> {
    atlas_core::memory::session_move(scheduler, session, previous, false).map(|m| m.state)
}
