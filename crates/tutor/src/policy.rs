//! Step 1 of the request lifecycle (HARNESS.md): authorize by mode before any context is
//! built. Solo, review and exam tasks and any running assessment have empty routes; this
//! holds for the local tutor and for direct host commands alike.

use atlas_core::model::Mode;
use serde::{Deserialize, Serialize};

use crate::registry::SkillId;

/// What the learner is doing when a skill is requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "mode", rename_all = "snake_case")]
pub enum Activity {
    /// No task or assessment is open: planning, library, lesson design, preparing an exam.
    Browsing,
    /// A task session in a mode.
    Task(Mode),
    /// A quick check, placement, exam, review or delayed-transfer run that has not finished.
    /// Help is locked until it finishes (atlas-core `assessment`).
    Assessment,
}

/// Why a skill may not run now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Blocked {
    /// The task mode allows no tutor (solo, review, exam).
    #[error("the {mode:?} mode allows no tutor")]
    ModeForbidsTutor {
        /// The mode.
        mode: Mode,
    },
    /// The task mode allows no hints.
    #[error("the {mode:?} mode allows no hints")]
    ModeForbidsHints {
        /// The mode.
        mode: Mode,
    },
    /// An assessment is running.
    #[error("help is locked while an assessment runs")]
    AssessmentRunning,
}

impl Blocked {
    /// The stable reason code the UI maps to a learner-facing text (docs/tutor.md,
    /// "Reason codes").
    pub fn code(&self) -> &'static str {
        match self {
            Blocked::ModeForbidsTutor { .. } => "blocked_mode_tutor",
            Blocked::ModeForbidsHints { .. } => "blocked_mode_hints",
            Blocked::AssessmentRunning => "blocked_assessment",
        }
    }
}

/// Checks that `skill` may run during `activity`. Called before any context is built.
pub fn authorize(skill: SkillId, activity: Activity) -> Result<(), Blocked> {
    match activity {
        Activity::Browsing => Ok(()),
        Activity::Assessment => Err(Blocked::AssessmentRunning),
        Activity::Task(mode) => {
            let policy = mode.policy();
            if !policy.tutor {
                return Err(Blocked::ModeForbidsTutor { mode });
            }
            if skill == SkillId::Hint && !policy.hints {
                return Err(Blocked::ModeForbidsHints { mode });
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exam_solo_review_and_assessments_block_every_skill() {
        for skill in SkillId::ALL {
            for mode in [Mode::Exam, Mode::Solo, Mode::Review] {
                assert_eq!(
                    authorize(*skill, Activity::Task(mode)),
                    Err(Blocked::ModeForbidsTutor { mode })
                );
            }
            assert_eq!(
                authorize(*skill, Activity::Assessment),
                Err(Blocked::AssessmentRunning)
            );
            assert_eq!(authorize(*skill, Activity::Task(Mode::Guided)), Ok(()));
            assert_eq!(authorize(*skill, Activity::Browsing), Ok(()));
        }
    }

    #[test]
    fn every_mode_allows_all_skills_or_none() {
        // The rule follows the core's assistance policy, never a per-skill exception.
        for mode in [Mode::Guided, Mode::Solo, Mode::Review, Mode::Exam] {
            let allowed = SkillId::ALL
                .iter()
                .filter(|s| authorize(**s, Activity::Task(mode)).is_ok())
                .count();
            let expected = if mode.policy().tutor {
                SkillId::ALL.len()
            } else {
                0
            };
            assert_eq!(allowed, expected, "{mode:?}");
        }
    }

    #[test]
    fn blocked_reasons_serialize_for_the_view() {
        let v = serde_json::to_value(Blocked::ModeForbidsTutor { mode: Mode::Exam }).unwrap();
        assert_eq!(v["reason"], "mode_forbids_tutor");
        let v = serde_json::to_value(Blocked::AssessmentRunning).unwrap();
        assert_eq!(v["reason"], "assessment_running");
    }
}
