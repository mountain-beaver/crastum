//! Property tests for invariants: validation never panics on arbitrary input, valid data
//! round-trips, numeric bounds decide acceptance, sessions are deterministic and
//! idempotent, item orders are seeded permutations and budgets always add up.

use atlas_core::answer::{Answer, Expected, InputSpec};
use atlas_core::assessment::{AssessmentKind, AssessmentRun, Item};
use atlas_core::model::{AttemptId, ClientEventId, Mode, RunId, SessionId, TaskId, UtcMillis};
use atlas_core::pack::{CheckOptions, Pack, PackError};
use atlas_core::pedagogy::ladder::HintLevel;
use atlas_core::plan::{RESERVE_PERCENT, StudyConstraints, budget};
use atlas_core::port::{decode_request, decode_response, encode};
use atlas_core::scene::{SceneKind, SceneState};
use atlas_core::session::{Session, SessionError};
use proptest::prelude::*;
use serde_json::{Map, Value, json};

const FIXTURE: &str = include_str!("../../../reference/contracts/parabola.json");

/// Every built-in lesson, and the two of schema 3 with predictions.
const PACKS: [&str; 9] = [
    include_str!("../../../packs/sine.json"),
    include_str!("../../../packs/parabola.json"),
    include_str!("../../../packs/slope.json"),
    include_str!("../../../packs/harmonic.json"),
    include_str!("../../../packs/ohm.json"),
    include_str!("../../../packs/binary-search.json"),
    include_str!("../../../packs/powers-of-two.json"),
    include_str!("../../../packs/fixtures/sine-v3-draft.json"),
    include_str!("../../../packs/fixtures/v3/synthetic.json"),
];

fn lesson(i: usize) -> Pack {
    Pack::parse_with(PACKS[i], &CheckOptions::AUTHORED).expect("valid pack")
}

#[test]
fn the_lessons_of_the_hint_property_hold_predictions() {
    let predictions = |i| {
        let pack = lesson(i);
        let begin = |t: &atlas_core::pack::Task| {
            Session::begin(
                SessionId::new("s").expect("id"),
                &pack,
                &t.id,
                Mode::Guided,
                5,
            )
            .expect("session")
        };
        let sessions: Vec<Session> = pack.tasks().iter().map(begin).collect();
        let n = |formative| {
            let hit = |s: &&Session| s.is_prediction() && s.is_formative() == formative;
            sessions.iter().filter(hit).count()
        };
        (n(true), n(false))
    };
    let (formative, graded) = (0..PACKS.len())
        .map(predictions)
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert!(
        formative > 0 && graded > 0,
        "{formative} formative, {graded} graded"
    );
}

/// An answer of the kind a task asks for, usually wrong.
fn some_answer(input: &InputSpec, n: i32) -> Option<Answer> {
    let key = |options: &[atlas_core::answer::ChoiceOption]| {
        options[n.unsigned_abs() as usize % options.len()]
            .key
            .clone()
    };
    Some(match input {
        InputSpec::Scene { scene } => {
            Answer::Scene(SceneState::new(*scene, &vec![n; scene.params().len()]).ok()?)
        }
        InputSpec::ChoiceIndex { options } => Answer::Choice {
            index: n.unsigned_abs() % options,
        },
        InputSpec::Numeric { .. } => Answer::Numeric {
            value: f64::from(n),
        },
        InputSpec::Integer => Answer::Integer { value: n.into() },
        InputSpec::Boolean => Answer::Boolean { value: n % 2 == 0 },
        InputSpec::Choice { options } => Answer::Key { key: key(options) },
        InputSpec::MultiSelect { options } => Answer::MultiSelect {
            keys: vec![key(options)],
        },
        InputSpec::Sequence { items } => Answer::Sequence {
            keys: items.iter().map(|i| i.key.clone()).collect(),
        },
        InputSpec::Expression { .. } => Answer::Expression {
            text: n.to_string(),
        },
        InputSpec::Text { .. } => Answer::Text { text: "a".into() },
        InputSpec::Composite { parts } => Answer::Composite {
            parts: parts
                .iter()
                .map(|p| Some((p.name.clone(), some_answer(&p.input, n)?)))
                .collect::<Option<_>>()?,
        },
    })
}

