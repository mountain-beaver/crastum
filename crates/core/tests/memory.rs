//! D-113: what was not solved today comes back tomorrow, and each time as another version.
//! The invariant: a session with a miss writes the memory exactly once, at its first miss.

use atlas_core::answer::Answer;
use atlas_core::history::{GradedReview, ReviewAnswerRecord, receipt_for};
use atlas_core::memory::{
    VariantUse, counted_miss, misses, next_variant, session_move, variant_to_show,
};
use atlas_core::model::{AttemptId, ClientEventId, Mode, PackId, SessionId, TaskId, UtcMillis};
use atlas_core::pack::{CheckOptions, Pack};
use atlas_core::pedagogy::episode::Leave;
use atlas_core::review::{DAY_MS, Grade, ReviewScheduler, ReviewState};
use atlas_core::schedule::{
    Card, Fsrs, Queue, QueueReason, QueueRequest, ReviewError, ReviewKind, due_queue, review_answer,
};
use atlas_core::session::{HintLevel, Session};
use serde_json::{Value, json};

const HOUR: i64 = 3_600_000;
const SINE: &str = include_str!("../../../packs/sine.json");

fn tid(s: &str) -> TaskId {
    TaskId::new(s).expect("id")
}

fn ev(s: &str) -> ClientEventId {
    ClientEventId::new(s).expect("id")
}

fn number(v: f64) -> Answer {
    serde_json::from_value(json!({"kind": "numeric", "value": v})).expect("answer")
}

fn begin(id: &str, mode: Mode) -> Session {
    let pack = Pack::parse(SINE).expect("pack");
    Session::begin(
        SessionId::new(id).expect("id"),
        &pack,
        &tid("sine-210"),
        mode,
        1,
    )
    .expect("session")
}

fn send(s: &mut Session, n: u32, v: f64, at: i64) {
    let id = AttemptId::new(format!("{}-a{n}", s.id().as_str())).expect("id");
    s.submit(
        ev(&format!("{}-e{n}", s.id().as_str())),
        number(v),
        id,
        UtcMillis(at),
    )
    .expect("graded");
}

/// Opens the solution: every lower level, then the confirmation.
fn open_solution(s: &mut Session, at: i64) {
    while s.next_hint() != Some(HintLevel::Solution) {
        let n = s.hints().len();
        s.hint(ev(&format!("h{n}")), UtcMillis(at), false)
            .expect("hint");
    }
    s.offer_solution(false).expect("offered");
    s.confirm_solution(ev("open"), UtcMillis(at), false)
        .expect("confirmed");
}

/// Plays a session step by step the way both hosts do and returns every memory written.
struct Host {
    fsrs: Fsrs,
    card: Option<ReviewState>,
    counted: bool,
    writes: usize,
}

impl Host {
    fn new(card: Option<ReviewState>) -> Host {
        Host {
            fsrs: Fsrs::default(),
            card,
            counted: false,
            writes: 0,
        }
    }

    fn step(&mut self, s: &Session) {
        let native = session_move(&self.fsrs, s, self.card.as_ref(), self.counted);
        if let Some(m) = native {
            self.counted |= m.miss.is_some();
            self.card = Some(m.state);
            self.writes += 1;
        }
    }
}

// ---------------------------------------------------------------- rule A

#[test]
fn the_first_miss_writes_the_memory_and_nothing_after_it_does() {
    let mut s = begin("s", Mode::Guided);
    let mut host = Host::new(None);
    send(&mut s, 1, 0.1, 10);
    host.step(&s);
    let card = host.card.clone().expect("a card at once");
    assert_eq!(
        (card.last_grade, card.lapses, card.reps),
        (Some(Grade::NotYet), 1, 1)
    );
    assert_eq!(card.due_utc, UtcMillis(10 + DAY_MS));
    assert_eq!(card.first_success_utc, None);
    // The same event again, a second miss, the correction: the memory stays.
    host.step(&s);
    send(&mut s, 2, 0.2, 20);
    host.step(&s);
    send(&mut s, 3, -0.5, 30);
    assert!(s.is_solved());
    host.step(&s);
    assert_eq!((host.card, host.writes), (Some(card), 1));
    // The session itself is graded as before: only the memory rule changed.
    assert_eq!(Grade::from_session(&s), Some(Grade::AfterRetries));
}

