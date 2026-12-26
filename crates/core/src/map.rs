//! Graph views: the knowledge map of a pack coloured by evidence (D-63) and the plan's
//! prerequisite graph with node states.
//!
//! Both are pure functions of their inputs and give a stable layout hint: `layer` is the
//! longest prerequisite chain below a node (roots are layer 0), `order` the position
//! within the layer (pack or plan order). The same input always gives the same output,
//! so a view can animate between two maps without jumping.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{NodeId, PackId, Revision, TaskId, UtcMillis};
use crate::pack::Pack;
use crate::plan::PlanContent;
use crate::review::Grade;
use crate::withdrawn::Withdrawn;
use serde::{Deserialize, Serialize};

/// One piece of evidence about a task, for [`knowledge_map`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskEvidence {
    /// Task.
    pub task: TaskId,
    /// The honest category of the answer.
    pub grade: Grade,
    /// When.
    pub at: UtcMillis,
    /// The task was solved without help, but only after a wrong pick from a finite set
    /// of answers ([`crate::session::Evidence::Eliminated`]): `grade` is
    /// [`Grade::NotYet`], and the correction is still worth showing.
    #[serde(default)]
    pub corrected: bool,
}

/// The colour of a node: the strongest evidence on the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapCategory {
    /// No answer yet. Unknown stays unknown.
    Unknown,
    /// Answered, never solved.
    NotYet,
    /// Solved only with help.
    Assisted,
    /// Solved without help after retries.
    AfterRetries,
    /// Solved on the first try without help (by picking only: `weak`).
    FirstTry,
    /// Solved without help in a delayed transfer.
    DelayedTransfer,
}

impl MapCategory {
    fn of(g: Grade) -> MapCategory {
        match g {
            Grade::NotYet => MapCategory::NotYet,
            Grade::Assisted => MapCategory::Assisted,
            Grade::AfterRetries => MapCategory::AfterRetries,
            Grade::WeakFirstTry | Grade::FirstTry => MapCategory::FirstTry,
            Grade::DelayedTransfer => MapCategory::DelayedTransfer,
        }
    }
}

/// A task in the knowledge map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapNode {
    /// Task.
    pub id: TaskId,
    /// Title.
    pub title: String,
    /// Strongest evidence.
    pub category: MapCategory,
    /// The best success was a first try by picking: weak evidence.
    pub weak: bool,
    /// Nothing better than [`MapCategory::NotYet`], but the learner did reach the right
    /// answer after a wrong pick: "solved after more than one try", not "never solved".
    #[serde(default)]
    pub corrected: bool,
    /// A goal of the pack.
    pub goal: bool,
    /// Every prerequisite has an independent success (or there are none).
    pub ready: bool,
    /// Pieces of evidence on the task.
    pub evidence: u32,
    /// The latest piece of evidence.
    pub last_utc: Option<UtcMillis>,
    /// Layout: the longest prerequisite chain below this node.
    pub layer: u32,
    /// Layout: position within the layer, in pack order.
    pub order: u32,
}

/// A prerequisite link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapLink {
    /// The prerequisite.
    pub from: TaskId,
    /// The task that requires it.
    pub to: TaskId,
    /// The prerequisite has an independent success.
    pub met: bool,
}

/// The knowledge map of one pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeMap {
    /// Pack.
    pub pack: PackId,
    /// Revision.
    pub rev: Revision,
    /// Title.
    pub title: String,
    /// Nodes in pack order.
    pub nodes: Vec<MapNode>,
    /// Links in pack order of `to`, then of `from`.
    pub links: Vec<MapLink>,
    /// Number of layers.
    pub layers: u32,
    /// Nodes per category, in [`MapCategory`] order (`unknown` first).
    pub counts: BTreeMap<MapCategory, u32>,
}

