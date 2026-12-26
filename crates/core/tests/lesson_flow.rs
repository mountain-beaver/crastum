//! The lesson as a learner meets it (tutor pedagogy WP-07a, WP-05b, WP-07c): what of a
//! scene a host may draw at each stage (SCN-T1, ARC-06, ARC-07), the prediction that
//! is fixed before it is tested (T01), and the course of the lesson from the core
//! (LRN-T3). Run on the draft sine lesson and on the synthetic pack of another shape.

use atlas_core::answer::Answer;
use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::family::{Interaction, Role};
use atlas_core::pack::{CheckOptions, Pack};
use atlas_core::params::Params;
use atlas_core::pedagogy::episode::{Leave, Origin, Outcome, Phase, Settings, TurnKind};
use atlas_core::pedagogy::next_step::{Record, StepKind, StepState, lesson};
use atlas_core::review::FixedDelay;
use atlas_core::review::Grade;
use atlas_core::scene::{SceneKind, SceneState};
use atlas_core::session::{Rules, Session, SessionError, Show};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const DRAFT: &str = include_str!("../../../packs/fixtures/sine-v3-draft.json");
const SINE_V2: &str = include_str!("../../../packs/sine.json");

fn draft() -> Pack {
    Pack::parse_with(DRAFT, &CheckOptions::AUTHORED)
        .unwrap_or_else(|e| panic!("{:?}", e.problems()))
}

fn id(s: &str) -> TaskId {
    TaskId::new(s).unwrap()
}

fn ev(s: &str) -> ClientEventId {
    ClientEventId::new(s).unwrap()
}

fn begin(p: &Pack, task: &str) -> Session {
    Session::begin(
        SessionId::new(format!("s-{task}")).unwrap(),
        p,
        &id(task),
        Mode::Guided,
        7,
    )
    .expect("session")
}

fn choice(key: &str) -> Answer {
    Answer::Key {
        key: key.to_owned(),
    }
}

fn submit(
    s: &mut Session,
    event: &str,
    a: Answer,
) -> Result<atlas_core::session::Submission, SessionError> {
    s.submit(
        ev(event),
        a,
        AttemptId::new(format!("a-{event}")).unwrap(),
        UtcMillis(10),
    )
}

fn board(s: &Session, at: Option<&[f64]>, show: Option<Show>) -> Value {
    serde_json::to_value(s.board(at, show).expect("a board")).unwrap()
}

fn circle(angle: i32) -> SceneState {
    SceneState::new(SceneKind::UnitCircle, &[angle]).unwrap()
}

fn restored(s: &Session) -> Session {
    let text = serde_json::to_string(s).unwrap();
    let back: Session = serde_json::from_str(&text).expect("a valid snapshot");
    assert_eq!(&back, s);
    back
}

// ---------------------------------------------------------------- the scene (SCN-T1)

