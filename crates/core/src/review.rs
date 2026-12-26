//! Review scheduling behind a small trait (D-30). [`FixedDelay`] is the demo rule of
//! stage 01 (due a fixed time after the latest completion); the FSRS adapter of stage 04
//! is [`crate::schedule::Fsrs`].
//!
//! The scheduler's input is an honest evidence category ([`Grade`]), never a self-rating:
//! first try, after retries, a choice that may have been guessed, assisted, delayed
//! transfer or not yet. [`Grade::outcome`] maps it to one of the four FSRS ratings by a
//! fixed rule (docs/learning.md), and [`ReviewScheduler::review`] keeps the
//! delayed-transfer rule: a transfer counts only at least [`TRANSFER_DELAY_MS`] after the
//! first independent success, otherwise it is graded as an ordinary first try.
//!
//! Every [`ReviewState`] records which scheduler, version and parameters produced it
//! (reference DATA.md), so a later scheduler can tell old states apart. Fields added in
//! stage 04 are optional, so states written by stage 01 still read unchanged.

use crate::model::UtcMillis;
use crate::session::{Evidence, Session};
use serde::{Deserialize, Serialize};

/// One day in milliseconds.
pub const DAY_MS: i64 = 86_400_000;

/// Least time between the first independent success and a delayed transfer that counts.
pub const TRANSFER_DELAY_MS: i64 = DAY_MS;

/// The rating a scheduler receives: the four FSRS buttons, chosen by [`Grade::outcome`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewOutcome {
    /// Not solved, or solved only with help (FSRS rating 1).
    Again,
    /// Solved without help after retries, or a choice that may have been a guess (2).
    Hard,
    /// Solved on the first try without help (3).
    Good,
    /// Independent success in a delayed transfer (4).
    Easy,
}

impl ReviewOutcome {
    /// The FSRS rating number, 1 (again) to 4 (easy).
    pub fn rating(self) -> u8 {
        match self {
            ReviewOutcome::Again => 1,
            ReviewOutcome::Hard => 2,
            ReviewOutcome::Good => 3,
            ReviewOutcome::Easy => 4,
        }
    }

    /// All four, from again to easy.
    pub const ALL: [ReviewOutcome; 4] = [
        ReviewOutcome::Again,
        ReviewOutcome::Hard,
        ReviewOutcome::Good,
        ReviewOutcome::Easy,
    ];
}

/// Honest evidence category of one graded answer: the scheduler's only input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    /// Answered, not solved.
    NotYet,
    /// Solved after hints or the worked solution.
    Assisted,
    /// Solved on the first try, but by picking (choice, true/false, multi-select,
    /// order): a possible guess, weak evidence.
    WeakFirstTry,
    /// Solved without help after more than one attempt.
    AfterRetries,
    /// Solved on the first attempt without help.
    FirstTry,
    /// Solved without help in a delayed transfer, at least a day after the first
    /// independent success.
    DelayedTransfer,
}

impl Grade {
    /// Every grade, weakest first.
    pub const ALL: [Grade; 6] = [
        Grade::NotYet,
        Grade::Assisted,
        Grade::WeakFirstTry,
        Grade::AfterRetries,
        Grade::FirstTry,
        Grade::DelayedTransfer,
    ];

    /// The rating rule (docs/learning.md): not yet and assisted are `again`; after
    /// retries and a guessed choice are `hard`; first try is `good`; delayed transfer is
    /// `easy`.
    pub fn outcome(self) -> ReviewOutcome {
        match self {
            Grade::NotYet | Grade::Assisted => ReviewOutcome::Again,
            Grade::WeakFirstTry | Grade::AfterRetries => ReviewOutcome::Hard,
            Grade::FirstTry => ReviewOutcome::Good,
            Grade::DelayedTransfer => ReviewOutcome::Easy,
        }
    }

    /// Solved without any help and not by picking: the success a delayed transfer is
    /// measured from.
    pub fn is_independent_success(self) -> bool {
        matches!(
            self,
            Grade::AfterRetries | Grade::FirstTry | Grade::DelayedTransfer
        )
    }

    /// Solved at all (with or without help).
    pub fn is_success(self) -> bool {
        self != Grade::NotYet
    }

    /// The grade of a session's task: the only place where a session becomes a grade.
    /// `None` without an attempt.
    pub fn from_session(session: &Session) -> Option<Grade> {
        Grade::from_session_with(session, &crate::params::Params::PILOT)
    }

