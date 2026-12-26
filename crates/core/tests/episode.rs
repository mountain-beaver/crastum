//! The episode in the core (docs/proposals/atlas-tutor, package WP-03b; requirements
//! EVD-2, DLG-3, DLG-5, DLG-6, MIG-7; scenarios T04, T18, E-15 and DG-01 at the core
//! level; the transition table of ARCHITECTURE 4.3 on data in memory).
//!
//! Three facts stay apart: whether help was given, the position on the ladder, and the
//! number of guiding replies. The tutor stops asking in time: at most P-07 guiding
//! replies per task, at most one without something new from the learner, none after
//! the second "I'm stuck", none after "Stop questions". Help on request stays available
//! through all of that, and nobody has to guess to get an explanation.

use atlas_core::answer::Answer;
use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::params::Params;
use atlas_core::pedagogy::episode::{
    Branch, GuidingRefusal, Initiative, Leave, Origin, Outcome, Phase, Settings, TurnKind,
};
use atlas_core::review::Grade;
use atlas_core::session::{Evidence, HintLevel, Rules, Session, SessionError};
use serde_json::{Value, json};

const SINE: &str = include_str!("../../../packs/sine.json");

fn ev(s: &str) -> ClientEventId {
    ClientEventId::new(s).expect("id")
}

fn begin(task: &str, mode: Mode) -> Session {
    Session::begin(
        SessionId::new(format!("s-{task}")).expect("id"),
        &Pack::parse(SINE).expect("valid pack"),
        &TaskId::new(task).expect("id"),
        mode,
        1,
    )
    .expect("session")
}

fn num(v: f64) -> Value {
    json!({"kind": "numeric", "value": v})
}

fn pick(k: &str) -> Value {
    json!({"kind": "choice", "key": k})
}

fn submit(s: &mut Session, n: u32, answer: Value) -> Result<bool, SessionError> {
    let a: Answer = serde_json::from_value(answer).expect("answer");
    s.submit(
        ev(&format!("e{n}")),
        a,
        AttemptId::new(format!("a{n}")).expect("id"),
        UtcMillis(100 + i64::from(n)),
    )
    .map(|x| x.receipt.correct.unwrap_or(false))
}

/// The default: the tutor speaks on request, no automatic questions, nothing paused.
fn rules() -> Rules {
    Rules {
        params: Params::PILOT,
        settings: Settings::default(),
        protected: false,
    }
}

/// Initiative "Guided" with the separate consent to automatic questions.
fn guided_with_consent() -> Rules {
    Rules {
        settings: Settings {
            initiative: Initiative::Guided,
            auto_questions: true,
            questions_paused: false,
        },
        ..rules()
    }
}

fn guide(s: &mut Session, event: &str, r: &Rules) -> Result<bool, SessionError> {
    s.tutor_turn(
        ev(event),
        TurnKind::Guiding,
        Origin::Asked,
        "What does the height of the point tell you?",
        UtcMillis(50),
        r,
    )
    .map(|t| t.replayed)
}

fn restore(s: &Session) -> Session {
    let text = serde_json::to_string(s).expect("ser");
    serde_json::from_str(&text).expect("a session the core wrote restores")
}

// ---------------------------------------------------------------- phases and outcomes