#[test]
fn a_miss_is_one_lapse_of_an_existing_card_and_keeps_its_clock() {
    let fsrs = Fsrs::default();
    let old = fsrs.review(None, Grade::FirstTry, UtcMillis(0));
    let mut s = begin("s", Mode::Solo);
    let mut host = Host::new(Some(old.clone()));
    send(&mut s, 1, 0.1, 5 * DAY_MS);
    host.step(&s);
    open_or_leave(&mut s);
    host.step(&s);
    let card = host.card.expect("card");
    assert_eq!(
        (card.lapses, card.reps, host.writes),
        (old.lapses + 1, old.reps + 1, 1)
    );
    assert_eq!(card.first_success_utc, old.first_success_utc);
}

fn open_or_leave(s: &mut Session) {
    s.close(ev("bye"), Leave::Skip, UtcMillis(5 * DAY_MS + 1))
        .expect("closed");
}

#[test]
fn an_opened_solution_is_a_miss_with_and_without_an_attempt() {
    let mut s = begin("s", Mode::Guided);
    let mut host = Host::new(None);
    open_solution(&mut s, 7);
    host.step(&s);
    let card = host.card.clone().expect("a card");
    assert_eq!((card.last_grade, card.lapses), (Some(Grade::Assisted), 1));
    assert_eq!((misses(&s).len(), misses(&s)[0].attempt), (1, None));
    host.step(&s);
    assert_eq!(host.writes, 1);

    // A miss and then the solution in one session: the miss is the one that counts.
    let mut s = begin("s", Mode::Guided);
    let mut host = Host::new(None);
    send(&mut s, 1, 0.1, 5);
    host.step(&s);
    open_solution(&mut s, 7);
    host.step(&s);
    assert_eq!(host.writes, 1);
    assert_eq!(host.card.expect("card").last_grade, Some(Grade::NotYet));
    assert_eq!(misses(&s).len(), 2);
}

#[test]
fn no_miss_no_change_of_the_rules() {
    // Solved at once: graded as today.
    let mut s = begin("s", Mode::Guided);
    let mut host = Host::new(None);
    send(&mut s, 1, -0.5, 10);
    host.step(&s);
    let card = host.card.expect("card");
    assert_eq!(
        card,
        Fsrs::default().review(None, Grade::FirstTry, UtcMillis(10))
    );
    // Skip or leave without a submission, a hint, an untouched session: nothing.
    for how in [Leave::Skip, Leave::Abandon] {
        let mut s = begin("s", Mode::Guided);
        let mut host = Host::new(None);
        host.step(&s);
        s.hint(ev("h"), UtcMillis(1), false).expect("hint");
        host.step(&s);
        s.close(ev("bye"), how, UtcMillis(2)).expect("closed");
        host.step(&s);
        assert_eq!(host.writes, 0);
    }
    // An exam is graded once, as before, and holds nothing.
    let mut s = begin("s", Mode::Exam);
    send(&mut s, 1, 0.1, 10);
    let card = session_review(&Fsrs::default(), &s, None).expect("card");
    assert_eq!(
        card,
        Fsrs::default().review(None, Grade::NotYet, UtcMillis(10))
    );
}

#[test]
fn practice_that_is_not_graded_and_an_untested_prediction_miss_nothing() {
    let sine = Pack::parse_with(
        include_str!("../../../packs/fixtures/sine-v3-draft.json"),
        &CheckOptions::AUTHORED,
    )
    .expect("pack");
    let play = |task: &str, key: &str| {
        let id = SessionId::new("f").expect("id");
        let mut s = Session::begin(id, &sine, &tid(task), Mode::Guided, 1).expect("session");
        let wrong = serde_json::from_value(json!({"kind": "choice", "key": key})).expect("answer");
        let id = AttemptId::new("a").expect("id");
        s.submit(ev("e"), wrong, id, UtcMillis(1)).expect("kept");
        assert!(!s.attempts()[0].correct && s.is_prediction());
        assert!(misses(&s).is_empty(), "nothing before the test");
        s.observe(ev("o"), None, UtcMillis(2)).expect("tested");
        s
    };
    let formative = play("predict-210", "above");
    assert!(formative.is_formative() && misses(&formative).is_empty());
    let graded = play("predict-160", "higher");
    assert!(!graded.is_formative());
    assert_eq!(misses(&graded).len(), 1);
}

