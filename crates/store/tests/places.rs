//! Folders, places, names, goals and test dates in the store (D-118, D-121).
//!
//! The invariant: a place, a name and a test date never write to a card, and nothing the
//! learner chose is written over by the model.

mod common;

use atlas_core::assessment::AssessmentKind;
use atlas_core::goals::{GoalDraft, NextReason, StepDraft, StepState};
use atlas_core::model::{Mode, UtcMillis};
use atlas_core::places::{Scope, Subject};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;
/// Local midnight of 2026-12-16 in Kyiv, two hours before the UTC one; `T0` is 11:00.
const MIDNIGHT: i64 = -11 * HOUR;

fn folder(s: &mut Store, name: &str, subject: Subject, test: Option<&str>) -> Folder {
    let r = FolderSave {
        id: None,
        name: name.into(),
        subject,
        test_date: test.map(str::to_owned),
    };
    s.folder_save(&r, at(1)).unwrap()
}

fn place(s: &mut Store, thread: &str, subject: Subject, folder: Option<&str>) {
    let r = ThreadPlace {
        thread_id: thread.into(),
        subject,
        folder_id: folder.map(str::to_owned),
    };
    s.thread_place(&r, at(2)).unwrap();
}

fn row(s: &mut Store, thread: &str) -> (Option<Subject>, Option<String>) {
    let t = s.thread_row(thread).unwrap();
    (t.subject, t.folder_id)
}

fn data_rev(s: &mut Store) -> u64 {
    s.status().unwrap().data_rev
}

/// A lesson on sine with one task answered, right or wrong.
fn answered(s: &mut Store, thread: &str, session: &str, right: bool, minute: i64) {
    if s.thread_row(thread).is_err() {
        s.thread_create(&lesson(thread, "Sine"), at(minute))
            .unwrap();
    }
    let sine = ("atlas.sine", 1);
    s.session_begin(
        thread,
        session,
        sine,
        "sine-30",
        Mode::Guided,
        7,
        at(minute),
    )
    .unwrap();
    let value = if right { 0.5 } else { 0.9 };
    s.attempt_submit(
        session,
        &format!("e-{session}"),
        answer(json!({"kind": "numeric", "value": value})),
        at(minute + 1),
    )
    .unwrap();
}

/// Kyiv midnight of the day `day` days after 2026-12-16.
fn midnight(day: i64) -> UtcMillis {
    at(MIDNIGHT + day * DAY)
}

fn skills(s: &mut Store, day: i64) -> Vec<SkillRow> {
    s.skill_list(Some(midnight(day)), at(day * DAY)).unwrap()
}

fn cards(s: &mut Store) -> Value {
    let file: Value = serde_json::from_str(&s.export_json(at(0)).unwrap()).unwrap();
    file["data"]["reviews"].clone()
}

fn ask(day: i64, scope: Option<Scope>, ahead: bool) -> QueueAsk {
    QueueAsk {
        limit: None,
        day_start_utc: Some(midnight(day).0),
        scope,
        ahead,
    }
}

// ------------------------------------------------------------------ migration

#[test]
fn the_migration_adds_and_rewrites_nothing() {
    let dir = fresh_dir("places-from-10");
    let mut s = open(&dir, at(0));
    populate(&mut s);
    let before = s.export_json(at(20)).unwrap();
    drop(s);
    raw(&dir).execute_batch(TO_SCHEMA_10).unwrap();
    // A failure in the middle leaves schema 10.
    assert!(Store::open_injecting(&dir, at(30), FailPoint::Migration(11)).is_err());
    let v: i64 = raw(&dir)
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, 10);
    let mut s = open(&dir, at(31));
    assert_eq!((s.migration().from, s.migration().to), (10, SCHEMA_VERSION));
    assert!(s.migration().backup.is_some());
    // The same bytes, version and digest included: nothing changed and nothing is in the
    // way of an older app.
    assert_eq!(s.export_json(at(20)).unwrap(), before);
    // An own topic has no subject yet; a lesson knows its own.
    assert_eq!(row(&mut s, "t-own"), (None, None));
    assert_eq!(row(&mut s, "t-sine"), (Some(Subject::Mathematics), None));
    assert_eq!(s.thread_row("t-own").unwrap().search_words, None);
    assert!(s.folder_list().unwrap().is_empty());
}

// ------------------------------------------------------------------ folders