/// EVD-2 and the phase column of the transition table: every way a task ends, on real
/// submissions. An open task has no outcome.
#[test]
fn phases_and_outcomes_of_every_ending() {
    // Solved by an own answer, first try.
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!((s.phase(), s.outcome()), (Phase::BeforeCommit, None));
    assert_eq!(submit(&mut s, 1, num(-0.5)), Ok(true));
    assert_eq!(
        (s.phase(), s.outcome()),
        (Phase::Done, Some(Outcome::IndependentlySolved))
    );
    assert_eq!(Grade::of_outcome(&s), Some(Grade::FirstTry));

    // An open answer corrected without help: still the learner's own.
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    assert_eq!((s.phase(), s.outcome()), (Phase::Open, None));
    assert_eq!(submit(&mut s, 2, num(-0.5)), Ok(true));
    assert_eq!(s.outcome(), Some(Outcome::IndependentlySolved));
    assert_eq!(Grade::of_outcome(&s), Some(Grade::AfterRetries));

    // A pick corrected without help: solved by elimination, not credited.
    let mut s = begin("sign-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, pick("pos")), Ok(false));
    assert_eq!(submit(&mut s, 2, pick("neg")), Ok(true));
    assert_eq!(s.outcome(), Some(Outcome::SolvedByElimination));
    assert_eq!(Grade::of_outcome(&s), Some(Grade::NotYet));

    // Solved after a hint.
    let mut s = begin("sine-210", Mode::Guided);
    s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    assert_eq!(submit(&mut s, 1, num(-0.5)), Ok(true));
    assert_eq!(s.outcome(), Some(Outcome::SolvedWithHelp));
    assert_eq!(Grade::of_outcome(&s), Some(Grade::Assisted));

    // The solution viewed without an attempt: finished, never "solved".
    let mut s = begin("sine-210", Mode::Guided);
    s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    s.offer_solution(false).expect("offered");
    s.confirm_solution(ev("c1"), UtcMillis(2), false)
        .expect("shown");
    assert_eq!(
        (s.phase(), s.outcome(), s.is_solved()),
        (Phase::Done, Some(Outcome::SolutionViewed), false)
    );
    assert_eq!(Grade::of_outcome(&s), Some(Grade::Assisted));
    assert_eq!(
        s.evidence(),
        Evidence::Unknown,
        "no submission, no grade from one"
    );
    assert_eq!(
        submit(&mut s, 1, num(-0.5)),
        Err(SessionError::EpisodeDone),
        "the shown answer cannot be typed in as an own result"
    );

    // Left without a submission: skipped or abandoned, and no category at all.
    for (how, outcome) in [
        (Leave::Skip, Outcome::Skipped),
        (Leave::Abandon, Outcome::Abandoned),
    ] {
        let mut s = begin("sine-210", Mode::Guided);
        s.close(ev("x1"), how, UtcMillis(1)).expect("closed");
        assert_eq!((s.phase(), s.outcome()), (Phase::Done, Some(outcome)));
        assert_eq!(Grade::of_outcome(&s), None, "{how:?} is not evidence");
    }
}

/// E-15: a wrong submission and then the application is closed: nothing is recorded and
/// the episode is restored. A wrong submission and then "Leave": "not solved". A leave
/// cannot hide a wrong submission as a skip.
#[test]
fn e15_closing_the_app_is_not_an_outcome_and_leave_after_a_wrong_answer_is_not_solved() {
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    // The application closes: the host only has the snapshot.
    let mut back = restore(&s);
    assert_eq!(back, s);
    assert_eq!((back.phase(), back.outcome()), (Phase::Open, None));
    assert!(back.view().can_submit);
    // "Leave" (or "Skip") after the wrong submission.
    for how in [Leave::Abandon, Leave::Skip] {
        let mut left = back.clone();
        left.close(ev("x1"), how, UtcMillis(9)).expect("closed");
        assert_eq!(left.outcome(), Some(Outcome::NotSolved), "{how:?}");
        assert_eq!(Grade::of_outcome(&left), Some(Grade::NotYet));
    }
    // And the learner who came back can still solve it.
    assert_eq!(submit(&mut back, 2, num(-0.5)), Ok(true));
    assert_eq!(back.outcome(), Some(Outcome::IndependentlySolved));
}

/// A closed task takes nothing more: no answer, no help, no reply, no second outcome.
/// Closing again, with the same or another event, changes nothing.
#[test]
fn a_closed_task_is_final_and_closing_is_idempotent() {
    let mut s = begin("sine-210", Mode::Guided);
    s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    s.offer_solution(false).expect("offered");
    s.close(ev("x1"), Leave::Skip, UtcMillis(2))
        .expect("closed");
    assert!(!s.solution_offered(), "a pending offer ends with the task");
    let closed = s.clone();
    s.close(ev("x1"), Leave::Skip, UtcMillis(3))
        .expect("replay");
    s.close(ev("x2"), Leave::Abandon, UtcMillis(4))
        .expect("already closed");
    assert_eq!(s, closed);
    assert_eq!(
        s.outcome(),
        Some(Outcome::Skipped),
        "the first leave stands"
    );
    let done = Err(SessionError::EpisodeDone);
    assert_eq!(submit(&mut s, 1, num(-0.5)), Err(SessionError::EpisodeDone));
    assert_eq!(
        s.hint(ev("h2"), UtcMillis(5), false).map(|_| ()),
        done.clone()
    );
    assert_eq!(s.offer_solution(false), done.clone());
    assert_eq!(
        s.confirm_solution(ev("c1"), UtcMillis(6), false)
            .map(|_| ()),
        done.clone()
    );
    assert_eq!(
        s.stuck(ev("k1"), UtcMillis(7), &rules()).map(|_| ()),
        done.clone()
    );
    assert_eq!(
        s.tutor_turn(
            ev("t1"),
            TurnKind::Reply,
            Origin::Asked,
            "text",
            UtcMillis(8),
            &rules()
        )
        .map(|_| ()),
        done
    );
    assert_eq!(s, closed);
    assert_eq!(restore(&s), s);
    // A finished task cannot be closed: what happened stays what happened.
    let mut solved = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut solved, 1, num(-0.5)), Ok(true));
    assert_eq!(
        solved.close(ev("x1"), Leave::Skip, UtcMillis(9)),
        Err(SessionError::AlreadySolved)
    );
    assert_eq!(solved.outcome(), Some(Outcome::IndependentlySolved));
}

/// An exam item: the phase says only that the answer was given; the outcome is
/// withheld, so neither leaks correctness.
#[test]
fn an_exam_session_shows_no_outcome() {
    for answer in [num(-0.5), num(0.5)] {
        let mut s = begin("sine-210", Mode::Exam);
        assert_eq!(s.phase(), Phase::BeforeCommit);
        let _ = submit(&mut s, 1, answer);
        assert_eq!((s.phase(), s.outcome()), (Phase::Done, None));
        let view = serde_json::to_value(s.view()).expect("json");
        assert_eq!(view["phase"], json!("done"));
        assert!(view["outcome"].is_null() && view["solved"].is_null());
    }
}

// ---------------------------------------------------------------- when the tutor stops asking

/// DLG-3 and DG-01: at most P-07 (2) guiding replies per task and at most one without
/// something new from the learner. A refused reply is not recorded and not shown.
#[test]
fn dg01_guiding_replies_are_limited_and_need_new_information() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(s.allowed(&r).guiding_refusal, None);
    assert_eq!(guide(&mut s, "t1", &r), Ok(false));
    // A second question in a row, with nothing new from the learner: not asked.
    assert_eq!(
        s.allowed(&r).guiding_refusal,
        Some(GuidingRefusal::NoNewInformation)
    );
    assert_eq!(
        guide(&mut s, "t2", &r),
        Err(SessionError::GuidingNotAllowed {
            why: GuidingRefusal::NoNewInformation
        })
    );
    assert_eq!(s.guiding_turns(), 1);
    // "I'm stuck" is not new information.
    s.stuck(ev("k1"), UtcMillis(60), &r).expect("recorded");
    assert_eq!(
        s.allowed(&r).guiding_refusal,
        Some(GuidingRefusal::NoNewInformation)
    );
    // A message from the learner is; so is a submission.
    s.learner_wrote(ev("m1"));
    assert_eq!(s.allowed(&r).guiding_refusal, None);
    assert_eq!(guide(&mut s, "t3", &r), Ok(false));
    // P-07 is reached: whatever the learner adds, the questions are over.
    s.learner_wrote(ev("m2"));
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    assert_eq!(s.allowed(&r).guiding_refusal, Some(GuidingRefusal::Budget));
    assert_eq!(
        guide(&mut s, "t4", &r),
        Err(SessionError::GuidingNotAllowed {
            why: GuidingRefusal::Budget
        })
    );
    assert_eq!((s.guiding_turns(), s.turns().len()), (2, 2));

    // A submission alone also counts as something new.
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(guide(&mut s, "t1", &r), Ok(false));
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    assert_eq!(guide(&mut s, "t2", &r), Ok(false));

    // The limit is a parameter, not a constant of the rule.
    let one = Rules {
        params: Params {
            guiding_turns: 1,
            ..Params::PILOT
        },
        ..rules()
    };
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(guide(&mut s, "t1", &one), Ok(false));
    s.learner_wrote(ev("m3"));
    assert_eq!(
        s.allowed(&one).guiding_refusal,
        Some(GuidingRefusal::Budget)
    );
}

