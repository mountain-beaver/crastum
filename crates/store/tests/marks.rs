//! Tasks taken out of the review (D-135) and "I don't know" in it: on one device, between
//! devices of this and the earlier version, in a backup; and what a topic keeps aside.

mod common;

use atlas_core::answer::Answer;
use atlas_core::evidence::AnswerEvidence;
use atlas_core::map::MapCategory;
use atlas_core::model::UtcMillis;
use atlas_core::review::Grade;
use atlas_core::schedule::ReviewKind;
use atlas_core::withdrawn::WithdrawReason;
use atlas_store::export::{EXPORT_VERSION, PLAIN_EXPORT_VERSION};
use atlas_store::sync::{BATCH_VERSION, Batch, Event, PLAIN_BATCH_VERSION, parse_plain};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

const TASK: &str = "sine-30";

fn review(event: &str, answer: Answer, confidence: Option<i64>) -> ReviewAnswerRequest {
    ReviewAnswerRequest {
        pack_id: "atlas.sine".into(),
        pack_rev: 1,
        task_id: TASK.into(),
        kind: ReviewKind::Review,
        client_event: event.into(),
        answer,
        evidence: confidence.map(|c| AnswerEvidence {
            reasoning: None,
            confidence: Some(c),
        }),
        variant: 0,
    }
}

fn wrong() -> Answer {
    Answer::Numeric { value: 0.866 }
}

fn task() -> TaskRef {
    TaskRef {
        pack_id: "atlas.sine".into(),
        task_id: TASK.into(),
    }
}

fn withdraw(s: &mut Store, reason: WithdrawReason, m: i64) {
    let TaskRef { pack_id, task_id } = task();
    let r = TaskWithdraw {
        pack_id,
        task_id,
        reason,
    };
    s.task_withdraw(&r, at(m)).unwrap();
}

/// A store with a topic, two misses on the task and a stated confidence.
fn missed(s: &mut Store) {
    s.thread_create(&lesson("t-sine", "Sine"), at(0)).unwrap();
    for (n, event) in ["e-1", "e-2"].into_iter().enumerate() {
        let m = i64::try_from(n).unwrap() + 1;
        s.review_answer(review(event, wrong(), Some(5)), at(m))
            .unwrap();
    }
}

const DAYS_3: i64 = 3 * 24 * 60;

fn asked(s: &mut Store) -> bool {
    let q = s.review_queue(None, None, at(DAYS_3)).unwrap();
    q.items.iter().any(|i| i.item.task.as_str() == TASK)
}

fn withdrawn(s: &mut Store) -> Vec<(String, Option<WithdrawReason>)> {
    let list = s.withdrawn_list().unwrap();
    list.into_iter().map(|w| (w.task_id, w.reason)).collect()
}

#[test]
fn a_withdrawn_task_is_out_of_everything_until_it_is_put_back() {
    let mut s = mem();
    missed(&mut s);
    let seen = |s: &mut Store| {
        let map = s.knowledge_map("atlas.sine", 1).unwrap();
        let node = map.nodes.iter().find(|n| n.id.as_str() == TASK);
        (
            asked(s),
            node.map(|n| n.category),
            s.skill_list(None, at(DAYS_3)).unwrap().len(),
            s.calibration().unwrap().len(),
            s.thread_memory("t-sine", 5).unwrap().missed.len(),
        )
    };
    let before = seen(&mut s);
    assert_eq!(before, (true, Some(MapCategory::NotYet), 1, 1, 1));
    let answered = s.review_queue(None, Some(at(-60)), at(5)).unwrap();
    assert_eq!(answered.answered_today, 2);

    withdraw(&mut s, WithdrawReason::Answer, 6);
    assert_eq!(seen(&mut s), (false, None, 0, 0, 0));
    assert_eq!(
        withdrawn(&mut s),
        [(TASK.into(), Some(WithdrawReason::Answer))]
    );
    // The answers were given: they still count for the day, and stay in a backup.
    let q = s.review_queue(None, Some(at(-60)), at(7)).unwrap();
    assert_eq!(q.answered_today, 2);
    let run = s.mixed_check_start(
        "r-1",
        None,
        atlas_core::assessment::AssessmentKind::Exam,
        &[("atlas.sine".into(), 1)],
        None,
        7,
        at(8),
    );
    let listed = sine().listed().count();
    assert_eq!(run.unwrap().total, listed - 1);

    s.task_restore(&task(), at(9)).unwrap();
    assert_eq!(seen(&mut s), before);
    assert!(withdrawn(&mut s).is_empty());
}