#[test]
fn a_folder_decides_the_subject_and_leaves_its_topics() {
    let mut s = mem();
    for id in ["t-1", "t-2"] {
        s.thread_create(&own(id, id), at(0)).unwrap();
    }
    let updated = s.thread_row("t-1").unwrap().updated_utc;
    let f = folder(&mut s, "Finals", Subject::Physics, None);
    place(&mut s, "t-1", Subject::Biology, Some(&f.id));
    let id = Some(f.id.clone());
    assert_eq!(row(&mut s, "t-1"), (Some(Subject::Physics), id.clone()));
    // Moving the folder moves the topic. A topic elsewhere stays.
    let mut change = FolderSave {
        id: id.clone(),
        name: "Finals".into(),
        subject: Subject::Chemistry,
        test_date: Some("2027-01-20".into()),
    };
    s.folder_save(&change, at(3)).unwrap();
    assert_eq!(row(&mut s, "t-1"), (Some(Subject::Chemistry), id));
    assert_eq!(row(&mut s, "t-2"), (None, None));
    // The same again writes nothing; a place is not activity.
    let rev = data_rev(&mut s);
    s.folder_save(&change, at(4)).unwrap();
    place(&mut s, "t-1", Subject::Other, Some(&f.id));
    assert_eq!(data_rev(&mut s), rev);
    assert_eq!(s.thread_row("t-1").unwrap().updated_utc, updated);
    // Deleted: the topic stays where it was seen.
    s.folder_delete(&f.id, at(5)).unwrap();
    assert_eq!(row(&mut s, "t-1"), (Some(Subject::Chemistry), None));
    assert!(s.folder_list().unwrap().is_empty());
    for r in [
        s.folder_delete(&f.id, at(6)).map(|_| ()),
        s.folder_save(&change, at(6)).map(|_| ()),
        s.thread_place(
            &ThreadPlace {
                thread_id: "t-2".into(),
                subject: Subject::Other,
                folder_id: Some(f.id.clone()),
            },
            at(6),
        ),
    ] {
        assert_eq!(r.unwrap_err(), StoreError::NotFound { what: "folder" });
    }
    change.id = None;
    change.name = "x".repeat(61);
    assert_eq!(s.folder_save(&change, at(7)).unwrap_err().code(), "invalid");
}

/// The place of a ready lesson moves where it is listed and what its skills belong to, and
/// nothing else of it.
#[test]
fn a_ready_lesson_can_be_placed() {
    let mut s = mem();
    answered(&mut s, "t-sine", "s-1", true, 0);
    let mut lesson = lesson("t-derivative", "The derivative as slope");
    lesson.topic = Some("derivative".into());
    s.thread_create(&lesson, at(0)).unwrap();
    // Unplaced: the subject of its pack.
    for id in ["t-sine", "t-derivative"] {
        assert_eq!(row(&mut s, id), (Some(Subject::Mathematics), None));
        assert!(!s.thread_row(id).unwrap().placed);
    }
    let before = (s.thread_row("t-sine").unwrap(), cards(&mut s));
    let f = folder(&mut s, "Exam", Subject::Physics, Some("2027-01-20"));
    place(&mut s, "t-sine", Subject::Other, Some(&f.id));
    let mut there = s.thread_row("t-sine").unwrap();
    assert!(there.placed);
    assert_eq!(
        (there.subject, there.folder_id.take()),
        (Some(Subject::Physics), Some(f.id.clone()))
    );
    (there.placed, there.subject) = (false, before.0.subject);
    assert_eq!((there, cards(&mut s)), before);
    // Its skills went with it, and the folder can be reviewed on its own.
    let homes = |s: &mut Store| -> Vec<(Subject, Option<String>)> {
        let rows = skills(s, 0).into_iter();
        rows.map(|k| (k.subject, k.folder_id)).collect()
    };
    assert_eq!(homes(&mut s), [(Subject::Physics, Some(f.id.clone()))]);
    let scope = Scope::Folder {
        folder_id: f.id.clone(),
    };
    let early = s
        .review_queue_in(&ask(1, Some(scope), true), at(DAY))
        .unwrap();
    assert_eq!(early.items.len(), 1);
    // The folder goes: the lesson and its skills stay under the subject they had in it.
    s.folder_delete(&f.id, at(3)).unwrap();
    assert_eq!(row(&mut s, "t-sine"), (Some(Subject::Physics), None));
    assert!(s.thread_row("t-sine").unwrap().placed);
    assert_eq!(homes(&mut s), [(Subject::Physics, None)]);
    // Under its own subject it is placed too.
    place(&mut s, "t-derivative", Subject::Mathematics, None);
    assert!(s.thread_row("t-derivative").unwrap().placed);
    assert_eq!(
        row(&mut s, "t-derivative"),
        (Some(Subject::Mathematics), None)
    );
}

