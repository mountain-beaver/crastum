//! Study plans: time budgets with a reserve, prerequisite ordering, proposals with a
//! diff, explicit application against a base revision, placement and undo.
//!
//! A plan never changes implicitly. Every change is a [`Proposal`] computed against the
//! active revision; [`PlanBook::apply`] commits it only if that revision is still active
//! (otherwise both choices are preserved and the caller shows a conflict). Revisions are
//! immutable; undo moves the active pointer back to the parent revision. Plans never
//! touch attempts.

use crate::model::NodeId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

/// Share of the weekly time kept free, in percent (reference PRODUCT.md: about 15%).
pub const RESERVE_PERCENT: u32 = 15;
/// Most nodes in one plan.
pub const MAX_NODES: usize = 200;

/// Revision number of a plan. The first applied plan is revision 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlanRev(pub u32);

/// What the learner can spend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudyConstraints {
    /// Study days per week, 1 to 7.
    pub days_per_week: u8,
    /// Minutes per study day, 5 to 240.
    pub minutes_per_session: u16,
    /// Length of the plan in weeks, 1 to 12.
    pub weeks: u8,
}

/// Minutes available, with the reserve taken out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    /// `days × minutes × weeks`.
    pub total_minutes: u32,
    /// Kept free over the whole plan.
    pub reserve_minutes: u32,
    /// Available for study over the whole plan.
    pub study_minutes: u32,
    /// Available for study each week: `⌊weekly × (100 − reserve%) / 100⌋`.
    pub weekly_study_minutes: u32,
    /// Study blocks of one week, one per day; the last block takes the remainder.
    pub blocks: Vec<u32>,
}

/// A unit of study with its prerequisites and time estimate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanNode {
    /// Identifier, unique in the plan.
    pub id: NodeId,
    /// Display title.
    pub title: String,
    /// Nodes that must come first.
    pub requires: Vec<NodeId>,
    /// Estimated minutes, at least 1.
    pub minutes: u32,
}

/// The content of one plan revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanContent {
    /// Learning goal.
    pub goal: String,
    /// Time constraints.
    pub constraints: StudyConstraints,
    /// Nodes in study order (prerequisites first, then placed nodes at the end).
    pub nodes: Vec<PlanNode>,
    /// Nodes passed in a placement check. They stay in the plan, after the others.
    pub placed: Vec<NodeId>,
}

/// One change between two node orders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    /// A node that was not in the active plan.
    Added {
        /// The node.
        node: NodeId,
        /// Its new position.
        to: usize,
    },
    /// A node that the proposal drops.
    Removed {
        /// The node.
        node: NodeId,
        /// Its old position.
        from: usize,
    },
    /// A node at another position.
    Moved {
        /// The node.
        node: NodeId,
        /// Old position.
        from: usize,
        /// New position.
        to: usize,
    },
}

/// Nodes assigned to weeks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    /// Node identifiers per week, in order.
    pub weeks: Vec<Vec<NodeId>>,
    /// Nodes that did not fit into the plan's weeks.
    pub unscheduled: Vec<NodeId>,
    /// Minutes the material needs beyond the study time. 0 when it fits.
    pub gap_minutes: u32,
}

/// A proposed revision, computed against the revision that was active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    /// The active revision the proposal was computed from (`None` for the first plan).
    pub base: Option<PlanRev>,
    /// The proposed content.
    pub content: PlanContent,
    /// Time budget.
    pub budget: Budget,
    /// Weekly schedule and any gap.
    pub schedule: Schedule,
    /// Order changes against the base.
    pub diff: Vec<Change>,
}

/// An immutable plan revision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanRevision {
    /// Revision number.
    pub rev: PlanRev,
    /// The revision that was active when this one was applied.
    pub parent: Option<PlanRev>,
    /// Content.
    pub content: PlanContent,
}

