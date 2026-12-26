//! Folders, places, names and goals between devices (docs/sync.md). Whatever the order of
//! the exchange, every device ends with the same places; a topic is never lost with its
//! folder, and an app that knows none of this loses nothing of it.

mod common;

use std::collections::BTreeSet;

use atlas_core::goals::{GoalDraft, StepDraft};
use atlas_core::model::UtcMillis;
use atlas_core::places::Subject;
use atlas_store::sync::{Batch, Event, Hlc, PLAIN_BATCH_VERSION, parse_plain};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

type Bucket = Vec<(String, u64, String, Vec<u8>)>;

fn start(id: &str) -> Store {
    let mut s = mem();
    s.sync_journal_start(id, at(0)).unwrap();
    s
}

fn push(s: &mut Store, b: &mut Bucket, now: UtcMillis) -> usize {
    let mut n = 0;
    while let Some(x) = s.sync_next_batch(now, |_, p| Ok(p.to_vec())).unwrap() {
        let v: Value = serde_json::from_slice(&x.bytes).unwrap();
        assert_eq!(v["v"], PLAIN_BATCH_VERSION, "an older app reads on");
        let device = s.sync_position().unwrap().unwrap().device;
        s.sync_batch_sent(x.seq, now).unwrap();
        b.push((device, x.seq, x.key, x.bytes));
        n += 1;
    }
    n
}

fn pull(s: &mut Store, b: &Bucket, now: UtcMillis) -> usize {
    let me = s.sync_position().unwrap().unwrap().device;
    let devices: BTreeSet<&String> = b.iter().map(|x| &x.0).filter(|d| **d != me).collect();
    let mut n = 0;
    for d in devices {
        loop {
            let peers = s.sync_peers().unwrap();
            let read = peers.iter().find(|p| p.device == *d).map_or(0, |p| p.seq);
            let Some((_, seq, key, bytes)) = b.iter().find(|x| x.0 == *d && x.1 == read + 1) else {
                break;
            };
            let batch: Batch = parse_plain(bytes).unwrap();
            s.sync_apply_batch(d, *seq, key, batch, now).unwrap();
            n += 1;
        }
    }
    n
}

fn converge(all: &mut [&mut Store], b: &mut Bucket, now: UtcMillis) {
    for round in 0.. {
        assert!(round < 10, "the exchange never ends");
        let moved: usize = all
            .iter_mut()
            .map(|s| push(s, b, now) + pull(s, b, now))
            .sum();
        if moved == 0 {
            return;
        }
    }
}

/// Everything this file is about, as the page and a backup see it.
fn shown(s: &mut Store) -> Value {
    let file: Value = serde_json::from_str(&s.export_json(at(0)).unwrap()).unwrap();
    let mut rows: Vec<Value> = s
        .thread_rows(true)
        .unwrap()
        .iter()
        .map(|r| serde_json::to_value(r).unwrap())
        .collect();
    rows.sort_by_key(|r| r["id"].to_string());
    json!({"places": file["data"]["places"], "rows": rows})
}

fn same(all: &mut [&mut Store], what: &str) {
    let first = shown(all[0]);
    for s in &mut all[1..] {
        assert_eq!(shown(s), first, "{what}");
    }
}

fn save(s: &mut Store, id: Option<&str>, name: &str, subject: Subject, m: i64) -> Folder {
    let r = FolderSave {
        id: id.map(str::to_owned),
        name: name.into(),
        subject,
        test_date: Some("2027-01-20".into()),
    };
    s.folder_save(&r, at(m)).unwrap()
}

fn place(s: &mut Store, thread: &str, subject: Subject, folder: Option<&str>, m: i64) {
    let r = ThreadPlace {
        thread_id: thread.into(),
        subject,
        folder_id: folder.map(str::to_owned),
    };
    s.thread_place(&r, at(m)).unwrap();
}

fn row(s: &mut Store, thread: &str) -> (Option<Subject>, Option<String>) {
    let t = s.thread_row(thread).unwrap();
    (t.subject, t.folder_id)
}

