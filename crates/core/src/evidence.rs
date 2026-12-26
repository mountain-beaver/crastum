//! Reasoning and confidence on an answer (D-62), and the calibration summary.
//!
//! Every answer can carry the learner's reasoning text and a confidence value. They are
//! evidence about the learner, kept apart from the answer: grading never reads them (the
//! answer digest, the receipt and the scheduler see only the answer), and hosts store
//! them in their own record. Confidence is a whole number from 1 ("guessing") to 5
//! ("certain"). Reasoning is at most [`MAX_REASONING_CHARS`] characters, with no
//! control characters other than the line break.
//!
//! [`calibration`] compares stated confidence with correctness per topic, so a learner
//! can see whether "sure" answers are right more often than "unsure" ones. It reports
//! counts only: no score and no percentage of mastery.

use std::collections::BTreeMap;

use crate::digest::sha256_hex;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Longest reasoning text, in characters.
pub const MAX_REASONING_CHARS: usize = 2000;
/// Lowest confidence ("guessing").
pub const MIN_CONFIDENCE: u8 = 1;
/// Highest confidence ("certain").
pub const MAX_CONFIDENCE: u8 = 5;

/// Why evidence was refused. Nothing is recorded when it is.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum EvidenceError {
    /// The reasoning text is longer than allowed.
    #[error("reasoning longer than {max} characters")]
    ReasoningTooLong {
        /// Limit in characters.
        max: usize,
    },
    /// The reasoning text contains a control character other than a line break.
    #[error("reasoning contains a control character")]
    ReasoningControl,
    /// The confidence is outside 1..=5.
    #[error("confidence {value} is outside {min}..={max}")]
    ConfidenceRange {
        /// The value given.
        value: i64,
        /// Lowest allowed.
        min: u8,
        /// Highest allowed.
        max: u8,
    },
}

/// The learner's reasoning and confidence on one answer. Both are optional; an empty or
/// blank reasoning counts as none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerEvidence {
    /// Why the learner answered so, in their words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
    /// How sure the learner was, 1 (guessing) to 5 (certain).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<i64>,
}

impl AnswerEvidence {
    /// Checks the limits and returns the stored form: blank reasoning dropped, line
    /// breaks as `\n`. `None` when nothing is left.
    pub fn normalized(self) -> Result<Option<AnswerEvidence>, EvidenceError> {
        let reasoning = match self.reasoning {
            None => None,
            Some(text) => {
                let text = text.replace("\r\n", "\n").replace('\r', "\n");
                if text.chars().count() > MAX_REASONING_CHARS {
                    return Err(EvidenceError::ReasoningTooLong {
                        max: MAX_REASONING_CHARS,
                    });
                }
                if text.chars().any(|c| c.is_control() && c != '\n') {
                    return Err(EvidenceError::ReasoningControl);
                }
                (!text.trim().is_empty()).then_some(text)
            }
        };
        if let Some(c) = self.confidence
            && !(i64::from(MIN_CONFIDENCE)..=i64::from(MAX_CONFIDENCE)).contains(&c)
        {
            return Err(EvidenceError::ConfidenceRange {
                value: c,
                min: MIN_CONFIDENCE,
                max: MAX_CONFIDENCE,
            });
        }
        let e = AnswerEvidence {
            reasoning,
            confidence: self.confidence,
        };
        Ok((!e.is_empty()).then_some(e))
    }

    /// Neither reasoning nor confidence.
    pub fn is_empty(&self) -> bool {
        self.reasoning.is_none() && self.confidence.is_none()
    }

    /// SHA-256 of the compact JSON, for idempotent replays (same event, same evidence).
    pub fn digest(&self) -> String {
        sha256_hex(serde_json::to_string(self).unwrap_or_default().as_bytes())
    }
}

/// Digest of optional evidence: `""` when there is none.
pub fn evidence_digest(e: Option<&AnswerEvidence>) -> String {
    e.map(AnswerEvidence::digest).unwrap_or_default()
}

/// One graded answer with a stated confidence, for [`calibration`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationRecord {
    /// Topic (pack identifier).
    pub topic: String,
    /// Stated confidence, 1..=5. Records outside are ignored.
    pub confidence: i64,
    /// Whether the answer was correct.
    pub correct: bool,
}

/// Answers at one confidence level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelCount {
    /// Confidence level, 1..=5.
    pub confidence: u8,
    /// Answers given with it.
    pub answered: u32,
    /// Of those, correct.
    pub correct: u32,
}

/// Calibration of one topic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopicCalibration {
    /// Topic (pack identifier).
    pub topic: String,
    /// Answers with a confidence.
    pub answered: u32,
    /// Of those, correct.
    pub correct: u32,
    /// Counts per level, 1 to 5 (levels without answers included).
    pub levels: Vec<LevelCount>,
    /// Wrong answers given with confidence 4 or 5.
    pub sure_but_wrong: u32,
    /// Correct answers given with confidence 1 or 2.
    pub unsure_but_right: u32,
    /// Mean stated confidence, 1..=5.
    pub mean_confidence: f64,
}

