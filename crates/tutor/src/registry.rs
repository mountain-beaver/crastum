//! The twenty skill cards and their routes, derived at build time from the single checked
//! source in `reference/skills/` (HARNESS.md: "a native build must derive the catalog from
//! one checked source at build time").
//!
//! A skill is content for Atlas: a short instruction with a known input, output type,
//! example and acceptance check. Its presence does not start a model.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Registry text, embedded from the reference bundle.
pub const REGISTRY_JSON: &str = include_str!("../../../reference/skills/registry.json");
/// Routes text (flows and minimum payload keys), embedded from the reference bundle.
pub const ROUTES_JSON: &str = include_str!("../../../reference/skills/routes.json");

macro_rules! ids {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident = $s:literal,)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum $name {
            $($(#[$vm])* #[serde(rename = $s)] $v,)*
        }
        impl $name {
            /// Every value, in registry order.
            pub const ALL: &'static [$name] = &[$($name::$v,)*];
            /// The wire name.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$v => $s,)* }
            }
            /// Looks a value up by its wire name.
            pub fn parse(s: &str) -> Option<$name> {
                match s { $($s => Some($name::$v),)* _ => None }
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.as_str()) }
        }
    };
}

ids! {
    /// The twenty skills of the registry.
    SkillId {
        /// Placement check.
        Diagnose = "diagnose",
        /// Curriculum planner.
        Curriculum = "curriculum",
        /// Lesson designer.
        Lesson = "lesson",
        /// Plan adjustment.
        Adapt = "adapt",
        /// Guided questions.
        Question = "question",
        /// Error analysis.
        Misconception = "misconception",
        /// Progressive hints.
        Hint = "hint",
        /// Teach it back.
        Teachback = "teachback",
        /// Interactive design.
        Visual = "visual",
        /// Math plots.
        Plot = "plot",
        /// 3D geometry.
        Solid = "solid",
        /// Motion design.
        Motion = "motion",
        /// Physics models.
        Simulation = "simulation",
        /// Exercise variants.
        Exercise = "exercise",
        /// Exam builder.
        Exam = "exam",
        /// Spaced review.
        Review = "review",
        /// Project challenges.
        Transfer = "transfer",
        /// Source mapping.
        Sources = "sources",
        /// Lesson review.
        Audit = "audit",
        /// Technical language.
        Language = "language",
    }
}

ids! {
    /// Output types: the `type` a skill output must carry.
    OutputType {
        /// `diagnose`.
        Diagnosis = "diagnosis",
        /// `curriculum`.
        Curriculum = "curriculum",
        /// `lesson`.
        Lesson = "lesson",
        /// `adapt`.
        PlanPatch = "plan_patch",
        /// `question`.
        TutorTurn = "tutor_turn",
        /// `misconception`.
        Feedback = "feedback",
        /// `hint`.
        Hint = "hint",
        /// `teachback`.
        RubricFeedback = "rubric_feedback",
        /// `visual`.
        ScenePlan = "scene_plan",
        /// `plot`.
        Scene2d = "scene_2d",
        /// `solid`.
        Scene3d = "scene_3d",
        /// `motion`.
        Timeline = "timeline",
        /// `simulation`.
        Experiment = "experiment",
        /// `exercise`.
        ExerciseSpec = "exercise_spec",
        /// `exam`.
        ExamBlueprint = "exam_blueprint",
        /// `review`.
        ReviewSet = "review_set",
        /// `transfer`.
        ProjectBrief = "project_brief",
        /// `sources`.
        SourceMap = "source_map",
        /// `audit`.
        AuditReport = "audit_report",
        /// `language`.
        Translation = "translation",
    }
}

/// Skill group (HARNESS.md table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// diagnose, curriculum, lesson, adapt.
    Planning,
    /// question, misconception, hint, teachback.
    Coaching,
    /// visual, plot, solid, motion, simulation.
    Presentation,
    /// exercise, exam, review, transfer.
    Assessment,
    /// sources, audit, language.
    Evidence,
}

/// One skill card as in `registry.json`. Unknown keys are refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillCard {
    /// Group number `"0"`..`"4"`.
    pub group: String,
    /// Skill ID.
    pub id: SkillId,
    /// Display name.
    pub name: String,
    /// One-line purpose.
    pub purpose: String,
    /// When the skill is used.
    pub trigger: String,
    /// What it needs.
    pub input: String,
    /// The shipped instruction (a learner may override it, see [`InstructionOverride`]).
    pub instruction: String,
    /// Output type.
    pub output: OutputType,
    /// Example.
    pub example: String,
    /// Acceptance check.
    pub check: String,
    /// Sample output text.
    pub sample_output: String,
}