/// An own topic that can be named.
fn topic(s: &mut Store, id: &str, m: i64) {
    s.thread_create(&own(id, "Why birds?"), at(m)).unwrap();
    for (n, kind) in [MessageKind::Learner, MessageKind::Tutor]
        .into_iter()
        .enumerate()
    {
        let msg = NewMessage {
            id: format!("{id}-{n}"),
            thread_id: id.into(),
            kind,
            body: "Why birds?".into(),
            attachment: None,
            status: MessageStatus::Complete,
        };
        s.message_append(&msg, at(m)).unwrap();
    }
}

fn name(s: &mut Store, thread: &str, title: &str, m: i64) {
    let l = Label {
        title: title.into(),
        subject: Subject::Biology,
        words: vec![format!("{title} word")],
    };
    s.label_store(thread, &l, at(m)).unwrap().unwrap();
}

fn goal(s: &mut Store, id: Option<&str>, name: &str, m: i64) -> Goal {
    let step = |id: &str| StepDraft {
        id: id.into(),
        title: id.into(),
        about: String::new(),
        minutes: 20,
        requires: Vec::new(),
    };
    let r = GoalSave {
        id: id.map(str::to_owned),
        draft: GoalDraft {
            name: name.into(),
            about: String::new(),
            subject: Subject::Physics,
            steps: vec![step("a"), step("b")],
        },
        folder_id: None,
        day_start_utc: None,
    };
    s.goal_save(&r, at(m)).unwrap()
}

fn mark(s: &mut Store, goal: &str, step: &str, known: Option<bool>, thread: Option<&str>, m: i64) {
    let r = GoalStepUpdate {
        goal_id: goal.into(),
        step_id: step.into(),
        known,
        thread_id: thread.map(|t| Some(t.to_owned())),
        day_start_utc: None,
    };
    s.goal_step(&r, at(m)).unwrap();
}

/// Two devices with one topic and one folder in common.
fn pair() -> (Store, Store, Bucket, Folder) {
    let (mut a, mut b, mut bucket) = (start("dev-a"), start("dev-b"), Bucket::new());
    topic(&mut a, "t-1", 1);
    let f = save(&mut a, None, "Finals", Subject::Physics, 1);
    converge(&mut [&mut a, &mut b], &mut bucket, at(2));
    same(&mut [&mut a, &mut b], "the start");
    assert_eq!(b.folder_list().unwrap(), std::slice::from_ref(&f));
    (a, b, bucket, f)
}

#[test]
fn everything_travels() {
    let (mut a, mut b, mut bucket, f) = pair();
    place(&mut b, "t-1", Subject::Physics, Some(&f.id), 3);
    name(&mut b, "t-1", "Birds", 4);
    let g = goal(&mut b, None, "Exam", 5);
    mark(&mut b, &g.id, "a", Some(true), Some("t-1"), 6);
    converge(&mut [&mut a, &mut b], &mut bucket, at(7));
    same(&mut [&mut a, &mut b], "all");
    assert_eq!(a.thread_row("t-1").unwrap().title, "Birds");
    assert_eq!(row(&mut a, "t-1"), (Some(Subject::Physics), Some(f.id)));
    assert_eq!(a.goal_list(None, at(8)).unwrap()[0].id, g.id);
    a.goal_delete(&g.id, at(9)).unwrap();
    converge(&mut [&mut a, &mut b], &mut bucket, at(10));
    assert!(b.goal_list(None, at(11)).unwrap().is_empty());
}

#[test]
fn a_topic_moved_into_a_folder_that_is_being_deleted_stays() {
    // Either may be the later one.
    for (deleted, moved) in [(3, 5), (5, 3)] {
        let (mut a, mut b, mut bucket, f) = pair();
        let mut c = start("dev-c");
        converge(&mut [&mut a, &mut b, &mut c], &mut bucket, at(2));
        // The folder changed its subject first, so what the topic keeps is not what it was
        // moved under.
        save(&mut a, Some(&f.id), "Finals", Subject::Chemistry, 3);
        a.folder_delete(&f.id, at(deleted)).unwrap();
        place(&mut b, "t-1", Subject::Physics, Some(&f.id), moved);
        converge(&mut [&mut c, &mut b, &mut a], &mut bucket, at(9));
        same(&mut [&mut a, &mut b, &mut c], "deleted and moved");
        for s in [&mut a, &mut b, &mut c] {
            assert!(s.folder_list().unwrap().is_empty());
            assert_eq!(row(s, "t-1"), (Some(Subject::Chemistry), None));
        }
        // A device that starts from a snapshot sees the same.
        let mut d = start("dev-d");
        let snapshot = c.sync_snapshot(1).unwrap();
        d.sync_apply_snapshot(snapshot, at(10)).unwrap();
        same(&mut [&mut c, &mut d], "the snapshot");
    }
}