/// Longest-chain layers of a DAG given as `requires[i]` (indices). A cycle (refused by
/// the validators, never expected) gets no deeper than the node count.
fn layers(requires: &[Vec<usize>]) -> Vec<u32> {
    let n = requires.len();
    let mut layer = vec![0u32; n];
    // At most n rounds of relaxation for a DAG of n nodes.
    for _ in 0..n {
        let mut changed = false;
        for i in 0..n {
            let want = requires[i]
                .iter()
                .filter(|&&j| j < n)
                .map(|&j| layer[j] + 1)
                .max()
                .unwrap_or(0);
            if want > layer[i] && want <= n as u32 {
                layer[i] = want;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    layer
}

/// Positions within each layer, in input order.
fn orders(layer: &[u32]) -> Vec<u32> {
    let mut next: BTreeMap<u32, u32> = BTreeMap::new();
    layer
        .iter()
        .map(|l| {
            let o = next.entry(*l).or_insert(0);
            let v = *o;
            *o += 1;
            v
        })
        .collect()
}

/// The knowledge map of `pack` from the evidence on its tasks (evidence for tasks the
/// pack does not have is ignored). Works the same for built-in and generated packs.
pub fn knowledge_map(pack: &Pack, evidence: &[TaskEvidence]) -> KnowledgeMap {
    knowledge_map_without(pack, evidence, &Withdrawn::default())
}

/// [`knowledge_map`] without the withdrawn tasks: they are no node, and nothing waits for
/// them.
pub fn knowledge_map_without(
    pack: &Pack,
    evidence: &[TaskEvidence],
    gone: &Withdrawn,
) -> KnowledgeMap {
    // Reserve tasks are never listed.
    let live = |t: &&crate::pack::Task| !gone.holds(pack.id(), &t.id);
    let listed: Vec<&crate::pack::Task> = pack.listed().filter(live).collect();
    let tasks = listed.as_slice();
    let index: BTreeMap<&TaskId, usize> =
        tasks.iter().enumerate().map(|(i, t)| (&t.id, i)).collect();
    let requires: Vec<Vec<usize>> = tasks
        .iter()
        .map(|t| {
            t.requires
                .iter()
                .filter_map(|r| index.get(r).copied())
                .collect()
        })
        .collect();
    let layer = layers(&requires);
    let order = orders(&layer);
    let goals: BTreeSet<&TaskId> = pack.goals().iter().collect();
    let mut best: Vec<Option<Grade>> = vec![None; tasks.len()];
    let mut strong_success = vec![false; tasks.len()];
    let mut corrected = vec![false; tasks.len()];
    let mut count = vec![0u32; tasks.len()];
    let mut last: Vec<Option<UtcMillis>> = vec![None; tasks.len()];
    for e in evidence {
        let Some(&i) = index.get(&e.task) else {
            continue;
        };
        count[i] += 1;
        last[i] = Some(last[i].map_or(e.at, |l| l.max(e.at)));
        strong_success[i] |= e.grade.is_independent_success();
        corrected[i] |= e.corrected;
        // By grade, weakest first: a first try by picking ranks below a produced answer
        // that needed retries, which is an independent success.
        if best[i].is_none_or(|b| e.grade > b) {
            best[i] = Some(e.grade);
        }
    }
    let mut counts: BTreeMap<MapCategory, u32> = [
        MapCategory::Unknown,
        MapCategory::NotYet,
        MapCategory::Assisted,
        MapCategory::AfterRetries,
        MapCategory::FirstTry,
        MapCategory::DelayedTransfer,
    ]
    .into_iter()
    .map(|c| (c, 0))
    .collect();
    let nodes: Vec<MapNode> = tasks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let category = best[i].map_or(MapCategory::Unknown, MapCategory::of);
            *counts.entry(category).or_insert(0) += 1;
            MapNode {
                id: t.id.clone(),
                title: t.title.clone(),
                category,
                weak: best[i] == Some(Grade::WeakFirstTry),
                corrected: best[i] == Some(Grade::NotYet) && corrected[i],
                goal: goals.contains(&t.id),
                ready: requires[i].iter().all(|&j| strong_success[j]),
                evidence: count[i],
                last_utc: last[i],
                layer: layer[i],
                order: order[i],
            }
        })
        .collect();
    let links = tasks
        .iter()
        .enumerate()
        .flat_map(|(i, t)| {
            let strong = &strong_success;
            requires[i].iter().map(move |&j| MapLink {
                from: tasks[j].id.clone(),
                to: t.id.clone(),
                met: strong[j],
            })
        })
        .collect();
    KnowledgeMap {
        pack: pack.id().clone(),
        rev: pack.rev(),
        title: pack.title().to_owned(),
        layers: layer.iter().max().map_or(0, |m| m + 1),
        nodes,
        links,
        counts,
    }
}

/// The state of a plan node in the graph view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeState {
    /// Completed, or passed in a placement check.
    Done,
    /// The first node in plan order whose prerequisites are all done.
    Current,
    /// Another node whose prerequisites are all done.
    Next,
    /// A prerequisite is not done yet.
    Locked,
}

