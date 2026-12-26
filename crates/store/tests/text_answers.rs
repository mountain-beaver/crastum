//! Typed text answers in the store: a near miss records nothing, two devices share the
//! cards, and an app from before them stops at them instead of leaving them out.

mod common;

use std::collections::BTreeSet;

use atlas_core::answer::{Answer, AnswerError, NearMiss};
use atlas_core::assessment::AssessmentKind;
use atlas_core::model::{Mode, UtcMillis};
use atlas_core::pack::{CheckOptions, Pack};
use atlas_core::session::SessionError;
use atlas_store::export::{self, RestoreMode};
use atlas_store::sync::{
    BATCH_VERSION, Batch, PLAIN_BATCH_VERSION, Snapshot, TYPED_BATCH_VERSION, parse_plain,
};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

fn text(s: &str) -> Answer {
    Answer::Text { text: s.into() }
}

fn practice() -> Pack {
    let pack = json!({
        "schema": 2, "id": "gen.dativ", "rev": 1, "locale": "de", "title": "Dativ",
        "goals": ["mann"],
        "tasks": [{"id": "mann", "title": "Artikel", "prompt": "Ich helfe ___ Mann.",
                   "hint": "helfen takes the dative.",
                   "answer": {"kind": "text", "accept": ["dem"], "alt": ["den", "der"],
                              "say": "the article", "lang": "de"}}]
    })
    .to_string();
    Pack::parse_with(&pack, &CheckOptions::PRACTICE).unwrap()
}

fn save(s: &mut Store) {
    let p = practice();
    let record = json!({"pack_id": p.id().as_str(), "rev": 1, "digest": p.digest(),
                        "generated": true, "placement": null});
    s.practice_save(&p, &record.to_string(), "t-1", at(0))
        .unwrap();
}

fn lesson_on(s: &mut Store, session: &str) {
    s.thread_create(&own("t-1", "Dativ"), at(0)).unwrap();
    save(s);
    s.session_begin_aside("t-1", session, ("gen.dativ", 1), "mann", at(1))
        .unwrap();
}

fn not_asked(e: StoreError) -> NearMiss {
    match e {
        StoreError::Session {
            cause:
                SessionError::InvalidAnswer {
                    error: AnswerError::NotAsked { why },
                },
        } => why,
        other => panic!("{other:?}"),
    }
}

fn review_of(s: &mut Store, event: &str, given: &str, now: UtcMillis) -> ReviewAnswerRequest {
    let queue = s.review_queue(None, None, now).unwrap();
    let item = &queue.items[0];
    ReviewAnswerRequest {
        pack_id: item.item.pack.as_str().into(),
        pack_rev: item.pack_rev,
        task_id: item.item.task.as_str().into(),
        kind: item.item.kind,
        client_event: event.into(),
        answer: text(given),
        evidence: None,
        variant: 0,
    }
}

/// When the only card is due.
fn due(s: &mut Store, now: UtcMillis) -> UtcMillis {
    let queue = s.review_queue(None, None, now).unwrap();
    queue.next_due_utc.expect("a card")
}

#[test]
fn a_near_miss_writes_nothing_in_a_lesson_or_in_review() {
    let mut s = mem();
    lesson_on(&mut s, "s-1");
    let before = s.export_json(at(2)).unwrap();
    for given in ["den", "der.", "den"] {
        let e = s
            .attempt_submit("s-1", "e-1", text(given), at(2))
            .unwrap_err();
        assert_eq!(not_asked(e), NearMiss::Other);
    }
    assert_eq!(s.export_json(at(2)).unwrap(), before, "nothing was written");

    let r = s.attempt_submit("s-1", "e-1", text("Dem."), at(3)).unwrap();
    assert_eq!((r.receipt.solved, r.replayed), (Some(true), false));
    let later = due(&mut s, at(3));
    let request = review_of(&mut s, "r-1", "der", later);
    let before = s.export_json(at(4)).unwrap();
    for _ in 0..2 {
        let e = s.review_answer(request.clone(), later).unwrap_err();
        assert_eq!(not_asked(e), NearMiss::Other);
    }
    assert_eq!(s.export_json(at(4)).unwrap(), before, "nothing was written");
    let queue = s.review_queue(None, None, later).unwrap();
    assert_eq!((queue.items.len(), queue.answered_today), (1, 0));
    let request = review_of(&mut s, "r-1", "dem", later);
    assert!(!s.review_answer(request.clone(), later).unwrap().replayed);
    assert!(s.review_answer(request, later).unwrap().replayed);
}

