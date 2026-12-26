//! Short sequences of two devices in which something the learner wrote could be lost
//! (docs/sync.md). Each states a promise of the specification.

mod common;

use std::collections::BTreeSet;

use atlas_core::model::Mode;
use atlas_core::review::ReviewState;
use atlas_core::schedule::ReviewKind;
use atlas_store::sync::{Batch, parse_plain};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

type Bucket = Vec<(String, u64, String, Vec<u8>)>;

const HOUR: i64 = 60;

fn start(id: &str) -> Store {
    let mut s = mem();
    s.sync_journal_start(id, at(0)).unwrap();
    s.sync_adopt(false, at(0)).unwrap();
    s
}

fn push(s: &mut Store, b: &mut Bucket, m: i64) {
    let me = s.sync_position().unwrap().unwrap().device;
    while let Some(x) = s.sync_next_batch(at(m), |_, p| Ok(p.to_vec())).unwrap() {
        s.sync_batch_sent(x.seq, at(m)).unwrap();
        b.push((me.clone(), x.seq, x.key, x.bytes));
    }
}

fn pull(s: &mut Store, b: &Bucket, m: i64) {
    let me = s.sync_position().unwrap().unwrap().device;
    for (d, seq, key, bytes) in b.iter().filter(|x| x.0 != me) {
        let batch: Batch = parse_plain(bytes).unwrap();
        s.sync_apply_batch(d, *seq, key, batch, at(m)).unwrap();
    }
}

fn both(a: &mut Store, ma: i64, b: &mut Store, mb: i64, k: &mut Bucket) {
    for _ in 0..3 {
        pull(a, k, ma);
        push(a, k, ma);
        pull(b, k, mb);
        push(b, k, mb);
    }
}

fn say(s: &mut Store, thread: &str, id: &str, m: i64) {
    let msg = NewMessage {
        id: id.into(),
        thread_id: thread.into(),
        kind: MessageKind::Learner,
        body: format!("text of {id}"),
        attachment: None,
        status: MessageStatus::Complete,
    };
    s.message_append(&msg, at(m)).unwrap();
}

fn bodies(s: &mut Store, thread: &str) -> Vec<String> {
    let of = s.messages(thread).unwrap();
    of.into_iter().map(|m| m.body).collect()
}

fn topics(s: &mut Store) -> BTreeSet<String> {
    s.thread_list(true)
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect()
}

/// Two devices that both have the topic `t`.
fn pair() -> (Store, Store, Bucket) {
    let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
    a.thread_create(&own("t", "Birds"), at(1)).unwrap();
    say(&mut a, "t", "first", 2);
    both(&mut a, 3, &mut b, 3, &mut k);
    assert!(topics(&mut b).contains("t"));
    (a, b, k)
}

/// "Later activity by a device that did not know of it brings the topic back whole."
#[test]
fn later_work_outlives_a_deletion_with_equal_clocks() {
    let (mut a, mut b, mut k) = pair();
    a.thread_delete("t", at(10)).unwrap();
    say(&mut b, "t", "later", 20);
    both(&mut a, 30, &mut b, 30, &mut k);
    assert!(topics(&mut b).contains("t"));
}

/// The same work, an hour after the deletion, on a computer whose clock is two hours slow.
#[test]
fn later_work_outlives_a_deletion_with_a_slow_clock() {
    let (mut a, mut b, mut k) = pair();
    a.thread_delete("t", at(10 * HOUR)).unwrap();
    // The true time is 11:00, this clock says 9:00.
    say(&mut b, "t", "later", 9 * HOUR);
    both(&mut a, 12 * HOUR, &mut b, 10 * HOUR, &mut k);
    assert!(
        topics(&mut b).contains("t"),
        "the work of an hour ago is gone on its own computer"
    );
    assert!(topics(&mut a).contains("t"));
}

/// Written before the deletion, but the device that deleted had never seen it.
#[test]
fn work_the_deleting_device_had_not_seen_stays() {
    let (mut a, mut b, mut k) = pair();
    say(&mut b, "t", "unseen", 9);
    a.thread_delete("t", at(10)).unwrap();
    both(&mut a, 30, &mut b, 30, &mut k);
    assert!(
        topics(&mut b).contains("t"),
        "a message nobody deleted is gone"
    );
    assert_eq!(bodies(&mut a, "t"), ["text of first", "text of unseen"]);
    assert_eq!(bodies(&mut a, "t"), bodies(&mut b, "t"));
    // Seen by both now: the same deletion takes everything, and reading again changes nothing.
    a.thread_delete("t", at(40)).unwrap();
    both(&mut a, 50, &mut b, 50, &mut k);
    assert!(topics(&mut a).is_empty() && topics(&mut b).is_empty());
    let all = b.sync_snapshot(1).unwrap();
    a.sync_apply_snapshot(all, at(60)).unwrap();
    assert!(
        topics(&mut a).is_empty(),
        "what was seen and deleted stays deleted"
    );
}

/// A built-in topic opened again after its deletion is a fresh start, also when the computer
/// that opened it has a slow clock: its work says that it knew of the deletion.
#[test]
fn a_fresh_start_brings_no_old_message_back() {
    let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
    a.thread_create(&lesson("t", "Sine"), at(1)).unwrap();
    say(&mut a, "t", "old", 2);
    both(&mut a, 3, &mut b, 3, &mut k);
    a.thread_delete("t", at(10 * HOUR)).unwrap();
    both(&mut a, 10 * HOUR, &mut b, 8 * HOUR, &mut k);
    b.thread_create(&lesson("t", "Sine"), at(9 * HOUR)).unwrap();
    say(&mut b, "t", "new", 9 * HOUR + 1);
    both(&mut a, 12 * HOUR, &mut b, 10 * HOUR, &mut k);
    assert_eq!(bodies(&mut a, "t"), ["text of new"]);
    assert_eq!(bodies(&mut b, "t"), ["text of new"]);
}