/// Arbitrary JSON values, up to a few levels deep.
fn arb_json() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(|n| json!(n)),
        any::<f64>()
            .prop_filter("finite", |f| f.is_finite())
            .prop_map(|f| json!(f)),
        ".{0,12}".prop_map(Value::String),
        prop_oneof![
            Just("schema"),
            Just("tasks"),
            Just("vertex_form"),
            Just("shift"),
            Just("v"),
            Just("kind")
        ]
        .prop_map(|s| Value::String(s.to_owned())),
    ];
    leaf.prop_recursive(5, 64, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..8).prop_map(Value::Array),
            prop::collection::vec(
                (
                    prop_oneof![
                        Just("schema".to_owned()),
                        Just("id".to_owned()),
                        Just("rev".to_owned()),
                        Just("scene".to_owned()),
                        Just("tasks".to_owned()),
                        Just("goal".to_owned()),
                        Just("v".to_owned()),
                        Just("kind".to_owned()),
                        "[a-z_]{1,8}",
                    ],
                    inner
                ),
                0..8
            )
            .prop_map(|kv| Value::Object(kv.into_iter().collect::<Map<String, Value>>())),
        ]
    })
}

/// A valid pack: tasks in dependency order with in-domain, distinct start and goal.
fn arb_valid_pack() -> impl Strategy<Value = Value> {
    let task = (
        (-6i32..=6, -3i32..=3, -3i32..=3),
        (prop_oneof![-6i32..=-1, 1i32..=6], -3i32..=3, -3i32..=3),
        prop::collection::vec(any::<prop::sample::Index>(), 0..3),
        "[A-Za-z][A-Za-z ,.]{0,30}",
    );
    (prop::collection::vec(task, 1..12), 1u32..1000, any::<bool>()).prop_map(|(tasks, rev, pretty_ids)| {
        let mut out = Vec::new();
        for (i, (start, goal, reqs, text)) in tasks.into_iter().enumerate() {
            let start = if start == goal { (goal.0, goal.1, if goal.2 == 3 { 2 } else { goal.2 + 1 }) } else { start };
            let mut requires: Vec<String> = Vec::new();
            if i > 0 {
                for r in reqs {
                    let id = format!("t{}", r.index(i));
                    if !requires.contains(&id) {
                        requires.push(id);
                    }
                }
            }
            out.push(json!({
                "id": format!("t{i}"), "requires": requires,
                "start": [start.0, start.1, start.2], "goal": [goal.0, goal.1, goal.2],
                "title": text, "prompt": text, "hint": text,
            }));
        }
        json!({"schema": 1, "id": if pretty_ids { "atlas.generated" } else { "g-1" }, "rev": rev,
               "scene": "vertex_form", "locale": "en", "title": "Generated", "tasks": out})
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    #[test]
    fn pack_validation_never_panics_on_arbitrary_json(v in arb_json()) {
        let _ = Pack::parse(&v.to_string());
        // Also with the reference fixture's fields replaced by arbitrary values.
        if let Value::Object(extra) = v {
            let mut base: Value = serde_json::from_str(FIXTURE).expect("fixture");
            for (k, x) in extra {
                base[k] = x;
            }
            let _ = Pack::parse(&base.to_string());
        }
    }

    #[test]
    fn pack_validation_never_panics_on_arbitrary_text(s in "\\PC{0,200}", raw in prop::collection::vec(any::<u8>(), 0..200)) {
        let _ = Pack::parse(&s);
        let _ = Pack::parse(&String::from_utf8_lossy(&raw));
        let _ = decode_request(&s);
        let _ = decode_response(&s);
    }

    #[test]
    fn wire_decoding_never_panics_on_arbitrary_json(v in arb_json()) {
        let text = v.to_string();
        let _ = decode_request(&text);
        let _ = decode_response(&text);
        let mut versioned = v;
        if let Value::Object(m) = &mut versioned {
            m.insert("v".into(), json!(1));
            let _ = decode_request(&versioned.to_string());
        }
    }

    #[test]
    fn valid_packs_round_trip_with_a_stable_digest(v in arb_valid_pack()) {
        let p = Pack::parse(&v.to_string()).expect("generated pack is valid");
        let canonical = p.canonical_json();
        let q = Pack::parse(&canonical).expect("canonical form is valid");
        prop_assert_eq!(&q, &p);
        prop_assert_eq!(q.digest(), p.digest());
        prop_assert_eq!(q.canonical_json(), canonical);
        let back: Value = serde_json::from_str(&p.canonical_json()).expect("json");
        prop_assert_eq!(back, v);
    }

    #[test]
    fn numeric_bounds_decide_acceptance(a2 in -9i64..=9, h in -5i64..=5, k in -5i64..=5) {
        let mut v: Value = serde_json::from_str(FIXTURE).expect("fixture");
        v["tasks"][3]["goal"] = json!([a2, h, k]);
        let start = [-2i64, -2, 2];
        let in_bounds = (-6..=6).contains(&a2) && (-3..=3).contains(&h) && (-3..=3).contains(&k);
        let valid = in_bounds && a2 != 0 && [a2, h, k] != start;
        match Pack::parse(&v.to_string()) {
            Ok(p) => {
                prop_assert!(valid);
                let g = p.tasks()[3].goal().expect("goal").values();
                prop_assert_eq!([i64::from(g[0]), i64::from(g[1]), i64::from(g[2])], [a2, h, k]);
            }
            Err(PackError::Invalid { issues }) => {
                prop_assert!(!valid);
                prop_assert!(issues.iter().all(|i| i.task == Some(3) && i.field == "goal"), "{:?}", issues);
            }
            Err(other) => prop_assert!(false, "unexpected error {other:?}"),
        }
    }

    #[test]
    fn answers_round_trip(kind in 0usize..7, raw in prop::collection::vec(-6i32..=6, 1..=3), index in any::<u32>(), value in -1e9f64..1e9) {
        let kind = SceneKind::ALL[kind];
        let specs = kind.params();
        let values: Vec<i32> = specs.iter().enumerate()
            .map(|(i, s)| raw.get(i).copied().unwrap_or(0).clamp(s.min, s.max))
            .collect();
        let answers = [
            Answer::Scene(SceneState::new(kind, &values).expect("clamped")),
            Answer::Choice { index },
            Answer::numeric(value).expect("finite"),
        ];
        for a in answers {
            let text = serde_json::to_string(&a).expect("ser");
            let back: Answer = serde_json::from_str(&text).expect("de");
            prop_assert_eq!(&back, &a);
            prop_assert_eq!(back.digest(), a.digest());
        }
    }

    #[test]
    fn sessions_are_deterministic_idempotent_and_exam_safe(
        mode in prop_oneof![Just(Mode::Guided), Just(Mode::Solo), Just(Mode::Review), Just(Mode::Exam)],
        ops in prop::collection::vec((0u8..3, -6i32..=6, -3i32..=3, -3i32..=3, 0u8..6), 0..20),
    ) {
        let pack = Pack::parse(FIXTURE).expect("fixture");
        let task = TaskId::new("steep").expect("id");
        let run = || {
            let mut s = Session::begin(SessionId::new("s").expect("id"), &pack, &task, mode, 5).expect("session");
            let mut log = Vec::new();
            for (n, (op, a2, h, k, event)) in ops.iter().enumerate() {
                let t = UtcMillis(n as i64);
                let answer = Answer::Scene(SceneState::new(SceneKind::VertexForm, &[*a2, *h, *k]).expect("in domain"));
                let r = match op {
                    0 => format!("{:?}", s.hint(ClientEventId::new(format!("h{n}")).expect("id"), t, false)),
                    1 => format!("{:?}", s.submit(ClientEventId::new(format!("e{event}")).expect("id"), answer, AttemptId::new(format!("a{n}")).expect("id"), t)),
                    _ => format!("{:?}", s.save_draft(n as u64, SceneState::new(SceneKind::VertexForm, &[*a2, *h, *k]).expect("in domain"))),
                };
                log.push(r);
            }
            (s, log)
        };
        let (s1, log1) = run();
        let (s2, log2) = run();
        prop_assert_eq!(&log1, &log2);
        prop_assert_eq!(&s1, &s2);
        // Snapshot round trip keeps every invariant.
        let back: Session = serde_json::from_str(&serde_json::to_string(&s1).expect("ser")).expect("restorable");
        prop_assert_eq!(&back, &s1);
        // Invariants of 001.sql / 002.sql and the attempt rules.
        let attempts = s1.attempts();
        if mode != Mode::Guided {
            prop_assert!(s1.hints().is_empty());
            prop_assert!(attempts.iter().all(|a| a.hints == 0));
        }
        if mode == Mode::Exam {
            prop_assert!(attempts.len() <= 1);
        }
        prop_assert!(attempts.iter().filter(|a| a.correct).count() <= 1);
        if let Some(i) = attempts.iter().position(|a| a.correct) {
            prop_assert_eq!(i + 1, attempts.len());
        }
        let mut events: Vec<_> = attempts.iter().map(|a| a.client_event.clone()).collect();
        events.sort();
        events.dedup();
        prop_assert_eq!(events.len(), attempts.len());
        for (i, a) in attempts.iter().enumerate() {
            prop_assert_eq!(a.ordinal as usize, i + 1);
            prop_assert!(a.hints as usize <= s1.hints().len());
        }
    }

    /// The view names a next hint exactly when a request for help is accepted and a level is
    /// left. At the last level the request is accepted too, but answered with "confirm the
    /// solution first".
    #[test]
    fn the_view_offers_a_hint_exactly_when_help_would_be_given(
        mode in prop_oneof![3 => Just(Mode::Guided), 1 => Just(Mode::Solo), 1 => Just(Mode::Review), 1 => Just(Mode::Exam)],
        pack in 0usize..PACKS.len(),
        task in any::<prop::sample::Index>(),
        ops in prop::collection::vec((0u8..6, -6i32..=6), 0..16),
    ) {
        let pack = lesson(pack);
        let task = task.get(pack.tasks());
        let mut s = Session::begin(SessionId::new("s").expect("id"), &pack, &task.id, mode, 5).expect("session");
        // The state before any action counts too (a prediction before its first attempt).
        for (n, (op, value)) in std::iter::once(&(9, 0)).chain(&ops).enumerate() {
            let t = UtcMillis(n as i64);
            let event = ClientEventId::new(format!("e{n}")).expect("id");
            match op {
                0 | 1 => drop(s.hint(event, t, false)),
                2 => drop(s.offer_solution(false)),
                3 => drop(s.confirm_solution(event, t, false)),
                4 | 5 => {
                    let answer = if *op == 4 { some_answer(&s.view().input, *value) } else { Some(task.answer.solution()) };
                    if let Some(answer) = answer {
                        drop(s.submit(event, answer, AttemptId::new(format!("a{n}")).expect("id"), t));
                    }
                }
                _ => {}
            }
            let given = match s.clone().hint(ClientEventId::new("probe").expect("id"), t, false) {
                Ok(help) => Some(help.level),
                Err(SessionError::SolutionNeedsConfirmation) => Some(HintLevel::Solution),
                Err(_) => None,
            };
            prop_assert_eq!(s.view().next_hint, given, "{} {:?} after {}", task.id.as_str(), mode, op);
        }
    }

    #[test]
    fn assessment_order_is_a_seeded_permutation(seed in any::<u64>(), n in 1usize..=50) {
        let items: Vec<Item> = (0..n).map(|i| Item {
            id: TaskId::new(format!("i{i}")).expect("id"),
            prompt: format!("Q{i}"),
            expected: Expected::Numeric { value: i as f64, tolerance: 0.0, rel_tolerance: 0.0, unit: None },
            explanation: String::new(),
            scene: None,
            source: None,
        }).collect();
        let start = || AssessmentRun::start(RunId::new("r").expect("id"), AssessmentKind::QuickCheck, items.clone(), seed, UtcMillis(0)).expect("run");
        let (a, b) = (start(), start());
        prop_assert_eq!(a.order(), b.order());
        let mut ids: Vec<String> = a.order().iter().map(|t| t.as_str().to_owned()).collect();
        ids.sort();
        let mut want: Vec<String> = (0..n).map(|i| format!("i{i}")).collect();
        want.sort();
        prop_assert_eq!(ids, want);
        let back: AssessmentRun = serde_json::from_str(&encode(&a)).expect("restorable");
        prop_assert_eq!(back, a);
    }

    #[test]
    fn budgets_always_add_up(days in 1u8..=7, minutes in 5u16..=240, weeks in 1u8..=12) {
        let b = budget(&StudyConstraints { days_per_week: days, minutes_per_session: minutes, weeks }).expect("valid");
        prop_assert_eq!(b.study_minutes + b.reserve_minutes, b.total_minutes);
        prop_assert_eq!(b.blocks.iter().sum::<u32>(), b.weekly_study_minutes);
        prop_assert_eq!(b.blocks.len(), usize::from(days));
        // The reserve is at least the stated share and less than one extra minute a week above it.
        prop_assert!(b.reserve_minutes * 100 >= b.total_minutes * RESERVE_PERCENT);
        prop_assert!(b.reserve_minutes * 100 < b.total_minutes * RESERVE_PERCENT + 100 * u32::from(weeks));
    }
}