#[test]
fn a_folder_changed_after_its_deletion_is_kept_with_its_topics() {
    let (mut a, mut b, mut bucket, f) = pair();
    place(&mut a, "t-1", Subject::Physics, Some(&f.id), 3);
    converge(&mut [&mut a, &mut b], &mut bucket, at(3));
    a.folder_delete(&f.id, at(4)).unwrap();
    save(&mut b, Some(&f.id), "Finals 2", Subject::Physics, 5);
    converge(&mut [&mut a, &mut b], &mut bucket, at(6));
    same(&mut [&mut a, &mut b], "kept");
    assert_eq!(a.folder_list().unwrap()[0].name, "Finals 2");
    assert_eq!(row(&mut a, "t-1").1, Some(f.id.clone()));
    // Changed first and deleted later: gone.
    save(&mut b, Some(&f.id), "Finals 3", Subject::Physics, 7);
    a.folder_delete(&f.id, at(8)).unwrap();
    converge(&mut [&mut a, &mut b], &mut bucket, at(9));
    same(&mut [&mut a, &mut b], "gone");
    assert!(a.folder_list().unwrap().is_empty());
}

#[test]
fn a_place_is_one_value() {
    // Taken out on one device, moved to another folder on the other: never the folder of
    // one with the subject of the other.
    for (out, into) in [(4, 6), (6, 4)] {
        let (mut a, mut b, mut bucket, f) = pair();
        let g = save(&mut a, None, "Trips", Subject::History, 2);
        place(&mut a, "t-1", Subject::Physics, Some(&f.id), 3);
        converge(&mut [&mut a, &mut b], &mut bucket, at(3));
        place(&mut a, "t-1", Subject::Physics, None, out);
        place(&mut b, "t-1", Subject::History, Some(&g.id), into);
        converge(&mut [&mut a, &mut b], &mut bucket, at(9));
        same(&mut [&mut a, &mut b], "one value");
        let expected = if out > into {
            (Some(Subject::Physics), None)
        } else {
            (Some(Subject::History), Some(g.id))
        };
        assert_eq!(row(&mut a, "t-1"), expected);
    }
}

#[test]
fn a_name_of_the_model_never_beats_the_learner_on_another_device() {
    // The rename is earlier than the name, and later.
    for (renamed, named) in [(3, 5), (5, 3)] {
        let (mut a, mut b, mut bucket, _) = pair();
        a.thread_rename("t-1", "My birds", at(renamed)).unwrap();
        place(&mut a, "t-1", Subject::History, None, renamed);
        name(&mut b, "t-1", "Bird migration", named);
        converge(&mut [&mut a, &mut b], &mut bucket, at(9));
        same(&mut [&mut a, &mut b], "named and renamed");
        let t = a.thread_row("t-1").unwrap();
        assert_eq!(t.title, "My birds");
        assert_eq!(t.subject, Some(Subject::History));
        assert_eq!(t.search_words.unwrap(), ["Bird migration word"]);
    }
    // Named on both: one of the two everywhere.
    let (mut a, mut b, mut bucket, _) = pair();
    name(&mut a, "t-1", "One", 3);
    name(&mut b, "t-1", "Two", 3);
    converge(&mut [&mut a, &mut b], &mut bucket, at(9));
    same(&mut [&mut a, &mut b], "named twice");
}

#[test]
fn two_devices_mark_two_steps() {
    let (mut a, mut b, mut bucket, _) = pair();
    let g = goal(&mut a, None, "Exam", 3);
    converge(&mut [&mut a, &mut b], &mut bucket, at(3));
    mark(&mut a, &g.id, "a", Some(true), None, 4);
    mark(&mut b, &g.id, "b", None, Some("t-1"), 4);
    goal(&mut b, Some(&g.id), "Exam in June", 5);
    converge(&mut [&mut a, &mut b], &mut bucket, at(6));
    same(&mut [&mut a, &mut b], "marks");
    let g = &a.goal_list(None, at(7)).unwrap()[0];
    assert_eq!(g.name, "Exam in June");
    assert!(g.steps[0].row.known);
    assert_eq!(g.steps[1].row.thread_id.as_deref(), Some("t-1"));
    // Deleted here, marked there afterwards: the work is kept.
    a.goal_delete(&g.id, at(8)).unwrap();
    mark(&mut b, &g.id, "b", Some(true), None, 9);
    converge(&mut [&mut a, &mut b], &mut bucket, at(10));
    same(&mut [&mut a, &mut b], "kept");
    assert_eq!(a.goal_list(None, at(11)).unwrap().len(), 1);
}

