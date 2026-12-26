//! Goals (D-118): a route of steps the learner follows. The core checks a route and decides
//! what each step stands at (`atlas_core::goals`); this module keeps the rows.

use atlas_core::board::{Goal, GoalRow, StepRow};
use atlas_core::goals::GoalDraft;
use atlas_core::model::UtcMillis;
use atlas_core::places::Subject;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Deserializer};
use serde_json::json;

use crate::places::{Places, corrupt, new_id, require_folder, subject_of};
use crate::skills::Board;
use crate::sync::places::claim;
use crate::threads::require_thread;
use crate::{Store, StoreError, model};

/// Most goals the learner can make on one device.
pub const MAX_GOALS: usize = 200;

/// Checks the route and the identifiers of a stored goal.
pub(crate) fn check_row(g: &GoalRow) -> Result<(), StoreError> {
    model::id("goal.id", &g.id)?;
    if let Some(f) = &g.folder_id {
        model::id("goal.folder_id", f)?;
    }
    for t in g.steps.iter().filter_map(|s| s.thread_id.as_deref()) {
        model::id("goal.steps.thread_id", t)?;
    }
    Ok(GoalDraft {
        name: g.name.clone(),
        about: g.about.clone(),
        subject: g.subject,
        steps: g.steps.iter().map(|s| s.step.clone()).collect(),
    }
    .check()?)
}

/// What the learner saves of a goal; without `id` a new one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalSave {
    /// The goal to change. Its steps keep their marks by identifier.
    #[serde(default)]
    pub id: Option<String>,
    /// The route.
    pub draft: GoalDraft,
    /// The folder it belongs to.
    pub folder_id: Option<String>,
    /// The learner's local midnight; the UTC one without it.
    #[serde(default)]
    pub day_start_utc: Option<i64>,
}

/// Marks a step.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalStepUpdate {
    /// The goal.
    pub goal_id: String,
    /// The step.
    pub step_id: String,
    /// The learner knows it, or takes that back.
    #[serde(default)]
    pub known: Option<bool>,
    /// The topic opened for it; `null` takes it off, absent leaves it.
    #[serde(default, deserialize_with = "present")]
    pub thread_id: Option<Option<String>>,
    /// The learner's local midnight; the UTC one without it.
    #[serde(default)]
    pub day_start_utc: Option<i64>,
}

fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

// ---------------------------------------------------------------- rows

fn rows_where(
    c: &Connection,
    filter: &str,
    p: impl rusqlite::Params,
) -> Result<Vec<GoalRow>, StoreError> {
    let mut st = c.prepare(&format!(
        "SELECT id, name, about, subject, folder_id, created_utc, steps_json FROM goal
         WHERE {filter} ORDER BY created_utc, id"
    ))?;
    let rows = st
        .query_map(p, |r| {
            Ok((
                GoalRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    about: r.get(2)?,
                    subject: subject_of(&r.get::<_, String>(3)?),
                    folder_id: r.get(4)?,
                    created_utc: r.get(5)?,
                    steps: Vec::new(),
                },
                r.get::<_, String>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(g, steps)| {
            Ok(GoalRow {
                steps: serde_json::from_str(&steps)
                    .map_err(|_| corrupt("the steps of a goal do not parse"))?,
                ..g
            })
        })
        .collect()
}

pub(crate) fn goal_row(c: &Connection, id: &str) -> Result<Option<GoalRow>, StoreError> {
    Ok(rows_where(c, "id=?1", [id])?.pop())
}

pub(crate) fn goals_all(c: &Connection) -> Result<Vec<GoalRow>, StoreError> {
    rows_where(c, "1", [])
}

pub(crate) fn write_goal(c: &Connection, g: &GoalRow) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO goal(id, name, about, subject, folder_id, created_utc, steps_json)
         VALUES(?1,?2,?3,?4,?5,?6,?7)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name, about=excluded.about,
           subject=excluded.subject, folder_id=excluded.folder_id,
           created_utc=excluded.created_utc, steps_json=excluded.steps_json",
        params![
            g.id,
            g.name,
            g.about,
            g.subject.as_str(),
            g.folder_id,
            g.created_utc,
            serde_json::to_string(&g.steps).map_err(|_| StoreError::WriteFailed)?
        ],
    )?;
    Ok(())
}

/// The goal as it reads here: a folder or a topic that is not here is none.
pub(crate) fn resolved(
    c: &Connection,
    places: &Places,
    mut g: GoalRow,
) -> Result<GoalRow, StoreError> {
    let place = places.of(Some((g.subject, g.folder_id.as_deref())), None, None);
    g.subject = place.subject.unwrap_or(Subject::Other);
    g.folder_id = place.folder_id;
    for s in &mut g.steps {
        if let Some(t) = &s.thread_id
            && !thread_here(c, t)?
        {
            s.thread_id = None;
        }
    }
    Ok(g)
}

fn thread_here(c: &Connection, id: &str) -> Result<bool, StoreError> {
    let one = c.query_row("SELECT 1 FROM thread WHERE id=?1", [id], |_| Ok(()));
    Ok(one.optional()?.is_some())
}