#[test]
fn a_backup_without_marks_says_which_miss_counted() {
    let fsrs = Fsrs::default();
    let mut s = begin("s", Mode::Guided);
    send(&mut s, 1, 0.1, 10);
    send(&mut s, 2, 0.2, 20);
    let of = |state: &ReviewState, s: &Session| counted_miss(s, state).and_then(|m| m.attempt);
    let first = fsrs.review(None, Grade::NotYet, UtcMillis(10));
    let second = fsrs.review(None, Grade::NotYet, UtcMillis(20));
    assert_eq!((of(&first, &s), of(&second, &s)), (Some(0), Some(1)));
    // A later card of an open session may be the work of another one: it names nothing.
    assert_eq!(
        of(&fsrs.review(None, Grade::FirstTry, UtcMillis(25)), &s),
        None
    );
    send(&mut s, 3, -0.5, 30);
    assert_eq!(of(&first, &s), Some(0));
    // Written at the right answer or after it: the older rule did that too.
    for at in [5, 30, 40] {
        assert_eq!(
            of(&fsrs.review(None, Grade::AfterRetries, UtcMillis(at)), &s),
            None
        );
    }
    // A later success held by the miss still names it.
    let mut held = fsrs.review(None, Grade::FirstTry, UtcMillis(40));
    held.missed_utc = Some(UtcMillis(10));
    assert_eq!(of(&held, &s), Some(0));
}

#[test]
fn a_session_older_than_the_rule_keeps_the_old_meaning() {
    // Two wrong answers that never moved the memory, then a right one.
    let mut s = begin("s", Mode::Guided);
    send(&mut s, 1, 0.1, 10);
    send(&mut s, 2, -0.5, 20);
    let m = session_move(&Fsrs::default(), &s, None, false).expect("as before");
    assert_eq!(m.miss, None);
    assert_eq!(
        m.state,
        Fsrs::default().review(None, Grade::AfterRetries, UtcMillis(20))
    );
}

#[test]
fn a_success_on_the_day_of_a_miss_does_not_move_the_card_past_tomorrow() {
    let mut first = begin("s1", Mode::Guided);
    let mut host = Host::new(None);
    send(&mut first, 1, 0.1, 9 * HOUR);
    host.step(&first);
    let due = host.card.as_ref().expect("card").due_utc;
    // Another session, the same day: it counts, and the card still comes back.
    let play = |host: &Host, id: &str, at: i64| {
        let mut s = begin(id, Mode::Guided);
        send(&mut s, 1, -0.5, at);
        let mut h = Host::new(host.card.clone());
        h.step(&s);
        h
    };
    let second = play(&host, "s2", 12 * HOUR);
    let card = second.card.clone().expect("card");
    assert_eq!(
        (card.due_utc, card.last_grade, card.reps),
        (due, Some(Grade::FirstTry), 2)
    );
    // And a third one: the hold belongs to the miss, not to the last answer.
    let third = play(&second, "s3", 20 * HOUR);
    assert_eq!(third.card.expect("card").due_utc, due);
    // A day after the miss the success moves it as usual.
    let later = play(&host, "s4", 33 * HOUR);
    let card = later.card.expect("card");
    assert!(card.due_utc.0 >= 33 * HOUR + DAY_MS);
    assert_eq!(card.missed_utc, None);
    // A review the same day is the review itself: it is not held.
    let pack = Pack::parse(SINE).expect("pack");
    let (_, state) = review_answer(
        &Fsrs::default(),
        &pack,
        &tid("sine-210"),
        0,
        ReviewKind::Review,
        &number(-0.5),
        host.card.as_ref(),
        UtcMillis(12 * HOUR),
    )
    .expect("graded");
    assert!(state.due_utc > due);
}

