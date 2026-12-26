//! Subjects, test dates, firmness, practice ahead and the route of a goal (D-118).
//!
//! The invariant behind all of it: a test date changes what is offered and nothing that is
//! stored, so taking it away brings every date back.

use std::collections::BTreeSet;

use atlas_core::firm::{Answers, HOLDS, HOLDS_FIRMLY, NEW, SETTLING, SLIPS};
use atlas_core::goals::*;
use atlas_core::model::{PackId, TaskId, UtcMillis};
use atlas_core::offer::{ahead_queue, offer};
use atlas_core::pack::Pack;
use atlas_core::places::*;
use atlas_core::review::{DAY_MS, Grade, ReviewScheduler, ReviewState};
use atlas_core::schedule::{
    Card, Fsrs, Queue, QueueReason, QueueRequest, ReviewKind, due_queue, due_queue_before,
};

const HOUR: i64 = 60 * 60 * 1000;

fn sine() -> Pack {
    Pack::parse(include_str!("../../../packs/sine.json")).unwrap()
}

/// 2026-12-16 00:00 in a zone `offset` hours from UTC.
fn midnight(offset: i64) -> i64 {
    20_803 * DAY_MS - offset * HOUR
}

fn date(s: &str) -> LocalDate {
    LocalDate::parse(s).unwrap()
}

fn card(state: ReviewState) -> Card {
    let p = sine();
    Card {
        pack: p.id().clone(),
        task: TaskId::new("sine-30").unwrap(),
        state,
    }
}

fn after(grades: &[(Grade, i64)]) -> ReviewState {
    let mut s = None;
    for (g, at) in grades {
        s = Some(Fsrs::default().review(s.as_ref(), *g, UtcMillis(*at)));
    }
    s.unwrap()
}

/// A card right twice, `days` before the midnight, and due in the far future.
fn known(day: i64) -> ReviewState {
    let mut s = after(&[
        (Grade::FirstTry, day - 20 * DAY_MS),
        (Grade::FirstTry, day - 10 * DAY_MS),
    ]);
    s.due_utc = UtcMillis(day + 30 * DAY_MS);
    s
}

fn queue(c: &Card, now: i64, day: i64, test: Option<&str>) -> Queue {
    let p = sine();
    due_queue_before(
        std::slice::from_ref(c),
        &[],
        &[&p],
        QueueRequest {
            now: UtcMillis(now),
            limit: 20,
            answered_today: 0,
            seed: 1,
            day_start: Some(UtcMillis(day)),
        },
        &|_| test.map(date),
    )
}

// ------------------------------------------------------------------ calendar

#[test]
fn dates_are_read_strictly() {
    for good in ["2000-01-01", "2024-02-29", "2026-12-16", "2199-12-31"] {
        assert_eq!(date(good).to_string(), good);
    }
    for bad in [
        "",
        "2026-2-01",
        "2026-02-29",
        "2100-02-29",
        "2026-13-01",
        "2026-00-10",
        "2026-04-31",
        "2026-04-00",
        "1999-12-31",
        "2200-01-01",
        "+026-01-01",
        "2026/01/01",
        "2026-01-01 ",
        "2026-01-0\u{0661}",
    ] {
        assert_eq!(LocalDate::parse(bad), None, "{bad}");
    }
    assert_eq!(date("2028-03-01").days_since(date("2028-02-28")), 2);
}

#[test]
fn the_local_day_is_read_from_its_midnight() {
    for offset in -10..=13 {
        assert_eq!(
            LocalDate::of_day_start(UtcMillis(midnight(offset))),
            date("2026-12-16"),
            "UTC{offset:+}"
        );
    }
    for end in [i64::MIN, i64::MAX] {
        LocalDate::of_day_start(UtcMillis(end));
        offered_by(&known(0), date("2026-12-16"), UtcMillis(end));
    }
}

// ------------------------------------------------------------------ test date

