//! The merge of the sync (docs/sync.md): named cases, then random histories of several
//! devices. Whatever the order, repetition or interruption of the exchange, every device
//! ends with the same data.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use atlas_core::answer::Answer;
use atlas_core::evidence::AnswerEvidence;
use atlas_core::model::{Mode, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::pedagogy::episode::Phase;
use atlas_core::review::DAY_MS;
use atlas_core::schedule::ReviewKind;
use atlas_core::session::Session;
use atlas_store::sync::{Batch, Event, NOTE_SEPARATOR, Snapshot, parse_plain};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

// ------------------------------------------------------------------ devices and bucket

type Bucket = Vec<(String, u64, String, Vec<u8>)>;

fn start(id: &str, now: UtcMillis) -> Store {
    let mut s = mem();
    s.sync_journal_start(id, now).unwrap();
    s
}

fn push(s: &mut Store, b: &mut Bucket, now: UtcMillis) -> usize {
    let mut n = 0;
    while let Some(x) = s.sync_next_batch(now, |_, p| Ok(p.to_vec())).unwrap() {
        let device = s.sync_position().unwrap().unwrap().device;
        s.sync_batch_sent(x.seq, now).unwrap();
        b.push((device, x.seq, x.key, x.bytes));
        n += 1;
    }
    n
}

/// Applies the next batch of `device`, if there is one.
fn pull_one(s: &mut Store, b: &Bucket, device: &str, now: UtcMillis) -> bool {
    let at = s
        .sync_peers()
        .unwrap()
        .into_iter()
        .find(|p| p.device == device)
        .map_or(0, |p| p.seq);
    let Some((d, seq, key, bytes)) = b.iter().find(|x| x.0 == device && x.1 == at + 1) else {
        return false;
    };
    let batch: Batch = parse_plain(bytes).unwrap();
    s.sync_apply_batch(d, *seq, key, batch, now).unwrap();
    true
}

fn pull(s: &mut Store, b: &Bucket, now: UtcMillis) -> usize {
    let me = s.sync_position().unwrap().unwrap().device;
    let devices: BTreeSet<&String> = b.iter().map(|x| &x.0).filter(|d| **d != me).collect();
    let mut n = 0;
    for d in devices {
        while pull_one(s, b, d, now) {
            n += 1;
        }
    }
    n
}

/// Push and pull on every device until nothing moves.
fn converge(all: &mut [&mut Store], b: &mut Bucket, now: UtcMillis) {
    for round in 0.. {
        assert!(round < 10, "the exchange never ends");
        let mut moved = 0;
        for s in all.iter_mut() {
            moved += pull(s, b, now) + push(s, b, now);
        }
        if moved == 0 {
            return;
        }
    }
}

/// What the learner has, without what is local by design: names of sessions, open sessions
/// with their receipts, drafts and scenes.
fn content(s: &mut Store) -> Value {
    let file: Value = serde_json::from_str(&s.export_json(at(0)).unwrap()).unwrap();
    let d = &file["data"];
    let list = |k: &str| d[k].as_array().cloned().unwrap_or_default();
    let (mut open, mut done) = (BTreeSet::new(), BTreeSet::new());
    let mut sessions = Vec::new();
    for mut x in list("sessions") {
        let session: Session = serde_json::from_value(x["snapshot"].clone()).unwrap();
        let attempts = session.attempts().iter().map(|a| a.id.as_str().to_owned());
        if session.phase() == Phase::Done {
            done.extend(attempts);
            x["snapshot"]["id"] = Value::Null;
            sessions.push(x.to_string());
        } else {
            open.extend(attempts);
        }
    }
    // An answer an open session shares with a finished one is not local.
    open.retain(|a| !done.contains(a));
    sessions.sort();
    let shown = |x: &Value| x["attempt_id"].as_str().is_none_or(|a| !open.contains(a));
    let mut messages: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for mut m in list("messages") {
        let of = messages
            .entry(m["thread_id"].as_str().unwrap().to_owned())
            .or_default();
        if shown(&m) {
            m["ordinal"] = json!(0);
            of.push(m);
        }
    }
    messages.retain(|_, v| !v.is_empty());
    let mut threads = list("threads");
    threads.sort_by_key(|t| t["id"].to_string());
    let mut notes = list("notes");
    notes.sort_by_key(|t| t["id"].to_string());
    let mut evidence: Vec<Value> = list("evidence").into_iter().filter(|e| shown(e)).collect();
    evidence.sort_by_key(|t| t.to_string());
    let links: BTreeMap<String, Value> = list("thread_states")
        .into_iter()
        .filter(|t| t["view"]["pack"].is_object())
        .map(|t| (t["thread_id"].to_string(), t["view"]["pack"].clone()))
        .collect();
    let generated: BTreeMap<String, Value> = s
        .generated_list()
        .unwrap()
        .into_iter()
        .map(|g| (g.pack_id, g.record))
        .collect();
    let mut reviews = list("reviews");
    reviews.sort_by_key(|t| t["skill"].to_string());
    json!({"threads": threads, "messages": messages, "notes": notes, "sessions": sessions,
        "evidence": evidence, "links": links, "generated": generated, "reviews": reviews,
        "review_answers": d["review_answers"], "preferences": d["preferences"]})
}

fn same(a: &mut Store, b: &mut Store, what: &str) {
    let (x, y) = (content(a), content(b));
    for (k, v) in x.as_object().unwrap() {
        if let (Some(v), Some(w)) = (v.as_array(), y[k].as_array()) {
            // The first difference says more than two whole lists.
            for (p, q) in v.iter().zip(w) {
                assert_eq!(p, q, "{what}: {k}");
            }
        }
        assert_eq!(v, &y[k], "{what}: {k}");
    }
}

/// A backup of the result restores: every rule of the store holds for merged data.
fn restorable(s: &mut Store) {
    let text = s.export_json(at(0)).unwrap();
    let staged = Store::stage_restore(&text, at(0)).unwrap();
    let mut fresh = mem();
    let token = fresh.restore_preview(&staged).unwrap().token;
    fresh
        .restore(&staged, RestoreMode::Replace, &token, at(0))
        .unwrap();
}

// ------------------------------------------------------------------ actions

fn say(s: &mut Store, thread: &str, id: &str, now: UtcMillis) {
    s.message_append(
        &NewMessage {
            id: id.into(),
            thread_id: thread.into(),
            kind: MessageKind::Learner,
            body: format!("text of {id}"),
            attachment: None,
            status: MessageStatus::Complete,
        },
        now,
    )
    .unwrap();
}

fn texts(s: &mut Store, thread: &str) -> Vec<String> {
    let m = s.messages(thread).unwrap();
    for (x, n) in m.iter().zip(1..) {
        assert_eq!(x.ordinal, n);
    }
    m.into_iter().map(|m| m.id).collect()
}

fn note(id: &str, thread: Option<&str>, body: &str) -> Note {
    Note {
        id: id.into(),
        topic: None,
        thread_id: thread.map(str::to_owned),
        body: body.into(),
        updated_utc: 0,
    }
}

fn num(v: f64) -> Answer {
    answer(json!({"kind":"numeric","value":v}))
}

const TASK: &str = "s-sine.sine-30.guided";

fn begin(s: &mut Store, thread: &str, now: UtcMillis) -> Result<SessionOpened, StoreError> {
    let pack = ("atlas.sine", 1);
    s.session_begin(thread, TASK, pack, "sine-30", Mode::Guided, 7, now)
}

/// Solves the task of the built-in topic: a wrong answer first when `event` is odd.
fn solve(s: &mut Store, event: &str, wrong: bool, now: UtcMillis) {
    begin(s, "t-sine", now).unwrap();
    if wrong {
        s.attempt_submit(TASK, &format!("{event}w"), num(0.3), now)
            .unwrap();
    }
    let ev = AnswerEvidence {
        reasoning: Some(format!("because {event}")),
        confidence: Some(4),
    };
    s.attempt_submit_with_evidence(TASK, event, num(0.5), Some(ev), now)
        .unwrap();
}

fn generated(id: &str) -> (Pack, String) {
    let mut v: Value = serde_json::from_str(SINE).unwrap();
    v["id"] = json!(id);
    let p = Pack::parse(&v.to_string()).unwrap();
    let r = json!({"pack_id": id, "rev": 1, "digest": p.digest(), "generated": true});
    (p, r.to_string())
}

/// Two devices with one topic and one message each has seen.
fn pair() -> (Store, Store, Bucket) {
    let (mut a, mut b, mut k) = (start("a", at(0)), start("b", at(0)), Vec::new());
    a.sync_adopt(false, at(0)).unwrap();
    b.sync_adopt(false, at(0)).unwrap();
    a.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    say(&mut a, "t-sine", "old", at(2));
    converge(&mut [&mut a, &mut b], &mut k, at(3));
    (a, b, k)
}

// ------------------------------------------------------------------ cases

#[test]
fn questions_the_sync_knows_stay_when_their_topic_is_deleted() {
    let (mut a, mut b, mut k) = pair();
    a.thread_create(&lesson("t-sum", "Sums"), at(4)).unwrap();
    let (p, record) = generated("gen.sum");
    a.practice_save(&p, &record, "t-sum", at(4)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(5));
    // The other device writes on in the topic: it comes back whole, with its questions.
    say(&mut b, "t-sum", "more", at(6));
    a.thread_delete("t-sum", at(7)).unwrap();
    assert!(a.generated_get("gen.sum").is_ok());
    converge(&mut [&mut a, &mut b], &mut k, at(8));
    for s in [&mut a, &mut b] {
        assert!(s.generated_get("gen.sum").is_ok());
    }
}

#[test]
fn messages_written_offline_on_two_devices_get_one_order() {
    let (mut a, mut b, mut k) = pair();
    say(&mut a, "t-sine", "a1", at(10));
    say(&mut b, "t-sine", "b1", at(11));
    say(&mut a, "t-sine", "a2", at(12));
    converge(&mut [&mut a, &mut b], &mut k, at(13));
    assert_eq!(texts(&mut a, "t-sine"), ["old", "a1", "b1", "a2"]);
    same(&mut a, &mut b, "messages");
    // Nothing is left to send and a repeated batch changes nothing.
    assert_eq!(a.sync_waiting_out().unwrap(), 0);
    let before = a.status().unwrap().data_rev;
    let (d, seq, key, bytes) = k.iter().find(|x| x.0 == "b").unwrap();
    a.sync_apply_batch(d, *seq, key, parse_plain(bytes).unwrap(), at(14))
        .unwrap();
    assert_eq!(a.status().unwrap().data_rev, before);
}

#[test]
fn a_deleted_topic_goes_everywhere_and_later_work_brings_it_back_whole() {
    let (mut a, mut b, mut k) = pair();
    a.thread_delete("t-sine", at(10)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(11));
    assert!(b.thread_list(true).unwrap().is_empty());

    let (mut a, mut b, mut k) = pair();
    a.thread_delete("t-sine", at(10)).unwrap();
    say(&mut b, "t-sine", "later", at(20));
    converge(&mut [&mut a, &mut b], &mut k, at(21));
    assert_eq!(texts(&mut a, "t-sine"), ["old", "later"]);
    same(&mut a, &mut b, "whole");
    // Another deletion, again with work that did not know of it: still whole.
    a.thread_delete("t-sine", at(30)).unwrap();
    say(&mut b, "t-sine", "again", at(40));
    converge(&mut [&mut a, &mut b], &mut k, at(41));
    assert_eq!(texts(&mut a, "t-sine"), ["old", "later", "again"]);
    same(&mut a, &mut b, "whole again");
}

#[test]
fn a_topic_opened_again_after_its_deletion_is_a_fresh_start() {
    let (mut a, mut b, mut k) = pair();
    solve(&mut a, "e1", false, at(4));
    converge(&mut [&mut a, &mut b], &mut k, at(5));
    a.thread_delete("t-sine", at(10)).unwrap();
    a.thread_create(&lesson("t-sine", "Sine"), at(20)).unwrap();
    say(&mut a, "t-sine", "new", at(21));
    converge(&mut [&mut a, &mut b], &mut k, at(22));
    assert_eq!(texts(&mut b, "t-sine"), ["new"]);
    assert_eq!(b.status().unwrap().inventory.sessions, 0);
    same(&mut a, &mut b, "fresh");
    assert_eq!(b.sync_waiting_in().unwrap(), 0);
}

#[test]
fn a_topic_opened_again_under_a_clock_set_back_has_one_time_everywhere() {
    let (mut a, mut b, mut k) = pair();
    say(&mut a, "t-sine", "x", at(500));
    a.thread_delete("t-sine", at(501)).unwrap();
    a.thread_create(&lesson("t-sine", "Sine"), at(100)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(502));
    assert_eq!(b.thread_list(true).unwrap().len(), 1);
    same(&mut a, &mut b, "clock set back");
}

#[test]
fn one_task_solved_on_two_devices_keeps_both_sessions_and_one_memory() {
    let (mut a, mut b, mut k) = pair();
    solve(&mut a, "ea", false, at(10));
    solve(&mut b, "eb", true, at(20));
    converge(&mut [&mut a, &mut b], &mut k, at(21));
    for s in [&mut a, &mut b] {
        let i = s.status().unwrap().inventory;
        assert_eq!((i.sessions, i.attempts), (2, 3));
        assert_eq!(s.review_queue(None, None, at(30)).unwrap().items.len(), 0);
        restorable(s);
    }
    same(&mut a, &mut b, "sessions");
}

#[test]
fn an_open_session_stays_beside_a_finished_one_with_its_name() {
    let (mut a, mut b, mut k) = pair();
    begin(&mut b, "t-sine", at(9)).unwrap();
    b.attempt_submit(TASK, "open", num(0.3), at(9)).unwrap();
    solve(&mut a, "ea", false, at(10));
    converge(&mut [&mut a, &mut b], &mut k, at(11));
    let view = b.session_open(TASK).unwrap().view;
    assert_eq!(serde_json::to_value(&view).unwrap()["attempts"], json!(1));
    assert_eq!(b.status().unwrap().inventory.sessions, 2);
    b.attempt_submit(TASK, "end", num(0.5), at(12)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(13));
    same(&mut a, &mut b, "finished later");
}

#[test]
fn a_note_edited_on_two_devices_keeps_both_texts() {
    let (mut a, mut b, mut k) = pair();
    a.note_save(&note("n", Some("t-sine"), "one"), at(4))
        .unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(5));
    a.note_save(&note("n", Some("t-sine"), "from a"), at(6))
        .unwrap();
    b.note_save(&note("n", Some("t-sine"), "from b"), at(7))
        .unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(8));
    let both = format!("from b{NOTE_SEPARATOR}from a");
    assert_eq!(a.notes().unwrap()[0].body, both);
    same(&mut a, &mut b, "note");
    // Once put together it is one text; a deletion elsewhere does not take a newer edit.
    a.note_save(&note("n", Some("t-sine"), "joined"), at(9))
        .unwrap();
    b.note_delete("n", at(10)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(11));
    assert_eq!(b.notes().unwrap()[0].body, "joined");
    same(&mut a, &mut b, "joined");
}