/// T04 at the core level: Guided, no attempt. "I'm stuck" twice, then "Stop questions"
/// while a reply is on its way. No attempt, no help record, no "not yet"; after the
/// second press only the next hint is offered; the late reply is refused; the pause
/// survives a restart; the solution never opens by itself.
#[test]
fn t04_two_stuck_presses_then_stop_questions() {
    let r = guided_with_consent();
    let mut s = begin("sine-210", Mode::Guided);

    let first = s.stuck(ev("k1"), UtcMillis(1), &r).expect("recorded");
    assert_eq!(
        (
            first.count,
            first.questions_ended,
            first.next_hint,
            first.replayed
        ),
        (1, false, Some(HintLevel::Principle), false),
        "the first press offers the next hint"
    );
    assert!(
        s.hints().is_empty() && s.turns().is_empty(),
        "the offer is not help"
    );
    assert_eq!(s.allowed(&r).guiding_refusal, None);

    // A double click: the same press.
    let again = s.stuck(ev("k1"), UtcMillis(2), &r).expect("replay");
    assert_eq!((again.count, again.replayed), (1, true));

    let second = s.stuck(ev("k2"), UtcMillis(3), &r).expect("recorded");
    assert_eq!((second.count, second.questions_ended), (2, true));
    let allowed = s.allowed(&r);
    assert_eq!(allowed.guiding_refusal, Some(GuidingRefusal::Stuck));
    assert!(!allowed.auto_question);
    assert_eq!(allowed.hint, Some(HintLevel::Principle), "the hint stays");
    assert!(!allowed.offer_solution && !allowed.confirm_solution);
    // A third question is refused even if a provider already wrote it.
    assert_eq!(
        guide(&mut s, "t1", &r),
        Err(SessionError::GuidingNotAllowed {
            why: GuidingRefusal::Stuck
        })
    );

    // Nothing of this is an attempt, help or a result.
    assert!(s.attempts().is_empty() && s.hints().is_empty() && s.turns().is_empty());
    assert_eq!((s.evidence(), s.outcome()), (Evidence::Unknown, None));
    assert_eq!(Grade::from_session(&s), None, "no 'not yet' is recorded");
    assert!(!s.solution_shown() && !s.solution_offered());

    // "Stop questions" on a fresh task while a reply is on its way.
    let mut s = begin("sign-210", Mode::Guided);
    let branch = Branch::default().stop_questions();
    let stored = serde_json::to_string(&branch).expect("ser");
    let after_restart: Branch = serde_json::from_str(&stored).expect("restore");
    assert!(
        after_restart.questions_paused,
        "the pause survives a restart"
    );
    let paused = Rules {
        settings: Settings {
            questions_paused: after_restart.questions_paused,
            ..r.settings
        },
        ..r
    };
    let allowed = s.allowed(&paused);
    assert_eq!(allowed.guiding_refusal, Some(GuidingRefusal::Paused));
    assert!(allowed.stop_questions && !allowed.auto_question);
    assert_eq!(
        guide(&mut s, "late", &paused),
        Err(SessionError::GuidingNotAllowed {
            why: GuidingRefusal::Paused
        }),
        "the reply that arrives after the stop is not recorded, so it is not shown"
    );
    assert!(s.turns().is_empty());
    // Help on request stays, with no penalty for having stopped the questions.
    assert_eq!(allowed.hint, Some(HintLevel::Principle));
    assert!(allowed.ask_tutor);
    s.hint(ev("h1"), UtcMillis(9), false)
        .expect("the ladder still answers");
    s.tutor_turn(
        ev("r1"),
        TurnKind::Reply,
        Origin::Asked,
        "A direct answer.",
        UtcMillis(10),
        &paused,
    )
    .expect("a direct answer is still given");
    // Turned on again by the learner.
    assert!(!after_restart.resume_questions().questions_paused);
    assert_eq!(
        serde_json::to_string(&Branch::default()).expect("ser"),
        "{\"questions_paused\":false}"
    );
}

/// The second "I'm stuck" is not needed when the guiding replies are already used up:
/// the first press then ends the questions at once.
#[test]
fn stuck_after_the_guiding_replies_are_used_up_ends_the_questions() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(guide(&mut s, "t1", &r), Ok(false));
    s.learner_wrote(ev("m4"));
    assert_eq!(guide(&mut s, "t2", &r), Ok(false));
    let stuck = s.stuck(ev("k1"), UtcMillis(1), &r).expect("recorded");
    assert_eq!((stuck.count, stuck.questions_ended), (1, true));
}