#[test]
fn only_a_task_that_is_here_can_be_withdrawn_and_a_repeat_writes_nothing() {
    let mut s = mem();
    for (pack, task) in [
        ("atlas.sine", "nope"),
        ("gen.x", "t"),
        ("a b", "t"),
        ("p", "a/b"),
    ] {
        let r = TaskWithdraw {
            pack_id: pack.into(),
            task_id: task.into(),
            reason: WithdrawReason::Unclear,
        };
        assert!(s.task_withdraw(&r, at(1)).is_err(), "{pack}/{task}");
    }
    withdraw(&mut s, WithdrawReason::Unclear, 2);
    let first = s.withdrawn_list().unwrap();
    withdraw(&mut s, WithdrawReason::Unclear, 3);
    assert_eq!(s.withdrawn_list().unwrap(), first);
    withdraw(&mut s, WithdrawReason::OffTopic, 4);
    assert_eq!(
        withdrawn(&mut s),
        [(TASK.into(), Some(WithdrawReason::OffTopic))]
    );
    // Putting back what is not out is no error: two windows may do it.
    s.task_restore(&task(), at(5)).unwrap();
    s.task_restore(&task(), at(6)).unwrap();
}

// ---------------------------------------------------------------- between devices

fn start(id: &str) -> Store {
    let mut s = mem();
    s.sync_journal_start(id, at(0)).unwrap();
    // Without it the cards of other devices wait for the end of the first exchange.
    s.sync_adopt(false, at(0)).unwrap();
    s
}

/// Sends what `from` has to say to every one of `to`; returns the versions it was written as.
fn pass(from: &mut Store, to: &mut [&mut Store], now: UtcMillis) -> Vec<u64> {
    let mut versions = Vec::new();
    while let Some(x) = from.sync_next_batch(now, |_, p| Ok(p.to_vec())).unwrap() {
        let v: Value = serde_json::from_slice(&x.bytes).unwrap();
        versions.push(v["v"].as_u64().unwrap());
        let device = from.sync_position().unwrap().unwrap().device;
        from.sync_batch_sent(x.seq, now).unwrap();
        for s in to.iter_mut() {
            let batch: Batch = parse_plain(&x.bytes).unwrap();
            s.sync_apply_batch(&device, x.seq, &x.key, batch, now)
                .unwrap();
        }
    }
    versions
}

#[test]
fn a_mark_reaches_the_other_device_and_the_last_word_wins() {
    let (mut a, mut b) = (start("dev-a"), start("dev-b"));
    missed(&mut a);
    pass(&mut a, &mut [&mut b], at(10));
    assert!(asked(&mut b));
    withdraw(&mut a, WithdrawReason::Answer, 11);
    let sent = pass(&mut a, &mut [&mut b], at(12));
    assert_eq!(
        sent,
        [u64::from(PLAIN_BATCH_VERSION)],
        "an older app reads on"
    );
    assert!(!asked(&mut b));
    assert_eq!(withdrawn(&mut a), withdrawn(&mut b));
    // At once on both sides: put back here, another reason there, later.
    a.task_restore(&task(), at(20)).unwrap();
    withdraw(&mut b, WithdrawReason::Unclear, 21);
    pass(&mut a, &mut [&mut b], at(22));
    pass(&mut b, &mut [&mut a], at(22));
    assert_eq!(
        withdrawn(&mut a),
        [(TASK.into(), Some(WithdrawReason::Unclear))]
    );
    assert_eq!(withdrawn(&mut a), withdrawn(&mut b));
    // Nothing is sent back and forth.
    assert!(pass(&mut a, &mut [&mut b], at(23)).is_empty());
    assert!(pass(&mut b, &mut [&mut a], at(23)).is_empty());
}