/// Two copies of one database (a copied data folder) write under one device id. The one that
/// notices goes on under a new name; no text is lost on any device, whoever notices.
#[test]
fn a_note_edited_in_two_copies_of_one_database_keeps_both_texts() {
    for unconfirmed in [false, true] {
        let (mut a, mut b, mut k) = pair();
        a.note_save(&note("n", None, "base"), at(4)).unwrap();
        a.note_save(&note("still", None, "never touched"), at(4))
            .unwrap();
        converge(&mut [&mut a, &mut b], &mut k, at(5));
        let mut copy = start("a", at(0));
        copy.sync_adopt(false, at(0)).unwrap();
        copy.sync_apply_snapshot(a.sync_snapshot(1).unwrap(), at(5))
            .unwrap();
        let write = |s: &mut Store, text: &str, now| {
            s.note_save_over(&note("n", None, text), Some("base"), now)
                .unwrap();
        };
        write(&mut copy, "text of the copy", at(6));
        write(&mut a, "text of the original", at(7));
        if unconfirmed {
            // Sealed, but the upload was never confirmed.
            a.sync_next_batch(at(7), |_, p| Ok(p.to_vec())).unwrap();
        }
        // The copy is first to send under the shared id; the original notices.
        let seq = a.sync_position().unwrap().unwrap().seq + 1;
        let sealed = copy
            .sync_next_batch(at(8), |_, p| Ok(p.to_vec()))
            .unwrap()
            .unwrap();
        let mut batch: Batch = parse_plain(&sealed.bytes).unwrap();
        batch.seq = seq;
        let key = format!("ops/a/{:013}-{seq:010}.bin.enc", at(8).0);
        let bytes = serde_json::to_vec(&batch).unwrap();
        k.push(("a".into(), seq, key, bytes));
        a.sync_journal_start("a2", at(9)).unwrap();
        converge(&mut [&mut a, &mut b], &mut k, at(10));
        pull(&mut copy, &k, at(10));
        for s in [&mut a, &mut b, &mut copy] {
            let notes = s.notes().unwrap();
            let body = |id: &str| notes.iter().find(|n| n.id == id).unwrap().body.clone();
            let both = body("n");
            assert!(both.contains("text of the copy"), "{both}");
            assert!(both.contains("text of the original"), "{both}");
            assert!(!both.contains("base"), "{both}");
            assert_eq!(body("still"), "never touched");
        }
        same(&mut a, &mut b, "copied note");
    }
}

