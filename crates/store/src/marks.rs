//! Tasks the learner took out of the review (D-135). The mark lies beside the pack, which
//! never changes; what a withdrawn task no longer counts for is the core's rule
//! (`atlas_core::withdrawn`).

use atlas_core::assessment::{AssessmentError, AssessmentRun};
use atlas_core::board::name_of;
use atlas_core::model::UtcMillis;
use atlas_core::withdrawn::{WithdrawReason, Withdrawn, skill_parts};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::learning::load_pack;
use crate::{Store, StoreError};

/// Most characters of a stored reason. A later build may have words this one does not know.
const MAX_REASON_CHARS: usize = 32;

/// What the learner said about a task, as stored and exported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskMark {
    /// `pack/task`, the key of the review card.
    pub skill: String,
    /// Out of the review; not any more when false.
    pub withdrawn: bool,
    /// Why: `answer`, `unclear`, `off_topic`, a word of a later build, or empty.
    pub reason: String,
    /// When, UTC milliseconds.
    pub updated_utc: i64,
}

impl TaskMark {
    /// Whether a mark from a backup or another device can be stored.
    pub(crate) fn ok(&self) -> bool {
        skill_parts(&self.skill).is_some() && reason_ok(&self.reason)
    }
}

pub(crate) fn reason_ok(s: &str) -> bool {
    s.len() <= MAX_REASON_CHARS && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

/// Names a task.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskRef {
    /// Pack.
    pub pack_id: String,
    /// Task.
    pub task_id: String,
}

/// Takes a task out of the review.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskWithdraw {
    /// Pack.
    pub pack_id: String,
    /// Task.
    pub task_id: String,
    /// Why.
    pub reason: WithdrawReason,
}

/// A withdrawn task as the page lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WithdrawnTask {
    /// Pack.
    pub pack_id: String,
    /// Task.
    pub task_id: String,
    /// What it is called.
    pub title: String,
    /// Its question.
    pub prompt: String,
    /// Why; none for a reason of a later build.
    pub reason: Option<WithdrawReason>,
    /// When, UTC milliseconds.
    pub withdrawn_utc: i64,
}

pub(crate) fn mark_row(c: &Connection, skill: &str) -> Result<Option<TaskMark>, StoreError> {
    Ok(marks_where(c, "skill=?1", Some(skill))?.pop())
}

/// Every mark, those of tasks that were put back too.
pub(crate) fn marks_all(c: &Connection) -> Result<Vec<TaskMark>, StoreError> {
    marks_where(c, "?1 IS NULL", None)
}

