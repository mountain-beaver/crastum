//! D-113 through the store: a miss is back the next local day as another version of the
//! task, whatever the session did after it, on every device and after every restore. The
//! invariant: one session moves the memory once, and the date it sets is the date the
//! learner gets.

mod common;

use atlas_core::answer::Answer;
use atlas_core::model::{Mode, UtcMillis};
use atlas_core::pack::{CheckOptions, Pack};
use atlas_core::review::{Grade, ReviewScheduler, ReviewState};
use atlas_core::schedule::Fsrs;
use atlas_store::export::{ExportReview, KeptAttempt, RestoreMode};
use atlas_store::sync::{Batch, Snapshot, parse_plain};
use atlas_store::*;
use common::*;
use serde::Deserialize;
use serde_json::{Value, json};

const HOUR: i64 = 60;
/// The learner's midnight, in minutes from [`T0`] (09:00 UTC): 22:00 UTC, two hours east.
const DAY: i64 = -11 * HOUR;

fn int(v: i64) -> Answer {
    answer(json!({"kind": "integer", "value": v}))
}

/// "Half of 10?" with two more versions.
fn varied() -> Pack {
    let task = |prompt: &str, value: i64| {
        json!({"prompt": prompt, "hint": format!("Halve it: {prompt}"),
               "answer": {"kind": "integer", "value": value},
               "misconceptions": [{"tag": "double", "repair": format!("Doubled: {prompt}"),
                                   "answers": [value * 4]}]})
    };
    let mut base = task("Half of 10?", 5);
    base["id"] = json!("half");
    base["title"] = json!("Half");
    base["variants"] = json!([task("Half of 12?", 6), task("Half of 14?", 7)]);
    pack("gen.half", base)
}

/// One task without variants.
fn plain() -> Pack {
    pack(
        "gen.sum",
        json!({"id": "half", "title": "Sum", "prompt": "2+3?", "hint": "Count.",
               "answer": {"kind": "integer", "value": 5}}),
    )
}

fn pack(id: &str, task: Value) -> Pack {
    let text = json!({"schema": 2, "id": id, "rev": 1, "locale": "en", "title": "T",
                      "goals": [task["id"]], "tasks": [task]});
    Pack::parse_with(&text.to_string(), &CheckOptions::PRACTICE).unwrap()
}

fn topic(s: &mut Store, p: &Pack) {
    if s.thread_list(true).unwrap().is_empty() {
        s.thread_create(&own("t-1", "Halves"), at(0)).unwrap();
    }
    let record = json!({"pack_id": p.id().as_str(), "rev": 1, "digest": p.digest(),
                        "generated": true, "placement": null});
    s.practice_save(p, &record.to_string(), "t-1", at(0))
        .unwrap();
}

fn begin(s: &mut Store, p: &Pack, session: &str, minute: i64) -> SessionOpened {
    s.session_begin_aside("t-1", session, (p.id().as_str(), 1), "half", at(minute))
        .unwrap()
}

fn send(s: &mut Store, session: &str, event: &str, v: i64, minute: i64) -> SubmitOutcome {
    s.attempt_submit(session, event, int(v), at(minute))
        .unwrap()
}

/// Opens the solution the way the screen does.
fn open_solution(s: &mut Store, session: &str, minute: i64) {
    s.hint_request(session, "h-1", at(minute)).unwrap();
    s.solution_offer(session, at(minute)).unwrap();
    s.solution_confirm(session, "open", at(minute)).unwrap();
}

fn queue(s: &mut Store, day: i64, minute: i64) -> ReviewQueueView {
    s.review_queue(None, Some(at(day)), at(minute)).unwrap()
}

fn request(e: &ReviewQueueEntry, event: &str, v: i64) -> ReviewAnswerRequest {
    ReviewAnswerRequest {
        pack_id: e.item.pack.as_str().into(),
        pack_rev: e.pack_rev,
        task_id: e.item.task.as_str().into(),
        kind: e.item.kind,
        client_event: event.into(),
        answer: int(v),
        evidence: None,
        variant: e.variant,
    }
}

fn data(s: &mut Store) -> Value {
    let text = s.export_json(at(0)).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["data"].clone()
}

fn cards(s: &mut Store) -> Vec<ExportReview> {
    serde_json::from_value(data(s)["reviews"].clone()).unwrap()
}

fn memory(s: &mut Store) -> ReviewState {
    serde_json::from_value(cards(s).remove(0).memory).unwrap()
}

fn restored(backup: &str) -> Store {
    let mut b = mem();
    let staged = Store::stage_restore(backup, at(6)).unwrap();
    let token = b.restore_preview(&staged).unwrap().token;
    b.restore(&staged, RestoreMode::Merge, &token, at(6))
        .unwrap();
    b
}

// ---------------------------------------------------------------- one device

