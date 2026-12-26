//! Grading by the first submission (docs/proposals/atlas-tutor, package WP-01; decision
//! D-75). For an answer picked from a finite set (a choice, true or false, a multi-select,
//! an order) only the first submission on a task is graded: a correction after a wrong
//! pick is kept as learning and is not an independent success. Open answers (a number, an
//! expression, a scene state) keep "after retries". The numeric extensions (a sign flip, a
//! cap on the number of submissions) are not approved (D-88 a) and are pinned here as NOT
//! in force.

use atlas_core::answer::{Answer, ChoiceOption, Expected};
use atlas_core::history::task_evidence;
use atlas_core::map::{MapCategory, TaskEvidence, knowledge_map};
use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::review::{Grade, ReviewOutcome, ReviewScheduler};
use atlas_core::schedule::Fsrs;
use atlas_core::session::{Evidence, Session, Trial, classify};
use atlas_core::withdrawn::Withdrawn;
use serde_json::json;

const SINE: &str = include_str!("../../../packs/sine.json");
const SEARCH: &str = include_str!("../../../packs/binary-search.json");

fn begin(pack: &str, task: &str, mode: Mode) -> Session {
    Session::begin(
        SessionId::new(format!("s-{task}")).expect("id"),
        &Pack::parse(pack).expect("valid pack"),
        &TaskId::new(task).expect("id"),
        mode,
        1,
    )
    .expect("session")
}

fn answer(v: serde_json::Value) -> Answer {
    serde_json::from_value(v).expect("answer")
}

/// Submits `answers` one after another (events `e1`, `e2`, ...) and returns whether each
/// was correct.
fn submit_all(s: &mut Session, answers: &[serde_json::Value]) -> Vec<bool> {
    answers
        .iter()
        .enumerate()
        .map(|(i, a)| {
            s.submit(
                ClientEventId::new(format!("e{}", i + 1)).expect("id"),
                answer(a.clone()),
                AttemptId::new(format!("a{}", i + 1)).expect("id"),
                UtcMillis(10 * (i as i64 + 1)),
            )
            .expect("graded")
            .receipt
            .correct
            .expect("guided shows correctness")
        })
        .collect()
}

fn choice(k: &str) -> serde_json::Value {
    json!({"kind": "choice", "key": k})
}

fn number(v: f64) -> serde_json::Value {
    json!({"kind": "numeric", "value": v})
}