/// New, old, new: an app of schema 11 has no table for the mark. It keeps the register, sends
/// it on in its snapshot, and shows it after its own update.
#[test]
fn an_older_app_carries_a_mark_and_shows_it_after_its_update() {
    let mut new = start("dev-new");
    missed(&mut new);
    let dir = fresh_dir("marks-old");
    let mut old = open(&dir, at(0));
    old.sync_journal_start("dev-old", at(0)).unwrap();
    withdraw(&mut new, WithdrawReason::Answer, 5);
    pass(&mut new, &mut [&mut old], at(6));
    drop(old);
    raw(&dir).execute_batch(TO_SCHEMA_11).unwrap();
    let mut old = open(&dir, at(7));
    assert_eq!(old.migration().from, 11);
    assert!(!asked(&mut old));
    assert_eq!(withdrawn(&mut old), withdrawn(&mut new));
    // The update is no change, and the snapshot holds the mark for a third device.
    assert_eq!(old.sync_waiting_out().unwrap(), 0);
    let snapshot = old.sync_snapshot(1).unwrap();
    let mut third = start("dev-third");
    third.sync_apply_snapshot(snapshot, at(8)).unwrap();
    assert_eq!(withdrawn(&mut third), withdrawn(&mut new));
    drop(old);
    let mut old = open(&dir, at(9));
    old.task_restore(&task(), at(10)).unwrap();
    pass(&mut old, &mut [&mut new, &mut third], at(11));
    assert!(asked(&mut new) && asked(&mut third));
}

#[test]
fn a_mark_can_come_before_its_pack_and_from_a_later_app() {
    let mut s = start("dev-a");
    let mark = |id: &str, value: Value, n: u32| Event::Field {
        kind: "task".into(),
        id: id.into(),
        field: "mark".into(),
        hlc: atlas_store::sync::Hlc::new(at(1).0, n, "dev-far"),
        value,
    };
    let send = |s: &mut Store, seq: u64, events: Vec<Event>| {
        let batch = Batch {
            v: 1,
            device: "dev-far".into(),
            seq,
            events,
        };
        s.sync_apply_batch("dev-far", seq, &format!("ops/dev-far/{seq}"), batch, at(2))
    };
    let events = vec![
        mark(
            "gen.later/t-1",
            json!({"withdrawn": true, "reason": "answer"}),
            1,
        ),
        mark(
            "atlas.sine/sine-30",
            json!({"withdrawn": true, "reason": "too_easy", "by": 1}),
            2,
        ),
        mark("atlas.sine/sign-210", json!({"state": "gone"}), 3),
    ];
    send(&mut s, 1, events).unwrap();
    // The first has no pack here, the second a reason of a later app, the third says nothing
    // this one can read.
    assert_eq!(withdrawn(&mut s), [(TASK.into(), None)]);
    assert!(
        send(
            &mut s,
            2,
            vec![mark("no-skill", json!({"withdrawn": true}), 4)]
        )
        .is_err()
    );
}

// ---------------------------------------------------------------- "I don't know"

#[test]
fn not_knowing_comes_back_tomorrow_and_names_no_mistake() {
    let mut s = mem();
    let r = s
        .review_answer(review("e-1", Answer::Unknown, None), at(1))
        .unwrap();
    assert_eq!((r.receipt.grade, r.receipt.correct), (Grade::NotYet, false));
    assert_eq!(r.receipt.misconception, None);
    assert!(r.receipt.expected.is_some(), "the right answer is shown");
    let again = s
        .review_answer(review("e-1", Answer::Unknown, None), at(2))
        .unwrap();
    assert!(again.replayed);
    assert_eq!(again.receipt, r.receipt);
    // How sure someone was of not knowing is no evidence.
    assert!(
        s.review_answer(review("e-2", Answer::Unknown, Some(5)), at(3))
            .is_err()
    );
    let q = |s: &mut Store, m| s.review_queue(None, None, at(m)).unwrap().items.len();
    assert_eq!((q(&mut s, 5), q(&mut s, 24 * 60)), (0, 1));
}

#[test]
fn not_knowing_travels_in_a_version_an_older_app_stops_at() {
    let (mut a, mut b) = (start("dev-a"), start("dev-b"));
    a.review_answer(review("e-1", Answer::Unknown, None), at(1))
        .unwrap();
    let sent = pass(&mut a, &mut [&mut b], at(2));
    assert!(sent.contains(&u64::from(BATCH_VERSION)), "{sent:?}");
    assert_eq!(BATCH_VERSION, 3);
    let due = |s: &mut Store| s.skill_list(None, at(DAYS_3)).unwrap();
    assert_eq!(due(&mut a), due(&mut b));
    assert_eq!(due(&mut a).len(), 1);
    // Ordinary answers afterwards are written for everybody again.
    a.review_answer(review("e-2", wrong(), None), at(3))
        .unwrap();
    assert!(!pass(&mut a, &mut [&mut b], at(4)).contains(&3));
}

// ---------------------------------------------------------------- backups

