//! Stage 04 scheduler (D-30): FSRS with injected time, the rating rule, delayed transfer
//! at least a day after the first success, the due queue (daily limit, interleaving
//! across topics, seeded order) and the misconception-keyed repair rule. Every timestamp
//! is fixed; property tests check that intervals are never negative and never shrink as
//! the rating improves.

use atlas_core::model::{PackId, TaskId, UtcMillis};
use atlas_core::offer::{ahead_queue, offer};
use atlas_core::pack::Pack;
use atlas_core::review::{
    DAY_MS, Grade, Memory, ReviewOutcome, ReviewScheduler, ReviewState, TRANSFER_DELAY_MS,
};
use atlas_core::schedule::{
    Card, Fsrs, MisconceptionEvent, QueueReason, QueueRequest, ReviewKind, S_MAX, S_MIN, due_queue,
    repair_targets,
};
use atlas_core::withdrawn::Withdrawn;
use proptest::prelude::*;

/// 2026-12-16 09:00 UTC.
const T0: i64 = 1_797_411_600_000;

fn at(days: i64, minutes: i64) -> UtcMillis {
    UtcMillis(T0 + days * DAY_MS + minutes * 60_000)
}

fn pack(name: &str) -> Pack {
    let path = format!("{}/../../packs/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Pack::parse(&std::fs::read_to_string(path).expect("pack file")).expect("valid pack")
}

fn pid(s: &str) -> PackId {
    PackId::new(s).expect("id")
}

fn tid(s: &str) -> TaskId {
    TaskId::new(s).expect("id")
}

fn card(pack: &str, task: &str, state: ReviewState) -> Card {
    Card {
        pack: pid(pack),
        task: tid(task),
        state,
    }
}

fn req(now: UtcMillis, limit: u32, answered_today: u32, seed: u64) -> QueueRequest {
    QueueRequest {
        now,
        limit,
        answered_today,
        seed,
        day_start: None,
    }
}

#[test]
fn deterministic_due_times_with_fixed_timestamps() {
    let f = Fsrs::default();
    let s1 = f.review(None, Grade::FirstTry, at(0, 0));
    // FSRS-6: a first "good" has stability w2 = 2.3065 days, due in 2 days.
    assert_eq!(s1.due_utc, at(2, 0));
    assert_eq!(s1.first_success_utc, Some(at(0, 0)));
    let s2 = f.review(Some(&s1), Grade::FirstTry, at(2, 0));
    let s3 = f.review(Some(&s1), Grade::FirstTry, at(2, 0));
    assert_eq!(s2, s3, "same input, same state");
    assert!(s2.due_utc > at(4, 0), "the interval grows after a success");
    let lapse = f.review(Some(&s2), Grade::NotYet, s2.due_utc);
    assert_eq!(lapse.lapses, 1);
    assert!(lapse.due_utc.0 - s2.due_utc.0 < s2.due_utc.0 - at(2, 0).0);
    assert_eq!(lapse.first_success_utc, Some(at(0, 0)), "history is kept");
    // The scheduler records itself (reference DATA.md).
    assert_eq!(lapse.scheduler.name, "fsrs");
    assert!(lapse.scheduler.params.contains("retention=0.9"));
}

#[test]
fn a_fixed_delay_state_from_stage_01_continues_under_fsrs() {
    let old: ReviewState = serde_json::from_str(
        r#"{"due_utc":1797498540000,"reps":1,"lapses":1,"last_utc":1797412140000,"scheduler":{"name":"fixed_delay","version":1,"params":"delay_ms=86400000"}}"#,
    )
    .expect("stage 01 state");
    let next = Fsrs::default().review(Some(&old), Grade::FirstTry, at(3, 0));
    assert_eq!((next.reps, next.lapses), (2, 1));
    assert_eq!(next.memory.map(|m| m.stability), Some(2.3065));
}

#[test]
fn delayed_transfer_counts_only_a_day_after_the_first_success() {
    let f = Fsrs::default();
    let first = f.review(None, Grade::FirstTry, at(0, 0));
    let early = f.review(
        Some(&first),
        Grade::DelayedTransfer,
        UtcMillis(at(0, 0).0 + TRANSFER_DELAY_MS - 1),
    );
    assert_eq!(early.last_grade, Some(Grade::FirstTry));
    assert_eq!(early.transfer_utc, None);
    let late = f.review(Some(&first), Grade::DelayedTransfer, at(1, 0));
    assert_eq!(late.last_grade, Some(Grade::DelayedTransfer));
    assert_eq!(late.transfer_utc, Some(at(1, 0)));
    // A delayed transfer is rated easy: its interval is at least a good review's.
    let good = f.review(Some(&first), Grade::FirstTry, at(1, 0));
    assert!(late.due_utc >= good.due_utc);
}

#[test]
fn the_queue_offers_a_delayed_transfer_no_earlier_than_a_day_after_success() {
    let sine = pack("sine");
    let f = Fsrs::default();
    // sine-30 is a numeric task (a produced answer).
    let s = f.review(None, Grade::FirstTry, at(0, 0));
    let cards = [card("atlas.sine", "sine-30", s.clone())];
    let packs = [&sine];
    let q = due_queue(&cards, &[], &packs, req(at(0, 23 * 60), 20, 0, 1));
    assert!(q.items.is_empty());
    assert_eq!(q.next_due_utc, Some(s.due_utc.max(at(1, 0))));
    let q = due_queue(&cards, &[], &packs, req(s.due_utc, 20, 0, 1));
    assert_eq!(q.items.len(), 1);
    assert_eq!(q.items[0].kind, ReviewKind::DelayedTransfer);
    assert_eq!(q.items[0].reason, QueueReason::Transfer);
    // A choice task never becomes a delayed transfer.
    let choice = card("atlas.sine", "sign-210", s.clone());
    let q = due_queue(&[choice], &[], &packs, req(s.due_utc, 20, 0, 1));
    assert_eq!(q.items[0].kind, ReviewKind::Review);
    // After a counted transfer the skill is an ordinary review again.
    let done = f.review(Some(&s), Grade::DelayedTransfer, at(2, 0));
    let q = due_queue(
        &[card("atlas.sine", "sine-30", done.clone())],
        &[],
        &packs,
        req(done.due_utc, 20, 0, 1),
    );
    assert_eq!(q.items[0].kind, ReviewKind::Review);
}

/// The queues look a pack up by its identifier: every card gets what a search through all
/// packs gives, also when two packs share an identifier (the first one with the task counts,
/// a produced answer is read from the first) and when a card's pack or task is not there.
#[test]
fn the_queue_finds_every_pack_as_a_search_through_all_would() {
    let sine = pack("sine");
    let other = Pack::parse(&sine.canonical_json().replace("\"sine-30\"", "\"sine-31\""))
        .expect("the same identifier, another task");
    let rest: Vec<Pack> = ["ohm", "slope", "parabola"].into_iter().map(pack).collect();
    let mut packs: Vec<&Pack> = rest.iter().collect();
    packs.insert(1, &sine);
    packs.push(&other);
    let f = Fsrs::default();
    let state = f.review(None, Grade::FirstTry, at(0, 0));
    let mut cards: Vec<Card> = rest
        .iter()
        .chain([&sine])
        .flat_map(|p| {
            p.listed()
                .map(|t| card(p.id().as_str(), t.id.as_str(), state.clone()))
        })
        .collect();
    cards.push(card("atlas.sine", "sine-31", state.clone()));
    let there = cards.len();
    cards.push(card("atlas.sine", "gone", state.clone()));
    cards.push(card("atlas.gone", "sine-30", state));
    let now = at(10, 0);
    let day = atlas_core::schedule::day_start(None, now);
    let q = due_queue(&cards, &[], &packs, req(now, 200, 0, 3));
    assert_eq!(q.items.len(), there);
    for i in &q.items {
        let c = cards
            .iter()
            .find(|c| c.pack == i.pack && c.task == i.task)
            .expect("a card");
        let o = offer(c, &packs, now, day, None);
        assert_eq!(
            (i.kind, &i.reason, i.due_utc),
            (o.kind, &o.reason, o.due_utc)
        );
    }
    // And the queue of what is not due yet.
    let soon = at(0, 1);
    let today = due_queue(&cards, &[], &packs, req(soon, 200, 0, 3));
    assert!(today.items.is_empty());
    let when = (soon, at(-1, 0));
    let ahead = ahead_queue(&cards, &packs, when, 200, &today, &|_| None, &|_| 0);
    let waits = cards[..there]
        .iter()
        .map(|c| offer(c, &packs, soon, Some(when.1), None).due_utc)
        .min();
    let seen = ahead
        .items
        .iter()
        .map(|i| i.due_utc)
        .chain(ahead.next_due_utc);
    assert_eq!(seen.min(), waits);
}

#[test]
fn the_queue_interleaves_topics_and_keeps_the_daily_limit() {
    let packs: Vec<Pack> = ["sine", "ohm", "slope"].into_iter().map(pack).collect();
    let refs: Vec<&Pack> = packs.iter().collect();
    let f = Fsrs::default();
    let mut cards = Vec::new();
    for p in &packs {
        for t in p.tasks().iter().take(4) {
            cards.push(Card {
                pack: p.id().clone(),
                task: t.id.clone(),
                state: f.review(None, Grade::AfterRetries, at(0, 0)),
            });
        }
    }
    let now = at(10, 0);
    let q = due_queue(&cards, &[], &refs, req(now, 20, 0, 7));
    assert_eq!(q.items.len(), 12);
    for w in q.items.windows(2) {
        assert_ne!(w[0].pack, w[1].pack, "two items of one topic in a row");
    }
    // Same seed, same order; another seed may order the topics differently.
    assert_eq!(q, due_queue(&cards, &[], &refs, req(now, 20, 0, 7)));
    let orders: std::collections::BTreeSet<Vec<String>> = (0..16)
        .map(|seed| {
            due_queue(&cards, &[], &refs, req(now, 20, 0, seed)).items[..3]
                .iter()
                .map(|i| i.pack.as_str().to_owned())
                .collect()
        })
        .collect();
    assert!(orders.len() > 1, "the topic order depends on the seed");
    // Daily limit: answers given today count against it.
    let q = due_queue(&cards, &[], &refs, req(now, 5, 2, 7));
    assert_eq!(q.items.len(), 3);
    assert_eq!(q.held_back, 9);
    assert_eq!(q.remaining_today, 0);
    let q = due_queue(&cards, &[], &refs, req(now, 5, 9, 7));
    assert!(q.items.is_empty());
    // Unknown packs and tasks are left out.
    let stray = card("gen.unknown", "x", f.review(None, Grade::NotYet, at(0, 0)));
    let q = due_queue(&[stray], &[], &refs, req(now, 20, 0, 7));
    assert!(q.items.is_empty());
}

#[test]
fn a_repeated_misconception_brings_a_targeted_item_forward() {
    let lab = atlas_core::lab::solids_pack().expect("lab pack");
    let packs = [&lab];
    let ev = |task: &str, source: &str, minutes| MisconceptionEvent {
        pack: pid("atlas.solids"),
        task: tid(task),
        tag: "cone-half-cylinder".into(),
        source: source.into(),
        at: at(0, minutes),
    };
    // Twice in one session: not yet a repeat across sessions.
    let once = [ev("predict-cone", "s-1", 1), ev("predict-cone", "s-1", 2)];
    assert!(repair_targets(&once, &packs, &[], &Withdrawn::default()).is_empty());
    // In a second session: the first other task naming the tag comes forward.
    let twice = [ev("predict-cone", "s-1", 1), ev("predict-cone", "s-2", 30)];
    let targets = repair_targets(&twice, &packs, &[], &Withdrawn::default());
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].task.as_str(), "cone-volume");
    assert_eq!(targets[0].occurrences, 2);
    assert_eq!(targets[0].since, at(0, 30));
    // Seen on every task that names it: the first with a produced answer (the choice
    // task predict-cone comes first in the pack but can be guessed).
    let everywhere = [
        ev("predict-cone", "s-1", 1),
        ev("cone-volume", "s-2", 2),
        ev("cone-formula", "s-3", 3),
    ];
    assert_eq!(
        repair_targets(&everywhere, &packs, &[], &Withdrawn::default())[0]
            .task
            .as_str(),
        "cone-volume"
    );
    // Seen only on the produced tasks: still a produced task, never the guessable one.
    let produced = [ev("cone-volume", "s-1", 1), ev("cone-formula", "s-2", 2)];
    assert_eq!(
        repair_targets(&produced, &packs, &[], &Withdrawn::default())[0]
            .task
            .as_str(),
        "cone-volume"
    );
    // The repair item leads the queue even though nothing is due, and counts once.
    let f = Fsrs::default();
    let not_due = card(
        "atlas.solids",
        "cone-volume",
        f.review(None, Grade::FirstTry, at(0, 0)),
    );
    let q = due_queue(
        std::slice::from_ref(&not_due),
        &targets,
        &packs,
        req(at(0, 31), 20, 0, 3),
    );
    assert_eq!(q.items.len(), 1);
    assert_eq!(
        q.items[0].reason,
        QueueReason::Repair {
            tag: "cone-half-cylinder".into(),
            occurrences: 2
        }
    );
    // An independent success on the target after the latest appearance resolves it.
    let fixed = card(
        "atlas.solids",
        "cone-volume",
        f.review(None, Grade::FirstTry, at(0, 40)),
    );
    assert!(
        repair_targets(
            &twice,
            &packs,
            std::slice::from_ref(&fixed),
            &Withdrawn::default()
        )
        .is_empty()
    );
    // Help does not resolve it.
    let helped = card(
        "atlas.solids",
        "cone-volume",
        f.review(None, Grade::Assisted, at(0, 40)),
    );
    assert_eq!(
        repair_targets(&twice, &packs, &[helped], &Withdrawn::default()).len(),
        1
    );
    // A pack the caller does not know is ignored.
    assert!(repair_targets(&twice, &[], &[], &Withdrawn::default()).is_empty());
}

