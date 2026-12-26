//! What a session and a review do to the review memory (D-113), in one place for the
//! native store, the web store and the replay of a synchronized log.
//!
//! A miss is a wrong submission in a graded task, or opening its solution. The first miss
//! of a session writes the memory at once ([`Grade::NotYet`], for a solution
//! [`Grade::Assisted`]); nothing that follows in the session writes it again. A session
//! without a miss is graded when its task ends, as before.
//!
//! The memory of a miss is held for a day ([`ReviewState::missed_utc`]): a success in
//! another session within 24 hours of it counts, but does not move the due time past the
//! one the miss set. A miss is due a day later at most, also for a card that held for months.
//! Only a wrong answer and an opened solution are misses: a right answer after help, or after
//! a wrong pick that no rule counted, keeps the interval of its grade.

use crate::digest::sha256_hex;
use crate::model::{AttemptId, AttemptMode, Mode, UtcMillis};
use crate::pack::Pack;
use crate::review::{DAY_MS, Grade, ReviewScheduler, ReviewState};
use crate::session::{Evidence, HintLevel, Session};

/// One miss of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miss {
    /// The attempt, or the identity of the opened solution ([`solution_attempt_id`]).
    pub id: AttemptId,
    /// The index of the attempt; `None` for the solution.
    pub attempt: Option<usize>,
    /// [`Grade::NotYet`], or [`Grade::Assisted`] for the solution.
    pub grade: Grade,
    /// When.
    pub at: UtcMillis,
}

/// What a session writes to the memory now.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    /// The miss that moved the memory; `None` when the task ended without one, and then
    /// the last attempt moved it.
    pub miss: Option<Miss>,
    /// The new memory.
    pub state: ReviewState,
}

/// Identity of an opened solution as a stored attempt: `a-` and 40 hex digits over the
/// task, the seed and the client event. The session identifier is not part of it, because
/// synchronization may give a session another one.
pub fn solution_attempt_id(session: &Session) -> Option<AttemptId> {
    let hint = opened_solution(session)?;
    let pack = session.pack();
    let text = format!(
        "solution opened\n{}@{}/{}\n{}\n{}",
        pack.id.as_str(),
        pack.rev.0,
        session.task_id().as_str(),
        session.seed(),
        hint.event.as_ref()?.as_str()
    );
    AttemptId::new(format!("a-{}", &sha256_hex(text.as_bytes())[..40])).ok()
}

fn opened_solution(session: &Session) -> Option<&crate::session::HintUse> {
    session
        .hints()
        .iter()
        .find(|h| h.level == HintLevel::Solution && h.event.is_some())
}

/// The misses of a session, oldest first. A formative task and a prediction that was not
/// tested yet have none: nothing in them is graded. An exam has none either: its one
/// answer ends the task and is graded there.
pub fn misses(session: &Session) -> Vec<Miss> {
    if session.mode() == Mode::Exam || session.is_formative() || session.prediction_untested() {
        return Vec::new();
    }
    let mut out: Vec<Miss> = session
        .attempts()
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.correct)
        .map(|(i, a)| Miss {
            id: a.id.clone(),
            attempt: Some(i),
            grade: Grade::NotYet,
            at: a.submitted_utc,
        })
        .collect();
    // The solution finishes the task, so it is the last one.
    if let (Some(h), Some(id)) = (opened_solution(session), solution_attempt_id(session)) {
        out.push(Miss {
            id,
            attempt: None,
            grade: Grade::Assisted,
            at: h.at,
        });
    }
    out
}

/// The memory after a graded answer of `mode`. The live path and the replay of a log both
/// call it, with the same two facts of the stored attempt: `correct` is false for a wrong
/// answer and for an opened solution.
pub fn moved(
    scheduler: &dyn ReviewScheduler,
    previous: Option<&ReviewState>,
    grade: Grade,
    now: UtcMillis,
    mode: AttemptMode,
    correct: bool,
) -> ReviewState {
    replayed(scheduler, previous, grade, now, mode, correct, true)
}

/// [`moved`] for a line of a log. `tomorrow` is false for a miss that an app before D-113
/// recorded: it keeps the interval the scheduler gave it.
pub fn replayed(
    scheduler: &dyn ReviewScheduler,
    previous: Option<&ReviewState>,
    grade: Grade,
    now: UtcMillis,
    mode: AttemptMode,
    correct: bool,
    tomorrow: bool,
) -> ReviewState {
    let mut state = scheduler.review(previous, grade, now);
    // Whatever the skill was worth before, a miss is asked again tomorrow.
    if tomorrow && !correct {
        state.due_utc = state.due_utc.min(now.plus_millis(DAY_MS));
    }
    if mode == AttemptMode::Practice && !correct {
        state.missed_utc = Some(now);
    } else if mode != AttemptMode::Review
        && correct
        && let Some(p) = previous
        && let Some(missed) = p.missed_utc
        && now < missed.plus_millis(DAY_MS)
    {
        state.due_utc = state.due_utc.min(p.due_utc);
        state.missed_utc = Some(missed);
    }
    state
}

/// What `session` writes to the memory after its latest event. `counted` is whether a
/// miss of this session already moved it. `None` when nothing is written.
pub fn session_move(
    scheduler: &dyn ReviewScheduler,
    session: &Session,
    previous: Option<&ReviewState>,
    counted: bool,
) -> Option<Move> {
    if counted {
        return None;
    }
    let mode = session.mode().attempt_mode();
    if !session.is_solved()
        && let Some(miss) = misses(session).pop()
    {
        let state = moved(scheduler, previous, miss.grade, miss.at, mode, false);
        return Some(Move {
            miss: Some(miss),
            state,
        });
    }
    // The task ended without a counted miss: solved at once, an exam, or a session whose
    // misses are older than this rule and keep their old meaning.
    let a = session.attempts().last()?;
    let ends = if session.is_prediction() {
        session.prediction_tested()
    } else {
        a.correct || !session.mode().policy().retries
    };
    if !ends {
        return None;
    }
    let grade = Grade::from_session(session)?;
    if previous.is_none() && session.evidence() == Evidence::Eliminated {
        return None;
    }
    Some(Move {
        miss: None,
        state: moved(scheduler, previous, grade, a.submitted_utc, mode, a.correct),
    })
}

