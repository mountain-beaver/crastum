//! Typed payloads of the twenty output types and their checks. Each payload denies
//! unknown keys and contains at least the minimum keys of `routes.json` (checked by a
//! test). Where the core can recompute a value, the output must match it.

use std::collections::{BTreeMap, BTreeSet};

use atlas_core::model::check_id;
use atlas_core::plan::{self};
use atlas_core::scene::solid::{self, SolidParams};
use atlas_core::scene::{SceneKind, SceneState};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{ContractError, Verification};
use crate::context::{Severity, SkillContext};
use crate::registry::OutputType;

type Checked = Result<(Verification, Option<Value>), ContractError>;

fn parse<T: DeserializeOwned>(payload: &Value) -> Result<T, ContractError> {
    serde_json::from_value(payload.clone()).map_err(|e| ContractError::Shape(e.to_string()))
}

fn nonempty(s: &str, path: &str) -> Result<(), ContractError> {
    if s.trim().is_empty() {
        return Err(ContractError::Forbidden {
            path: path.into(),
            kind: "empty",
        });
    }
    Ok(())
}

fn rule(path: impl Into<String>, rule: &'static str) -> ContractError {
    ContractError::rule(path, rule)
}

fn mismatch(path: impl Into<String>, expected: impl ToString) -> ContractError {
    ContractError::Mismatch {
        path: path.into(),
        expected: expected.to_string(),
    }
}

fn unique<'a>(
    items: impl IntoIterator<Item = &'a String>,
    path: &str,
) -> Result<(), ContractError> {
    let mut seen = BTreeSet::new();
    for s in items {
        if !seen.insert(s) {
            return Err(rule(path, "duplicate"));
        }
    }
    Ok(())
}

fn normalize(s: &str) -> String {
    s.replace(['\u{2212}', '\u{2013}'], "-").to_lowercase()
}

/// Whether `text` contains `answer` as a whole token (not inside a longer word or number).
pub(crate) fn reveals(text: &str, answers: &[String]) -> bool {
    let text = normalize(text);
    answers.iter().any(|a| {
        let a = normalize(a.trim());
        if a.is_empty() {
            return false;
        }
        let is_word = |c: char| c.is_alphanumeric() || c == '.' || c == '_';
        text.match_indices(&a).any(|(i, _)| {
            let before = text[..i].chars().next_back();
            let after = text[i + a.len()..].chars().next();
            // A trailing full stop ends a sentence, it does not extend a number.
            let after_ok = match after {
                None => true,
                Some('.') => text[i + a.len() + 1..]
                    .chars()
                    .next()
                    .is_none_or(|c| !c.is_ascii_digit()),
                Some(c) => !is_word(c),
            };
            before.is_none_or(|c| !is_word(c) && c != '-') && after_ok
        })
    })
}

/// Numbers written in a text (`3`, `-0.5`, `−3`, `12.5`), for unit and value comparison.
pub(crate) fn numbers(text: &str) -> Vec<f64> {
    let t = normalize(text);
    let chars: Vec<char> = t.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let starts_neg = chars[i] == '-'
            && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())
            && (i == 0 || !chars[i - 1].is_alphanumeric());
        if chars[i].is_ascii_digit() || starts_neg {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())))
            {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            if let Ok(v) = s.parse::<f64>() {
                out.push(v);
            }
        } else {
            i += 1;
        }
    }
    out
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-3
}

/// Runs the checks of one output type.
pub(super) fn check(t: OutputType, payload: &Value, ctx: &SkillContext) -> Checked {
    match t {
        OutputType::Diagnosis => Diagnosis::check(parse(payload)?, ctx),
        OutputType::Curriculum => Curriculum::check(parse(payload)?, ctx),
        OutputType::Lesson => Lesson::check(parse(payload)?, ctx),
        OutputType::PlanPatch => PlanPatch::check(parse(payload)?, ctx),
        OutputType::TutorTurn => TutorTurn::check(parse(payload)?, ctx),
        OutputType::Feedback => Feedback::check(parse(payload)?, ctx),
        OutputType::Hint => Hint::check(parse(payload)?, ctx),
        OutputType::RubricFeedback => RubricFeedback::check(parse(payload)?, ctx),
        OutputType::ScenePlan => ScenePlan::check(parse(payload)?, ctx),
        OutputType::Scene2d => Scene2d::check(parse(payload)?, ctx),
        OutputType::Scene3d => check_scene_3d(parse(payload)?),
        OutputType::Timeline => Timeline::check(parse(payload)?, ctx),
        OutputType::Experiment => Experiment::check(parse(payload)?, ctx),
        OutputType::ExerciseSpec => ExerciseSpec::check(parse(payload)?, ctx),
        OutputType::ExamBlueprint => ExamBlueprint::check(parse(payload)?, ctx),
        OutputType::ReviewSet => ReviewSet::check(parse(payload)?, ctx),
        OutputType::ProjectBrief => ProjectBrief::check(parse(payload)?),
        OutputType::SourceMap => SourceMap::check(parse(payload)?, ctx),
        OutputType::AuditReport => AuditReport::check(parse(payload)?, ctx),
        OutputType::Translation => Translation::check(parse(payload)?, ctx),
    }
}

