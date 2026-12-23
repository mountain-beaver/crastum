//! Practice in a conversation (MVP v2, session 5): its sessions stand beside the thread's own
//! task, and a solved one enters the review schedule like any other.

mod common;

use atlas_core::model::Mode;
use atlas_core::pack::{CheckOptions, Pack};
use atlas_store::*;
use common::*;
use serde_json::json;

fn practice() -> Pack {
    let text = json!({
        "schema": 2, "id": "gen.p1", "rev": 1, "locale": "ru", "title": "Суммы",
        "goals": ["sum"],
        "tasks": [{"id": "sum", "title": "Сумма", "prompt": "Сколько будет 2+2?",
                   "hint": "Посчитай на пальцах.", "answer": {"kind": "integer", "value": 4}}]
    })
    .to_string();
    Pack::parse_with(&text, &CheckOptions::PRACTICE).unwrap()
}

fn save(s: &mut Store, p: &Pack) {
    let record = json!({"pack_id": p.id().as_str(), "rev": 1, "digest": p.digest(),
                        "generated": true, "placement": null});
    s.practice_save(p, &record.to_string(), "t-1", at(0))
        .unwrap();
}

#[test]
fn a_practice_session_leaves_the_threads_own_task_in_place() {
    let mut s = mem();
    s.thread_create(&own("t-1", "Суммы"), at(0)).unwrap();
    let p = practice();
    save(&mut s, &p);
    let solo = s
        .session_begin("t-1", "s-solo", ("gen.p1", 1), "sum", Mode::Solo, 0, at(1))
        .unwrap();
    let aside = s
        .session_begin_aside("t-1", "s-aside", ("gen.p1", 1), "sum", at(2))
        .unwrap();
    assert_eq!(aside.view.mode, Mode::Guided);
    let open = s.thread_open("t-1").unwrap();
    assert_eq!(open.session.unwrap().view.session_id, solo.view.session_id);
    // The same request again is the same session and still changes nothing for the thread.
    let again = s
        .session_begin_aside("t-1", "s-aside", ("gen.p1", 1), "sum", at(3))
        .unwrap();
    assert_eq!(again, aside);
    let open = s.thread_open("t-1").unwrap();
    assert_eq!(open.session.unwrap().view.session_id, solo.view.session_id);
}

#[test]
fn only_a_solved_task_enters_the_review_schedule() {
    let mut s = mem();
    s.thread_create(&own("t-1", "Суммы"), at(0)).unwrap();
    save(&mut s, &practice());
    s.session_begin_aside("t-1", "s-1", ("gen.p1", 1), "sum", at(1))
        .unwrap();
    assert!(s.thread_open("t-1").unwrap().session.is_none());
    let five = answer(json!({"kind": "integer", "value": 5}));
    let four = answer(json!({"kind": "integer", "value": 4}));
    let r = s.attempt_submit("s-1", "e-1", five, at(2)).unwrap();
    assert_eq!(r.receipt.correct, Some(false));
    let queue = s.review_queue(None, None, at(2)).unwrap();
    assert_eq!((queue.items.len(), queue.next_due_utc), (0, None));
    let r = s.attempt_submit("s-1", "e-2", four, at(3)).unwrap();
    assert_eq!(r.receipt.solved, Some(true));
    let due = s.review_queue(None, None, at(3)).unwrap().next_due_utc;
    let later = due.expect("the task is scheduled");
    let queue = s.review_queue(None, None, later).unwrap();
    assert_eq!(queue.items[0].pack_title, "Суммы");
}

fn packs(s: &mut Store) -> usize {
    s.generated_list().unwrap().len()
}

#[test]
fn a_deleted_topic_takes_its_questions_along_unless_a_card_needs_them() {
    let four = || answer(json!({"kind": "integer", "value": 4}));
    let five = || answer(json!({"kind": "integer", "value": 5}));
    // Never opened, and opened but not solved: gone with the topic.
    for tried in [false, true] {
        let mut s = mem();
        s.thread_create(&own("t-1", "A"), at(0)).unwrap();
        s.thread_create(&own("t-2", "B"), at(0)).unwrap();
        save(&mut s, &practice());
        if tried {
            s.session_begin_aside("t-1", "s-1", ("gen.p1", 1), "sum", at(1))
                .unwrap();
            s.attempt_submit("s-1", "e-1", five(), at(2)).unwrap();
        }
        s.thread_delete("t-2", at(3)).unwrap();
        assert_eq!(packs(&mut s), 1, "another topic keeps them");
        s.thread_delete("t-1", at(4)).unwrap();
        assert_eq!(packs(&mut s), 0);
        assert!(s.generated_get("gen.p1").is_err());
        // The same questions can be stored again: no row is left behind.
        s.thread_create(&own("t-1", "A"), at(5)).unwrap();
        save(&mut s, &practice());
    }
    // A solved one is a review card, and the card still opens.
    let mut s = mem();
    s.thread_create(&own("t-1", "A"), at(0)).unwrap();
    save(&mut s, &practice());
    s.session_begin_aside("t-1", "s-1", ("gen.p1", 1), "sum", at(1))
        .unwrap();
    s.attempt_submit("s-1", "e-1", four(), at(2)).unwrap();
    s.thread_delete("t-1", at(3)).unwrap();
    assert_eq!(packs(&mut s), 1);
    let due = s.review_queue(None, None, at(3)).unwrap().next_due_utc;
    let queue = s.review_queue(None, None, due.unwrap()).unwrap();
    assert_eq!(queue.items.len(), 1);
}

#[test]
fn questions_are_not_kept_for_a_topic_that_is_gone() {
    let mut s = mem();
    let p = practice();
    let record = json!({"pack_id": "gen.p1", "rev": 1, "digest": p.digest(), "generated": true});
    assert!(
        s.practice_save(&p, &record.to_string(), "t-1", at(0))
            .is_err()
    );
    assert_eq!(packs(&mut s), 0);
}