#[test]
fn a_closed_channel_is_absent_from_the_board_not_hidden() {
    let p = draft();
    // A prediction before it is fixed: the start position and nothing else.
    let s = begin(&p, "predict-125");
    let b = board(&s, None, None);
    assert_eq!(b["kind"], "unit_circle");
    assert_eq!(b["capabilities"], json!(["geometry"]));
    assert_eq!(b["params"][0]["value"], 55);
    assert!(b["point"].is_array());
    for closed in ["readout", "table", "trace", "marks", "plot"] {
        assert!(b.get(closed).is_none(), "{closed} is closed: {b}");
    }
    // Asking for another position changes nothing while the controls are closed: the
    // future state cannot be read through the board.
    assert_eq!(board(&s, Some(&[125.0]), None), b);
    // Nor through the marks of an explanation that was not shown.
    assert_eq!(board(&s, None, Some(Show::Explanation(0))), b);
    assert_eq!(
        board(
            &s,
            None,
            Some(Show::Help {
                index: 0,
                step: Some(0)
            })
        ),
        b
    );

    // The primary form: the frame of the model and nothing of it.
    let inst = p
        .instances_of("signed-height.order")
        .next()
        .unwrap()
        .id
        .clone();
    let s = begin(&p, inst.as_str());
    let b = board(&s, Some(&[90.0]), None);
    assert_eq!(b, json!({"kind": "unit_circle", "capabilities": []}));

    // Free exploration: everything, at the state asked for.
    let s = begin(&p, "explore-circle");
    let b = board(&s, Some(&[30.0]), None);
    assert_eq!(
        b["capabilities"],
        json!(["geometry", "controls", "readout", "table", "play"])
    );
    assert!((b["readout"].as_f64().unwrap() - 0.5).abs() < 1e-12);
    assert_eq!(b["params"][0]["value"], 30);
    assert!(b["table"]["rows"].as_array().unwrap().len() > 3);
    // The wave is traced up to the point and not beyond it.
    let trace = b["trace"].as_array().unwrap();
    assert_eq!(trace.first().unwrap(), &json!([0.0, 0.0]));
    assert_eq!(trace.last().unwrap()[0], 30.0);
    assert!(trace.iter().all(|p| p[0].as_f64().unwrap() <= 30.0));
    // An intro step moves the model to its state until the learner moves it.
    let b = board(&s, None, Some(Show::Intro(5)));
    assert_eq!(b["params"][0]["value"], 240);
    assert_eq!(b["marks"][0]["role"], "step");
    assert!(b["marks"][0]["value"].as_f64().unwrap() < 0.0);
    // The last step builds the wave on the circle: the trace grows with the turn.
    let s = begin(&p, "wave-trace");
    let b = board(&s, Some(&[360.0]), None);
    assert_eq!(b["kind"], "unit_circle");
    assert_eq!(b["trace"].as_array().unwrap().len(), 73);
    // A plotted function is a board too (a task of an older pack).
    let parabola = Pack::parse(include_str!("../../../packs/parabola.json")).expect("parabola");
    let s = begin(&parabola, "write-shifted");
    let b = board(&s, None, None);
    assert_eq!(b["kind"], "function_plot");
    // A recall task opens nothing before the answer: the plot is absent, not hidden.
    assert!(b["plot"].is_null());
}

#[test]
fn the_view_of_a_schema_3_task_has_no_scene_and_older_views_are_unchanged() {
    let p = draft();
    for t in p.tasks().iter().chain(p.instances()) {
        let v = serde_json::to_value(t.view(1)).unwrap();
        assert!(v["scene"].is_null(), "{}", t.id);
        assert_eq!(v["staging"]["role"], t.meta.role.name(), "{}", t.id);
        if t.meta.role != Role::Lesson || t.meta.intro.is_empty() {
            // Nothing of a table or a start state travels with the view.
            assert!(!v.to_string().contains("\"rows\""), "{}", t.id);
        }
    }
    let s = begin(&p, "predict-125");
    let view = serde_json::to_value(s.view()).unwrap();
    // Where the test will be is not in the view before the prediction is fixed.
    assert!(view["prediction"]["target"].is_null());
    assert!(view["prediction"]["truth"].is_null());
    // Schema 2: the view is what it was, byte for byte in its keys.
    let old = Pack::parse(SINE_V2).unwrap();
    let t = &old.tasks()[0];
    let v = serde_json::to_value(t.view(1)).unwrap();
    assert!(v.get("staging").is_none());
    assert!(v["scene"].is_object());
    let s = Session::begin(SessionId::new("s").unwrap(), &old, &t.id, Mode::Guided, 1).unwrap();
    let v = serde_json::to_value(s.view()).unwrap();
    for added in ["formative", "prediction", "explanation"] {
        assert!(v.get(added).is_none(), "{added}");
    }
}

// ---------------------------------------------------------------- the prediction (T01)