// ---------------------------------------------------------------- diagnosis

/// `diagnosis`: conclusions per prerequisite, each linked to a graded attempt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagnosis {
    /// One finding per attempted prerequisite.
    pub evidence: Vec<Finding>,
    /// Prerequisites without an attempt. A skipped item stays unknown.
    pub unknown: Vec<String>,
    /// Every prerequisite of the goal.
    pub prerequisites: Vec<String>,
}

/// One placement finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    /// Prerequisite ID.
    pub prerequisite: String,
    /// Attempt ID the conclusion rests on.
    pub attempt: String,
    /// `known` or `gap`; recomputed from the graded attempt.
    pub status: FindingStatus,
}

/// Outcome of one prerequisite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingStatus {
    /// Demonstrated by a correct attempt.
    Known,
    /// A wrong attempt.
    Gap,
}

impl Diagnosis {
    fn check(self, ctx: &SkillContext) -> Checked {
        let d = &ctx.data;
        let want: BTreeSet<&String> = d.prerequisites.iter().collect();
        let got: BTreeSet<&String> = self.prerequisites.iter().collect();
        if want != got || got.len() != self.prerequisites.len() {
            return Err(rule(
                "/payload/prerequisites",
                "prerequisites_match_context",
            ));
        }
        let mut concluded = BTreeSet::new();
        for (i, f) in self.evidence.iter().enumerate() {
            let p = format!("/payload/evidence/{i}");
            let attempt = d
                .attempts
                .iter()
                .find(|a| a.id == f.attempt)
                .ok_or_else(|| ContractError::UnknownReference {
                    path: format!("{p}/attempt"),
                })?;
            if attempt.prerequisite != f.prerequisite {
                return Err(rule(
                    format!("{p}/prerequisite"),
                    "attempt_tests_prerequisite",
                ));
            }
            let status = if attempt.correct {
                FindingStatus::Known
            } else {
                FindingStatus::Gap
            };
            if status != f.status {
                return Err(mismatch(
                    format!("{p}/status"),
                    if attempt.correct { "known" } else { "gap" },
                ));
            }
            concluded.insert(&f.prerequisite);
        }
        let attempted: BTreeSet<&String> = d.attempts.iter().map(|a| &a.prerequisite).collect();
        let unknown: BTreeSet<&String> = self.unknown.iter().collect();
        for p in &d.prerequisites {
            let should_be_unknown = !attempted.contains(p);
            if should_be_unknown != unknown.contains(p) {
                return Err(rule("/payload/unknown", "skipped_stays_unknown"));
            }
            if !should_be_unknown && !concluded.contains(p) {
                return Err(rule("/payload/evidence", "every_attempt_concluded"));
            }
        }
        Ok((Verification::Verified, None))
    }
}

// ---------------------------------------------------------------- curriculum

/// `curriculum`: a path from a goal to independent work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Curriculum {
    /// Measurable outcome.
    pub goal: String,
    /// Nodes in study order.
    pub nodes: Vec<CurriculumNode>,
    /// Sum of node minutes.
    pub planned_minutes: u32,
    /// Reserve kept free (15 % of the budget, recomputed by atlas-core).
    pub reserve_minutes: u32,
    /// Final independent test.
    pub final_test: String,
}

/// One curriculum node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurriculumNode {
    /// Unique ID.
    pub id: String,
    /// Earlier node IDs.
    pub prerequisites: Vec<String>,
    /// Objective.
    pub objective: String,
    /// Minutes, at least 1.
    pub minutes: u32,
    /// Exercise template ID.
    pub template: String,
    /// Exit criterion.
    pub exit_check: String,
}

impl Curriculum {
    fn check(self, ctx: &SkillContext) -> Checked {
        nonempty(&self.goal, "/payload/goal")?;
        nonempty(&self.final_test, "/payload/final_test")?;
        if self.nodes.is_empty() {
            return Err(rule("/payload/nodes", "not_empty"));
        }
        let mut seen = BTreeSet::new();
        let mut sum: u64 = 0;
        for (i, n) in self.nodes.iter().enumerate() {
            let p = format!("/payload/nodes/{i}");
            if check_id(&n.id).is_err() {
                return Err(rule(format!("{p}/id"), "id_format"));
            }
            if n.minutes == 0 {
                return Err(rule(format!("{p}/minutes"), "positive"));
            }
            nonempty(&n.objective, &format!("{p}/objective"))?;
            nonempty(&n.exit_check, &format!("{p}/exit_check"))?;
            // Prerequisites must come earlier: this rules out cycles and missing nodes.
            for r in &n.prerequisites {
                if !seen.contains(r) {
                    return Err(rule(format!("{p}/prerequisites"), "prerequisite_earlier"));
                }
            }
            if !ctx.data.templates.is_empty()
                && !ctx.data.templates.iter().any(|t| t.id == n.template)
            {
                return Err(ContractError::UnknownReference {
                    path: format!("{p}/template"),
                });
            }
            if !seen.insert(n.id.clone()) {
                return Err(rule(format!("{p}/id"), "duplicate"));
            }
            sum += u64::from(n.minutes);
        }
        if sum != u64::from(self.planned_minutes) {
            return Err(mismatch("/payload/planned_minutes", sum));
        }
        for done in ctx.data.plan_nodes.iter().filter(|n| n.completed) {
            if !seen.contains(&done.id) {
                return Err(rule("/payload/nodes", "completed_work_kept"));
            }
        }
        let mut recomputed = None;
        if let Some(c) = &ctx.data.constraints {
            let budget = plan::budget(c).map_err(|_| rule("/context/constraints", "valid"))?;
            if self.reserve_minutes != budget.reserve_minutes {
                return Err(mismatch("/payload/reserve_minutes", budget.reserve_minutes));
            }
            if sum > u64::from(budget.study_minutes) {
                return Err(rule("/payload/planned_minutes", "within_budget"));
            }
            recomputed = Some(json!({
                "total_minutes": budget.total_minutes,
                "reserve_minutes": budget.reserve_minutes,
                "study_minutes": budget.study_minutes,
                "weekly_blocks": budget.blocks,
                "gap_minutes": u64::from(budget.study_minutes) - sum,
            }));
        }
        Ok((Verification::UnverifiedProse, recomputed))
    }
}

