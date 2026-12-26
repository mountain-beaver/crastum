//! Attempts a review card refers to although their thread is gone (`kept_attempts`).

use atlas_core::answer::Answer;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::bad;
use crate::{StoreError, learning, threads};

/// An attempt that outlived its thread, for the review card that refers to it, or the
/// opened solution behind a card (its answer is `null`: nothing was submitted).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptAttempt {
    /// Identifier.
    pub id: String,
    /// Pack and revision of the task.
    pub pack: (String, u32),
    /// Task.
    pub task: String,
    /// Mode of the session.
    pub mode: String,
    /// The answer.
    pub answer: Value,
    /// Whether it was correct.
    pub correct: bool,
    /// Hints used.
    pub hints: u32,
    /// Submission time, UTC milliseconds.
    pub submitted_utc: i64,
}

impl KeptAttempt {
    /// Whether the answer is one, or is missing where only an opened solution can be.
    pub(crate) fn answer_ok(&self) -> bool {
        if self.answer.is_null() {
            return self.mode == "practice" && !self.correct;
        }
        match serde_json::from_value::<Answer>(self.answer.clone()) {
            // Only a review takes "I don't know".
            Ok(Answer::Unknown) => self.mode == "review" && !self.correct,
            other => other.is_ok(),
        }
    }
}

pub(super) fn kept_attempts(c: &Connection) -> Result<Vec<KeptAttempt>, StoreError> {
    kept_where(
        c,
        "?1 IS NULL AND id IN (SELECT last_attempt FROM review)
           AND id NOT IN (SELECT attempt_id FROM submission)
           AND id NOT IN (SELECT attempt_id FROM review_answer)",
        None,
    )
}

/// The attempt behind a review card.
pub(crate) fn attempt_kept(c: &Connection, id: &str) -> Result<KeptAttempt, StoreError> {
    kept_where(c, "id=?1", Some(id))?
        .pop()
        .ok_or(StoreError::Corrupt {
            detail: "a review card names a missing attempt",
        })
}

fn kept_where(
    c: &Connection,
    filter: &str,
    id: Option<&str>,
) -> Result<Vec<KeptAttempt>, StoreError> {
    let mut st = c.prepare(&format!(
        "SELECT id, pack_id, rev, task, mode, state_json, correct, hints, submitted_utc FROM attempt
         WHERE {filter} ORDER BY id"
    ))?;
    let rows = st.query_map([id], |r| {
        Ok((
            KeptAttempt {
                id: r.get(0)?,
                pack: (r.get(1)?, r.get(2)?),
                task: r.get(3)?,
                mode: r.get(4)?,
                answer: Value::Null,
                correct: r.get::<_, i64>(6)? != 0,
                hints: r.get(7)?,
                submitted_utc: r.get(8)?,
            },
            r.get::<_, String>(5)?,
        ))
    })?;
    rows.map(|row| {
        let (a, answer) = row?;
        Ok(KeptAttempt {
            answer: threads::json(&answer)?,
            ..a
        })
    })
    .collect()
}

/// Whether `task` is a task of the pack: a listed one, or an instance of a family.
fn has_task(pack: &atlas_core::pack::Pack, task: &str) -> bool {
    atlas_core::model::TaskId::new(task).is_ok_and(|id| pack.resolve(&id).is_some())
}

/// Writes a kept attempt unless its thread is here (again) with the attempt itself.
pub(crate) fn insert_kept(w: &Connection, a: &KeptAttempt) -> Result<(), StoreError> {
    let invalid = || bad("a kept attempt fails validation");
    let pack = learning::load_pack(w, &a.pack.0, a.pack.1)
        .map_err(|_| bad("a kept attempt refers to a missing pack"))?;
    let known = has_task(&pack, &a.task);
    let answer: Option<Answer> = serde_json::from_value(a.answer.clone()).map_err(|_| invalid())?;
    if !known
        || !a.answer_ok()
        || !matches!(a.mode.as_str(), "practice" | "exam" | "review")
        || atlas_core::model::AttemptId::new(&a.id).is_err()
    {
        return Err(invalid());
    }
    w.execute(
        "INSERT INTO attempt(id, pack_id, rev, task, mode, state_json, correct, hints, submitted_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(id) DO NOTHING",
        params![
            a.id,
            a.pack.0,
            a.pack.1,
            a.task,
            a.mode,
            serde_json::to_string(&answer).map_err(|_| StoreError::WriteFailed)?,
            i64::from(a.correct),
            a.hints,
            a.submitted_utc
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An instance of a family is a task of its pack although the pack does not list it: an
    /// opened solution of one is kept like any other.
    #[test]
    fn a_kept_attempt_names_a_listed_task_or_an_instance() {
        let pack = atlas_core::pack::Pack::parse_with(
            include_str!("../../../../packs/fixtures/sine-v3-draft.json"),
            &atlas_core::pack::CheckOptions::AUTHORED,
        )
        .unwrap();
        let instance = pack.instances()[0].id.as_str();
        assert!(pack.tasks().iter().all(|t| t.id.as_str() != instance));
        assert!(has_task(&pack, instance));
        assert!(has_task(&pack, pack.tasks()[0].id.as_str()));
        for unknown in ["", "nothing", "a b"] {
            assert!(!has_task(&pack, unknown), "{unknown:?}");
        }
    }
}