#[test]
fn a_topic_opened_afresh_has_no_place() {
    let (mut a, mut b, mut bucket, f) = pair();
    let sine = lesson("t-sine", "Sine");
    a.thread_create(&sine, at(3)).unwrap();
    place(&mut a, "t-sine", Subject::Physics, Some(&f.id), 3);
    a.thread_delete("t-sine", at(4)).unwrap();
    a.thread_create(&sine, at(5)).unwrap();
    converge(&mut [&mut a, &mut b], &mut bucket, at(6));
    same(&mut [&mut a, &mut b], "afresh");
    assert_eq!(row(&mut b, "t-sine"), (Some(Subject::Mathematics), None));
}

/// The place of a ready lesson reaches a device that never opened the lesson, and one that
/// opened it on its own later: opening is not a choice of no place.
#[test]
fn a_placed_lesson_travels() {
    let (mut a, mut b, mut bucket, f) = pair();
    for (id, topic) in [("t-sine", "sine"), ("t-derivative", "derivative")] {
        let mut t = lesson(id, topic);
        t.topic = Some(topic.into());
        a.thread_create(&t, at(3)).unwrap();
        place(&mut a, id, Subject::Physics, Some(&f.id), 3);
    }
    b.thread_create(&lesson("t-sine", "sine"), at(4)).unwrap();
    converge(&mut [&mut a, &mut b], &mut bucket, at(5));
    same(&mut [&mut a, &mut b], "placed");
    let there = (Some(Subject::Physics), Some(f.id.clone()));
    for id in ["t-sine", "t-derivative"] {
        assert_eq!(row(&mut b, id), there, "{id}");
        let t = b.thread_row(id).unwrap();
        assert_eq!((t.kind, t.placed), (ThreadKind::Lesson, true));
    }
    let t = b.thread_row("t-derivative").unwrap();
    assert_eq!(t.topic.as_deref(), Some("derivative"));
    // The folder is deleted on the other device: the lessons stay under its subject.
    b.folder_delete(&f.id, at(6)).unwrap();
    converge(&mut [&mut a, &mut b], &mut bucket, at(7));
    same(&mut [&mut a, &mut b], "the folder is gone");
    assert_eq!(row(&mut a, "t-derivative"), (Some(Subject::Physics), None));
    assert!(a.thread_row("t-derivative").unwrap().placed);
}

#[test]
fn what_was_here_before_the_connection_joins() {
    let mut bucket = Bucket::new();
    let mut all: Vec<Store> = ["dev-a", "dev-b"]
        .iter()
        .map(|device| {
            let mut s = mem();
            topic(&mut s, &format!("t-{device}"), 1);
            let f = save(&mut s, None, device, Subject::Physics, 1);
            place(
                &mut s,
                &format!("t-{device}"),
                Subject::Physics,
                Some(&f.id),
                1,
            );
            goal(&mut s, None, device, 2);
            s
        })
        .collect();
    let [a, b] = &mut all[..] else { unreachable!() };
    for (s, device) in [(&mut *a, "dev-a"), (&mut *b, "dev-b")] {
        s.sync_journal_start(device, at(3)).unwrap();
        pull(s, &bucket, at(3));
        s.sync_adopt(false, at(3)).unwrap();
        push(s, &mut bucket, at(3));
    }
    converge(&mut [&mut *a, &mut *b], &mut bucket, at(4));
    same(&mut [&mut *a, &mut *b], "joined");
    assert_eq!(a.folder_list().unwrap().len(), 2);
    assert_eq!(a.goal_list(None, at(5)).unwrap().len(), 2);
    assert!(row(a, "t-dev-b").1.is_some());
}

