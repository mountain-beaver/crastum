//! The one help ladder in the core (docs/proposals/atlas-tutor, package WP-03a;
//! requirements HLP-4 to HLP-8 and HLP-12; scenarios T05 and T18 at the core level).
//!
//! Focus, Principle, Example, Solution: strictly in order, one level per explicit
//! request, decided by the session and never by the request. A level the task does not
//! have is skipped, never replaced by the solution. The solution needs every lower level
//! the task has, an offer and one confirmation; no attempt is needed. Every grant is
//! keyed by its client event and keeps its content. The receipt of a submission does not
//! change.

use atlas_core::answer::Answer;
use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::pedagogy::ladder::Authored;
use atlas_core::scene::{SceneKind, SceneState};
use atlas_core::session::{Evidence, HintContent, HintLevel, Session, SessionError};
use serde_json::{Value, json};

const SINE: &str = include_str!("../../../packs/sine.json");
const PARABOLA: &str = include_str!("../../../reference/contracts/parabola.json");

fn ev(s: &str) -> ClientEventId {
    ClientEventId::new(s).expect("id")
}

fn begin_with(pack: &str, task: &str, mode: Mode, authored: Authored) -> Session {
    Session::begin_with_ladder(
        SessionId::new(format!("s-{task}")).expect("id"),
        &Pack::parse(pack).expect("valid pack"),
        &TaskId::new(task).expect("id"),
        mode,
        1,
        authored,
    )
    .expect("session")
}

fn begin(pack: &str, task: &str, mode: Mode) -> Session {
    begin_with(pack, task, mode, Authored::default())
}

/// `sine-210` with an authored example on another angle and the steps of its solution:
/// what a pack of schema 3 will give (WP-06a). Built here, as the plan says.
fn authored() -> Authored {
    Authored {
        focus: None,
        example: Some(
            "At 150° the point sits above the horizontal axis, as high as the point at 30°, \
             so sin 150° is positive one half."
                .into(),
        ),
        steps: vec![
            "Given: the angle 210°, measured from the positive x-axis.".into(),
            "Asked: the height of the point on the unit circle.".into(),
            "210° is 30° past 180°, so the point is below the axis.".into(),
            "Its distance from the axis is sin 30° = 0.5, so the height is -0.5.".into(),
        ],
    }
}

fn submit(s: &mut Session, n: u32, answer: Value) -> bool {
    s.submit(
        ev(&format!("e{n}")),
        serde_json::from_value(answer).expect("answer"),
        AttemptId::new(format!("a{n}")).expect("id"),
        UtcMillis(100 + i64::from(n)),
    )
    .expect("graded")
    .receipt
    .correct
    .expect("guided shows correctness")
}

fn levels(s: &Session) -> Vec<HintLevel> {
    s.hints().iter().map(|h| h.level).collect()
}

fn text_of(c: &HintContent) -> String {
    serde_json::to_string(c).expect("json")
}

/// Walks every level below the solution and returns them.
fn walk(s: &mut Session) -> Vec<HintLevel> {
    let mut out = Vec::new();
    for n in 0..8 {
        match s.hint(ev(&format!("walk{n}")), UtcMillis(i64::from(n)), false) {
            Ok(h) => out.push(h.level),
            Err(SessionError::SolutionNeedsConfirmation) => break,
            Err(e) => panic!("unexpected {e:?}"),
        }
    }
    out
}

// ---------------------------------------------------------------- order and skipping

/// The table of ARCHITECTURE 4.3, row "Hint": one level per request, in order, the
/// level decided by the session. Each kind of task has the levels it really has.
#[test]
fn levels_come_in_order_and_an_absent_level_is_skipped() {
    use HintLevel::*;
    // (pack, task, authored, the levels a walk gives)
    let rows: [(&str, &str, Authored, Vec<HintLevel>); 4] = [
        // A scene task: a parameter to point at, then the rule.
        (
            PARABOLA,
            "shift",
            Authored::default(),
            vec![Focus, Principle],
        ),
        // A numeric task of schema 2: nothing to point at, no safe example.
        (SINE, "sine-210", Authored::default(), vec![Principle]),
        // The same task with an authored example.
        (SINE, "sine-210", authored(), vec![Principle, Example]),
        // A choice.
        (SINE, "sign-210", Authored::default(), vec![Principle]),
    ];
    for (pack, task, a, expect) in rows {
        let mut s = begin_with(pack, task, Mode::Guided, a);
        assert_eq!(s.next_hint(), expect.first().copied(), "{task}");
        assert_eq!(walk(&mut s), expect, "{task}");
        assert_eq!(levels(&s), expect, "{task}: one record per level");
        // After the lower levels only the solution is left, and a hint request never
        // gives it: an absent example is not replaced by the solution.
        assert_eq!(s.next_hint(), Some(Solution), "{task}");
        assert_eq!(
            s.hint(ev("more"), UtcMillis(50), false),
            Err(SessionError::SolutionNeedsConfirmation),
            "{task}"
        );
        assert_eq!(levels(&s), expect, "{task}: the refusal records nothing");
    }
}