#[test]
fn a_clock_moved_back_counts_a_miss_once() {
    let late = Fsrs::default().review(None, Grade::FirstTry, UtcMillis(100 * DAY_MS));
    let mut s = begin("s", Mode::Guided);
    let mut host = Host::new(Some(late));
    send(&mut s, 1, 0.1, 50 * DAY_MS);
    host.step(&s);
    send(&mut s, 2, 0.2, 40 * DAY_MS);
    host.step(&s);
    send(&mut s, 3, -0.5, 60 * DAY_MS);
    host.step(&s);
    assert_eq!(host.writes, 1);
    assert_eq!(host.card.expect("card").due_utc, UtcMillis(51 * DAY_MS));
}

// ---------------------------------------------------------------- rule B

fn queue(state: &ReviewState, now: i64, day_start: Option<i64>) -> Queue {
    let pack = Pack::parse(SINE).expect("pack");
    let card = Card {
        pack: PackId::new(pack.id().as_str()).expect("id"),
        task: tid("sine-210"),
        state: state.clone(),
    };
    due_queue(
        &[card],
        &[],
        &[&pack],
        QueueRequest {
            now: UtcMillis(now),
            limit: 20,
            answered_today: 0,
            seed: 1,
            day_start: day_start.map(UtcMillis),
        },
    )
}

fn missed(at: i64) -> ReviewState {
    Fsrs::default().review(None, Grade::NotYet, UtcMillis(at))
}

#[test]
fn a_miss_is_back_the_next_local_day_and_not_the_same_evening() {
    // The learner's midnight is 22:00 UTC.
    let day = 100 * DAY_MS - 2 * HOUR;
    let (morning, evening) = (day + 9 * HOUR, day + 21 * HOUR);
    for at in [morning, evening] {
        let state = missed(at);
        // The same evening, up to the last moment of the day.
        for now in [at, evening, day + 24 * HOUR - 1] {
            let q = queue(&state, now, Some(day));
            assert!(q.items.is_empty(), "missed {at}, asked {now}");
            // The date the learner reads is the one the card really comes back on.
            assert_eq!(q.next_due_utc, Some(UtcMillis(day + 24 * HOUR)));
        }
        // The next day from its first moment, whatever the hour of the miss.
        let next = day + 24 * HOUR;
        for now in [next, next + 9 * HOUR] {
            let q = queue(&state, now, Some(next));
            assert_eq!(q.items.len(), 1, "missed {at}, asked {now}");
            assert_eq!(q.items[0].reason, QueueReason::Due);
            assert_eq!(q.next_due_utc, None);
        }
    }
}

#[test]
fn days_of_23_and_25_hours_bring_a_miss_back_once() {
    for hours in [23, 25] {
        let day = 200 * DAY_MS;
        let next = day + hours * HOUR;
        // Two hours into the day and one minute before its end. (In the first hour of a
        // day of 25 hours the 24 hours of the scheduler themselves end on that day.)
        for at in [day + 2 * HOUR, next - 60_000] {
            let state = missed(at);
            assert!(queue(&state, next - 1, Some(day)).items.is_empty());
            assert_eq!(
                queue(&state, next, Some(next)).items.len(),
                1,
                "{hours} h, {at}"
            );
        }
        // Missed the evening before the long or the short day.
        let state = missed(day - HOUR);
        assert_eq!(queue(&state, day, Some(day)).items.len(), 1);
    }
}