/// A backup without any other place is of version 6 for a placed lesson alone, so an app
/// without places refuses it instead of losing the place.
#[test]
fn a_backup_of_a_placed_lesson_is_of_the_version_with_places() {
    let mut a = mem();
    answered(&mut a, "t-sine", "s-1", true, 0);
    assert_eq!(version(&a.export_json(at(9)).unwrap()).0, json!(4));
    place(&mut a, "t-sine", Subject::Mathematics, None);
    let text = a.export_json(at(9)).unwrap();
    assert_eq!(
        version(&text),
        (json!(6), json!(atlas_store::export::PLACES_SCHEMA))
    );
    let staged = Store::stage_restore(&text, at(10)).unwrap();
    for mode in [RestoreMode::Replace, RestoreMode::Merge] {
        let mut b = mem();
        let token = b.restore_preview(&staged).unwrap().token;
        b.restore(&staged, mode, &token, at(11)).unwrap();
        assert_eq!(b.thread_rows(true).unwrap(), a.thread_rows(true).unwrap());
        assert!(b.thread_row("t-sine").unwrap().placed);
    }
}

#[test]
fn a_failure_in_the_middle_changes_no_place() {
    let mut s = mem();
    s.thread_create(&own("t-1", "t-1"), at(0)).unwrap();
    let f = folder(&mut s, "Finals", Subject::Physics, None);
    s.inject_failure(Some(FailPoint::BeforeCommit));
    let r = ThreadPlace {
        thread_id: "t-1".into(),
        subject: Subject::Physics,
        folder_id: Some(f.id.clone()),
    };
    assert!(s.thread_place(&r, at(2)).is_err());
    assert!(s.folder_delete(&f.id, at(2)).is_err());
    s.inject_failure(None);
    assert_eq!(row(&mut s, "t-1"), (None, None));
    assert_eq!(s.folder_list().unwrap(), [f]);
}

// ------------------------------------------------------------------ names

fn say(s: &mut Store, thread: &str, id: &str, kind: MessageKind, body: &str, done: bool) {
    let status = if done {
        MessageStatus::Complete
    } else {
        MessageStatus::Interrupted
    };
    let m = NewMessage {
        id: id.into(),
        thread_id: thread.into(),
        kind,
        body: body.into(),
        attachment: None,
        status,
    };
    s.message_append(&m, at(1)).unwrap();
}

fn label(title: &str) -> Label {
    Label {
        title: title.into(),
        subject: Subject::Biology,
        words: vec!["птицы".into(), "bird migration".into()],
    }
}

/// An own topic with its first question and a complete reply, titled as the page does it.
fn topic(s: &mut Store, id: &str) {
    s.thread_create(&own(id, "why do birds fly south?"), at(0))
        .unwrap();
    let ask = " why do  birds fly south? ";
    say(s, id, &format!("{id}-a"), MessageKind::Learner, ask, true);
    say(s, id, &format!("{id}-b"), MessageKind::Tutor, "Food.", true);
}

#[test]
fn a_topic_is_named_once_after_its_first_complete_reply() {
    let mut s = mem();
    s.thread_create(&own("t-1", "Why?"), at(0)).unwrap();
    assert_eq!(s.label_source("t-1").unwrap(), Err(LabelSkip::NoReply));
    say(&mut s, "t-1", "m-1", MessageKind::Learner, "Why?", true);
    say(&mut s, "t-1", "m-2", MessageKind::Tutor, "Bec", false);
    assert_eq!(s.label_source("t-1").unwrap(), Err(LabelSkip::NoReply));
    say(&mut s, "t-1", "m-3", MessageKind::Learner, "Go on", true);
    say(&mut s, "t-1", "m-4", MessageKind::Tutor, "Because.", true);
    let source = s.label_source("t-1").unwrap().unwrap();
    assert_eq!((&*source.question, &*source.reply), ("Why?", "Because."));

    let t = s
        .label_store("t-1", &label("Bird migration"), at(5))
        .unwrap();
    let t = t.unwrap();
    assert_eq!(t.title, "Bird migration");
    assert_eq!(t.subject, Some(Subject::Biology));
    assert_eq!(t.search_words.unwrap().len(), 2);
    assert_eq!(t.updated_utc, at(1).0, "a name is not activity");
    // Once, and the same on a repeated delivery.
    let rev = data_rev(&mut s);
    assert_eq!(s.label_source("t-1").unwrap(), Err(LabelSkip::Labelled));
    let again = s.label_store("t-1", &label("Other"), at(6)).unwrap();
    assert_eq!(again, Err(LabelSkip::Labelled));
    assert_eq!(data_rev(&mut s), rev);
    s.thread_create(&lesson("t-2", "Sine"), at(1)).unwrap();
    assert_eq!(s.label_source("t-2").unwrap(), Err(LabelSkip::BuiltIn));
}

