//! The FSRS scheduler (D-30) and the due queue: what to review today, in which order.
//!
//! [`Fsrs`] implements [`ReviewScheduler`] with the published FSRS-6 formulas and their
//! default parameters ([`FSRS6_DEFAULT_WEIGHTS`]), computed in `f64` without a clock or
//! randomness: the elapsed time is the whole days between the previous review and the
//! injected `now`. `crates/core/tests/fsrs_reference.rs` compares every step with the
//! `fsrs` crate (open-spaced-repetition, FSRS-6 mode), the reference implementation.
//!
//! [`due_queue`] turns review states into today's queue: misconception repairs first
//! ([`repair_targets`]), then due reviews interleaved across topics with a seeded topic
//! order, capped by a daily limit. A skill whose first independent success lies at least
//! a day back and that has a produced answer (not a choice) comes back as a delayed
//! transfer item until a transfer counts.

use std::collections::{BTreeMap, BTreeSet};

use crate::answer::{Answer, AnswerError, Expected, Feedback, Verdict};
use crate::memory;
use crate::model::{AttemptMode, PackId, Revision, TaskId, UtcMillis};
use crate::offer::offer;
use crate::pack::{Pack, Task};
use crate::places::LocalDate;
use crate::review::{
    DAY_MS, Grade, Memory, ReviewOutcome, ReviewScheduler, ReviewState, SchedulerInfo,
};
use crate::rng::SplitMix64;
use crate::session::Repair;
use crate::withdrawn::Withdrawn;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// FSRS-6 default parameters `w0..w20` (the `fsrs` crate's `FSRS6_DEFAULT_PARAMETERS`).
pub const FSRS6_DEFAULT_WEIGHTS: [f64; 21] = [
    0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796, 1.4835,
    0.0614, 0.2629, 1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542,
];
/// Smallest stability in days.
pub const S_MIN: f64 = 0.0001;
/// Largest stability in days (100 years).
pub const S_MAX: f64 = 36_500.0;
/// Target probability of recall when a review falls due.
pub const DEFAULT_RETENTION: f64 = 0.9;
/// Longest interval in days.
pub const MAX_INTERVAL_DAYS: u32 = 36_500;
/// Default daily limit of review items.
pub const DEFAULT_DAILY_LIMIT: u32 = 20;
/// Most review items one queue may hold, whatever the requested limit.
pub const MAX_DAILY_LIMIT: u32 = 200;
/// Distinct sessions or reviews in which a misconception must appear before the scheduler
/// brings a targeted item forward.
pub const REPAIR_REPEAT: usize = 2;

/// FSRS-6 with fixed parameters. Pure: the result depends only on the arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct Fsrs {
    /// Parameters `w0..w20`.
    pub w: [f64; 21],
    /// Target recall probability when the review falls due, in `0.7..=0.97`.
    pub retention: f64,
    /// Longest interval in days.
    pub max_interval_days: u32,
}

impl Default for Fsrs {
    fn default() -> Fsrs {
        Fsrs {
            w: FSRS6_DEFAULT_WEIGHTS,
            retention: DEFAULT_RETENTION,
            max_interval_days: MAX_INTERVAL_DAYS,
        }
    }
}

impl Fsrs {
    fn decay(&self) -> f64 {
        -self.w[20]
    }

    fn factor(&self) -> f64 {
        0.9f64.powf(1.0 / self.decay()) - 1.0
    }

    /// Probability of recall after `days` with stability `s`.
    pub fn retrievability(&self, days: f64, s: f64) -> f64 {
        (days / s * self.factor() + 1.0).powf(self.decay())
    }

    /// Initial memory after the first review with rating `r` (1..4).
    pub fn initial(&self, r: u8) -> Memory {
        let r = r.clamp(1, 4);
        Memory {
            stability: self.w[usize::from(r) - 1].clamp(S_MIN, S_MAX),
            difficulty: self.init_difficulty(f64::from(r)).clamp(1.0, 10.0),
        }
    }