#[test]
fn only_a_missed_card_comes_early() {
    let day = 100 * DAY_MS;
    for grade in Grade::ALL {
        let state = Fsrs::default().review(None, grade, UtcMillis(day - HOUR));
        let q = queue(&state, day + HOUR, Some(day));
        let back = matches!(grade, Grade::NotYet | Grade::Assisted);
        assert_eq!(q.items.len(), usize::from(back), "{grade:?}");
        if !back {
            assert_eq!(
                q.next_due_utc,
                Some(state.due_utc.max(UtcMillis(day - HOUR + DAY_MS)))
            );
        }
    }
    // A miss of a well known card keeps the longer interval the scheduler gives it, and
    // comes on the day that interval ends.
    let mut state = missed(day - HOUR);
    state.due_utc = UtcMillis(day - HOUR + 3 * DAY_MS);
    let q = queue(&state, day + HOUR, Some(day));
    assert_eq!(
        (q.items.len(), q.next_due_utc),
        (0, Some(UtcMillis(day + 2 * DAY_MS)))
    );
    let then = day + 2 * DAY_MS;
    assert_eq!(queue(&state, then, Some(then)).items.len(), 1);
}

#[test]
fn a_missing_and_a_wrong_day_start() {
    // None: the UTC day. Out of range: no card comes early, and none is lost.
    let at = 100 * DAY_MS + 20 * HOUR;
    let state = missed(at);
    assert!(queue(&state, at + HOUR, None).items.is_empty());
    assert_eq!(queue(&state, 101 * DAY_MS + HOUR, None).items.len(), 1);
    let q = queue(&state, 101 * DAY_MS + HOUR, Some(0));
    assert_eq!((q.items.len(), q.next_due_utc), (0, Some(state.due_utc)));
    // The ends of the time range do not overflow.
    for now in [i64::MIN, i64::MAX] {
        for at in [i64::MIN, i64::MAX] {
            queue(&missed(at), now, None);
            queue(&missed(at), now, Some(now));
        }
    }
}

#[test]
fn a_missed_card_with_an_open_clock_comes_as_an_ordinary_review() {
    let day = 100 * DAY_MS;
    let fsrs = Fsrs::default();
    let known = fsrs.review(None, Grade::FirstTry, UtcMillis(day - 2 * HOUR));
    let state = fsrs.review(Some(&known), Grade::NotYet, UtcMillis(day - HOUR));
    let q = queue(&state, day + HOUR, Some(day));
    assert_eq!(
        q.items[0].kind,
        ReviewKind::Review,
        "24 hours have not passed"
    );
    // The success is a day old: the transfer is open.
    let known = fsrs.review(None, Grade::FirstTry, UtcMillis(day - 30 * HOUR));
    let state = fsrs.review(Some(&known), Grade::NotYet, UtcMillis(day - HOUR));
    if state.due_utc.0 < day + DAY_MS {
        let q = queue(&state, day + HOUR, Some(day));
        assert_eq!(q.items[0].kind, ReviewKind::DelayedTransfer);
    }
}

// ---------------------------------------------------------------- variants

fn base_pack() -> Value {
    json!({
        "schema": 2, "id": "v", "rev": 1, "locale": "en", "title": "V",
        "goals": ["t"],
        "tasks": [{
            "id": "t", "title": "Half", "prompt": "Half of 10?", "hint": "Divide by two.",
            "answer": {"kind": "integer", "value": 5}
        }]
    })
}

fn variant(prompt: &str, value: i64) -> Value {
    json!({
        "prompt": prompt, "hint": format!("Think of {prompt}"),
        "answer": {"kind": "integer", "value": value},
        "misconceptions": [{"tag": "doubled", "repair": format!("Not twice: {prompt}"),
                            "answers": [value * 4]}]
    })
}

fn with(variants: Value) -> Value {
    let mut p = base_pack();
    p["tasks"][0]["variants"] = variants;
    p
}

fn codes(p: &Value) -> Vec<(String, String)> {
    Pack::check(&p.to_string())
        .problems
        .into_iter()
        .map(|p| (p.code.to_string(), p.path))
        .collect()
}