/// A computer that solved a task by itself joins one with a long history of it: the memory
/// is the one of all answers together, as if both had been connected from the start.
#[test]
fn a_joining_device_does_not_cut_off_the_review_history_of_the_others() {
    let day = |d: i64| UtcMillis(at(4).0 + d * DAY_MS);
    let review = |s: &mut Store, i: usize, d: i64| {
        let request = ReviewAnswerRequest {
            pack_id: "atlas.sine".into(),
            pack_rev: 1,
            task_id: "sine-30".into(),
            kind: ReviewKind::Review,
            client_event: format!("r{i}"),
            answer: num(0.5),
            evidence: None,
            variant: 0,
        };
        s.review_answer(request, day(d)).unwrap();
    };
    let long_history = |s: &mut Store| {
        solve(s, "e1", false, day(0));
        for (i, d) in [3, 15, 60].into_iter().enumerate() {
            review(s, i, d);
        }
    };
    let (mut a, mut b, mut k) = pair();
    long_history(&mut a);
    solve(&mut b, "ec", false, day(90));
    converge(&mut [&mut a, &mut b], &mut k, day(91));
    let expected = content(&mut a)["reviews"].clone();

    let (mut a, _, mut k) = pair();
    long_history(&mut a);
    push(&mut a, &mut k, day(61));
    let mut c = mem();
    c.thread_create(&lesson("t-sine", "Sine"), day(90)).unwrap();
    solve(&mut c, "ec", false, day(90));
    let backup = c.export_json(day(90)).unwrap();
    c.sync_journal_start("c", day(91)).unwrap();
    pull(&mut c, &k, day(91));
    c.sync_adopt(false, day(91)).unwrap();
    converge(&mut [&mut a, &mut c], &mut k, day(91));
    assert_eq!(content(&mut a)["reviews"], expected);
    assert_eq!(content(&mut c)["reviews"], expected);

    // The same when its data comes as a backup merged into a connected, empty device.
    let mut d = start("d", day(92));
    d.sync_adopt(false, day(92)).unwrap();
    let staged = Store::stage_restore(&backup, day(92)).unwrap();
    let token = d.restore_preview(&staged).unwrap().token;
    d.restore(&staged, RestoreMode::Merge, &token, day(92))
        .unwrap();
    converge(&mut [&mut a, &mut d], &mut k, day(93));
    assert_eq!(content(&mut a)["reviews"], expected);
    assert_eq!(content(&mut d)["reviews"], expected);
}