#[test]
fn a_miss_is_back_tomorrow_as_another_version_each_time() {
    let mut s = mem();
    let p = varied();
    topic(&mut s, &p);
    let opened = begin(&mut s, &p, "s-1", 1);
    assert_eq!(opened.task.prompt, "Half of 10?");
    assert!(opened.task.varies, "the screen may promise other numbers");
    // Missed at 21:00, corrected at once.
    let evening = DAY + 21 * HOUR;
    send(&mut s, "s-1", "e-1", 9, evening);
    let card = memory(&mut s);
    assert!(
        send(&mut s, "s-1", "e-2", 5, evening + 1)
            .receipt
            .solved
            .unwrap()
    );
    assert_eq!(
        memory(&mut s),
        card,
        "the correction writes no second review"
    );
    assert!(queue(&mut s, DAY, DAY + 24 * HOUR - 1).items.is_empty());

    // At 9:00 the next day, twelve hours later, it is there with other numbers.
    let next = DAY + 24 * HOUR;
    let q = queue(&mut s, next, next + 9 * HOUR);
    assert_eq!((q.items.len(), q.items[0].variant), (1, 1));
    let shown = serde_json::to_string(&q).unwrap();
    assert!(shown.contains("Half of 12?") && shown.contains("\"varies\":true"));
    for hidden in [
        "Half of 10?",
        "Half of 14?",
        "Halve it",
        "Doubled",
        "variants",
    ] {
        assert!(!shown.contains(hidden), "{hidden}");
    }
    // Yesterday's answer is wrong today, and the receipt speaks about today's version.
    let now = next + 9 * HOUR;
    let wrong = s
        .review_answer(request(&q.items[0], "r-1", 24), at(now))
        .unwrap();
    assert!(!wrong.receipt.correct && wrong.receipt.explanation == "Halve it: Half of 12?");
    assert_eq!(
        wrong.receipt.misconception.unwrap().repair,
        "Doubled: Half of 12?"
    );
    assert!(queue(&mut s, next, next + 20 * HOUR).items.is_empty());

    let third = next + 24 * HOUR;
    let q = queue(&mut s, third, third + 9 * HOUR);
    assert_eq!(
        (q.items[0].variant, q.items[0].task_view.prompt.as_str()),
        (2, "Half of 14?")
    );
    let right = s
        .review_answer(request(&q.items[0], "r-2", 7), at(third + 9 * HOUR))
        .unwrap();
    assert!(right.receipt.correct);
    // Round to the task itself.
    let far = third + 40 * 24 * HOUR;
    assert_eq!(queue(&mut s, far, far + 1).items[0].variant, 0);
    // A lesson in between showed the task itself: the next one is the first variant again.
    begin(&mut s, &p, "s-2", far + 2);
    send(&mut s, "s-2", "e-3", 5, far + 3);
    let later = far + 400 * 24 * HOUR;
    assert_eq!(queue(&mut s, later, later + 1).items[0].variant, 1);
}

#[test]
fn an_answer_belongs_to_the_version_it_was_sent_for() {
    let mut s = mem();
    let p = varied();
    topic(&mut s, &p);
    begin(&mut s, &p, "s-1", 1);
    send(&mut s, "s-1", "e-1", 9, 2);
    let q = s.review_queue(None, None, at(24 * HOUR)).unwrap();
    let asked = request(&q.items[0], "r-1", 6);
    let before = data(&mut s);
    // A version the task does not have is refused like an unknown task.
    for variant in [3, 4, 255] {
        let r = ReviewAnswerRequest {
            variant,
            ..asked.clone()
        };
        let e = s.review_answer(r, at(24 * HOUR)).unwrap_err();
        assert_eq!(e, StoreError::NotFound { what: "task" });
    }
    assert_eq!(data(&mut s), before);
    let first = s.review_answer(asked.clone(), at(24 * HOUR)).unwrap();
    assert!(first.receipt.correct);
    // The same delivery again, however late, replays; another version is a conflict.
    let again = s.review_answer(asked.clone(), at(90 * HOUR)).unwrap();
    assert!(again.replayed && again.receipt == first.receipt);
    let r = ReviewAnswerRequest {
        variant: 2,
        ..asked.clone()
    };
    assert_eq!(
        s.review_answer(r, at(24 * HOUR)).unwrap_err().code(),
        "conflict"
    );
    // The number is stored, and left out for the task itself.
    let answers = data(&mut s)["review_answers"].clone();
    assert_eq!(answers[0]["variant"], json!(1));
    let base = ReviewAnswerRequest {
        variant: 0,
        client_event: "r-2".into(),
        answer: int(5),
        ..asked
    };
    s.review_answer(base, at(25 * HOUR)).unwrap();
    assert!(data(&mut s)["review_answers"][1].get("variant").is_none());
    // A request written before versions existed means the task itself.
    let old = json!({"pack_id": "gen.half", "pack_rev": 1, "task_id": "half", "kind": "review",
                     "client_event": "r-3", "answer": {"kind": "integer", "value": 5}});
    assert_eq!(
        serde_json::from_value::<ReviewAnswerRequest>(old)
            .unwrap()
            .variant,
        0
    );
}

