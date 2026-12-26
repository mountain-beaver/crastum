//! The deterministic local tutor (D-31): no network, no model, the same output contracts.
//! It answers a skill from fixed templates and atlas-core computations where that is
//! honest, and says "unavailable" where the skill needs judgement or prose a template
//! cannot give (lesson design, plan adjustment, teach-back grading, project briefs,
//! translation). Every output still passes [`crate::contract::validate_value`].

use atlas_core::plan;
use atlas_core::scene::{SceneKind, SceneState};
use serde::Serialize;
use serde_json::{Value, json};

use crate::context::{Severity, SkillContext};
use crate::contract::{ContractError, HintLevel, ValidatedOutput, validate_value};
use crate::policy::{Activity, Blocked, authorize};
use crate::registry::{SkillId, output_of};

/// What the local tutor can do for a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "status", content = "reason", rename_all = "snake_case")]
pub enum LocalSupport {
    /// Answered from templates and core computations when the context has what it needs.
    Available,
    /// Needs a model; the reason is shown to the learner.
    Unavailable(&'static str),
}

/// Local support per skill.
pub fn local_support(skill: SkillId) -> LocalSupport {
    match skill {
        SkillId::Lesson => LocalSupport::Unavailable("designing a lesson needs a model"),
        SkillId::Adapt => LocalSupport::Unavailable("proposing a plan change needs a model"),
        SkillId::Teachback => LocalSupport::Unavailable("judging an explanation needs a model"),
        SkillId::Transfer => LocalSupport::Unavailable("writing a project brief needs a model"),
        SkillId::Language => LocalSupport::Unavailable("translation needs a model"),
        _ => LocalSupport::Available,
    }
}

/// Why the local tutor gave no output.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum LocalError {
    /// The mode or a running assessment forbids the skill.
    #[error(transparent)]
    Blocked(#[from] Blocked),
    /// The local tutor cannot do this skill, or the context lacks what it needs.
    #[error("unavailable: {why}")]
    Unavailable {
        /// Plain reason.
        why: &'static str,
    },
    /// The local output failed its own contract (a defect; never shown as help).
    #[error("local output failed its contract: {0}")]
    Invalid(ContractError),
}

impl LocalError {
    /// The stable reason code (docs/tutor.md, "Reason codes").
    pub fn code(&self) -> &'static str {
        match self {
            LocalError::Blocked(b) => b.code(),
            LocalError::Unavailable { .. } => "local_unavailable",
            LocalError::Invalid(_) => "local_invalid",
        }
    }
}

fn unavailable(why: &'static str) -> LocalError {
    LocalError::Unavailable { why }
}

/// Runs `skill` locally for `activity` with the request context.
pub fn run(
    skill: SkillId,
    activity: Activity,
    ctx: &SkillContext,
) -> Result<ValidatedOutput, LocalError> {
    authorize(skill, activity)?;
    if let LocalSupport::Unavailable(why) = local_support(skill) {
        return Err(unavailable(why));
    }
    let payload = build(skill, ctx)?;
    let out = json!({ "type": output_of(skill).as_str(), "payload": payload, "references": [] });
    validate_value(skill, out, ctx).map_err(LocalError::Invalid)
}

fn scene(ctx: &SkillContext) -> Result<(SceneKind, SceneState), LocalError> {
    let s = ctx
        .data
        .scene
        .as_ref()
        .ok_or(unavailable("no scene in context"))?;
    let kind = SceneKind::from_name(&s.kind).ok_or(unavailable("unknown scene"))?;
    let state = SceneState::new(kind, &s.values).map_err(|_| unavailable("invalid scene"))?;
    Ok((kind, state))
}

fn fmt_num(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == 0.0 { "0".into() } else { format!("{r}") }
}