#[test]
fn the_model_never_beats_the_learner() {
    let mut s = mem();
    topic(&mut s, "t-1");
    // Renamed and placed while the model was answering.
    s.thread_rename("t-1", "My birds", at(3)).unwrap();
    place(&mut s, "t-1", Subject::History, None);
    let t = s
        .label_store("t-1", &label("Bird migration"), at(4))
        .unwrap();
    let t = t.unwrap();
    assert_eq!(t.title, "My birds");
    assert_eq!(t.subject, Some(Subject::History));
    assert!(
        t.search_words.is_some(),
        "the words are of use all the same"
    );
    // The other way round.
    topic(&mut s, "t-2");
    let named = s
        .label_store("t-2", &label("Bird migration"), at(4))
        .unwrap();
    assert_eq!(named.unwrap().subject, Some(Subject::Biology));
    let f = folder(&mut s, "Trips", Subject::History, None);
    place(&mut s, "t-2", Subject::Other, Some(&f.id));
    assert_eq!(row(&mut s, "t-2"), (Some(Subject::History), Some(f.id)));
    // Hostile values are refused whole.
    topic(&mut s, "t-3");
    for bad in [
        Label {
            title: "a\u{0}b".into(),
            ..label("x")
        },
        Label {
            words: vec!["w".into(); 2],
            ..label("x")
        },
        Label {
            words: vec!["w".repeat(41)],
            ..label("x")
        },
    ] {
        assert_eq!(
            s.label_store("t-3", &bad, at(5)).unwrap_err().code(),
            "invalid"
        );
    }
    assert_eq!(row(&mut s, "t-3"), (None, None));
}

// ------------------------------------------------------------------ queue

#[test]
fn the_queue_follows_the_test_date_and_the_scope() {
    let mut s = mem();
    answered(&mut s, "t-sine", "s-1", true, 0);
    let stored = cards(&mut s);
    let usual = skills(&mut s, 0)[0].clone();
    assert_eq!((usual.due, usual.firm), (false, 2));
    assert_eq!(usual.thread_id.as_deref(), Some("t-sine"));
    let days = (usual.due_utc - at(1).0) / (DAY * 60_000);
    assert!(days >= 2, "the fixture needs a few days, got {days}");

    let f = folder(&mut s, "Finals", Subject::Physics, Some("2026-12-18"));
    let of = |f: &Folder| {
        Some(Scope::Folder {
            folder_id: f.id.clone(),
        })
    };
    let subject = |subject| Some(Scope::Subject { subject });
    let n = |s: &mut Store, day: i64, scope: Option<Scope>, ahead: bool| {
        let q = s.review_queue_in(&ask(day, scope, ahead), at(day * DAY));
        q.unwrap().items.len()
    };
    // Not in the folder yet: the date says nothing to it.
    assert_eq!(n(&mut s, 1, None, false), 0);
    place(&mut s, "t-sine", Subject::Physics, Some(&f.id));
    let shown = skills(&mut s, 0)[0].clone();
    assert_eq!(shown.due_utc, midnight(1).0 + HOUR * 60_000);
    assert!(shown.due_utc < usual.due_utc);
    assert_eq!(shown.folder_id.as_ref(), Some(&f.id));
    assert_eq!(n(&mut s, 0, None, false), 0);
    for scope in [None, of(&f), subject(Subject::Physics)] {
        assert_eq!(n(&mut s, 1, scope, false), 1);
    }
    for other in [Subject::Mathematics, Subject::Other] {
        assert_eq!(n(&mut s, 1, subject(other), false), 0);
    }
    assert!(skills(&mut s, 1)[0].due, "the list agrees with the queue");
    // Moved, taken away, and the folder deleted: the usual date each time.
    let save = |test: Option<&str>| FolderSave {
        id: Some(f.id.clone()),
        name: "Finals".into(),
        subject: Subject::Physics,
        test_date: test.map(str::to_owned),
    };
    for test in [Some("2027-06-01"), Some("2026-12-01"), None] {
        s.folder_save(&save(test), at(5)).unwrap();
        assert_eq!(skills(&mut s, 0)[0].due_utc, usual.due_utc, "{test:?}");
    }
    s.folder_save(&save(Some("2026-12-18")), at(5)).unwrap();
    s.folder_delete(&f.id, at(6)).unwrap();
    let row = skills(&mut s, 0)[0].clone();
    assert_eq!(row.due_utc, usual.due_utc);
    assert_eq!((row.subject, row.folder_id), (Subject::Physics, None));
    let gone = s.review_queue_in(&ask(1, of(&f), false), at(DAY));
    assert_eq!(gone.unwrap_err(), StoreError::NotFound { what: "folder" });
    assert_eq!(cards(&mut s), stored, "no card was touched");
}