/// The topic of a solved task is deleted between the connection and the end of the first
/// exchange: the memory stays, and every device gets it.
#[test]
fn memory_of_a_topic_deleted_while_connecting_reaches_the_others() {
    let (mut a, _, mut k) = pair();
    let mut c = mem();
    c.thread_create(&lesson("t-sine", "Sine"), at(4)).unwrap();
    solve(&mut c, "ec", false, at(5));
    let card = content(&mut c)["reviews"].clone();
    c.sync_journal_start("c", at(6)).unwrap();
    c.thread_delete("t-sine", at(7)).unwrap();
    pull(&mut c, &k, at(8));
    c.sync_adopt(false, at(8)).unwrap();
    converge(&mut [&mut a, &mut c], &mut k, at(9));
    assert_eq!(content(&mut c)["reviews"], card);
    assert_eq!(content(&mut a)["reviews"], card);
}

#[test]
fn long_versions_that_do_not_fit_together_are_not_lost() {
    let (mut a, mut b, mut k) = pair();
    let long = |c: &str| c.repeat(40_000);
    a.note_save(&note("n", None, &long("a")), at(4)).unwrap();
    b.note_save(&note("n", None, &long("b")), at(5)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(6));
    assert_eq!(a.notes().unwrap()[0].body, long("b"));
    restorable(&mut a);
    let n = a
        .note_save_over(&note("n", None, "short"), Some(&long("b")), at(7))
        .unwrap();
    assert_eq!(n.body, format!("short{NOTE_SEPARATOR}{}", long("a")));
    converge(&mut [&mut a, &mut b], &mut k, at(8));
    same(&mut a, &mut b, "long");
}