/// Confidence against correctness per topic, topics in name order. Only answers whose
/// correctness the learner has been shown belong here: hosts leave out exam answers that
/// are still withheld.
pub fn calibration(records: &[CalibrationRecord]) -> Vec<TopicCalibration> {
    let mut by_topic: BTreeMap<&str, [LevelCount; 5]> = BTreeMap::new();
    for r in records {
        let Ok(level) = u8::try_from(r.confidence) else {
            continue;
        };
        if !(MIN_CONFIDENCE..=MAX_CONFIDENCE).contains(&level) {
            continue;
        }
        let levels = by_topic.entry(&r.topic).or_insert_with(|| {
            [1, 2, 3, 4, 5].map(|c| LevelCount {
                confidence: c,
                answered: 0,
                correct: 0,
            })
        });
        let l = &mut levels[usize::from(level - 1)];
        l.answered += 1;
        l.correct += u32::from(r.correct);
    }
    by_topic
        .into_iter()
        .map(|(topic, levels)| {
            let answered: u32 = levels.iter().map(|l| l.answered).sum();
            let correct: u32 = levels.iter().map(|l| l.correct).sum();
            let weighted: u32 = levels
                .iter()
                .map(|l| u32::from(l.confidence) * l.answered)
                .sum();
            TopicCalibration {
                topic: topic.to_owned(),
                answered,
                correct,
                sure_but_wrong: levels[3..].iter().map(|l| l.answered - l.correct).sum(),
                unsure_but_right: levels[..2].iter().map(|l| l.correct).sum(),
                mean_confidence: if answered == 0 {
                    0.0
                } else {
                    f64::from(weighted) / f64::from(answered)
                },
                levels: levels.to_vec(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(reasoning: Option<&str>, confidence: Option<i64>) -> AnswerEvidence {
        AnswerEvidence {
            reasoning: reasoning.map(str::to_owned),
            confidence,
        }
    }

    #[test]
    fn limits_and_normal_form() {
        assert_eq!(ev(None, None).normalized(), Ok(None));
        assert_eq!(ev(Some("  \n "), None).normalized(), Ok(None));
        assert_eq!(
            ev(Some("a\r\nb"), Some(3)).normalized(),
            Ok(Some(ev(Some("a\nb"), Some(3))))
        );
        assert_eq!(
            ev(Some("tab\there"), None).normalized(),
            Err(EvidenceError::ReasoningControl)
        );
        assert_eq!(
            ev(Some("bell\u{7}"), None).normalized(),
            Err(EvidenceError::ReasoningControl)
        );
        let long = "x".repeat(MAX_REASONING_CHARS + 1);
        assert!(matches!(
            ev(Some(&long), None).normalized(),
            Err(EvidenceError::ReasoningTooLong { .. })
        ));
        let edge = "é".repeat(MAX_REASONING_CHARS);
        assert!(ev(Some(&edge), None).normalized().is_ok());
        for bad in [0, 6, -1, i64::MAX] {
            assert!(matches!(
                ev(None, Some(bad)).normalized(),
                Err(EvidenceError::ConfidenceRange { .. })
            ));
        }
        assert!(serde_json::from_str::<AnswerEvidence>(r#"{"confidence":3,"score":1}"#).is_err());
    }

    #[test]
    fn digest_tells_evidence_apart() {
        assert_eq!(evidence_digest(None), "");
        let a = ev(Some("height"), Some(4));
        assert_eq!(a.digest(), a.clone().digest());
        assert_ne!(a.digest(), ev(Some("height"), Some(5)).digest());
    }

    #[test]
    fn calibration_counts_per_topic_and_level() {
        let r = |topic: &str, confidence, correct| CalibrationRecord {
            topic: topic.into(),
            confidence,
            correct,
        };
        let c = calibration(&[
            r("atlas.sine", 5, true),
            r("atlas.sine", 5, false),
            r("atlas.sine", 1, true),
            r("atlas.sine", 3, false),
            r("atlas.ohm", 2, false),
            r("atlas.ohm", 9, true),
        ]);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].topic, "atlas.ohm");
        assert_eq!((c[0].answered, c[0].correct), (1, 0));
        let sine = &c[1];
        assert_eq!((sine.answered, sine.correct), (4, 2));
        assert_eq!(sine.sure_but_wrong, 1);
        assert_eq!(sine.unsure_but_right, 1);
        assert_eq!(
            sine.levels[4],
            LevelCount {
                confidence: 5,
                answered: 2,
                correct: 1
            }
        );
        assert!((sine.mean_confidence - 3.5).abs() < 1e-12);
        assert!(calibration(&[]).is_empty());
    }
}
