//! The course of a lesson (LRN-5): which step comes next, decided here for every host
//! from the pack and from what the learner did. A host keeps no task list of its own.
//!
//! The order is the order of the lesson tasks in the pack: exploration, prediction,
//! worked example, supported practice. Independent work on the primary form of the
//! main skill (fresh instances of its family) follows the last lesson task of that
//! skill; the tasks after it come next. A step marked optional is offered on demand
//! and never blocks the course: skipping it says nothing about the learner.

use super::episode::{Outcome, Phase};
use crate::model::TaskId;
use crate::pack::Pack;
use crate::pack::family::{Grading, Interaction, Objective, Purpose, Role, Seen};
use crate::params::Params;
use crate::session::Session;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// What the learner did on one task, oldest first in a history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The task or the instance.
    pub task: TaskId,
    /// Where its episode is.
    pub phase: Phase,
    /// How it ended.
    pub outcome: Option<Outcome>,
}

impl Record {
    /// The record of a session.
    pub fn of(session: &Session) -> Record {
        Record {
            task: session.task_id().clone(),
            phase: session.phase(),
            outcome: session.outcome(),
        }
    }
}

/// What a step of a lesson is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// Free work with the model.
    Explore,
    /// A prediction tested on the model.
    Predict,
    /// Practice that is not graded: a worked example, a supported task.
    Guided,
    /// A graded task of the lesson.
    Check,
    /// Fresh instances of the primary form, alone.
    Independent,
}

/// Where a step is for this learner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    /// Not reached.
    Todo,
    /// Started and not finished.
    Open,
    /// Finished, whatever the outcome.
    Done,
    /// Passed over without an answer.
    Skipped,
}

/// One step of a lesson.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LessonStep {
    /// The task to open. For independent work: the instance to continue or the next
    /// fresh one; `None` when every instance was shown.
    pub task: Option<TaskId>,
    /// Title.
    pub title: String,
    /// What the step is.
    pub kind: StepKind,
    /// Where it is.
    pub state: StepState,
    /// The skill it belongs to.
    pub skill: Option<String>,
}

/// The course of a lesson for one learner.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lesson {
    /// The steps of the course, in order.
    pub steps: Vec<LessonStep>,
    /// The index of the step to work on now; `None` when the course is finished.
    pub current: Option<usize>,
    /// Steps offered on demand (a check of something the lesson builds on), in pack
    /// order.
    pub basics: Vec<LessonStep>,
    /// Of `basics`: the indices worth a look now, because the last finished step did
    /// not go well and its skill builds on theirs.
    pub suggested: Vec<usize>,
    /// The index of the independent step, for "Try one on my own".
    pub independent: Option<usize>,
}

fn state_of(records: &[&Record]) -> StepState {
    match records.last() {
        None => StepState::Todo,
        Some(r) if r.phase != Phase::Done => {
            // An earlier finished try counts: reopening does not undo it.
            if records.iter().any(|r| r.phase == Phase::Done) {
                StepState::Done
            } else {
                StepState::Open
            }
        }
        Some(r) => match r.outcome {
            Some(Outcome::Skipped | Outcome::Abandoned) => StepState::Skipped,
            _ => StepState::Done,
        },
    }
}

/// Every skill `skill` builds on, directly or not.
fn builds_on(pack: &Pack, skill: &str) -> BTreeSet<String> {
    let requires: BTreeMap<&str, &[String]> = pack
        .skills()
        .iter()
        .map(|s| (s.id.as_str(), s.requires.as_slice()))
        .collect();
    let mut out = BTreeSet::new();
    let mut todo = vec![skill.to_owned()];
    while let Some(s) = todo.pop() {
        for r in requires.get(s.as_str()).copied().unwrap_or_default() {
            if out.insert(r.clone()) {
                todo.push(r.clone());
            }
        }
    }
    out
}

/// Whether an outcome is a reason to look at what the step builds on.
fn went_badly(o: Option<Outcome>) -> bool {
    matches!(
        o,
        Some(Outcome::NotSolved | Outcome::SolutionViewed | Outcome::SolvedWithHelp)
    )
}

