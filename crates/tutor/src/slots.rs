//! Model slots (D-65): the learner binds a destination to each of three slots, and every
//! skill asks for one slot. An unbound slot is refused, never silently replaced by another
//! provider (LearnHarness research row "provider setup").

use serde::{Deserialize, Serialize};

use crate::consent::{Destination, DestinationError, ProviderKind};
use crate::local::{LocalSupport, local_support};
use crate::registry::SkillId;

/// A model slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    /// Planning, design and review: curricula, lessons, plan changes, projects, audits.
    Strong,
    /// Short coaching turns, variants and translation.
    Cheap,
    /// Requests that carry an image (a figure from imported material).
    Vision,
}

/// The slot a skill uses. A request with an image always uses the vision slot.
pub fn slot_for(skill: SkillId, has_image: bool) -> Slot {
    if has_image {
        return Slot::Vision;
    }
    match skill {
        SkillId::Diagnose
        | SkillId::Curriculum
        | SkillId::Lesson
        | SkillId::Adapt
        | SkillId::Visual
        | SkillId::Solid
        | SkillId::Motion
        | SkillId::Simulation
        | SkillId::Exam
        | SkillId::Transfer
        | SkillId::Sources
        | SkillId::Audit => Slot::Strong,
        SkillId::Question
        | SkillId::Misconception
        | SkillId::Hint
        | SkillId::Teachback
        | SkillId::Plot
        | SkillId::Exercise
        | SkillId::Review
        | SkillId::Language => Slot::Cheap,
    }
}

/// The learner's slot bindings. Session settings; no credentials live here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSlots {
    /// Strong slot.
    pub strong: Option<Destination>,
    /// Cheap slot.
    pub cheap: Option<Destination>,
    /// Vision slot.
    pub vision: Option<Destination>,
}

/// Why no destination is available.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum SlotError {
    /// The slot has no binding; the request is refused rather than sent elsewhere.
    #[error("the {slot:?} slot has no model")]
    Unbound {
        /// The slot.
        slot: Slot,
    },
    /// The binding is not a valid destination.
    #[error(transparent)]
    Destination(#[from] DestinationError),
}

impl SlotError {
    /// The stable reason code (docs/tutor.md, "Reason codes"): an unbound slot is
    /// `needs_model`.
    pub fn code(&self) -> &'static str {
        match self {
            SlotError::Unbound { .. } => "needs_model",
            SlotError::Destination(d) => d.code(),
        }
    }
}

impl ModelSlots {
    /// The destination of a slot.
    pub fn get(&self, slot: Slot) -> Option<&Destination> {
        match slot {
            Slot::Strong => self.strong.as_ref(),
            Slot::Cheap => self.cheap.as_ref(),
            Slot::Vision => self.vision.as_ref(),
        }
    }

    /// Binds a slot after checking the destination.
    pub fn bind(&mut self, slot: Slot, d: Destination) -> Result<(), SlotError> {
        d.check()?;
        match slot {
            Slot::Strong => self.strong = Some(d),
            Slot::Cheap => self.cheap = Some(d),
            Slot::Vision => self.vision = Some(d),
        }
        Ok(())
    }

    /// The destination for a skill, or a refusal.
    pub fn destination_for(
        &self,
        skill: SkillId,
        has_image: bool,
    ) -> Result<&Destination, SlotError> {
        let slot = slot_for(skill, has_image);
        self.get(slot).ok_or(SlotError::Unbound { slot })
    }
}

/// Where a skill's data would go: the per-skill network label of the privacy page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NetworkLabel {
    /// Answered on this device by the local tutor.
    OnDevice,
    /// A model on this computer (Ollama or a loopback endpoint).
    ThisComputer {
        /// Host or program.
        destination: String,
    },
    /// Leaves the device after consent.
    LeavesDevice {
        /// Host or program.
        destination: String,
        /// Plain-language data path.
        data_path: &'static str,
    },
    /// Neither the local tutor nor a bound slot can answer.
    Unavailable,
}

/// The network label of a skill under the current slots.
pub fn network_label(skill: SkillId, slots: &ModelSlots) -> NetworkLabel {
    match slots.destination_for(skill, false) {
        Ok(d) => {
            let local = d.provider == ProviderKind::Ollama
                || (!d.provider.is_cli()
                    && crate::consent::parse_endpoint(&d.endpoint).is_ok_and(|e| e.is_loopback()));
            if local {
                NetworkLabel::ThisComputer {
                    destination: d.label(),
                }
            } else {
                NetworkLabel::LeavesDevice {
                    destination: d.label(),
                    data_path: d.provider.data_path(),
                }
            }
        }
        Err(_) if local_support(skill) == LocalSupport::Available => NetworkLabel::OnDevice,
        Err(_) => NetworkLabel::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbound_slot_is_refused_not_switched() {
        let mut s = ModelSlots::default();
        s.bind(
            Slot::Cheap,
            Destination {
                provider: ProviderKind::Ollama,
                endpoint: "http://127.0.0.1:11434".into(),
                model: "qwen2.5:7b".into(),
                args: Vec::new(),
                effort: None,
            },
        )
        .unwrap();
        assert!(s.destination_for(SkillId::Hint, false).is_ok());
        assert_eq!(
            s.destination_for(SkillId::Curriculum, false),
            Err(SlotError::Unbound { slot: Slot::Strong })
        );
        assert_eq!(
            s.destination_for(SkillId::Hint, true),
            Err(SlotError::Unbound { slot: Slot::Vision })
        );
        assert!(matches!(
            network_label(SkillId::Hint, &s),
            NetworkLabel::ThisComputer { .. }
        ));
        assert_eq!(
            network_label(SkillId::Curriculum, &s),
            NetworkLabel::OnDevice
        );
        assert_eq!(
            network_label(SkillId::Lesson, &s),
            NetworkLabel::Unavailable
        );
        assert!(
            s.bind(
                Slot::Strong,
                Destination {
                    provider: ProviderKind::Ollama,
                    endpoint: "http://10.0.0.2:11434".into(),
                    model: "x".into(),
                    args: Vec::new(),
                    effort: None,
                }
            )
            .is_err()
        );
    }

    #[test]
    fn images_use_the_vision_slot_and_tutoring_the_cheap_one() {
        assert_eq!(slot_for(SkillId::Hint, true), Slot::Vision);
        assert_eq!(slot_for(SkillId::Hint, false), Slot::Cheap);
        assert_eq!(slot_for(SkillId::Audit, false), Slot::Strong);
        // Every skill has a slot.
        for s in SkillId::ALL {
            let _ = slot_for(*s, false);
        }
    }
}