#[test]
fn a_session_waits_for_its_pack_and_a_new_device_starts_from_a_snapshot() {
    let (mut a, mut b, mut k) = pair();
    let (p, record) = generated("gen.one");
    a.generated_save(&p, &record, at(4)).unwrap();
    a.session_begin(
        "t-sine",
        "s-g",
        ("gen.one", 1),
        "sine-30",
        Mode::Guided,
        7,
        at(5),
    )
    .unwrap();
    a.attempt_submit("s-g", "eg", num(0.5), at(6)).unwrap();
    push(&mut a, &mut k, at(7));
    // The same batch with the pack taken out: what needs it waits and is counted.
    let last = k.last_mut().unwrap();
    let mut batch: Batch = parse_plain(&last.3).unwrap();
    let pack: Vec<Event> = batch
        .events
        .extract_if(.., |e| matches!(e, Event::Pack { .. }))
        .collect();
    assert_eq!(pack.len(), 1);
    b.sync_apply_batch("a", last.1, &last.2, batch, at(8))
        .unwrap();
    assert_eq!(b.status().unwrap().inventory.sessions, 0);
    assert!(b.sync_waiting_in().unwrap() >= 2);
    let late = Batch {
        v: 1,
        device: "a".into(),
        seq: last.1 + 1,
        events: pack,
    };
    b.sync_apply_batch("a", late.seq, "later", late, at(9))
        .unwrap();
    assert_eq!(b.sync_waiting_in().unwrap(), 0);
    same(&mut a, &mut b, "after the pack");

    a.thread_create(&own("gone", "Gone"), at(10)).unwrap();
    a.thread_delete("gone", at(11)).unwrap();
    push(&mut a, &mut k, at(12));
    let text = serde_json::to_vec(&a.sync_snapshot(1).unwrap()).unwrap();
    let mut c = start("c", at(13));
    let snap: Snapshot = parse_plain(&text).unwrap();
    c.sync_apply_snapshot(snap.clone(), at(13)).unwrap();
    c.sync_adopt(false, at(13)).unwrap();
    assert_eq!(
        pull(&mut c, &k, at(14)),
        0,
        "the snapshot holds every batch"
    );
    assert_eq!(c.sync_waiting_out().unwrap(), 0);
    same(&mut a, &mut c, "snapshot");
    c.sync_apply_snapshot(snap, at(15)).unwrap();
    same(&mut a, &mut c, "snapshot twice");
}

#[test]
fn the_first_connection_loses_nothing_of_a_device_with_its_own_history() {
    let (mut a, _, mut k) = pair();
    a.note_save(&note("n-t-sine", Some("t-sine"), "note of a"), at(4))
        .unwrap();
    solve(&mut a, "ea", false, at(5));
    a.preferences_update(
        &serde_json::from_value(json!({"theme":"light"})).unwrap(),
        at(6),
    )
    .unwrap();
    // `a` deleted a topic that `c` still has: the row of `c` stays.
    a.thread_create(&lesson("t-par", "Parabola"), at(6))
        .unwrap();
    a.thread_delete("t-par", at(50)).unwrap();
    push(&mut a, &mut k, at(51));

    let mut c = mem();
    c.thread_create(&lesson("t-sine", "My sine"), at(1))
        .unwrap();
    say(&mut c, "t-sine", "c1", at(3));
    c.note_save(&note("n-t-sine", Some("t-sine"), "note of c"), at(3))
        .unwrap();
    solve(&mut c, "ec", true, at(4));
    c.thread_create(&lesson("t-par", "Parabola"), at(4))
        .unwrap();
    say(&mut c, "t-par", "c2", at(5));
    c.preferences_update(
        &serde_json::from_value(json!({"theme":"dark","grid":false})).unwrap(),
        at(6),
    )
    .unwrap();
    c.sync_journal_start("c", at(60)).unwrap();
    assert!(c.sync_adopting().unwrap());
    pull(&mut c, &k, at(60));
    assert_eq!(
        texts(&mut c, "t-par"),
        ["c2"],
        "untouched before the adoption"
    );
    c.sync_adopt(false, at(60)).unwrap();
    assert!(!c.sync_adopting().unwrap());
    converge(&mut [&mut a, &mut c], &mut k, at(61));
    same(&mut a, &mut c, "adopted");
    assert_eq!(texts(&mut a, "t-par"), ["c2"]);
    assert!(texts(&mut a, "t-sine").contains(&"c1".to_owned()));
    let body = a.notes().unwrap().remove(0).body;
    assert!(body.contains("note of a") && body.contains("note of c"));
    assert_eq!(c.status().unwrap().inventory.sessions, 2);
    assert_eq!(
        serde_json::to_value(c.preferences().unwrap()).unwrap()["theme"],
        "light"
    );
}

#[test]
fn memory_from_before_the_log_survives_and_moves_on_with_the_log() {
    let mut a = mem();
    a.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    solve(&mut a, "e1", false, at(2));
    // The history goes, its card stays.
    a.thread_delete("t-sine", at(3)).unwrap();
    let card = content(&mut a)["reviews"].clone();
    a.sync_journal_start("a", at(4)).unwrap();
    a.sync_adopt(false, at(4)).unwrap();
    assert_eq!(content(&mut a)["reviews"], card);
    let (mut b, mut k) = (start("b", at(5)), Vec::new());
    b.sync_adopt(false, at(5)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(6));
    assert_eq!(content(&mut b)["reviews"], card);
    b.thread_create(&lesson("t-sine", "Sine"), at(7)).unwrap();
    solve(&mut b, "e2", true, UtcMillis(at(7).0 + 3 * DAY_MS));
    converge(
        &mut [&mut a, &mut b],
        &mut k,
        UtcMillis(at(8).0 + 3 * DAY_MS),
    );
    assert_ne!(content(&mut a)["reviews"], card);
    same(&mut a, &mut b, "card");
}

#[test]
fn a_backup_joined_after_a_deletion_brings_the_topic_back_on_every_device() {
    let (mut a, mut b, mut k) = pair();
    say(&mut a, "t-sine", "second", at(4));
    solve(&mut a, "e1", false, at(5));
    let backup = a.export_json(at(6)).unwrap();
    a.thread_delete("t-sine", at(7)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(8));
    assert!(b.thread_list(true).unwrap().is_empty());
    let staged = Store::stage_restore(&backup, at(9)).unwrap();
    let token = a.restore_preview(&staged).unwrap().token;
    a.restore(&staged, RestoreMode::Merge, &token, at(9))
        .unwrap();
    let ids = texts(&mut a, "t-sine");
    assert_eq!(ids[..2], ["old", "second"]);
    converge(&mut [&mut a, &mut b], &mut k, at(10));
    assert_eq!(texts(&mut b, "t-sine"), ids);
    same(&mut a, &mut b, "joined backup");
}