#[test]
fn a_formative_prediction_is_fixed_tested_and_never_graded() {
    let p = draft();
    let mut s = begin(&p, "predict-125");
    assert_eq!(s.phase(), Phase::BeforeCommit);
    assert!(s.is_formative());
    // Nothing to test before a prediction.
    assert_eq!(
        s.observe(ev("o0"), None, UtcMillis(1)),
        Err(SessionError::NothingToObserve)
    );
    assert!(s.explanation().is_none());

    let sub = submit(&mut s, "e1", choice("higher")).unwrap();
    // Whether it is right is not said before the test: not in the receipt, not in the view.
    assert_eq!(sub.receipt.correct, None);
    assert_eq!(sub.receipt.solved, None);
    assert!(sub.receipt.misconception.is_none());
    let v = s.view();
    assert_eq!(v.phase, Phase::Open);
    assert_eq!(v.solved, None);
    assert_eq!(v.outcome, None);
    assert!(!v.can_submit);
    assert_eq!(v.next_hint, None);
    let pv = v.prediction.unwrap();
    assert_eq!(pv.fixed, Some(choice("higher")));
    assert!(!pv.observed && pv.truth.is_none() && pv.correct.is_none());

    // It cannot be rewritten, helped or left; the same event is a replay.
    assert_eq!(
        submit(&mut s, "e2", choice("same")).unwrap_err(),
        SessionError::PredictionFixed
    );
    assert_eq!(
        s.hint(ev("h1"), UtcMillis(2), false).unwrap_err(),
        SessionError::PredictionFixed
    );
    assert_eq!(
        s.close(ev("c1"), Leave::Skip, UtcMillis(2)).unwrap_err(),
        SessionError::PredictionFixed
    );
    let replay = submit(&mut s, "e1", choice("higher")).unwrap();
    assert!(replay.replayed);
    assert_eq!(replay.receipt.correct, None);

    // The model opens; the start and the target are marked, the target without a value.
    let b = board(&s, Some(&[90.0]), None);
    assert_eq!(b["capabilities"].as_array().unwrap().len(), 5);
    assert_eq!(b["readout"], 1.0);
    assert_eq!(b["marks"][0]["role"], "start");
    assert_eq!(b["marks"][1]["role"], "target");
    assert!(b["marks"][1].get("value").is_none());

    // Somewhere else is not the test; the target is. A restart in between loses nothing.
    let mut s = restored(&s);
    assert_eq!(
        s.observe(ev("o1"), Some(&circle(100)), UtcMillis(3)),
        Ok(false)
    );
    assert_eq!(s.phase(), Phase::Open);
    assert_eq!(
        s.observe(ev("o1"), Some(&circle(125)), UtcMillis(3)),
        Ok(true)
    );
    assert_eq!(s.observe(ev("o2"), None, UtcMillis(4)), Ok(true));
    let s = restored(&s);
    let v = s.view();
    assert_eq!(v.phase, Phase::Done);
    assert_eq!(v.outcome, Some(Outcome::NotSolved));
    let pv = v.prediction.unwrap();
    assert_eq!(pv.fixed, Some(choice("higher")));
    assert_eq!(pv.truth, Some(choice("same")));
    assert_eq!(pv.correct, Some(false));
    let b = board(&s, Some(&[125.0]), None);
    assert!(b["marks"][1]["value"].is_number());

    // The explanation follows the test, step by step on the model.
    let steps = s.explanation().expect("steps");
    assert_eq!(v.explanation, steps.len());
    let b = board(&s, None, Some(Show::Explanation(0)));
    assert_eq!(b["marks"][0]["role"], "step");
    assert_eq!(b["marks"][0]["values"], json!([90]));

    // Observation, not evidence.
    assert_eq!(Grade::from_session(&s), None);
    assert_eq!(Grade::of_outcome(&s), None);
}