/// The miss of `session` that moved `memory`, read from the two alone: what a restored
/// backup, which carries no marks, says about its sessions. Where a session older than this
/// rule would look the same, it is taken for one (`None`), and its answers keep the meaning
/// they had. An open session therefore names a miss only when the memory was written at it:
/// a later card may be the work of another session.
pub fn counted_miss(session: &Session, memory: &ReviewState) -> Option<Miss> {
    let misses = misses(session);
    let last = memory.last_utc;
    let exact = |m: &&Miss| last == m.at || memory.missed_utc == Some(m.at);
    if let Some(m) = misses.iter().find(exact) {
        return Some(m.clone());
    }
    // The memory moved after the miss and before the right answer. The older rule would
    // have moved it at that answer.
    let solved = session.attempts().last().filter(|a| a.correct)?;
    let first = misses.into_iter().next()?;
    (first.at < last && last < solved.submitted_utc).then_some(first)
}

// ---------------------------------------------------------------- tomorrow

/// Whether the last answer of a card was a miss.
pub fn is_missed(state: &ReviewState) -> bool {
    matches!(state.last_grade, Some(Grade::NotYet | Grade::Assisted))
}

/// Since when a missed card is due on the learner's day that starts at `day`: it was
/// missed before that day and its due time falls inside it. `None` for any other card.
///
/// A due time is whole periods of 24 hours after the answer, so 24 hours from the start
/// are the day also when the clocks change and it is 23 or 25 hours long.
pub fn back_since(state: &ReviewState, day: UtcMillis) -> Option<UtcMillis> {
    (is_missed(state) && state.last_utc < day && state.due_utc < day.plus_millis(DAY_MS))
        .then(|| state.due_utc.min(day))
}

/// When a card that is not due yet is offered: its due time, and for a missed card the
/// start of the learner's day it comes back on, when that is earlier.
pub fn offered_from(state: &ReviewState, due: UtcMillis, day: Option<UtcMillis>) -> UtcMillis {
    let (true, Some(day)) = (is_missed(state), day) else {
        return due;
    };
    let after = i128::from(state.last_utc.0).max(i128::from(state.due_utc.0) - i128::from(DAY_MS))
        - i128::from(day.0);
    let days = after.div_euclid(i128::from(DAY_MS)) + 1;
    let start = i128::from(day.0) + days.max(1) * i128::from(DAY_MS);
    i64::try_from(start).map_or(due, |s| UtcMillis(s).min(due))
}

// ---------------------------------------------------------------- variants

/// One recorded use of a version of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariantUse {
    /// When.
    pub at: UtcMillis,
    /// The version; 0 is the task itself.
    pub variant: u8,
}

/// The version to show next: the one after the version used last, going round. With no
/// recorded use, the task itself. Of uses at one moment the later one in `uses` counts.
pub fn next_variant(versions: usize, uses: impl IntoIterator<Item = VariantUse>) -> u8 {
    if versions <= 1 {
        return 0;
    }
    uses.into_iter()
        .max_by_key(|u| u.at)
        .and_then(|u| u8::try_from((usize::from(u.variant) + 1) % versions).ok())
        .unwrap_or(0)
}

/// The latest moment a session shows something happened in it.
fn last_activity(session: &Session) -> Option<UtcMillis> {
    let attempts = session.attempts().iter().map(|a| a.submitted_utc);
    let hints = session.hints().iter().map(|h| h.at);
    let turns = session.turns().iter().map(|t| t.at);
    attempts.chain(hints).chain(turns).max()
}

/// The version of `task` a review shows next, chosen from the recorded history of the
/// skill: a lesson session and an assessment item use the task itself, a review answer
/// the version it was graded against. `card` stands for a use whose record is gone.
pub fn variant_to_show(
    pack: &Pack,
    task: &crate::model::TaskId,
    card: Option<&ReviewState>,
    sessions: &[Session],
    reviews: &[crate::history::GradedReview],
    runs: &[crate::history::RunOf<'_>],
) -> u8 {
    let versions = pack.versions(task);
    if versions <= 1 {
        return 0;
    }
    let base = |at| VariantUse { at, variant: 0 };
    let card = card.map(|c| base(c.last_utc));
    let lessons = sessions
        .iter()
        .filter(|s| &s.pack().id == pack.id() && s.task_id() == task)
        .filter_map(last_activity)
        .map(base);
    let items = runs
        .iter()
        .filter(|r| {
            let sources = r.run.sources();
            r.run.order().into_iter().enumerate().any(|(i, id)| {
                let of_pack = match sources.get(i).copied().flatten() {
                    Some(src) => &src.pack == pack.id(),
                    None => r.pack == Some(pack.id()),
                };
                of_pack && id == task
            })
        })
        .map(|r| base(r.run.started_utc()));
    let answers = reviews
        .iter()
        .filter(|r| &r.receipt.pack == pack.id() && &r.receipt.task == task)
        .map(|r| VariantUse {
            at: r.at,
            variant: r.variant,
        });
    next_variant(
        versions,
        card.into_iter().chain(lessons).chain(items).chain(answers),
    )
}