/// DLG-3: an automatic question needs the separate consent, the "Guided" initiative,
/// and comes only directly after a wrong submission. Neither setting gives the other.
#[test]
fn automatic_questions_need_a_separate_consent_and_a_wrong_submission() {
    let consent = guided_with_consent();
    let no_consent = Rules {
        settings: Settings {
            auto_questions: false,
            ..consent.settings
        },
        ..consent
    };
    let on_request = Rules {
        settings: Settings {
            initiative: Initiative::OnRequest,
            ..consent.settings
        },
        ..consent
    };
    assert!(!Settings::default().auto_questions, "off by default");
    assert_eq!(Settings::default().initiative, Initiative::OnRequest);

    let mut s = begin("sine-210", Mode::Guided);
    // Opening a task never starts the tutor.
    assert!(!s.allowed(&consent).auto_question);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    assert!(s.allowed(&consent).auto_question);
    assert!(
        !s.allowed(&no_consent).auto_question,
        "Guided alone is not consent"
    );
    assert!(
        !s.allowed(&on_request).auto_question,
        "consent alone is not initiative"
    );
    assert!(!s.allowed(&rules()).auto_question);
    // Without it the learner still has the hint and may ask.
    let plain = s.allowed(&rules());
    assert_eq!(plain.hint, Some(HintLevel::Principle));
    assert!(plain.ask_tutor && plain.guiding_refusal.is_none());

    // The automatic question is shown once; it is help, and it is not repeated.
    assert_eq!(guide(&mut s, "t1", &consent), Ok(false));
    assert!(!s.allowed(&consent).auto_question);
    // After the next wrong submission one more, then the budget is used up.
    assert_eq!(submit(&mut s, 2, num(0.25)), Ok(false));
    assert!(s.allowed(&consent).auto_question);
    assert_eq!(guide(&mut s, "t2", &consent), Ok(false));
    assert_eq!(submit(&mut s, 3, num(0.75)), Ok(false));
    assert!(!s.allowed(&consent).auto_question);

    // Something else happened after the wrong submission: no longer "directly after".
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    assert!(!s.allowed(&consent).auto_question);
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    s.stuck(ev("k1"), UtcMillis(1), &consent).expect("recorded");
    assert!(!s.allowed(&consent).auto_question);
    // After a right answer there is nothing to ask.
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(-0.5)), Ok(true));
    assert!(!s.allowed(&consent).auto_question);
}

/// Nobody has to guess, or to answer a question, to get an explanation: with no attempt
/// at all, after "I'm stuck" twice and with questions stopped, the whole ladder up to
/// the confirmed solution is still there.
#[test]
fn help_on_request_never_needs_an_attempt() {
    let r = Rules {
        settings: Settings {
            questions_paused: true,
            ..Settings::default()
        },
        ..rules()
    };
    let mut s = begin("sine-210", Mode::Guided);
    s.stuck(ev("k1"), UtcMillis(1), &r).expect("recorded");
    s.stuck(ev("k2"), UtcMillis(2), &r).expect("recorded");
    assert_eq!(s.allowed(&r).hint, Some(HintLevel::Principle));
    s.hint(ev("h1"), UtcMillis(3), false).expect("principle");
    let allowed = s.allowed(&r);
    assert_eq!(allowed.hint, None);
    assert!(allowed.offer_solution && !allowed.confirm_solution);
    s.offer_solution(false).expect("offered");
    assert!(s.allowed(&r).confirm_solution);
    s.confirm_solution(ev("c1"), UtcMillis(4), false)
        .expect("shown");
    assert!(s.attempts().is_empty());
    let done = s.allowed(&r);
    assert!(!done.submit && !done.leave && !done.stuck && done.hint.is_none());
    assert!(
        done.ask_tutor && !done.reply_counts_as_help,
        "the task is finished"
    );
    // The learner may still ask "why": the reply is shown and is not help on a task
    // that is over, so the session has nothing to record.
    assert_eq!(
        s.tutor_turn(
            ev("r9"),
            TurnKind::Reply,
            Origin::Asked,
            "Because.",
            UtcMillis(5),
            &r
        )
        .map(|_| ()),
        Err(SessionError::EpisodeDone)
    );
    assert_eq!(s.view().next_hint, None);
}

// ---------------------------------------------------------------- three separate facts

/// HLP-4: the fact of help, the position on the ladder and the number of tutor replies
/// are independent. A tutor reply is help and moves neither the ladder nor (unless it
/// is a guiding one) the budget; a level moves the ladder and no counter; "I'm stuck"
/// moves none of them and is not help.
#[test]
fn help_ladder_position_and_reply_count_are_independent() {
    let r = rules();
    // A direct reply only.
    let mut s = begin("sine-210", Mode::Guided);
    let before = s.ladder_position();
    s.tutor_turn(
        ev("r1"),
        TurnKind::Reply,
        Origin::Asked,
        "The sine is a height.",
        UtcMillis(1),
        &r,
    )
    .expect("recorded");
    assert_eq!((s.ladder_position(), s.hints().len()), (before, 0));
    assert_eq!((s.guiding_turns(), s.turns().len()), (0, 1));
    assert_eq!(submit(&mut s, 1, num(-0.5)), Ok(true));
    assert_eq!(s.attempts()[0].hints, 0, "not a hint");
    assert_eq!(s.attempts()[0].turns, 1);
    assert_eq!(s.evidence(), Evidence::Assisted, "but it is help");
    assert_eq!(s.outcome(), Some(Outcome::SolvedWithHelp));

    // A level only.
    let mut s = begin("sine-210", Mode::Guided);
    s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    assert_eq!(
        (s.guiding_turns(), s.turns().len(), s.stuck_count()),
        (0, 0, 0)
    );
    assert_eq!(s.ladder_position(), 3);

    // "I'm stuck" only: not help, and the success stays the learner's own.
    let mut s = begin("sine-210", Mode::Guided);
    s.stuck(ev("k1"), UtcMillis(1), &r).expect("recorded");
    assert_eq!(
        (s.ladder_position(), s.turns().len(), s.hints().len()),
        (1, 0, 0)
    );
    assert_eq!(submit(&mut s, 1, num(-0.5)), Ok(true));
    assert_eq!(s.evidence(), Evidence::FirstTry);

    // A reply counts on the next submission only, like a hint.
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    guide(&mut s, "t1", &r).expect("recorded");
    assert_eq!(submit(&mut s, 2, num(-0.5)), Ok(true));
    assert_eq!((s.attempts()[0].turns, s.attempts()[1].turns), (0, 1));
    assert_eq!(s.evidence(), Evidence::Assisted);
    // The receipt does not change (FBK-1): it still reports hints only.
    let mut s = begin("sine-210", Mode::Guided);
    guide(&mut s, "t1", &r).expect("recorded");
    let a: Answer = serde_json::from_value(num(-0.5)).expect("answer");
    let receipt = s
        .submit(ev("e1"), a, AttemptId::new("a1").expect("id"), UtcMillis(9))
        .expect("graded")
        .receipt;
    assert_eq!(receipt.hints_at_submission, 0);
}