// ------------------------------------------------------------------ other versions

#[test]
fn an_older_app_keeps_syncing_and_shows_the_places_after_its_update() {
    let dir = fresh_dir("places-older");
    let mut bucket = Bucket::new();
    let mut new = start("dev-new");
    let mut old = open(&dir, at(0));
    old.sync_journal_start("dev-old", at(0)).unwrap();
    topic(&mut new, "t-1", 1);
    let f = save(&mut new, None, "Finals", Subject::Physics, 1);
    place(&mut new, "t-1", Subject::Physics, Some(&f.id), 2);
    name(&mut new, "t-1", "Birds", 3);
    let g = goal(&mut new, None, "Exam", 3);
    converge(&mut [&mut new, &mut old], &mut bucket, at(4));
    // This is what an app of schema 10 has after the same batches (places_carry.rs ran on
    // it): the registers, and no table to show them in.
    drop(old);
    raw(&dir).execute_batch(TO_SCHEMA_10).unwrap();
    let mut old = open(&dir, at(5));
    assert_eq!(old.migration().from, 10);
    same(&mut [&mut new, &mut old], "after the update");
    // The update is no change: nothing is sent, and nothing of the others is taken back.
    assert_eq!(old.sync_waiting_out().unwrap(), 0);
    old.thread_pin("t-1", true, at(6)).unwrap();
    mark(&mut old, &g.id, "a", Some(true), None, 6);
    converge(&mut [&mut new, &mut old], &mut bucket, at(7));
    same(&mut [&mut new, &mut old], "and on");
    assert_eq!(row(&mut new, "t-1").1, Some(f.id));
    // Once: the next open does nothing.
    drop(old);
    let mut old = open(&dir, at(8));
    same(&mut [&mut new, &mut old], "reopened");
}

fn send(s: &mut Store, seq: u64, events: Vec<(&str, &str, &str, Value)>) -> Result<(), StoreError> {
    let events = events
        .into_iter()
        .zip(1..)
        .map(|((kind, id, field, value), n)| Event::Field {
            kind: kind.into(),
            id: id.into(),
            field: field.into(),
            hlc: Hlc::new(at(60).0 + i64::try_from(seq).unwrap(), n, "dev-far"),
            value,
        })
        .collect();
    let batch = Batch {
        v: 1,
        device: "dev-far".into(),
        seq,
        events,
    };
    let key = format!("ops/dev-far/{seq}");
    s.sync_apply_batch("dev-far", seq, &key, batch, at(70))
        .map(|_| ())
}