#[test]
fn a_near_answer_to_a_version_writes_nothing() {
    let text = |prompt: &str, right: &str, near: &str| {
        json!({"prompt": prompt, "hint": "Dative.",
               "answer": {"kind": "text", "accept": [right], "alt": [near], "say": "the article"}})
    };
    let mut task = text("Ich helfe ___ Mann.", "dem", "den");
    task["id"] = json!("half");
    task["title"] = json!("Artikel");
    task["variants"] = json!([text("Ich helfe ___ Frau.", "der", "die")]);
    let p = pack("gen.art", task);
    let mut s = mem();
    topic(&mut s, &p);
    begin(&mut s, &p, "s-1", 1);
    let give = |t: &str| Answer::Text { text: t.into() };
    let before = data(&mut s);
    assert!(s.attempt_submit("s-1", "e-1", give("den"), at(2)).is_err());
    assert_eq!(data(&mut s), before, "no miss, no card");
    s.attempt_submit("s-1", "e-1", give("das"), at(3)).unwrap();
    let before = data(&mut s);
    let q = s.review_queue(None, None, at(24 * HOUR)).unwrap();
    assert_eq!(q.items[0].task_view.prompt, "Ich helfe ___ Frau.");
    let mut r = request(&q.items[0], "r-1", 0);
    r.answer = give("die");
    assert!(s.review_answer(r.clone(), at(24 * HOUR)).is_err());
    assert_eq!(data(&mut s), before);
    r.answer = give("der");
    assert!(s.review_answer(r, at(24 * HOUR)).unwrap().receipt.correct);
}

#[test]
fn an_opened_solution_comes_back_without_an_attempt() {
    let dir = fresh_dir("solution");
    let mut s = open(&dir, at(0));
    let p = varied();
    topic(&mut s, &p);
    begin(&mut s, &p, "s-1", 1);
    open_solution(&mut s, "s-1", 2);
    let card = memory(&mut s);
    assert_eq!((card.last_grade, card.lapses), (Some(Grade::Assisted), 1));
    // The confirmation again changes nothing.
    s.solution_confirm("s-1", "open", at(3)).unwrap();
    assert_eq!(memory(&mut s), card);
    // It is not an answer: the inventory counts none.
    assert_eq!(s.status().unwrap().inventory.attempts, 0);
    // The card outlives its topic.
    s.thread_delete("t-1", at(4)).unwrap();
    let q = s.review_queue(None, None, at(24 * HOUR)).unwrap();
    assert_eq!(
        (q.items.len(), q.items[0].variant),
        (1, 1),
        "the task itself was seen"
    );
    // And a backup of it: an older app is told that it cannot read this one.
    let backup = s.export_json(at(5)).unwrap();
    let file: Value = serde_json::from_str(&backup).unwrap();
    assert_eq!(
        (&file["version"], &file["schema"]),
        (
            &json!(export::TYPED_EXPORT_VERSION),
            &json!(export::TYPED_SCHEMA)
        )
    );
    let kept: Vec<KeptAttempt> =
        serde_json::from_value(file["data"]["kept_attempts"].clone()).unwrap();
    assert!(kept[0].answer.is_null() && !kept[0].correct);
    let mut b = restored(&backup);
    assert_eq!(data(&mut b), file["data"]);
    // The next answer takes its place behind the card, and nothing is left over.
    s.review_answer(request(&q.items[0], "r-1", 6), at(24 * HOUR))
        .unwrap();
    drop(s);
    assert_eq!(count(&raw(&dir), "attempt"), 1);
}

#[test]
fn a_miss_and_the_solution_in_one_session_are_one_lapse() {
    let mut s = mem();
    topic(&mut s, &plain());
    begin(&mut s, &plain(), "s-1", 1);
    send(&mut s, "s-1", "e-1", 9, 2);
    let card = memory(&mut s);
    open_solution(&mut s, "s-1", 3);
    assert_eq!(memory(&mut s), card);
    assert_eq!((card.last_grade, card.lapses), (Some(Grade::NotYet), 1));
    // Another session the same day: it counts, and does not move the date.
    begin(&mut s, &plain(), "s-2", 4);
    send(&mut s, "s-2", "e-2", 5, 5);
    let after = memory(&mut s);
    assert_eq!((after.reps, after.due_utc), (2, card.due_utc));
}

#[test]
fn a_failure_in_the_middle_keeps_the_card_and_the_mark_out() {
    let mut s = mem();
    topic(&mut s, &plain());
    begin(&mut s, &plain(), "s-1", 1);
    let before = data(&mut s);
    for point in [FailPoint::AttemptInserted, FailPoint::BeforeCommit] {
        s.inject_failure(Some(point));
        assert!(s.attempt_submit("s-1", "e-1", int(9), at(2)).is_err());
        s.inject_failure(None);
        assert_eq!(data(&mut s), before);
    }
    // The retry is the first miss: no mark of the failed one is left.
    send(&mut s, "s-1", "e-1", 9, 3);
    assert_eq!(memory(&mut s).lapses, 1);
    let card = memory(&mut s);
    s.hint_request("s-1", "h-1", at(4)).unwrap();
    s.solution_offer("s-1", at(4)).unwrap();
    s.inject_failure(Some(FailPoint::BeforeCommit));
    assert!(s.solution_confirm("s-1", "open", at(5)).is_err());
    s.inject_failure(None);
    s.solution_confirm("s-1", "open", at(5)).unwrap();
    assert_eq!(memory(&mut s), card);
}

// ---------------------------------------------------------------- old data