#[test]
fn a_test_date_bounds_the_offer_and_nothing_stored() {
    for offset in [-10, 0, 3, 13] {
        let day = midnight(offset);
        let now = day + 9 * HOUR;
        let c = card(known(day));
        let stored = c.clone();
        let due = |test: Option<&str>| {
            let q = queue(&c, now, day, test);
            (q.items.len(), q.next_due_utc.map(|t| t.0))
        };
        let usual = (0, Some(day + 30 * DAY_MS));
        assert_eq!(due(None), usual);
        // Today and tomorrow: now.
        assert_eq!(due(Some("2026-12-16")), (1, None));
        assert_eq!(due(Some("2026-12-17")), (1, None));
        // Later: the day before the test, just after its start.
        assert_eq!(due(Some("2026-12-18")), (0, Some(day + DAY_MS + HOUR)));
        assert_eq!(due(Some("2026-12-26")), (0, Some(day + 9 * DAY_MS + HOUR)));
        // On that day it is there from its first moment.
        let before = day + 9 * DAY_MS;
        assert_eq!(queue(&c, before, before, Some("2026-12-26")).items.len(), 1);
        // The test is over, is after the due date, or was moved: the usual dates.
        assert_eq!(due(Some("2026-12-15")), usual);
        assert_eq!(due(Some("2027-03-01")), usual);
        assert_eq!(due(None), usual);
        assert_eq!(c, stored);
    }
}

#[test]
fn right_today_is_enough_for_today() {
    let day = midnight(1);
    let now = day + 12 * HOUR;
    let of = |g: Grade, at: i64| {
        let mut s = known(day);
        s.last_grade = Some(g);
        s.last_utc = UtcMillis(at);
        card(s)
    };
    let count =
        |c: &Card, now: i64, day: i64, test: &str| queue(c, now, day, Some(test)).items.len();
    let (today, tomorrow) = ("2026-12-16", "2026-12-17");
    for g in Grade::ALL {
        let right = !matches!(g, Grade::NotYet | Grade::Assisted);
        for test in [today, tomorrow] {
            let c = of(g, day + HOUR);
            assert_eq!(
                count(&c, now, day, test),
                usize::from(!right),
                "{g:?} {test}"
            );
        }
        for at in [day - 1, day - DAY_MS] {
            // The day before the test asks for everything; on its day a right answer of
            // the day before is enough.
            let c = of(g, at);
            assert_eq!(count(&c, now, day, tomorrow), 1, "{g:?} {at}");
            assert_eq!(
                count(&c, now, day, today),
                usize::from(!right),
                "{g:?} {at}"
            );
        }
        assert_eq!(count(&of(g, day - DAY_MS - 1), now, day, today), 1, "{g:?}");
    }
    // Right on the day before the test: the test asks for it no more.
    let c = of(Grade::FirstTry, day + HOUR);
    let q = queue(&c, now, day, Some(tomorrow));
    assert_eq!(q.next_due_utc, Some(UtcMillis(day + 30 * DAY_MS)));
    for next in [day + DAY_MS, day + 2 * DAY_MS] {
        assert_eq!(count(&c, next, next, tomorrow), 0);
    }
    // Its own due time still counts.
    let mut c = c;
    c.state.due_utc = UtcMillis(day + DAY_MS);
    assert_eq!(count(&c, day + DAY_MS, day + DAY_MS, tomorrow), 1);
}

#[test]
fn a_clock_change_moves_no_review_past_the_day_before() {
    // Kyiv: 2027-03-28 has 23 hours, 2026-10-25 has 25.
    for (first, change, test, before_day) in [
        ("2027-03-26", 23, "2027-03-30", "2027-03-29"),
        ("2026-10-23", 25, "2026-10-27", "2026-10-26"),
    ] {
        let offset = if change == 23 { 2 } else { 3 };
        let days = |a: &str, b: &str| date(a).days_since(date(b));
        let start = days(first, "2026-12-16") * DAY_MS + midnight(offset);
        assert_eq!(LocalDate::of_day_start(UtcMillis(start)), date(first));
        // The true midnights of the five days, the third being short or long.
        let mut midnights = vec![start, start + DAY_MS];
        midnights.push(start + 2 * DAY_MS);
        midnights.push(midnights[2] + change * HOUR);
        midnights.push(midnights[3] + DAY_MS);
        let c = card(known(start));
        for (i, m) in midnights.iter().enumerate() {
            let end = midnights.get(i + 1).copied().unwrap_or(m + DAY_MS);
            let open_from = queue(&c, *m, *m, Some(test)).items.len();
            let open_until = queue(&c, end - 1, *m, Some(test)).items.len();
            let expected = usize::from(i >= 3);
            assert_eq!(
                (open_from, open_until),
                (expected, expected),
                "{first} +{i}"
            );
            if i < 3 {
                // The date shown is the day before the test, whatever the clocks do.
                let shown = queue(&c, *m, *m, Some(test)).next_due_utc.unwrap().0;
                assert!(
                    (midnights[3]..midnights[4]).contains(&shown),
                    "{first} +{i}"
                );
            }
        }
        assert_eq!(
            LocalDate::of_day_start(UtcMillis(midnights[3])),
            date(before_day)
        );
    }
}