#[test]
fn a_backup_has_the_new_version_only_when_it_needs_it() {
    let version = |text: &str| serde_json::from_str::<Value>(text).unwrap()["version"].clone();
    let mut s = mem();
    missed(&mut s);
    let plain = s.export_json(at(9)).unwrap();
    assert_eq!(version(&plain), PLAIN_EXPORT_VERSION);
    assert!(!plain.contains("task_marks"));
    withdraw(&mut s, WithdrawReason::Answer, 3);
    let marked = s.export_json(at(9)).unwrap();
    assert_eq!(version(&marked), EXPORT_VERSION);

    let restore = |s: &mut Store, text: &str, mode| {
        let staged = Store::stage_restore(text, at(10)).unwrap();
        let token = s.restore_preview(&staged).unwrap().token;
        s.restore(&staged, mode, &token, at(11)).unwrap()
    };
    let mut b = mem();
    restore(&mut b, &marked, RestoreMode::Replace);
    assert_eq!(b.export_json(at(9)).unwrap(), marked);
    assert!(!asked(&mut b));
    // A merge keeps what the learner said here.
    b.task_restore(&task(), at(12)).unwrap();
    restore(&mut b, &marked, RestoreMode::Merge);
    assert!(asked(&mut b));
    // A replace with a backup without marks leaves none.
    restore(&mut s, &plain, RestoreMode::Replace);
    assert!(withdrawn(&mut s).is_empty());

    let mut u = mem();
    u.review_answer(review("e-1", Answer::Unknown, None), at(1))
        .unwrap();
    let text = u.export_json(at(9)).unwrap();
    assert_eq!(version(&text), EXPORT_VERSION);
    let mut c = mem();
    restore(&mut c, &text, RestoreMode::Replace);
    assert_eq!(c.export_json(at(9)).unwrap(), text);
}

// ---------------------------------------------------------------- beside a topic

#[test]
fn what_a_topic_keeps_aside_survives_a_restart_and_goes_with_it() {
    let dir = fresh_dir("aside");
    let mut s = open(&dir, at(0));
    s.thread_create(&own("t-1", "Birds"), at(0)).unwrap();
    let value = json!({"steps": [1, 2], "typed": "12"});
    s.thread_aside_put("t-1", AsideKey::Check, Some(&value), at(1))
        .unwrap();
    let before = s.export_json(at(9)).unwrap();
    assert!(!before.contains("typed"), "it stays on this device");
    drop(s);
    let mut s = open(&dir, at(2));
    let get = |s: &mut Store, k| s.thread_aside_get("t-1", k).unwrap();
    assert_eq!(get(&mut s, AsideKey::Check), Some(value));
    assert_eq!(get(&mut s, AsideKey::Answer), None);
    let big = json!("x".repeat(MAX_ASIDE_BYTES));
    assert!(
        s.thread_aside_put("t-1", AsideKey::Check, Some(&big), at(3))
            .is_err()
    );
    assert!(
        s.thread_aside_put("t-9", AsideKey::Check, Some(&json!(1)), at(3))
            .is_err()
    );
    s.thread_aside_put("t-1", AsideKey::Points, Some(&json!([])), at(3))
        .unwrap();
    s.thread_aside_put("t-1", AsideKey::Points, None, at(3))
        .unwrap();
    assert_eq!(get(&mut s, AsideKey::Points), None);
    s.thread_delete("t-1", at(4)).unwrap();
    assert_eq!(count(&raw(&dir), "thread_aside"), 0);
}

#[test]
fn a_topic_of_schema_12_keeps_what_lies_beside_it() {
    let dir = fresh_dir("aside-13");
    let mut s = open(&dir, at(0));
    s.thread_create(&own("t-1", "Birds"), at(0)).unwrap();
    s.thread_aside_put("t-1", AsideKey::Answer, Some(&json!("half")), at(1))
        .unwrap();
    drop(s);
    let back = "CREATE TABLE old(thread_id TEXT NOT NULL REFERENCES thread(id) ON DELETE CASCADE,
          key TEXT NOT NULL CHECK(key IN('check','answer','points')),
          value_json TEXT NOT NULL, updated_utc INTEGER NOT NULL, PRIMARY KEY(thread_id,key)) WITHOUT ROWID;
        INSERT INTO old SELECT * FROM thread_aside; DROP TABLE thread_aside;
        ALTER TABLE old RENAME TO thread_aside;
        DELETE FROM schema_migration WHERE version=13; PRAGMA user_version=12;";
    raw(&dir).execute_batch(back).unwrap();
    let mut s = open(&dir, at(2));
    assert_eq!((s.migration().from, s.migration().to), (12, 13));
    let kept = s.thread_aside_get("t-1", AsideKey::Answer).unwrap();
    assert_eq!(kept, Some(json!("half")));
    s.thread_aside_put("t-1", AsideKey::Recap, Some(&json!({"text": "x"})), at(3))
        .unwrap();
    assert!(!s.export_json(at(4)).unwrap().contains("recap"));
    s.thread_delete("t-1", at(5)).unwrap();
    assert_eq!(count(&raw(&dir), "thread_aside"), 0);
}

