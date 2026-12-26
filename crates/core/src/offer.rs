//! When a card is offered: its due time, the next local day of a miss (D-113) and the test
//! date of its folder (D-118). The queue and the list of skills read the same rule.

use std::collections::BTreeSet;

use crate::firm;
use crate::memory;
use crate::model::{PackId, TaskId, UtcMillis};
use crate::pack::Pack;
use crate::places::{LocalDate, offered_by};
use crate::review::{DAY_MS, TRANSFER_DELAY_MS};
use crate::schedule::{
    Card, Fsrs, MAX_DAILY_LIMIT, Queue, QueueItem, QueueReason, ReviewKind, by_id,
};

/// How one card stands in the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// Review or delayed transfer.
    pub kind: ReviewKind,
    /// Why.
    pub reason: QueueReason,
    /// Since when it is offered, or when it will be.
    pub due_utc: UtcMillis,
    /// Whether it is offered now. Not read from `due_utc`: the next day of a miss is counted
    /// in steps of 24 hours, and the last hour of a day of 25 is not the next day.
    pub open: bool,
}

/// Whether the task of `pack` with `task` takes a produced answer (a delayed transfer
/// cannot be a choice).
fn producible(packs: &[&Pack], pack: &PackId, task: &TaskId) -> bool {
    packs
        .iter()
        .find(|p| p.id() == pack)
        .and_then(|p| p.resolve(task))
        .is_some_and(|t| !t.answer.is_guessable())
}

/// When a card's delayed transfer opens, if it has one still to do.
fn transfer_open(card: &Card, packs: &[&Pack]) -> Option<UtcMillis> {
    let first = card.state.first_success_utc?;
    if card.state.transfer_utc.is_some() || !producible(packs, &card.pack, &card.task) {
        return None;
    }
    Some(first.plus_millis(TRANSFER_DELAY_MS).max(card.state.due_utc))
}

/// When a card is offered. `day` is the start of the
/// learner's day, `test` the test date of the card's folder. Nothing stored changes.
pub fn offer(
    card: &Card,
    packs: &[&Pack],
    now: UtcMillis,
    day: Option<UtcMillis>,
    test: Option<LocalDate>,
) -> Offer {
    let s = &card.state;
    let of = |kind, reason, due_utc| Offer {
        kind,
        reason,
        due_utc,
        open: due_utc <= now,
    };
    let planned = match transfer_open(card, packs) {
        Some(at) => of(ReviewKind::DelayedTransfer, QueueReason::Transfer, at),
        None => of(ReviewKind::Review, QueueReason::Due, s.due_utc),
    };
    if planned.open {
        return planned;
    }
    let by_test = day
        .zip(test)
        .and_then(|(day, test)| offered_by(s, test, day));
    let back = day.and_then(|d| memory::back_since(s, d));
    let early = [back, by_test.filter(|t| *t <= now)]
        .into_iter()
        .flatten()
        .min();
    let Some(since) = early else {
        let due = memory::offered_from(s, planned.due_utc, day);
        return Offer {
            due_utc: by_test.map_or(due, |t| t.min(due)),
            ..planned
        };
    };
    // Its delayed transfer still waits for its 24 hours; until then it is a plain review.
    let waited = s
        .first_success_utc
        .is_some_and(|f| f.plus_millis(TRANSFER_DELAY_MS) <= now);
    if waited {
        Offer {
            due_utc: since,
            open: true,
            ..planned
        }
    } else {
        of(ReviewKind::Review, QueueReason::Due, since)
    }
}

/// What the queue of the day (`today`) does not give, for a learner who wants to practise
/// now: first the due skills its limit held back, then those not due yet, each of the two
/// the weakest first (by firmness, then by how likely it is to be remembered), at most
/// `limit` of them. The day's limit does not count here. What was answered today and is not
/// due again is left out: a right answer has said what it can, and a miss comes back
/// tomorrow. `held_back` is
/// what `limit` left out, `next_due_utc` the earliest due time to come among the rest.
pub fn ahead_queue(
    cards: &[Card],
    packs: &[&Pack],
    (now, day): (UtcMillis, UtcMillis),
    limit: u32,
    today: &Queue,
    test: &dyn Fn(&Card) -> Option<LocalDate>,
    firmness: &dyn Fn(&Card) -> u8,
) -> Queue {
    let fsrs = Fsrs::default();
    let recall = |c: &Card| {
        let days = now.0.saturating_sub(c.state.last_utc.0).max(0) as f64 / DAY_MS as f64;
        c.state
            .memory
            .map_or(0.0, |m| fsrs.retrievability(days, m.stability))
    };
    let given: BTreeSet<(&PackId, &TaskId)> =
        today.items.iter().map(|i| (&i.pack, &i.task)).collect();
    let index = by_id(packs);
    let mut later: Vec<(u8, f64, Offer, &Card)> = Vec::new();
    let mut next_due: Option<UtcMillis> = None;
    for c in cards {
        let of_card = index.get(&c.pack).map_or(&[][..], Vec::as_slice);
        let known = of_card.iter().any(|p| p.resolve(&c.task).is_some());
        if !known || given.contains(&(&c.pack, &c.task)) {
            continue;
        }
        let o = offer(c, of_card, now, Some(day), test(c));
        let due = o.due_utc;
        if o.open || firm::may_go_ahead(&c.state, day) {
            later.push((firmness(c), recall(c), o, c));
        } else {
            next_due = Some(next_due.map_or(due, |n| n.min(due)));
        }
    }
    later.sort_by(|a, b| {
        let last = |x: &(u8, f64, Offer, &Card)| (x.2.due_utc, x.3.pack.clone(), x.3.task.clone());
        (!a.2.open, a.0)
            .cmp(&(!b.2.open, b.0))
            .then(a.1.total_cmp(&b.1))
            .then_with(|| last(a).cmp(&last(b)))
    });
    let rest = later.split_off(later.len().min(limit.min(MAX_DAILY_LIMIT) as usize));
    let items: Vec<QueueItem> = later
        .into_iter()
        .map(|(_, _, o, c)| QueueItem {
            pack: c.pack.clone(),
            task: c.task.clone(),
            // A delayed transfer that is not open yet is a plain review.
            kind: if o.open { o.kind } else { ReviewKind::Review },
            reason: QueueReason::Ahead,
            due_utc: o.due_utc,
        })
        .collect();
    Queue {
        remaining_today: limit
            .min(MAX_DAILY_LIMIT)
            .saturating_sub(u32::try_from(items.len()).unwrap_or(u32::MAX)),
        items,
        held_back: u32::try_from(rest.len()).unwrap_or(u32::MAX),
        next_due_utc: rest
            .iter()
            .filter(|r| !r.2.open)
            .map(|r| r.2.due_utc)
            .chain(next_due)
            .min(),
    }
}