#[test]
fn a_graded_prediction_counts_once_and_the_refusals_do_not_tell_right_from_wrong() {
    let p = draft();
    let fresh = || begin(&p, "predict-145");
    // From memory: no help before the commitment.
    let mut s = fresh();
    assert_eq!(s.view().next_hint, None);
    assert_eq!(
        s.hint(ev("h"), UtcMillis(1), false).unwrap_err(),
        SessionError::HintsUnavailable { mode: Mode::Guided }
    );
    assert_eq!(
        s.offer_solution(false).unwrap_err(),
        SessionError::HintsUnavailable { mode: Mode::Guided }
    );

    let mut right = fresh();
    let mut wrong = fresh();
    let r = submit(&mut right, "e", choice("same")).unwrap();
    let w = submit(&mut wrong, "e", choice("lower")).unwrap();
    assert_eq!(
        serde_json::to_value(&r.receipt).unwrap()["correct"],
        Value::Null
    );
    assert_eq!(
        serde_json::to_value(&r.receipt).unwrap()["correct"],
        serde_json::to_value(&w.receipt).unwrap()["correct"]
    );
    // Every refusal after the commitment is the same for both.
    for s in [&mut right, &mut wrong] {
        assert_eq!(
            submit(s, "e2", choice("higher")).unwrap_err(),
            SessionError::PredictionFixed
        );
        assert_eq!(
            s.hint(ev("h"), UtcMillis(2), false).unwrap_err(),
            SessionError::PredictionFixed
        );
        assert_eq!(
            s.offer_solution(false).unwrap_err(),
            SessionError::PredictionFixed
        );
        assert_eq!(
            s.close(ev("c"), Leave::Abandon, UtcMillis(2)).unwrap_err(),
            SessionError::PredictionFixed
        );
        let v = serde_json::to_value(s.view()).unwrap();
        assert_eq!(v["solved"], Value::Null);
        assert_eq!(v["outcome"], Value::Null);
    }
    let strip = |s: &Session| {
        let mut v = serde_json::to_value(s.view()).unwrap();
        v["prediction"]["fixed"] = Value::Null;
        v
    };
    assert_eq!(strip(&right), strip(&wrong));

    // "I've compared them" finishes it as well as reaching the target.
    assert_eq!(right.observe(ev("o"), None, UtcMillis(5)), Ok(true));
    assert_eq!(
        wrong.observe(ev("o"), Some(&circle(145)), UtcMillis(5)),
        Ok(true)
    );
    assert_eq!(right.outcome(), Some(Outcome::IndependentlySolved));
    assert_eq!(wrong.outcome(), Some(Outcome::NotSolved));
    // A right pick out of three is weak evidence; a wrong one is "not yet". Looking at
    // the model afterwards changes neither.
    assert_eq!(Grade::from_session(&right), Some(Grade::WeakFirstTry));
    assert_eq!(Grade::from_session(&wrong), Some(Grade::NotYet));
    assert_eq!(
        submit(&mut wrong, "e3", choice("same")).unwrap_err(),
        SessionError::PredictionFixed
    );
    assert_eq!(Grade::of_outcome(&wrong), Some(Grade::NotYet));
    restored(&right);
    restored(&wrong);

    // Skipping before the commitment records no answer.
    let mut s = fresh();
    s.close(ev("skip"), Leave::Skip, UtcMillis(1)).unwrap();
    assert_eq!(s.outcome(), Some(Outcome::Skipped));
    assert_eq!(Grade::of_outcome(&s), None);
    assert_eq!(
        s.observe(ev("o"), None, UtcMillis(2)),
        Err(SessionError::NothingToObserve)
    );
}