#[test]
fn a_drawing_made_anew_reaches_the_other_device() {
    let (mut a, mut b) = (start("dev-a"), start("dev-b"));
    a.thread_create(&own("t-1", "Birds"), at(1)).unwrap();
    let reply = atlas_store::NewMessage {
        id: "a-1".into(),
        thread_id: "t-1".into(),
        kind: atlas_store::MessageKind::Tutor,
        body: "Look.".into(),
        attachment: Some(json!({"visuals": [{"at": 0, "block": {"kind": "failed"}}]})),
        status: atlas_store::MessageStatus::Complete,
    };
    a.message_append(&reply, at(2)).unwrap();
    pass(&mut a, &mut [&mut b], at(3));
    let redraw = json!({"block": {"kind": "failed"}, "reason": "wrong"});
    let new = b
        .message_redraw_save("t-1", "a-1", 0, &redraw, at(4))
        .unwrap();
    assert_eq!(new.attachment.as_ref().unwrap()["redraws"]["0"], redraw);
    pass(&mut b, &mut [&mut a], at(5));
    assert_eq!(a.messages("t-1").unwrap(), vec![new]);
    // No such place, no such reply, a reply of another topic.
    a.thread_create(&own("t-2", "Bees"), at(6)).unwrap();
    for (thread, message, index) in [("t-1", "a-1", 1), ("t-1", "a-9", 0), ("t-2", "a-1", 0)] {
        let r = a.message_redraw_save(thread, message, index, &redraw, at(7));
        assert!(r.is_err(), "{thread} {message} {index}");
    }
}

/// Review of stage 4: a pack without a task left does not stop the check of the others, and a
/// repeated start finds its run after a task was withdrawn.
#[test]
fn a_check_goes_on_without_what_was_withdrawn_since() {
    use atlas_core::assessment::AssessmentKind::QuickCheck;
    let mut s = mem();
    s.pack_register(&sine(), at(0)).unwrap();
    s.pack_register(&parabola(), at(0)).unwrap();
    let packs = [("atlas.sine".into(), 1), ("atlas.parabola".into(), 1)];
    let single = |s: &mut Store| s.run_start("r-1", None, QuickCheck, ("atlas.sine", 1), 3, at(1));
    let mixed =
        |s: &mut Store, id: &str| s.mixed_check_start(id, None, QuickCheck, &packs, None, 3, at(1));
    let (one, both) = (single(&mut s).unwrap(), mixed(&mut s, "m-1").unwrap());
    for t in sine().listed() {
        let r = TaskWithdraw {
            pack_id: "atlas.sine".into(),
            task_id: t.id.as_str().into(),
            reason: WithdrawReason::Answer,
        };
        s.task_withdraw(&r, at(2)).unwrap();
    }
    assert_eq!(single(&mut s).unwrap(), one);
    assert_eq!(mixed(&mut s, "m-1").unwrap(), both);
    let rest = mixed(&mut s, "m-2").unwrap();
    assert!(rest.total > 0 && rest.total < both.total);
    let none = s.run_start("r-2", None, QuickCheck, ("atlas.sine", 1), 3, at(3));
    assert!(none.is_err(), "nothing is left to ask");
}

#[test]
fn the_same_word_on_two_devices_leaves_the_same_row() {
    let (mut a, mut b) = (start("dev-a"), start("dev-b"));
    missed(&mut a);
    pass(&mut a, &mut [&mut b], at(10));
    withdraw(&mut a, WithdrawReason::Answer, 11);
    withdraw(&mut b, WithdrawReason::Answer, 12);
    pass(&mut a, &mut [&mut b], at(13));
    pass(&mut b, &mut [&mut a], at(13));
    assert_eq!(a.withdrawn_list().unwrap(), b.withdrawn_list().unwrap());
    assert!(pass(&mut a, &mut [&mut b], at(14)).is_empty());
}