/// A database as schema 9 left it: a card, a review answer, a finished session and an open
/// one with a miss that never moved the memory.
fn schema_9(dir: &std::path::Path) -> Vec<String> {
    let mut s = open(dir, at(0));
    topic(&mut s, &plain());
    begin(&mut s, &plain(), "s-1", 1);
    send(&mut s, "s-1", "e-1", 5, 2);
    let q = s.review_queue(None, None, at(24 * 40 * HOUR)).unwrap();
    s.review_answer(request(&q.items[0], "r-1", 5), at(24 * 40 * HOUR))
        .unwrap();
    s.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    let sine = ("atlas.sine", 1);
    s.session_begin("t-sine", "s-old", sine, "sign-210", Mode::Guided, 7, at(3))
        .unwrap();
    let wrong = answer(json!({"kind": "choice", "key": "pos"}));
    s.attempt_submit("s-old", "o-1", wrong, at(4)).unwrap();
    drop(s);
    let c = raw(dir);
    c.execute_batch(TO_SCHEMA_10).unwrap();
    c.execute_batch(
        "DELETE FROM review WHERE skill='atlas.sine/sign-210';
         DROP TABLE review_miss; ALTER TABLE review_answer DROP COLUMN variant;
         DELETE FROM schema_migration WHERE version=10; PRAGMA user_version=9;",
    )
    .unwrap();
    rows(&c)
}

/// Every stored card, attempt, answer and session, as text.
fn rows(c: &rusqlite::Connection) -> Vec<String> {
    let mut out = Vec::new();
    for sql in [
        "SELECT skill||due_utc||memory_json||last_attempt FROM review ORDER BY 1",
        "SELECT id||mode||state_json||correct||hints||submitted_utc FROM attempt ORDER BY 1",
        "SELECT client_event||attempt_id||payload_digest||grade||receipt_json||submitted_utc FROM review_answer ORDER BY 1",
        "SELECT id||snapshot||phase FROM session ORDER BY 1",
    ] {
        let mut st = c.prepare(sql).unwrap();
        out.extend(
            st.query_map([], |r| r.get::<_, String>(0))
                .unwrap()
                .map(Result::unwrap),
        );
    }
    out
}

#[test]
fn the_migration_rewrites_no_row_and_no_date() {
    let dir = fresh_dir("schema9");
    let before = schema_9(&dir);
    let mut s = open(&dir, at(50));
    assert_eq!((s.migration().from, s.migration().to), (9, SCHEMA_VERSION));
    s.review_queue(None, None, at(50)).unwrap();
    drop(s);
    let c = raw(&dir);
    assert_eq!(rows(&c), before);
    assert_eq!(count(&c, "review_miss"), 0);
    let variant: i64 = c
        .query_row("SELECT sum(variant) FROM review_answer", [], |r| r.get(0))
        .unwrap();
    assert_eq!(variant, 0);
    // The request of before the update still replays: its identity is what it was.
    let mut s = open(&dir, at(51));
    let r = ReviewAnswerRequest {
        pack_id: "gen.sum".into(),
        pack_rev: 1,
        task_id: "half".into(),
        kind: serde_json::from_value(json!("review")).unwrap(),
        client_event: "r-1".into(),
        answer: int(5),
        evidence: None,
        variant: 0,
    };
    let kinds = ["review", "delayed_transfer"].map(|k| serde_json::from_value(json!(k)).unwrap());
    let replayed = kinds.into_iter().any(|kind| {
        s.review_answer(ReviewAnswerRequest { kind, ..r.clone() }, at(52))
            .is_ok_and(|o| o.replayed)
    });
    assert!(replayed);
    // A session that missed before the update keeps the old rule when it is solved.
    let right = answer(json!({"kind": "choice", "key": "neg"}));
    s.attempt_submit("s-old", "o-2", right, at(53)).unwrap();
    assert!(
        cards(&mut s)
            .iter()
            .all(|c| c.skill != "atlas.sine/sign-210")
    );
}

// ---------------------------------------------------------------- backup

#[test]
fn a_restored_session_does_not_count_its_miss_twice() {
    let mut s = mem();
    topic(&mut s, &plain());
    begin(&mut s, &plain(), "s-1", 1);
    send(&mut s, "s-1", "e-1", 9, 2);
    let card = memory(&mut s);
    let backup = s.export_json(at(3)).unwrap();
    let file: Value = serde_json::from_str(&backup).unwrap();
    // An older app reads all of it.
    assert_eq!((&file["version"], &file["schema"]), (&json!(4), &json!(9)));
    let mut b = restored(&backup);
    assert_eq!(data(&mut b), file["data"]);
    send(&mut b, "s-1", "e-2", 5, 4);
    assert_eq!(memory(&mut b), card);
    // The same with the first sync after the restore: one line, the miss.
    let mut b = restored(&backup);
    b.sync_journal_start("b", at(5)).unwrap();
    b.sync_adopt(false, at(5)).unwrap();
    send(&mut b, "s-1", "e-2", 5, 6);
    assert_eq!(memory(&mut b), card);
    let mut k = Bucket::new();
    push(&mut b, &mut k, at(7));
    assert_eq!(lines(&k).len(), 1);
}