/// D-113 also for a repair: missed on its day, it rests until the next one. Missed under a
/// clock that was days ahead, it does not wait for that day.
#[test]
fn a_repair_missed_today_waits_until_tomorrow() {
    let f = Fsrs::default();
    let solids = atlas_core::lab::solids_pack().expect("lab pack");
    let packs = [&solids];
    let event = |source: &str, h| MisconceptionEvent {
        pack: pid("atlas.solids"),
        task: tid("predict-cone"),
        tag: "cone-half-cylinder".into(),
        source: source.into(),
        at: at(0, h),
    };
    let events = [event("s-1", 1), event("s-2", 2)];
    let reasons = |last: Option<(Grade, UtcMillis)>, now: UtcMillis| {
        let cards: Vec<Card> = last
            .iter()
            .map(|(g, t)| card("atlas.solids", "cone-volume", f.review(None, *g, *t)))
            .collect();
        let targets = repair_targets(&events, &packs, &cards, &Withdrawn::default());
        let q = due_queue(&cards, &targets, &packs, req(now, 20, 0, 1));
        let is_repair = |r: &QueueReason| matches!(r, QueueReason::Repair { .. });
        q.items
            .iter()
            .map(|i| is_repair(&i.reason))
            .collect::<Vec<_>>()
    };
    for grade in [Grade::NotYet, Grade::Assisted] {
        let same_day = reasons(Some((grade, at(0, 5))), at(0, 6));
        assert_eq!(same_day, Vec::<bool>::new());
        assert_eq!(reasons(Some((grade, at(0, 5))), at(1, 0)), [true]);
        assert_eq!(reasons(Some((grade, at(3, 5))), at(0, 6)), [true]);
    }
    // Not asked yet today: it comes at once, as before.
    assert_eq!(reasons(None, at(0, 6)), [true]);
}