/// The course of the lesson of `pack` after `history` (oldest first).
pub fn lesson(pack: &Pack, history: &[Record], params: &Params) -> Lesson {
    let by_task =
        |id: &TaskId| -> Vec<&Record> { history.iter().filter(|r| &r.task == id).collect() };
    let primary = pack.families().iter().find(|f| f.primary);
    let core_skill = primary.and_then(|f| f.meta.skill.clone());

    let mut steps = Vec::new();
    let mut basics = Vec::new();
    let mut slot_after: Option<usize> = None;
    for t in pack.tasks().iter().filter(|t| t.meta.role == Role::Lesson) {
        let kind = if t.meta.interaction == Interaction::Predict {
            StepKind::Predict
        } else if t.meta.objective == Objective::Measure {
            StepKind::Explore
        } else if t.meta.grading == Grading::Formative {
            StepKind::Guided
        } else {
            StepKind::Check
        };
        let step = LessonStep {
            task: Some(t.id.clone()),
            title: t.title.clone(),
            kind,
            state: state_of(&by_task(&t.id)),
            skill: t.meta.skill.clone(),
        };
        if t.meta.optional {
            basics.push(step);
        } else {
            if core_skill.is_some() && t.meta.skill == core_skill {
                slot_after = Some(steps.len());
            }
            steps.push(step);
        }
    }

    // Independent work on the primary form.
    let mut independent = None;
    if let Some(family) = primary {
        let of_family: Vec<&Record> = history
            .iter()
            .filter(|r| {
                pack.resolve(&r.task)
                    .and_then(|t| t.instance())
                    .is_some_and(|i| i.family == family.id)
            })
            .collect();
        let instances: BTreeSet<TaskId> = of_family.iter().map(|r| r.task.clone()).collect();
        let keys: BTreeSet<String> = instances
            .iter()
            .filter_map(|id| pack.resolve(id).and_then(|t| t.instance()))
            .map(|i| i.variant_key.clone())
            .collect();
        let open = of_family
            .iter()
            .rev()
            .find(|r| r.phase != Phase::Done)
            .map(|r| r.task.clone());
        let fresh = || {
            pack.pick_instance(
                &family.id,
                Seen {
                    instances: &instances,
                    keys: &keys,
                },
                Purpose::Lesson,
                params.held_keys,
            )
            .map(|t| t.id.clone())
        };
        // Done means an instance was worked on to its end; one that was only skipped
        // or left is not.
        let worked = of_family.iter().any(|r| {
            r.phase == Phase::Done
                && !matches!(r.outcome, Some(Outcome::Skipped | Outcome::Abandoned))
        });
        let state = if worked {
            StepState::Done
        } else if open.is_some() {
            StepState::Open
        } else if of_family.is_empty() {
            StepState::Todo
        } else {
            StepState::Skipped
        };
        let at = slot_after.map_or(steps.len(), |i| i + 1);
        steps.insert(
            at,
            LessonStep {
                task: open.or_else(fresh),
                title: family.title.clone(),
                kind: StepKind::Independent,
                state,
                skill: family.meta.skill.clone(),
            },
        );
        independent = Some(at);
    }

    let current = steps
        .iter()
        .position(|s| matches!(s.state, StepState::Todo | StepState::Open) && s.task.is_some());

    // After a step that did not go well: the optional checks of what its skill builds
    // on, as far as they were not done.
    let last = history.iter().rev().find(|r| r.phase == Phase::Done);
    let suggested = match last.filter(|r| went_badly(r.outcome)) {
        None => Vec::new(),
        Some(r) => {
            let skill = pack.resolve(&r.task).and_then(|t| t.meta.skill.clone());
            let below = skill.map(|s| builds_on(pack, &s)).unwrap_or_default();
            basics
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    matches!(b.state, StepState::Todo | StepState::Skipped)
                        && b.skill.as_ref().is_some_and(|s| below.contains(s))
                })
                .map(|(i, _)| i)
                .collect()
        }
    };

    Lesson {
        steps,
        current,
        basics,
        suggested,
        independent,
    }
}