#[test]
fn a_pack_without_variants_is_what_it_was() {
    let plain = Pack::parse(&base_pack().to_string()).expect("pack");
    assert!(!plain.canonical_json().contains("variants"));
    // An empty list is no list: the same content, the same digest.
    let empty = Pack::parse(&with(json!([])).to_string()).expect("pack");
    assert_eq!(empty.digest(), plain.digest());
    assert!(!empty.has_variants());
    let one = Pack::parse(&with(json!([variant("Half of 12?", 6)])).to_string()).expect("pack");
    assert_ne!(one.digest(), plain.digest());
    // The canonical form reads back as the same pack.
    let again = Pack::parse(&one.canonical_json()).expect("pack");
    assert_eq!((again.digest(), &again), (one.digest(), &one));
    // Every other variant changes the digest too.
    let other = Pack::parse(&with(json!([variant("Half of 14?", 7)])).to_string()).expect("pack");
    assert_ne!(other.digest(), one.digest());
}

#[test]
fn a_variant_follows_the_rules_of_its_task() {
    let four: Vec<Value> = (1..=4)
        .map(|i| variant(&format!("Half of {}?", 20 + 2 * i), 10 + i))
        .collect();
    assert!(codes(&with(json!(four))).is_empty());
    let mut five = four.clone();
    five.push(variant("Half of 40?", 20));
    assert_eq!(codes(&with(json!(five)))[0].0, "too_many_items");

    let one = |v: Value| codes(&with(json!([v])));
    let at = |s: &str| format!("/tasks/0/variants/0{s}");
    let has = |found: Vec<(String, String)>, code: &str, path: &str| {
        assert!(
            found.contains(&(code.to_string(), at(path))),
            "{code} at {path} not in {found:?}"
        );
    };
    has(one(json!(7)), "wrong_type", "");
    has(
        one(json!({"prompt": "A?", "hint": "h"})),
        "answer_missing",
        "/answer",
    );
    let mut v = variant("A?", 1);
    v["title"] = json!("Other");
    has(one(v), "unknown_field", "/title");
    let mut v = variant("A?", 1);
    v["hint"] = json!(" ");
    has(one(v), "empty_text", "/hint");
    let mut v = variant("A?", 1);
    v["misconceptions"][0]["answers"] = json!([1]);
    has(
        one(v),
        "misconception_answer_correct",
        "/misconceptions/0/answers/0",
    );
    // Another kind of answer.
    let mut v = variant("A?", 1);
    v["misconceptions"] = json!([]);
    v["answer"] = json!({"kind": "boolean", "value": true});
    has(one(v), "unknown_answer_kind", "/answer");
    // The words of the task or of another variant, whatever the case and the spaces.
    has(
        one(variant(" half  of 10 ", 5)),
        "duplicate_entry",
        "/prompt",
    );
    let twice = codes(&with(json!([
        variant("A?", 1),
        variant("B?", 2),
        variant("a", 3)
    ])));
    assert_eq!(
        twice,
        [(
            "duplicate_entry".into(),
            "/tasks/0/variants/2/prompt".into()
        )]
    );
    // A picked answer in place of a produced one, with the same kind name.
    let select = |n: usize| {
        let options: Vec<Value> = (0..n)
            .map(|i| json!({"key": format!("k{i}"), "text": format!("option {i}")}))
            .collect();
        json!({"kind": "multi_select", "options": options, "correct": ["k0"]})
    };
    let mut p = with(json!([{"prompt": "A?", "hint": "h", "answer": select(2)}]));
    p["tasks"][0]["answer"] = select(3);
    has(codes(&p), "unknown_answer_kind", "/answer");
    // A list that is not a list, and schema 3, which has families instead.
    assert_eq!(codes(&with(json!({})))[0].0, "wrong_type");
}