#[test]
fn two_devices_filled_from_one_backup_do_not_double_it() {
    let mut old = mem();
    old.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    say(&mut old, "t-sine", "m1", at(2));
    solve(&mut old, "e1", true, at(3));
    say(&mut old, "t-sine", "m2", at(4));
    old.note_save(&note("n", None, "text"), at(5)).unwrap();
    let staged = Store::stage_restore(&old.export_json(at(6)).unwrap(), at(6)).unwrap();
    let filled = || {
        let mut s = mem();
        let token = s.restore_preview(&staged).unwrap().token;
        s.restore(&staged, RestoreMode::Replace, &token, at(7))
            .unwrap();
        s
    };
    let (mut a, mut b, mut k) = (filled(), filled(), Vec::new());
    // Both write before they know of each other.
    say(&mut a, "t-sine", "a1", at(8));
    say(&mut b, "t-sine", "b1", at(9));
    a.sync_journal_start("a", at(10)).unwrap();
    a.sync_adopt(false, at(10)).unwrap();
    b.sync_journal_start("b", at(10)).unwrap();
    // `b` was adopted against an empty bucket too: every clock of the copies differs.
    b.sync_adopt(false, at(10)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(11));
    same(&mut a, &mut b, "copies");
    let mut c = start("c", at(12));
    pull_one(&mut c, &k, "b", at(12));
    pull(&mut c, &k, at(12));
    c.sync_adopt(false, at(12)).unwrap();
    same(&mut a, &mut c, "copies, read in another order");
    let i = a.status().unwrap().inventory;
    assert_eq!((i.sessions, i.attempts, i.notes), (1, 2, 1));
    assert_eq!(a.notes().unwrap()[0].body, "text");
    let ids = texts(&mut a, "t-sine");
    assert_eq!(
        (ids.len(), ids[0].as_str(), ids[5].as_str()),
        (6, "m1", "b1")
    );
}

#[test]
fn a_replacing_backup_ends_as_backup_plus_bucket() {
    let (mut a, mut b, mut k) = pair();
    let backup = a.export_json(at(4)).unwrap();
    say(&mut a, "t-sine", "after", at(5));
    a.thread_create(&own("own", "Own"), at(6)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(7));
    b.thread_delete("t-sine", at(8)).unwrap();
    push(&mut b, &mut k, at(9));
    let staged = Store::stage_restore(&backup, at(10)).unwrap();
    let token = a.restore_preview(&staged).unwrap().token;
    a.restore(&staged, RestoreMode::Replace, &token, at(10))
        .unwrap();
    assert_eq!(texts(&mut a, "t-sine"), ["old"]);
    a.sync_resume("a2", at(11)).unwrap();
    pull(&mut a, &k, at(11));
    a.sync_adopt(true, at(11)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(12));
    assert_eq!(texts(&mut a, "t-sine"), ["old", "after"]);
    assert_eq!(a.thread_list(true).unwrap().len(), 2);
    same(&mut a, &mut b, "replaced");
}

#[test]
fn a_copied_database_goes_on_as_another_device_without_losing_sealed_changes() {
    let (mut a, mut b, mut k) = pair();
    say(&mut a, "t-sine", "sealed", at(4));
    // Sealed, and never uploaded.
    a.sync_next_batch(at(5), |_, p| Ok(p.to_vec()))
        .unwrap()
        .unwrap();
    a.sync_journal_start("a2", at(6)).unwrap();
    converge(&mut [&mut a, &mut b], &mut k, at(7));
    assert_eq!(texts(&mut b, "t-sine"), ["old", "sealed"]);
    same(&mut a, &mut b, "copy");
}

#[test]
fn a_bad_or_misplaced_batch_changes_nothing() {
    let (mut a, mut b, mut k) = pair();
    say(&mut a, "t-sine", "x", at(4));
    push(&mut a, &mut k, at(5));
    let (_, seq, key, bytes) = k.last().unwrap().clone();
    let good: Batch = parse_plain(&bytes).unwrap();
    let before = content(&mut b);
    let mut spoiled = good.clone();
    for e in &mut spoiled.events {
        if let Event::Message { message, .. } = e {
            message.body = "\u{0}".into();
        }
    }
    let mut refuse = |device: &str, n: u64, batch: Batch, code: &str| {
        let e = b
            .sync_apply_batch(device, n, &key, batch, at(6))
            .unwrap_err();
        assert_eq!(e.code(), code);
        assert_eq!(content(&mut b), before);
    };
    refuse("a", seq, spoiled, "invalid");
    refuse("a", seq + 1, good.clone(), "invalid");
    refuse("c", seq, good.clone(), "invalid");
    let gap = Batch {
        seq: seq + 1,
        ..good.clone()
    };
    refuse("a", seq + 1, gap, "not_found");
    let own = Batch {
        device: "b".into(),
        ..good.clone()
    };
    refuse("b", seq, own, "invalid");
    let mut newer: Value = serde_json::from_slice(&bytes).unwrap();
    newer["v"] = json!(atlas_store::sync::BATCH_VERSION + 1);
    let e = parse_plain::<Batch>(newer.to_string().as_bytes()).unwrap_err();
    assert_eq!(e.code(), "unsupported_version");
    // A failed write rolls back with the read position; the same batch applies later.
    b.inject_failure(Some(FailPoint::BeforeCommit));
    assert!(
        b.sync_apply_batch("a", seq, &key, good.clone(), at(7))
            .is_err()
    );
    b.inject_failure(None);
    assert_eq!(content(&mut b), before);
    b.sync_apply_batch("a", seq, &key, good, at(8)).unwrap();
    same(&mut a, &mut b, "after all");
}

