//! The immutable context snapshot of one request (HARNESS.md step 2, "select").
//!
//! [`SkillContext`] has two parts. [`ContextData`] is what a model may see: it is the
//! payload of a consent preview, sent byte for byte after approval. [`Hidden`] holds what
//! the core uses to check an answer (answer keys, verified steps) and never leaves the
//! device. Every field is optional; the host fills only what the skill needs, so the
//! payload stays the smallest permitted context. Notes, thread history and identifiers
//! that are not listed here are never part of a request.

use atlas_core::plan::StudyConstraints;
use atlas_core::scene::solid::SolidParams;
use serde::{Deserialize, Serialize};

/// What a model may see, and what the local tutor reads.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextData {
    /// The learner's current question or request, as typed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub question: String,
    /// Target locale (BCP 47, for example `en` or `de`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub locale: String,
    /// Identifiers the output may cite in `references`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    /// The current scene, when the task has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<SceneRef>,
    /// The current solid, in the solids lab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solid: Option<SolidParams>,
    /// Prerequisites of the goal (placement).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prerequisites: Vec<String>,
    /// Graded attempts the conclusions may cite (placement).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attempts: Vec<AttemptRef>,
    /// The learner's written steps (error analysis). Their verification stays hidden.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// Position on the help ladder of the task, as the core reports it: the number of
    /// the level that is next (0 attention, 1 principle, 2 example, 3 solution), 4 when
    /// nothing is left. A level the task does not have counts as passed, so this is not
    /// a count of hints.
    #[serde(default)]
    pub hints_shown: u8,
    /// The learner has made an attempt on this task.
    #[serde(default)]
    pub attempted: bool,
    /// The learner confirmed that they want the full solution. Set by the host only
    /// from the core's one-time confirmation, never from the learner's words.
    #[serde(default)]
    pub solution_requested: bool,
    /// The learner's explanation (teach it back).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub learner_text: String,
    /// Rubric criteria IDs (teach it back).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub criteria: Vec<String>,
    /// Learning goal (planning).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub goal: String,
    /// Time constraints (planning).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraints: Option<StudyConstraints>,
    /// Current plan nodes (planning, plan adjustment).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plan_nodes: Vec<PlanNodeRef>,
    /// Current plan revision (plan adjustment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_rev: Option<u32>,
    /// Exercise templates the engine offers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<TemplateRef>,
    /// Templates already used in this session.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<String>,
    /// Objectives an exam must cover.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objectives: Vec<String>,
    /// Skills due for review, in the engine's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub due: Vec<String>,
    /// Minutes available now (review).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_minutes: Option<u32>,
    /// Excerpts the learner attached explicitly (sources). Untrusted text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excerpts: Vec<Excerpt>,
    /// Verified material to explain (technical language). Untrusted text.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub material: String,
    /// Animation length in milliseconds (motion).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u32>,
    /// A draft under review (lesson review): its text only.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub draft: String,
}

/// A scene state: kind name and integer parameters in pack units (atlas-core `scene`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneRef {
    /// Wire name of the scene kind.
    pub kind: String,
    /// Parameter values.
    pub values: Vec<i32>,
}

/// One graded attempt. Its correctness comes from the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptRef {
    /// Attempt ID.
    pub id: String,
    /// The prerequisite it tested.
    pub prerequisite: String,
    /// Graded by the core.
    pub correct: bool,
}

/// One plan node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanNodeRef {
    /// Node ID.
    pub id: String,
    /// Prerequisite node IDs.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Estimated minutes.
    pub minutes: u32,
    /// Completed work is never removed.
    #[serde(default)]
    pub completed: bool,
}

/// An exercise template of the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateRef {
    /// Template ID.
    pub id: String,
    /// The skill (objective) it practises.
    pub skill: String,
    /// Suitable as a transfer task.
    #[serde(default)]
    pub transfer: bool,
}

/// An excerpt of a source the learner attached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Excerpt {
    /// Excerpt ID.
    pub id: String,
    /// Title of the source.
    pub title: String,
    /// First page of the excerpt.
    pub page_from: u32,
    /// Last page of the excerpt.
    pub page_to: u32,
    /// The text.
    pub text: String,
}

/// What the core keeps to itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hidden {
    /// Answer texts that coaching outputs must not reveal (before a solution is requested).
    #[serde(default)]
    pub answers: Vec<String>,
    /// For each learner step: whether the core verified it. The first `false` is the
    /// first mismatch.
    #[serde(default)]
    pub step_verified: Vec<bool>,
    /// Issues the core found in the draft under review (lesson review), with severity.
    #[serde(default)]
    pub core_issues: Vec<CoreIssue>,
}

/// An issue found by a deterministic check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoreIssue {
    /// Stable code (for example a pack issue code).
    pub code: String,
    /// Severity.
    pub severity: Severity,
}

/// Severity of an audit finding. Ordered: `None < Minor < Critical`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Nothing to fix.
    None,
    /// Fix before the next revision.
    Minor,
    /// Blocks the draft.
    Critical,
}

/// The full snapshot of one request.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillContext {
    /// Visible to a model after consent.
    pub data: ContextData,
    /// Never sent.
    #[serde(default)]
    pub hidden: Hidden,
}