#[test]
fn a_view_holds_neither_the_other_versions_nor_a_key() {
    let p = Pack::parse(&with(json!([variant("Half of 12?", 6)])).to_string()).expect("pack");
    let text = serde_json::to_string(&p.summary()).expect("json");
    for hidden in [
        "Half of 12",
        "variants",
        "\"value\"",
        "Not twice",
        "Think of",
    ] {
        assert!(!text.contains(hidden), "{hidden}");
    }
    let shown = p.with_varies(p.version(&tid("t"), 1).expect("variant").view(0));
    let text = serde_json::to_string(&shown).expect("json");
    assert!(text.contains("Half of 12") && text.contains("\"varies\":true"));
    assert!(!text.contains("Half of 10") && !text.contains("Think of"));
    let plain = Pack::parse(&base_pack().to_string()).expect("pack");
    let view = plain.with_varies(plain.version(&tid("t"), 0).expect("task").view(0));
    assert!(
        !serde_json::to_string(&view)
            .expect("json")
            .contains("varies")
    );
    // A session keeps the task alone: an older application reads its snapshot.
    let s = Session::begin(
        SessionId::new("s").expect("id"),
        &p,
        &tid("t"),
        Mode::Guided,
        1,
    )
    .expect("session");
    let snapshot = serde_json::to_string(&s).expect("json");
    assert!(!snapshot.contains("Half of 12") && !snapshot.contains("varia"));
    s.verify_against(&p).expect("its pack");
}

#[test]
fn a_review_is_graded_against_the_version_that_was_shown() {
    let p = Pack::parse(&with(json!([variant("Half of 12?", 6)])).to_string()).expect("pack");
    let int = |v: i64| -> Answer {
        serde_json::from_value(json!({"kind": "integer", "value": v})).expect("answer")
    };
    let grade = |variant, v| {
        review_answer(
            &Fsrs::default(),
            &p,
            &tid("t"),
            variant,
            ReviewKind::Review,
            &int(v),
            None,
            UtcMillis(5),
        )
    };
    assert!(grade(0, 5).expect("graded").0.correct);
    assert!(!grade(1, 5).expect("graded").0.correct);
    let (r, _) = grade(1, 6).expect("graded");
    assert!(r.correct && r.explanation == "Think of Half of 12?");
    let (wrong, _) = grade(1, 24).expect("graded");
    assert_eq!(
        wrong.misconception.expect("known").repair,
        "Not twice: Half of 12?"
    );
    for absent in [2, 5, 255] {
        assert_eq!(
            grade(absent, 6).expect_err("refused"),
            ReviewError::UnknownTask
        );
    }
    // The stored answer is graded again against the same version.
    let record = |variant| ReviewAnswerRecord {
        client_event: "e".into(),
        pack: ("v".into(), 1),
        task: "t".into(),
        kind: ReviewKind::Review,
        answer: int(6),
        grade: Grade::FirstTry,
        due_utc: 9,
        submitted_utc: 5,
        variant,
    };
    assert!(receipt_for(&p, &record(1)).expect("receipt").correct);
    assert_eq!(receipt_for(&p, &record(0)), Err(ReviewError::GradeMismatch));
    assert_eq!(receipt_for(&p, &record(2)), Err(ReviewError::UnknownTask));
    // Version 0 is written as it was before versions existed.
    let text = serde_json::to_string(&record(0)).expect("json");
    assert!(!text.contains("variant"));
    assert_eq!(
        serde_json::from_str::<ReviewAnswerRecord>(&text).expect("read"),
        record(0)
    );
}

#[test]
fn versions_go_round_and_never_repeat_the_last_one() {
    let used = |at, variant| VariantUse {
        at: UtcMillis(at),
        variant,
    };
    assert_eq!(next_variant(1, [used(1, 0)]), 0);
    assert_eq!(next_variant(3, []), 0);
    let mut uses = vec![used(0, 0)];
    let mut shown = Vec::new();
    for at in 1..=6 {
        let v = next_variant(3, uses.clone());
        shown.push(v);
        uses.push(used(at, v));
    }
    assert_eq!(shown, [1, 2, 0, 1, 2, 0]);
    // The order of the records does not matter, their time does.
    assert_eq!(next_variant(3, [used(9, 2), used(3, 1)]), 0);
    // A number from a revision with more variants.
    assert_eq!(next_variant(2, [used(1, 4)]), 1);
}