/// The value of a register as this device passes it on.
fn kept(s: &mut Store, of: &str, of_field: &str) -> Value {
    let all = s.sync_snapshot(1).unwrap().events;
    let found = all.into_iter().find_map(|e| match e {
        Event::Field {
            id, field, value, ..
        } if id == of && field == of_field => Some(value),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no {of_field} of {of}"))
}

fn edit(s: &mut Store, id: &str, name: &str, subject: Subject, test: Option<&str>, m: i64) {
    let r = FolderSave {
        id: Some(id.into()),
        name: name.into(),
        subject,
        test_date: test.map(str::to_owned),
    };
    s.folder_save(&r, at(m)).unwrap();
}

/// Invariant: a field a later build wrote in its own form is written over only when the
/// learner changes that very field. Whatever else is edited here, it is passed on as it came.
#[test]
fn an_edit_of_a_folder_keeps_the_fields_of_a_later_build() {
    let (mut a, _, _, f) = pair();
    let date = json!({"from": "2027-01-01"});
    let title = json!({"en": "Finals", "ru": "Экзамен"});
    let id = f.id.as_str();
    let events = vec![
        ("folder", id, "test_date", date.clone()),
        ("folder", id, "name", title.clone()),
        ("folder", id, "subject", json!("chemistry")),
    ];
    send(&mut a, 1, events).unwrap();
    // The date is not shown, the old name stands in for the new one, and what can be read
    // is taken: otherwise the next edit would send the old subject back.
    let now = a.folder_list().unwrap()[0].clone();
    assert_eq!(
        (now.name.as_str(), now.subject, now.test_date),
        ("Finals", Subject::Chemistry, None)
    );
    edit(&mut a, id, "Finals", Subject::Biology, None, 80);
    assert_eq!(kept(&mut a, id, "subject"), json!("biology"));
    assert_eq!(kept(&mut a, id, "test_date"), date);
    assert_eq!(kept(&mut a, id, "name"), title);
    edit(&mut a, id, "Near", Subject::Biology, None, 81);
    assert_eq!(kept(&mut a, id, "name"), json!("Near"));
    assert_eq!(kept(&mut a, id, "test_date"), date);
    edit(&mut a, id, "Near", Subject::Biology, Some("2027-02-01"), 82);
    assert_eq!(kept(&mut a, id, "test_date"), json!("2027-02-01"));
    // A date that is none is kept like one of another form.
    let (mut a, _, _, f) = pair();
    let id = f.id.as_str();
    let none = json!("2027-02-30");
    send(&mut a, 1, vec![("folder", id, "test_date", none.clone())]).unwrap();
    assert_eq!(a.folder_list().unwrap()[0].test_date, None);
    edit(&mut a, id, "Near", Subject::Physics, None, 80);
    assert_eq!(kept(&mut a, id, "test_date"), none);
}

#[test]
fn an_edit_of_a_topic_keeps_the_fields_of_a_later_build() {
    let (mut a, _, _, f) = pair();
    let label = json!({"subject": "physics", "words": {"en": ["bird"]}});
    let spot = json!({"path": ["school", "biology"]});
    let events = vec![
        ("thread", "t-1", "label", label.clone()),
        ("thread", "t-1", "place", spot.clone()),
    ];
    send(&mut a, 1, events).unwrap();
    a.thread_pin("t-1", true, at(80)).unwrap();
    a.thread_rename("t-1", "Mine", at(81)).unwrap();
    assert_eq!(kept(&mut a, "t-1", "label"), label);
    assert_eq!(kept(&mut a, "t-1", "place"), spot);
    // It has a name already, only not one this build can show: the model is not asked.
    assert_eq!(a.label_source("t-1").unwrap(), Err(LabelSkip::Labelled));
    let l = Label {
        title: "Birds".into(),
        subject: Subject::Biology,
        words: Vec::new(),
    };
    let refused = a.label_store("t-1", &l, at(82)).unwrap();
    assert_eq!(refused.unwrap_err(), LabelSkip::Labelled);
    assert_eq!(kept(&mut a, "t-1", "label"), label);
    // The learner chooses a place: that field and no other.
    place(&mut a, "t-1", Subject::Physics, Some(&f.id), 83);
    let chosen = json!({"subject": "physics", "folder_id": f.id});
    assert_eq!(kept(&mut a, "t-1", "place"), chosen);
    assert_eq!(kept(&mut a, "t-1", "label"), label);
}

#[test]
fn a_topic_opened_afresh_has_no_place_of_a_later_build() {
    let mut a = start("dev-a");
    a.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    let spot = json!({"path": ["school"]});
    send(&mut a, 1, vec![("thread", "t-sine", "place", spot.clone())]).unwrap();
    a.thread_pin("t-sine", true, at(80)).unwrap();
    assert_eq!(kept(&mut a, "t-sine", "place"), spot);
    a.thread_delete("t-sine", at(81)).unwrap();
    a.thread_create(&lesson("t-sine", "Sine"), at(82)).unwrap();
    assert_eq!(kept(&mut a, "t-sine", "place"), Value::Null);
    place(&mut a, "t-sine", Subject::Physics, None, 83);
    let chosen = json!({"subject": "physics", "folder_id": null});
    assert_eq!(kept(&mut a, "t-sine", "place"), chosen);
}

#[test]
fn an_edit_of_a_goal_keeps_the_fields_of_a_later_build() {
    let (mut a, _, _, _) = pair();
    let g = goal(&mut a, None, "Exam", 5);
    let id = g.id.as_str();
    let steps = json!([{"id": "a", "title": "A", "about": "", "minutes": 20, "requires": [], "kind": "lab"}]);
    let about = json!({"en": "about"});
    let half = json!({"at": 1});
    let far = |field: &'static str, v: &Value| ("goal", id, field, v.clone());
    let events = vec![
        far("steps", &steps),
        far("about", &about),
        far("known:b", &half),
        far("thread:b", &half),
        far("folder", &half),
        far("subject", &json!("biology")),
    ];
    send(&mut a, 1, events).unwrap();
    let kept_all = |a: &mut Store, fields: &[(&str, &Value)]| {
        for (field, v) in fields {
            assert_eq!(kept(a, id, field), **v, "{field}");
        }
    };
    let now = a.goal_list(None, at(80)).unwrap()[0].clone();
    assert_eq!((now.subject, now.steps.len()), (Subject::Biology, 2));
    mark(&mut a, id, "a", Some(true), Some("t-1"), 81);
    assert_eq!(kept(&mut a, id, "known:a"), json!(true));
    let rest = [
        ("about", &about),
        ("known:b", &half),
        ("thread:b", &half),
        ("folder", &half),
    ];
    kept_all(&mut a, &rest);
    kept_all(&mut a, &[("steps", &steps)]);
    // Renamed with the same steps: they are not what changed.
    goal(&mut a, Some(id), "Finals", 82);
    assert_eq!(kept(&mut a, id, "name"), json!("Finals"));
    assert_eq!(kept(&mut a, id, "subject"), json!("physics"));
    kept_all(&mut a, &rest);
    kept_all(&mut a, &[("steps", &steps)]);
    // The learner gave the goal other steps, and took a mark back.
    let mut draft = GoalDraft {
        name: "Finals".into(),
        about: String::new(),
        subject: Subject::Physics,
        steps: now.steps.iter().map(|s| s.row.step.clone()).collect(),
    };
    draft.steps.truncate(1);
    let r = GoalSave {
        id: Some(id.into()),
        draft: draft.clone(),
        folder_id: None,
        day_start_utc: None,
    };
    a.goal_save(&r, at(83)).unwrap();
    assert_eq!(kept(&mut a, id, "steps"), json!(draft.steps));
    kept_all(&mut a, &rest);
}

#[test]
fn a_place_waits_for_its_folder_and_a_later_value_is_kept() {
    let (mut a, _, _, f) = pair();
    let place = json!({"subject": "history", "folder_id": "f-far"});
    send(&mut a, 1, vec![("thread", "t-1", "place", place)]).unwrap();
    // The folder is not here: no folder, and the subject of the place.
    assert_eq!(row(&mut a, "t-1"), (Some(Subject::History), None));
    let created = at(1).0;
    let far = |field: &'static str, v: Value| ("folder", "f-far", field, v);
    send(
        &mut a,
        2,
        vec![far("created", json!(created)), far("name", json!("Far"))],
    )
    .unwrap();
    assert_eq!(
        a.folder_list().unwrap().len(),
        1,
        "without a subject: not yet"
    );
    // A subject and a date of a later build.
    let later = json!({"from": "2027-01-01"});
    let events = vec![
        far("subject", json!("astronomy")),
        far("test_date", later.clone()),
    ];
    send(&mut a, 3, events).unwrap();
    let place = (Some(Subject::Other), Some("f-far".to_owned()));
    assert_eq!(row(&mut a, "t-1"), place);
    let shown = a
        .folder_list()
        .unwrap()
        .into_iter()
        .find(|x| x.id == "f-far");
    let shown = shown.unwrap();
    assert_eq!((shown.subject, shown.test_date), (Subject::Other, None));
    // A new name here leaves the subject of the later build alone.
    let r = FolderSave {
        id: Some("f-far".into()),
        name: "Near".into(),
        subject: Subject::Other,
        test_date: None,
    };
    a.folder_save(&r, at(80)).unwrap();
    assert_eq!(kept(&mut a, "f-far", "name"), json!("Near"));
    assert_eq!(kept(&mut a, "f-far", "subject"), json!("astronomy"));
    assert_eq!(kept(&mut a, "f-far", "test_date"), later);
    // Values that make no sense are not shown and do not stop the sync.
    let before = a.folder_list().unwrap();
    let nonsense = vec![
        ("folder", "f-1", "created", json!(created)),
        ("folder", "f-1", "subject", json!("physics")),
        ("folder", "f-1", "name", json!("a\u{0}b")),
        ("goal", "g-1", "created", json!(created)),
        ("goal", "g-1", "name", json!("Loop")),
        ("goal", "g-1", "subject", json!("physics")),
        (
            "goal",
            "g-1",
            "steps",
            json!([{"id": "a", "title": "A", "about": "", "minutes": 20, "requires": ["a"]}]),
        ),
        (
            "thread",
            "t-1",
            "label",
            json!({"subject": "physics", "words": ["w", "x", "W"]}),
        ),
    ];
    send(&mut a, 4, nonsense).unwrap();
    assert_eq!(a.folder_list().unwrap(), before);
    assert!(a.goal_list(None, at(81)).unwrap().is_empty());
    assert_eq!(a.thread_row("t-1").unwrap().search_words, None);
    // What is no value of a register at all is refused, whole.
    for (id, field, v) in [
        ("bad id", "name", json!("x")),
        ("f-2", "deleted", json!(false)),
        ("f-2", "name", json!("x".repeat(70_000))),
    ] {
        assert!(send(&mut a, 5, vec![("folder", id, field, v)]).is_err());
    }
    assert!(a.folder_list().unwrap().iter().any(|x| x.id == f.id));
}

// ------------------------------------------------------------------ random histories

/// A small generator: the runs are the same every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from(self.0 >> 33).unwrap() % n
    }
}