// ---------------------------------------------------------------- lesson

/// `lesson`: prediction, worked example, practice, exit check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    /// Objective.
    pub objective: String,
    /// What the learner predicts before the demonstration.
    pub prediction: String,
    /// Worked example.
    pub worked_example: String,
    /// Partially completed and independent practice.
    pub practice: Vec<String>,
    /// New unassisted task.
    pub exit_check: String,
}

impl Lesson {
    fn check(self, _ctx: &SkillContext) -> Checked {
        for (p, s) in [
            ("/payload/objective", &self.objective),
            ("/payload/prediction", &self.prediction),
            ("/payload/worked_example", &self.worked_example),
            ("/payload/exit_check", &self.exit_check),
        ] {
            nonempty(s, p)?;
        }
        if self.practice.is_empty() {
            return Err(rule("/payload/practice", "not_empty"));
        }
        Ok((Verification::UnverifiedProse, None))
    }
}

// ---------------------------------------------------------------- plan_patch

/// `plan_patch`: a proposed change against a plan revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanPatch {
    /// Plan revision the patch applies to.
    pub base_version: u32,
    /// Node additions and removals.
    pub changes: Vec<PlanChange>,
    /// One reason per change.
    pub reasons: Vec<String>,
    /// Minutes added minus minutes removed (recomputed).
    pub minutes_delta: i64,
}

/// One change of a plan patch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanChange {
    /// `add` or `remove`.
    pub op: PlanOp,
    /// Node ID.
    pub node: String,
    /// Minutes of the node.
    pub minutes: u32,
}

/// Kind of plan change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanOp {
    /// A new node.
    Add,
    /// Drop an unfinished node.
    Remove,
}

impl PlanPatch {
    fn check(self, ctx: &SkillContext) -> Checked {
        let d = &ctx.data;
        let rev = d
            .plan_rev
            .ok_or_else(|| rule("/context/plan_rev", "required"))?;
        if self.base_version != rev {
            return Err(mismatch("/payload/base_version", rev));
        }
        if self.changes.is_empty() {
            return Err(rule("/payload/changes", "not_empty"));
        }
        if self.reasons.len() != self.changes.len() {
            return Err(rule("/payload/reasons", "one_reason_per_change"));
        }
        let existing: BTreeMap<&str, (u32, bool)> = d
            .plan_nodes
            .iter()
            .map(|n| (n.id.as_str(), (n.minutes, n.completed)))
            .collect();
        let mut delta: i64 = 0;
        let mut touched = BTreeSet::new();
        for (i, c) in self.changes.iter().enumerate() {
            let p = format!("/payload/changes/{i}");
            if !touched.insert(c.node.as_str()) {
                return Err(rule(format!("{p}/node"), "duplicate"));
            }
            match c.op {
                PlanOp::Add => {
                    if check_id(&c.node).is_err() || c.minutes == 0 {
                        return Err(rule(&p, "valid_new_node"));
                    }
                    if existing.contains_key(c.node.as_str()) {
                        return Err(rule(format!("{p}/node"), "already_in_plan"));
                    }
                    delta += i64::from(c.minutes);
                }
                PlanOp::Remove => {
                    let (minutes, completed) = existing.get(c.node.as_str()).ok_or_else(|| {
                        ContractError::UnknownReference {
                            path: format!("{p}/node"),
                        }
                    })?;
                    if *completed {
                        return Err(rule(format!("{p}/node"), "completed_work_kept"));
                    }
                    if c.minutes != *minutes {
                        return Err(mismatch(format!("{p}/minutes"), minutes));
                    }
                    delta -= i64::from(c.minutes);
                }
            }
        }
        if delta != self.minutes_delta {
            return Err(mismatch("/payload/minutes_delta", delta));
        }
        Ok((
            Verification::UnverifiedProse,
            Some(json!({ "minutes_delta": delta, "status": "proposed" })),
        ))
    }
}

// ---------------------------------------------------------------- tutor_turn