#[test]
fn the_next_version_is_read_from_the_history_of_the_skill() {
    let p = Pack::parse(
        &with(json!([
            variant("Half of 12?", 6),
            variant("Half of 14?", 7)
        ]))
        .to_string(),
    )
    .expect("pack");
    let t = tid("t");
    let session = |id: &str, at: i64| {
        let mut s = Session::begin(SessionId::new(id).expect("id"), &p, &t, Mode::Guided, 1)
            .expect("session");
        s.submit(
            ev(id),
            serde_json::from_value(json!({"kind": "integer", "value": 1})).expect("answer"),
            AttemptId::new(id).expect("id"),
            UtcMillis(at),
        )
        .expect("graded");
        s
    };
    let review = |at: i64, variant: u8, v: i64| {
        let r = ReviewAnswerRecord {
            client_event: format!("r{at}"),
            pack: ("v".into(), 1),
            task: "t".into(),
            kind: ReviewKind::Review,
            answer: serde_json::from_value(json!({"kind": "integer", "value": v})).expect("answer"),
            grade: Grade::FirstTry,
            due_utc: at,
            submitted_utc: at,
            variant,
        };
        GradedReview {
            client_event: r.client_event.clone(),
            receipt: receipt_for(&p, &r).expect("receipt"),
            at: UtcMillis(at),
            variant,
        }
    };
    let card = |at| missed(at);
    let show = |card: Option<&ReviewState>, s: &[Session], r: &[GradedReview]| {
        variant_to_show(&p, &t, card, s, r, &[])
    };
    assert_eq!(show(None, &[], &[]), 0);
    assert_eq!(show(None, &[session("a", 10)], &[]), 1);
    // The card moved at the review: the review says which version it was.
    assert_eq!(
        show(Some(&card(20)), &[session("a", 10)], &[review(20, 1, 6)]),
        2
    );
    // A lesson since then showed the task itself again.
    assert_eq!(
        show(Some(&card(30)), &[session("a", 30)], &[review(20, 2, 7)]),
        1
    );
    // The record of the lesson is gone, the card is not.
    assert_eq!(show(Some(&card(30)), &[], &[review(20, 2, 7)]), 1);
    // A task without variants, and one the pack does not have.
    assert_eq!(variant_to_show(&p, &tid("x"), None, &[], &[], &[]), 0);
}

#[test]
fn a_miss_on_a_card_that_held_for_months_is_back_tomorrow_too() {
    use atlas_core::memory::{moved, replayed};
    use atlas_core::model::AttemptMode;
    use atlas_core::review::{DAY_MS, Grade};
    let f = Fsrs::default();
    let mut now = UtcMillis(0);
    let mut state = None;
    for _ in 0..8 {
        let next = moved(
            &f,
            state.as_ref(),
            Grade::FirstTry,
            now,
            AttemptMode::Review,
            true,
        );
        now = next.due_utc;
        state = Some(next);
    }
    let held = state.expect("a state");
    assert!(held.due_utc.0 - held.last_utc.0 > 30 * DAY_MS, "{held:?}");
    for mode in [AttemptMode::Review, AttemptMode::Practice] {
        let missed = moved(&f, Some(&held), Grade::NotYet, now, mode, false);
        assert_eq!(missed.due_utc, now.plus_millis(DAY_MS));
    }
    // A right answer after help, or after a wrong pick an older app did not count, is no
    // miss: its interval stays. So does that of a miss an older app recorded.
    for grade in [Grade::NotYet, Grade::Assisted] {
        let by_grade = f.review(Some(&held), grade, now);
        assert!(by_grade.due_utc > now.plus_millis(DAY_MS), "{grade:?}");
        let right = moved(&f, Some(&held), grade, now, AttemptMode::Practice, true);
        assert_eq!(right, by_grade);
        let mode = AttemptMode::Review;
        let old = replayed(&f, Some(&held), grade, now, mode, false, false);
        assert_eq!(old, by_grade);
    }
}

/// The memory a session of a store without a counted miss writes now.
fn session_review(
    scheduler: &dyn atlas_core::review::ReviewScheduler,
    session: &Session,
    previous: Option<&atlas_core::review::ReviewState>,
) -> Option<atlas_core::review::ReviewState> {
    atlas_core::memory::session_move(scheduler, session, previous, false).map(|m| m.state)
}