fn act(s: &mut Store, d: &mut Dice, m: i64) {
    let folders = s.folder_list().unwrap();
    let threads = s.thread_rows(true).unwrap();
    let goals = s.goal_list(None, at(m)).unwrap();
    let subject = Subject::ALL[d.roll(9)];
    let folder = (!folders.is_empty()).then(|| folders[d.roll(folders.len())].id.clone());
    let thread = (!threads.is_empty()).then(|| threads[d.roll(threads.len())].id.clone());
    let goal_id = (!goals.is_empty()).then(|| goals[d.roll(goals.len())].id.clone());
    let word = format!("n{m}");
    match (d.roll(12), folder, thread, goal_id) {
        (0, ..) => {
            save(s, None, &word, subject, m);
        }
        (1, Some(f), ..) => {
            save(s, Some(&f), &word, subject, m);
        }
        (2, Some(f), ..) => s.folder_delete(&f, at(m)).unwrap(),
        (3..=5, f, Some(t), _) => {
            let f = f.filter(|_| d.roll(4) > 0);
            place(s, &t, subject, f.as_deref(), m);
        }
        (6, _, Some(t), _) if s.label_source(&t).unwrap().is_ok() => name(s, &t, &word, m),
        (7, _, Some(t), _) => {
            s.thread_rename(&t, &word, at(m)).unwrap();
        }
        (8, _, Some(t), _) => s.thread_delete(&t, at(m)).unwrap(),
        (9, .., g) => {
            goal(s, g.as_deref(), &word, m);
        }
        (10, _, t, Some(g)) => {
            let step = ["a", "b"][d.roll(2)];
            mark(s, &g, step, Some(d.roll(2) == 0), t.as_deref(), m);
        }
        (11, .., Some(g)) => s.goal_delete(&g, at(m)).unwrap(),
        _ => topic(s, &format!("t-{m}-{}", d.roll(1000)), m),
    }
}