/// `tutor_turn`: exactly one question that does not give the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TutorTurn {
    /// The question.
    pub question: String,
}

fn one_question(s: &str, path: &str) -> Result<(), ContractError> {
    nonempty(s, path)?;
    if s.matches('?').count() != 1 || !s.trim_end().ends_with('?') {
        return Err(rule(path, "one_question"));
    }
    Ok(())
}

impl TutorTurn {
    fn check(self, ctx: &SkillContext) -> Checked {
        one_question(&self.question, "/payload/question")?;
        if reveals(&self.question, &ctx.hidden.answers) {
            return Err(ContractError::RevealsAnswer {
                path: "/payload/question".into(),
            });
        }
        Ok((Verification::UnverifiedProse, None))
    }
}

// ---------------------------------------------------------------- feedback

/// `feedback`: the first incorrect step, as recomputed by the core.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feedback {
    /// 1-based index of the first mismatching step; `null` asks for the missing steps.
    pub first_mismatch: Option<u32>,
    /// Counterexample or measured value.
    pub evidence: String,
    /// One requested correction.
    pub next_step: String,
}

impl Feedback {
    fn check(self, ctx: &SkillContext) -> Checked {
        let verified = &ctx.hidden.step_verified;
        if verified.len() != ctx.data.steps.len() {
            return Err(rule("/context/steps", "verification_per_step"));
        }
        let core = verified.iter().position(|ok| !ok).map(|i| i as u32 + 1);
        if ctx.data.steps.is_empty() {
            if self.first_mismatch.is_some() {
                return Err(rule("/payload/first_mismatch", "request_missing_steps"));
            }
        } else if self.first_mismatch != core {
            return Err(mismatch(
                "/payload/first_mismatch",
                core.map_or("null".to_string(), |n| n.to_string()),
            ));
        }
        nonempty(&self.next_step, "/payload/next_step")?;
        for (p, s) in [
            ("/payload/evidence", &self.evidence),
            ("/payload/next_step", &self.next_step),
        ] {
            if reveals(s, &ctx.hidden.answers) {
                return Err(ContractError::RevealsAnswer { path: p.into() });
            }
        }
        Ok((
            Verification::UnverifiedProse,
            Some(json!({ "first_mismatch": core })),
        ))
    }
}

// ---------------------------------------------------------------- hint

/// `hint`: one level of help.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hint {
    /// The level; must be the next one.
    pub level: HintLevel,
    /// The hint.
    pub text: String,
}

/// Hint ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HintLevel {
    /// Direct attention.
    Attention,
    /// Name a principle.
    Principle,
    /// An example with different values.
    Example,
    /// The full solution, only after the learner's separate confirmation. No attempt is
    /// needed.
    Solution,
}

impl HintLevel {
    /// The level at ladder position `shown`: the position the core reports for the task
    /// (`Session::ladder_position`), which counts a level the task does not have as
    /// passed. It is not a count of hints.
    pub fn next(shown: u8) -> Option<HintLevel> {
        match shown {
            0 => Some(HintLevel::Attention),
            1 => Some(HintLevel::Principle),
            2 => Some(HintLevel::Example),
            3 => Some(HintLevel::Solution),
            _ => None,
        }
    }
}

impl Hint {
    fn check(self, ctx: &SkillContext) -> Checked {
        let d = &ctx.data;
        let next = HintLevel::next(d.hints_shown)
            .ok_or_else(|| rule("/payload/level", "no_more_levels"))?;
        if self.level != next {
            return Err(mismatch(
                "/payload/level",
                format!("{next:?}").to_lowercase(),
            ));
        }
        // The solution needs the learner's confirmation, never an attempt: nobody has to
        // guess to get an explanation.
        if next == HintLevel::Solution && !d.solution_requested {
            return Err(rule("/payload/level", "solution_after_confirmation"));
        }
        nonempty(&self.text, "/payload/text")?;
        if next != HintLevel::Solution && reveals(&self.text, &ctx.hidden.answers) {
            return Err(ContractError::RevealsAnswer {
                path: "/payload/text".into(),
            });
        }
        Ok((
            Verification::UnverifiedProse,
            Some(json!({ "level": next, "record_before_display": true })),
        ))
    }
}

// ---------------------------------------------------------------- rubric_feedback

/// `rubric_feedback`: criteria judged with learner quotes as evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubricFeedback {
    /// One entry per rubric criterion.
    pub criteria: Vec<CriterionResult>,
    /// Exact quotes from the learner's explanation.
    pub quotes: Vec<String>,
    /// Follow-up request (a counterexample or a second explanation).
    pub follow_up: String,
}

/// One criterion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionResult {
    /// Criterion ID.
    pub id: String,
    /// Judged as met.
    pub met: bool,
    /// Index into `quotes` that supports the judgement.
    pub quote: Option<usize>,
}

