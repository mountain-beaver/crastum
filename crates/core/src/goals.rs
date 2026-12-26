//! Goals (D-118): a route of steps, what each step stands at and which one comes next.

use std::collections::BTreeSet;

use crate::firm::{HOLDS, SLIPS};
use crate::model::check_id;
use crate::places::{PlaceError, Subject, check_line, check_optional_line, fault};
use serde::{Deserialize, Serialize};

/// Most characters of a goal's name.
pub const MAX_GOAL_NAME_CHARS: usize = 80;
/// Most characters of what a goal or a step is about.
pub const MAX_ABOUT_CHARS: usize = 200;
/// Most characters of a step's title.
pub const MAX_STEP_TITLE_CHARS: usize = 60;
/// Most steps of a goal.
pub const MAX_GOAL_STEPS: usize = 12;
/// Minutes a step may take.
pub const STEP_MINUTES: std::ops::RangeInclusive<u32> = 5..=240;

/// One step of a route before it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepDraft {
    /// Identifier inside the goal.
    pub id: String,
    /// Title.
    pub title: String,
    /// What the learner can do after it; may be empty.
    pub about: String,
    /// Minutes.
    pub minutes: u32,
    /// Earlier steps it builds on.
    pub requires: Vec<String>,
}

/// A route as the model drafts it and the learner saves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalDraft {
    /// Name.
    pub name: String,
    /// What it is about; may be empty.
    pub about: String,
    /// Subject.
    pub subject: Subject,
    /// Steps in order.
    pub steps: Vec<StepDraft>,
}

impl GoalDraft {
    /// Checks the bounds, the identifiers and the order. A step requires only steps before
    /// it, so a route has no circle.
    pub fn check(&self) -> Result<(), PlaceError> {
        check_goal_name(&self.name)?;
        check_about(&self.about)?;
        check_steps(&self.steps)
    }
}

/// Checks the name of a goal.
pub fn check_goal_name(s: &str) -> Result<(), PlaceError> {
    check_line("goal.name", s, MAX_GOAL_NAME_CHARS)
}

/// Checks what a goal is about.
pub fn check_about(s: &str) -> Result<(), PlaceError> {
    check_optional_line("goal.about", s, MAX_ABOUT_CHARS)
}

/// See [`GoalDraft::check`].
pub fn check_steps(steps: &[StepDraft]) -> Result<(), PlaceError> {
    if steps.is_empty() {
        return Err(fault("goal.steps", "must not be empty"));
    }
    if steps.len() > MAX_GOAL_STEPS {
        return Err(fault("goal.steps", "are more than 12"));
    }
    let mut before: BTreeSet<&str> = BTreeSet::new();
    for s in steps {
        check_id(&s.id).map_err(|_| {
            fault(
                "goal.steps.id",
                "must be 1-64 characters of A-Z a-z 0-9 . _ -",
            )
        })?;
        check_line("goal.steps.title", &s.title, MAX_STEP_TITLE_CHARS)?;
        check_optional_line("goal.steps.about", &s.about, MAX_ABOUT_CHARS)?;
        if !STEP_MINUTES.contains(&s.minutes) {
            return Err(fault("goal.steps.minutes", "must be 5 to 240"));
        }
        let mut named = BTreeSet::new();
        for r in &s.requires {
            if !before.contains(r.as_str()) {
                return Err(fault("goal.steps.requires", "must name earlier steps"));
            }
            if !named.insert(r) {
                return Err(fault("goal.steps.requires", "repeat"));
            }
        }
        if !before.insert(&s.id) {
            return Err(fault("goal.steps.id", "repeat"));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the route

/// What a step stands at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    /// Known, or every skill of its topic holds.
    Settled,
    /// A skill of its topic is due.
    Review,
    /// Its topic is open and not settled.
    Learning,
    /// The one to do next.
    Next,
    /// Not begun.
    Planned,
}

/// Why the next step was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NextReason {
    /// Its last answers were wrong.
    Gap,
    /// What was begun builds on it.
    Prerequisite,
    /// The first one free in order.
    Order,
}

/// A skill of the topic opened for a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepSkill {
    /// Its firmness ([`crate::firm`]).
    pub firm: u8,
    /// Whether it is due by the rule of the queue.
    pub due: bool,
    /// Whether the review of the task can be opened now: a miss of today waits for tomorrow.
    pub redo: bool,
}