// ------------------------------------------------------------------ random histories

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

struct Dev {
    s: Store,
    /// Its clock against the true time.
    skew: i64,
    /// Text the notes panel started from.
    base: Option<String>,
    n: u32,
    name: String,
    backup: Option<String>,
}

/// An error the screens can cause is fine; a damaged store is not.
fn tolerate<T>(r: Result<T, StoreError>) {
    if let Err(e) = r {
        let fine = matches!(e.code(), "session" | "not_found" | "invalid")
            || matches!(&e, StoreError::Conflict { detail } if !detail.contains("stored record"));
        assert!(fine, "{e:?}");
    }
}

impl Dev {
    /// Takes a backup, or brings one back: joined, or in place of everything.
    fn backup(&mut self, r: &mut Rng, k: &Bucket, now: UtcMillis) {
        let Some(text) = self.backup.take() else {
            self.backup = Some(self.s.export_json(now).unwrap());
            return;
        };
        let staged = Store::stage_restore(&text, now).unwrap();
        let token = self.s.restore_preview(&staged).unwrap().token;
        if r.next(2) == 0 {
            tolerate(self.s.restore(&staged, RestoreMode::Merge, &token, now));
            return;
        }
        self.s
            .restore(&staged, RestoreMode::Replace, &token, now)
            .unwrap();
        self.act(r, now);
        self.n += 1;
        self.s
            .sync_resume(&format!("{}{}", self.name, self.n), now)
            .unwrap();
        pull(&mut self.s, k, now);
        self.s.sync_adopt(true, now).unwrap();
    }

    fn act(&mut self, r: &mut Rng, now: UtcMillis) {
        self.n += 1;
        let (id, s) = (format!("{}{}", self.name, self.n), &mut self.s);
        let threads: Vec<String> = s
            .thread_list(true)
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        let pick = |r: &mut Rng| match threads.len() {
            0 => "t-sine".to_owned(),
            n => threads[r.next(n as u64) as usize].clone(),
        };
        match r.next(24) {
            0 | 1 => tolerate(s.thread_create(&lesson("t-sine", "Sine"), now)),
            2 => tolerate(s.thread_create(&own(&format!("own-{id}"), "Own"), now)),
            3..=6 => tolerate(s.message_append(
                &NewMessage {
                    id: format!("m-{id}"),
                    thread_id: pick(r),
                    kind: MessageKind::Learner,
                    body: id.clone(),
                    attachment: None,
                    status: MessageStatus::Complete,
                },
                now,
            )),
            7 | 8 => {
                let mut m = NewMessage {
                    id: format!("m-{id}"),
                    thread_id: pick(r),
                    kind: MessageKind::Tutor,
                    body: "part".into(),
                    attachment: Some(json!({"n": id})),
                    status: MessageStatus::Interrupted,
                };
                tolerate(s.message_reply_save(&m, now));
                if r.next(2) == 0 {
                    m.status = MessageStatus::Complete;
                    m.body = "part and end".into();
                    tolerate(s.message_reply_save(&m, now));
                }
            }
            9 => tolerate(s.thread_rename(&pick(r), &format!("Title {id}"), now)),
            10 => tolerate(s.thread_pin(&pick(r), r.next(2) == 0, now)),
            11 => tolerate(s.thread_archive(&pick(r), r.next(2) == 0, now)),
            12 => tolerate(s.thread_delete(&pick(r), now)),
            13 | 14 => {
                let on = threads.contains(&"t-sine".to_owned()).then_some("t-sine");
                let base = self.base.take().filter(|_| r.next(2) == 0);
                match s.note_save_over(&note("n-t-sine", on, &id), base.as_deref(), now) {
                    Ok(n) => self.base = Some(n.body),
                    Err(e) => tolerate::<()>(Err(e)),
                }
            }
            15 => tolerate(s.note_delete("n-t-sine", now)),
            16 | 17 => {
                tolerate(begin(s, "t-sine", now));
                tolerate(s.attempt_submit(TASK, &format!("e-{id}"), num(0.3), now));
            }
            18 => {
                tolerate(begin(s, "t-sine", now));
                tolerate(s.attempt_submit(TASK, &format!("e-{id}"), num(0.5), now));
            }
            19 | 20 => tolerate(s.review_answer(
                ReviewAnswerRequest {
                    pack_id: "atlas.sine".into(),
                    pack_rev: 1,
                    task_id: ["sine-30", "sine-210"][r.next(2) as usize].into(),
                    kind: ReviewKind::Review,
                    client_event: format!("r-{id}"),
                    answer: num([0.5, -0.5][r.next(2) as usize]),
                    evidence: Some(AnswerEvidence {
                        reasoning: None,
                        confidence: Some(3),
                    }),
                    variant: 0,
                },
                now,
            )),
            21 => {
                let v = match r.next(3) {
                    0 => json!({"theme": (["dark", "light"][r.next(2) as usize])}),
                    1 => json!({"grid": r.next(2) == 0}),
                    _ => json!({"skills_off": ([["tutor"], ["planner"]][r.next(2) as usize])}),
                };
                tolerate(s.preferences_update(&serde_json::from_value(v).unwrap(), now));
            }
            22 => {
                // Two devices may generate the same pack.
                let name = format!("gen.{}", r.next(2));
                let (p, record) = generated(&name);
                tolerate(s.generated_save(&p, &record, now));
                let mut v: Value = serde_json::from_str(&record).unwrap();
                v["placement"] = json!(id);
                tolerate(s.generated_update(&name, 1, &v.to_string(), now));
                let t = pick(r);
                let sid = format!("s-{name}-{id}");
                let task = ("sine-30", format!("e-{id}"));
                tolerate(s.session_begin(&t, &sid, (&name, 1), task.0, Mode::Guided, 7, now));
                tolerate(s.attempt_submit(&sid, &task.1, num(0.5), now));
            }
            _ => {
                let t = pick(r);
                if let Ok(d) = s.thread_open(&t) {
                    let seq = d.state.map_or(1, |x| x.seq + 1);
                    tolerate(s.thread_state_save(&state(&t, seq, "", "draft", 3), now));
                }
            }
        }
    }
}