fn marks_where(
    c: &Connection,
    filter: &str,
    skill: Option<&str>,
) -> Result<Vec<TaskMark>, StoreError> {
    let mut st = c.prepare(&format!(
        "SELECT skill, withdrawn, reason, updated_utc FROM task_mark WHERE {filter} ORDER BY skill"
    ))?;
    let rows = st.query_map([skill], |r| {
        Ok(TaskMark {
            skill: r.get(0)?,
            withdrawn: r.get(1)?,
            reason: r.get(2)?,
            updated_utc: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn write_mark(c: &Connection, m: &TaskMark) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO task_mark(skill, withdrawn, reason, updated_utc) VALUES(?1,?2,?3,?4)
         ON CONFLICT(skill) DO UPDATE SET withdrawn=excluded.withdrawn, reason=excluded.reason,
           updated_utc=excluded.updated_utc",
        params![m.skill, m.withdrawn, m.reason, m.updated_utc],
    )?;
    Ok(())
}

/// The tasks that are out of the review now.
pub(crate) fn withdrawn(c: &Connection) -> Result<Withdrawn, StoreError> {
    let marks = marks_where(c, "?1 IS NULL AND withdrawn=1", None)?;
    Ok(Withdrawn::of(marks.iter().map(|m| m.skill.as_str())))
}

/// The key of a task that is here.
fn known_skill(c: &Connection, pack: &str, task: &str) -> Result<String, StoreError> {
    let skill = format!("{pack}/{task}");
    let (_, id) = skill_parts(&skill).ok_or(StoreError::Invalid {
        field: "task_id",
        reason: "is no task of a pack",
    })?;
    let rev: Option<u32> = c
        .query_row("SELECT max(rev) FROM pack WHERE id=?1", [pack], |r| {
            r.get(0)
        })
        .optional()?
        .flatten();
    let rev = rev.ok_or(StoreError::NotFound { what: "pack" })?;
    match load_pack(c, pack, rev)?.resolve(&id) {
        Some(_) => Ok(skill),
        None => Err(StoreError::NotFound { what: "task" }),
    }
}

/// Whether a repeated request means the stored run. Its tasks tell, until one was withdrawn or
/// put back since: then the request cannot be built again as it was.
pub(crate) fn same_order(
    c: &Connection,
    stored: &AssessmentRun,
    fresh: &Result<AssessmentRun, AssessmentError>,
) -> Result<bool, StoreError> {
    let same = |r: &AssessmentRun| r.order() == stored.order() && r.sources() == stored.sources();
    Ok(fresh.as_ref().is_ok_and(same) || !marks_all(c)?.is_empty())
}

impl Store {
    /// The tasks that are out of the review.
    pub fn withdrawn_tasks(&mut self) -> Result<Withdrawn, StoreError> {
        self.read(withdrawn)
    }

    /// Takes a task out of the review, or gives another reason for it.
    pub fn task_withdraw(&mut self, r: &TaskWithdraw, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            let skill = known_skill(w, &r.pack_id, &r.task_id)?;
            let reason = r.reason.as_str();
            if mark_row(w, &skill)?.is_some_and(|m| m.withdrawn && m.reason == reason) {
                w.unchanged();
                return Ok(());
            }
            write_mark(
                w,
                &TaskMark {
                    skill,
                    withdrawn: true,
                    reason: reason.to_owned(),
                    updated_utc: now.0,
                },
            )
        })
    }

    /// Puts a task back: its card goes on from where it was.
    pub fn task_restore(&mut self, r: &TaskRef, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            let skill = format!("{}/{}", r.pack_id, r.task_id);
            match mark_row(w, &skill)?.filter(|m| m.withdrawn) {
                Some(m) => write_mark(
                    w,
                    &TaskMark {
                        withdrawn: false,
                        reason: String::new(),
                        updated_utc: now.0,
                        ..m
                    },
                ),
                None => {
                    w.unchanged();
                    Ok(())
                }
            }
        })
    }

    /// The withdrawn tasks, the latest first. One whose pack is not here (yet) is left out.
    pub fn withdrawn_list(&mut self) -> Result<Vec<WithdrawnTask>, StoreError> {
        self.read(|c| {
            let mut marks = marks_where(c, "?1 IS NULL AND withdrawn=1", None)?;
            marks.sort_by_key(|m| std::cmp::Reverse(m.updated_utc));
            let mut out = Vec::with_capacity(marks.len());
            for m in marks {
                let Some((pack_id, task_id)) = skill_parts(&m.skill) else {
                    continue;
                };
                let rev: Option<u32> = c.query_row(
                    "SELECT max(rev) FROM pack WHERE id=?1",
                    [pack_id.as_str()],
                    |r| r.get(0),
                )?;
                let Some(rev) = rev else { continue };
                let pack = load_pack(c, pack_id.as_str(), rev)?;
                let (Some(title), Some(task)) = (name_of(&pack, &task_id), pack.resolve(&task_id))
                else {
                    continue;
                };
                out.push(WithdrawnTask {
                    pack_id: pack_id.as_str().to_owned(),
                    task_id: task_id.as_str().to_owned(),
                    title,
                    prompt: task.prompt.clone(),
                    reason: WithdrawReason::parse(&m.reason),
                    withdrawn_utc: m.updated_utc,
                });
            }
            Ok(out)
        })
    }
}