    /// [`Grade::from_session`] with explicit parameters. A first-try success on the
    /// primary form of a skill is a full [`Grade::FirstTry`] when its guess space is
    /// large enough ([`Session::first_try_is_strong`]); a correction after a wrong
    /// submission stays ungraded as for any finite answer.
    pub fn from_session_with(session: &Session, params: &crate::params::Params) -> Option<Grade> {
        // A formative task is practice and observation: it is never graded, so it never
        // reaches a level or a review card.
        if session.is_formative() {
            return None;
        }
        // A prediction that was not tested yet says nothing: a grade here would tell
        // whether it holds before the learner has looked.
        if session.prediction_untested() {
            return None;
        }
        let evidence = session.evidence();
        let weak = session.has_finite_answer()
            && !(evidence == Evidence::FirstTry && session.first_try_is_strong(params));
        Grade::of(evidence, weak)
    }

    /// The category of a finished episode (EVD-3): what its outcome is worth as
    /// evidence. A viewed solution is "assisted" although nothing was submitted; a task
    /// left after a wrong submission is "not yet"; a skipped or abandoned task is no
    /// evidence at all. `None` while the episode is open.
    pub fn of_outcome(session: &Session) -> Option<Grade> {
        use crate::pedagogy::episode::Outcome;
        // A formative task is never evidence, however it ended.
        if session.is_formative() {
            return None;
        }
        match session.outcome()? {
            Outcome::SolutionViewed => Some(Grade::Assisted),
            Outcome::NotSolved => Some(Grade::NotYet),
            Outcome::Skipped | Outcome::Abandoned => None,
            Outcome::IndependentlySolved
            | Outcome::SolvedByElimination
            | Outcome::SolvedWithHelp => Grade::from_session(session),
        }
    }

    /// The grade of an evidence category; `finite` is whether the answer is picked from
    /// a finite set ([`crate::answer::Expected::guess_space`]). A first-try success by
    /// picking is [`Grade::WeakFirstTry`]; a correction after a wrong pick
    /// ([`Evidence::Eliminated`]) is [`Grade::NotYet`], because only the first
    /// submission of such an answer is graded.
    pub fn of(e: Evidence, finite: bool) -> Option<Grade> {
        match e {
            Evidence::Unknown => None,
            Evidence::NotYet | Evidence::Eliminated => Some(Grade::NotYet),
            Evidence::Assisted => Some(Grade::Assisted),
            Evidence::AfterRetries => Some(Grade::AfterRetries),
            Evidence::FirstTry if finite => Some(Grade::WeakFirstTry),
            Evidence::FirstTry => Some(Grade::FirstTry),
        }
    }
}

/// The delayed-transfer rule: a [`Grade::DelayedTransfer`] counts only when the state
/// records an independent success at least [`TRANSFER_DELAY_MS`] before `now`; otherwise
/// it is an ordinary [`Grade::FirstTry`] (an immediate answer is not transfer).
pub fn honest_grade(previous: Option<&ReviewState>, grade: Grade, now: UtcMillis) -> Grade {
    if grade != Grade::DelayedTransfer {
        return grade;
    }
    match previous.and_then(|p| p.first_success_utc) {
        Some(t) if now.0 >= t.0.saturating_add(TRANSFER_DELAY_MS) => Grade::DelayedTransfer,
        _ => Grade::FirstTry,
    }
}

/// Which scheduler produced a state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerInfo {
    /// Scheduler name, for example `fixed_delay` or `fsrs`.
    pub name: String,
    /// Scheduler version.
    pub version: u32,
    /// Parameters as compact text, for example `delay_ms=86400000`.
    pub params: String,
}

/// FSRS memory of one skill: stability in days and difficulty 1..10.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "MemoryData")]
pub struct Memory {
    /// Days until the recall probability falls to 90 %, within
    /// [`crate::schedule::S_MIN`]..=[`crate::schedule::S_MAX`].
    pub stability: f64,
    /// Difficulty, 1 (easy) to 10 (hard).
    pub difficulty: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemoryData {
    stability: f64,
    difficulty: f64,
}

impl TryFrom<MemoryData> for Memory {
    type Error = &'static str;
    fn try_from(m: MemoryData) -> Result<Memory, &'static str> {
        let s_ok = m.stability.is_finite()
            && (crate::schedule::S_MIN..=crate::schedule::S_MAX).contains(&m.stability);
        let d_ok = m.difficulty.is_finite() && (1.0..=10.0).contains(&m.difficulty);
        if s_ok && d_ok {
            Ok(Memory {
                stability: m.stability,
                difficulty: m.difficulty,
            })
        } else {
            Err("review memory out of range")
        }
    }
}