impl RubricFeedback {
    fn check(self, ctx: &SkillContext) -> Checked {
        let d = &ctx.data;
        let want: BTreeSet<&String> = d.criteria.iter().collect();
        let got: BTreeSet<&String> = self.criteria.iter().map(|c| &c.id).collect();
        if want != got || got.len() != self.criteria.len() {
            return Err(rule("/payload/criteria", "criteria_match_context"));
        }
        for (i, q) in self.quotes.iter().enumerate() {
            if q.trim().is_empty() || !d.learner_text.contains(q.as_str()) {
                return Err(rule(format!("/payload/quotes/{i}"), "quote_from_learner"));
            }
        }
        for (i, c) in self.criteria.iter().enumerate() {
            match c.quote {
                Some(q) if q >= self.quotes.len() => {
                    return Err(rule(format!("/payload/criteria/{i}/quote"), "quote_index"));
                }
                None => {
                    return Err(rule(
                        format!("/payload/criteria/{i}/quote"),
                        "evidence_required",
                    ));
                }
                Some(_) => {}
            }
        }
        nonempty(&self.follow_up, "/payload/follow_up")?;
        Ok((Verification::UnverifiedProse, None))
    }
}

// ---------------------------------------------------------------- scene_plan

/// `scene_plan`: one change and one visible effect in an allowed scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenePlan {
    /// Scene kind (atlas-core wire name).
    pub scene: String,
    /// The one parameter the learner changes.
    pub variable: String,
    /// The visible effect.
    pub effect: String,
    /// The prediction asked before the change.
    pub prediction: String,
    /// Non-visual equivalent; only `table`.
    pub alternative: String,
}

fn scene_kind(name: &str, path: &str) -> Result<SceneKind, ContractError> {
    SceneKind::from_name(name).ok_or_else(|| rule(path, "allowed_scene"))
}

impl ScenePlan {
    fn check(self, _ctx: &SkillContext) -> Checked {
        let kind = scene_kind(&self.scene, "/payload/scene")?;
        if !kind.params().iter().any(|p| p.name == self.variable) {
            return Err(rule("/payload/variable", "parameter_of_scene"));
        }
        if self.alternative != "table" {
            return Err(rule("/payload/alternative", "table_alternative"));
        }
        nonempty(&self.effect, "/payload/effect")?;
        nonempty(&self.prediction, "/payload/prediction")?;
        Ok((Verification::UnverifiedProse, None))
    }
}

// ---------------------------------------------------------------- scene_2d

/// `scene_2d`: built-in scene parameters with checkpoints the core recomputes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene2d {
    /// Scene kind.
    pub kind: String,
    /// Parameters in pack units.
    pub params: Vec<i32>,
    /// Axis units.
    pub axis_units: AxisUnits,
    /// `[input, output]` pairs; outputs must equal the core's values.
    pub checkpoints: Vec<[f64; 2]>,
}

/// Axis labels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AxisUnits {
    /// Horizontal axis unit.
    pub x: String,
    /// Vertical axis unit.
    pub y: String,
}

impl Scene2d {
    fn check(self, _ctx: &SkillContext) -> Checked {
        let kind = scene_kind(&self.kind, "/payload/kind")?;
        let state = SceneState::new(kind, &self.params)
            .map_err(|_| rule("/payload/params", "scene_domain"))?;
        nonempty(&self.axis_units.x, "/payload/axis_units/x")?;
        nonempty(&self.axis_units.y, "/payload/axis_units/y")?;
        if self.checkpoints.is_empty() {
            return Err(rule("/payload/checkpoints", "not_empty"));
        }
        let mut xs: Vec<f64> = Vec::new();
        let mut rows = Vec::new();
        for (i, [x, y]) in self.checkpoints.iter().copied().enumerate() {
            let p = format!("/payload/checkpoints/{i}");
            if x.is_sign_negative() && x == 0.0 || y.is_sign_negative() && y == 0.0 {
                return Err(rule(&p, "no_negative_zero"));
            }
            if xs.iter().any(|v| close(*v, x)) {
                return Err(rule(&p, "overlapping_label"));
            }
            xs.push(x);
            let want = state
                .output_at(x)
                .filter(|v| v.is_finite())
                .ok_or_else(|| rule(&p, "defined_input"))?;
            if !close(want, y) {
                return Err(mismatch(format!("{p}/1"), want));
            }
            rows.push([x, want]);
        }
        Ok((Verification::Verified, Some(json!({ "checkpoints": rows }))))
    }
}

// ---------------------------------------------------------------- scene_3d

fn check_scene_3d(p: SolidParams) -> Checked {
    match solid::measure(&p) {
        Ok(m) => Ok((
            Verification::Verified,
            Some(serde_json::to_value(m).unwrap_or(Value::Null)),
        )),
        Err(fields) => Err(ContractError::Rule {
            path: format!("/payload/{}", fields.join(",")),
            rule: "solid_domain",
        }),
    }
}

// ---------------------------------------------------------------- timeline

/// `timeline`: keyframes over a fixed duration; no autoplay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timeline {
    /// Total duration, 500 ms to 120 s.
    pub duration_ms: u32,
    /// Keyframes in strictly increasing time.
    pub keyframes: Vec<Keyframe>,
    /// Times where the animation pauses for a prediction; each one is a keyframe.
    pub pause_points: Vec<u32>,
}

/// One keyframe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    /// Time from the start.
    pub t_ms: u32,
    /// Causal stage shown.
    pub label: String,
}