#[test]
fn a_picking_target_is_resolved_by_any_unassisted_success() {
    // In the sine pack only the multi-select task names this tag.
    let sine = Pack::parse(include_str!("../../../packs/sine.json")).expect("sine");
    let packs = [&sine];
    let ev = |source: &str, minutes| MisconceptionEvent {
        pack: pid("atlas.sine"),
        task: tid("same-sine"),
        tag: "reflect-across-horizontal-axis".into(),
        source: source.into(),
        at: at(0, minutes),
    };
    let twice = [ev("s-1", 1), ev("s-2", 2)];
    assert_eq!(
        repair_targets(&twice, &packs, &[], &Withdrawn::default())[0]
            .task
            .as_str(),
        "same-sine"
    );
    let f = Fsrs::default();
    let weak = card(
        "atlas.sine",
        "same-sine",
        f.review(None, Grade::WeakFirstTry, at(0, 3)),
    );
    assert!(repair_targets(&twice, &packs, &[weak], &Withdrawn::default()).is_empty());
    let helped = card(
        "atlas.sine",
        "same-sine",
        f.review(None, Grade::Assisted, at(0, 3)),
    );
    assert_eq!(
        repair_targets(&twice, &packs, &[helped], &Withdrawn::default()).len(),
        1
    );
}

