//! Grading by the first submission through the store (docs/proposals/atlas-tutor, package
//! WP-01; decision D-75): what reaches the review memory, the history and the knowledge
//! map, and what happens to data written by the old rule.

mod common;

use atlas_core::map::MapCategory;
use atlas_core::model::Mode;
use atlas_core::review::Grade;
use atlas_core::session::Evidence;
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

fn store() -> Store {
    let mut s = mem();
    s.pack_register(&sine(), at(0)).unwrap();
    s.thread_create(&lesson("t-sine", "Sine as height"), at(1))
        .unwrap();
    s
}

fn begin(s: &mut Store, session: &str, task: &str, minute: i64) {
    s.session_begin(
        "t-sine",
        session,
        ("atlas.sine", 1),
        task,
        Mode::Guided,
        7,
        at(minute),
    )
    .unwrap();
}

fn pick(s: &mut Store, session: &str, event: &str, key: &str, minute: i64) -> SubmitOutcome {
    s.attempt_submit(
        session,
        event,
        answer(json!({"kind": "choice", "key": key})),
        at(minute),
    )
    .unwrap()
}

/// The review memory of `skill` as the export shows it, if there is a card.
fn card(s: &mut Store, skill: &str) -> Option<Value> {
    let data: Value = serde_json::from_str(&s.export_json(at(900)).unwrap()).unwrap();
    data["data"]["reviews"]
        .as_array()
        .expect("reviews")
        .iter()
        .find(|r| r["skill"] == skill)
        .map(|r| r["memory"].clone())
}

const SIGN: &str = "atlas.sine/sign-210";

/// E-01 from the answer to the store: a wrong pick, then the right one. The correction is
/// kept (both attempts, a solved session); no card is written and no clock starts. A
/// repeated delivery of either event changes nothing.
#[test]
fn e01_a_corrected_pick_writes_no_card() {
    let mut s = store();
    begin(&mut s, "s-cycle", "sign-210", 2);
    let wrong = pick(&mut s, "s-cycle", "c-1", "pos", 3);
    assert_eq!(wrong.receipt.correct, Some(false));
    assert_eq!(card(&mut s, SIGN), None);
    let right = pick(&mut s, "s-cycle", "c-2", "neg", 4);
    assert_eq!(right.receipt.correct, Some(true));
    assert!(!right.replayed);
    assert_eq!(card(&mut s, SIGN), None);

    // Repeated deliveries: the same receipts, nothing new.
    let again = pick(&mut s, "s-cycle", "c-2", "neg", 5);
    assert!(again.replayed);
    assert_eq!(again.receipt, right.receipt);
    let first_again = pick(&mut s, "s-cycle", "c-1", "pos", 6);
    assert!(first_again.replayed);
    assert_eq!(first_again.receipt, wrong.receipt);
    assert_eq!(card(&mut s, SIGN), None);

    // The correction is on record as learning.
    let (session, _) = s.session_with_pack("s-cycle").unwrap();
    assert!(session.is_solved());
    assert_eq!(session.attempts().len(), 2);
    assert_eq!(session.evidence(), Evidence::Eliminated);
    let view = s.session_open("s-cycle").unwrap();
    assert_eq!(view.view.solved, Some(true));

    // Nothing is due, today or in a year.
    let queue = s.review_queue(None, None, at(60 * 24 * 365)).unwrap();
    assert!(
        !serde_json::to_string(&queue).unwrap().contains("sign-210"),
        "no review of a task without a card"
    );

    // The map: not credited, the correction marked.
    let map = s.knowledge_map("atlas.sine", 1).unwrap();
    let node = map
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "sign-210")
        .unwrap();
    assert_eq!(node.category, MapCategory::NotYet);
    assert!(node.corrected);
}