// ---------------------------------------------------------------- delivery (T18)

/// T18: a repeated delivery of any episode event records nothing new. The counters
/// belong to the task and not to a provider: the record has no notion of who wrote the
/// reply, so a change of model in the middle does not reset anything.
#[test]
fn t18_repeated_deliveries_and_a_change_of_model_change_nothing() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    // The first reply comes from one model.
    assert_eq!(guide(&mut s, "t1", &r), Ok(false));
    let once = s.clone();
    assert_eq!(guide(&mut s, "t1", &r), Ok(true), "the same event again");
    assert_eq!(s, once);
    // The same event with another text (a second provider answering the same request)
    // still returns the recorded reply.
    let replay = s
        .tutor_turn(
            ev("t1"),
            TurnKind::Guiding,
            Origin::Asked,
            "Another wording.",
            UtcMillis(99),
            &r,
        )
        .expect("replay");
    assert!(replay.replayed);
    assert_eq!(replay.text, "What does the height of the point tell you?");
    assert_eq!(s, once);
    // The learner switches the model: the next question still needs something new,
    // and the budget still counts the first one.
    assert_eq!(
        guide(&mut s, "t2", &r),
        Err(SessionError::GuidingNotAllowed {
            why: GuidingRefusal::NoNewInformation
        })
    );
    s.hint(ev("h1"), UtcMillis(5), false)
        .expect("the ladder is not reset either");
    assert_eq!(s.ladder_position(), 3);

    // One event is one action: no kind of record can reuse the event of another.
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    s.stuck(ev("k1"), UtcMillis(6), &r).expect("recorded");
    let conflict = |e: &str| Err(SessionError::Conflict { event: ev(e) });
    for taken in ["t1", "h1", "e1", "k1"] {
        let mut x = s.clone();
        if taken != "t1" {
            assert_eq!(
                x.tutor_turn(
                    ev(taken),
                    TurnKind::Reply,
                    Origin::Asked,
                    "text",
                    UtcMillis(7),
                    &r
                )
                .map(|_| ()),
                conflict(taken)
            );
        }
        if taken != "k1" {
            assert_eq!(
                x.stuck(ev(taken), UtcMillis(7), &r).map(|_| ()),
                conflict(taken)
            );
        }
        if taken != "h1" {
            assert_eq!(
                x.hint(ev(taken), UtcMillis(7), false).map(|_| ()),
                conflict(taken)
            );
        }
        assert_eq!(
            x.close(ev(taken), Leave::Skip, UtcMillis(7)),
            conflict(taken)
        );
        if taken != "e1" {
            let a: Answer = serde_json::from_value(num(-0.5)).expect("answer");
            assert_eq!(
                x.submit(
                    ev(taken),
                    a,
                    AttemptId::new("a9").expect("id"),
                    UtcMillis(7)
                )
                .map(|_| ()),
                conflict(taken),
                "the event of a hint, a reply or a press cannot carry an answer"
            );
        }
        assert_eq!(x, s, "{taken}: a conflict records nothing");
        assert_eq!(restore(&x), x);
    }
}

/// A reply that was never delivered (the request was cancelled, the provider failed)
/// leaves no trace: no record, no help, no counter. A reply that cannot be recorded is
/// refused whole.
#[test]
fn a_cancelled_or_unusable_reply_leaves_no_trace() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    let fresh = s.clone();
    // A request cancelled before any content arrived has no call at all: only a reply
    // that is about to be shown reaches the session.
    // Empty and oversized replies.
    for text in ["", "   ", &"x".repeat(2001)] {
        assert_eq!(
            s.tutor_turn(
                ev("t1"),
                TurnKind::Reply,
                Origin::Asked,
                text,
                UtcMillis(1),
                &r
            )
            .map(|_| ()),
            Err(SessionError::InvalidHelpText)
        );
    }
    assert_eq!(s, fresh);
    assert_eq!(submit(&mut s, 1, num(-0.5)), Ok(true));
    assert_eq!(s.evidence(), Evidence::FirstTry);
    // A reply that arrives after the task was solved is not help on it.
    assert_eq!(
        s.tutor_turn(
            ev("t2"),
            TurnKind::Reply,
            Origin::Asked,
            "Late.",
            UtcMillis(2),
            &r
        )
        .map(|_| ()),
        Err(SessionError::AlreadySolved)
    );
    assert!(s.turns().is_empty());
}

// ---------------------------------------------------------------- protected contexts

/// Solo, review and exam sessions, and a guided session while a protected context is
/// open elsewhere: no reply, no "I'm stuck", no help of any kind, and nothing recorded.
#[test]
fn protected_contexts_allow_no_help() {
    let r = rules();
    for mode in [Mode::Solo, Mode::Review, Mode::Exam] {
        let mut s = begin("sine-210", mode);
        let fresh = s.clone();
        assert_eq!(
            s.tutor_turn(
                ev("t1"),
                TurnKind::Reply,
                Origin::Asked,
                "text",
                UtcMillis(1),
                &r
            )
            .map(|_| ()),
            Err(SessionError::TutorUnavailable { mode })
        );
        assert_eq!(
            s.stuck(ev("k1"), UtcMillis(2), &r).map(|_| ()),
            Err(SessionError::HintsUnavailable { mode })
        );
        assert!(
            !s.decline_solution(),
            "nothing was offered, nothing changes"
        );
        let a = s.allowed(&guided_with_consent());
        assert!(a.submit && a.leave && a.stop_questions, "{mode:?}");
        assert!(a.hint.is_none() && !a.offer_solution && !a.confirm_solution);
        assert!(!a.ask_tutor && !a.reply_counts_as_help && !a.stuck && !a.auto_question);
        assert_eq!(a.guiding_refusal, Some(GuidingRefusal::HelpOff));
        assert_eq!(s, fresh, "{mode:?}");
    }
    // A guided task while an exam or a check is open somewhere.
    let protected = Rules {
        protected: true,
        ..guided_with_consent()
    };
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    let fresh = s.clone();
    let a = s.allowed(&protected);
    assert!(a.submit && a.hint.is_none() && !a.offer_solution && !a.stuck);
    assert!(!a.ask_tutor && !a.auto_question);
    assert_eq!(a.guiding_refusal, Some(GuidingRefusal::HelpOff));
    assert_eq!(
        s.tutor_turn(
            ev("t1"),
            TurnKind::Guiding,
            Origin::Asked,
            "text",
            UtcMillis(1),
            &protected
        )
        .map(|_| ()),
        Err(SessionError::TutorUnavailable { mode: Mode::Guided })
    );
    assert_eq!(
        s.stuck(ev("k1"), UtcMillis(2), &protected).map(|_| ()),
        Err(SessionError::HintsUnavailable { mode: Mode::Guided })
    );
    assert_eq!(s, fresh);
}