fn history(seed: u64) {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut k: Bucket = Vec::new();
    let mut time = 1000;
    let mut devs: Vec<Dev> = Vec::new();
    for name in ["a", "b", "c"] {
        let mut d = Dev {
            s: mem(),
            skew: [0, 0, 90, -90, 3000][r.next(5) as usize],
            base: None,
            n: 0,
            name: name.into(),
            backup: None,
        };
        // History from before the connection, often with the same built-in topic.
        for _ in 0..r.next(8) {
            time += 1;
            d.act(&mut r, at(time + d.skew));
        }
        d.s.sync_journal_start(name, at(time + d.skew)).unwrap();
        // The learner goes on while the first pull runs.
        if r.next(2) == 0 {
            d.act(&mut r, at(time + d.skew));
        }
        pull(&mut d.s, &k, at(time + d.skew));
        if r.next(2) == 0 {
            d.act(&mut r, at(time + d.skew));
        }
        d.s.sync_adopt(false, at(time + d.skew)).unwrap();
        push(&mut d.s, &mut k, at(time + d.skew));
        devs.push(d);
    }
    for _ in 0..70 {
        time += r.next(3) as i64;
        let i = r.next(3) as usize;
        let d = &mut devs[i];
        let now = at(time + d.skew);
        match r.next(10) {
            0 => {
                push(&mut d.s, &mut k, now);
            }
            1 | 2 if !k.is_empty() => {
                let from = k[r.next(k.len() as u64) as usize].0.clone();
                if from != d.s.sync_position().unwrap().unwrap().device {
                    // Part of what is there: the exchange was interrupted.
                    for _ in 0..=r.next(3) {
                        pull_one(&mut d.s, &k, &from, now);
                    }
                }
            }
            // A clock that is set anew.
            3 if r.next(4) == 0 => d.skew = [0, 45, -45][r.next(3) as usize],
            4 if r.next(3) == 0 => d.backup(&mut r, &k, now),
            _ => d.act(&mut r, now),
        }
    }
    let now = at(time + 5000);
    let [a, b, c] = &mut devs[..] else { return };
    converge(&mut [&mut a.s, &mut b.s, &mut c.s], &mut k, now);
    same(&mut a.s, &mut b.s, &format!("seed {seed}, a and b"));
    same(&mut a.s, &mut c.s, &format!("seed {seed}, a and c"));
    for d in [&mut a.s, &mut b.s, &mut c.s] {
        assert_eq!(d.sync_waiting_in().unwrap(), 0, "seed {seed}");
        for t in d.thread_list(true).unwrap() {
            texts(d, &t.id);
        }
    }
    restorable(&mut a.s);
    // A new device reads the bucket in another order, one starts from a snapshot.
    let mut fresh = start("fresh", now);
    while {
        let from = k[r.next(k.len() as u64) as usize].0.clone();
        pull_one(&mut fresh, &k, &from, now) || pull(&mut fresh, &k, now) > 0
    } {}
    fresh.sync_adopt(false, now).unwrap();
    same(&mut a.s, &mut fresh, &format!("seed {seed}, fresh"));
    let mut quick = start("quick", now);
    quick
        .sync_apply_snapshot(b.s.sync_snapshot(1).unwrap(), now)
        .unwrap();
    quick.sync_adopt(false, now).unwrap();
    assert_eq!(pull(&mut quick, &k, now), 0);
    same(&mut a.s, &mut quick, &format!("seed {seed}, snapshot"));
    assert_eq!(fresh.sync_waiting_out().unwrap(), 0, "seed {seed}");
}

/// One history again: `SYNC_SEED=55 cargo test -p atlas-store --test sync_merge one_history`.
#[test]
fn one_history() {
    if let Some(n) = std::env::var("SYNC_SEED").ok().and_then(|v| v.parse().ok()) {
        history(n);
    }
}

/// Found by long runs: a topic deleted while connecting, answers two sessions share.
#[test]
fn histories_that_once_failed() {
    [239, 810, 813].into_iter().for_each(history);
}

/// `SYNC_SEEDS` sets how many histories each part runs.
fn histories(part: u64) {
    let n = std::env::var("SYNC_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    for i in 0..n {
        history(part + 16 * i + 1);
    }
}

macro_rules! parts {
    ($($name:ident $n:literal)*) => { $(#[test] fn $name() { histories($n); })* };
}
parts! { random_histories_00 0 random_histories_01 1 random_histories_02 2 random_histories_03 3 random_histories_04 4 random_histories_05 5 random_histories_06 6 random_histories_07 7 random_histories_08 8 random_histories_09 9 random_histories_10 10 random_histories_11 11 random_histories_12 12 random_histories_13 13 random_histories_14 14 random_histories_15 15 }