/// What the state of a step is computed from.
#[derive(Debug, Clone, Default)]
pub struct StepFacts<'a> {
    /// Identifier.
    pub id: &'a str,
    /// Steps it builds on.
    pub requires: Vec<&'a str>,
    /// The learner said they know it.
    pub known: bool,
    /// The topic opened for it is there.
    pub opened: bool,
    /// The skills answered in that topic.
    pub skills: Vec<StepSkill>,
    /// Skills of that topic were taken out of the review.
    pub emptied: bool,
}

impl StepFacts<'_> {
    /// Whether what builds on this step may begin. A due review does not take it back.
    fn settled(&self) -> bool {
        let hold = !self.skills.is_empty() && self.skills.iter().all(|s| s.firm >= HOLDS);
        // Nothing is left to ask: the learner's own word that this topic needs no review.
        let empty = self.skills.is_empty() && self.emptied;
        self.known || (self.opened && (hold || empty))
    }

    /// Whether it is done for now: every skill of it was answered, none due, and none wrong
    /// last with something to do about it. It frees what builds on it before its skills hold, so a learner can go
    /// on the same day; a due review or a wrong answer takes that back.
    fn passed(&self) -> bool {
        let fine = |s: &StepSkill| (s.firm > SLIPS || (s.firm == SLIPS && !s.redo)) && !s.due;
        self.opened && !self.skills.is_empty() && self.skills.iter().all(fine)
    }
}

/// The states of the steps in order, and why the next one was chosen (`None` when every
/// step is settled or passed for now). At most one step is [`StepState::Next`], and only a
/// free one: neither settled nor passed, with every prerequisite settled or passed.
///
/// 1. the first free step that has a skill whose last answer was wrong and can be redone;
/// 2. else the first free step that an opened unsettled step builds on;
/// 3. else the first free step.
///
/// Passing for now (answered, no last answer wrong, nothing due) decides only the choice:
/// such a step stays [`StepState::Learning`]. A step requires only earlier ones, so while
/// one is neither settled nor passed, one of them is free.
pub fn route(steps: &[StepFacts<'_>]) -> (Vec<StepState>, Option<NextReason>) {
    let settled: BTreeSet<&str> = steps.iter().filter(|s| s.settled()).map(|s| s.id).collect();
    let done: BTreeSet<&str> = steps
        .iter()
        .filter(|s| s.settled() || s.passed())
        .map(|s| s.id)
        .collect();
    let free =
        |s: &StepFacts<'_>| !done.contains(s.id) && s.requires.iter().all(|r| done.contains(r));
    // Everything the opened, unsettled steps build on. From the last step back each step is
    // seen after all that require it.
    let mut wanted: BTreeSet<&str> = BTreeSet::new();
    for s in steps.iter().rev() {
        if !settled.contains(s.id) && (s.opened || wanted.contains(s.id)) {
            wanted.extend(s.requires.iter().copied());
        }
    }
    let slipped =
        |s: &StepFacts<'_>| s.opened && s.skills.iter().any(|k| k.firm == SLIPS && k.redo);
    let next = steps
        .iter()
        .position(|s| free(s) && slipped(s))
        .map(|i| (i, NextReason::Gap))
        .or_else(|| {
            let p = steps.iter().position(|s| free(s) && wanted.contains(s.id));
            p.map(|i| (i, NextReason::Prerequisite))
        })
        .or_else(|| {
            let p = steps.iter().position(free);
            p.map(|i| (i, NextReason::Order))
        });
    let states = steps
        .iter()
        .enumerate()
        .map(|(i, s)| match next {
            _ if s.known => StepState::Settled,
            Some((n, _)) if n == i => StepState::Next,
            _ if s.opened && s.skills.iter().any(|k| k.due) => StepState::Review,
            _ if s.settled() => StepState::Settled,
            _ if s.opened => StepState::Learning,
            _ => StepState::Planned,
        })
        .collect();
    (states, next.map(|(_, r)| r))
}