/// Scheduling memory of one skill or topic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReviewState {
    /// When the next review is due.
    pub due_utc: UtcMillis,
    /// Completed reviews.
    pub reps: u32,
    /// Reviews that ended in [`ReviewOutcome::Again`].
    pub lapses: u32,
    /// Time of the last update.
    pub last_utc: UtcMillis,
    /// Scheduler that produced this state.
    pub scheduler: SchedulerInfo,
    /// FSRS memory (absent for fixed-delay states and states from stage 01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<Memory>,
    /// First independent success ([`Grade::is_independent_success`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_success_utc: Option<UtcMillis>,
    /// First delayed transfer that counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_utc: Option<UtcMillis>,
    /// Grade of the latest review, after the delayed-transfer rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_grade: Option<Grade>,
    /// The miss whose due time a success within a day of it may not move past
    /// ([`crate::memory::moved`]). An older application ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed_utc: Option<UtcMillis>,
}

impl ReviewState {
    /// A new state with the counters advanced and the evidence fields of `previous`
    /// carried over; scheduler implementations build their result with it.
    pub fn carried(
        previous: Option<&ReviewState>,
        due_utc: UtcMillis,
        outcome: ReviewOutcome,
        now: UtcMillis,
        scheduler: SchedulerInfo,
        memory: Option<Memory>,
    ) -> ReviewState {
        let (reps, lapses) = previous.map_or((0, 0), |p| (p.reps, p.lapses));
        ReviewState {
            due_utc,
            reps: reps.saturating_add(1),
            lapses: lapses.saturating_add(u32::from(outcome == ReviewOutcome::Again)),
            last_utc: now,
            scheduler,
            memory,
            first_success_utc: previous.and_then(|p| p.first_success_utc),
            transfer_utc: previous.and_then(|p| p.transfer_utc),
            last_grade: previous.and_then(|p| p.last_grade),
            missed_utc: None,
        }
    }
}

/// A review scheduler. Implementations must be pure: the result depends only on the
/// arguments, and time is passed in.
pub trait ReviewScheduler {
    /// Name, version and parameters, recorded in every state.
    fn info(&self) -> SchedulerInfo;

    /// The state after a review with `outcome` at `now`, given the previous state.
    fn next(
        &self,
        previous: Option<&ReviewState>,
        outcome: ReviewOutcome,
        now: UtcMillis,
    ) -> ReviewState;

    /// The state after an answer with the honest evidence category `grade`: applies the
    /// delayed-transfer rule ([`honest_grade`]) and the rating rule ([`Grade::outcome`]),
    /// and records the first independent success, the first counted transfer and the
    /// grade.
    fn review(&self, previous: Option<&ReviewState>, grade: Grade, now: UtcMillis) -> ReviewState {
        let grade = honest_grade(previous, grade, now);
        let mut s = self.next(previous, grade.outcome(), now);
        let first = previous.and_then(|p| p.first_success_utc);
        s.first_success_utc = first.or(grade.is_independent_success().then_some(now));
        let transfer = previous.and_then(|p| p.transfer_utc);
        s.transfer_utc = transfer.or((grade == Grade::DelayedTransfer).then_some(now));
        s.last_grade = Some(grade);
        s
    }
}

/// Due a fixed delay after every completion, whatever the outcome. The demo rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedDelay {
    /// Delay in milliseconds.
    pub delay_ms: i64,
}

impl Default for FixedDelay {
    fn default() -> FixedDelay {
        FixedDelay { delay_ms: DAY_MS }
    }
}

impl ReviewScheduler for FixedDelay {
    fn info(&self) -> SchedulerInfo {
        SchedulerInfo {
            name: "fixed_delay".to_owned(),
            version: 1,
            params: format!("delay_ms={}", self.delay_ms),
        }
    }

    fn next(
        &self,
        previous: Option<&ReviewState>,
        outcome: ReviewOutcome,
        now: UtcMillis,
    ) -> ReviewState {
        ReviewState::carried(
            previous,
            now.plus_millis(self.delay_ms.max(0)),
            outcome,
            now,
            self.info(),
            None,
        )
    }
}