fn build(skill: SkillId, ctx: &SkillContext) -> Result<Value, LocalError> {
    let d = &ctx.data;
    Ok(match skill {
        SkillId::Diagnose => {
            if d.prerequisites.is_empty() {
                return Err(unavailable("no prerequisites in context"));
            }
            let evidence: Vec<Value> = d
                .attempts
                .iter()
                .filter(|a| d.prerequisites.contains(&a.prerequisite))
                .map(|a| {
                    json!({"prerequisite": a.prerequisite, "attempt": a.id,
                           "status": if a.correct { "known" } else { "gap" }})
                })
                .collect();
            let unknown: Vec<&String> = d
                .prerequisites
                .iter()
                .filter(|p| !d.attempts.iter().any(|a| &a.prerequisite == *p))
                .collect();
            json!({"evidence": evidence, "unknown": unknown, "prerequisites": d.prerequisites})
        }
        SkillId::Curriculum => {
            let c = d
                .constraints
                .ok_or(unavailable("no time constraints in context"))?;
            if d.plan_nodes.is_empty() {
                return Err(unavailable("no plan nodes in context"));
            }
            let budget = plan::budget(&c).map_err(|_| unavailable("invalid constraints"))?;
            // Prerequisites first, keeping the given order among ready nodes.
            let mut ordered: Vec<&crate::context::PlanNodeRef> = Vec::new();
            let mut left: Vec<&crate::context::PlanNodeRef> = d.plan_nodes.iter().collect();
            while !left.is_empty() {
                let ready = left
                    .iter()
                    .position(|n| {
                        n.requires
                            .iter()
                            .all(|r| ordered.iter().any(|o| &o.id == r))
                    })
                    .ok_or(unavailable(
                        "plan nodes have a cycle or a missing prerequisite",
                    ))?;
                ordered.push(left.remove(ready));
            }
            let planned: u32 = ordered.iter().map(|n| n.minutes).sum();
            if planned > budget.study_minutes {
                return Err(unavailable(
                    "the plan does not fit the time; choose a smaller scope",
                ));
            }
            let nodes: Vec<Value> = ordered
                .iter()
                .map(|n| {
                    let template = d
                        .templates
                        .iter()
                        .find(|t| t.skill == n.id)
                        .or(d.templates.first())
                        .map_or(n.id.clone(), |t| t.id.clone());
                    json!({"id": n.id, "prerequisites": n.requires,
                           "objective": format!("Work through {} until a fresh task succeeds.", n.id),
                           "minutes": n.minutes, "template": template,
                           "exit_check": format!("Solve a new {} task without help.", n.id)})
                })
                .collect();
            let goal = if d.goal.trim().is_empty() {
                "Independent work on the goal"
            } else {
                &d.goal
            };
            json!({"goal": goal, "nodes": nodes, "planned_minutes": planned,
                   "reserve_minutes": budget.reserve_minutes,
                   "final_test": "A fresh, unassisted problem that combines every node."})
        }
        SkillId::Question => {
            let q = match scene(ctx) {
                Ok((kind, _)) if !d.attempted => format!(
                    "Before you move {}, what do you predict the readout will be?",
                    kind.params()[0].name
                ),
                Ok((kind, _)) => format!(
                    "Which value of {} did you use, and what did the readout show?",
                    kind.params()[0].name
                ),
                Err(_) if !d.attempted => "What do you predict the answer will be, and why?".into(),
                Err(_) => "Which step of your work are you least sure about?".into(),
            };
            json!({"question": q})
        }
        SkillId::Misconception => {
            let first = ctx.hidden.step_verified.iter().position(|ok| !ok);
            if d.steps.is_empty() {
                json!({"first_mismatch": null, "evidence": "No steps were given.",
                       "next_step": "Write out your steps, one per line."})
            } else if let Some(i) = first {
                json!({"first_mismatch": i + 1,
                       "evidence": format!("Steps before step {} check out; step {} does not.", i + 1, i + 1),
                       "next_step": format!("Redo step {} and compare it with the step before.", i + 1)})
            } else {
                json!({"first_mismatch": null, "evidence": "Every step checks out.",
                       "next_step": "Compare your final line with the question once more."})
            }
        }
        SkillId::Hint => {
            let level = HintLevel::next(d.hints_shown).ok_or(unavailable("no more hint levels"))?;
            let text = match level {
                HintLevel::Attention => match scene(ctx) {
                    Ok((kind, _)) => format!(
                        "Look at {} first. What does it control?",
                        kind.params()[0].name
                    ),
                    Err(_) => "Reread the question and mark the quantity it asks for.".into(),
                },
                HintLevel::Principle => {
                    "Name the rule that links the value you change to the value you read.".into()
                }
                HintLevel::Example => {
                    let (kind, state) = scene(ctx)?;
                    let spec = kind.params()[0];
                    let x = f64::from(spec.min + (spec.max - spec.min) / 4);
                    let y = state.output_at(x).ok_or(unavailable("no example value"))?;
                    let text = format!(
                        "For example, at {} = {} the model gives {}.",
                        spec.name,
                        fmt_num(x),
                        fmt_num(y)
                    );
                    if crate::contract::types_reveal(&text, &ctx.hidden.answers) {
                        return Err(unavailable("every example value would reveal the answer"));
                    }
                    text
                }
                HintLevel::Solution => {
                    if !d.solution_requested {
                        return Err(unavailable("the solution follows a separate confirmation"));
                    }
                    let a = ctx
                        .hidden
                        .answers
                        .first()
                        .ok_or(unavailable("no answer in context"))?;
                    format!("The answer is {a}. Try a fresh variant next.")
                }
            };
            json!({"level": level, "text": text})
        }
        SkillId::Visual => {
            let (kind, _) = scene(ctx)?;
            let var = kind.params()[0].name;
            json!({"scene": kind.name(), "variable": var,
                   "effect": format!("The readout follows {var}."),
                   "prediction": format!("Predict the readout before you move {var}."),
                   "alternative": "table"})
        }
        SkillId::Plot => {
            let (kind, state) = scene(ctx)?;
            let (x, y) = crate::contract::model_units(kind);
            let rows: Vec<[f64; 2]> = state
                .table()
                .into_iter()
                .take(9)
                .map(|(a, b)| [a, b])
                .collect();
            json!({"kind": kind.name(), "params": state.values(),
                   "axis_units": {"x": x, "y": y}, "checkpoints": rows})
        }
        SkillId::Solid => {
            let s = d.solid.ok_or(unavailable("no solid in context"))?;
            serde_json::to_value(s).map_err(|_| unavailable("solid does not serialize"))?
        }
        SkillId::Motion => {
            let t = d.duration_ms.ok_or(unavailable("no duration in context"))?;
            let labels = ["Start", "One quarter", "Half", "Three quarters", "End"];
            let keyframes: Vec<Value> = labels
                .iter()
                .enumerate()
                .map(
                    |(i, l)| json!({"t_ms": if i == 4 { t } else { t / 4 * i as u32 }, "label": l}),
                )
                .collect();
            json!({"duration_ms": t, "keyframes": keyframes, "pause_points": [t / 4]})
        }
        SkillId::Simulation => {
            // The approved formula is the scene of the task; without one there is no model.
            let (kind, state) = scene(ctx)?;
            let spec = kind.params()[0];
            let (lo, hi) = (
                spec.min + (spec.max - spec.min) / 2,
                spec.min + (spec.max - spec.min) * 3 / 4,
            );
            let mut trials = Vec::new();
            for x in [lo, hi] {
                let x = f64::from(x);
                trials.push([x, state.output_at(x).ok_or(unavailable("model undefined"))?]);
            }
            let (iu, ou) = crate::contract::model_units(kind);
            json!({"model": kind.name(), "inputs": [trials[0][0], trials[1][0]],
                   "units": {"x": iu, "y": ou},
                   "assumptions": ["Ideal model, one input varied between two trials."],
                   "trials": trials})
        }
        SkillId::Exercise => {
            let t = d
                .templates
                .iter()
                .find(|t| !d.history.contains(&t.id))
                .ok_or(unavailable("every template was used in this session"))?;
            json!({"template": t.id, "bounds": [], "skill": t.skill})
        }
        SkillId::Exam => {
            if d.objectives.is_empty() {
                return Err(unavailable("no objectives in context"));
            }
            let mut ids: Vec<String> = Vec::new();
            for o in &d.objectives {
                let t = d
                    .templates
                    .iter()
                    .find(|t| &t.skill == o && !t.transfer)
                    .or_else(|| d.templates.iter().find(|t| &t.skill == o))
                    .ok_or(unavailable("an objective has no template"))?;
                if !ids.contains(&t.id) {
                    ids.push(t.id.clone());
                }
            }
            let transfer = d
                .templates
                .iter()
                .find(|t| t.transfer && d.objectives.contains(&t.skill))
                .ok_or(unavailable("no transfer template"))?;
            if !ids.contains(&transfer.id) {
                ids.push(transfer.id.clone());
            }
            json!({"coverage": d.objectives, "template_ids": ids, "transfer": transfer.id})
        }
        SkillId::Review => {
            if d.due.is_empty() {
                return Err(unavailable("nothing is due"));
            }
            // About ten minutes per review task.
            let n = d
                .available_minutes
                .map_or(d.due.len(), |m| (m as usize / 10).clamp(1, d.due.len()));
            let mut templates = Vec::new();
            for s in &d.due[..n] {
                let t = d
                    .templates
                    .iter()
                    .find(|t| &t.skill == s)
                    .ok_or(unavailable("a due skill has no template"))?;
                templates.push(t.id.clone());
            }
            json!({"skill_ids": d.due[..n], "template_ids": templates, "deferred": d.due[n..]})
        }
        SkillId::Sources => {
            if d.excerpts.is_empty() {
                return Err(unavailable("no excerpt attached"));
            }
            let fragments: Vec<Value> = d
                .excerpts
                .iter()
                .filter_map(|e| {
                    let quote = e.text.split_inclusive('.').next()?.trim();
                    (!quote.is_empty())
                        .then(|| json!({"excerpt": e.id, "quote": quote, "page": e.page_from}))
                })
                .collect();
            json!({"fragments": fragments, "claims": [],
                   "gaps": ["The local tutor quotes; it does not interpret."]})
        }
        SkillId::Audit => {
            let core = &ctx.hidden.core_issues;
            let severity = core
                .iter()
                .map(|i| i.severity)
                .max()
                .unwrap_or(Severity::None);
            let issues: Vec<Value> = core
                .iter()
                .map(|i| json!({"code": i.code, "fix": "Fix the value the core reports, then recheck."}))
                .collect();
            json!({"issues": issues, "severity": severity,
                   "retest": "Run the core check again after the fix."})
        }
        SkillId::Lesson
        | SkillId::Adapt
        | SkillId::Teachback
        | SkillId::Transfer
        | SkillId::Language => {
            return Err(unavailable("needs a model"));
        }
    })
}
