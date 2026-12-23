//! Shared vocabulary: typed identifiers, injected time, revisions, learning modes and
//! the assistance policy that each mode implies.
//!
//! Identifiers are opaque strings chosen by the caller (the host or the web adapter).
//! The core never invents an identifier and never reads a clock: every operation that
//! needs one takes it as an argument.

use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

/// Longest accepted identifier, in bytes.
pub const MAX_ID_LEN: usize = 64;

/// Why a string is not a valid identifier.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum IdError {
    /// The identifier is empty.
    #[error("identifier is empty")]
    Empty,
    /// The identifier is longer than [`MAX_ID_LEN`] bytes.
    #[error("identifier has {len} bytes, more than {max}")]
    TooLong {
        /// Actual length in bytes.
        len: usize,
        /// Maximum length in bytes.
        max: usize,
    },
    /// The identifier contains a character outside `A-Z a-z 0-9 . _ -`.
    #[error("identifier contains {ch:?} at byte {at}; allowed are A-Z, a-z, 0-9, '.', '_' and '-'")]
    InvalidChar {
        /// The offending character.
        ch: char,
        /// Byte offset of the character.
        at: usize,
    },
}

/// Checks the identifier rules shared by every ID type.
pub fn check_id(s: &str) -> Result<(), IdError> {
    if s.is_empty() {
        return Err(IdError::Empty);
    }
    if s.len() > MAX_ID_LEN {
        return Err(IdError::TooLong {
            len: s.len(),
            max: MAX_ID_LEN,
        });
    }
    if let Some((at, ch)) = s
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
    {
        return Err(IdError::InvalidChar { ch, at });
    }
    Ok(())
}

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        ///
        /// Opaque, 1 to 64 bytes of `A-Z a-z 0-9 . _ -`. Serialized as a plain JSON string.
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Validates and wraps an identifier.
            pub fn new(s: impl Into<String>) -> Result<Self, IdError> {
                let s = s.into();
                check_id(&s)?;
                Ok(Self(s))
            }

            /// The identifier as a string slice.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = IdError;
            fn try_from(s: String) -> Result<Self, IdError> {
                Self::new(s)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> String {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

id_type!(
    /// Identifier of a lesson pack, for example `atlas.quadratic`.
    PackId
);
id_type!(
    /// Identifier of a task inside a pack, for example `shift`.
    TaskId
);
id_type!(
    /// Identifier of a learning session (one task in one mode with one seed).
    SessionId
);
id_type!(
    /// Identifier of an immutable attempt, assigned by the host when it commits one.
    AttemptId
);
id_type!(
    /// Client-chosen identifier of one submission. Replays with the same event and the
    /// same answer return the original receipt; a different answer is a conflict.
    ClientEventId
);
id_type!(
    /// Identifier of one port request; also the correlation ID of its response.
    RequestId
);
id_type!(
    /// Identifier of an assessment run (exam, quick check, review or delayed transfer).
    RunId
);
id_type!(
    /// Identifier of a node in a study plan (usually a topic or task).
    NodeId
);

/// A point in time as UTC milliseconds since 1970-01-01, always supplied by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UtcMillis(pub i64);

impl UtcMillis {
    /// This time plus `ms` milliseconds, saturating at the numeric limits.
    pub fn plus_millis(self, ms: i64) -> UtcMillis {
        UtcMillis(self.0.saturating_add(ms))
    }
}

/// Revision of an immutable pack. Starts at 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Revision(pub u32);

/// How a learning session runs. Stored in `session.mode` (reference `002.sql`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Hints and the tutor are available; feedback is immediate.
    Guided,
    /// No new hints and no tutor; feedback is immediate.
    Solo,
    /// A due review: no hints and no tutor; feedback is immediate.
    Review,
    /// An exam item: no hints, no tutor, one answer, feedback only after the run finishes.
    Exam,
}

/// The attempt category stored in `attempt.mode` (reference `001.sql`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptMode {
    /// Guided and solo sessions.
    Practice,
    /// Exam items. Always zero hints.
    Exam,
    /// Due reviews.
    Review,
}

/// When the learner sees whether an answer was correct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackTiming {
    /// Right after each submission.
    Immediate,
    /// Only after the whole assessment run has finished.
    AfterFinish,
}

/// What help a mode allows. The single source of these rules for every host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistancePolicy {
    /// Hints may be requested.
    pub hints: bool,
    /// The tutor (local or model) may be asked. Its model route is empty otherwise.
    pub tutor: bool,
    /// More than one submission is allowed.
    pub retries: bool,
    /// When correctness is shown.
    pub feedback: FeedbackTiming,
}

impl Mode {
    /// The attempt category recorded for this mode.
    pub fn attempt_mode(self) -> AttemptMode {
        match self {
            Mode::Guided | Mode::Solo => AttemptMode::Practice,
            Mode::Review => AttemptMode::Review,
            Mode::Exam => AttemptMode::Exam,
        }
    }

    /// The help rules for this mode.
    pub fn policy(self) -> AssistancePolicy {
        match self {
            Mode::Guided => AssistancePolicy {
                hints: true,
                tutor: true,
                retries: true,
                feedback: FeedbackTiming::Immediate,
            },
            Mode::Solo | Mode::Review => AssistancePolicy {
                hints: false,
                tutor: false,
                retries: true,
                feedback: FeedbackTiming::Immediate,
            },
            Mode::Exam => AssistancePolicy {
                hints: false,
                tutor: false,
                retries: false,
                feedback: FeedbackTiming::AfterFinish,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_rules() {
        assert!(PackId::new("atlas.quadratic").is_ok());
        assert_eq!(TaskId::new(""), Err(IdError::Empty));
        assert_eq!(
            TaskId::new("a b"),
            Err(IdError::InvalidChar { ch: ' ', at: 1 })
        );
        assert_eq!(
            TaskId::new("x".repeat(65)),
            Err(IdError::TooLong { len: 65, max: 64 })
        );
        assert!(TaskId::new("x".repeat(64)).is_ok());
        assert!(TaskId::new("é").is_err());
    }

    #[test]
    fn ids_serialize_as_strings_and_reject_bad_input() {
        let id: SessionId = serde_json::from_str("\"s3\"").expect("valid");
        assert_eq!(serde_json::to_string(&id).expect("ser"), "\"s3\"");
        assert!(serde_json::from_str::<SessionId>("\"<script>\"").is_err());
    }

    #[test]
    fn exam_and_solo_allow_no_help() {
        for mode in [Mode::Solo, Mode::Review, Mode::Exam] {
            let p = mode.policy();
            assert!(!p.hints && !p.tutor, "{mode:?}");
        }
        assert!(Mode::Guided.policy().hints);
        assert!(!Mode::Exam.policy().retries);
        assert_eq!(Mode::Exam.policy().feedback, FeedbackTiming::AfterFinish);
        assert_eq!(Mode::Solo.attempt_mode(), AttemptMode::Practice);
    }

    #[test]
    fn time_saturates() {
        assert_eq!(UtcMillis(i64::MAX).plus_millis(5), UtcMillis(i64::MAX));
    }
}