/// The four levels do different jobs: the focus names a parameter and no value, the
/// principle is the pack's rule, the example is about another instance and does not
/// contain the task's answer, and only the solution does.
#[test]
fn each_level_has_its_own_content_and_only_the_solution_holds_the_answer() {
    let mut s = begin(PARABOLA, "shift", Mode::Guided);
    let focus = s.hint(ev("h1"), UtcMillis(1), false).expect("focus");
    assert_eq!(
        focus.content,
        HintContent::Focus {
            param: Some("h".into()),
            text: None,
        }
    );
    let mut s = begin_with(SINE, "sine-210", Mode::Guided, authored());
    let principle = s.hint(ev("h1"), UtcMillis(1), false).expect("principle");
    let example = s.hint(ev("h2"), UtcMillis(2), false).expect("example");
    assert!(matches!(principle.content, HintContent::Text { .. }));
    assert_eq!(
        example.content,
        HintContent::Example {
            text: authored().example.expect("authored")
        }
    );
    for below in [&principle.content, &example.content] {
        let t = text_of(below);
        assert!(!t.contains("-0.5") && !t.contains("\u{2212}0.5"), "{t}");
    }
    assert_ne!(text_of(&principle.content), text_of(&example.content));
    s.offer_solution(false).expect("lower levels shown");
    let solution = s
        .confirm_solution(ev("h3"), UtcMillis(3), false)
        .expect("shown");
    assert_eq!(
        solution.content,
        HintContent::Answer {
            answer: Answer::Numeric { value: -0.5 },
            steps: authored().steps,
        }
    );
}

/// A session can only begin with authored texts inside the bounds.
#[test]
fn authored_levels_are_checked_when_the_session_begins() {
    let pack = Pack::parse(SINE).expect("valid pack");
    let bad = Authored {
        focus: None,
        example: Some("  ".into()),
        steps: vec![],
    };
    assert!(matches!(
        Session::begin_with_ladder(
            SessionId::new("s").expect("id"),
            &pack,
            &TaskId::new("sine-210").expect("id"),
            Mode::Guided,
            1,
            bad
        ),
        Err(SessionError::InvalidSnapshot { .. })
    ));
}

// ---------------------------------------------------------------- the solution (T05)

/// T05 at the core level: given the lower levels, "Show solution" alone shows nothing;
/// the learner's words cannot confirm (there is no such input); the confirmation shows
/// the solution once; a second request returns the same record. No attempt is needed
/// (CH-3): nobody has to guess to get the explanation.
#[test]
fn t05_solution_after_the_lower_levels_an_offer_and_one_confirmation() {
    let mut s = begin_with(SINE, "sine-210", Mode::Guided, authored());
    // Before the lower levels: refused, and the refusal names what comes first.
    assert_eq!(
        s.offer_solution(false),
        Err(SessionError::LowerLevelsFirst {
            next: HintLevel::Principle
        })
    );
    assert_eq!(walk(&mut s), vec![HintLevel::Principle, HintLevel::Example]);
    // A confirmation without an offer is refused.
    assert_eq!(
        s.confirm_solution(ev("c0"), UtcMillis(10), false),
        Err(SessionError::SolutionNotOffered)
    );
    // The offer shows nothing and is not help.
    s.offer_solution(false).expect("offered");
    s.offer_solution(false)
        .expect("asking twice changes nothing");
    assert!(s.solution_offered() && !s.solution_shown());
    assert_eq!(s.hints().len(), 2);
    assert!(s.view().solution_offered);
    // The one confirmation.
    let shown = s
        .confirm_solution(ev("c1"), UtcMillis(11), false)
        .expect("shown");
    assert_eq!((shown.level, shown.replayed), (HintLevel::Solution, false));
    assert!(s.solution_shown() && !s.solution_offered());
    assert_eq!(s.hints().len(), 3);
    assert!(s.attempts().is_empty(), "no attempt was needed");
    // The same event again, and a second confirmation with a new event: the same
    // record, nothing new.
    for event in ["c1", "c2"] {
        let again = s
            .confirm_solution(ev(event), UtcMillis(12), false)
            .expect("the record");
        assert_eq!(
            (again.level, again.content.clone(), again.replayed),
            (HintLevel::Solution, shown.content.clone(), true)
        );
    }
    s.offer_solution(false)
        .expect("asking after it was shown does nothing");
    assert!(!s.solution_offered());
    assert_eq!(s.hints().len(), 3);
    assert_eq!(s.next_hint(), None);
    assert_eq!(
        s.hint(ev("h9"), UtcMillis(13), false),
        Err(SessionError::NoHintLeft)
    );
}