/// The order key of the sequence task `one-step`, from the pack itself.
fn one_step_order() -> Vec<String> {
    let pack: serde_json::Value = serde_json::from_str(SEARCH).expect("json");
    let task = pack["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .find(|t| t["id"] == "one-step")
        .expect("task");
    task["answer"]["order"]
        .as_array()
        .expect("order")
        .iter()
        .map(|k| k.as_str().expect("key").to_owned())
        .collect()
}

/// T08, the approved part: the table of inputs and categories.
#[test]
fn t08_category_table() {
    struct Row {
        name: &'static str,
        pack: &'static str,
        task: &'static str,
        answers: Vec<serde_json::Value>,
        evidence: Evidence,
        grade: Option<Grade>,
    }
    let order = one_step_order();
    let mut swapped = order.clone();
    swapped.swap(0, 1);
    let rows = vec![
        Row {
            name: "no submission",
            pack: SINE,
            task: "sign-210",
            answers: vec![],
            evidence: Evidence::Unknown,
            grade: None,
        },
        Row {
            name: "choice, right on the first submission",
            pack: SINE,
            task: "sign-210",
            answers: vec![choice("neg")],
            evidence: Evidence::FirstTry,
            grade: Some(Grade::WeakFirstTry),
        },
        Row {
            name: "choice, right on the second submission",
            pack: SINE,
            task: "sign-210",
            answers: vec![choice("pos"), choice("neg")],
            evidence: Evidence::Eliminated,
            grade: Some(Grade::NotYet),
        },
        Row {
            name: "choice, right on the third submission",
            pack: SINE,
            task: "sign-210",
            answers: vec![choice("pos"), choice("zero"), choice("neg")],
            evidence: Evidence::Eliminated,
            grade: Some(Grade::NotYet),
        },
        Row {
            name: "choice, wrong only",
            pack: SINE,
            task: "sign-210",
            answers: vec![choice("pos")],
            evidence: Evidence::NotYet,
            grade: Some(Grade::NotYet),
        },
        Row {
            name: "true or false, right on the first submission",
            pack: SINE,
            task: "full-turn",
            answers: vec![json!({"kind": "boolean", "value": true})],
            evidence: Evidence::FirstTry,
            grade: Some(Grade::WeakFirstTry),
        },
        Row {
            name: "true or false, right on the second submission",
            pack: SINE,
            task: "full-turn",
            answers: vec![
                json!({"kind": "boolean", "value": false}),
                json!({"kind": "boolean", "value": true}),
            ],
            evidence: Evidence::Eliminated,
            grade: Some(Grade::NotYet),
        },
        Row {
            name: "multi-select, right on the first submission",
            pack: SINE,
            task: "same-sine",
            answers: vec![json!({"kind": "multi_select", "keys": ["a150", "a390"]})],
            evidence: Evidence::FirstTry,
            grade: Some(Grade::WeakFirstTry),
        },
        Row {
            name: "multi-select, right on the second submission",
            pack: SINE,
            task: "same-sine",
            answers: vec![
                json!({"kind": "multi_select", "keys": ["a150", "a330"]}),
                json!({"kind": "multi_select", "keys": ["a150", "a390"]}),
            ],
            evidence: Evidence::Eliminated,
            grade: Some(Grade::NotYet),
        },
        Row {
            name: "order, right on the first submission",
            pack: SEARCH,
            task: "one-step",
            answers: vec![json!({"kind": "sequence", "keys": order})],
            evidence: Evidence::FirstTry,
            grade: Some(Grade::WeakFirstTry),
        },
        Row {
            name: "order, right on the second submission",
            pack: SEARCH,
            task: "one-step",
            answers: vec![
                json!({"kind": "sequence", "keys": swapped}),
                json!({"kind": "sequence", "keys": order}),
            ],
            evidence: Evidence::Eliminated,
            grade: Some(Grade::NotYet),
        },
        Row {
            name: "number, right on the first submission",
            pack: SINE,
            task: "sine-210",
            answers: vec![number(-0.5)],
            evidence: Evidence::FirstTry,
            grade: Some(Grade::FirstTry),
        },
        Row {
            name: "number, right on the second submission",
            pack: SINE,
            task: "sine-210",
            answers: vec![number(0.87), number(-0.5)],
            evidence: Evidence::AfterRetries,
            grade: Some(Grade::AfterRetries),
        },
        Row {
            name: "scene state, right on the second submission",
            pack: SINE,
            task: "highest-point",
            answers: vec![
                json!({"kind": "unit_circle", "values": [360]}),
                json!({"kind": "unit_circle", "values": [90]}),
            ],
            evidence: Evidence::AfterRetries,
            grade: Some(Grade::AfterRetries),
        },
    ];
    for r in rows {
        let mut s = begin(r.pack, r.task, Mode::Guided);
        let verdicts = submit_all(&mut s, &r.answers);
        assert_eq!(
            verdicts.last().copied().unwrap_or(false),
            !matches!(r.evidence, Evidence::Unknown | Evidence::NotYet),
            "{}: the last answer",
            r.name
        );
        assert_eq!(s.evidence(), r.evidence, "{}", r.name);
        assert_eq!(Grade::from_session(&s), r.grade, "{}", r.name);
        let independent = r.grade.is_some_and(Grade::is_independent_success);
        assert_eq!(
            independent,
            matches!(r.grade, Some(Grade::FirstTry | Grade::AfterRetries)),
            "{}",
            r.name
        );
    }
}

/// D-88 (a): the numeric extensions are NOT in force. A sign flip after a wrong number
/// and a right number on the fifth submission stay "after retries" (E-10 and E-07 are
/// deferred; when the owner approves them, this test changes).
#[test]
fn open_answers_keep_after_retries_without_unapproved_limits() {
    let mut flip = begin(SINE, "sine-210", Mode::Guided);
    submit_all(&mut flip, &[number(0.5), number(-0.5)]);
    assert_eq!(flip.evidence(), Evidence::AfterRetries);
    assert_eq!(Grade::from_session(&flip), Some(Grade::AfterRetries));

    let mut fifth = begin(SINE, "sine-210", Mode::Guided);
    submit_all(
        &mut fifth,
        &[
            number(0.1),
            number(0.2),
            number(0.3),
            number(0.4),
            number(-0.5),
        ],
    );
    assert_eq!(fifth.attempts().len(), 5);
    assert_eq!(Grade::from_session(&fifth), Some(Grade::AfterRetries));
    let state = session_review(&Fsrs::default(), &fifth, None).expect("a card");
    assert_eq!(state.last_grade, Some(Grade::AfterRetries));
    assert!(state.first_success_utc.is_some());
}

/// Help comes first: a finite answer corrected after a hint is "assisted", the same as
/// before; help is never reported for a plain correction.
#[test]
fn help_before_the_right_pick_is_assisted_not_eliminated() {
    let mut s = begin(SINE, "sign-210", Mode::Guided);
    submit_all(&mut s, &[choice("pos")]);
    s.hint(ClientEventId::new("h1").expect("id"), UtcMillis(15), false)
        .expect("granted");
    s.submit(
        ClientEventId::new("e2").expect("id"),
        answer(choice("neg")),
        AttemptId::new("a2").expect("id"),
        UtcMillis(20),
    )
    .expect("graded");
    assert_eq!(s.evidence(), Evidence::Assisted);
    assert_eq!(Grade::from_session(&s), Some(Grade::Assisted));
}

/// D-71: a repeated delivery of a submission is not a second submission.
#[test]
fn a_repeated_delivery_is_not_a_second_submission() {
    // The right first pick, delivered twice: still a first try.
    let mut s = begin(SINE, "sign-210", Mode::Guided);
    for _ in 0..2 {
        s.submit(
            ClientEventId::new("e1").expect("id"),
            answer(choice("neg")),
            AttemptId::new("a1").expect("id"),
            UtcMillis(10),
        )
        .expect("graded");
    }
    assert_eq!(s.attempts().len(), 1);
    assert_eq!(Grade::from_session(&s), Some(Grade::WeakFirstTry));

    // A wrong first pick delivered twice, then the right one, delivered twice: one wrong
    // submission and one correction, whatever the number of deliveries.
    let mut s = begin(SINE, "sign-210", Mode::Guided);
    for (event, attempt, key, at) in [
        ("e1", "a1", "pos", 10),
        ("e1", "a1", "pos", 11),
        ("e2", "a2", "neg", 20),
        ("e2", "a2", "neg", 21),
        ("e1", "a1", "pos", 22),
    ] {
        s.submit(
            ClientEventId::new(event).expect("id"),
            answer(choice(key)),
            AttemptId::new(attempt).expect("id"),
            UtcMillis(at),
        )
        .expect("graded or replayed");
    }
    assert_eq!(s.attempts().len(), 2);
    assert_eq!(s.evidence(), Evidence::Eliminated);
    assert_eq!(session_review(&Fsrs::default(), &s, None), None);
}

/// A session restored from its snapshot is graded the same, at every point of the trace.
#[test]
fn a_restored_session_is_graded_the_same() {
    let traces: Vec<(&str, &str, Vec<serde_json::Value>)> = vec![
        (SINE, "sign-210", vec![choice("pos"), choice("neg")]),
        (SINE, "sign-210", vec![choice("neg")]),
        (SINE, "sine-210", vec![number(0.5), number(-0.5)]),
        (
            SINE,
            "full-turn",
            vec![
                json!({"kind": "boolean", "value": false}),
                json!({"kind": "boolean", "value": true}),
            ],
        ),
    ];
    for (pack, task, answers) in traces {
        let mut s = begin(pack, task, Mode::Guided);
        for i in 0..=answers.len() {
            let text = serde_json::to_string(&s).expect("snapshot");
            let back: Session = serde_json::from_str(&text).expect("restored");
            assert_eq!(back.evidence(), s.evidence(), "{task} after {i}");
            assert_eq!(Grade::from_session(&back), Grade::from_session(&s));
            assert_eq!(
                session_review(&Fsrs::default(), &back, None),
                session_review(&Fsrs::default(), &s, None)
            );
            if let Some(a) = answers.get(i) {
                s.submit(
                    ClientEventId::new(format!("e{i}")).expect("id"),
                    answer(a.clone()),
                    AttemptId::new(format!("a{i}")).expect("id"),
                    UtcMillis(10 * (i as i64 + 1)),
                )
                .expect("graded");
            }
        }
    }
}

/// Every sequence of up to six submissions, each right or wrong, helped or not, for a
/// finite and for an open answer.
fn all_traces() -> Vec<(bool, Vec<Trial>)> {
    let mut out = Vec::new();
    for finite in [false, true] {
        for len in 0..=6u32 {
            for bits in 0..(1u32 << (2 * len)) {
                let trials = (0..len)
                    .map(|i| Trial {
                        correct: bits >> (2 * i) & 1 == 1,
                        helped: bits >> (2 * i + 1) & 1 == 1,
                    })
                    .collect();
                out.push((finite, trials));
            }
        }
    }
    out
}

/// Properties of the classification, checked on every trace up to six submissions.
#[test]
fn classification_properties_hold_on_every_short_trace() {
    let traces = all_traces();
    assert_eq!(traces.len(), 2 * (1 + 4 + 16 + 64 + 256 + 1024 + 4096));
    for (finite, trials) in &traces {
        let e = classify(*finite, trials.iter().copied());
        let grade = Grade::of(e, *finite);
        let first_right = trials.iter().position(|t| t.correct);

        // 1. No submission, no category; any submission, a category.
        assert_eq!(e == Evidence::Unknown, trials.is_empty());
        assert_eq!(grade.is_none(), trials.is_empty());
        // 2. Unsolved is "not yet" and nothing else.
        assert_eq!(
            e == Evidence::NotYet,
            !trials.is_empty() && first_right.is_none()
        );
        // 3. Help shown before the solving submission is "assisted", always.
        if let Some(i) = first_right {
            assert_eq!(e == Evidence::Assisted, trials[i].helped);
        }
        // 4. The rule of WP-01: a finite answer is an independent or weak success only
        //    when its very first submission is right.
        if *finite {
            let credited = matches!(
                grade,
                Some(
                    Grade::WeakFirstTry
                        | Grade::AfterRetries
                        | Grade::FirstTry
                        | Grade::DelayedTransfer
                )
            );
            assert_eq!(
                credited,
                trials.first().is_some_and(|t| t.correct && !t.helped)
            );
            assert!(!grade.is_some_and(Grade::is_independent_success));
            assert_ne!(e, Evidence::AfterRetries);
        }
        // 5. An open answer is graded exactly as before WP-01.
        if !*finite {
            let before = match first_right {
                None if trials.is_empty() => Evidence::Unknown,
                None => Evidence::NotYet,
                Some(i) if trials[i].helped => Evidence::Assisted,
                Some(0) => Evidence::FirstTry,
                Some(_) => Evidence::AfterRetries,
            };
            assert_eq!(e, before);
            assert_ne!(e, Evidence::Eliminated);
        }
        // 6. "Eliminated" means exactly: finite, solved without help, first one wrong.
        assert_eq!(
            e == Evidence::Eliminated,
            *finite && first_right.is_some_and(|i| i > 0 && !trials[i].helped)
        );
        // 7. Nothing after the solving submission changes the result.
        if let Some(i) = first_right {
            assert_eq!(classify(*finite, trials[..=i].iter().copied()), e);
        }
        // 8. The rating never rewards more submissions: prepending a wrong submission
        //    never raises the grade.
        if trials.len() < 6 {
            let mut longer = vec![Trial {
                correct: false,
                helped: false,
            }];
            longer.extend(trials.iter().copied());
            let g2 = Grade::of(classify(*finite, longer), *finite);
            if let (Some(g1), Some(g2)) = (grade, g2) {
                assert!(g2 <= g1);
                assert!(g2.outcome().rating() <= g1.outcome().rating());
            }
        }
        // 9. The schedule: "eliminated" is rated like any miss.
        if e == Evidence::Eliminated {
            assert_eq!(grade.map(Grade::outcome), Some(ReviewOutcome::Again));
        }
    }
}

/// All orders of `n` keys `k0..`, in lexicographic order.
fn permutations(n: usize) -> Vec<Vec<String>> {
    fn go(rest: &mut Vec<usize>, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if rest.is_empty() {
            out.push(cur.clone());
            return;
        }
        for i in 0..rest.len() {
            let x = rest.remove(i);
            cur.push(x);
            go(rest, cur, out);
            cur.pop();
            rest.insert(i, x);
        }
    }
    let mut out = Vec::new();
    go(&mut (0..n).collect(), &mut Vec::new(), &mut out);
    out.into_iter()
        .map(|p| p.into_iter().map(|i| format!("k{i}")).collect())
        .collect()
}

/// E-19: exact enumeration for an order of 4 and of 5 items. A learner who submits a
/// fixed sequence of candidates hits the key with the first submission for exactly one
/// key in 24 (or 120); a later right submission is credited for no key at all. Before
/// WP-01 two candidates were credited for 2 keys in 24.
#[test]
fn e19_second_submission_of_an_order_is_never_credited() {
    for (n, count) in [(4usize, 24usize), (5, 120)] {
        let keys = permutations(n);
        assert_eq!(keys.len(), count);
        let items: Vec<ChoiceOption> = (0..n)
            .map(|i| ChoiceOption {
                key: format!("k{i}"),
                text: format!("Item {i}"),
            })
            .collect();
        // The learner's fixed candidates: the first three orders of the list.
        let candidates = &keys[..3];
        let mut first = 0usize;
        let mut credited_later = 0usize;
        let mut solved_later = 0usize;
        for key in &keys {
            let expected = Expected::Sequence {
                items: items.clone(),
                order: key.clone(),
            };
            assert_eq!(expected.guess_space(), Some(count as u64));
            let trials: Vec<Trial> = candidates
                .iter()
                .map(|c| Trial {
                    correct: expected
                        .check(&Answer::Sequence { keys: c.clone() })
                        .expect("valid")
                        .correct,
                    helped: false,
                })
                .collect();
            let e = classify(true, trials.iter().copied());
            let grade = Grade::of(e, true);
            match trials.iter().position(|t| t.correct) {
                Some(0) => {
                    first += 1;
                    assert_eq!(grade, Some(Grade::WeakFirstTry));
                }
                Some(_) => {
                    solved_later += 1;
                    assert_eq!(e, Evidence::Eliminated);
                    if grade != Some(Grade::NotYet) {
                        credited_later += 1;
                    }
                }
                None => assert_eq!(grade, Some(Grade::NotYet)),
            }
        }
        assert_eq!(first, 1, "one key in {count} by the first submission");
        assert_eq!(solved_later, 2, "two more keys are reached by correcting");
        assert_eq!(credited_later, 0, "and none of them is credited");
    }
}

/// The guess space of every answer kind (EVD-4, the approved part).
#[test]
fn guess_space_of_every_answer_kind() {
    let opts = |n: usize| -> Vec<ChoiceOption> {
        (0..n)
            .map(|i| ChoiceOption {
                key: format!("k{i}"),
                text: format!("Item {i}"),
            })
            .collect()
    };
    assert_eq!(
        Expected::Choice {
            correct: 0,
            options: 4
        }
        .guess_space(),
        Some(4)
    );
    assert_eq!(
        Expected::KeyedChoice {
            options: opts(3),
            correct: "k0".into()
        }
        .guess_space(),
        Some(3)
    );
    assert_eq!(Expected::Boolean { value: true }.guess_space(), Some(2));
    assert_eq!(
        Expected::MultiSelect {
            options: opts(4),
            correct: vec!["k0".into()]
        }
        .guess_space(),
        Some(16)
    );
    for (n, perms) in [(2usize, 2u64), (3, 6), (4, 24), (5, 120), (6, 720)] {
        let order: Vec<String> = (0..n).map(|i| format!("k{i}")).collect();
        assert_eq!(
            Expected::Sequence {
                items: opts(n),
                order
            }
            .guess_space(),
            Some(perms)
        );
    }
    // Open answers have no enumerable space. The kinds are listed here by hand, apart from
    // the code: every task of the two packs must fall on the right side.
    assert_eq!(Expected::Integer { value: 3 }.guess_space(), None);
    let finite_kinds = ["choice", "boolean", "multi_select", "sequence"];
    let open_kinds = ["scene", "numeric", "integer", "expression"];
    for text in [SINE, SEARCH] {
        let pack = Pack::parse(text).expect("valid pack");
        let raw: serde_json::Value = serde_json::from_str(text).expect("json");
        let tasks = raw["tasks"].as_array().expect("tasks");
        assert_eq!(tasks.len(), pack.tasks().len());
        for (t, r) in pack.tasks().iter().zip(tasks) {
            let kind = r["answer"]["kind"].as_str().expect("kind");
            assert!(
                finite_kinds.contains(&kind) != open_kinds.contains(&kind),
                "unlisted answer kind {kind}"
            );
            assert_eq!(
                t.answer.guess_space().is_some(),
                finite_kinds.contains(&kind),
                "{}",
                t.id.as_str()
            );
        }
    }
}

/// E-01 as D-113 changed it: the wrong pick itself creates the card (or is one lapse of an
/// existing one), the correction after it writes nothing, and no clock starts. A session
/// whose wrong pick never moved the memory (it is older than D-113) keeps the old rule: a
/// corrected pick creates no card, and an existing card takes it as a miss. The streak of first picks and the rule "no card before the first independent success" for
/// every other category belong to WP-09b.
#[test]
fn e01_a_wrong_pick_creates_the_card_and_the_correction_starts_no_clock() {
    let fsrs = Fsrs::default();
    let mut open = begin(SINE, "sign-210", Mode::Guided);
    submit_all(&mut open, &[choice("pos")]);
    // The task goes on, and the miss is in the memory already.
    let missed = session_review(&fsrs, &open, None).expect("a card");
    assert_eq!((missed.last_grade, missed.lapses), (Some(Grade::NotYet), 1));
    assert_eq!(missed.first_success_utc, None);
    let mut s = begin(SINE, "sign-210", Mode::Guided);
    submit_all(&mut s, &[choice("pos"), choice("neg")]);
    assert!(s.is_solved());
    let counted = atlas_core::memory::session_move(&fsrs, &s, Some(&missed), true);
    assert_eq!(counted, None);
    assert_eq!(session_review(&fsrs, &s, None), None);

    // An existing card: a miss, and its first success is left as it was.
    for first_success in [None, Some(UtcMillis(5))] {
        let mut card = fsrs.review(None, Grade::WeakFirstTry, UtcMillis(1));
        card.first_success_utc = first_success;
        let next = session_review(&fsrs, &s, Some(&card)).expect("the card moves");
        assert_eq!(next.last_grade, Some(Grade::NotYet));
        assert_eq!(next.lapses, card.lapses + 1);
        assert_eq!(next.first_success_utc, first_success);
    }

    // A fresh task answered right at once is weak evidence: a card, but no clock.
    let mut fresh = begin(SINE, "sign-210", Mode::Guided);
    submit_all(&mut fresh, &[choice("neg")]);
    let card = session_review(&fsrs, &fresh, None).expect("a card");
    assert_eq!(card.last_grade, Some(Grade::WeakFirstTry));
    assert_eq!(card.first_success_utc, None);
}

/// History and the knowledge map: a corrected pick is on record as "not yet" with the
/// correction marked, it meets no prerequisite, and a later first-try success replaces it.
#[test]
fn history_and_map_show_a_correction_without_crediting_it() {
    let pack = Pack::parse(SINE).expect("valid pack");
    let mut cycled = begin(SINE, "sign-210", Mode::Guided);
    submit_all(&mut cycled, &[choice("pos"), choice("neg")]);
    let evidence = task_evidence(
        &pack,
        std::slice::from_ref(&cycled),
        &[],
        &[],
        &Withdrawn::default(),
    );
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].grade, Grade::NotYet);
    assert!(evidence[0].corrected);
    let map = knowledge_map(&pack, &evidence);
    let node = map
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "sign-210")
        .expect("node");
    assert_eq!(node.category, MapCategory::NotYet);
    assert!(node.corrected);
    assert!(!node.weak);
    assert!(
        map.links
            .iter()
            .filter(|l| l.from.as_str() == "sign-210")
            .all(|l| !l.met)
    );

    // An unsolved task is "not yet" without the mark.
    let mut unsolved = begin(SINE, "sign-210", Mode::Guided);
    submit_all(&mut unsolved, &[choice("pos")]);
    let e = task_evidence(
        &pack,
        std::slice::from_ref(&unsolved),
        &[],
        &[],
        &Withdrawn::default(),
    );
    assert!(!e[0].corrected);
    assert!(!knowledge_map(&pack, &e).nodes.iter().any(|n| n.corrected));

    // A later right first pick is the better evidence; the mark goes.
    let mut fresh = Session::begin(
        SessionId::new("s-fresh").expect("id"),
        &pack,
        &TaskId::new("sign-210").expect("id"),
        Mode::Guided,
        2,
    )
    .expect("session");
    submit_all(&mut fresh, &[choice("neg")]);
    let both = task_evidence(&pack, &[cycled, fresh], &[], &[], &Withdrawn::default());
    let map = knowledge_map(&pack, &both);
    let node = map
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "sign-210")
        .expect("node");
    assert_eq!(node.category, MapCategory::FirstTry);
    assert!(node.weak);
    assert!(!node.corrected);
}