/// Why a plan operation was refused. Nothing changes when an error is returned.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum PlanError {
    /// A constraint is outside its range.
    #[error("{field} is out of range")]
    Constraint {
        /// The field.
        field: &'static str,
    },
    /// The goal text is empty.
    #[error("the goal is empty")]
    EmptyGoal,
    /// No nodes, or more than [`MAX_NODES`].
    #[error("a plan needs 1 to {MAX_NODES} nodes, got {count}")]
    NodeCount {
        /// Number of nodes.
        count: usize,
    },
    /// Two nodes share an identifier.
    #[error("duplicate node {node}")]
    DuplicateNode {
        /// The node.
        node: NodeId,
    },
    /// A prerequisite names no node in the plan.
    #[error("node {node} requires unknown node {missing}")]
    UnknownPrerequisite {
        /// The node.
        node: NodeId,
        /// The missing prerequisite.
        missing: NodeId,
    },
    /// A node has a zero time estimate.
    #[error("node {node} needs at least one minute")]
    ZeroMinutes {
        /// The node.
        node: NodeId,
    },
    /// Prerequisites form a cycle among these nodes.
    #[error("prerequisites form a cycle")]
    Cycle {
        /// Nodes that could not be ordered.
        nodes: Vec<NodeId>,
    },
    /// A node comes before one of its prerequisites that is not placed.
    #[error("node {node} comes before one of its prerequisites")]
    OrderViolation {
        /// The node.
        node: NodeId,
    },
    /// The operation needs an active plan.
    #[error("there is no active plan")]
    NoActivePlan,
    /// A placement names a node that is not in the active plan.
    #[error("node {node} is not in the active plan")]
    UnknownNode {
        /// The node.
        node: NodeId,
    },
    /// The proposal was computed against another revision than the active one.
    #[error("the plan changed since this proposal was made")]
    Conflict {
        /// The proposal's base.
        base: Option<PlanRev>,
        /// The active revision now.
        active: Option<PlanRev>,
    },
    /// The proposal would drop nodes the learner has completed.
    #[error("the proposal removes completed work")]
    RemovesCompleted {
        /// The completed nodes it drops.
        nodes: Vec<NodeId>,
    },
    /// There is no earlier revision to return to.
    #[error("nothing to undo")]
    NothingToUndo,
    /// A restored snapshot breaks an invariant.
    #[error("invalid plan snapshot: {detail}")]
    InvalidSnapshot {
        /// Which invariant failed.
        detail: &'static str,
    },
}

/// Computes the time budget. Worked example (reference HARNESS.md): 4 days × 30 min for
/// 4 weeks is 480 min, 72 min reserve, 102 min of study per week in blocks 25, 25, 25, 27.
pub fn budget(c: &StudyConstraints) -> Result<Budget, PlanError> {
    if !(1..=7).contains(&c.days_per_week) {
        return Err(PlanError::Constraint {
            field: "days_per_week",
        });
    }
    if !(5..=240).contains(&c.minutes_per_session) {
        return Err(PlanError::Constraint {
            field: "minutes_per_session",
        });
    }
    if !(1..=12).contains(&c.weeks) {
        return Err(PlanError::Constraint { field: "weeks" });
    }
    let days = u32::from(c.days_per_week);
    let weekly = days * u32::from(c.minutes_per_session);
    let weekly_study = weekly * (100 - RESERVE_PERCENT) / 100;
    let base = weekly_study / days;
    let mut blocks = vec![base; days as usize];
    if let Some(last) = blocks.last_mut() {
        *last += weekly_study - base * days;
    }
    let weeks = u32::from(c.weeks);
    Ok(Budget {
        total_minutes: weekly * weeks,
        reserve_minutes: (weekly - weekly_study) * weeks,
        study_minutes: weekly_study * weeks,
        weekly_study_minutes: weekly_study,
        blocks,
    })
}

/// Orders nodes so every prerequisite comes first. Among nodes that are ready, the input
/// order wins, so an already valid order is kept unchanged.
pub fn order_nodes(nodes: Vec<PlanNode>) -> Result<Vec<PlanNode>, PlanError> {
    if nodes.is_empty() || nodes.len() > MAX_NODES {
        return Err(PlanError::NodeCount { count: nodes.len() });
    }
    let mut ids = BTreeSet::new();
    for n in &nodes {
        if !ids.insert(n.id.clone()) {
            return Err(PlanError::DuplicateNode { node: n.id.clone() });
        }
        if n.minutes == 0 {
            return Err(PlanError::ZeroMinutes { node: n.id.clone() });
        }
    }
    for n in &nodes {
        if let Some(missing) = n.requires.iter().find(|r| !ids.contains(*r)) {
            return Err(PlanError::UnknownPrerequisite {
                node: n.id.clone(),
                missing: missing.clone(),
            });
        }
    }
    let mut placed: BTreeSet<NodeId> = BTreeSet::new();
    let mut rest = nodes;
    let mut out = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let Some(i) = rest
            .iter()
            .position(|n| n.requires.iter().all(|r| placed.contains(r)))
        else {
            return Err(PlanError::Cycle {
                nodes: rest.into_iter().map(|n| n.id).collect(),
            });
        };
        let n = rest.remove(i);
        placed.insert(n.id.clone());
        out.push(n);
    }
    Ok(out)
}