// ---------------------------------------------------------------- restore (MIG-7)

/// MIG-7 and the "pause and return" scenario: the learner stops in the middle (a wrong
/// answer, a hint, a guiding reply, one "I'm stuck", a pending offer of the solution)
/// and comes back. Everything is where it was, nothing was graded or closed meanwhile,
/// and every rule continues from the stored counts.
#[test]
fn an_interrupted_episode_is_restored_with_everything_in_place() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    guide(&mut s, "t1", &r).expect("recorded");
    s.stuck(ev("k1"), UtcMillis(1), &r).expect("recorded");
    s.hint(ev("h1"), UtcMillis(2), false).expect("granted");
    s.offer_solution(false).expect("offered");

    let mut back = restore(&s);
    assert_eq!(back, s);
    let view = back.view();
    assert_eq!((view.phase, view.outcome), (Phase::Open, None));
    assert_eq!(
        (
            view.attempts,
            view.hints_used,
            view.stuck,
            view.guiding_turns
        ),
        (1, 1, 1, 1)
    );
    assert_eq!(view.next_hint, Some(HintLevel::Solution));
    assert!(view.solution_offered && view.can_submit);
    assert_eq!(
        back.turns()[0].text,
        "What does the height of the point tell you?"
    );
    assert_eq!(back.allowed(&r), s.allowed(&r));
    // The rules go on from the stored counts.
    assert_eq!(
        back.allowed(&r).guiding_refusal,
        Some(GuidingRefusal::NoNewInformation)
    );
    let second = back.stuck(ev("k2"), UtcMillis(9), &r).expect("recorded");
    assert_eq!((second.count, second.questions_ended), (2, true));
    // And the learner finishes with what they had: the help taken still counts.
    assert_eq!(submit(&mut back, 2, num(-0.5)), Ok(true));
    assert_eq!(back.outcome(), Some(Outcome::SolvedWithHelp));
    assert_eq!(restore(&back), back);
}

/// Sessions written before the episode existed read as before, and a session that used
/// none of it is still stored in the old shape.
#[test]
fn old_snapshots_read_and_unused_fields_are_not_written() {
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    assert_eq!(submit(&mut s, 2, num(-0.5)), Ok(true));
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
    assert!(v["attempts"][0].get("turns").is_none());
    let back: Session = serde_json::from_value(v.clone()).expect("reads");
    assert_eq!(serde_json::to_value(&back).expect("ser"), v);
    assert_eq!(back.outcome(), Some(Outcome::IndependentlySolved));
    assert_eq!((back.stuck_count(), back.guiding_turns()), (0, 0));

    // An old session where the worked example was shown and the answer typed after it:
    // it still reads, the worked example counts as a shown solution (the success is
    // "assisted"), and its stored grade is not touched.
    let mut old = v.clone();
    old["attempts"].as_array_mut().expect("array").remove(0);
    old["attempts"][0]["ordinal"] = 1.into();
    old["attempts"][0]["hints"] = 1.into();
    old["attempts"][0]["solution_seen"] = true.into();
    old["hints"] = json!([{"level": "worked_example", "at": 5, "after_attempts": 0}]);
    let back: Session = serde_json::from_value(old.clone()).expect("old snapshot reads");
    assert_eq!(serde_json::to_value(&back).expect("ser"), old);
    assert!(back.solution_shown());
    assert_eq!(back.outcome(), Some(Outcome::SolvedWithHelp));
    assert_eq!(back.evidence(), Evidence::Assisted);

    // The same old session before the answer was typed: it went on taking answers
    // then, and it still does, so no stored session becomes a dead end.
    let mut open = old.clone();
    open["attempts"] = json!([]);
    let mut back: Session = serde_json::from_value(open.clone()).expect("old snapshot reads");
    assert_eq!(serde_json::to_value(&back).expect("ser"), open);
    assert_eq!((back.phase(), back.outcome()), (Phase::BeforeCommit, None));
    assert!(back.view().can_submit);
    assert_eq!(submit(&mut back, 1, num(-0.5)), Ok(true));
    assert_eq!(back.evidence(), Evidence::Assisted);
    assert_eq!(back.outcome(), Some(Outcome::SolvedWithHelp));
}