#[test]
fn a_backup_with_versions_round_trips_and_says_so() {
    let mut s = mem();
    let p = varied();
    topic(&mut s, &p);
    begin(&mut s, &p, "s-1", 1);
    send(&mut s, "s-1", "e-1", 9, 2);
    let q = s.review_queue(None, None, at(24 * HOUR)).unwrap();
    s.review_answer(request(&q.items[0], "r-1", 6), at(24 * HOUR))
        .unwrap();
    let backup = s.export_json(at(3)).unwrap();
    let file: Value = serde_json::from_str(&backup).unwrap();
    assert_eq!(file["version"], json!(5));
    let mut b = restored(&backup);
    assert_eq!(data(&mut b), file["data"]);
    // The number is part of what is checked: another one does not fit the answer.
    let mut broken = file.clone();
    broken["data"]["review_answers"][0]["variant"] = json!(2);
    let inner: export::ExportData = serde_json::from_value(broken["data"].clone()).unwrap();
    broken["digest"] = json!(inner.digest().unwrap());
    let staged = Store::stage_restore(&broken.to_string(), at(6)).and_then(|staged| {
        let mut c = mem();
        let token = c.restore_preview(&staged)?.token;
        c.restore(&staged, RestoreMode::Merge, &token, at(6))
            .map(|_| ())
    });
    assert_eq!(staged.unwrap_err().code(), "not_backup");
}

// ---------------------------------------------------------------- sync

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
    let at = s
        .sync_peers()
        .unwrap()
        .into_iter()
        .find(|p| p.device == device)
        .map_or(0, |p| p.seq);
    for (d, seq, key, bytes) in b.iter().filter(|x| x.0 == device && x.1 > at) {
        let batch: Batch = parse_plain(bytes).unwrap();
        s.sync_apply_batch(d, *seq, key, batch, now).unwrap();
    }
}

fn events(b: &Bucket, version: u64) -> Vec<Value> {
    b.iter()
        .map(|x| serde_json::from_slice::<Value>(&x.3).unwrap())
        .filter(|v| v["v"] == json!(version))
        .flat_map(|v| v["events"].as_array().unwrap().clone())
        .collect()
}

fn lines(b: &Bucket) -> Vec<Value> {
    let all = events(b, 1).into_iter().chain(events(b, 2));
    all.filter(|e| e["t"] == "review_log").collect()
}

#[test]
fn a_miss_travels_at_once_and_an_older_app_reads_it() {
    let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
    topic(&mut a, &plain());
    begin(&mut a, &plain(), "s-1", 1);
    send(&mut a, "s-1", "e-1", 9, 2);
    let card = memory(&mut a);
    push(&mut a, &mut k, at(3));
    // The session is still open here, and the other computer has the card already.
    pull(&mut b, &k, "a", at(4));
    assert_eq!(
        (memory(&mut b), cards(&mut b)),
        (card.clone(), cards(&mut a))
    );
    assert!(
        events(&k, 2).is_empty(),
        "nothing in it is new to an older app"
    );

    // The rest of the session adds no line, on either device.
    send(&mut a, "s-1", "e-2", 5, 5);
    push(&mut a, &mut k, at(6));
    pull(&mut b, &k, "a", at(7));
    assert_eq!(
        (memory(&mut a), memory(&mut b)),
        (card.clone(), card.clone())
    );
    assert_eq!((lines(&k).len(), events(&k, 2).len()), (1, 0));
    assert_eq!(data(&mut b)["sessions"].as_array().unwrap().len(), 1);

    old_app::reads(&events(&k, 1), &card);
}