#[test]
fn a_transfer_still_waits_for_its_day() {
    let day = midnight(0);
    let now = day + 9 * HOUR;
    let p = sine();
    let of = |first: i64| {
        let mut s = after(&[(Grade::FirstTry, first)]);
        s.due_utc = UtcMillis(day + 5 * DAY_MS);
        card(s)
    };
    let kind = |c: &Card| {
        offer(
            c,
            &[&p],
            UtcMillis(now),
            Some(UtcMillis(day)),
            Some(date("2026-12-17")),
        )
        .kind
    };
    assert_eq!(kind(&of(day - HOUR)), ReviewKind::Review);
    assert_eq!(kind(&of(day - 30 * HOUR)), ReviewKind::DelayedTransfer);
}

// ------------------------------------------------------------------ the day's limit

/// 35 skills of one topic, all right ten days ago or earlier, a later one by a minute each.
fn folder_of_35(day: i64) -> (Pack, Vec<Card>) {
    let mut v: serde_json::Value =
        serde_json::from_str(include_str!("../../../packs/sine.json")).unwrap();
    let task = v["tasks"][0].clone();
    v["goals"] = (0..35).map(|i| format!("t-{i:02}")).collect();
    v["tasks"] = (0..35)
        .map(|i| {
            let mut t = task.clone();
            t["id"] = format!("t-{i:02}").into();
            t
        })
        .collect();
    let p = Pack::parse(&v.to_string()).unwrap();
    let cards = p.tasks().iter().enumerate().map(|(i, t)| {
        let mut state = known(day);
        // The last by name was answered longest ago.
        state.last_utc = UtcMillis(state.last_utc.0 - i as i64 * 60_000);
        Card {
            pack: p.id().clone(),
            task: t.id.clone(),
            state,
        }
    });
    let cards = cards.collect();
    (p, cards)
}

/// Invariant: before a test every skill of its folder is offered, however many there are.
#[test]
fn what_the_limit_held_back_comes_first_the_next_day() {
    let day = midnight(2);
    let test = |_: &Card| Some(date("2026-12-17"));
    for grade in [Grade::FirstTry, Grade::NotYet] {
        let (p, mut cards) = folder_of_35(day);
        let mut seen: BTreeSet<TaskId> = BTreeSet::new();
        let ask = |cards: &[Card], day: i64| {
            let req = QueueRequest {
                now: UtcMillis(day + 9 * HOUR),
                limit: 20,
                answered_today: 0,
                seed: 1,
                day_start: Some(UtcMillis(day)),
            };
            due_queue_before(cards, &[], &[&p], req, &test)
        };
        let q = ask(&cards, day);
        assert_eq!((q.items.len(), q.held_back), (20, 15));
        // The one answered longest ago first.
        assert_eq!(q.items[0].task.as_str(), "t-34");
        for i in &q.items {
            seen.insert(i.task.clone());
            let c = cards.iter_mut().find(|c| c.task == i.task).unwrap();
            c.state = Fsrs::default().review(Some(&c.state), grade, UtcMillis(day + 9 * HOUR));
        }
        let next = ask(&cards, day + DAY_MS);
        assert!(next.items[..15].iter().all(|i| !seen.contains(&i.task)));
        seen.extend(next.items.iter().map(|i| i.task.clone()));
        assert_eq!(seen.len(), 35, "{grade:?}");
    }
}

// ------------------------------------------------------------------ ahead

