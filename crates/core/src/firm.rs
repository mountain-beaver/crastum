//! How firmly a skill sits (D-118), from its card and the recorded answers. The native
//! store and the web bridge call the same functions.
//!
//! A skill holds after right answers on two local days or more, the last one right and at
//! least 12 hours after the first. Not counted as right: an opened solution, an answer after help, and a pick corrected after a
//! wrong one. An exam session never tells whether its answer was right, so a card it moved
//! last reads only as settling.

use std::collections::{BTreeMap, BTreeSet};

use crate::history::GradedReview;
use crate::model::{Mode, PackId, TaskId, UtcMillis};
use crate::review::{DAY_MS, Grade, ReviewState};
use crate::schedule::Card;
use crate::session::Session;

/// No recorded answer.
pub const NEW: u8 = 0;
/// The last answer was wrong, or the solution was opened.
pub const SLIPS: u8 = 1;
/// Answered, but not yet right on two days.
pub const SETTLING: u8 = 2;
/// Right on two days or more, the last answer too.
pub const HOLDS: u8 = 3;
/// Holds, with two weeks or more until the next review.
pub const HOLDS_FIRMLY: u8 = 4;

/// The shortest time from the first right answer to the last one of a skill that holds. A
/// day is counted back as 24 hours, so around a clock change two answers of one day may
/// lie in two; they are not two days of memory, and neither are two around midnight.
const APART_MS: i64 = 12 * 60 * 60 * 1000;

/// The interval of [`HOLDS_FIRMLY`], in days.
const FIRM_DAYS: i64 = 14;

/// Misses after which a skill that does not hold is one to talk over.
const SHAKY_LAPSES: u32 = 3;

/// Whether a skill keeps slipping: missed [`SHAKY_LAPSES`] times or more, and it does not
/// hold now. A miss counts once a day (D-113).
pub fn is_shaky(state: &ReviewState, firm: u8) -> bool {
    state.lapses >= SHAKY_LAPSES && firm < HOLDS
}

type Skill = (PackId, TaskId);

/// When each skill was answered right, and which answers belong to exam sessions.
#[derive(Debug, Clone, Default)]
pub struct Answers {
    right: BTreeMap<Skill, Vec<UtcMillis>>,
    exams: BTreeSet<(PackId, TaskId, UtcMillis)>,
}

impl Answers {
    /// Reads the sessions and review answers.
    pub fn read(sessions: &[Session], reviews: &[GradedReview]) -> Answers {
        let mut out = Answers::default();
        for s in sessions {
            let Some(last) = s.attempts().last() else {
                continue;
            };
            let (pack, task) = (s.pack().id.clone(), s.task_id().clone());
            if s.mode() == Mode::Exam {
                out.exams.insert((pack, task, last.submitted_utc));
            } else if last.correct && Grade::from_session(s).is_some_and(is_right) {
                out.add_right(pack, task, last.submitted_utc);
            }
        }
        for r in reviews {
            if r.receipt.correct {
                out.add_right(r.receipt.pack.clone(), r.receipt.task.clone(), r.at);
            }
        }
        out
    }

    /// Adds a right answer known from elsewhere. The same answer again changes nothing.
    pub fn add_right(&mut self, pack: PackId, task: TaskId, at: UtcMillis) {
        self.right.entry((pack, task)).or_default().push(at);
    }

    /// The firmness of a card for the learner's day that starts at `day_start`. Earlier
    /// days are counted back from it in steps of 24 hours, so an answer within an hour of
    /// midnight may count for the neighbouring day when the clocks changed since; the
    /// first and the last right answer must be [`APART_MS`] apart as well.
    pub fn firmness(&self, card: &Card, day_start: UtcMillis) -> u8 {
        let s = &card.state;
        if s.reps == 0 {
            return NEW;
        }
        if self
            .exams
            .contains(&(card.pack.clone(), card.task.clone(), s.last_utc))
        {
            return SETTLING;
        }
        if slips(s) {
            return SLIPS;
        }
        if !s.last_grade.is_some_and(is_right) {
            return SETTLING;
        }
        let day = |t: UtcMillis| {
            (i128::from(t.0) - i128::from(day_start.0)).div_euclid(i128::from(DAY_MS))
        };
        let recorded = self.right.get(&(card.pack.clone(), card.task.clone()));
        // What the card itself remembers outlives the records of a deleted topic.
        let own = [Some(s.last_utc), s.first_success_utc];
        let times = recorded.into_iter().flatten().copied();
        let times = times.chain(own.into_iter().flatten());
        let (first, last) = times.fold((s.last_utc, s.last_utc), |(a, b), t| (a.min(t), b.max(t)));
        // The two ends lie in one day exactly when all the answers do.
        if day(first) == day(last) || last.0.saturating_sub(first.0) < APART_MS {
            SETTLING
        } else if s.due_utc.0.saturating_sub(s.last_utc.0) >= FIRM_DAYS * DAY_MS {
            HOLDS_FIRMLY
        } else {
            HOLDS
        }
    }
}

/// Right, without help and not corrected after a wrong pick.
pub fn is_right(g: Grade) -> bool {
    matches!(
        g,
        Grade::WeakFirstTry | Grade::AfterRetries | Grade::FirstTry | Grade::DelayedTransfer
    )
}

/// The last answer was wrong, or the solution was opened. A right answer after help is
/// neither a slip nor counted as right.
fn slips(s: &ReviewState) -> bool {
    match s.last_grade {
        Some(Grade::NotYet) => true,
        Some(Grade::Assisted) => s.missed_utc == Some(s.last_utc),
        _ => false,
    }
}

/// Whether a card may be practised ahead of its time: not answered today. A right answer of
/// today has said what it can, and a miss of today comes back tomorrow (D-113).
pub fn may_go_ahead(state: &ReviewState, day_start: UtcMillis) -> bool {
    state.last_utc < day_start
}