    fn init_difficulty(&self, r: f64) -> f64 {
        self.w[4] - (self.w[5] * (r - 1.0)).exp() + 1.0
    }

    fn next_difficulty(&self, d: f64, r: f64) -> f64 {
        let delta = -self.w[6] * (r - 3.0);
        let damped = d + delta * (10.0 - d) / 9.0;
        let reverted = self.w[7] * (self.init_difficulty(4.0) - damped) + damped;
        reverted.clamp(1.0, 10.0)
    }

    /// Memory after a review with rating `r` (1..4) `days` whole days after the
    /// previous one. Same-day reviews (`days == 0`) use the short-term formula.
    pub fn step(&self, m: Memory, days: u32, r: u8) -> Memory {
        let w = &self.w;
        let r = f64::from(r.clamp(1, 4));
        let (s, d) = (m.stability, m.difficulty);
        let stability = if days == 0 {
            let sinc = (w[17] * (r - 3.0 + w[18])).exp() * s.powf(-w[19]);
            s * if r >= 2.0 { sinc.max(1.0) } else { sinc }
        } else {
            let p = self.retrievability(f64::from(days), s);
            if r == 1.0 {
                let forget = w[11]
                    * d.powf(-w[12])
                    * ((s + 1.0).powf(w[13]) - 1.0)
                    * ((1.0 - p) * w[14]).exp();
                forget.min(s / (w[17] * w[18]).exp())
            } else {
                let hard = if r == 2.0 { w[15] } else { 1.0 };
                let easy = if r == 4.0 { w[16] } else { 1.0 };
                s * (1.0
                    + w[8].exp()
                        * (11.0 - d)
                        * s.powf(-w[9])
                        * (((1.0 - p) * w[10]).exp() - 1.0)
                        * hard
                        * easy)
            }
        };
        Memory {
            stability: if stability.is_finite() {
                stability.clamp(S_MIN, S_MAX)
            } else {
                S_MAX
            },
            difficulty: self.next_difficulty(d, r),
        }
    }

    /// Whole days until recall falls to the target retention, at least 1 and at most
    /// [`Fsrs::max_interval_days`].
    pub fn interval_days(&self, s: f64) -> u32 {
        let raw = s / self.factor() * (self.retention.powf(1.0 / self.decay()) - 1.0);
        let max = f64::from(self.max_interval_days.max(1));
        if raw.is_finite() {
            raw.round().clamp(1.0, max) as u32
        } else {
            self.max_interval_days.max(1)
        }
    }
}

impl ReviewScheduler for Fsrs {
    fn info(&self) -> SchedulerInfo {
        let w: Vec<String> = self.w.iter().map(|x| format!("{x}")).collect();
        SchedulerInfo {
            name: "fsrs".to_owned(),
            version: 6,
            params: format!(
                "w={};retention={};max_interval_days={}",
                w.join(","),
                self.retention,
                self.max_interval_days
            ),
        }
    }

    fn next(
        &self,
        previous: Option<&ReviewState>,
        outcome: ReviewOutcome,
        now: UtcMillis,
    ) -> ReviewState {
        let r = outcome.rating();
        // A state without FSRS memory (fixed delay, stage 01) starts as a new card; its
        // counters and evidence are kept.
        let memory = match previous.and_then(|p| p.memory.map(|m| (m, p.last_utc))) {
            None => self.initial(r),
            Some((m, last)) => {
                let days = (now.0.saturating_sub(last.0)).max(0) / DAY_MS;
                self.step(m, u32::try_from(days).unwrap_or(u32::MAX), r)
            }
        };
        let days = i64::from(self.interval_days(memory.stability));
        ReviewState::carried(
            previous,
            now.plus_millis(days.saturating_mul(DAY_MS)),
            outcome,
            now,
            self.info(),
            Some(memory),
        )
    }
}

// ---------------------------------------------------------------- due queue

/// The scheduling memory of one task, as the queue sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    /// Pack (the topic).
    pub pack: PackId,
    /// Task.
    pub task: TaskId,
    /// Its review state.
    pub state: ReviewState,
}