#[test]
fn practice_ahead_takes_the_weakest_and_keeps_the_interval_honest() {
    let day = midnight(0);
    let now = day + 9 * HOUR;
    let p = sine();
    let tasks: Vec<TaskId> = p.tasks().iter().map(|t| t.id.clone()).collect();
    assert!(tasks.len() >= 4, "the fixture needs four tasks");
    let with = |i: usize, state: ReviewState| Card {
        pack: p.id().clone(),
        task: tasks[i].clone(),
        state,
    };
    let day_of = |d: i64| day - d * DAY_MS + HOUR;
    let mut due = known(day);
    due.due_utc = UtcMillis(day);
    let cards = [
        with(0, known(day)),
        with(1, after(&[(Grade::FirstTry, day_of(1))])),
        with(2, due),
        with(3, after(&[(Grade::NotYet, day + HOUR)])),
    ];
    let answers = Answers::default();
    let ask = |limit| {
        let req = QueueRequest {
            now: UtcMillis(now),
            limit: 20,
            answered_today: 0,
            seed: 1,
            day_start: Some(UtcMillis(day)),
        };
        ahead_queue(
            &cards,
            &[&p],
            (UtcMillis(now), UtcMillis(day)),
            limit,
            &due_queue(&cards, &[], &[&p], req),
            &|_| None,
            &|c| answers.firmness(c, UtcMillis(day)),
        )
    };
    let q = ask(20);
    let got: Vec<&TaskId> = q.items.iter().map(|i| &i.task).collect();
    // Not the due one, and not what was missed today: that comes back tomorrow.
    assert_eq!(got, [&tasks[1], &tasks[0]]);
    assert!(q.items.iter().all(|i| i.reason == QueueReason::Ahead));
    assert_eq!((q.held_back, q.remaining_today), (0, 18));
    let q = ask(1);
    assert_eq!((q.items.len(), q.held_back, q.remaining_today), (1, 1, 0));
    assert_eq!(ask(0).held_back, 2);

    // A right answer ahead of time gains what the real days give, less than on the date.
    let fsrs = Fsrs::default();
    let s = &cards[0].state;
    let early = fsrs.review(Some(s), Grade::FirstTry, UtcMillis(now));
    let on_time = fsrs.review(Some(s), Grade::FirstTry, s.due_utc);
    let days = (now - s.last_utc.0) / DAY_MS;
    let exact = fsrs.step(s.memory.unwrap(), u32::try_from(days).unwrap(), 3);
    assert_eq!(early.memory, Some(exact));
    let interval = |s: &ReviewState| s.due_utc.0 - s.last_utc.0;
    assert!(interval(&early) < interval(&on_time));
}

/// Invariant: the queue of the day and practice ahead leave out no skill between them, and
/// none is in both.
#[test]
fn practice_ahead_gives_what_the_limit_held_back() {
    let day = midnight(2);
    let now = UtcMillis(day + 9 * HOUR);
    let (p, mut cards) = folder_of_35(day);
    // The first has no test and is weaker than most. One was missed today, which the test
    // asks for again; one was right today, which is enough.
    let free = cards[0].task.clone();
    cards[4].state = after(&[(Grade::NotYet, day + HOUR)]);
    cards[5].state = after(&[(Grade::FirstTry, day + HOUR)]);
    let test = |c: &Card| (c.task != free).then(|| date("2026-12-17"));
    let answers = Answers::default();
    let ask = |answered_today: u32, limit: u32| {
        let req = QueueRequest {
            now,
            limit: 20,
            answered_today,
            seed: 1,
            day_start: Some(UtcMillis(day)),
        };
        let today = due_queue_before(&cards, &[], &[&p], req, &test);
        let when = (now, UtcMillis(day));
        let ahead = ahead_queue(&cards, &[&p], when, limit, &today, &test, &|c| {
            answers.firmness(c, UtcMillis(day))
        });
        (today, ahead)
    };
    for (answered, due, held) in [(0, 20, 13), (19, 1, 32), (20, 0, 33)] {
        let (today, ahead) = ask(answered, 100);
        assert_eq!((today.items.len(), today.held_back), (due, held as u32));
        assert_eq!((ahead.items.len(), ahead.held_back), (held + 1, 0));
        // What the day owes comes before what it does not.
        assert_eq!(ahead.items[held].task, free);
        assert!(ahead.items.iter().all(|i| i.reason == QueueReason::Ahead));
        let both = today.items.iter().chain(&ahead.items);
        let all: BTreeSet<&TaskId> = both.map(|i| &i.task).collect();
        assert_eq!(all.len(), 34, "all but the one right today");
    }
    // The next due time is one to come, not that of a skill held back.
    let (_, ahead) = ask(20, 5);
    assert_eq!((ahead.items.len(), ahead.held_back), (5, 29));
    assert!(ahead.next_due_utc.unwrap() > now);
}

#[test]
fn without_a_test_the_queue_is_the_old_one() {
    let day = midnight(2);
    let p = sine();
    let c = [card(known(day))];
    let req = QueueRequest {
        now: UtcMillis(day + HOUR),
        limit: 20,
        answered_today: 0,
        seed: 1,
        day_start: Some(UtcMillis(day)),
    };
    assert_eq!(
        due_queue(&c, &[], &[&p], req),
        due_queue_before(&c, &[], &[&p], req, &|_| None)
    );
}

// ------------------------------------------------------------------ firmness

