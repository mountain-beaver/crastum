//! The lines of the review log: what a session or a review answer adds to the memory of a
//! skill, and what one more line does to it. The same lines give the same memory on every
//! device, and the memory the live path wrote.

use atlas_core::history::ReviewAnswerRecord;
use atlas_core::memory::replayed;
use atlas_core::model::{AttemptMode, UtcMillis};
use atlas_core::pedagogy::episode::Phase;
use atlas_core::review::{DAY_MS, Grade, ReviewState};
use atlas_core::schedule::{Fsrs, ReviewKind};
use atlas_core::session::{Evidence, Session};
use rusqlite::{Connection, params};
use serde_json::Value;

use super::ReviewLine;
use crate::export::KeptAttempt;
use crate::{StoreError, memory, study};

/// The line of a session. A miss that moved the memory is one from the moment it happened,
/// while the session goes on, and the only one. Without it a finished session has the line
/// of its last answer, as every session had before D-113.
pub(crate) fn session_line(c: &Connection, s: &Session) -> Result<Option<ReviewLine>, StoreError> {
    if let Some(m) = memory::marked(c, s)? {
        return Ok(Some(ReviewLine {
            skill: memory::skill_of(s),
            grade: m.grade,
            eliminated: false,
            kept: memory::kept_miss(s, &m)?,
        }));
    }
    let Some(a) = s.attempts().last().filter(|_| s.phase() == Phase::Done) else {
        return Ok(None);
    };
    let ends = if s.is_prediction() {
        s.prediction_tested()
    } else {
        a.correct || !s.mode().policy().retries
    };
    let Some(grade) = Grade::from_session(s).filter(|_| ends) else {
        return Ok(None);
    };
    let mode = serde_json::to_value(a.mode).map_err(|_| StoreError::WriteFailed)?;
    Ok(Some(ReviewLine {
        skill: memory::skill_of(s),
        grade,
        eliminated: s.evidence() == Evidence::Eliminated,
        kept: KeptAttempt {
            id: a.id.as_str().to_owned(),
            pack: (s.pack().id.as_str().to_owned(), s.pack().rev.0),
            task: s.task_id().as_str().to_owned(),
            mode: mode.as_str().unwrap_or_default().to_owned(),
            answer: serde_json::to_value(&a.answer).map_err(|_| StoreError::WriteFailed)?,
            correct: a.correct,
            hints: a.hints,
            submitted_utc: a.submitted_utc.0,
        },
    }))
}

/// The log line of a review answer. The stored grade is after the delayed-transfer rule;
/// the scheduler applies that rule again, so the line keeps the grade before it.
pub(crate) fn answer_line(r: &ReviewAnswerRecord) -> Result<ReviewLine, StoreError> {
    let correct = r.grade != Grade::NotYet;
    Ok(ReviewLine {
        skill: format!("{}/{}", r.pack.0, r.task),
        grade: if correct && r.kind == ReviewKind::DelayedTransfer {
            Grade::DelayedTransfer
        } else {
            r.grade
        },
        eliminated: false,
        kept: KeptAttempt {
            id: study::review_attempt_id(&r.client_event),
            pack: r.pack.clone(),
            task: r.task.clone(),
            mode: "review".to_owned(),
            answer: serde_json::to_value(&r.answer).map_err(|_| StoreError::WriteFailed)?,
            correct,
            hints: 0,
            submitted_utc: r.submitted_utc,
        },
    })
}

pub(crate) fn insert_line(c: &Connection, l: &ReviewLine) -> Result<bool, StoreError> {
    let text = |v: Value| v.as_str().map(str::to_owned).ok_or(StoreError::WriteFailed);
    Ok(c.execute(
        "INSERT INTO review_log(attempt_id,skill,at_utc,grade,eliminated,kept_json) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(attempt_id) DO NOTHING",
        params![
            l.kept.id,
            l.skill,
            l.kept.submitted_utc,
            text(serde_json::to_value(l.grade).map_err(|_| StoreError::WriteFailed)?)?,
            i64::from(l.eliminated),
            serde_json::to_string(&l.kept).map_err(|_| StoreError::WriteFailed)?
        ],
    )? > 0)
}

/// The memory of a skill and the attempt behind it.
pub(super) type Memory = Option<(ReviewState, KeptAttempt)>;

/// The rule a line is replayed by. The log does not name the app that wrote a line, so the
/// answer of a review says it by its due date, which is stored with it: past a day after a
/// miss, only an app before D-113 set it. All devices hold the same answers, so they all
/// come to the same date. A practice miss is a line only since D-113.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Rule {
    /// A miss is due a day later at most.
    pub(super) tomorrow: bool,
}

impl Rule {
    /// The rule for a line whose stored review answer was due at `due`, if it has one.
    /// `old_exams`: a missed exam keeps the interval an older app gave it. Nothing stored
    /// tells such an exam from a newer one.
    pub(super) fn of(l: &KeptAttempt, due: Option<i64>, old_exams: bool) -> Rule {
        let dated = due
            .is_some_and(|due| i128::from(due) > i128::from(l.submitted_utc) + i128::from(DAY_MS));
        Rule {
            tomorrow: !dated && !(old_exams && l.mode == "exam"),
        }
    }
}

/// The memory after one more line. A success after a wrong pick that did not count itself
/// (a session older than D-113) never creates a card.
pub(super) fn step(
    state: Memory,
    grade: Grade,
    eliminated: bool,
    kept: KeptAttempt,
    rule: Rule,
) -> Memory {
    if eliminated && state.is_none() {
        return None;
    }
    let mode = match kept.mode.as_str() {
        "exam" => AttemptMode::Exam,
        "review" => AttemptMode::Review,
        _ => AttemptMode::Practice,
    };
    let next = replayed(
        &Fsrs::default(),
        state.as_ref().map(|s| &s.0),
        grade,
        UtcMillis(kept.submitted_utc),
        mode,
        kept.correct,
        rule.tomorrow,
    );
    Some((next, kept))
}

/// Whether a line is a miss that counted: marked here too, so that this device tells the
/// session of it apart from one older than the rule.
pub(super) fn is_miss(l: &ReviewLine) -> bool {
    l.kept.mode == "practice" && !l.kept.correct
}