#[test]
fn practice_ahead_is_answered_like_any_review() {
    let mut s = mem();
    answered(&mut s, "t-sine", "s-1", true, 0);
    let day = |s: &mut Store, ahead| s.review_queue_in(&ask(1, None, ahead), at(DAY)).unwrap();
    assert_eq!(day(&mut s, false).items.len(), 0);
    let q = day(&mut s, true);
    assert_eq!((q.items.len(), q.held_back), (1, 0));
    let i = &q.items[0];
    assert_eq!(serde_json::to_value(i).unwrap()["reason"], "ahead");
    let r = ReviewAnswerRequest {
        pack_id: i.item.pack.as_str().into(),
        pack_rev: i.pack_rev,
        task_id: i.item.task.as_str().into(),
        kind: i.item.kind,
        client_event: "r-1".into(),
        answer: answer(json!({"kind": "numeric", "value": 0.5})),
        evidence: None,
        variant: i.variant,
    };
    let done = s.review_answer(r.clone(), at(DAY + 1)).unwrap();
    assert!(done.receipt.correct);
    assert!(s.review_answer(r, at(DAY + 2)).unwrap().replayed);
    // Right on a second day: it holds, and today it is not offered again.
    assert_eq!(skills(&mut s, 1)[0].firm, 3);
    let row = |s: &mut Store, day| skills(s, day)[0].clone();
    assert!(!row(&mut s, 1).ready, "answered today: nothing to practise");
    assert!(
        !row(&mut s, 2).due && row(&mut s, 2).ready,
        "the next day it can go ahead"
    );
    let q = day(&mut s, true);
    assert_eq!((q.items.len(), q.answered_today), (0, 1));
    let elsewhere = Some(Scope::Subject {
        subject: Subject::Other,
    });
    let q = s
        .review_queue_in(&ask(1, elsewhere, true), at(DAY))
        .unwrap();
    assert_eq!(q.answered_today, 0, "the counts follow the scope");
}

// ------------------------------------------------------------------ goals

fn step(id: &str, requires: &[&str]) -> StepDraft {
    StepDraft {
        id: id.into(),
        title: format!("Step {id}"),
        about: "say what it means".into(),
        minutes: 30,
        requires: requires.iter().map(|r| (*r).to_owned()).collect(),
    }
}

fn save(id: Option<&str>, steps: Vec<StepDraft>, folder: Option<&str>) -> GoalSave {
    GoalSave {
        id: id.map(str::to_owned),
        draft: GoalDraft {
            name: "Trigonometry".into(),
            about: String::new(),
            subject: Subject::Mathematics,
            steps,
        },
        folder_id: folder.map(str::to_owned),
        day_start_utc: Some(midnight(0).0),
    }
}

fn mark(goal: &str, step: &str, v: Value) -> GoalStepUpdate {
    let mut r = json!({"goal_id": goal, "step_id": step, "day_start_utc": midnight(0).0});
    for (k, x) in v.as_object().unwrap() {
        r[k] = x.clone();
    }
    serde_json::from_value(r).unwrap()
}

fn states(g: &Goal) -> Vec<StepState> {
    g.steps.iter().map(|s| s.state).collect()
}