impl Timeline {
    fn check(self, ctx: &SkillContext) -> Checked {
        if !(500..=120_000).contains(&self.duration_ms) {
            return Err(rule("/payload/duration_ms", "duration_bounds"));
        }
        if let Some(d) = ctx.data.duration_ms
            && d != self.duration_ms
        {
            return Err(mismatch("/payload/duration_ms", d));
        }
        if self.keyframes.len() < 2 {
            return Err(rule("/payload/keyframes", "two_or_more"));
        }
        let mut last: Option<u32> = None;
        for (i, k) in self.keyframes.iter().enumerate() {
            let p = format!("/payload/keyframes/{i}");
            if k.t_ms > self.duration_ms || last.is_some_and(|l| k.t_ms <= l) {
                return Err(rule(format!("{p}/t_ms"), "increasing_within_duration"));
            }
            nonempty(&k.label, &format!("{p}/label"))?;
            last = Some(k.t_ms);
        }
        for (i, t) in self.pause_points.iter().enumerate() {
            if !self.keyframes.iter().any(|k| k.t_ms == *t) {
                return Err(rule(
                    format!("/payload/pause_points/{i}"),
                    "pause_at_keyframe",
                ));
            }
        }
        let fractions: Vec<f64> = self
            .keyframes
            .iter()
            .map(|k| f64::from(k.t_ms) / f64::from(self.duration_ms))
            .collect();
        Ok((
            Verification::Verified,
            Some(json!({ "fractions": fractions })),
        ))
    }
}

// ---------------------------------------------------------------- experiment

/// `experiment`: trials of a built-in model, outputs recomputed by the core.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experiment {
    /// Scene kind whose formula is the model.
    pub model: String,
    /// The varied input, one value per trial.
    pub inputs: Vec<f64>,
    /// Units of input and output.
    pub units: AxisUnits,
    /// Stated assumptions.
    pub assumptions: Vec<String>,
    /// Trials: `[input, output]`.
    pub trials: Vec<[f64; 2]>,
}

/// Units of a model's input and output, fixed by the core's scene kinds.
pub fn model_units(kind: SceneKind) -> (&'static str, &'static str) {
    match kind {
        SceneKind::Ohm => ("V", "A"),
        SceneKind::UnitCircle | SceneKind::Harmonic => ("deg", "1"),
        SceneKind::Halving => ("steps", "items"),
        SceneKind::PowersOfTwo => ("bits", "combinations"),
        SceneKind::VertexForm | SceneKind::Line => ("1", "1"),
    }
}

impl Experiment {
    fn check(self, ctx: &SkillContext) -> Checked {
        let kind = scene_kind(&self.model, "/payload/model")?;
        let state = match &ctx.data.scene {
            Some(s) if s.kind == self.model => SceneState::new(kind, &s.values)
                .map_err(|_| rule("/context/scene", "scene_domain"))?,
            _ => match kind {
                SceneKind::VertexForm | SceneKind::Line => {
                    return Err(rule("/payload/model", "scene_in_context"));
                }
                // Outputs of these kinds do not depend on the state values.
                _ => SceneState::new(kind, &vec![0; kind.params().len()])
                    .map_err(|_| rule("/payload/model", "scene_domain"))?,
            },
        };
        let (iu, ou) = model_units(kind);
        if self.units.x != iu || self.units.y != ou {
            return Err(mismatch("/payload/units", format!("{iu} -> {ou}")));
        }
        if self.assumptions.is_empty() {
            return Err(rule("/payload/assumptions", "not_empty"));
        }
        if self.trials.len() < 2 {
            return Err(rule("/payload/trials", "two_trials"));
        }
        if self.inputs.len() != self.trials.len()
            || self
                .inputs
                .iter()
                .zip(&self.trials)
                .any(|(a, t)| !close(*a, t[0]))
        {
            return Err(rule("/payload/inputs", "inputs_match_trials"));
        }
        let spec = kind.params()[0];
        let mut rows = Vec::new();
        for (i, [x, y]) in self.trials.iter().copied().enumerate() {
            let p = format!("/payload/trials/{i}");
            if kind.params().len() == 1 && !(f64::from(spec.min)..=f64::from(spec.max)).contains(&x)
            {
                return Err(rule(format!("{p}/0"), "input_bounds"));
            }
            let want = state
                .output_at(x)
                .filter(|v| v.is_finite())
                .ok_or_else(|| rule(format!("{p}/0"), "defined_input"))?;
            if !close(want, y) {
                return Err(mismatch(format!("{p}/1"), want));
            }
            rows.push([x, want]);
        }
        Ok((
            Verification::Verified,
            Some(json!({ "trials": rows, "label": "simulation" })),
        ))
    }
}

// ---------------------------------------------------------------- exercise_spec

/// `exercise_spec`: a template and bounds; the answer stays in the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExerciseSpec {
    /// Template ID.
    pub template: String,
    /// Sampling bounds.
    pub bounds: Vec<Bound>,
    /// Skill (objective) practised.
    pub skill: String,
}