/// A misconception recorded on an answer (session attempt or review answer).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MisconceptionEvent {
    /// Pack.
    pub pack: PackId,
    /// Task the wrong answer was given on.
    pub task: TaskId,
    /// The catalogued tag.
    pub tag: String,
    /// Where it was recorded: a session or a review answer identifier. Two events from
    /// one source count once.
    pub source: String,
    /// When.
    pub at: UtcMillis,
}

/// A misconception that repeated across sessions and the task chosen to repair it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepairTarget {
    /// Pack.
    pub pack: PackId,
    /// The task brought forward: one whose catalogue names the tag, preferring a task
    /// where the learner has not shown it yet.
    pub task: TaskId,
    /// The misconception tag.
    pub tag: String,
    /// Distinct sessions or reviews where it appeared.
    pub occurrences: u32,
    /// The latest appearance; the target is due from then.
    pub since: UtcMillis,
}

/// The repair rule: a tag recorded in at least [`REPAIR_REPEAT`] distinct sources of
/// one pack brings forward a task whose catalogue names that tag. The target is the
/// first in pack order of: a task with a produced answer where the tag was not
/// recorded, a task with a produced answer, a picking task where it was not recorded,
/// any task naming it. The repair is resolved, and not listed, once the target task has
/// an independent success after the latest appearance (for a picking target, whose
/// best grade is [`Grade::WeakFirstTry`], any success). Events for packs not in `packs`
/// are ignored, and a withdrawn task is never the target. Sorted by `since`, then pack, then
/// tag.
pub fn repair_targets(
    events: &[MisconceptionEvent],
    packs: &[&Pack],
    cards: &[Card],
    gone: &Withdrawn,
) -> Vec<RepairTarget> {
    let mut groups: BTreeMap<(&str, &str), Vec<&MisconceptionEvent>> = BTreeMap::new();
    for e in events {
        groups
            .entry((e.pack.as_str(), e.tag.as_str()))
            .or_default()
            .push(e);
    }
    let mut out = Vec::new();
    for ((pack_id, tag), list) in groups {
        let sources: BTreeSet<&str> = list.iter().map(|e| e.source.as_str()).collect();
        if sources.len() < REPAIR_REPEAT {
            continue;
        }
        let Some(pack) = packs.iter().find(|p| p.id().as_str() == pack_id) else {
            continue;
        };
        let seen: BTreeSet<&str> = list.iter().map(|e| e.task.as_str()).collect();
        let naming: Vec<(&TaskId, bool)> = pack
            .listed()
            .filter(|t| t.misconceptions.iter().any(|m| m.tag == tag))
            .filter(|t| !gone.holds(pack.id(), &t.id))
            .map(|t| (&t.id, t.answer.is_guessable()))
            .collect();
        let pick = |guessable: bool, unseen: bool| {
            naming
                .iter()
                .find(|(t, g)| *g == guessable && (!unseen || !seen.contains(t.as_str())))
        };
        let Some(&(task, picking)) = pick(false, true)
            .or_else(|| pick(false, false))
            .or_else(|| pick(true, true))
            .or(naming.first())
        else {
            continue;
        };
        let since = list.iter().map(|e| e.at).max().unwrap_or(UtcMillis(0));
        let resolved = cards.iter().any(|c| {
            c.pack.as_str() == pack_id
                && &c.task == task
                && c.state.last_utc > since
                && c.state.last_grade.is_some_and(|g| {
                    g.is_independent_success()
                        || (picking && g.is_success() && g != Grade::Assisted)
                })
        });
        if !resolved {
            out.push(RepairTarget {
                pack: pack.id().clone(),
                task: task.clone(),
                tag: tag.to_owned(),
                occurrences: sources.len() as u32,
                since,
            });
        }
    }
    out.sort_by(|a, b| (a.since, &a.pack, &a.tag).cmp(&(b.since, &b.pack, &b.tag)));
    out
}