#[test]
fn a_skill_holds_after_two_days() {
    let day = midnight(3);
    let firm = |s: &ReviewState, right: &[i64]| {
        let c = card(s.clone());
        let mut a = Answers::default();
        for t in right {
            a.add_right(c.pack.clone(), c.task.clone(), UtcMillis(*t));
        }
        a.firmness(&c, UtcMillis(day))
    };
    let yesterday = day - 5 * HOUR;
    let today = day + 8 * HOUR;
    let mut empty = after(&[(Grade::FirstTry, today)]);
    empty.reps = 0;
    assert_eq!(firm(&empty, &[]), NEW);
    // One day, however often.
    let s = after(&[(Grade::FirstTry, today), (Grade::FirstTry, today + HOUR)]);
    assert_eq!(firm(&s, &[today, today + HOUR]), SETTLING);
    // Two days are at least 12 hours apart, the first right answer from the last one.
    for (gap, level) in [(1, SETTLING), (12 * HOUR - 1, SETTLING), (12 * HOUR, HOLDS)] {
        let s = after(&[(Grade::FirstTry, day - 1), (Grade::FirstTry, day - 1 + gap)]);
        assert_eq!(firm(&s, &[]), level, "{gap}");
        assert_eq!(firm(&s, &[day - 1, day - 1 + gap / 2]), level, "{gap}");
    }
    // The clocks went back yesterday (25 hours): two answers of its first hours lie on both
    // sides of a day counted back as 24, and are one day.
    let s = after(&[
        (Grade::FirstTry, day - 25 * HOUR + 1),
        (Grade::FirstTry, day - 23 * HOUR),
    ]);
    assert_eq!(firm(&s, &[]), SETTLING);
    // A pick is not an independent success: only the record tells of the other day.
    let s = after(&[
        (Grade::WeakFirstTry, yesterday),
        (Grade::WeakFirstTry, today),
    ]);
    assert_eq!(firm(&s, &[]), SETTLING);
    assert_eq!(firm(&s, &[yesterday, today]), HOLDS);
    // The last answer decides.
    let s = after(&[(Grade::FirstTry, yesterday), (Grade::NotYet, today)]);
    assert_eq!(firm(&s, &[yesterday]), SLIPS);
    // An opened solution slips; a right answer after help only settles.
    let mut s = after(&[(Grade::FirstTry, yesterday), (Grade::Assisted, today)]);
    assert_eq!(firm(&s, &[yesterday]), SETTLING);
    s.missed_utc = Some(s.last_utc);
    assert_eq!(firm(&s, &[yesterday]), SLIPS);
    // Two weeks to the next review.
    let mut s = after(&[(Grade::FirstTry, yesterday), (Grade::FirstTry, today)]);
    s.due_utc = UtcMillis(s.last_utc.0 + 14 * DAY_MS - 1);
    assert_eq!(firm(&s, &[]), HOLDS);
    s.due_utc = UtcMillis(s.last_utc.0 + 14 * DAY_MS);
    assert_eq!(firm(&s, &[]), HOLDS_FIRMLY);
    s.due_utc = UtcMillis(i64::MIN);
    assert_eq!(firm(&s, &[i64::MIN, i64::MAX]), HOLDS);
}

// ------------------------------------------------------------------ places

#[test]
fn the_strongest_word_on_a_place_wins() {
    let base = PlaceFacts {
        label: Some(Subject::Biology),
        topic: Some("sine"),
        ..Default::default()
    };
    let of = |subject, folder: Option<&str>| Place {
        subject,
        folder_id: folder.map(str::to_owned),
    };
    assert_eq!(place_of(&PlaceFacts::default()), of(None, None));
    assert_eq!(place_of(&base), of(Some(Subject::Biology), None));
    let topic = PlaceFacts {
        label: None,
        ..base.clone()
    };
    assert_eq!(place_of(&topic), of(Some(Subject::Mathematics), None));
    let mut f = PlaceFacts {
        chosen: Some((Subject::History, Some("f-1"))),
        ..base
    };
    // Not known here, there, deleted.
    assert_eq!(place_of(&f), of(Some(Subject::History), None));
    f.folder = Some((Subject::Physics, true));
    assert_eq!(place_of(&f), of(Some(Subject::Physics), Some("f-1")));
    f.folder = Some((Subject::Physics, false));
    assert_eq!(place_of(&f), of(Some(Subject::Physics), None));
    let scope = Scope::Subject {
        subject: Subject::Other,
    };
    assert!(scope.holds(&of(None, None)));
    assert!(!scope.holds(&of(Some(Subject::Physics), None)));
}