impl SkillCard {
    /// The group of the card.
    pub fn group(&self) -> Group {
        match self.group.as_str() {
            "0" => Group::Planning,
            "1" => Group::Coaching,
            "2" => Group::Presentation,
            "3" => Group::Assessment,
            _ => Group::Evidence,
        }
    }
}

/// `routes.json`: flows and minimum payload keys per output type.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Routes {
    /// Ordered skill IDs per flow.
    pub flows: BTreeMap<String, Vec<SkillId>>,
    /// Minimum payload keys per output type.
    pub payload: BTreeMap<OutputType, Vec<String>>,
}

/// Why the embedded registry is not usable. Only a broken build can produce it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryError {
    /// The JSON did not parse.
    #[error("registry does not parse: {0}")]
    Parse(String),
    /// A structural rule failed.
    #[error("registry rule failed: {0}")]
    Rule(String),
}

/// The checked catalog of skills and routes.
#[derive(Debug, Clone)]
pub struct Registry {
    cards: Vec<SkillCard>,
    routes: Routes,
}

impl Registry {
    /// Parses and checks a registry and routes pair.
    pub fn parse(registry: &str, routes: &str) -> Result<Registry, RegistryError> {
        let cards: Vec<SkillCard> =
            serde_json::from_str(registry).map_err(|e| RegistryError::Parse(e.to_string()))?;
        let routes: Routes =
            serde_json::from_str(routes).map_err(|e| RegistryError::Parse(e.to_string()))?;
        if cards.len() != SkillId::ALL.len() {
            return Err(RegistryError::Rule(format!(
                "{} cards, expected 20",
                cards.len()
            )));
        }
        for (card, id) in cards.iter().zip(SkillId::ALL) {
            if card.id != *id {
                return Err(RegistryError::Rule(format!(
                    "card order: {} at {}",
                    card.id, id
                )));
            }
            if card.output != output_of(*id) {
                return Err(RegistryError::Rule(format!(
                    "{}: output {}",
                    id, card.output
                )));
            }
            if !routes.payload.contains_key(&card.output) {
                return Err(RegistryError::Rule(format!(
                    "{}: no payload keys",
                    card.output
                )));
            }
        }
        for key in ["solo", "during_exam"] {
            if routes.flows.get(key).is_none_or(|f| !f.is_empty()) {
                return Err(RegistryError::Rule(format!(
                    "flow {key} must exist and be empty"
                )));
            }
        }
        Ok(Registry { cards, routes })
    }

    /// The registry built into this binary.
    pub fn builtin() -> Registry {
        // The embedded files are checked by tests and the gate; a failure is a build defect.
        match Registry::parse(REGISTRY_JSON, ROUTES_JSON) {
            Ok(r) => r,
            Err(e) => panic!("embedded skill registry is invalid: {e}"),
        }
    }

    /// Every card, in registry order.
    pub fn cards(&self) -> &[SkillCard] {
        &self.cards
    }

    /// The card of a skill.
    pub fn card(&self, id: SkillId) -> &SkillCard {
        // Parse checked that card i has id ALL[i].
        let i = SkillId::ALL.iter().position(|s| *s == id).unwrap_or(0);
        &self.cards[i]
    }

    /// The routes.
    pub fn routes(&self) -> &Routes {
        &self.routes
    }

    /// The ordered skills of a flow, `None` for an unknown flow.
    pub fn flow(&self, name: &str) -> Option<&[SkillId]> {
        self.routes.flows.get(name).map(Vec::as_slice)
    }

    /// The minimum payload keys of an output type.
    pub fn payload_keys(&self, t: OutputType) -> &[String] {
        self.routes
            .payload
            .get(&t)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

/// The output type each skill must return (locked; not editable).
pub fn output_of(id: SkillId) -> OutputType {
    match id {
        SkillId::Diagnose => OutputType::Diagnosis,
        SkillId::Curriculum => OutputType::Curriculum,
        SkillId::Lesson => OutputType::Lesson,
        SkillId::Adapt => OutputType::PlanPatch,
        SkillId::Question => OutputType::TutorTurn,
        SkillId::Misconception => OutputType::Feedback,
        SkillId::Hint => OutputType::Hint,
        SkillId::Teachback => OutputType::RubricFeedback,
        SkillId::Visual => OutputType::ScenePlan,
        SkillId::Plot => OutputType::Scene2d,
        SkillId::Solid => OutputType::Scene3d,
        SkillId::Motion => OutputType::Timeline,
        SkillId::Simulation => OutputType::Experiment,
        SkillId::Exercise => OutputType::ExerciseSpec,
        SkillId::Exam => OutputType::ExamBlueprint,
        SkillId::Review => OutputType::ReviewSet,
        SkillId::Transfer => OutputType::ProjectBrief,
        SkillId::Sources => OutputType::SourceMap,
        SkillId::Audit => OutputType::AuditReport,
        SkillId::Language => OutputType::Translation,
    }
}

/// Maximum length of an instruction override, in bytes.
pub const MAX_INSTRUCTION_BYTES: usize = 4096;

/// A learner's replacement for a card's `instruction` (LearnHarness research: editable
/// prompts with locked validators). Only the instruction text changes: the output type,
/// the contract, the validators and mode gating stay as shipped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionOverride {
    /// Skill whose instruction is replaced.
    pub skill: SkillId,
    /// New instruction text.
    pub text: String,
}

/// Why an instruction override is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum OverrideError {
    /// Empty or only whitespace.
    #[error("instruction is empty")]
    Empty,
    /// Longer than [`MAX_INSTRUCTION_BYTES`].
    #[error("instruction is longer than {max} bytes")]
    TooLong {
        /// The limit.
        max: usize,
    },
    /// Contains a control character other than newline or tab.
    #[error("instruction contains a control character")]
    ControlCharacter,
}