/// What kind of answer a queue item asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewKind {
    /// An ordinary review: answered once, graded at once.
    Review,
    /// A delayed transfer: a produced answer at least a day after the first independent
    /// success; a correct one is graded [`Grade::DelayedTransfer`].
    DelayedTransfer,
}

/// Why an item is in the queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum QueueReason {
    /// The scheduler's due time has passed.
    Due,
    /// A delayed transfer is open for this skill.
    Transfer,
    /// A misconception repeated across sessions.
    Repair {
        /// The tag.
        tag: String,
        /// Distinct sessions or reviews where it appeared.
        occurrences: u32,
    },
    /// Not due: the learner practises ahead ([`crate::offer::ahead_queue`]).
    Ahead,
}

/// One item of today's queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueItem {
    /// Pack (the topic).
    pub pack: PackId,
    /// Task.
    pub task: TaskId,
    /// Review or delayed transfer.
    pub kind: ReviewKind,
    /// Why it is here.
    #[serde(flatten)]
    pub reason: QueueReason,
    /// Since when it is due.
    pub due_utc: UtcMillis,
}

/// Inputs of [`due_queue`] besides the cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueRequest {
    /// Current time.
    pub now: UtcMillis,
    /// Review items to offer per day (capped at [`MAX_DAILY_LIMIT`]).
    pub limit: u32,
    /// Review answers already given today (they count against the limit).
    pub answered_today: u32,
    /// Seed of the topic order (the host uses the day, so the order is stable for a day).
    pub seed: u64,
    /// The start of the learner's day, as [`day_start`] reads it: without one the UTC day,
    /// and an implausible one brings no card back early.
    #[serde(default)]
    pub day_start: Option<UtcMillis>,
}

/// Today's queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// Items in the order to present them.
    pub items: Vec<QueueItem>,
    /// Items still allowed today after these (`limit - answered_today - items`).
    pub remaining_today: u32,
    /// Due items left out by the daily limit.
    pub held_back: u32,
    /// The earliest due time after `now` among the cards not in the queue, if any.
    pub next_due_utc: Option<UtcMillis>,
}

/// The packs by identifier, those with the same one in their order. The queues ask for the
/// pack of every card: a search through all packs each time grows with cards times packs.
pub(crate) fn by_id<'p>(packs: &[&'p Pack]) -> BTreeMap<&'p PackId, Vec<&'p Pack>> {
    let mut out: BTreeMap<&PackId, Vec<&Pack>> = BTreeMap::new();
    for p in packs {
        out.entry(p.id()).or_default().push(p);
    }
    out
}

/// The times that count as today for the learner's day that starts at `day`: whole 24 hours, and
/// up to `now` in the last hour of a day of 25. An answer dated later was given under a wrong
/// clock, here or on another device, and says nothing about today; a clock that is minutes off
/// changes nothing.
pub fn today(day: UtcMillis, now: UtcMillis) -> std::ops::RangeInclusive<i64> {
    day.0..=now.0.max(day.0.saturating_add(DAY_MS - 1))
}

/// Today's review queue. Cards of packs not in `packs` or of tasks a pack no longer has
/// are left out. Order: repairs (oldest first), then due items interleaved across
/// packs: packs in a seeded order, one item per pack in turn, each pack's items most
/// overdue first, and of those due since the same moment the one answered longest ago: what
/// the limit left out today comes first the next day. A skill appears once; a repair wins over its due review. The daily
/// limit is `min(limit, MAX_DAILY_LIMIT) - answered_today`. A repair whose target was missed
/// today is left out until tomorrow.
///
/// A card missed before the learner's day is offered from the start of the day its due
/// time falls in ([`memory::back_since`]); its delayed transfer still waits for its 24
/// hours, and until then it comes as an ordinary review.
pub fn due_queue(
    cards: &[Card],
    repairs: &[RepairTarget],
    packs: &[&Pack],
    req: QueueRequest,
) -> Queue {
    due_queue_before(cards, repairs, packs, req, &|_| None)
}