#[test]
fn a_goal_follows_the_topics_of_its_steps() {
    use StepState::*;
    let mut s = mem();
    let steps = vec![step("a", &[]), step("b", &["a"]), step("c", &["b"])];
    let g = s.goal_save(&save(None, steps, None), at(1)).unwrap();
    assert_eq!(states(&g), [Next, Planned, Planned]);
    assert_eq!(g.reason, Some(NextReason::Order));
    let g = s.goal_step(&mark(&g.id, "a", json!({"known": true})), at(2));
    let g = g.unwrap();
    assert_eq!(states(&g), [Settled, Next, Planned]);
    // A lesson with a wrong answer.
    answered(&mut s, "t-sine", "s-1", false, 3);
    let tie = |t: Value| mark(&g.id, "b", json!({"thread_id": t}));
    let g = s.goal_step(&tie(json!("t-sine")), at(5)).unwrap();
    // The task has no variant, so today nothing can be done about the miss: the plan goes on.
    assert_eq!(states(&g), [Settled, Learning, Next]);
    assert_eq!(g.reason, Some(NextReason::Order));
    // The next day its review is due, and the plan calls the slip.
    let day = &s
        .goal_list(Some(midnight(1)), at(MIDNIGHT + DAY + DAY / 2))
        .unwrap()[0];
    assert_eq!(states(day), [Settled, Next, Planned]);
    assert_eq!(day.reason, Some(NextReason::Gap));
    assert!(g.steps[0].row.known, "another mark leaves this one");
    // Another route keeps the marks by step; the same one writes nothing.
    let rev = data_rev(&mut s);
    let same = vec![step("a", &[]), step("b", &["a"]), step("c", &["b"])];
    let again = s.goal_save(&save(Some(&g.id), same, None), at(6)).unwrap();
    assert_eq!((again, data_rev(&mut s)), (g.clone(), rev));
    let other = vec![step("b", &[]), step("d", &[])];
    let g = s.goal_save(&save(Some(&g.id), other, None), at(6)).unwrap();
    assert_eq!(g.steps[0].row.thread_id.as_deref(), Some("t-sine"));
    // The topic goes: the step reads as not begun.
    s.thread_delete("t-sine", at(7)).unwrap();
    let list = s.goal_list(Some(midnight(0)), at(8)).unwrap();
    assert_eq!(list[0].steps[0].row.thread_id, None);
    assert_eq!(states(&list[0]), [Next, Planned]);
    assert_eq!(list[0].reason, Some(NextReason::Order));

    let missing = s.goal_step(&tie(json!("t-nobody")), at(9)).unwrap_err();
    assert_eq!(missing, StoreError::NotFound { what: "thread" });
    let e = s.goal_step(&mark(&g.id, "zz", json!({})), at(9));
    assert_eq!(e.unwrap_err(), StoreError::NotFound { what: "step" });
    let round = vec![step("a", &["b"]), step("b", &["a"])];
    assert!(s.goal_save(&save(None, round, None), at(9)).is_err());
    s.goal_delete(&g.id, at(10)).unwrap();
    let e = s.goal_delete(&g.id, at(11)).unwrap_err();
    assert_eq!(e, StoreError::NotFound { what: "goal" });
    assert!(s.goal_list(None, at(12)).unwrap().is_empty());
}

#[test]
fn a_step_settles_after_right_answers_on_two_days() {
    let mut s = mem();
    answered(&mut s, "t-sine", "s-1", true, 0);
    let g = s
        .goal_save(&save(None, vec![step("a", &[])], None), at(3))
        .unwrap();
    let tie = mark(&g.id, "a", json!({"thread_id": "t-sine"}));
    let g = s.goal_step(&tie, at(4)).unwrap();
    // One right answer, however clean, settles nothing. It is not asked again today either.
    assert_eq!(states(&g), [StepState::Learning]);
    assert_eq!(g.reason, None);
    answered(&mut s, "t-sine", "s-2", true, 10);
    let on = |s: &mut Store, day: i64| {
        let l = s
            .goal_list(Some(midnight(day)), at(day * DAY + 20))
            .unwrap();
        states(&l[0])
    };
    assert_eq!(on(&mut s, 0), [StepState::Learning]);
    answered(&mut s, "t-sine", "s-3", true, DAY);
    assert_eq!(on(&mut s, 1), [StepState::Settled]);
    // Months later it is due, and what follows it is not taken back.
    let l = s.goal_list(Some(midnight(90)), at(90 * DAY)).unwrap();
    assert_eq!(states(&l[0]), [StepState::Review]);
    assert_eq!(l[0].reason, None);
}

#[test]
fn a_goal_in_a_folder_takes_its_subject() {
    let mut s = mem();
    let f = folder(&mut s, "Finals", Subject::Physics, None);
    let g = s
        .goal_save(&save(None, vec![step("a", &[])], Some(&f.id)), at(1))
        .unwrap();
    assert_eq!(
        (g.subject, g.folder_id),
        (Subject::Physics, Some(f.id.clone()))
    );
    s.folder_delete(&f.id, at(2)).unwrap();
    let g = &s.goal_list(None, at(3)).unwrap()[0];
    assert_eq!((g.subject, &g.folder_id), (Subject::Physics, &None));
}

// ------------------------------------------------------------------ memory

#[test]
fn the_tutor_sees_the_topics_of_the_same_subject_after_its_own() {
    let mut s = mem();
    s.thread_create(&own("t-1", "t-1"), at(0)).unwrap();
    answered(&mut s, "t-sine", "s-1", false, 1);
    let missed = |s: &mut Store| s.thread_memory("t-1", 6).unwrap().missed.len();
    assert_eq!(missed(&mut s), 0);
    place(&mut s, "t-1", Subject::Physics, None);
    assert_eq!(missed(&mut s), 0);
    place(&mut s, "t-1", Subject::Mathematics, None);
    assert_eq!(missed(&mut s), 1);
    // `other` is no subject: what lies there has nothing in common.
    for t in ["t-1", "t-sine"] {
        place(&mut s, t, Subject::Other, None);
    }
    assert_eq!(missed(&mut s), 0);
}