/// The same fresh start, but another computer had written in the topic before the deletion and
/// nobody had seen it yet: the topic returns whole instead of putting that work aside.
#[test]
fn a_fresh_start_does_not_hide_work_nobody_had_seen() {
    let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
    a.thread_create(&lesson("t", "Sine"), at(1)).unwrap();
    say(&mut a, "t", "old", 2);
    both(&mut a, 3, &mut b, 3, &mut k);
    say(&mut b, "t", "unseen", 9);
    a.thread_delete("t", at(10)).unwrap();
    a.thread_create(&lesson("t", "Sine"), at(11)).unwrap();
    say(&mut a, "t", "new", 12);
    both(&mut a, 30, &mut b, 30, &mut k);
    for s in [&mut a, &mut b] {
        let has = bodies(s, "t");
        assert!(has.contains(&"text of unseen".to_owned()), "{has:?}");
        assert!(has.contains(&"text of new".to_owned()), "{has:?}");
    }
    assert_eq!(bodies(&mut a, "t"), bodies(&mut b, "t"));
}

/// A third computer that had seen everything deletes later: its deletion stands.
#[test]
fn a_deletion_that_had_seen_everything_stays() {
    let (mut a, mut b, mut k) = pair();
    say(&mut b, "t", "seen", 9);
    both(&mut a, 10, &mut b, 10, &mut k);
    a.thread_delete("t", at(11)).unwrap();
    b.thread_delete("t", at(12)).unwrap();
    both(&mut a, 30, &mut b, 30, &mut k);
    assert!(topics(&mut a).is_empty() && topics(&mut b).is_empty());
}

/// A new vault gives the deleting computer a new id: it still knows what it had deleted. A copy
/// of its database with the old id is another computer, whose deletions stand.
#[test]
fn a_deletion_is_still_its_own_after_a_new_device_id() {
    let (mut a, mut b, mut k) = pair();
    a.thread_delete("t", at(10)).unwrap();
    say(&mut b, "t", "unseen", 9);
    a.sync_journal_start("a2", at(11)).unwrap();
    both(&mut a, 30, &mut b, 30, &mut k);
    assert_eq!(bodies(&mut a, "t"), ["text of first", "text of unseen"]);
    assert_eq!(bodies(&mut b, "t"), ["text of first", "text of unseen"]);
}

/// A finished task of the topic counts like a message.
#[test]
fn a_finished_task_the_deleting_device_had_not_seen_stays() {
    let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
    a.thread_create(&lesson("t", "Sine"), at(1)).unwrap();
    both(&mut a, 3, &mut b, 3, &mut k);
    b.session_begin(
        "t",
        "s-1",
        ("atlas.sine", 1),
        "sine-30",
        Mode::Guided,
        7,
        at(4),
    )
    .unwrap();
    let half = answer(json!({"kind": "numeric", "value": 0.5}));
    b.attempt_submit("s-1", "a-1", half, at(5)).unwrap();
    a.thread_delete("t", at(10)).unwrap();
    both(&mut a, 30, &mut b, 30, &mut k);
    for s in [&mut a, &mut b] {
        assert_eq!(data(s)["sessions"].as_array().unwrap().len(), 1);
        assert!(topics(s).contains("t"));
    }
}

fn review(s: &mut Store, event: &str, v: f64, m: i64) {
    let r = ReviewAnswerRequest {
        pack_id: "atlas.sine".into(),
        pack_rev: 1,
        task_id: "sine-30".into(),
        kind: ReviewKind::Review,
        client_event: event.into(),
        answer: answer(json!({"kind": "numeric", "value": v})),
        evidence: None,
        variant: 0,
    };
    s.review_answer(r, at(m)).unwrap();
}

fn data(s: &mut Store) -> Value {
    serde_json::from_str::<Value>(&s.export_json(at(0)).unwrap()).unwrap()["data"].take()
}

fn memory(s: &mut Store) -> ReviewState {
    serde_json::from_value(data(s)["reviews"][0]["memory"].clone()).unwrap()
}

/// D-113: a miss is due a day later at most, also when clocks were wrong; and every device
/// says the same.
#[test]
fn a_miss_under_a_slow_clock_is_due_within_a_day_and_alike() {
    let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
    for (i, day) in [0, 4, 20].into_iter().enumerate() {
        review(&mut a, &format!("ok-{i}"), 0.5, day * 24 * HOUR + 5);
    }
    let now = 60 * 24 * HOUR;
    both(&mut a, now, &mut b, now, &mut k);
    review(&mut a, "right", 0.5, now + 5 * HOUR);
    review(&mut b, "miss", -0.5, now + 2 * HOUR);
    both(&mut a, now + 9 * HOUR, &mut b, now + 9 * HOUR, &mut k);
    assert_eq!(memory(&mut a), memory(&mut b));
    assert_eq!(
        data(&mut a)["review_answers"],
        data(&mut b)["review_answers"]
    );
    assert_eq!(data(&mut a)["review_answers"].as_array().unwrap().len(), 5);
}
