//! The help ladder through the store (docs/proposals/atlas-tutor, package WP-03a): the
//! core decides the level, every grant is saved with its content before it is returned,
//! a repeated delivery writes nothing, and the ladder survives closing the database.

mod common;

use atlas_core::model::Mode;
use atlas_core::session::{HintContent, HintLevel};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

fn begin(s: &mut Store, session: &str, task: &str, mode: Mode) {
    s.session_begin("t-sine", session, ("atlas.sine", 1), task, mode, 7, at(2))
        .unwrap();
}

fn store(dir: &std::path::Path) -> Store {
    let mut s = open(dir, at(0));
    s.pack_register(&sine(), at(0)).unwrap();
    s.thread_create(&lesson("t-sine", "Sine as height"), at(1))
        .unwrap();
    s
}

/// The session as the export holds it.
fn snapshot(s: &mut Store, session: &str) -> Value {
    let data: Value = serde_json::from_str(&s.export_json(at(900)).unwrap()).unwrap();
    data["data"]["sessions"]
        .as_array()
        .expect("sessions")
        .iter()
        .find(|x| x["snapshot"]["id"] == session)
        .expect("session")["snapshot"]
        .clone()
}

/// A double click and a retry after a lost reply: one record, the same content. The
/// record is on disk before the reply, so after a restart the view lists what was shown
/// and the ladder continues from there.
#[test]
fn a_hint_is_saved_once_and_survives_a_restart() {
    let dir = fresh_dir("ladder-restart");
    let mut s = store(&dir);
    begin(&mut s, "s-1", "sine-210", Mode::Guided);
    let first = s.hint_request("s-1", "h-1", at(3)).unwrap();
    assert_eq!((first.level, first.replayed), (HintLevel::Principle, false));
    let again = s.hint_request("s-1", "h-1", at(4)).unwrap();
    assert_eq!(
        (again.level, &again.content, again.replayed),
        (first.level, &first.content, true)
    );
    assert_eq!(
        snapshot(&mut s, "s-1")["hints"].as_array().unwrap().len(),
        1
    );
    // The next level is the solution: a hint request never gives it.
    let err = s.hint_request("s-1", "h-2", at(5)).unwrap_err();
    assert_eq!(err.code(), "session");
    s.solution_offer("s-1", at(6)).unwrap();
    drop(s);

    // The application was closed with the offer pending.
    let mut s = open(&dir, at(10));
    let view = s.session_open("s-1").unwrap().view;
    assert_eq!(view.hints_used, 1);
    assert_eq!(view.next_hint, Some(HintLevel::Solution));
    assert!(view.solution_offered);
    assert_eq!(view.help.len(), 1);
    assert_eq!(view.help[0].content, first.content);
    // The lost reply of the first request is read back by its event.
    assert!(s.hint_request("s-1", "h-1", at(11)).unwrap().replayed);
    // One confirmation, then only the record.
    let shown = s.solution_confirm("s-1", "c-1", at(12)).unwrap();
    assert_eq!((shown.level, shown.replayed), (HintLevel::Solution, false));
    assert!(matches!(shown.content, HintContent::Answer { .. }));
    for event in ["c-1", "c-2"] {
        let again = s.solution_confirm("s-1", event, at(13)).unwrap();
        assert!(again.replayed);
        assert_eq!(again.content, shown.content);
    }
    let stored = snapshot(&mut s, "s-1");
    assert_eq!(stored["hints"].as_array().unwrap().len(), 2);
    assert_eq!(stored["hints"][1]["level"], json!("worked_example"));
    assert_eq!(stored["hints"][1]["event"], json!("c-1"));
    assert!(
        stored.get("solution_offered").is_none(),
        "the offer is used up"
    );
}

/// Declining writes the session back without the offer; a confirmation that follows is
/// refused and nothing is recorded.
#[test]
fn a_declined_offer_is_saved_and_cannot_be_confirmed() {
    let dir = fresh_dir("ladder-decline");
    let mut s = store(&dir);
    begin(&mut s, "s-1", "sine-210", Mode::Guided);
    assert_eq!(
        s.solution_offer("s-1", at(3)).unwrap_err().code(),
        "session",
        "the principle comes first"
    );
    s.hint_request("s-1", "h-1", at(4)).unwrap();
    s.solution_offer("s-1", at(5)).unwrap();
    s.solution_decline("s-1", at(6)).unwrap();
    drop(s);
    let mut s = open(&dir, at(10));
    assert!(!s.session_open("s-1").unwrap().view.solution_offered);
    assert_eq!(
        s.solution_confirm("s-1", "c-1", at(11)).unwrap_err().code(),
        "session"
    );
    assert_eq!(
        snapshot(&mut s, "s-1")["hints"].as_array().unwrap().len(),
        1
    );
}

/// Sessions without hints refuse every step, and nothing is written.
#[test]
fn solo_review_and_exam_sessions_write_no_help() {
    let dir = fresh_dir("ladder-protected");
    let mut s = store(&dir);
    for (id, mode) in [
        ("s-solo", Mode::Solo),
        ("s-review", Mode::Review),
        ("s-exam", Mode::Exam),
    ] {
        begin(&mut s, id, "sine-210", mode);
        assert_eq!(
            s.hint_request(id, "h-1", at(3)).unwrap_err().code(),
            "session"
        );
        assert_eq!(s.solution_offer(id, at(4)).unwrap_err().code(), "session");
        assert_eq!(
            s.solution_confirm(id, "c-1", at(5)).unwrap_err().code(),
            "session"
        );
        let stored = snapshot(&mut s, id);
        assert_eq!(stored["hints"], json!([]));
        assert!(stored.get("solution_offered").is_none());
    }
}