/// The confirmation is about the state it was offered in: declining it, or submitting
/// an answer, uses the offer up without showing anything.
#[test]
fn a_declined_or_outdated_offer_cannot_be_confirmed() {
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    walk(&mut s);
    s.offer_solution(false).expect("offered");
    s.decline_solution();
    assert_eq!(
        s.confirm_solution(ev("c1"), UtcMillis(1), false),
        Err(SessionError::SolutionNotOffered)
    );
    s.offer_solution(false).expect("offered again");
    assert!(!submit(&mut s, 1, json!({"kind": "numeric", "value": 0.5})));
    assert!(!s.solution_offered(), "a new submission ends the offer");
    assert_eq!(
        s.confirm_solution(ev("c2"), UtcMillis(2), false),
        Err(SessionError::SolutionNotOffered)
    );
    assert_eq!(levels(&s), vec![HintLevel::Principle]);
}

/// An offer belongs to its session: after a change of task the confirmation meant for
/// the first task gives nothing in the second, and a used confirmation cannot be used
/// again to get anything new.
#[test]
fn a_confirmation_does_not_carry_over_to_another_task_and_is_used_once() {
    let mut first = begin(SINE, "sine-210", Mode::Guided);
    walk(&mut first);
    first.offer_solution(false).expect("offered");
    // The learner moves to another task; the confirmation click arrives there.
    let mut second = begin(SINE, "sign-210", Mode::Guided);
    assert_eq!(
        second.confirm_solution(ev("c1"), UtcMillis(1), false),
        Err(SessionError::LowerLevelsFirst {
            next: HintLevel::Principle
        })
    );
    walk(&mut second);
    assert_eq!(
        second.confirm_solution(ev("c1"), UtcMillis(2), false),
        Err(SessionError::SolutionNotOffered),
        "the offer of the first task does not count here"
    );
    assert_eq!(levels(&second), vec![HintLevel::Principle]);
    // Back on the first task the offer still stands and is used exactly once.
    let shown = first
        .confirm_solution(ev("c1"), UtcMillis(3), false)
        .expect("shown");
    assert!(!shown.replayed);
    let before = first.clone();
    let again = first
        .confirm_solution(ev("c9"), UtcMillis(4), false)
        .expect("record");
    assert!(again.replayed);
    assert_eq!(first, before, "a reused confirmation changes nothing");
}

// ---------------------------------------------------------------- delivery and records (T18)

/// T18: a repeated delivery of a hint event (a double click, a retry after a lost
/// reply) returns the same record and the same content; the level does not grow.
#[test]
fn t18_a_repeated_hint_event_returns_the_same_record() {
    let mut s = begin(PARABOLA, "shift", Mode::Guided);
    let first = s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    let before = s.clone();
    let again = s.hint(ev("h1"), UtcMillis(99), false).expect("replayed");
    assert_eq!(
        (again.level, &again.content, again.replayed),
        (first.level, &first.content, true)
    );
    assert_eq!(s, before, "nothing new is recorded");
    assert_eq!(s.next_hint(), Some(HintLevel::Principle));
    // Two clicks that are two events are two levels.
    let second = s.hint(ev("h2"), UtcMillis(2), false).expect("granted");
    assert_eq!(second.level, HintLevel::Principle);
    // The replay also works after the task is solved: it is a read of a record.
    let goal = Answer::Scene(SceneState::new(SceneKind::VertexForm, &[2, 2, -1]).expect("valid"));
    assert!(submit(
        &mut s,
        1,
        serde_json::to_value(&goal).expect("json")
    ));
    assert!(
        s.hint(ev("h1"), UtcMillis(100), false)
            .expect("record")
            .replayed
    );
    assert_eq!(
        s.hint(ev("h3"), UtcMillis(101), false),
        Err(SessionError::AlreadySolved)
    );
}