/// [`due_queue`] with the test date of each card's folder: nothing of a folder is offered
/// later than the day before its test ([`crate::places::offered_by`]).
pub fn due_queue_before(
    cards: &[Card],
    repairs: &[RepairTarget],
    packs: &[&Pack],
    req: QueueRequest,
    test: &dyn Fn(&Card) -> Option<LocalDate>,
) -> Queue {
    let index = by_id(packs);
    let of = |pack: &PackId| index.get(pack).map_or(&[][..], Vec::as_slice);
    let known = |pack: &PackId, task: &TaskId| of(pack).iter().any(|p| p.resolve(task).is_some());
    let day = day_start(req.day_start, req.now);
    // A miss is over for its day, also that of a repair: it comes back tomorrow (D-113).
    let rests = |r: &RepairTarget| {
        cards.iter().any(|c| {
            c.pack == r.pack
                && c.task == r.task
                && memory::is_missed(&c.state)
                && day.is_some_and(|d| today(d, req.now).contains(&c.state.last_utc.0))
        })
    };
    let mut taken: BTreeSet<(PackId, TaskId)> = BTreeSet::new();
    let mut repair_items = Vec::new();
    for r in repairs {
        if known(&r.pack, &r.task) && !rests(r) && taken.insert((r.pack.clone(), r.task.clone())) {
            repair_items.push(QueueItem {
                pack: r.pack.clone(),
                task: r.task.clone(),
                kind: ReviewKind::Review,
                reason: QueueReason::Repair {
                    tag: r.tag.clone(),
                    occurrences: r.occurrences,
                },
                due_utc: r.since,
            });
        }
    }
    let mut by_pack: BTreeMap<PackId, Vec<(UtcMillis, QueueItem)>> = BTreeMap::new();
    let mut next_due: Option<UtcMillis> = None;
    let mut sorted: Vec<&Card> = cards.iter().filter(|c| known(&c.pack, &c.task)).collect();
    sorted.sort_by(|a, b| (&a.pack, &a.task).cmp(&(&b.pack, &b.task)));
    for c in sorted {
        if taken.contains(&(c.pack.clone(), c.task.clone())) {
            continue;
        }
        let o = offer(c, of(&c.pack), req.now, day, test(c));
        if !o.open {
            next_due = Some(next_due.map_or(o.due_utc, |n| n.min(o.due_utc)));
            continue;
        }
        taken.insert((c.pack.clone(), c.task.clone()));
        let item = QueueItem {
            pack: c.pack.clone(),
            task: c.task.clone(),
            kind: o.kind,
            reason: o.reason,
            due_utc: o.due_utc,
        };
        let lane = by_pack.entry(c.pack.clone()).or_default();
        lane.push((c.state.last_utc, item));
    }
    let mut items = repair_items;
    items.extend(interleaved(by_pack, req.seed));
    let allowed = req
        .limit
        .min(MAX_DAILY_LIMIT)
        .saturating_sub(req.answered_today) as usize;
    let held_back = items.len().saturating_sub(allowed) as u32;
    items.truncate(allowed);
    Queue {
        remaining_today: (allowed - items.len()) as u32,
        items,
        held_back,
        next_due_utc: next_due,
    }
}