// ------------------------------------------------------------------ sync

type Bucket = Vec<(String, u64, String, Vec<u8>)>;

fn start(id: &str) -> Store {
    let mut s = mem();
    s.sync_journal_start(id, at(0)).unwrap();
    s.sync_adopt(false, at(0)).unwrap();
    s
}

fn push(s: &mut Store, b: &mut Bucket, now: UtcMillis) {
    while let Some(x) = s.sync_next_batch(now, |_, p| Ok(p.to_vec())).unwrap() {
        let device = s.sync_position().unwrap().unwrap().device;
        s.sync_batch_sent(x.seq, now).unwrap();
        b.push((device, x.seq, x.key, x.bytes));
    }
}

fn pull(s: &mut Store, b: &Bucket, device: &str, now: UtcMillis) {
    for (d, seq, key, bytes) in b.iter().filter(|x| x.0 == device) {
        let batch: Batch = parse_plain(bytes).unwrap();
        s.sync_apply_batch(d, *seq, key, batch, now).unwrap();
    }
}

/// The version each batch of `device` was written as: all an older app reads first. It
/// takes versions up to 1 and stops at anything later, keeping its place.
fn versions(b: &Bucket, device: &str) -> Vec<u64> {
    b.iter()
        .filter(|x| x.0 == device)
        .map(|x| {
            serde_json::from_slice::<Value>(&x.3).unwrap()["v"]
                .as_u64()
                .unwrap()
        })
        .collect()
}

fn old_app_reads(v: u64) -> bool {
    v <= 1
}

#[test]
fn two_devices_share_a_text_task_and_its_review() {
    let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
    lesson_on(&mut a, "s-1");
    a.attempt_submit("s-1", "e-1", text("dem"), at(2)).unwrap();
    push(&mut a, &mut k, at(3));
    pull(&mut b, &k, "a", at(4));
    assert_eq!(b.sync_waiting_in().unwrap(), 0);
    assert_eq!(
        b.generated_get("gen.dativ").unwrap().0.digest(),
        practice().digest()
    );
    let later = due(&mut b, at(4));
    assert_eq!(due(&mut a, at(4)), later);

    let request = review_of(&mut b, "r-1", "dem", later);
    b.review_answer(request, later).unwrap();
    push(&mut b, &mut k, later);
    pull(&mut a, &k, "b", later);
    assert_eq!(a.sync_waiting_in().unwrap(), 0);
    assert!(a.review_queue(None, None, later).unwrap().items.is_empty());
    assert_eq!(due(&mut a, later), due(&mut b, later));

    // Every batch with such content says so; an older app takes none of them.
    for device in ["a", "b"] {
        let v = versions(&k, device);
        assert!(
            !v.is_empty() && v.iter().all(|&v| !old_app_reads(v)),
            "{v:?}"
        );
    }
    let snapshot = a.sync_snapshot(1).unwrap();
    assert_eq!(snapshot.v, TYPED_BATCH_VERSION);
    let bytes = serde_json::to_vec(&snapshot).unwrap();
    let mut c = start("c");
    c.sync_apply_snapshot(parse_plain::<Snapshot>(&bytes).unwrap(), later)
        .unwrap();
    assert!(c.generated_get("gen.dativ").is_ok());
}