/// One client event is one action: an event that already carries an answer cannot ask
/// for help.
#[test]
fn an_event_of_a_submission_cannot_be_a_hint() {
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    assert!(!submit(&mut s, 1, json!({"kind": "numeric", "value": 0.5})));
    assert_eq!(
        s.hint(ev("e1"), UtcMillis(1), false),
        Err(SessionError::Conflict { event: ev("e1") })
    );
    assert!(s.hints().is_empty());
}

/// HLP-4, HLP-5: whether help was given is one fact, the position on the ladder is
/// another. Any level before the right answer makes it "assisted"; a refusal does not;
/// the receipt keeps counting hints as before (FBK-1: the receipt does not change).
#[test]
fn the_fact_of_help_is_separate_from_the_ladder_position() {
    // A refused request is not help.
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    walk(&mut s);
    let _ = s.hint(ev("x"), UtcMillis(1), false);
    let _ = s.confirm_solution(ev("y"), UtcMillis(2), false);
    assert_eq!(s.hints().len(), 1);
    assert!(submit(&mut s, 1, json!({"kind": "numeric", "value": -0.5})));
    assert_eq!(s.attempts()[0].hints, 1);
    assert!(!s.attempts()[0].solution_seen);
    assert_eq!(s.evidence(), Evidence::Assisted);
    // No help at all: the position is at the first level and the success is the
    // learner's own.
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    assert_eq!(s.ladder_position(), 1, "no focus: the principle is next");
    assert!(submit(&mut s, 1, json!({"kind": "numeric", "value": -0.5})));
    assert_eq!(s.evidence(), Evidence::FirstTry);
    // Help counts on the next submission only, never on an earlier one.
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    assert!(!submit(&mut s, 1, json!({"kind": "numeric", "value": 0.5})));
    s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    let receipt = s
        .submit(
            ev("e2"),
            Answer::Numeric { value: -0.5 },
            AttemptId::new("a2").expect("id"),
            UtcMillis(2),
        )
        .expect("graded")
        .receipt;
    assert_eq!(receipt.hints_at_submission, 1);
    assert_eq!((s.attempts()[0].hints, s.attempts()[1].hints), (0, 1));
}

/// The position a tutor request carries follows the ladder, not the number of hints:
/// a skipped level counts as passed.
#[test]
fn the_ladder_position_follows_the_levels_not_the_count() {
    let mut s = begin(PARABOLA, "shift", Mode::Guided);
    assert_eq!(s.ladder_position(), 0);
    s.hint(ev("h1"), UtcMillis(1), false).expect("focus");
    assert_eq!(s.ladder_position(), 1);
    s.hint(ev("h2"), UtcMillis(2), false).expect("principle");
    assert_eq!(s.ladder_position(), 3, "no example: the solution is next");
    s.offer_solution(false).expect("offered");
    s.confirm_solution(ev("h3"), UtcMillis(3), false)
        .expect("shown");
    assert_eq!(s.ladder_position(), 4);
}

// ---------------------------------------------------------------- protected modes

/// HLP-8, HLP-11 at the session level: solo, review and exam sessions give no level,
/// no offer and no solution, and record nothing.
#[test]
fn solo_review_and_exam_sessions_refuse_every_step_of_the_ladder() {
    for mode in [Mode::Solo, Mode::Review, Mode::Exam] {
        let mut s = begin_with(SINE, "sine-210", mode, authored());
        let refused = Err(SessionError::HintsUnavailable { mode });
        assert_eq!(s.hint(ev("h1"), UtcMillis(1), false), refused.clone());
        assert_eq!(
            s.offer_solution(false),
            Err(SessionError::HintsUnavailable { mode })
        );
        assert_eq!(s.confirm_solution(ev("c1"), UtcMillis(2), false), refused);
        assert!(s.hints().is_empty() && !s.solution_offered());
        let view = s.view();
        assert_eq!(view.next_hint, None, "{mode:?}");
        assert!(view.help.is_empty());
    }
}

// ---------------------------------------------------------------- restore