/// What the app of version 1 does with a line: its types refuse any field they do not
/// know, its check wants an answer, and its scheduler replays the grades alone.
mod old_app {
    use super::*;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct Kept {
        pub id: String,
        pub pack: (String, u32),
        pub task: String,
        pub mode: String,
        pub answer: Answer,
        pub correct: bool,
        pub hints: u32,
        pub submitted_utc: i64,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct Line {
        t: String,
        skill: String,
        grade: Grade,
        eliminated: bool,
        kept: Kept,
    }

    pub fn reads(events: &[Value], card: &ReviewState) {
        let mut state: Option<ReviewState> = None;
        for e in events.iter().filter(|e| e["t"] == "review_log") {
            let l: Line = serde_json::from_value(e.clone()).expect("an older app reads the line");
            let at = UtcMillis(l.kept.submitted_utc);
            state = Some(Fsrs::default().review(state.as_ref(), l.grade, at));
        }
        let state = state.expect("a card");
        assert_eq!(state.due_utc, card.due_utc);
        assert_eq!((state.lapses, state.reps), (card.lapses, card.reps));
        assert_eq!(state.last_grade, card.last_grade);
    }
}

#[test]
fn what_an_older_app_cannot_read_stops_it() {
    // A task with variants.
    let (mut a, mut k) = (start("a"), Bucket::new());
    topic(&mut a, &varied());
    push(&mut a, &mut k, at(1));
    assert!(events(&k, 1).iter().all(|e| e["t"] != "pack"));
    assert!(events(&k, 2).iter().any(|e| e["t"] == "pack"));
    assert_eq!(a.sync_snapshot(1).unwrap().v, 2);
    // An opened solution behind a card; the pack itself is plain.
    let (mut a, mut k) = (start("a"), Bucket::new());
    topic(&mut a, &plain());
    begin(&mut a, &plain(), "s-1", 1);
    push(&mut a, &mut k, at(1));
    assert!(events(&k, 2).is_empty());
    open_solution(&mut a, "s-1", 2);
    push(&mut a, &mut k, at(3));
    let line = events(&k, 2)
        .into_iter()
        .find(|e| e["t"] == "review_log")
        .expect("the line");
    assert!(line["kept"]["answer"].is_null());
    // The other device has the card, and the same memory.
    let mut b = start("b");
    pull(&mut b, &k, "a", at(4));
    assert_eq!(cards(&mut b), cards(&mut a));
    // The answer of a review to a version: also alone, without its pack.
    let (mut a, mut k) = (start("a"), Bucket::new());
    topic(&mut a, &varied());
    begin(&mut a, &varied(), "s-1", 1);
    send(&mut a, "s-1", "e-1", 9, 2);
    let q = a.review_queue(None, None, at(24 * HOUR)).unwrap();
    push(&mut a, &mut k, at(3));
    k.clear();
    a.review_answer(request(&q.items[0], "r-1", 6), at(24 * HOUR))
        .unwrap();
    push(&mut a, &mut k, at(24 * HOUR));
    assert!(events(&k, 1).is_empty());
    assert!(
        events(&k, 2)
            .iter()
            .any(|e| e["record"]["variant"] == json!(1))
    );
}

#[test]
fn two_devices_that_both_reviewed_offline_agree() {
    // Both orders of arrival, and a third device that starts from a snapshot.
    let mut results = Vec::new();
    for swap in [false, true] {
        let (mut a, mut b, mut k) = (start("a"), start("b"), Bucket::new());
        let p = varied();
        topic(&mut a, &p);
        begin(&mut a, &p, "s-1", 1);
        send(&mut a, "s-1", "e-1", 9, 2);
        push(&mut a, &mut k, at(3));
        pull(&mut b, &k, "a", at(4));
        // The next day, offline: the same version on both, answered differently.
        let (qa, qb) = (
            a.review_queue(None, None, at(24 * HOUR)).unwrap(),
            b.review_queue(None, None, at(24 * HOUR)).unwrap(),
        );
        assert_eq!((qa.items[0].variant, qb.items[0].variant), (1, 1));
        a.review_answer(request(&qa.items[0], "ra", 6), at(24 * HOUR))
            .unwrap();
        b.review_answer(request(&qb.items[0], "rb", 5), at(25 * HOUR))
            .unwrap();
        // And a lesson on the second one, missed and corrected.
        begin(&mut b, &p, "s-2", 26 * HOUR);
        send(&mut b, "s-2", "e-2", 9, 26 * HOUR);
        send(&mut b, "s-2", "e-3", 5, 26 * HOUR + 1);
        push(&mut a, &mut k, at(27 * HOUR));
        push(&mut b, &mut k, at(27 * HOUR));
        let order = if swap { [1, 0] } else { [0, 1] };
        for i in order {
            match i {
                0 => pull(&mut a, &k, "b", at(28 * HOUR)),
                _ => pull(&mut b, &k, "a", at(28 * HOUR)),
            }
        }
        // Delivered again: nothing changes.
        let once = cards(&mut a);
        for (d, seq, key, bytes) in k.iter().filter(|x| x.0 == "b") {
            let batch: Batch = parse_plain(bytes).unwrap();
            let _ = a.sync_apply_batch(d, *seq, key, batch, at(29 * HOUR));
        }
        assert_eq!(cards(&mut a), once);
        assert_eq!(cards(&mut a), cards(&mut b));
        assert_eq!(
            data(&mut a)["review_answers"],
            data(&mut b)["review_answers"]
        );
        let day = at(24 * HOUR * 60);
        let next = |s: &mut Store| s.review_queue(None, None, day).unwrap().items[0].variant;
        assert_eq!(
            (next(&mut a), next(&mut b)),
            (1, 1),
            "the lesson was the last use"
        );

        let snapshot = serde_json::to_vec(&a.sync_snapshot(1).unwrap()).unwrap();
        let mut c = start("c");
        c.sync_apply_snapshot(parse_plain::<Snapshot>(&snapshot).unwrap(), at(30 * HOUR))
            .unwrap();
        assert_eq!(cards(&mut c), once);
        results.push(once);
    }
    assert_eq!(results[0], results[1]);
}

#[test]
fn a_corrected_pick_of_an_older_app_still_creates_no_card() {
    let (mut a, mut k) = (start("a"), Bucket::new());
    a.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    push(&mut a, &mut k, at(2));
    // The line an app of version 1 writes for a wrong pick and its correction.
    let line = json!({"t": "review_log", "skill": "atlas.sine/sign-210", "grade": "not_yet",
        "eliminated": true, "kept": {"id": "a-old", "pack": ["atlas.sine", 1], "task": "sign-210",
        "mode": "practice", "answer": {"kind": "choice", "key": "neg"}, "correct": true,
        "hints": 0, "submitted_utc": at(3).0}});
    let batch = json!({"v": 1, "device": "old", "seq": 1, "events": [line]});
    let batch: Batch = parse_plain(batch.to_string().as_bytes()).unwrap();
    a.sync_apply_batch("old", 1, "ops/old/1", batch, at(4))
        .unwrap();
    assert!(cards(&mut a).is_empty());
}

// ---------------------------------------------------------------- before the update

/// A backup with its data changed to what an app before D-113 wrote.
fn edited(backup: &str, change: impl FnOnce(&mut Value)) -> String {
    let mut file: Value = serde_json::from_str(backup).unwrap();
    change(&mut file["data"]);
    let inner: export::ExportData = serde_json::from_value(file["data"].clone()).unwrap();
    file["digest"] = json!(inner.digest().unwrap());
    file.to_string()
}

/// An open session with one wrong answer that an older app did not count, and a card
/// that another session wrote later.
#[test]
fn an_uncounted_miss_of_an_older_backup_counts_nothing_and_the_next_one_does() {
    let mut s = mem();
    topic(&mut s, &plain());
    begin(&mut s, &plain(), "s-1", 1);
    send(&mut s, "s-1", "e-1", 9, 2);
    begin(&mut s, &plain(), "s-2", 4);
    send(&mut s, "s-2", "e-2", 5, 5);
    let old = Fsrs::default().review(None, Grade::FirstTry, at(5));
    let backup = edited(&s.export_json(at(6)).unwrap(), |d| {
        d["reviews"][0]["memory"] = serde_json::to_value(&old).unwrap();
    });
    // Merged into a synchronized computer: the log gets the later session alone.
    let (mut b, mut k) = (start("b"), Bucket::new());
    let staged = Store::stage_restore(&backup, at(7)).unwrap();
    let token = b.restore_preview(&staged).unwrap().token;
    b.restore(&staged, RestoreMode::Merge, &token, at(7))
        .unwrap();
    assert_eq!(memory(&mut b), old);
    push(&mut b, &mut k, at(8));
    let sent: Vec<Value> = lines(&k).iter().map(|l| l["grade"].clone()).collect();
    assert_eq!(sent, [json!("first_try")]);
    // The learner opens the session again and misses again: the card comes back.
    send(&mut b, "s-1", "e-3", 8, 10);
    let card = memory(&mut b);
    assert_eq!(
        (card.last_grade, card.last_utc, card.lapses),
        (Some(Grade::NotYet), at(10), 1)
    );
}

const SINE_SKILL: &str = "sine-210";

/// What the last event of an older history was.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Last {
    Review,
    Corrected,
    Exam,
}