#[test]
fn everything_else_keeps_the_version_older_apps_read() {
    let (mut a, mut k) = (start("a"), Bucket::new());
    a.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    // The hint of this session is a text shown to the learner, not a typed answer.
    a.session_begin(
        "t-sine",
        "s-1",
        ("atlas.sine", 1),
        "sine-30",
        Mode::Guided,
        7,
        at(2),
    )
    .unwrap();
    a.hint_request("s-1", "h-1", at(3)).unwrap();
    // Words that look like the wire form are only words.
    a.message_append(
        &NewMessage {
            id: "m-1".into(),
            thread_id: "t-sine".into(),
            kind: MessageKind::Learner,
            body: r#"{"answer":{"kind":"text","text":"x"}}"#.into(),
            attachment: None,
            status: MessageStatus::Complete,
        },
        at(4),
    )
    .unwrap();
    a.attempt_submit(
        "s-1",
        "e-1",
        answer(json!({"kind":"numeric","value":0.5})),
        at(5),
    )
    .unwrap();
    push(&mut a, &mut k, at(6));
    let v = versions(&k, "a");
    assert!(!v.is_empty() && v.iter().all(|&v| v == u64::from(PLAIN_BATCH_VERSION)));
    assert_eq!(a.sync_snapshot(1).unwrap().v, PLAIN_BATCH_VERSION);

    // A later version than this build knows is still refused as newer.
    let mut next: Value = serde_json::from_slice(&k[0].3).unwrap();
    next["v"] = json!(BATCH_VERSION + 1);
    let e = parse_plain::<Batch>(next.to_string().as_bytes()).unwrap_err();
    assert!(matches!(
        e,
        StoreError::NewerBackup {
            found: 4,
            supported: BATCH_VERSION
        }
    ));
    next["v"] = json!(0);
    let batch: Batch = parse_plain(next.to_string().as_bytes()).unwrap();
    let mut b = start("b");
    let e = b.sync_apply_batch("a", k[0].1, &k[0].2, batch, at(7));
    assert!(e.is_err());
}

#[test]
fn the_pack_alone_already_needs_the_newer_reader() {
    let (mut a, mut k) = (start("a"), Bucket::new());
    a.thread_create(&own("t-1", "Dativ"), at(0)).unwrap();
    save(&mut a);
    push(&mut a, &mut k, at(1));
    let v = versions(&k, "a");
    let typed: BTreeSet<u64> = v.into_iter().collect();
    assert!(typed.contains(&u64::from(TYPED_BATCH_VERSION)), "{typed:?}");
}

// ------------------------------------------------------------------ backup

fn version_of(backup: &str) -> u64 {
    serde_json::from_str::<Value>(backup).unwrap()["version"]
        .as_u64()
        .unwrap()
}

#[test]
fn a_backup_with_typed_answers_is_version_5_and_restores() {
    let mut a = mem();
    lesson_on(&mut a, "s-1");
    a.attempt_submit("s-1", "e-1", text("dem"), at(2)).unwrap();
    a.run_start(
        "r-1",
        Some("t-1"),
        AssessmentKind::Exam,
        ("gen.dativ", 1),
        1,
        at(3),
    )
    .unwrap();
    let e = a.run_answer("r-1", text("den"), at(4)).unwrap_err();
    assert!(e.to_string().len() < 200 && !e.to_string().contains("den."));
    a.run_answer("r-1", text("dem"), at(4)).unwrap();
    let backup = a.export_json(at(5)).unwrap();
    assert_eq!(version_of(&backup), u64::from(export::TYPED_EXPORT_VERSION));
    assert_eq!(version_of(&backup), 5);

    let mut b = mem();
    let staged = Store::stage_restore(&backup, at(6)).unwrap();
    let token = b.restore_preview(&staged).unwrap().token;
    b.restore(&staged, RestoreMode::Merge, &token, at(6))
        .unwrap();
    let again = b.export_json(at(5)).unwrap();
    let data = |s: &str| serde_json::from_str::<Value>(s).unwrap()["data"].clone();
    assert_eq!(data(&again), data(&backup));
    assert_eq!(version_of(&again), 5);
}

#[test]
fn a_backup_without_them_stays_version_4_and_restores() {
    let mut a = mem();
    populate(&mut a);
    let backup = a.export_json(at(20)).unwrap();
    assert_eq!(version_of(&backup), u64::from(export::PLAIN_EXPORT_VERSION));
    assert_eq!(version_of(&backup), 4);
    Store::stage_restore(&backup, at(21)).unwrap();
    // Old answers are written as they were.
    for wire in [
        r#"{"kind":"expression","text":"2x+1"}"#,
        r#"{"kind":"numeric","value":0.5}"#,
        r#"{"kind":"choice","key":"a"}"#,
    ] {
        let read: Answer = serde_json::from_str(wire).unwrap();
        assert_eq!(serde_json::to_string(&read).unwrap(), wire);
    }
}