/// A stored snapshot cannot claim what the methods never produce.
#[test]
fn forged_episode_records_are_refused_on_restore() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    guide(&mut s, "t1", &r).expect("recorded");
    s.stuck(ev("k1"), UtcMillis(1), &r).expect("recorded");
    assert_eq!(submit(&mut s, 2, num(0.25)), Ok(false));
    let base = serde_json::to_value(&s).expect("ser");
    assert!(serde_json::from_value::<Session>(base.clone()).is_ok());
    let forged = |f: &dyn Fn(&mut Value)| {
        let mut v = base.clone();
        f(&mut v);
        serde_json::from_value::<Session>(v).is_err()
    };
    assert!(
        forged(&|v| v["attempts"][1]
            .as_object_mut()
            .expect("object")
            .remove("turns")
            .map(|_| ())
            .unwrap_or(())),
        "help hidden from the attempt it preceded"
    );
    assert!(
        forged(&|v| v["turns"][0]["event"] = "e1".into()),
        "an event used twice"
    );
    assert!(
        forged(&|v| v["stuck"][0]["event"] = "t1".into()),
        "an event used twice"
    );
    assert!(
        forged(&|v| v["turns"][0]["text"] = "".into()),
        "an empty reply"
    );
    assert!(
        forged(&|v| v["turns"][0]["after_attempts"] = 7.into()),
        "a reply from the future"
    );
    assert!(
        forged(&|v| v["heard"] = json!({"event": "m1", "turns": 5})),
        "a message after replies that do not exist"
    );
    assert!(
        forged(
            &|v| v["closed"] = json!({"event": "x1", "how": "skip", "at": 1, "attempts": 1, "hints": 0, "turns": 1})
        ),
        "a submission after the task was closed"
    );
    assert!(
        !forged(
            &|v| v["closed"] = json!({"event": "x1", "how": "skip", "at": 1, "attempts": 2, "hints": 0, "turns": 1})
        ),
        "a leave with the right counts is a valid state"
    );
    // Help in a mode that has none.
    let solo = begin("sine-210", Mode::Solo);
    let mut v = serde_json::to_value(&solo).expect("ser");
    v["stuck"] = json!([{"event": "k1", "at": 1, "after_attempts": 0}]);
    assert!(serde_json::from_value::<Session>(v).is_err());
    // A submission after the solution was shown through the ladder.
    let mut shown = begin("sine-210", Mode::Guided);
    shown.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    shown.offer_solution(false).expect("offered");
    shown
        .confirm_solution(ev("c1"), UtcMillis(2), false)
        .expect("shown");
    let mut v = serde_json::to_value(&shown).expect("ser");
    let mut solved = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut solved, 1, num(-0.5)), Ok(true));
    let mut attempt = serde_json::to_value(&solved).expect("ser")["attempts"][0].clone();
    attempt["hints"] = 2.into();
    attempt["solution_seen"] = true.into();
    v["attempts"] = json!([attempt]);
    assert!(serde_json::from_value::<Session>(v).is_err());
}

/// Every sequence of episode actions leaves a session that its own restore accepts and
/// that restores to itself: a learner can never be locked out of a session by using it.
#[test]
fn every_reachable_session_restores_to_itself() {
    let r = guided_with_consent();
    // Actions, each tried at every step of a walk of depth 5 (7^5 = 16 807 walks).
    let act = |s: &mut Session, a: u32, n: u32| {
        let e = ev(&format!("z{n}"));
        let t = UtcMillis(i64::from(n));
        match a {
            0 => drop(submit(s, n, num(0.5))),
            1 => drop(s.hint(e, t, false)),
            2 => drop(s.offer_solution(false)),
            3 => drop(s.confirm_solution(e, t, false)),
            4 => drop(s.tutor_turn(e, TurnKind::Guiding, Origin::Asked, "Why?", t, &r)),
            5 => drop(s.stuck(e, t, &r)),
            _ => {
                s.learner_wrote(ev(&format!("w{n}")));
                if n == 4 {
                    drop(s.close(e, Leave::Skip, t));
                }
            }
        }
    };
    let mut walks = 0u32;
    for code in 0..7u32.pow(5) {
        let mut s = begin("sine-210", Mode::Guided);
        let mut c = code;
        for n in 0..5 {
            act(&mut s, c % 7, n);
            c /= 7;
        }
        // One right answer at the end, where the task still takes one.
        let _ = submit(&mut s, 9, num(-0.5));
        assert_eq!(restore(&s), s, "walk {code}");
        // The invariants of the three facts.
        assert!(s.guiding_turns() <= r.params.guiding_turns, "walk {code}");
        let helped = !s.hints().is_empty() || !s.turns().is_empty();
        if s.is_solved() && helped {
            assert_eq!(s.evidence(), Evidence::Assisted, "walk {code}");
        }
        if s.solution_shown() {
            assert_eq!(s.outcome(), Some(Outcome::SolutionViewed), "walk {code}");
            assert!(!s.is_solved(), "walk {code}");
        }
        assert_eq!(
            s.outcome().is_some(),
            s.phase() == Phase::Done,
            "walk {code}"
        );
        walks += 1;
    }
    assert_eq!(walks, 16_807);
}

// ---------------------------------------------------------------- findings of the review

/// T04 as one sequence on one task: "I'm stuck", "I'm stuck", "Stop questions" while a
/// reply is on its way. (That the pause is still there after a restart is a matter of
/// the host that stores the thread: not verified before WP-04a.)
#[test]
fn t04_the_whole_sequence_on_one_task() {
    let r = guided_with_consent();
    let mut s = begin("sine-210", Mode::Guided);
    assert!(
        !s.stuck(ev("k1"), UtcMillis(1), &r)
            .expect("first")
            .questions_ended
    );
    assert!(
        s.stuck(ev("k2"), UtcMillis(2), &r)
            .expect("second")
            .questions_ended
    );
    let paused = Rules {
        settings: Settings {
            questions_paused: Branch::default().stop_questions().questions_paused,
            ..r.settings
        },
        ..r
    };
    for (kind, origin) in [
        (TurnKind::Guiding, Origin::Asked),
        (TurnKind::Guiding, Origin::Auto),
        (TurnKind::Reply, Origin::Auto),
    ] {
        assert!(matches!(
            s.tutor_turn(ev("late"), kind, origin, "Why?", UtcMillis(3), &paused),
            Err(SessionError::GuidingNotAllowed { .. })
        ));
    }
    assert!(s.attempts().is_empty() && s.hints().is_empty() && s.turns().is_empty());
    assert_eq!((s.outcome(), Grade::from_session(&s)), (None, None));
    // Only the hint and a break are left, and a direct answer when asked for.
    let a = s.allowed(&paused);
    assert_eq!(a.hint, Some(HintLevel::Principle));
    assert!(a.leave && a.ask_tutor && !a.auto_question && !a.offer_solution);
    s.tutor_turn(
        ev("r1"),
        TurnKind::Reply,
        Origin::Asked,
        "A direct answer.",
        UtcMillis(4),
        &paused,
    )
    .expect("a direct answer after two stuck presses and a stop");
}