#[test]
fn a_snapshot_cannot_carry_a_second_prediction_or_help_after_it() {
    let p = draft();
    let mut s = begin(&p, "predict-125");
    submit(&mut s, "e1", choice("higher")).unwrap();
    let mut v = serde_json::to_value(&s).unwrap();
    // An observation moved onto a task that is not a prediction.
    let mut other = serde_json::to_value(begin(&p, "explore-circle")).unwrap();
    other["observed"] = json!({"event": "o", "at": 1});
    assert!(serde_json::from_value::<Session>(other).is_err());
    // A second attempt appended by hand.
    let first = v["attempts"][0].clone();
    let mut second = first.clone();
    second["client_event"] = json!("e2");
    second["id"] = json!("a-e2");
    second["ordinal"] = json!(2);
    v["attempts"] = json!([first, second]);
    assert!(serde_json::from_value::<Session>(v).is_err());
}

fn rules() -> Rules {
    Rules {
        params: Params::PILOT,
        settings: Settings::default(),
        protected: false,
    }
}

fn begin_in(p: &Pack, task: &str, mode: Mode) -> Session {
    Session::begin(
        SessionId::new(format!("s-{task}")).unwrap(),
        p,
        &id(task),
        mode,
        7,
    )
    .expect("session")
}

/// Review of WP-07c: "I'm stuck", a tutor reply and the list of allowed actions told a
/// right prediction from a wrong one, and a grade existed before the test.
#[test]
fn nothing_about_a_fixed_prediction_depends_on_whether_it_holds() {
    let p = draft();
    // Before the commitment a graded prediction takes no reply and no "I'm stuck".
    let mut s = begin(&p, "predict-145");
    assert_eq!(
        s.stuck(ev("st"), UtcMillis(1), &rules()).unwrap_err(),
        SessionError::HintsUnavailable { mode: Mode::Guided }
    );
    assert_eq!(
        s.tutor_turn(
            ev("t"),
            TurnKind::Reply,
            Origin::Asked,
            "hello",
            UtcMillis(1),
            &rules()
        )
        .unwrap_err(),
        SessionError::HintsUnavailable { mode: Mode::Guided }
    );
    let a = serde_json::to_value(s.allowed(&rules())).unwrap();
    assert_eq!(a["hint"], Value::Null, "{a}");

    let mut right = begin(&p, "predict-145");
    let mut wrong = begin(&p, "predict-145");
    submit(&mut right, "e", choice("same")).unwrap();
    submit(&mut wrong, "e", choice("lower")).unwrap();
    let scheduler = FixedDelay::default();
    for s in [&mut right, &mut wrong] {
        assert_eq!(
            s.stuck(ev("st"), UtcMillis(2), &rules()).unwrap_err(),
            SessionError::PredictionFixed
        );
        assert_eq!(
            s.tutor_turn(
                ev("t"),
                TurnKind::Reply,
                Origin::Asked,
                "hello",
                UtcMillis(2),
                &rules()
            )
            .unwrap_err(),
            SessionError::PredictionFixed
        );
        // No grade, no review card, no evidence before the test.
        assert_eq!(Grade::from_session(s), None);
        assert!(session_review(&scheduler, s, None).is_none());
        assert!(s.hints().is_empty() && s.view().guiding_turns == 0);
    }
    assert_eq!(
        serde_json::to_value(right.allowed(&rules())).unwrap(),
        serde_json::to_value(wrong.allowed(&rules())).unwrap()
    );
    let a = serde_json::to_value(right.allowed(&rules())).unwrap();
    assert_eq!(a["hint"], Value::Null, "{a}");

    // Tested: both end, the right one and the wrong one alike.
    right.observe(ev("o"), None, UtcMillis(5)).unwrap();
    wrong.observe(ev("o"), None, UtcMillis(5)).unwrap();
    assert!(session_review(&scheduler, &right, None).is_some());
    assert!(session_review(&scheduler, &wrong, None).is_some());
    // The event of the observation belongs to it: nothing else can take it.
    assert!(matches!(
        begin(&p, "predict-125").observe(ev("x"), None, UtcMillis(1)),
        Err(SessionError::NothingToObserve)
    ));

    // Where the test is does not leave the core before the commitment.
    let v = serde_json::to_value(begin(&p, "predict-145").view()).unwrap();
    assert_eq!(v["prediction"]["target"], Value::Null);
    let v = serde_json::to_value(right.view()).unwrap();
    assert_eq!(v["prediction"]["target"]["values"], json!([145]));
}