fn view(c: &Connection, board: &Board, g: GoalRow) -> Result<Goal, StoreError> {
    Ok(board.core.goal(resolved(c, &board.places, g)?))
}

fn one(c: &Connection, id: &str, day: Option<i64>, now: UtcMillis) -> Result<Goal, StoreError> {
    let g = goal_row(c, id)?.ok_or(StoreError::NotFound { what: "goal" })?;
    view(c, &Board::load(c, day.map(UtcMillis), now)?, g)
}

/// Tells the journal which of the fields that cannot be empty the learner changed.
fn claim_changes(
    c: &Connection,
    before: Option<&GoalRow>,
    g: &GoalRow,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let Some(b) = before else {
        return Ok(());
    };
    if b.name != g.name {
        claim(c, ("goal", &g.id, "name"), json!(g.name), now)?;
    }
    let drafts = |g: &GoalRow| g.steps.iter().map(|s| s.step.clone()).collect::<Vec<_>>();
    if drafts(b) != drafts(g) {
        claim(c, ("goal", &g.id, "steps"), json!(drafts(g)), now)?;
    }
    Ok(())
}

impl Store {
    /// The learner's goals, oldest first, with the state of every step.
    pub fn goal_list(
        &mut self,
        day_start: Option<UtcMillis>,
        now: UtcMillis,
    ) -> Result<Vec<Goal>, StoreError> {
        self.read(|c| {
            let goals = goals_all(c)?;
            if goals.is_empty() {
                return Ok(Vec::new());
            }
            let board = Board::load(c, day_start, now)?;
            goals.into_iter().map(|g| view(c, &board, g)).collect()
        })
    }

    /// Makes a goal, or gives the one named by `id` another route. The same again writes
    /// nothing.
    pub fn goal_save(&mut self, r: &GoalSave, now: UtcMillis) -> Result<Goal, StoreError> {
        r.draft.check()?;
        for (field, id) in [("goal.id", &r.id), ("goal.folder_id", &r.folder_id)] {
            if let Some(id) = id {
                model::id(field, id)?;
            }
        }
        self.write(now, |w| {
            let before = match &r.id {
                Some(id) => Some(goal_row(w, id)?.ok_or(StoreError::NotFound { what: "goal" })?),
                None => None,
            };
            if before.is_none() && goals_all(w)?.len() >= MAX_GOALS {
                return Err(StoreError::Invalid {
                    field: "goal",
                    reason: "there are 200 goals already",
                });
            }
            let subject = match &r.folder_id {
                Some(f) => require_folder(w, f)?.subject,
                None => r.draft.subject,
            };
            let marks = |id: &str| {
                let old = before.as_ref()?.steps.iter().find(|s| s.step.id == id)?;
                Some((old.known, old.thread_id.clone()))
            };
            let steps = r.draft.steps.iter().map(|step| {
                let (known, thread_id) = marks(&step.id).unwrap_or_default();
                StepRow {
                    step: step.clone(),
                    known,
                    thread_id,
                }
            });
            let g = GoalRow {
                id: match &before {
                    Some(b) => b.id.clone(),
                    None => new_id(w, "g")?,
                },
                name: r.draft.name.clone(),
                about: r.draft.about.clone(),
                subject,
                folder_id: r.folder_id.clone(),
                created_utc: before.as_ref().map_or(now.0, |b| b.created_utc),
                steps: steps.collect(),
            };
            if before.as_ref() == Some(&g) {
                w.unchanged();
            } else {
                claim_changes(w, before.as_ref(), &g, now)?;
                write_goal(w, &g)?;
            }
            one(w, &g.id, r.day_start_utc, now)
        })
    }

    /// Marks a step as known or ties it to a topic. The same again writes nothing.
    pub fn goal_step(&mut self, r: &GoalStepUpdate, now: UtcMillis) -> Result<Goal, StoreError> {
        model::id("goal_id", &r.goal_id)?;
        model::id("step_id", &r.step_id)?;
        if let Some(Some(t)) = &r.thread_id {
            model::id("thread_id", t)?;
        }
        self.write(now, |w| {
            let before = goal_row(w, &r.goal_id)?.ok_or(StoreError::NotFound { what: "goal" })?;
            let mut g = before.clone();
            let step = g
                .steps
                .iter_mut()
                .find(|s| s.step.id == r.step_id)
                .ok_or(StoreError::NotFound { what: "step" })?;
            if let Some(known) = r.known {
                step.known = known;
            }
            if let Some(thread) = &r.thread_id {
                if let Some(t) = thread {
                    require_thread(w, t)?;
                }
                step.thread_id.clone_from(thread);
            }
            if g == before {
                w.unchanged();
            } else {
                write_goal(w, &g)?;
            }
            one(w, &g.id, r.day_start_utc, now)
        })
    }

    /// Deletes a goal. The topics of its steps stay.
    pub fn goal_delete(&mut self, id: &str, now: UtcMillis) -> Result<(), StoreError> {
        model::id("goal.id", id)?;
        self.write(now, |w| {
            match w.execute("DELETE FROM goal WHERE id=?1", [id])? {
                0 => Err(StoreError::NotFound { what: "goal" }),
                _ => Ok(()),
            }
        })
    }
}