/// One line of an instruction diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "op", content = "text", rename_all = "snake_case")]
pub enum DiffLine {
    /// Line in both.
    Same(String),
    /// Line only in the shipped default.
    Removed(String),
    /// Line only in the override.
    Added(String),
}

impl InstructionOverride {
    /// Checks the text.
    pub fn check(&self) -> Result<(), OverrideError> {
        if self.text.trim().is_empty() {
            return Err(OverrideError::Empty);
        }
        if self.text.len() > MAX_INSTRUCTION_BYTES {
            return Err(OverrideError::TooLong {
                max: MAX_INSTRUCTION_BYTES,
            });
        }
        if self
            .text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
        {
            return Err(OverrideError::ControlCharacter);
        }
        Ok(())
    }

    /// Line diff against the shipped default (longest common subsequence of lines).
    pub fn diff(&self, registry: &Registry) -> Vec<DiffLine> {
        line_diff(&registry.card(self.skill).instruction, &self.text)
    }
}

fn line_diff(a: &str, b: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = a.lines().collect();
    let b: Vec<&str> = b.lines().collect();
    let (n, m) = (a.len(), b.len());
    let mut lcs = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            out.push(DiffLine::Same(a[i].to_string()));
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            out.push(DiffLine::Added(b[j].to_string()));
            j += 1;
        } else {
            out.push(DiffLine::Removed(a[i].to_string()));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_registry_has_twenty_cards_and_empty_exam_routes() {
        let r = Registry::builtin();
        assert_eq!(r.cards().len(), 20);
        assert_eq!(r.flow("solo"), Some(&[][..]));
        assert_eq!(r.flow("during_exam"), Some(&[][..]));
        assert_eq!(r.card(SkillId::Solid).output, OutputType::Scene3d);
        assert_eq!(r.payload_keys(OutputType::Hint), ["level", "text"]);
    }

    #[test]
    fn every_skill_is_routed_somewhere() {
        let r = Registry::builtin();
        for id in SkillId::ALL {
            assert!(
                r.routes().flows.values().any(|f| f.contains(id)),
                "{id} not in any flow"
            );
        }
    }

    #[test]
    fn override_checks_and_diff() {
        let r = Registry::builtin();
        let o = InstructionOverride {
            skill: SkillId::Hint,
            text: "Give one short hint.".into(),
        };
        assert_eq!(o.check(), Ok(()));
        let d = o.diff(&r);
        assert!(d.contains(&DiffLine::Added("Give one short hint.".into())));
        assert!(matches!(d[0], DiffLine::Removed(_) | DiffLine::Added(_)));
        let bad = InstructionOverride {
            skill: SkillId::Hint,
            text: "a\u{7}".into(),
        };
        assert_eq!(bad.check(), Err(OverrideError::ControlCharacter));
        let long = InstructionOverride {
            skill: SkillId::Hint,
            text: "x".repeat(MAX_INSTRUCTION_BYTES + 1),
        };
        assert!(matches!(long.check(), Err(OverrideError::TooLong { .. })));
        assert_eq!(
            line_diff("a\nb", "a\nb"),
            vec![DiffLine::Same("a".into()), DiffLine::Same("b".into())]
        );
    }

    #[test]
    fn wrong_registry_is_refused() {
        let mut cards: Vec<serde_json::Value> = serde_json::from_str(REGISTRY_JSON).unwrap();
        cards[6]["output"] = "lesson".into();
        let text = serde_json::to_string(&cards).unwrap();
        assert!(matches!(
            Registry::parse(&text, ROUTES_JSON),
            Err(RegistryError::Rule(_))
        ));
        cards.pop();
        let text = serde_json::to_string(&cards).unwrap();
        assert!(Registry::parse(&text, ROUTES_JSON).is_err());
    }
}