fn memory() -> impl Strategy<Value = Memory> {
    (S_MIN..S_MAX, 1.0f64..=10.0).prop_map(|(stability, difficulty)| Memory {
        stability,
        difficulty,
    })
}

proptest! {
    #[test]
    fn intervals_are_never_negative_and_states_stay_in_range(
        m in memory(),
        elapsed in 0i64..=4000 * DAY_MS,
        r in 1u8..=4,
    ) {
        let f = Fsrs::default();
        let prev = f.next(None, ReviewOutcome::Good, UtcMillis(T0));
        let prev = ReviewState { memory: Some(m), ..prev };
        let now = UtcMillis(T0 + elapsed);
        let outcome = ReviewOutcome::ALL[usize::from(r - 1)];
        let next = f.next(Some(&prev), outcome, now);
        prop_assert!(next.due_utc.0 - now.0 >= DAY_MS);
        let mem = next.memory.expect("fsrs memory");
        prop_assert!(mem.stability.is_finite() && (S_MIN..=S_MAX).contains(&mem.stability));
        prop_assert!((1.0..=10.0).contains(&mem.difficulty));
        // The state reads back through its own validation.
        let text = serde_json::to_string(&next).expect("json");
        prop_assert_eq!(serde_json::from_str::<ReviewState>(&text).expect("valid"), next);
    }

    #[test]
    fn intervals_are_monotone_in_the_rating(
        m in memory(),
        elapsed in 0i64..=4000 * DAY_MS,
    ) {
        let f = Fsrs::default();
        let prev = ReviewState { memory: Some(m), ..f.next(None, ReviewOutcome::Good, UtcMillis(T0)) };
        let now = UtcMillis(T0 + elapsed);
        let due: Vec<i64> = ReviewOutcome::ALL
            .iter()
            .map(|&o| f.next(Some(&prev), o, now).due_utc.0)
            .collect();
        for w in due.windows(2) {
            prop_assert!(w[0] <= w[1], "{:?}", due);
        }
        let stab: Vec<f64> = ReviewOutcome::ALL
            .iter()
            .map(|&o| f.next(Some(&prev), o, now).memory.expect("memory").stability)
            .collect();
        for w in stab.windows(2) {
            prop_assert!(w[0] <= w[1] * (1.0 + 1e-12), "{:?}", stab);
        }
    }

    #[test]
    fn first_reviews_are_monotone_in_the_grade(t in 0i64..=10_000 * DAY_MS) {
        let f = Fsrs::default();
        let now = UtcMillis(t);
        let due: Vec<i64> = Grade::ALL.iter().map(|&g| f.review(None, g, now).due_utc.0).collect();
        for w in due.windows(2) {
            prop_assert!(w[0] <= w[1]);
        }
    }

    #[test]
    fn the_queue_never_exceeds_the_limit(limit in 0u32..30, answered in 0u32..30, seed in any::<u64>()) {
        let sine = pack("sine");
        let f = Fsrs::default();
        let cards: Vec<Card> = sine.tasks().iter().map(|t| Card {
            pack: sine.id().clone(),
            task: t.id.clone(),
            state: f.review(None, Grade::NotYet, UtcMillis(T0)),
        }).collect();
        let q = due_queue(&cards, &[], &[&sine], req(at(5, 0), limit, answered, seed));
        prop_assert!(q.items.len() as u32 <= limit.saturating_sub(answered));
        prop_assert_eq!(q.items.len() as u32 + q.held_back, cards.len() as u32);
    }
}