/// Bounds of one template parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bound {
    /// Parameter name.
    pub param: String,
    /// Lower bound.
    pub min: f64,
    /// Upper bound, greater than `min`.
    pub max: f64,
}

impl ExerciseSpec {
    fn check(self, ctx: &SkillContext) -> Checked {
        let t = ctx
            .data
            .templates
            .iter()
            .find(|t| t.id == self.template)
            .ok_or_else(|| ContractError::UnknownReference {
                path: "/payload/template".into(),
            })?;
        if t.skill != self.skill {
            return Err(mismatch("/payload/skill", &t.skill));
        }
        if ctx.data.history.contains(&self.template) {
            return Err(rule("/payload/template", "avoid_previous"));
        }
        unique(self.bounds.iter().map(|b| &b.param), "/payload/bounds")?;
        for (i, b) in self.bounds.iter().enumerate() {
            if b.min >= b.max {
                return Err(rule(format!("/payload/bounds/{i}"), "min_below_max"));
            }
        }
        Ok((Verification::Verified, None))
    }
}

// ---------------------------------------------------------------- exam_blueprint

/// `exam_blueprint`: coverage and templates; keys, hints and seeds are never part of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExamBlueprint {
    /// Objectives covered (all of the context's objectives).
    pub coverage: Vec<String>,
    /// Template IDs, unique.
    pub template_ids: Vec<String>,
    /// The transfer template; one of `template_ids`.
    pub transfer: String,
}

impl ExamBlueprint {
    fn check(self, ctx: &SkillContext) -> Checked {
        let d = &ctx.data;
        let want: BTreeSet<&String> = d.objectives.iter().collect();
        let got: BTreeSet<&String> = self.coverage.iter().collect();
        if want != got || got.len() != self.coverage.len() {
            return Err(rule("/payload/coverage", "covers_objectives"));
        }
        unique(&self.template_ids, "/payload/template_ids")?;
        let mut covered = BTreeSet::new();
        for (i, id) in self.template_ids.iter().enumerate() {
            let t = d.templates.iter().find(|t| &t.id == id).ok_or_else(|| {
                ContractError::UnknownReference {
                    path: format!("/payload/template_ids/{i}"),
                }
            })?;
            covered.insert(&t.skill);
        }
        if !want.iter().all(|o| covered.contains(o)) {
            return Err(rule("/payload/template_ids", "template_per_objective"));
        }
        let transfer = d
            .templates
            .iter()
            .find(|t| t.id == self.transfer && self.template_ids.contains(&t.id));
        if !transfer.is_some_and(|t| t.transfer) {
            return Err(rule("/payload/transfer", "transfer_template"));
        }
        Ok((
            Verification::Verified,
            Some(json!({ "grading": "local", "keys": "engine" })),
        ))
    }
}

// ---------------------------------------------------------------- review_set

/// `review_set`: due skills taken in the engine's order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSet {
    /// Due skills taken now: a prefix of the engine's queue.
    pub skill_ids: Vec<String>,
    /// One template per taken skill.
    pub template_ids: Vec<String>,
    /// The rest of the queue, shown as outstanding.
    pub deferred: Vec<String>,
}

impl ReviewSet {
    fn check(self, ctx: &SkillContext) -> Checked {
        let due = &ctx.data.due;
        let n = self.skill_ids.len();
        if n == 0 || n > due.len() || self.skill_ids[..] != due[..n] {
            return Err(rule("/payload/skill_ids", "engine_order"));
        }
        if self.deferred[..] != due[n..] {
            return Err(rule("/payload/deferred", "rest_of_queue"));
        }
        if self.template_ids.len() != n {
            return Err(rule("/payload/template_ids", "one_per_skill"));
        }
        unique(&self.template_ids, "/payload/template_ids")?;
        for (i, (tid, sid)) in self.template_ids.iter().zip(&self.skill_ids).enumerate() {
            let t = ctx
                .data
                .templates
                .iter()
                .find(|t| &t.id == tid)
                .ok_or_else(|| ContractError::UnknownReference {
                    path: format!("/payload/template_ids/{i}"),
                })?;
            if &t.skill != sid {
                return Err(mismatch(format!("/payload/template_ids/{i}"), sid));
            }
        }
        Ok((Verification::Verified, None))
    }
}

// ---------------------------------------------------------------- project_brief

/// `project_brief`: a practical task; prose the core cannot verify.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectBrief {
    /// Observable goal.
    pub goal: String,
    /// Constraints.
    pub limits: Vec<String>,
    /// Inputs.
    pub inputs: Vec<String>,
    /// Acceptance criteria.
    pub acceptance: Vec<String>,
    /// Defense and one change of conditions.
    pub defense: String,
}

impl ProjectBrief {
    fn check(self) -> Checked {
        nonempty(&self.goal, "/payload/goal")?;
        nonempty(&self.defense, "/payload/defense")?;
        if self.acceptance.is_empty() {
            return Err(rule("/payload/acceptance", "not_empty"));
        }
        Ok((Verification::UnverifiedProse, None))
    }
}

// ---------------------------------------------------------------- source_map