#[test]
fn folders_and_words_have_limits() {
    let long = |n: usize| "ы".repeat(n);
    assert!(check_folder(&long(60), None).is_ok());
    assert!(check_folder(&long(61), None).is_err());
    for bad in ["", "  ", "a\u{0}b", "a\nb"] {
        assert!(check_folder(bad, None).is_err());
    }
    assert!(check_folder("Finals", Some("2027-02-30")).is_err());
    let words = |n: usize| (0..n).map(|i| format!("w{i}")).collect::<Vec<_>>();
    assert!(check_words(&[]).is_ok());
    assert!(check_words(&words(12)).is_ok());
    assert!(check_words(&words(13)).is_err());
    assert!(check_words(&[long(40)]).is_ok());
    assert!(check_words(&[long(41)]).is_err());
    // The repeat is not beside the first one.
    let w = ["Синус", "wave", "синус"].map(str::to_owned);
    assert!(check_words(&w).is_err());
}

// ------------------------------------------------------------------ goals

fn step(id: &str, requires: &[&str]) -> StepDraft {
    StepDraft {
        id: id.into(),
        title: format!("Step {id}"),
        about: String::new(),
        minutes: 30,
        requires: requires.iter().map(|r| (*r).to_owned()).collect(),
    }
}

fn draft(steps: Vec<StepDraft>) -> GoalDraft {
    GoalDraft {
        name: "Statistics".into(),
        about: String::new(),
        subject: Subject::Mathematics,
        steps,
    }
}

#[test]
fn a_route_is_bounded_and_has_no_circle() {
    let ok = |s: Vec<StepDraft>| draft(s).check().map_err(|e| e.field);
    assert_eq!(ok(vec![]), Err("goal.steps"));
    assert_eq!(ok(vec![step("a", &[])]), Ok(()));
    let many = |n: usize| (0..n).map(|i| step(&format!("s{i}"), &[])).collect();
    assert_eq!(ok(many(12)), Ok(()));
    assert_eq!(ok(many(13)), Err("goal.steps"));
    assert_eq!(ok(vec![step("a", &[]), step("b", &["a"])]), Ok(()));
    let requires = Err("goal.steps.requires");
    assert_eq!(ok(vec![step("a", &["a"])]), requires);
    assert_eq!(ok(vec![step("a", &["b"]), step("b", &["a"])]), requires);
    assert_eq!(ok(vec![step("a", &[]), step("b", &["c"])]), requires);
    assert_eq!(ok(vec![step("a", &[]), step("b", &["a", "a"])]), requires);
    let three = vec![step("a", &[]), step("b", &[]), step("a", &[])];
    assert_eq!(ok(three), Err("goal.steps.id"));
    assert_eq!(ok(vec![step("a b", &[])]), Err("goal.steps.id"));
    let with = |f: fn(&mut StepDraft)| {
        let mut s = step("a", &[]);
        f(&mut s);
        ok(vec![s])
    };
    assert_eq!(with(|s| s.title = "x".repeat(60)), Ok(()));
    assert_eq!(with(|s| s.title = "x".repeat(61)), Err("goal.steps.title"));
    assert_eq!(with(|s| s.about = "x".repeat(200)), Ok(()));
    assert_eq!(with(|s| s.about = "x".repeat(201)), Err("goal.steps.about"));
    assert_eq!(with(|s| s.about = "a\u{7}".into()), Err("goal.steps.about"));
    assert_eq!(with(|s| s.minutes = 4), Err("goal.steps.minutes"));
    assert_eq!(with(|s| s.minutes = 241), Err("goal.steps.minutes"));
    let mut g = draft(vec![step("a", &[])]);
    g.name = "x".repeat(81);
    assert_eq!(g.check().map_err(|e| e.field), Err("goal.name"));
}

/// `id<requires:mark`, where the mark is `k` known, `o` opened, `h` holds, `d` holds and is
/// due, `g` a wrong last answer, `G` that and due, empty untouched.
fn facts(text: &str) -> StepFacts<'_> {
    let (head, mark) = text.split_once(':').unwrap();
    let (id, requires) = head.split_once('<').unwrap_or((head, ""));
    let skill = |firm, due| {
        let redo = true;
        vec![StepSkill { firm, due, redo }]
    };
    StepFacts {
        id,
        requires: requires.split(',').filter(|r| !r.is_empty()).collect(),
        known: mark == "k",
        opened: !matches!(mark, "" | "k"),
        skills: match mark {
            "h" => skill(HOLDS, false),
            "d" => skill(HOLDS_FIRMLY, true),
            "g" => skill(SLIPS, false),
            "G" => skill(SLIPS, true),
            "p" => skill(SETTLING, false),
            "P" => skill(SETTLING, true),
            "n" => skill(NEW, false),
            _ => Vec::new(),
        },
        emptied: mark == "w",
    }
}