/// A fresh instance answered right with the first pick: a card, rated as weak evidence,
/// still without a clock. Then a correction on a later session is a miss on that card.
#[test]
fn a_first_pick_creates_a_card_and_a_later_correction_is_a_miss() {
    let mut s = store();
    begin(&mut s, "s-first", "sign-210", 2);
    pick(&mut s, "s-first", "c-1", "neg", 3);
    let first = card(&mut s, SIGN).expect("a card");
    assert_eq!(first["last_grade"], "weak_first_try");
    assert!(first.get("first_success_utc").is_none_or(Value::is_null));
    assert_eq!(first["lapses"], 0);

    begin(&mut s, "s-cycle", "sign-210", 10);
    pick(&mut s, "s-cycle", "c-2", "pos", 11);
    // The wrong pick alone does not end a guided task: the card has not moved.
    assert_eq!(card(&mut s, SIGN), Some(first.clone()));
    pick(&mut s, "s-cycle", "c-3", "neg", 12);
    let after = card(&mut s, SIGN).expect("the card");
    assert_eq!(after["last_grade"], "not_yet");
    assert_eq!(after["lapses"], 1);
    assert!(after.get("first_success_utc").is_none_or(Value::is_null));

    // The map keeps the better evidence: the first pick.
    let map = s.knowledge_map("atlas.sine", 1).unwrap();
    let node = map
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "sign-210")
        .unwrap();
    assert_eq!(node.category, MapCategory::FirstTry);
    assert!(node.weak);
    assert!(!node.corrected);
}

/// An open answer keeps the old rule: right on the second submission is "after retries",
/// an independent success that creates a card and starts the clock.
#[test]
fn a_corrected_number_is_still_an_independent_success() {
    let mut s = store();
    begin(&mut s, "s-num", "sine-210", 2);
    for (event, value, minute) in [("c-1", 0.5, 3), ("c-2", -0.5, 4)] {
        s.attempt_submit(
            "s-num",
            event,
            answer(json!({"kind": "numeric", "value": value})),
            at(minute),
        )
        .unwrap();
    }
    let c = card(&mut s, "atlas.sine/sine-210").expect("a card");
    assert_eq!(c["last_grade"], "after_retries");
    assert_eq!(c["first_success_utc"], json!(at(4).0));
    let (session, _) = s.session_with_pack("s-num").unwrap();
    assert_eq!(Grade::from_session(&session), Some(Grade::AfterRetries));
}

/// Data written by the old rule (the export file of version 2 from before WP-01): the
/// stored card and the stored receipts are restored as they are, byte for byte; only what
/// is derived from the sessions (the map) follows today's rule.
#[test]
fn data_of_the_old_rule_is_read_and_not_rewritten() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/backup-v2.json");
    let text = std::fs::read_to_string(path).unwrap();
    let before: Value = serde_json::from_str(&text).unwrap();
    let mut s = mem();
    let staged = Store::stage_restore(&text, at(31)).unwrap();
    let preview = s.restore_preview(&staged).unwrap();
    s.restore(&staged, RestoreMode::Replace, &preview.token, at(31))
        .unwrap();
    let after: Value = serde_json::from_str(&s.export_json(at(40)).unwrap()).unwrap();

    // The card of the cycled options, written as "after retries" with a first success.
    let old = before["data"]["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["skill"] == SIGN)
        .expect("the old card");
    assert_eq!(old["memory"]["last_grade"], "after_retries");
    assert!(old["memory"]["first_success_utc"].is_i64());
    // Everything comes back unchanged: review memory, sessions, messages (the receipts)
    // and every other part of the file.
    let parts: Vec<&String> = before["data"].as_object().unwrap().keys().collect();
    assert!(parts.len() >= 10, "{parts:?}");
    for part in parts {
        assert_eq!(after["data"][part], before["data"][part], "{part}");
    }

    // The old card comes due as an ordinary review, never as a delayed transfer, and
    // reading the queue does not move it.
    let queue =
        serde_json::to_value(s.review_queue(None, None, at(60 * 24 * 30)).unwrap()).unwrap();
    let item = queue["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i.to_string().contains("sign-210"))
        .expect("the old card is due");
    assert!(item.to_string().contains("\"review\""), "{item}");
    assert!(!queue.to_string().contains("delayed_transfer"), "{queue}");

    // Opening the session and repeating the delivery of its last event returns the
    // original receipt and moves nothing.
    let replay = pick(&mut s, "s-cycle", "c-2", "neg", 50);
    assert!(replay.replayed);
    let again: Value = serde_json::from_str(&s.export_json(at(40)).unwrap()).unwrap();
    assert_eq!(again["data"], after["data"]);
    assert_eq!(again["data"]["reviews"], before["data"]["reviews"]);

    // Derived views use today's rule: the map no longer credits the cycled options.
    let map = s.knowledge_map("atlas.sine", 1).unwrap();
    let node = map
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "sign-210")
        .unwrap();
    assert_eq!(node.category, MapCategory::NotYet);
    assert!(node.corrected);
}