/// `source_map`: exact quotes from attached excerpts, claims linked to them, gaps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceMap {
    /// Quotations.
    pub fragments: Vec<Fragment>,
    /// The tutor's interpretation, each linked to a fragment.
    pub claims: Vec<Claim>,
    /// Unreadable, missing or conflicting content.
    pub gaps: Vec<String>,
}

/// One quotation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    /// Excerpt ID.
    pub excerpt: String,
    /// Exact text from the excerpt.
    pub quote: String,
    /// Page inside the excerpt's range.
    pub page: u32,
}

/// One claim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    /// The explanation.
    pub text: String,
    /// Index into `fragments`.
    pub fragment: usize,
}

impl SourceMap {
    fn check(self, ctx: &SkillContext) -> Checked {
        for (i, f) in self.fragments.iter().enumerate() {
            let p = format!("/payload/fragments/{i}");
            let e = ctx
                .data
                .excerpts
                .iter()
                .find(|e| e.id == f.excerpt)
                .ok_or_else(|| ContractError::UnknownReference {
                    path: format!("{p}/excerpt"),
                })?;
            if f.quote.trim().is_empty() || !e.text.contains(f.quote.as_str()) {
                return Err(rule(format!("{p}/quote"), "exact_quote"));
            }
            if !(e.page_from..=e.page_to).contains(&f.page) {
                return Err(rule(format!("{p}/page"), "page_in_excerpt"));
            }
        }
        for (i, c) in self.claims.iter().enumerate() {
            if c.fragment >= self.fragments.len() {
                return Err(rule(
                    format!("/payload/claims/{i}/fragment"),
                    "claim_has_fragment",
                ));
            }
            nonempty(&c.text, &format!("/payload/claims/{i}/text"))?;
        }
        Ok((Verification::UnverifiedProse, None))
    }
}

// ---------------------------------------------------------------- audit_report

/// `audit_report`: defects, severity and a retest. The core's own findings always count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditReport {
    /// Defects.
    pub issues: Vec<AuditIssue>,
    /// Overall severity.
    pub severity: Severity,
    /// How to retest.
    pub retest: String,
}

/// One audit defect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditIssue {
    /// Stable code.
    pub code: String,
    /// Minimal fix.
    pub fix: String,
}

impl AuditReport {
    fn check(self, ctx: &SkillContext) -> Checked {
        let core = &ctx.hidden.core_issues;
        let core_severity = core
            .iter()
            .map(|i| i.severity)
            .max()
            .unwrap_or(Severity::None);
        for c in core {
            if !self.issues.iter().any(|i| i.code == c.code) {
                return Err(rule("/payload/issues", "core_findings_listed"));
            }
        }
        if self.severity < core_severity {
            return Err(mismatch(
                "/payload/severity",
                format!("{core_severity:?}").to_lowercase(),
            ));
        }
        if self.issues.is_empty() != (self.severity == Severity::None) {
            return Err(rule("/payload/severity", "severity_matches_issues"));
        }
        nonempty(&self.retest, "/payload/retest")?;
        let severity = self.severity.max(core_severity);
        Ok((
            Verification::UnverifiedProse,
            Some(json!({ "severity": severity, "blocked": severity == Severity::Critical })),
        ))
    }
}

// ---------------------------------------------------------------- translation

/// `translation`: a short explanation in another language with the same numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Translation {
    /// Target locale.
    pub locale: String,
    /// Explanation.
    pub explanation: String,
    /// Exactly three terms.
    pub terms: Vec<Term>,
    /// One comprehension question.
    pub check: String,
}

/// One term pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    /// Term in the source language.
    pub term: String,
    /// Term in the target language.
    pub translation: String,
}

impl Translation {
    fn check(self, ctx: &SkillContext) -> Checked {
        let d = &ctx.data;
        if !d.locale.is_empty() && self.locale != d.locale {
            return Err(mismatch("/payload/locale", &d.locale));
        }
        nonempty(&self.explanation, "/payload/explanation")?;
        if self.terms.len() != 3 {
            return Err(rule("/payload/terms", "three_terms"));
        }
        one_question(&self.check, "/payload/check")?;
        let source = numbers(&d.material);
        for n in numbers(&self.explanation) {
            if !source.iter().any(|s| close(*s, n)) {
                return Err(rule("/payload/explanation", "numbers_match_material"));
            }
        }
        Ok((Verification::UnverifiedProse, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_matches_whole_tokens_only() {
        let a = vec!["-0.5".to_string()];
        assert!(reveals("The height is −0.5.", &a));
        assert!(reveals("-0.5", &a));
        assert!(!reveals("The height is -0.55", &a));
        assert!(!reveals("x=10.5", &["0.5".to_string()]));
        assert!(!reveals("week 2", &["(2, 0)".to_string()]));
        assert!(reveals("vertex at (2, 0) now", &["(2, 0)".to_string()]));
        assert!(!reveals("anything", &[" ".to_string()]));
    }

    #[test]
    fn numbers_in_text() {
        assert_eq!(
            numbers("8 V gives 2 A, −3 m and 0.5 s"),
            vec![8.0, 2.0, -3.0, 0.5]
        );
        assert_eq!(numbers("x-1"), vec![1.0]);
    }
}