/// The map ranks by grade: a first try by picking never outranks a produced answer that
/// needed retries (an independent success).
#[test]
fn map_never_ranks_a_picked_first_try_above_a_produced_answer() {
    let pack = Pack::parse(SINE).expect("valid pack");
    let task = TaskId::new("sine-210").expect("id");
    let ev = |grade, at| TaskEvidence {
        task: task.clone(),
        grade,
        at: UtcMillis(at),
        corrected: false,
    };
    for evidence in [
        vec![ev(Grade::WeakFirstTry, 1), ev(Grade::AfterRetries, 2)],
        vec![ev(Grade::AfterRetries, 1), ev(Grade::WeakFirstTry, 2)],
    ] {
        let map = knowledge_map(&pack, &evidence);
        let node = map.nodes.iter().find(|n| n.id == task).expect("node");
        assert_eq!(node.category, MapCategory::AfterRetries);
        assert!(!node.weak);
    }
    // Old task evidence without the new field still reads.
    let old: TaskEvidence =
        serde_json::from_value(json!({"task": "sine-210", "grade": "after_retries", "at": 1}))
            .expect("old shape");
    assert!(!old.corrected);
}

/// The memory a session of a store without a counted miss writes now.
fn session_review(
    scheduler: &dyn atlas_core::review::ReviewScheduler,
    session: &Session,
    previous: Option<&atlas_core::review::ReviewState>,
) -> Option<atlas_core::review::ReviewState> {
    atlas_core::memory::session_move(scheduler, session, previous, false).map(|m| m.state)
}