#[test]
fn random_histories_of_three_devices_end_alike() {
    for seed in 0..60 {
        let mut d = Dice(seed * 7919 + 17);
        let mut bucket = Bucket::new();
        let mut all = ["dev-a", "dev-b", "dev-c"].map(start);
        for m in 1..60 {
            let who = d.roll(3);
            // The clocks of the devices are apart.
            act(&mut all[who], &mut d, m + 7 * i64::try_from(who).unwrap());
            if d.roll(4) == 0 {
                let who = d.roll(3);
                push(&mut all[who], &mut bucket, at(m));
                let who = d.roll(3);
                pull(&mut all[who], &bucket, at(m));
            }
        }
        let [a, b, c] = &mut all;
        converge(&mut [&mut *a, &mut *b, &mut *c], &mut bucket, at(100));
        same(&mut [&mut *a, &mut *b, &mut *c], &format!("seed {seed}"));
        let text = a.export_json(at(100)).unwrap();
        Store::stage_restore(&text, at(100)).unwrap();
        let mut fresh = start("dev-d");
        fresh
            .sync_apply_snapshot(b.sync_snapshot(1).unwrap(), at(101))
            .unwrap();
        same(
            &mut [&mut *a, &mut fresh],
            &format!("snapshot, seed {seed}"),
        );
    }
}