/// A computer of an app before D-113 with a card that held for long and was missed on the
/// last day, right after the update: nothing was synchronized yet.
fn before_the_update(last: Last) -> (Store, Vec<(Grade, UtcMillis)>) {
    let (task, right) = match last {
        Last::Corrected => ("sign-210", answer(json!({"kind": "choice", "key": "neg"}))),
        _ => (
            SINE_SKILL,
            answer(json!({"kind": "numeric", "value": -0.5})),
        ),
    };
    let wrong = match last {
        Last::Corrected => answer(json!({"kind": "choice", "key": "pos"})),
        _ => answer(json!({"kind": "numeric", "value": 0.5})),
    };
    let mut s = mem();
    s.thread_create(&lesson("t-sine", "Sine"), at(1)).unwrap();
    let open = |s: &mut Store, id: &str, mode: Mode, minute: i64| {
        s.session_begin("t-sine", id, ("atlas.sine", 1), task, mode, 1, at(minute))
            .unwrap();
    };
    let review = |s: &mut Store, event: &str, value: &Answer, minute: i64| {
        let r = json!({"pack_id": "atlas.sine", "pack_rev": 1, "task_id": task, "kind": "review",
                       "client_event": event, "answer": value});
        s.review_answer(serde_json::from_value(r).unwrap(), at(minute))
            .unwrap();
    };
    open(&mut s, "s-1", Mode::Guided, 2 * HOUR);
    s.attempt_submit("s-1", "e-1", right.clone(), at(3 * HOUR))
        .unwrap();
    let good = if last == Last::Corrected {
        Grade::WeakFirstTry
    } else {
        Grade::FirstTry
    };
    let mut history = vec![(good, at(3 * HOUR))];
    for i in 1..=8 {
        let minute = i * i * 5 * 24 * HOUR;
        review(&mut s, &format!("r-{i}"), &right, minute);
        history.push((good, at(minute)));
    }
    let end = 400 * 24 * HOUR;
    match last {
        Last::Review => review(&mut s, "r-end", &wrong, end),
        Last::Corrected => {
            open(&mut s, "s-2", Mode::Guided, end - 2);
            s.attempt_submit("s-2", "e-2", wrong, at(end - 1)).unwrap();
            s.attempt_submit("s-2", "e-3", right, at(end)).unwrap();
        }
        Last::Exam => {
            open(&mut s, "s-2", Mode::Exam, end - 1);
            s.attempt_submit("s-2", "e-2", wrong, at(end)).unwrap();
        }
    }
    history.push((Grade::NotYet, at(end)));
    let old = by_the_old_rule(&history);
    assert!(
        old.due_utc.0 > old.last_utc.0 + 24 * HOUR * 60_000,
        "{old:?}"
    );
    let backup = edited(&s.export_json(at(end)).unwrap(), |d| {
        d["reviews"][0]["memory"] = serde_json::to_value(&old).unwrap();
        if last == Last::Corrected {
            let id = d["messages"].as_array().unwrap().last().unwrap()["attempt_id"].clone();
            d["reviews"][0]["last_attempt"] = id;
        }
        for r in d["review_answers"].as_array_mut().unwrap() {
            if r["client_event"] == "r-end" {
                r["due_utc"] = json!(old.due_utc.0);
            }
        }
    });
    let b = restored(&backup);
    (b, history)
}