/// A plan node in the graph view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanGraphNode {
    /// Node.
    pub id: NodeId,
    /// Title.
    pub title: String,
    /// Estimated minutes.
    pub minutes: u32,
    /// State.
    pub state: NodeState,
    /// Passed in a placement check (also `done`).
    pub placed: bool,
    /// Layout: the longest prerequisite chain below this node.
    pub layer: u32,
    /// Layout: position within the layer, in plan order.
    pub order: u32,
    /// Position in the plan's study order.
    pub position: u32,
}

/// A prerequisite link of the plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanGraphLink {
    /// The prerequisite.
    pub from: NodeId,
    /// The node that requires it.
    pub to: NodeId,
    /// The prerequisite is done.
    pub met: bool,
}

/// The plan's prerequisite graph with states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanGraph {
    /// Goal.
    pub goal: String,
    /// Nodes in plan order.
    pub nodes: Vec<PlanGraphNode>,
    /// Links.
    pub links: Vec<PlanGraphLink>,
    /// Number of layers.
    pub layers: u32,
    /// The current node, if any is left.
    pub current: Option<NodeId>,
}

/// States of the plan's nodes: `done` for completed nodes (`done`, unknown identifiers
/// ignored) and nodes placed by a placement check; `current` for the first node in plan
/// order whose prerequisites are all done; `next` for the other nodes whose
/// prerequisites are all done; `locked` for the rest.
pub fn plan_graph(content: &PlanContent, done: &BTreeSet<NodeId>) -> PlanGraph {
    let nodes = &content.nodes;
    let index: BTreeMap<&NodeId, usize> =
        nodes.iter().enumerate().map(|(i, n)| (&n.id, i)).collect();
    let requires: Vec<Vec<usize>> = nodes
        .iter()
        .map(|n| {
            n.requires
                .iter()
                .filter_map(|r| index.get(r).copied())
                .collect()
        })
        .collect();
    let layer = layers(&requires);
    let order = orders(&layer);
    let placed: BTreeSet<&NodeId> = content.placed.iter().collect();
    let is_done: Vec<bool> = nodes
        .iter()
        .map(|n| done.contains(&n.id) || placed.contains(&n.id))
        .collect();
    let mut current = None;
    let states: Vec<NodeState> = (0..nodes.len())
        .map(|i| {
            if is_done[i] {
                NodeState::Done
            } else if requires[i].iter().all(|&j| is_done[j]) {
                if current.is_none() {
                    current = Some(i);
                    NodeState::Current
                } else {
                    NodeState::Next
                }
            } else {
                NodeState::Locked
            }
        })
        .collect();
    PlanGraph {
        goal: content.goal.clone(),
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, n)| PlanGraphNode {
                id: n.id.clone(),
                title: n.title.clone(),
                minutes: n.minutes,
                state: states[i],
                placed: placed.contains(&n.id),
                layer: layer[i],
                order: order[i],
                position: i as u32,
            })
            .collect(),
        links: nodes
            .iter()
            .enumerate()
            .flat_map(|(i, n)| {
                let d = &is_done;
                requires[i].iter().map(move |&j| PlanGraphLink {
                    from: nodes[j].id.clone(),
                    to: n.id.clone(),
                    met: d[j],
                })
            })
            .collect(),
        layers: layer.iter().max().map_or(0, |m| m + 1),
        current: current.map(|i| nodes[i].id.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_follow_the_longest_chain() {
        // 0 <- 1 <- 3, 0 <- 2, 2 <- 3
        let l = layers(&[vec![], vec![0], vec![0], vec![1, 2]]);
        assert_eq!(l, vec![0, 1, 1, 2]);
        assert_eq!(orders(&l), vec![0, 0, 1, 0]);
        // A cycle never loops forever.
        let c = layers(&[vec![1], vec![0]]);
        assert!(c.iter().all(|&x| x <= 2));
    }
}