/// Answers every item of a run and ends it.
fn finish(s: &mut Store, run: &str, minute: i64) {
    let mut now = s.run_status(run).unwrap();
    while now.cursor < now.total {
        now = s.run_answer(run, any_answer_for(&now), at(minute)).unwrap();
    }
    s.run_finish(run, at(minute)).unwrap();
}

/// Invariant: what is asked right now is not told to a model, from whichever topic it is
/// asked. Afterwards the misses are seen again.
#[test]
fn the_tutor_sees_nothing_of_a_topic_under_a_solo_task_or_a_check() {
    let mut s = mem();
    s.thread_create(&own("t-1", "t-1"), at(0)).unwrap();
    place(&mut s, "t-1", Subject::Mathematics, None);
    answered(&mut s, "t-sine", "s-1", false, 1);
    let missed = |s: &mut Store| s.thread_memory("t-1", 6).unwrap().missed.len();
    let begin = |s: &mut Store, id: &str, mode: Mode, minute: i64| {
        let sine = ("atlas.sine", 1);
        s.session_begin("t-sine", id, sine, "sine-30", mode, 7, at(minute))
            .unwrap();
    };
    assert_eq!(missed(&mut s), 1);
    begin(&mut s, "s-2", Mode::Solo, 3);
    assert_eq!(missed(&mut s), 0);
    // A wrong answer leaves the task open.
    let wrong = answer(json!({"kind": "numeric", "value": 0.9}));
    s.attempt_submit("s-2", "e-s-2", wrong, at(4)).unwrap();
    assert_eq!(missed(&mut s), 0);
    // The topic itself still has its own memory: its chat has its own gate.
    assert_eq!(s.thread_memory("t-sine", 6).unwrap().missed.len(), 1);
    // The learner left it for a guided task.
    begin(&mut s, "s-3", Mode::Guided, 5);
    assert_eq!(missed(&mut s), 1);

    // A check in the topic, a mixed one started nowhere, and an exam that was discarded.
    let kind = AssessmentKind::QuickCheck;
    s.run_start("r-1", Some("t-sine"), kind, ("atlas.sine", 1), 3, at(6))
        .unwrap();
    assert_eq!(missed(&mut s), 0);
    finish(&mut s, "r-1", 7);
    assert_eq!(missed(&mut s), 1);
    let packs = [
        ("atlas.parabola".to_owned(), 1),
        ("atlas.sine".to_owned(), 1),
    ];
    s.mixed_check_start("r-2", None, kind, &packs, Some(1), 3, at(8))
        .unwrap();
    assert_eq!(missed(&mut s), 0);
    finish(&mut s, "r-2", 9);
    assert_eq!(missed(&mut s), 1);
    let exam = AssessmentKind::Exam;
    s.run_start("r-3", Some("t-sine"), exam, ("atlas.sine", 1), 3, at(10))
        .unwrap();
    assert_eq!(missed(&mut s), 0);
    let mut view = state("t-sine", 9, "", "", 0);
    view.view = json!({"discarded": ["r-3"]});
    s.thread_state_save(&view, at(11)).unwrap();
    assert_eq!(missed(&mut s), 1);
}

// ------------------------------------------------------------------ backup

fn version(text: &str) -> (Value, Value) {
    let f: Value = serde_json::from_str(text).unwrap();
    (f["version"].clone(), f["schema"].clone())
}

fn full(s: &mut Store) {
    topic(s, "t-1");
    answered(s, "t-sine", "s-1", true, 0);
    let f = folder(s, "Finals", Subject::Physics, Some("2027-01-20"));
    let gone = folder(s, "Gone", Subject::Economics, None);
    place(s, "t-sine", Subject::Physics, Some(&f.id));
    place(s, "t-1", Subject::Economics, Some(&gone.id));
    s.folder_delete(&gone.id, at(3)).unwrap();
    let _ = s
        .label_store("t-1", &label("Bird migration"), at(4))
        .unwrap();
    let steps = vec![step("a", &[]), step("b", &["a"])];
    let g = s.goal_save(&save(None, steps, Some(&f.id)), at(5)).unwrap();
    let tie = json!({"known": true, "thread_id": "t-1"});
    s.goal_step(&mark(&g.id, "a", tie), at(6)).unwrap();
}

