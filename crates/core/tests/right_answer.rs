//! The right answer of a review receipt: only a graded, wrong try has it, and it is the
//! solution of the version that was shown.

use atlas_core::answer::{Answer, AnswerError, Expected};
use atlas_core::history::{ReviewAnswerRecord, receipt_for};
use atlas_core::model::{TaskId, UtcMillis};
use atlas_core::pack::{CheckOptions, Pack};
use atlas_core::schedule::{
    Fsrs, ReviewError, ReviewKind, ReviewReceipt, review_answer, right_answer,
};
use serde_json::{Value, json};

const NOW: UtcMillis = UtcMillis(1_797_411_600_000);

fn pack(answer: &Value, variants: Value) -> Pack {
    let text = json!({
        "schema": 2, "id": "gen.t", "rev": 1, "locale": "de", "title": "Dativ",
        "goals": ["goal"],
        "tasks": [{"id": "t", "title": "Artikel", "prompt": "Ich helfe ___ Mann.",
                   "hint": "helfen takes the dative.", "answer": answer,
                   "variants": variants},
                  {"id": "goal", "requires": ["t"], "title": "Ziel", "prompt": "2 + 2?", "hint": "Add.",
                   "answer": {"kind": "integer", "value": 4}}]
    });
    Pack::parse_with(&text.to_string(), &CheckOptions::PRACTICE).expect("pack")
}

fn options() -> Value {
    json!([{"key": "a", "text": "der"}, {"key": "b", "text": "dem"},
           {"key": "c", "text": "den"}])
}

fn answered(pack: &Pack, variant: u8, given: &Answer) -> Result<ReviewReceipt, ReviewError> {
    let task = TaskId::new("t").unwrap();
    let kind = ReviewKind::Review;
    review_answer(
        &Fsrs::default(),
        pack,
        &task,
        variant,
        kind,
        given,
        None,
        NOW,
    )
    .map(|(receipt, _)| receipt)
}

fn answer(v: Value) -> Answer {
    serde_json::from_value(v).expect("answer")
}

/// The stored record of a receipt, rebuilt by the core as a replay or a restore does.
fn rebuilt(pack: &Pack, variant: u8, given: &Answer, r: &ReviewReceipt) -> ReviewReceipt {
    receipt_for(
        pack,
        &ReviewAnswerRecord {
            client_event: "r-1".into(),
            pack: ("gen.t".into(), 1),
            task: "t".into(),
            kind: r.kind,
            answer: given.clone(),
            grade: r.grade,
            due_utc: r.due_utc.0,
            submitted_utc: NOW.0,
            variant,
        },
    )
    .expect("receipt")
}

#[test]
fn every_kind_shows_its_right_answer_after_a_miss_and_none_after_a_hit() {
    // The contract, a wrong answer, a right one and what the receipt of the wrong one shows.
    let cases = [
        (
            json!({"kind": "text", "accept": ["dem", "einem"], "say": "the article"}),
            json!({"kind": "text", "text": "das"}),
            json!({"kind": "text", "text": "einem"}),
            json!({"kind": "text", "text": "dem"}),
        ),
        (
            json!({"kind": "numeric", "value": 2.5, "abs_tol": 0.01, "unit": "A"}),
            json!({"kind": "numeric", "value": 4}),
            json!({"kind": "numeric", "value": 2.5}),
            json!({"kind": "numeric", "value": 2.5}),
        ),
        (
            json!({"kind": "integer", "value": 1024}),
            json!({"kind": "integer", "value": 1000}),
            json!({"kind": "integer", "value": 1024}),
            json!({"kind": "integer", "value": 1024}),
        ),
        (
            json!({"kind": "boolean", "value": false}),
            json!({"kind": "boolean", "value": true}),
            json!({"kind": "boolean", "value": false}),
            json!({"kind": "boolean", "value": false}),
        ),
        (
            json!({"kind": "choice", "options": options(), "correct": "b"}),
            json!({"kind": "choice", "key": "a"}),
            json!({"kind": "choice", "key": "b"}),
            json!({"kind": "choice", "key": "b"}),
        ),
        (
            json!({"kind": "multi_select", "options": options(), "correct": ["b", "c"]}),
            json!({"kind": "multi_select", "keys": ["b"]}),
            json!({"kind": "multi_select", "keys": ["c", "b"]}),
            json!({"kind": "multi_select", "keys": ["b", "c"]}),
        ),
        (
            json!({"kind": "sequence", "items": options(), "order": ["c", "a", "b"]}),
            json!({"kind": "sequence", "keys": ["a", "b", "c"]}),
            json!({"kind": "sequence", "keys": ["c", "a", "b"]}),
            json!({"kind": "sequence", "keys": ["c", "a", "b"]}),
        ),
        (
            json!({"kind": "expression", "expr": "2*x+1", "vars": {"x": [-5, 5]}}),
            json!({"kind": "expression", "text": "x+1"}),
            json!({"kind": "expression", "text": "1+2x"}),
            json!({"kind": "expression", "text": "2*x+1"}),
        ),
    ];
    for (contract, wrong, right, shown) in cases {
        let p = pack(&contract, json!([]));
        let (wrong, right) = (answer(wrong), answer(right));
        let miss = answered(&p, 0, &wrong).expect("graded");
        assert!(!miss.correct, "{contract}");
        assert_eq!(miss.expected, Some(answer(shown)), "{contract}");
        assert_eq!(rebuilt(&p, 0, &wrong, &miss), miss, "{contract}");
        let hit = answered(&p, 0, &right).expect("graded");
        assert!(hit.correct, "{contract}");
        assert_eq!(hit.expected, None, "{contract}");
        let wire = serde_json::to_value(&hit).unwrap();
        assert!(wire.get("expected").is_none(), "{contract}");
    }
}