/// A failure between the record and the display: the restored session holds the
/// content of every shown level, the position and a pending offer, so the host shows
/// the help again and the learner continues where they stopped.
#[test]
fn a_restored_session_keeps_the_ladder_the_shown_help_and_the_offer() {
    let mut s = begin_with(SINE, "sine-210", Mode::Guided, authored());
    let principle = s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    let example = s.hint(ev("h2"), UtcMillis(2), false).expect("granted");
    s.offer_solution(false).expect("offered");
    let snapshot = serde_json::to_string(&s).expect("ser");
    let mut back: Session = serde_json::from_str(&snapshot).expect("restore");
    assert_eq!(back, s);
    let view = back.view();
    assert_eq!(view.next_hint, Some(HintLevel::Solution));
    assert!(view.solution_offered);
    assert_eq!(
        view.help
            .iter()
            .map(|h| (h.level, h.content.clone()))
            .collect::<Vec<_>>(),
        vec![
            (HintLevel::Principle, principle.content.clone()),
            (HintLevel::Example, example.content),
        ]
    );
    // The reply of the first request was lost: the same event returns the record.
    assert_eq!(
        back.hint(ev("h1"), UtcMillis(9), false)
            .expect("record")
            .content,
        principle.content
    );
    // The pending offer survives the restart and is confirmed once.
    assert!(
        !back
            .confirm_solution(ev("c1"), UtcMillis(10), false)
            .expect("shown")
            .replayed
    );
}

/// A session that never used the ladder is stored exactly as before: no new key
/// appears in its snapshot, so the data of unaffected sessions does not change.
#[test]
fn a_session_without_help_has_the_old_snapshot_shape() {
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    assert!(!submit(&mut s, 1, json!({"kind": "numeric", "value": 0.5})));
    let v = serde_json::to_value(&s).expect("ser");
    let keys: Vec<&str> = v
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "attempts",
            "draft",
            "draft_seq",
            "hints",
            "id",
            "mode",
            "pack",
            "seed",
            "task"
        ]
    );
}

// ---------------------------------------------------------------- old data

/// A snapshot written before the single ladder: records without an event and without
/// content, levels by their old names and in any order. It reads; `worked_example`
/// is a shown solution; nothing is rewritten in what was recorded.
#[test]
fn old_snapshots_read_and_worked_example_is_a_shown_solution() {
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    assert!(submit(&mut s, 1, json!({"kind": "numeric", "value": -0.5})));
    let mut old = serde_json::to_value(&s).expect("ser");
    // What the old code wrote: the worked example before any attempt, then the answer.
    old["hints"] = json!([{"level": "worked_example", "at": 5, "after_attempts": 0}]);
    old["attempts"][0]["hints"] = 1.into();
    old["attempts"][0]["solution_seen"] = true.into();
    let back: Session = serde_json::from_value(old.clone()).expect("old snapshot reads");
    assert_eq!(
        serde_json::to_value(&back).expect("ser"),
        old,
        "saving an old snapshot again writes it back unchanged"
    );
    assert_eq!(levels(&back), vec![HintLevel::Solution]);
    assert!(back.solution_shown());
    assert_eq!(
        back.evidence(),
        Evidence::Assisted,
        "the grade is unchanged"
    );
    assert!(back.attempts()[0].solution_seen);
    assert!(back.view().help.is_empty(), "no content was recorded then");
    // An unsolved old session with free-order levels: the ladder continues above the
    // highest level shown and never goes back.
    let fresh = begin(PARABOLA, "shift", Mode::Guided);
    let mut old = serde_json::to_value(&fresh).expect("ser");
    old["hints"] = json!([
        {"level": "principle", "at": 1, "after_attempts": 0},
        {"level": "attention", "at": 2, "after_attempts": 0},
        {"level": "principle", "at": 3, "after_attempts": 0}
    ]);
    let mut back: Session = serde_json::from_value(old).expect("old snapshot reads");
    assert_eq!(
        levels(&back),
        vec![HintLevel::Principle, HintLevel::Focus, HintLevel::Principle]
    );
    assert_eq!(back.next_hint(), Some(HintLevel::Solution));
    assert_eq!(
        back.hint(ev("h1"), UtcMillis(4), false),
        Err(SessionError::SolutionNeedsConfirmation)
    );
    // An old unsolved session whose worked example was shown: nothing is left.
    let mut old = serde_json::to_value(&fresh).expect("ser");
    old["hints"] = json!([{"level": "worked_example", "at": 1, "after_attempts": 0}]);
    let mut back: Session = serde_json::from_value(old).expect("old snapshot reads");
    assert!(back.solution_shown());
    assert_eq!(back.next_hint(), None);
    assert_eq!(
        back.hint(ev("h1"), UtcMillis(2), false),
        Err(SessionError::NoHintLeft)
    );
    assert_eq!(
        back.confirm_solution(ev("c1"), UtcMillis(3), false),
        Err(SessionError::NoHintLeft)
    );
}