#[test]
fn a_backup_carries_places_and_an_older_app_is_told() {
    let mut a = mem();
    topic(&mut a, "t-1");
    // Without places it is written as before.
    assert_eq!(
        version(&a.export_json(at(9)).unwrap()),
        (json!(4), json!(9))
    );
    let mut a = mem();
    full(&mut a);
    let text = a.export_json(at(9)).unwrap();
    assert_eq!(
        version(&text),
        (json!(6), json!(atlas_store::export::PLACES_SCHEMA))
    );
    let staged = Store::stage_restore(&text, at(10)).unwrap();
    let mut b = mem();
    let p = b.restore_preview(&staged).unwrap();
    assert_eq!((p.incoming.folders, p.merge_adds.goals), (1, 1));
    b.restore(&staged, RestoreMode::Replace, &p.token, at(11))
        .unwrap();
    assert_eq!(b.export_json(at(9)).unwrap(), text);
    assert_eq!(row(&mut b, "t-1"), (Some(Subject::Economics), None));
    assert_eq!(b.thread_rows(true).unwrap(), a.thread_rows(true).unwrap());
    // A replace with an older backup leaves nothing of the places behind.
    let mut old = mem();
    topic(&mut old, "t-1");
    let staged = Store::stage_restore(&old.export_json(at(9)).unwrap(), at(12)).unwrap();
    let token = b.restore_preview(&staged).unwrap().token;
    b.restore(&staged, RestoreMode::Replace, &token, at(13))
        .unwrap();
    assert!(b.folder_list().unwrap().is_empty());
    assert!(b.goal_list(None, at(14)).unwrap().is_empty());
    assert_eq!(row(&mut b, "t-1"), (None, None));
}

#[test]
fn a_merge_adds_what_is_missing_and_names_what_differs() {
    let mut a = mem();
    full(&mut a);
    let staged = Store::stage_restore(&a.export_json(at(9)).unwrap(), at(9)).unwrap();
    let f = a.folder_list().unwrap()[0].clone();
    // Empty here: everything comes, and a second time nothing does.
    let mut b = mem();
    for changed in [true, false] {
        let token = b.restore_preview(&staged).unwrap().token;
        let r = b.restore(&staged, RestoreMode::Merge, &token, at(10));
        assert_eq!(r.unwrap().changed, changed);
    }
    assert_eq!(b.export_json(at(9)).unwrap(), a.export_json(at(9)).unwrap());
    // Changed here: it stays, and the preview says so.
    let mut change = FolderSave {
        id: Some(f.id.clone()),
        name: "Mine".into(),
        subject: f.subject,
        test_date: None,
    };
    b.folder_save(&change, at(11)).unwrap();
    place(&mut b, "t-1", Subject::History, None);
    let p = b.restore_preview(&staged).unwrap();
    assert_eq!(p.conflicts.folders, std::slice::from_ref(&f.id));
    assert_eq!(p.conflicts.threads, ["t-1"]);
    assert_eq!(p.conflicts.total, 2);
    // Deleted here: a merge brings the folder back, and its topic is in it again.
    change.name = f.name.clone();
    b.folder_delete(&f.id, at(12)).unwrap();
    let token = b.restore_preview(&staged).unwrap().token;
    b.restore(&staged, RestoreMode::Merge, &token, at(13))
        .unwrap();
    assert_eq!(b.folder_list().unwrap(), std::slice::from_ref(&f));
    assert_eq!(row(&mut b, "t-sine").1, Some(f.id));
}

#[test]
fn a_damaged_backup_is_refused_whole() {
    let mut a = mem();
    full(&mut a);
    let good: Value = serde_json::from_str(&a.export_json(at(9)).unwrap()).unwrap();
    let stage = |change: &dyn Fn(&mut Value)| {
        let mut file: export::ExportFile = serde_json::from_value(good.clone()).unwrap();
        let mut places = serde_json::to_value(&file.data.places).unwrap();
        change(&mut places);
        let Ok(changed) = serde_json::from_value(places) else {
            return Err("form");
        };
        file.data.places = changed;
        file.digest = file.data.digest().unwrap();
        let text = serde_json::to_string(&file).unwrap();
        Store::stage_restore(&text, at(10)).map_err(|e| e.code())?;
        Ok(())
    };
    assert_eq!(stage(&|_| {}), Ok(()));
    assert_eq!(
        stage(&|p| p["folders"][0]["subject"] = json!("magic")),
        Err("form")
    );
    let refused: [&dyn Fn(&mut Value); 7] = [
        &|p| p["folders"][0]["test_date"] = json!("20 January"),
        &|p| p["folders"][0]["name"] = json!("x".repeat(61)),
        &|p| {
            let f = p["folders"][0].clone();
            p["folders"].as_array_mut().unwrap().push(f);
        },
        &|p| p["threads"][0]["thread_id"] = json!("t-nobody"),
        &|p| p["threads"][0]["label"]["words"] = json!(["a", "b", "A"]),
        &|p| p["goals"][0]["steps"][0]["requires"] = json!(["b"]),
        &|p| p["goals"][0]["steps"][1]["id"] = json!("a"),
    ];
    for (i, change) in refused.into_iter().enumerate() {
        assert_eq!(stage(change), Err("not_backup"), "{i}");
    }
}