fn by_the_old_rule(history: &[(Grade, UtcMillis)]) -> ReviewState {
    let mut history = history.to_vec();
    history.sort_by_key(|h| h.1);
    let step = |s: Option<ReviewState>, h: &(Grade, UtcMillis)| {
        Some(Fsrs::default().review(s.as_ref(), h.0, h.1))
    };
    history.iter().fold(None, step).unwrap()
}

fn connect(s: &mut Store, id: &str, b: &mut Bucket) {
    let now = at(401 * 24 * HOUR);
    s.sync_journal_start(id, now).unwrap();
    s.sync_adopt(false, now).unwrap();
    push(s, b, now);
}

/// Two computers with histories from before the update connect for the first time. No
/// line of either is lost, and the dates the older app gave stay.
#[test]
fn histories_from_before_the_update_join_whole_and_keep_their_dates() {
    for last in [Last::Review, Last::Corrected, Last::Exam] {
        let now = at(402 * 24 * HOUR);
        let (mut a, history) = before_the_update(last);
        let old = memory(&mut a);
        assert_eq!(old, by_the_old_rule(&history));
        let mut k = Bucket::new();
        connect(&mut a, "a", &mut k);
        assert_eq!(memory(&mut a), old, "{last:?}: connecting moves no date");
        let baselines = |k: &Bucket| {
            let all = events(k, 1).into_iter().chain(events(k, 2));
            all.filter(|e| e["t"] == "review_baseline").count()
        };
        assert_eq!(baselines(&k), 0, "{last:?}: the lines explain the card");

        // The other computer has an earlier first success of the same skill.
        let mut b = mem();
        b.thread_create(&lesson("t-b", "Sine"), at(1)).unwrap();
        let (task, right, good) = match last {
            Last::Corrected => (
                "sign-210",
                json!({"kind": "choice", "key": "neg"}),
                Grade::WeakFirstTry,
            ),
            _ => (
                SINE_SKILL,
                json!({"kind": "numeric", "value": -0.5}),
                Grade::FirstTry,
            ),
        };
        b.session_begin(
            "t-b",
            "s-b",
            ("atlas.sine", 1),
            task,
            Mode::Guided,
            2,
            at(1),
        )
        .unwrap();
        b.attempt_submit("s-b", "e-b", answer(right), at(2))
            .unwrap();
        connect(&mut b, "b", &mut k);

        pull(&mut a, &k, "b", now);
        pull(&mut b, &k, "a", now);
        assert_eq!(cards(&mut a), cards(&mut b), "{last:?}");
        // The same from a snapshot, and in the other order.
        let mut c = start("c");
        pull(&mut c, &k, "b", now);
        pull(&mut c, &k, "a", now);
        assert_eq!(cards(&mut a), cards(&mut c), "{last:?}");
        let snapshot = serde_json::to_vec(&a.sync_snapshot(1).unwrap()).unwrap();
        let mut d = start("d");
        d.sync_apply_snapshot(parse_plain::<Snapshot>(&snapshot).unwrap(), now)
            .unwrap();
        assert_eq!(cards(&mut a), cards(&mut d), "{last:?}");

        let mut whole = history.clone();
        whole.push((good, at(2)));
        let mut expected = by_the_old_rule(&whole);
        let got = memory(&mut a);
        assert_eq!(got.reps, u32::try_from(whole.len()).unwrap(), "{last:?}");
        if last == Last::Exam {
            // Nothing in the line of an exam tells the older app: a line that arrives
            // later may bring the card forward, once, and never puts it off.
            assert!(got.due_utc <= expected.due_utc);
            expected.due_utc = at(401 * 24 * HOUR);
        }
        assert_eq!(got, expected, "{last:?}: the date of the older app");
    }
}

/// The answer of a review may come in a later batch than its line: then the card gets the
/// date of the older app with it.
#[test]
fn the_date_of_a_review_follows_its_answer_whenever_it_comes() {
    let (mut a, _) = before_the_update(Last::Review);
    let old = memory(&mut a);
    let mut k = Bucket::new();
    connect(&mut a, "a", &mut k);
    let all: Vec<Value> = events(&k, 1);
    let (answers, rest): (Vec<Value>, Vec<Value>) =
        all.into_iter().partition(|e| e["t"] == "review_answer");
    let mut c = start("c");
    let give = |c: &mut Store, seq: u64, events: Vec<Value>| {
        let batch = json!({"v": 1, "device": "a", "seq": seq, "events": events});
        let batch: Batch = parse_plain(batch.to_string().as_bytes()).unwrap();
        c.sync_apply_batch(
            "a",
            seq,
            &format!("ops/a/{seq}"),
            batch,
            at(402 * 24 * HOUR),
        )
        .unwrap();
        memory(c)
    };
    let first = give(&mut c, 1, rest);
    assert!(first.due_utc < old.due_utc);
    assert_eq!(give(&mut c, 2, answers.clone()), old);
    assert_eq!(give(&mut c, 3, answers), old);
}