/// A stored snapshot cannot claim a level out of order, a second record for one event,
/// a record without its content or an offer where the solution cannot be given.
#[test]
fn forged_ladder_records_are_refused_on_restore() {
    let mut s = begin_with(SINE, "sine-210", Mode::Guided, authored());
    s.hint(ev("h1"), UtcMillis(1), false).expect("principle");
    s.hint(ev("h2"), UtcMillis(2), false).expect("example");
    let base = serde_json::to_value(&s).expect("ser");
    assert!(serde_json::from_value::<Session>(base.clone()).is_ok());
    let forge = |f: &dyn Fn(&mut Value)| {
        let mut v = base.clone();
        f(&mut v);
        serde_json::from_value::<Session>(v).is_err()
    };
    assert!(
        forge(&|v| v["hints"][1]["level"] = "worked_example".into()),
        "the solution in place of the example"
    );
    assert!(
        forge(&|v| {
            v["hints"].as_array_mut().expect("array").remove(0);
        }),
        "the example without the principle"
    );
    assert!(
        forge(&|v| v["hints"][1]["event"] = "h1".into()),
        "one event, two records"
    );
    assert!(
        forge(&|v| {
            v["hints"][1]
                .as_object_mut()
                .expect("object")
                .remove("content");
        }),
        "a record without its content"
    );
    assert!(
        !forge(&|v| v["solution_offered"] = true.into()),
        "after every lower level an offer is a valid state"
    );
    let mut early = begin_with(SINE, "sine-210", Mode::Guided, authored());
    early
        .hint(ev("h1"), UtcMillis(1), false)
        .expect("principle");
    let mut v = serde_json::to_value(&early).expect("ser");
    v["solution_offered"] = true.into();
    assert!(
        serde_json::from_value::<Session>(v).is_err(),
        "an offer before the example"
    );
    let solo = begin(SINE, "sine-210", Mode::Solo);
    let mut v = serde_json::to_value(&solo).expect("ser");
    v["solution_offered"] = true.into();
    assert!(
        serde_json::from_value::<Session>(v).is_err(),
        "an offer in a mode without hints"
    );
}

/// Old records followed by new ones: a session written before the single ladder, opened
/// again and continued. The old records stay as they were, the new ones follow the
/// ladder, and the mixed session restores.
#[test]
fn an_old_session_continues_on_the_ladder_and_restores() {
    let fresh = begin(PARABOLA, "shift", Mode::Guided);
    let mut old = serde_json::to_value(&fresh).expect("ser");
    old["hints"] = json!([{"level": "attention", "at": 1, "after_attempts": 0}]);
    let mut s: Session = serde_json::from_value(old.clone()).expect("old snapshot reads");
    let next = s.hint(ev("h1"), UtcMillis(2), false).expect("granted");
    assert_eq!(
        next.level,
        HintLevel::Principle,
        "the focus was shown before"
    );
    s.offer_solution(false).expect("offered");
    s.confirm_solution(ev("c1"), UtcMillis(3), false)
        .expect("shown");
    let saved = serde_json::to_value(&s).expect("ser");
    assert_eq!(
        saved["hints"][0], old["hints"][0],
        "the old record is untouched"
    );
    assert_eq!(saved["hints"].as_array().expect("array").len(), 3);
    let back: Session = serde_json::from_value(saved).expect("the mixed session restores");
    assert_eq!(back, s);
}

/// The event of a hint is not a confirmation and the event of the confirmation is not
/// a hint request; a stored record must hold the content of its own level.
#[test]
fn events_and_contents_belong_to_their_level() {
    let mut s = begin(SINE, "sine-210", Mode::Guided);
    s.hint(ev("h1"), UtcMillis(1), false).expect("principle");
    s.offer_solution(false).expect("offered");
    assert_eq!(
        s.confirm_solution(ev("h1"), UtcMillis(2), false),
        Err(SessionError::Conflict { event: ev("h1") }),
        "a lower level is never returned as if it were the solution"
    );
    assert!(s.solution_offered() && !s.solution_shown());
    s.confirm_solution(ev("c1"), UtcMillis(3), false)
        .expect("shown");
    assert_eq!(
        s.hint(ev("c1"), UtcMillis(4), false),
        Err(SessionError::Conflict { event: ev("c1") })
    );
    // A forged record: the principle's slot carrying the answer.
    let mut v = serde_json::to_value(&s).expect("ser");
    v["hints"][0]["content"] = v["hints"][1]["content"].clone();
    assert!(serde_json::from_value::<Session>(v).is_err());
}