#[test]
fn the_next_step_is_the_gap_then_the_prerequisite_then_the_order() {
    use NextReason::*;
    let table: &[(&str, &str, Option<NextReason>)] = &[
        // Nothing begun: the first one.
        ("a: b<a: c<b:", "next planned planned", Some(Order)),
        // One step.
        ("a:", "next", Some(Order)),
        // What is begun goes on before what follows it.
        ("a:o b<a:", "next planned", Some(Order)),
        ("a:k b<a: c<a:", "settled next planned", Some(Order)),
        ("a:h b<a:", "settled next", Some(Order)),
        // A settled step with a due review does not hold up the next one.
        ("a:d b<a:", "review next", Some(Order)),
        // A wrong last answer comes first, also when it is not the first in order.
        ("a: b:g", "planned next", Some(Gap)),
        ("a:k b<a:G c:", "settled next planned", Some(Gap)),
        // But not while what it builds on is open.
        ("a: b<a:g", "next learning", Some(Prerequisite)),
        ("a: b<a:G", "next review", Some(Prerequisite)),
        // Something else is free first; the prerequisite of what was begun wins.
        ("x: a: b<a:o", "planned next learning", Some(Prerequisite)),
        // The prerequisite of the prerequisite.
        (
            "x: a: b<a: c<b:o",
            "planned next planned learning",
            Some(Prerequisite),
        ),
        // One of two is open.
        (
            "a:h b: c<a,b:o",
            "settled next learning",
            Some(Prerequisite),
        ),
        // Below a settled step nothing is missing any more.
        (
            "x: a: b<a:k c<b:o",
            "next planned settled learning",
            Some(Order),
        ),
        // Known beats a wrong answer: the learner said so.
        ("a:k", "settled", None),
        ("a:h b<a:k", "settled settled", None),
        ("a:d", "review", None),
        // Answered right today: what builds on it is free, and it is not chosen again. Its
        // state does not change.
        ("a:p b<a:", "learning next", Some(Order)),
        ("a:p b<a: c<b:", "learning next planned", Some(Order)),
        ("a:p b:", "learning next", Some(Order)),
        ("a:p b<a:g", "learning next", Some(Gap)),
        // Only for now: a due review or a wrong answer brings it back.
        ("a:P b<a:", "next planned", Some(Order)),
        ("a:g b<a:", "next planned", Some(Gap)),
        // An opened step without a recorded answer has not passed.
        ("a:n b<a:", "next planned", Some(Order)),
        // What it builds on is still missing.
        ("x: a: b<a:p", "planned next learning", Some(Prerequisite)),
        // Nothing is left for today.
        ("a:p", "learning", None),
        ("a:h b<a:p c<b:k", "settled learning settled", None),
        ("a:d b<a:p", "review learning", None),
    ];
    for (text, states, reason) in table {
        let steps: Vec<StepFacts<'_>> = text.split(' ').map(facts).collect();
        let (got, why) = route(&steps);
        let got: Vec<String> = got
            .iter()
            .map(|s| {
                serde_json::to_value(s)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect();
        assert_eq!(got.join(" "), *states, "{text}");
        assert_eq!(why, *reason, "{text}");
    }
    assert_eq!(route(&[]), (vec![], None));
}

/// One skill that slipped, came due or has no answer keeps the whole step from passing.
#[test]
fn a_step_passes_for_now_with_all_its_skills() {
    let of = |firm, due| StepSkill {
        firm,
        due,
        redo: true,
    };
    let good = of(SETTLING, false);
    let state = |skills: Vec<StepSkill>| {
        let mut a = facts("a:o");
        a.skills = skills;
        route(&[a, facts("b<a:")]).0
    };
    for bad in [of(SLIPS, false), of(SETTLING, true), of(NEW, false)] {
        assert_eq!(
            state(vec![good, bad]),
            [StepState::Next, StepState::Planned]
        );
    }
    // A skill that holds and one answered today: passed, not settled.
    assert_eq!(
        state(vec![of(HOLDS, false), good]),
        [StepState::Learning, StepState::Next]
    );
}

/// Every route of up to four steps: the next step is one, free, and neither settled nor
/// passed for now.
#[test]
fn a_slip_with_nothing_to_redo_is_not_called() {
    let step = |redo| StepFacts {
        id: "a",
        requires: Vec::new(),
        known: false,
        opened: true,
        skills: vec![StepSkill {
            firm: SLIPS,
            due: false,
            redo,
        }],
        emptied: false,
    };
    let (_, reason) = route(&[step(true)]);
    assert_eq!(reason, Some(NextReason::Gap));
    let (states, reason) = route(&[step(false)]);
    assert_eq!((states, reason), (vec![StepState::Learning], None));
}

#[test]
fn the_next_step_is_always_free() {
    let marks = ["", "k", "o", "h", "d", "g", "p", "P"];
    let ids = ["a", "b", "c", "d"];
    let mut seen = 0;
    for n in 1..=4usize {
        let edges = n * (n - 1) / 2;
        for graph in 0..1u32 << edges {
            for code in 0..marks.len().pow(u32::try_from(n).unwrap()) {
                let mut bit = 0;
                let mut steps = Vec::new();
                for i in 0..n {
                    let mut s = facts(
                        match marks[code / marks.len().pow(i as u32) % marks.len()] {
                            "" => "a:",
                            "k" => "a:k",
                            "o" => "a:o",
                            "h" => "a:h",
                            "d" => "a:d",
                            "g" => "a:g",
                            "p" => "a:p",
                            _ => "a:P",
                        },
                    );
                    s.id = ids[i];
                    for before in &ids[..i] {
                        if graph >> bit & 1 == 1 {
                            s.requires.push(before);
                        }
                        bit += 1;
                    }
                    steps.push(s);
                }
                let settled = |id: &str| {
                    let s = steps.iter().find(|s| s.id == id).unwrap();
                    s.known || s.skills.first().is_some_and(|k| k.firm >= HOLDS)
                };
                let done = |id: &str| {
                    let s = steps.iter().find(|s| s.id == id).unwrap();
                    let passed = |k: &StepSkill| k.firm == SETTLING && !k.due;
                    settled(id) || s.skills.first().is_some_and(passed)
                };
                let (states, reason) = route(&steps);
                let next: Vec<usize> = (0..n).filter(|i| states[*i] == StepState::Next).collect();
                let open = steps.iter().any(|s| !done(s.id));
                assert_eq!(next.len(), usize::from(open));
                assert_eq!(reason.is_some(), open);
                for i in next {
                    assert!(!done(ids[i]));
                    assert!(steps[i].requires.iter().all(|r| done(r)));
                }
                // Passing for now never reads as settled.
                for (i, state) in states.iter().enumerate() {
                    assert!(*state != StepState::Settled || settled(ids[i]));
                }
                seen += 1;
            }
        }
    }
    assert!(seen > 100_000);
}

#[test]
fn a_pack_id_names_its_subject() {
    for (topic, subject) in [
        ("sine", Some(Subject::Mathematics)),
        ("atlas.ohm", Some(Subject::Physics)),
        ("atlas.binary-search", Some(Subject::Computing)),
        ("derivative", Some(Subject::Mathematics)),
        ("atlas.gradient-descent", Some(Subject::Ai)),
        ("gen.sine", None),
        ("", None),
    ] {
        assert_eq!(Subject::of_topic(topic), subject);
    }
    // Every pack the hosts ship has one, lessons too, and so has the lab.
    let shipped: &[&str] = include!("../../../packs/builtin.rs");
    for text in shipped {
        let pack = Pack::parse(text).unwrap();
        assert!(
            Subject::of_topic(pack.id().as_str()).is_some(),
            "{:?}",
            pack.id()
        );
    }
    assert!(Subject::of_topic("solids").is_some());
    assert!(PackId::new("atlas.sine").is_ok());
    for s in Subject::ALL {
        assert_eq!(Subject::parse(s.as_str()), Some(s));
        assert_eq!(serde_json::to_value(s).unwrap(), s.as_str());
    }
}

/// The last task of a topic was withdrawn: nothing is left to review, and the route goes on.
#[test]
fn a_step_whose_tasks_were_all_withdrawn_is_settled() {
    let steps = ["a:w", "b<a:"].map(facts);
    let (states, _) = route(&steps);
    assert_eq!(states, [StepState::Settled, StepState::Next]);
}
