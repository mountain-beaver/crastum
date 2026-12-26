//! How a session moves the review memory of its skill (D-113). The rule is the core's
//! (`atlas_core::memory`); this module keeps the mark of a miss that counted, so that
//! nothing later in the session counts again, and stores an opened solution as the attempt
//! its card refers to.
//!
//! The row of an opened solution has the answer `null`: nothing was submitted. No
//! submission owns it, and it goes when a later answer takes its place behind the card.

use atlas_core::memory::{Miss, counted_miss, misses, session_move};
use atlas_core::review::ReviewState;
use atlas_core::schedule::Fsrs;
use atlas_core::session::Session;
use rusqlite::Connection;
use serde_json::Value;

use crate::export::{ExportData, KeptAttempt, insert_kept};
use crate::{StoreError, study};

/// Remembers that this miss moved the memory.
pub(crate) fn mark(c: &Connection, attempt: &str) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO review_miss(attempt_id) VALUES(?1) ON CONFLICT DO NOTHING",
        [attempt],
    )?;
    Ok(())
}

/// The miss of a session that moved the memory, if one did.
pub(crate) fn marked(c: &Connection, s: &Session) -> Result<Option<Miss>, StoreError> {
    for m in misses(s) {
        let known: i64 = c.query_row(
            "SELECT count(*) FROM review_miss WHERE attempt_id=?1",
            [m.id.as_str()],
            |r| r.get(0),
        )?;
        if known > 0 {
            return Ok(Some(m));
        }
    }
    Ok(None)
}

/// The skill of a session, as the review memory names it.
pub(crate) fn skill_of(s: &Session) -> String {
    format!("{}/{}", s.pack().id.as_str(), s.task_id().as_str())
}

/// A miss as a stored attempt.
pub(crate) fn kept_miss(s: &Session, m: &Miss) -> Result<KeptAttempt, StoreError> {
    let attempt = m.attempt.and_then(|i| s.attempts().get(i));
    let mode = serde_json::to_value(s.mode().attempt_mode());
    Ok(KeptAttempt {
        id: m.id.as_str().to_owned(),
        pack: (s.pack().id.as_str().to_owned(), s.pack().rev.0),
        task: s.task_id().as_str().to_owned(),
        mode: mode
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .ok_or(StoreError::WriteFailed)?,
        answer: match attempt {
            Some(a) => serde_json::to_value(&a.answer).map_err(|_| StoreError::WriteFailed)?,
            None => Value::Null,
        },
        correct: false,
        hints: attempt.map_or(s.hints().len() as u32, |a| a.hints),
        submitted_utc: m.at.0,
    })
}

/// Moves the review memory after the latest event of a session, when the core says so.
/// The attempts of the session are stored already.
pub(crate) fn follow(c: &Connection, s: &Session) -> Result<(), StoreError> {
    let skill = skill_of(s);
    let previous = study::load_review(c, &skill)?;
    let counted = marked(c, s)?.is_some();
    let Some(next) = session_move(&Fsrs::default(), s, previous.as_ref(), counted) else {
        return Ok(());
    };
    let attempt = match &next.miss {
        Some(m) => {
            if m.attempt.is_none() {
                insert_kept(c, &kept_miss(s, m)?)?;
            }
            mark(c, m.id.as_str())?;
            m.id.as_str()
        }
        None => s.attempts().last().map_or("", |a| a.id.as_str()),
    };
    study::write_review(c, &skill, &next.state, attempt)
}

/// Marks the misses of restored sessions that moved the memory. A backup carries no marks,
/// so that an older app can read it: they follow from its own review memory.
pub(crate) fn mark_restored<'a>(
    c: &Connection,
    data: &ExportData,
    sessions: impl Iterator<Item = &'a crate::export::ExportSession>,
) -> Result<(), StoreError> {
    let memory: std::collections::BTreeMap<&str, &Value> = data
        .reviews
        .iter()
        .map(|r| (r.skill.as_str(), &r.memory))
        .collect();
    let bad = |detail| StoreError::NotBackup { detail };
    for s in sessions {
        let s: Session = serde_json::from_value(s.snapshot.clone())
            .map_err(|_| bad("a session snapshot fails validation"))?;
        let Some(memory) = memory.get(skill_of(&s).as_str()) else {
            continue;
        };
        let memory: ReviewState = serde_json::from_value((*memory).clone())
            .map_err(|_| bad("a review state fails validation"))?;
        if let Some(m) = counted_miss(&s, &memory) {
            mark(c, m.id.as_str())?;
        }
    }
    Ok(())
}