/// Whether a state is due at `now`.
pub fn is_due(state: &ReviewState, now: UtcMillis) -> bool {
    state.due_utc <= now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_after_a_day_with_injected_time() {
        let s = FixedDelay::default();
        let t0 = UtcMillis(1_000);
        let a = s.next(None, ReviewOutcome::Good, t0);
        assert_eq!(a.due_utc, UtcMillis(1_000 + DAY_MS));
        assert!(!is_due(&a, UtcMillis(1_000 + DAY_MS - 1)));
        assert!(is_due(&a, UtcMillis(1_000 + DAY_MS)));
        let b = s.next(Some(&a), ReviewOutcome::Again, UtcMillis(5_000));
        assert_eq!((b.reps, b.lapses), (2, 1));
        assert_eq!(b.scheduler.params, "delay_ms=86400000");
    }

    #[test]
    fn evidence_mapping() {
        assert_eq!(Grade::of(Evidence::Unknown, false), None);
        assert_eq!(Grade::of(Evidence::Unknown, true), None);
        assert_eq!(Grade::of(Evidence::Assisted, false), Some(Grade::Assisted));
        assert_eq!(Grade::of(Evidence::FirstTry, false), Some(Grade::FirstTry));
        assert_eq!(
            Grade::of(Evidence::FirstTry, true),
            Some(Grade::WeakFirstTry)
        );
        assert_eq!(
            Grade::of(Evidence::AfterRetries, false),
            Some(Grade::AfterRetries)
        );
        assert_eq!(Grade::of(Evidence::Eliminated, true), Some(Grade::NotYet));
    }

    #[test]
    fn rating_rule_and_transfer_rule() {
        assert_eq!(Grade::NotYet.outcome(), ReviewOutcome::Again);
        assert_eq!(Grade::Assisted.outcome(), ReviewOutcome::Again);
        assert_eq!(Grade::WeakFirstTry.outcome(), ReviewOutcome::Hard);
        assert_eq!(Grade::AfterRetries.outcome(), ReviewOutcome::Hard);
        assert_eq!(Grade::FirstTry.outcome(), ReviewOutcome::Good);
        assert_eq!(Grade::DelayedTransfer.outcome(), ReviewOutcome::Easy);
        // The rating never goes down as the evidence gets stronger.
        for w in Grade::ALL.windows(2) {
            assert!(w[0].outcome() <= w[1].outcome());
        }
        let s = FixedDelay::default();
        let a = s.review(None, Grade::DelayedTransfer, UtcMillis(0));
        // No earlier success: an immediate "transfer" is an ordinary first try.
        assert_eq!(a.last_grade, Some(Grade::FirstTry));
        assert_eq!(a.first_success_utc, Some(UtcMillis(0)));
        let early = s.review(Some(&a), Grade::DelayedTransfer, UtcMillis(DAY_MS - 1));
        assert_eq!(early.last_grade, Some(Grade::FirstTry));
        assert_eq!(early.transfer_utc, None);
        let late = s.review(Some(&a), Grade::DelayedTransfer, UtcMillis(DAY_MS));
        assert_eq!(late.last_grade, Some(Grade::DelayedTransfer));
        assert_eq!(late.transfer_utc, Some(UtcMillis(DAY_MS)));
        assert_eq!(late.first_success_utc, Some(UtcMillis(0)));
        // Help or a guess never starts the transfer clock.
        let helped = s.review(None, Grade::Assisted, UtcMillis(0));
        assert_eq!(helped.first_success_utc, None);
        let guessed = s.review(None, Grade::WeakFirstTry, UtcMillis(0));
        assert_eq!(guessed.first_success_utc, None);
    }

    #[test]
    fn stage_01_states_still_read_and_memory_is_checked() {
        let old = r#"{"due_utc":5,"reps":1,"lapses":0,"last_utc":1,"scheduler":{"name":"fixed_delay","version":1,"params":"delay_ms=86400000"}}"#;
        let s: ReviewState = serde_json::from_str(old).expect("stage 01 state");
        assert_eq!(s.memory, None);
        assert_eq!(serde_json::to_string(&s).expect("json"), old);
        for memory in [
            r#"{"stability":-1,"difficulty":5}"#,
            r#"{"stability":1,"difficulty":11}"#,
            r#"{"stability":1e9,"difficulty":5}"#,
            r#"{"stability":1,"difficulty":5,"x":1}"#,
        ] {
            let bad = format!(
                r#"{{"due_utc":5,"reps":1,"lapses":0,"last_utc":1,"scheduler":{{"name":"fsrs","version":6,"params":""}},"memory":{memory}}}"#
            );
            assert!(
                serde_json::from_str::<ReviewState>(&bad).is_err(),
                "accepted {bad}"
            );
        }
    }

    #[test]
    fn trait_object_works() {
        let s: &dyn ReviewScheduler = &FixedDelay { delay_ms: 10 };
        assert_eq!(
            s.next(None, ReviewOutcome::Hard, UtcMillis(i64::MAX))
                .due_utc,
            UtcMillis(i64::MAX)
        );
    }
}