/// A direct answer on request stays available when the guiding replies are used up.
/// "I'm stuck" with only the solution left offers it and opens nothing. With questions
/// stopped, one press already says that the questions are over.
#[test]
fn direct_answers_and_stuck_at_the_edges() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    guide(&mut s, "t1", &r).expect("first");
    s.learner_wrote(ev("m1"));
    guide(&mut s, "t2", &r).expect("second");
    s.tutor_turn(
        ev("r1"),
        TurnKind::Reply,
        Origin::Asked,
        "Directly.",
        UtcMillis(1),
        &r,
    )
    .expect("the budget limits questions, not answers");

    let mut s = begin("sine-210", Mode::Guided);
    s.hint(ev("h1"), UtcMillis(1), false).expect("principle");
    let stuck = s.stuck(ev("k1"), UtcMillis(2), &r).expect("recorded");
    assert_eq!(stuck.next_hint, Some(HintLevel::Solution));
    assert!(
        !s.solution_offered() && !s.solution_shown(),
        "offered by nobody"
    );
    assert!(s.allowed(&r).offer_solution && s.allowed(&r).hint.is_none());

    let paused = Rules {
        settings: Settings {
            questions_paused: true,
            ..Settings::default()
        },
        ..r
    };
    let mut s = begin("sine-210", Mode::Guided);
    assert!(
        s.stuck(ev("k1"), UtcMillis(1), &paused)
            .expect("recorded")
            .questions_ended
    );
}

/// A message delivered twice is one message: it does not open a second guiding reply.
/// What the message says is never read, and a repeated wrong answer is a submission
/// like any other: the rules count actions.
#[test]
fn a_redelivered_message_is_not_new_information() {
    let r = rules();
    let mut s = begin("sine-210", Mode::Guided);
    s.learner_wrote(ev("m1"));
    guide(&mut s, "t1", &r).expect("first");
    s.learner_wrote(ev("m1"));
    assert_eq!(
        guide(&mut s, "t2", &r),
        Err(SessionError::GuidingNotAllowed {
            why: GuidingRefusal::NoNewInformation
        }),
        "the same message again adds nothing"
    );
    // The event of another record is not a message either.
    s.learner_wrote(ev("t1"));
    assert_eq!(
        s.allowed(&r).guiding_refusal,
        Some(GuidingRefusal::NoNewInformation)
    );
    assert_eq!(restore(&s), s);
    s.learner_wrote(ev("m2"));
    assert_eq!(s.allowed(&r).guiding_refusal, None);
    assert_eq!(restore(&s), s);
    // A repeated identical wrong submission counts: it is an action of the learner.
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    guide(&mut s, "t1", &r).expect("first");
    assert_eq!(submit(&mut s, 2, num(0.5)), Ok(false));
    assert_eq!(s.allowed(&r).guiding_refusal, None);
}

/// The consent to automatic questions is enforced where the reply is recorded, not
/// only in the list of allowed actions: an unprompted reply of any kind is refused
/// without the consent, without the "Guided" initiative, and when it does not follow a
/// wrong submission directly.
#[test]
fn an_unprompted_reply_is_recorded_only_with_consent_after_a_wrong_submission() {
    let consent = guided_with_consent();
    let auto = |s: &mut Session, kind: TurnKind, r: &Rules| {
        s.tutor_turn(ev("auto"), kind, Origin::Auto, "Why?", UtcMillis(5), r)
            .map(|_| ())
    };
    let not_asked = Err(SessionError::GuidingNotAllowed {
        why: GuidingRefusal::NotAsked,
    });
    let mut s = begin("sine-210", Mode::Guided);
    assert_eq!(
        auto(&mut s, TurnKind::Guiding, &consent),
        not_asked,
        "on opening a task"
    );
    assert_eq!(submit(&mut s, 1, num(0.5)), Ok(false));
    for r in [
        rules(),
        Rules {
            settings: Settings {
                auto_questions: false,
                ..consent.settings
            },
            ..consent
        },
        Rules {
            settings: Settings {
                initiative: Initiative::OnRequest,
                ..consent.settings
            },
            ..consent
        },
    ] {
        for kind in [TurnKind::Guiding, TurnKind::Reply] {
            assert_eq!(auto(&mut s, kind, &r), not_asked);
        }
    }
    assert!(s.turns().is_empty());
    assert_eq!(auto(&mut s, TurnKind::Guiding, &consent), Ok(()));
    assert_eq!(s.guiding_turns(), 1);
}

/// The protected context outside the session closes the ladder itself, not only the
/// list of allowed actions; and an exam says nothing through the error of a leave.
#[test]
fn the_protected_context_closes_the_ladder_and_an_exam_leave_leaks_nothing() {
    let mut s = begin("sine-210", Mode::Guided);
    let off = || Err(SessionError::HintsUnavailable { mode: Mode::Guided });
    assert_eq!(s.hint(ev("h1"), UtcMillis(1), true).map(|_| ()), off());
    assert_eq!(s.offer_solution(true), off());
    s.hint(ev("h1"), UtcMillis(1), false).expect("principle");
    assert_eq!(s.offer_solution(true), off());
    s.offer_solution(false).expect("offered");
    assert_eq!(
        s.confirm_solution(ev("c1"), UtcMillis(2), true).map(|_| ()),
        off()
    );
    assert!(!s.solution_shown() && s.hints().len() == 1);

    let mut errors = Vec::new();
    for answer in [num(-0.5), num(0.5)] {
        let mut s = begin("sine-210", Mode::Exam);
        let _ = submit(&mut s, 1, answer);
        errors.push(s.close(ev("x1"), Leave::Abandon, UtcMillis(3)));
        assert_eq!(s.outcome(), None);
    }
    assert_eq!(errors[0], Err(SessionError::ExamAnswerLocked));
    assert_eq!(
        errors[0], errors[1],
        "the same refusal for a right and a wrong answer"
    );
    // Before the answer an exam item can be left like any task.
    let mut s = begin("sine-210", Mode::Exam);
    s.close(ev("x1"), Leave::Skip, UtcMillis(1))
        .expect("closed");
    assert_eq!(s.phase(), Phase::Done);
}