/// Days until the next review after each grade of `grades`, each answer given exactly when
/// the previous one falls due.
fn interval_chain(grades: &[Grade]) -> Vec<i64> {
    let f = Fsrs::default();
    let mut state: Option<ReviewState> = None;
    let mut now = at(0, 0);
    grades
        .iter()
        .map(|g| {
            let next = f.review(state.as_ref(), *g, now);
            let days = (next.due_utc.0 - now.0) / DAY_MS;
            now = next.due_utc;
            state = Some(next);
            days
        })
        .collect()
}

/// SC-20 of the tutor pedagogy work (docs/proposals/atlas-tutor, package WP-00): reference
/// interval chains of today's scheduler with the default weights, compared at equal answer
/// counts. They are the baseline the schedule policy comparison (WP-09a) starts from; they
/// say nothing about learners.
#[test]
fn sc_20_reference_interval_chains() {
    use Grade::{AfterRetries as Hard, FirstTry as Good, NotYet as Again};
    assert_eq!(
        interval_chain(&[Good; 10]),
        [2, 11, 46, 163, 497, 1346, 3292, 7398, 15466, 30394]
    );
    let mut hard_first = vec![Hard];
    hard_first.extend([Good; 9]);
    assert_eq!(
        interval_chain(&hard_first),
        [1, 5, 17, 50, 133, 321, 714, 1480, 2887, 5348]
    );
    assert_eq!(
        interval_chain(&[Hard; 10]),
        [1, 3, 7, 12, 18, 25, 33, 42, 52, 62]
    );
    let mut lapse = vec![Good, Good, Good, Again];
    lapse.extend([Good; 6]);
    assert_eq!(
        interval_chain(&lapse),
        [2, 11, 46, 3, 8, 19, 42, 86, 166, 307]
    );
    // One lapse on day 59: the memory before and after it.
    let f = Fsrs::default();
    let mut state = f.review(None, Good, at(0, 0));
    for _ in 0..2 {
        let due = state.due_utc;
        state = f.review(Some(&state), Good, due);
    }
    let before = state.memory.expect("memory");
    assert_eq!(state.due_utc, at(59, 0));
    let after = f
        .review(Some(&state), Again, state.due_utc)
        .memory
        .expect("memory");
    let round = |x: f64| (x * 1000.0).round() / 1000.0;
    assert_eq!(
        (round(before.stability), round(before.difficulty)),
        (46.28, 2.104)
    );
    assert_eq!(
        (round(after.stability), round(after.difficulty)),
        (2.933, 7.39)
    );
}