/// Assigns nodes to weeks in order, up to the weekly study time. A node longer than a
/// week gets a week of its own.
pub fn schedule(content: &PlanContent, budget: &Budget) -> Schedule {
    let weeks = usize::from(content.constraints.weeks);
    let mut out = vec![Vec::new(); weeks];
    let mut unscheduled = Vec::new();
    let (mut week, mut used) = (0usize, 0u32);
    for n in &content.nodes {
        if used > 0 && used.saturating_add(n.minutes) > budget.weekly_study_minutes {
            week += 1;
            used = 0;
        }
        match out.get_mut(week) {
            Some(w) => {
                w.push(n.id.clone());
                used = used.saturating_add(n.minutes);
            }
            None => unscheduled.push(n.id.clone()),
        }
    }
    let needed: u32 = content
        .nodes
        .iter()
        .fold(0u32, |s, n| s.saturating_add(n.minutes));
    Schedule {
        weeks: out,
        unscheduled,
        gap_minutes: needed.saturating_sub(budget.study_minutes),
    }
}

/// Changes from the `before` order to the `after` order, in `after` order, then removals.
pub fn diff(before: &[NodeId], after: &[NodeId]) -> Vec<Change> {
    let pos = |list: &[NodeId], id: &NodeId| list.iter().position(|x| x == id);
    let mut out = Vec::new();
    for (to, id) in after.iter().enumerate() {
        match pos(before, id) {
            None => out.push(Change::Added {
                node: id.clone(),
                to,
            }),
            Some(from) if from != to => out.push(Change::Moved {
                node: id.clone(),
                from,
                to,
            }),
            Some(_) => {}
        }
    }
    for (from, id) in before.iter().enumerate() {
        if pos(after, id).is_none() {
            out.push(Change::Removed {
                node: id.clone(),
                from,
            });
        }
    }
    out
}

/// Checks every plan invariant: non-empty goal, constraints in range, unique nodes with
/// known, acyclic prerequisites and positive minutes, `placed` a duplicate-free subset of
/// the nodes, and every node that is not placed after all of its unplaced prerequisites.
pub fn validate_content(c: &PlanContent) -> Result<(), PlanError> {
    if c.goal.trim().is_empty() {
        return Err(PlanError::EmptyGoal);
    }
    budget(&c.constraints)?;
    order_nodes(c.nodes.clone())?;
    let mut placed: BTreeSet<&NodeId> = BTreeSet::new();
    if let Some(node) = c.placed.iter().find(|p| !placed.insert(*p)) {
        return Err(PlanError::DuplicateNode { node: node.clone() });
    }
    if let Some(node) = c
        .placed
        .iter()
        .find(|p| !c.nodes.iter().any(|n| &n.id == *p))
    {
        return Err(PlanError::UnknownNode { node: node.clone() });
    }
    let mut seen: BTreeSet<&NodeId> = BTreeSet::new();
    for n in &c.nodes {
        if !placed.contains(&n.id)
            && n.requires
                .iter()
                .any(|r| !placed.contains(r) && !seen.contains(r))
        {
            return Err(PlanError::OrderViolation { node: n.id.clone() });
        }
        seen.insert(&n.id);
    }
    Ok(())
}

impl PlanContent {
    /// Node identifiers in study order.
    pub fn order(&self) -> Vec<NodeId> {
        self.nodes.iter().map(|n| n.id.clone()).collect()
    }

    /// The next node after `current` (wrapping around) that is not in `done`. When
    /// `current` is not in the plan, the first node not done. `None` when all are done.
    pub fn next_after(&self, current: &NodeId, done: &BTreeSet<NodeId>) -> Option<&NodeId> {
        let n = self.nodes.len();
        let start = self
            .nodes
            .iter()
            .position(|x| &x.id == current)
            .map_or(0, |p| p + 1);
        (0..n)
            .map(|i| &self.nodes[(start + i) % n].id)
            .find(|id| !done.contains(*id))
    }
}

/// All plan revisions and which one is active.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "BookData", into = "BookData")]
pub struct PlanBook {
    data: BookData,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BookData {
    revisions: Vec<PlanRevision>,
    active: Option<PlanRev>,
}

impl From<PlanBook> for BookData {
    fn from(b: PlanBook) -> BookData {
        b.data
    }
}

impl TryFrom<BookData> for PlanBook {
    type Error = PlanError;
    fn try_from(d: BookData) -> Result<PlanBook, PlanError> {
        let bad = |reason| Err(PlanError::InvalidSnapshot { detail: reason });
        for (i, r) in d.revisions.iter().enumerate() {
            if r.rev.0 as usize != i + 1 {
                return bad("revisions are not numbered 1, 2, 3, ...");
            }
            if r.parent.is_some_and(|p| p.0 == 0 || p >= r.rev) {
                return bad("a parent is not older than its revision");
            }
            if validate_content(&r.content).is_err() {
                return bad("a revision breaks a plan invariant");
            }
        }
        if d.active
            .is_some_and(|a| a.0 == 0 || a.0 as usize > d.revisions.len())
        {
            return bad("active revision does not exist");
        }
        if d.active.is_none() && !d.revisions.is_empty() {
            // Undo past the first revision is not possible, so a non-empty book has one.
            return bad("revisions without an active one");
        }
        Ok(PlanBook { data: d })
    }
}

impl PlanBook {
    /// An empty book: no plan yet.
    pub fn new() -> PlanBook {
        PlanBook::default()
    }

