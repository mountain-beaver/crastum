//! A withdrawn task says nothing about the learner, and "I don't know" is a miss that names no
//! misconception (D-135).

use atlas_core::answer::{Answer, AnswerError, Feedback};
use atlas_core::evidence::AnswerEvidence;
use atlas_core::history::{
    EvidenceRecord, GradedReview, ReviewAnswerRecord, calibration_records, misconception_events,
    receipt_for, review_attempt_id, task_evidence,
};
use atlas_core::map::{knowledge_map, knowledge_map_without};
use atlas_core::model::{TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::review::{Grade, ReviewState};
use atlas_core::schedule::{
    Card, Fsrs, ReviewError, ReviewKind, ReviewReceipt, repair_targets, review_answer,
};
use atlas_core::withdrawn::Withdrawn;

const T0: i64 = 1_797_411_600_000;

fn sine() -> Pack {
    Pack::parse(include_str!("../../../packs/sine.json")).unwrap()
}

fn give(pack: &Pack, task: &str, answer: Answer, at: i64) -> (ReviewReceipt, ReviewState) {
    let (task, kind) = (TaskId::new(task).unwrap(), ReviewKind::Review);
    let f = Fsrs::default();
    review_answer(&f, pack, &task, 0, kind, &answer, None, UtcMillis(at)).unwrap()
}

fn graded(event: &str, receipt: ReviewReceipt, at: i64) -> GradedReview {
    GradedReview {
        client_event: event.into(),
        receipt,
        at: UtcMillis(at),
        variant: 0,
    }
}

#[test]
fn a_withdrawn_task_is_in_no_conclusion() {
    let pack = sine();
    let wrong = || Answer::Numeric { value: 0.866 };
    let (first, state) = give(&pack, "sine-30", wrong(), T0);
    let (second, _) = give(&pack, "sine-30", wrong(), T0 + 1);
    let reviews = [graded("e-1", first, T0), graded("e-2", second, T0 + 1)];
    let evidence = [EvidenceRecord {
        attempt_id: Some(review_attempt_id("e-1")),
        run_id: None,
        item: None,
        topic: "atlas.sine".into(),
        evidence: AnswerEvidence {
            reasoning: None,
            confidence: Some(5),
        },
        recorded_utc: T0,
    }];
    let task = TaskId::new("sine-30").unwrap();
    let card = Card {
        pack: pack.id().clone(),
        task: task.clone(),
        state,
    };
    let none = Withdrawn::default();
    let gone = Withdrawn::of(["atlas.sine/sine-30"]);

    let events = misconception_events(&[], &reviews, &none);
    assert_eq!(events.len(), 2);
    assert_eq!(repair_targets(&events, &[&pack], &[], &none).len(), 1);
    // The tag may still be repaired by another task, never by the withdrawn one.
    let others = repair_targets(&events, &[&pack], &[], &gone);
    assert!(others.iter().all(|r| r.task != task));
    assert_eq!(task_evidence(&pack, &[], &reviews, &[], &none).len(), 2);
    assert_eq!(
        calibration_records(&evidence, &[], &reviews, &[], &none).len(),
        1
    );

    assert!(misconception_events(&[], &reviews, &gone).is_empty());
    assert!(task_evidence(&pack, &[], &reviews, &[], &gone).is_empty());
    assert!(calibration_records(&evidence, &[], &reviews, &[], &gone).is_empty());
    assert!(gone.split(vec![card.clone()]).0.is_empty());
    assert_eq!(none.split(vec![card]).0.len(), 1);

    let (whole, map) = (
        knowledge_map(&pack, &[]),
        knowledge_map_without(&pack, &[], &gone),
    );
    assert_eq!(map.nodes.len() + 1, whole.nodes.len());
    assert!(map.nodes.iter().all(|n| n.id != task));
    assert!(map.links.iter().all(|l| l.from != task && l.to != task));
}

#[test]
fn not_knowing_is_a_miss_without_a_misconception() {
    let pack = sine();
    for t in pack.tasks() {
        let (r, state) = give(&pack, t.id.as_str(), Answer::Unknown, T0);
        assert!(!r.correct);
        assert_eq!((r.grade, r.misconception), (Grade::NotYet, None));
        assert_eq!(r.feedback, Feedback::NotKnown);
        assert_eq!(state.lapses, 1);
        let record = ReviewAnswerRecord {
            client_event: "e-1".into(),
            pack: (pack.id().as_str().into(), pack.rev().0),
            task: t.id.as_str().into(),
            kind: ReviewKind::Review,
            answer: Answer::Unknown,
            grade: Grade::NotYet,
            due_utc: r.due_utc.0,
            submitted_utc: T0,
            variant: 0,
        };
        let again = receipt_for(&pack, &record).unwrap();
        assert_eq!((again.feedback, again.correct), (Feedback::NotKnown, false));
        assert_eq!(again.expected, r.expected);
        let claimed = ReviewAnswerRecord {
            grade: Grade::FirstTry,
            ..record
        };
        assert_eq!(
            receipt_for(&pack, &claimed),
            Err(ReviewError::GradeMismatch)
        );
        // Sessions and checks ask the contract, which takes no such answer.
        let refused = t.answer.check(&Answer::Unknown);
        assert!(matches!(refused, Err(AnswerError::KindMismatch { .. })));
    }
}

#[test]
fn not_knowing_has_one_form_on_the_wire() {
    let read = |s: &str| serde_json::from_str::<Answer>(s);
    let text = serde_json::to_string(&Answer::Unknown).unwrap();
    assert_eq!(text, r#"{"kind":"unknown"}"#);
    assert_eq!(read(&text).unwrap(), Answer::Unknown);
    for bad in [
        r#"{"kind":"unknown","text":"x"}"#,
        r#"{"kind":"unknown","value":1}"#,
        r#"{"kind":"unknown","keys":[]}"#,
        r#"{"kind":"composite","parts":{"a":{"kind":"unknown"}}}"#,
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_skill_missed_three_times_is_shaky_until_it_holds() {
    use atlas_core::firm::{HOLDS, SLIPS, is_shaky};
    let (_, mut state) = give(&sine(), "sine-30", Answer::Unknown, T0);
    for (lapses, firm, shaky) in [(2, SLIPS, false), (3, SLIPS, true), (9, HOLDS, false)] {
        state.lapses = lapses;
        assert_eq!(is_shaky(&state, firm), shaky, "{lapses} {firm}");
    }
}