#[test]
fn a_scene_goal_and_a_composite_have_nothing_to_show() {
    let sine = Pack::parse(include_str!("../../../packs/sine.json")).expect("pack");
    let (receipt, _) = review_answer(
        &Fsrs::default(),
        &sine,
        &TaskId::new("highest-point").unwrap(),
        0,
        ReviewKind::Review,
        &answer(json!({"kind": "unit_circle", "values": [10]})),
        None,
        NOW,
    )
    .expect("graded");
    assert!(!receipt.correct);
    assert_eq!(receipt.expected, None);
    let composite: Expected = serde_json::from_value(json!({"kind": "composite", "parts": [
        {"name": "a", "label": "A", "answer": {"kind": "integer", "value": 1}},
        {"name": "b", "label": "B", "answer": {"kind": "integer", "value": 2}}]}))
    .unwrap();
    assert_eq!(right_answer(&composite, false), None);
}

#[test]
fn the_right_answer_is_the_one_of_the_version_that_was_shown() {
    let p = pack(
        &json!({"kind": "text", "accept": ["dem"], "say": "the article"}),
        json!([{"prompt": "Ich helfe ___ Frau.", "hint": "Dative.",
                "answer": {"kind": "text", "accept": ["der"], "say": "the article"}}]),
    );
    let das = answer(json!({"kind": "text", "text": "das"}));
    for (variant, shown) in [(0, "dem"), (1, "der")] {
        let miss = answered(&p, variant, &das).expect("graded");
        assert_eq!(miss.expected, Some(Answer::Text { text: shown.into() }));
        assert_eq!(rebuilt(&p, variant, &das, &miss), miss);
    }
    assert_eq!(answered(&p, 2, &das), Err(ReviewError::UnknownTask));
}

#[test]
fn a_try_that_is_not_over_gives_no_receipt_and_no_answer() {
    let p = pack(
        &json!({"kind": "text", "accept": ["Bäume"], "say": "the plural", "lang": "de"}),
        json!([]),
    );
    // A near miss is asked again: the error says why and holds no accepted form.
    let near = answered(&p, 0, &answer(json!({"kind": "text", "text": "Baeume"})));
    let Err(ReviewError::InvalidAnswer { error }) = near else {
        panic!("a near miss is not graded: {near:?}");
    };
    assert!(matches!(error, AnswerError::NotAsked { .. }));
    assert!(!format!("{error:?} {error}").contains("Bäume"));
}

#[test]
fn a_receipt_stored_before_the_field_still_reads() {
    let old = json!({"pack": "gen.t", "rev": 1, "task": "t", "kind": "review",
        "correct": false, "feedback": {"kind": "wrong_value"}, "misconception": null,
        "grade": "not_yet", "rating": "again", "due_utc": 1, "explanation": ""});
    let read: ReviewReceipt = serde_json::from_value(old).expect("an old receipt");
    assert_eq!(read.expected, None);
}