    /// The active revision.
    pub fn active(&self) -> Option<&PlanRevision> {
        let rev = self.data.active?;
        self.revision(rev)
    }

    /// A revision by number.
    pub fn revision(&self, rev: PlanRev) -> Option<&PlanRevision> {
        self.data.revisions.get((rev.0 as usize).checked_sub(1)?)
    }

    /// All revisions, oldest first.
    pub fn revisions(&self) -> &[PlanRevision] {
        &self.data.revisions
    }

    fn propose_content(&self, content: PlanContent) -> Result<Proposal, PlanError> {
        // Never hand out a preview that `apply` would refuse.
        validate_content(&content)?;
        let budget = budget(&content.constraints)?;
        let schedule = schedule(&content, &budget);
        let before = self.active().map(|r| r.content.order()).unwrap_or_default();
        Ok(Proposal {
            base: self.data.active,
            diff: diff(&before, &content.order()),
            content,
            budget,
            schedule,
        })
    }

    /// Proposes a new plan. Nodes are put in prerequisite order; any earlier placement is
    /// reset (history and attempts are kept).
    pub fn propose(
        &self,
        goal: &str,
        constraints: StudyConstraints,
        nodes: Vec<PlanNode>,
    ) -> Result<Proposal, PlanError> {
        if goal.trim().is_empty() {
            return Err(PlanError::EmptyGoal);
        }
        budget(&constraints)?;
        let nodes = order_nodes(nodes)?;
        self.propose_content(PlanContent {
            goal: goal.to_owned(),
            constraints,
            nodes,
            placed: Vec::new(),
        })
    }

    /// Proposes a placement: nodes passed in a placement check move to the end, in their
    /// current order. Skipped nodes are not passed: they stay where they are (unknown).
    pub fn propose_placement(&self, passed: &[NodeId]) -> Result<Proposal, PlanError> {
        let active = self.active().ok_or(PlanError::NoActivePlan)?;
        let content = &active.content;
        if let Some(node) = passed
            .iter()
            .find(|p| !content.nodes.iter().any(|n| &n.id == *p))
        {
            return Err(PlanError::UnknownNode { node: node.clone() });
        }
        let passed: BTreeSet<&NodeId> = passed.iter().collect();
        // Start from prerequisite order: an earlier placement may have moved a
        // prerequisite to the end, and this placement replaces it.
        let (rest, done): (Vec<PlanNode>, Vec<PlanNode>) = order_nodes(content.nodes.clone())?
            .into_iter()
            .partition(|n| !passed.contains(&n.id));
        let placed = done.iter().map(|n| n.id.clone()).collect();
        self.propose_content(PlanContent {
            goal: content.goal.clone(),
            constraints: content.constraints,
            nodes: rest.into_iter().chain(done).collect(),
            placed,
        })
    }

    /// Commits a proposal if its base is still the active revision and it drops none of
    /// the `completed` nodes. Returns the new revision.
    pub fn apply(
        &mut self,
        proposal: Proposal,
        completed: &BTreeSet<NodeId>,
    ) -> Result<PlanRev, PlanError> {
        if proposal.base != self.data.active {
            return Err(PlanError::Conflict {
                base: proposal.base,
                active: self.data.active,
            });
        }
        // A proposal is plain data: re-check it rather than trust where it came from.
        validate_content(&proposal.content)?;
        let dropped: Vec<NodeId> = self
            .active()
            .map(|r| r.content.order())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| {
                completed.contains(id) && !proposal.content.nodes.iter().any(|n| &n.id == id)
            })
            .collect();
        if !dropped.is_empty() {
            return Err(PlanError::RemovesCompleted { nodes: dropped });
        }
        let rev = PlanRev(self.data.revisions.len() as u32 + 1);
        self.data.revisions.push(PlanRevision {
            rev,
            parent: self.data.active,
            content: proposal.content,
        });
        self.data.active = Some(rev);
        Ok(rev)
    }

    /// Returns to the parent of the active revision. Revisions are kept, so a later
    /// proposal starts from the restored one.
    pub fn undo(&mut self) -> Result<PlanRev, PlanError> {
        let parent = self
            .active()
            .and_then(|r| r.parent)
            .ok_or(PlanError::NothingToUndo)?;
        self.data.active = Some(parent);
        Ok(parent)
    }
}