/// One item per pack in turn, the packs in a seeded order, each pack's most overdue first,
/// then the one answered longest ago (the time beside each item).
fn interleaved(
    mut by_pack: BTreeMap<PackId, Vec<(UtcMillis, QueueItem)>>,
    seed: u64,
) -> Vec<QueueItem> {
    let mut order: Vec<PackId> = by_pack.keys().cloned().collect();
    SplitMix64::new(seed).shuffle(&mut order);
    let mut lanes: Vec<std::collections::VecDeque<QueueItem>> = order
        .iter()
        .map(|p| {
            let mut v = by_pack.remove(p).unwrap_or_default();
            v.sort_by(|(a_last, a), (b_last, b)| {
                (a.due_utc, a_last, &a.task).cmp(&(b.due_utc, b_last, &b.task))
            });
            v.into_iter().map(|(_, item)| item).collect()
        })
        .collect();
    let mut items = Vec::new();
    loop {
        let mut moved = false;
        for lane in &mut lanes {
            if let Some(i) = lane.pop_front() {
                items.push(i);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    items
}

/// Longest accepted span from the day start to `now`: 26 hours (a local day is 23 to 25
/// hours long around a clock change).
pub const MAX_DAY_SPAN_MS: i64 = 26 * 60 * 60 * 1000;

/// The start of the learner's day for the daily limit: `given` (the local midnight in
/// UTC milliseconds) when it lies at most [`MAX_DAY_SPAN_MS`] before `now` and not after
/// it, else `None`; without one, the UTC midnight before `now` (`None` at the bottom of
/// the time range). Never overflows.
pub fn day_start(given: Option<UtcMillis>, now: UtcMillis) -> Option<UtcMillis> {
    match given {
        None => now
            .0
            .checked_sub(now.0.rem_euclid(crate::review::DAY_MS))
            .map(UtcMillis),
        Some(d) => {
            let span = i128::from(now.0) - i128::from(d.0);
            (0..=i128::from(MAX_DAY_SPAN_MS))
                .contains(&span)
                .then_some(d)
        }
    }
}

// ---------------------------------------------------------------- review answers

/// Why a review answer was refused. Nothing is recorded when it is.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum ReviewError {
    /// The pack has no such task.
    #[error("the pack has no such task")]
    UnknownTask,
    /// A delayed transfer needs a produced answer; this task is answered by picking.
    #[error("a delayed transfer needs a produced answer")]
    GuessableTransfer,
    /// The answer cannot be graded against the task.
    #[error("{error}")]
    InvalidAnswer {
        /// Why.
        error: AnswerError,
    },
    /// A stored review answer's grade does not fit its answer.
    #[error("the grade does not fit the answer")]
    GradeMismatch,
}

/// The result of one review answer: graded at once (a review is not an exam), with the
/// grade the scheduler used and the next due time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewReceipt {
    /// Pack.
    pub pack: PackId,
    /// Revision.
    pub rev: Revision,
    /// Task.
    pub task: TaskId,
    /// Review or delayed transfer.
    pub kind: ReviewKind,
    /// Whether the answer was correct.
    pub correct: bool,
    /// What to say about it (the first error, never the key).
    pub feedback: Feedback,
    /// The catalogued misconception of a wrong answer, with its repair.
    pub misconception: Option<Repair>,
    /// The honest grade after the delayed-transfer rule.
    pub grade: Grade,
    /// The rating the scheduler received.
    pub rating: ReviewOutcome,
    /// When the skill is due next.
    pub due_utc: UtcMillis,
    /// The task's explanation (its principle hint), shown after the answer.
    pub explanation: String,
    /// The right answer, to read beside a wrong one ([`right_answer`]). Never stored or
    /// exported: a host that replays a stored receipt takes it from the pack again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<Answer>,
}

/// What a graded try shows beside the learner's own answer. Only a wrong try has it, and a
/// receipt exists only once the try is over. A scene goal is a state of a model and no
/// screen offers composite answers: neither has one answer to read.
pub fn right_answer(key: &Expected, correct: bool) -> Option<Answer> {
    match key {
        _ if correct => None,
        Expected::Scene { .. } | Expected::Composite { .. } => None,
        key => Some(key.solution()),
    }
}

/// The answer a host records for a review: what was submitted, read against the version of
/// the task that was shown ([`crate::answer::Expected::read`]). Unchanged when there is no
/// such version, which [`review_answer`] then reports.
pub fn read_review_answer(
    pack: &Pack,
    task: &TaskId,
    variant: u8,
    answer: Answer,
) -> Result<Answer, ReviewError> {
    match pack.version(task, variant) {
        Some(t) => t
            .answer
            .read(&t.prompt, answer)
            .map_err(|error| ReviewError::InvalidAnswer { error }),
        None => Ok(answer),
    }
}

/// What a review makes of an answer: the verdict of the contract, and for "I don't know",
/// which no contract takes, a miss.
pub(crate) fn review_verdict(task: &Task, answer: &Answer) -> Result<Verdict, ReviewError> {
    if *answer == Answer::Unknown {
        return Ok(Verdict {
            correct: false,
            feedback: Feedback::NotKnown,
        });
    }
    let checked = task.answer.check(answer);
    checked.map_err(|error| ReviewError::InvalidAnswer { error })
}

/// Grades one review answer and computes the next state. Correct: a delayed transfer is
/// [`Grade::DelayedTransfer`] (subject to [`crate::review::honest_grade`]), a choice
/// answer [`Grade::WeakFirstTry`], otherwise [`Grade::FirstTry`]; wrong is
/// [`Grade::NotYet`], and so is "I don't know", which names no misconception. A review is one answer without hints. Reasoning and confidence are
/// not inputs: they never change the grade. The answer is graded against the version of
/// the task that was shown; one the task does not have is an unknown task.
#[allow(clippy::too_many_arguments)]
pub fn review_answer(
    scheduler: &dyn ReviewScheduler,
    pack: &Pack,
    task: &TaskId,
    variant: u8,
    kind: ReviewKind,
    answer: &Answer,
    previous: Option<&ReviewState>,
    now: UtcMillis,
) -> Result<(ReviewReceipt, ReviewState), ReviewError> {
    let t = pack
        .version(task, variant)
        .ok_or(ReviewError::UnknownTask)?;
    if kind == ReviewKind::DelayedTransfer && t.answer.is_guessable() {
        return Err(ReviewError::GuessableTransfer);
    }
    let answer = &t
        .answer
        .read(&t.prompt, answer.clone())
        .map_err(|error| ReviewError::InvalidAnswer { error })?;
    let verdict = review_verdict(t, answer)?;
    let grade = match (verdict.correct, kind) {
        (false, _) => Grade::NotYet,
        (true, ReviewKind::DelayedTransfer) => Grade::DelayedTransfer,
        // Weak or strong is a property of the contract, never of the submitted value.
        (true, ReviewKind::Review) if t.answer.is_guessable() => Grade::WeakFirstTry,
        (true, ReviewKind::Review) => Grade::FirstTry,
    };
    let state = memory::moved(
        scheduler,
        previous,
        grade,
        now,
        AttemptMode::Review,
        verdict.correct,
    );
    let grade = state.last_grade.unwrap_or(grade);
    let misconception = if verdict.correct {
        None
    } else {
        t.diagnose(answer).map(|m| Repair {
            tag: m.tag.clone(),
            repair: m.repair.clone(),
        })
    };
    Ok((
        ReviewReceipt {
            pack: pack.id().clone(),
            rev: pack.rev(),
            task: task.clone(),
            kind,
            correct: verdict.correct,
            feedback: verdict.feedback,
            misconception,
            grade,
            rating: grade.outcome(),
            due_utc: state.due_utc,
            explanation: t.hint.clone(),
            expected: right_answer(&t.answer, verdict.correct),
        },
        state,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_start_is_checked_without_overflow() {
        let now = UtcMillis(1_797_411_600_000 + 5_000);
        assert_eq!(day_start(None, now), Some(UtcMillis(1_797_379_200_000)));
        assert_eq!(day_start(Some(UtcMillis(now.0 + 1)), now), None);
        // A 25-hour local day (clock change) is accepted, more than 26 hours is not.
        assert!(day_start(Some(UtcMillis(now.0 - 25 * 3_600_000)), now).is_some());
        assert_eq!(
            day_start(Some(UtcMillis(now.0 - 27 * 3_600_000)), now),
            None
        );
        assert_eq!(day_start(Some(UtcMillis(i64::MIN)), now), None);
        assert_eq!(
            day_start(Some(UtcMillis(i64::MAX)), UtcMillis(i64::MIN)),
            None
        );
        assert_eq!(day_start(None, UtcMillis(i64::MIN)), None);
    }

    #[test]
    fn review_answers_are_graded_by_the_core() {
        let pack = Pack::parse(include_str!("../../../packs/sine.json")).expect("pack");
        let f = Fsrs::default();
        let t0 = UtcMillis(1_797_411_600_000);
        let task = TaskId::new("sine-30").expect("id");
        let (r, s) = review_answer(
            &f,
            &pack,
            &task,
            0,
            ReviewKind::Review,
            &Answer::Numeric { value: 0.866 },
            None,
            t0,
        )
        .expect("graded");
        assert!(!r.correct);
        assert_eq!(r.grade, Grade::NotYet);
        assert_eq!(
            r.misconception.map(|m| m.tag),
            Some("cosine-for-sine".into())
        );
        assert_eq!(s.lapses, 1);
        let (r, s2) = review_answer(
            &f,
            &pack,
            &task,
            0,
            ReviewKind::DelayedTransfer,
            &Answer::Numeric { value: 0.5 },
            Some(&s),
            t0.plus_millis(1),
        )
        .expect("graded");
        // No earlier independent success: not yet a transfer.
        assert_eq!(r.grade, Grade::FirstTry);
        assert_eq!(s2.first_success_utc, Some(t0.plus_millis(1)));
        let choice = TaskId::new("sign-210").expect("id");
        assert_eq!(
            review_answer(
                &f,
                &pack,
                &choice,
                0,
                ReviewKind::DelayedTransfer,
                &Answer::Key { key: "neg".into() },
                None,
                t0
            ),
            Err(ReviewError::GuessableTransfer)
        );
        let (r, _) = review_answer(
            &f,
            &pack,
            &choice,
            0,
            ReviewKind::Review,
            &Answer::Key { key: "neg".into() },
            None,
            t0,
        )
        .expect("graded");
        assert_eq!(r.grade, Grade::WeakFirstTry);
        assert!(matches!(
            review_answer(
                &f,
                &pack,
                &choice,
                0,
                ReviewKind::Review,
                &Answer::Numeric { value: 1.0 },
                None,
                t0
            ),
            Err(ReviewError::InvalidAnswer { .. })
        ));
        let missing = TaskId::new("nope").expect("id");
        assert_eq!(
            review_answer(
                &f,
                &pack,
                &missing,
                0,
                ReviewKind::Review,
                &Answer::Numeric { value: 1.0 },
                None,
                t0
            ),
            Err(ReviewError::UnknownTask)
        );
    }

    #[test]
    fn first_reviews_match_the_fsrs_6_initial_stabilities() {
        let f = Fsrs::default();
        let t0 = UtcMillis(1_797_411_600_000);
        let days = |o| {
            let s = f.next(None, o, t0);
            (s.due_utc.0 - t0.0) / DAY_MS
        };
        // w0..w3 rounded: 0.212 -> 1 day (minimum), 1.2931 -> 1, 2.3065 -> 2, 8.2956 -> 8.
        assert_eq!(days(ReviewOutcome::Again), 1);
        assert_eq!(days(ReviewOutcome::Hard), 1);
        assert_eq!(days(ReviewOutcome::Good), 2);
        assert_eq!(days(ReviewOutcome::Easy), 8);
        let s = f.next(None, ReviewOutcome::Good, t0);
        assert_eq!(s.scheduler.name, "fsrs");
        assert_eq!(s.scheduler.version, 6);
        assert_eq!(s.memory.map(|m| m.stability), Some(2.3065));
    }

    #[test]
    fn interval_equals_stability_at_ninety_percent() {
        let f = Fsrs::default();
        for s in [1.0, 2.4, 10.0, 100.4, 1000.0] {
            assert_eq!(f.interval_days(s), s.round() as u32);
        }
        assert!((f.retrievability(10.0, 10.0) - 0.9).abs() < 1e-12);
    }
}