#[test]
fn an_exam_keeps_back_what_the_test_of_a_prediction_showed() {
    let p = draft();
    let mut s = begin_in(&p, "predict-145", Mode::Exam);
    submit(&mut s, "e", choice("lower")).unwrap();
    assert_eq!(s.observe(ev("o"), None, UtcMillis(3)), Ok(true));
    let v = serde_json::to_value(s.view()).unwrap();
    assert_eq!(v["prediction"]["observed"], true);
    assert_eq!(v["prediction"]["truth"], Value::Null);
    assert_eq!(v["prediction"]["correct"], Value::Null);
    assert_eq!(v["solved"], Value::Null);
    assert!(v.get("explanation").is_none(), "{v}");
    assert!(s.explanation().is_none());
}

#[test]
fn an_introduction_cannot_mark_what_the_task_keeps_closed() {
    // The same pack with an introduction put on a recall task that opens nothing.
    let mut v: Value = serde_json::from_str(DRAFT).unwrap();
    let task = v["tasks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|t| t["id"] == "faded-three")
        .unwrap();
    task["intro"] = json!([{"text": "Look here.", "show": [[40]]}]);
    let p = Pack::parse_with(&v.to_string(), &CheckOptions::AUTHORED)
        .unwrap_or_else(|e| panic!("{:?}", e.problems()));
    let s = begin(&p, "faded-three");
    let b = board(&s, None, Some(Show::Intro(0)));
    assert!(b.get("marks").is_none(), "{b}");
    let view = serde_json::to_value(p.resolve(&id("faded-three")).unwrap().view(1)).unwrap();
    assert!(view["staging"]["intro"][0].get("show").is_none(), "{view}");
    // Where the geometry is open the states stay.
    let view = serde_json::to_value(p.resolve(&id("explore-circle")).unwrap().view(1)).unwrap();
    assert_eq!(
        view["staging"]["intro"][1]["show"][0]["values"],
        json!([40])
    );
}

// ---------------------------------------------------------------- the course (LRN-T3)

fn record(task: &str, phase: Phase, outcome: Option<Outcome>) -> Record {
    Record {
        task: id(task),
        phase,
        outcome,
    }
}

fn done(task: &str, outcome: Outcome) -> Record {
    record(task, Phase::Done, Some(outcome))
}

#[test]
fn the_course_of_the_lesson_comes_from_the_pack_and_the_history() {
    let p = draft();
    let params = Params::PILOT;
    let l = lesson(&p, &[], &params);
    let titles: Vec<(&str, StepKind)> = l
        .steps
        .iter()
        .map(|s| (s.task.as_ref().map_or("", |t| t.as_str()), s.kind))
        .collect();
    // Exploration, prediction, worked example, supported practice, then alone.
    assert_eq!(titles[0], ("explore-circle", StepKind::Explore));
    assert_eq!(titles[1], ("predict-125", StepKind::Predict));
    assert_eq!(titles[2], ("predict-210", StepKind::Predict));
    assert_eq!(titles[3], ("worked-three", StepKind::Guided));
    assert_eq!(titles[4], ("faded-three", StepKind::Guided));
    assert_eq!(titles[5].1, StepKind::Independent);
    assert_eq!(l.independent, Some(5));
    // Three graded predictions whose outcomes differ: no single answer passes them.
    assert_eq!(titles[6], ("predict-160", StepKind::Predict));
    assert_eq!(titles[7], ("predict-145", StepKind::Predict));
    assert_eq!(titles[8], ("predict-340", StepKind::Predict));
    let truths: BTreeSet<String> = ["predict-160", "predict-145", "predict-340"]
        .iter()
        .map(|id| {
            let mut s = begin(&p, id);
            let v = serde_json::to_value(s.view()).unwrap();
            assert_eq!(v["prediction"]["graded"], true);
            assert!(v["prediction"]["target"].is_null());
            // Fix any prediction, test it (declared), read what was observed.
            submit(&mut s, "p", Answer::Key { key: "same".into() }).unwrap();
            assert_eq!(s.observe(ev("o"), None, UtcMillis(20)), Ok(true));
            let v = serde_json::to_value(s.view()).unwrap();
            v["prediction"]["truth"]["key"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(
        truths.len(),
        3,
        "higher, lower and the same height each occur once"
    );
    assert_eq!(titles[9].1, StepKind::Check);
    assert_eq!(titles.last().unwrap().0, "wave-trace");
    assert_eq!(l.current, Some(0));
    // The six checks of the basics are beside the course, not in it.
    assert_eq!(l.basics.len(), 6);
    assert!(l.suggested.is_empty());
    assert!(l.steps.iter().all(|s| s.state == StepState::Todo));
    // The independent step names a real instance of the primary form.
    let first = l.steps[5].task.clone().unwrap();
    let inst = p.resolve(&first).unwrap().instance().unwrap();
    assert!(inst.primary);

    // Skipping is passing over: the course moves on, and nothing is claimed.
    let h = vec![done("explore-circle", Outcome::Skipped)];
    let l = lesson(&p, &h, &params);
    assert_eq!(l.steps[0].state, StepState::Skipped);
    assert_eq!(l.current, Some(1));

    // A prediction that went wrong on the main skill: the basics it builds on are
    // worth a look, the others are not.
    let h = vec![
        done("explore-circle", Outcome::IndependentlySolved),
        done("predict-125", Outcome::IndependentlySolved),
        done("predict-210", Outcome::NotSolved),
    ];
    let l = lesson(&p, &h, &params);
    assert_eq!(l.current, Some(3));
    let suggested: Vec<&str> = l
        .suggested
        .iter()
        .map(|&i| l.basics[i].task.as_ref().unwrap().as_str())
        .collect();
    assert_eq!(suggested.len(), 5, "{suggested:?}");
    assert!(!suggested.contains(&"probe-exact-30"));
    // One of them done: it is not suggested again.
    let mut h2 = h.clone();
    h2.insert(0, done("probe-locate-210", Outcome::IndependentlySolved));
    assert_eq!(lesson(&p, &h2, &params).suggested.len(), 4);

    // An open task is continued, not replaced.
    let mut h = h;
    h.push(done("worked-three", Outcome::IndependentlySolved));
    h.push(record("faded-three", Phase::Open, None));
    let l = lesson(&p, &h, &params);
    assert_eq!(l.current, Some(4));
    assert_eq!(l.steps[4].state, StepState::Open);

    // Independent work: an open instance is continued; a finished one is followed by
    // a fresh one with another structure, and the course goes on.
    h.pop();
    h.push(done("faded-three", Outcome::SolvedWithHelp));
    h.push(record(first.as_str(), Phase::BeforeCommit, None));
    let l = lesson(&p, &h, &params);
    assert_eq!(l.current, Some(5));
    assert_eq!(l.steps[5].task, Some(first.clone()));
    h.pop();
    h.push(done(first.as_str(), Outcome::SolutionViewed));
    let l = lesson(&p, &h, &params);
    assert_eq!(l.steps[5].state, StepState::Done);
    assert_eq!(l.current, Some(6));
    let second = l.steps[5].task.clone().unwrap();
    assert_ne!(second, first);
    let key = |t: &TaskId| {
        p.resolve(t)
            .unwrap()
            .instance()
            .unwrap()
            .variant_key
            .clone()
    };
    assert_ne!(key(&second), key(&first));
    // The same history gives the same course: nothing here is random.
    assert_eq!(lesson(&p, &h, &params), l);
}

#[test]
fn a_pack_of_another_shape_has_a_course_too() {
    let text = include_str!("../../../packs/fixtures/v3/synthetic.json");
    let p = Pack::parse_with(text, &CheckOptions::AUTHORED)
        .unwrap_or_else(|e| panic!("{:?}", e.problems()));
    let l = lesson(&p, &[], &Params::PILOT);
    let lesson_tasks = p
        .tasks()
        .iter()
        .filter(|t| t.meta.role == Role::Lesson)
        .count();
    let slot = usize::from(p.families().iter().any(|f| f.primary));
    assert_eq!(l.steps.len() + l.basics.len(), lesson_tasks + slot);
    assert_eq!(l.current, Some(0));
    // Its predictions follow the same rule as any other: one answer.
    if let Some(t) = p
        .tasks()
        .iter()
        .find(|t| t.meta.interaction == Interaction::Predict)
    {
        let s = Session::begin(SessionId::new("s").unwrap(), &p, &t.id, Mode::Guided, 1).unwrap();
        assert!(s.view().prediction.is_some());
    }
}

// ---------------------------------------------------------------- the solution on the model

#[test]
fn the_solution_of_the_primary_form_explains_every_item_on_the_model() {
    let p = draft();
    for t in p.instances_of("signed-height.order") {
        let l = &t.meta.ladder;
        assert!(l.each.is_none(), "an instance holds rendered steps only");
        assert_eq!(l.steps.len(), 7, "{}", t.id);
        assert_eq!(l.step_show.len(), 7, "{}", t.id);
        let angles = match &t.instance().unwrap().params["angles"] {
            atlas_core::pack::family::ParamValue::List(xs) => xs.clone(),
            _ => unreachable!(),
        };
        for (i, a) in angles.iter().enumerate() {
            let text = &l.steps[i];
            let r = a.rem_euclid(180);
            let reference = r.min(180 - r);
            assert!(
                text.starts_with(&format!("sin {a}°: {a}° is between")),
                "{text}"
            );
            assert!(
                text.contains(&format!("It is {reference}° from the nearest end")),
                "{text}"
            );
            let upper = *a < 180;
            assert_eq!(text.contains("upper half"), upper, "{text}");
            assert_eq!(text.contains("lower half"), !upper, "{text}");
            assert_eq!(l.step_show[i], vec![circle(*a as i32)], "{}", t.id);
        }
    }
    // Through a session: the confirmed solution marks the item of each step.
    let t = p.instances_of("signed-height.order").next().unwrap();
    let mut s = begin(&p, t.id.as_str());
    let mut n = 0;
    while s.hint(ev(&format!("h{n}")), UtcMillis(1), false).is_ok() {
        n += 1;
    }
    assert_eq!(n, 3);
    // The example is drawn on the model once it was shown, not before.
    let b = board(
        &s,
        None,
        Some(Show::Help {
            index: 2,
            step: None,
        }),
    );
    assert_eq!(b["marks"].as_array().unwrap().len(), 3);
    assert!(
        board(
            &s,
            None,
            Some(Show::Help {
                index: 3,
                step: Some(0)
            })
        )
        .get("marks")
        .is_none()
    );
    s.offer_solution(false).unwrap();
    s.confirm_solution(ev("sol"), UtcMillis(2), false).unwrap();
    let b = board(
        &s,
        None,
        Some(Show::Help {
            index: 3,
            step: Some(0),
        }),
    );
    assert_eq!(b["marks"][0]["role"], "step");
    assert!(b["marks"][0]["value"].is_number());
    assert_eq!(s.outcome(), Some(Outcome::SolutionViewed));
}

/// The memory a session of a store without a counted miss writes now.
fn session_review(
    scheduler: &dyn atlas_core::review::ReviewScheduler,
    session: &Session,
    previous: Option<&atlas_core::review::ReviewState>,
) -> Option<atlas_core::review::ReviewState> {
    atlas_core::memory::session_move(scheduler, session, previous, false).map(|m| m.state)
}
