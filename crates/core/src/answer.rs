//! Answer contracts: what a learner submits ([`Answer`]), what counts as correct
//! ([`Expected`]) and the verdict, whose feedback names the first error without
//! revealing the expected answer.
//!
//! Every kind is machine-checkable: scene states and integers compare exactly, numbers
//! within an absolute or relative tolerance, choices by option key, multi-selects as
//! sets, sequences by order, and expressions by evaluating both sides at seeded points of
//! a declared domain with the safe grammar of [`crate::expr`] (no code is evaluated).
//! Mathematically equivalent answers are accepted: 0° and 360° are the same angle,
//! `x^2-4x+3` equals `(x-2)^2-1`.

mod formula;
mod number;
mod read;
mod text;

pub use text::{
    MAX_SAY_CHARS, MAX_TEXT_ANSWER_CHARS, MAX_TEXT_FORMS, NearMiss, contains_whole_words,
    find_whole_words, normalize_text,
};
pub(crate) use text::{TextFault, TextField, contract_faults};

use crate::digest::sha256_hex;
use crate::expr::{self, Expr, ExprError, MAX_EXPR_CHARS, MAX_VARS};
use crate::model::check_id;
use crate::rng::SplitMix64;
use crate::scene::{SceneKind, SceneState};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use thiserror::Error;

/// Most options of a choice, multi-select or sequence.
pub const MAX_OPTIONS: usize = 12;
/// Fewest options of a choice, multi-select or sequence.
pub const MIN_OPTIONS: usize = 2;
/// Most parts of a composite answer.
pub const MAX_PARTS: usize = crate::limits::MAX_ANSWER_PARTS;
/// Largest magnitude of an integer answer: 2^53, so every value is exact as a JSON number.
pub const MAX_SAFE_INTEGER: i64 = 1 << 53;
/// Fewest sample points of an expression contract.
pub const MIN_SAMPLES: u32 = 4;
/// Most sample points of an expression contract.
pub const MAX_SAMPLES: u32 = 64;
/// Sample points of an expression contract when the pack does not say.
pub const DEFAULT_SAMPLES: u32 = 16;
/// Longest unit label, in characters.
pub const MAX_UNIT_CHARS: usize = 16;
/// Seed of the expression sample points. Fixed, so every host draws the same points.
pub const EXPR_SEED: u64 = 0x4154_4c41_5321;

/// A submitted answer. Wire forms (`kind` decides the other field):
///
/// | kind | fields | example |
/// |---|---|---|
/// | a scene kind | `values` | `{"kind":"vertex_form","values":[2,2,-1]}` |
/// | `choice` | `key` (or legacy `index`) | `{"kind":"choice","key":"neg"}` |
/// | `numeric` | `value` (number) | `{"kind":"numeric","value":-0.5}` |
/// | `integer` | `value` (whole number) | `{"kind":"integer","value":1024}` |
/// | `boolean` | `value` (`true`/`false`) | `{"kind":"boolean","value":false}` |
/// | `multi_select` | `keys` (a set) | `{"kind":"multi_select","keys":["a","c"]}` |
/// | `sequence` | `keys` (in order) | `{"kind":"sequence","keys":["c","a","b"]}` |
/// | `expression` | `text` | `{"kind":"expression","text":"2x+1"}` |
/// | `text` | `text` | `{"kind":"text","text":"dem"}` |
/// | `numeric`, `integer` | `text`, as typed | `{"kind":"integer","text":"100 000"}` |
///
/// The last form is read into a value by [`Expected::read`] before it is recorded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RawAnswer", into = "RawAnswer")]
pub enum Answer {
    /// A scene state (the parameters the learner set).
    Scene(SceneState),
    /// The zero-based index of a chosen option (assessment items built by a caller).
    Choice {
        /// Chosen option.
        index: u32,
    },
    /// A typed number. Build it with [`Answer::numeric`]: a non-finite value is refused by
    /// [`Answer::validate`] and by grading, and `-0` serializes (and digests) as `0`.
    Numeric {
        /// The value.
        value: f64,
    },
    /// A whole number, at most [`MAX_SAFE_INTEGER`] in magnitude.
    Integer {
        /// The value.
        value: i64,
    },
    /// True or false.
    Boolean {
        /// The value.
        value: bool,
    },
    /// The key of the chosen option.
    Key {
        /// Option key.
        key: String,
    },
    /// The keys of every selected option (order does not matter).
    MultiSelect {
        /// Selected keys.
        keys: Vec<String>,
    },
    /// Every item key in the chosen order.
    Sequence {
        /// Keys, first to last.
        keys: Vec<String>,
    },
    /// An expression in the grammar of [`crate::expr`].
    Expression {
        /// The text as typed.
        text: String,
    },
    /// A typed word or phrase.
    Text {
        /// The text as typed: at most [`MAX_TEXT_ANSWER_CHARS`] characters, one line.
        text: String,
    },
    /// The text of a number field, not read yet. Never recorded: [`Expected::read`] makes
    /// a `Numeric` or `Integer` of it, or says why it is not graded.
    Typed {
        /// The field asks for a whole number (kind `integer`).
        whole: bool,
        /// The text as typed, at most [`MAX_TEXT_ANSWER_CHARS`] characters.
        text: String,
    },
    /// "I don't know". Only a review takes it ([`crate::schedule::review_answer`]): graded as
    /// a miss without a misconception. No contract accepts it, so a session and a check
    /// refuse it.
    Unknown,
    /// One answer per named part of a composite contract.
    Composite {
        /// Part name to its answer (never composite itself).
        parts: BTreeMap<String, Answer>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAnswer {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    values: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keys: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parts: Option<BTreeMap<String, RawAnswer>>,
}

/// The wire kind of [`Answer::Unknown`].
const UNKNOWN: &str = "unknown";

impl RawAnswer {
    fn new(kind: &str) -> RawAnswer {
        RawAnswer {
            kind: kind.to_owned(),
            values: None,
            index: None,
            value: None,
            key: None,
            keys: None,
            text: None,
            parts: None,
        }
    }
}

/// An integer from a JSON number: an integer literal, or a float with no fraction, at
/// most [`MAX_SAFE_INTEGER`] in magnitude.
pub(crate) fn json_integer(v: &Value) -> Option<i64> {
    let n = v.as_number()?;
    let i = match n.as_i64() {
        Some(i) => i,
        None => {
            let f = n.as_f64()?;
            if !f.is_finite() || f.fract() != 0.0 || f.abs() > MAX_SAFE_INTEGER as f64 {
                return None;
            }
            f as i64
        }
    };
    (i.unsigned_abs() <= MAX_SAFE_INTEGER as u64).then_some(i)
}

fn checked_keys(keys: Vec<String>) -> Result<Vec<String>, String> {
    if keys.len() > MAX_OPTIONS {
        return Err(format!("at most {MAX_OPTIONS} keys"));
    }
    if keys.iter().any(|k| check_id(k).is_err()) {
        return Err("invalid option key".to_owned());
    }
    Ok(keys)
}

impl TryFrom<RawAnswer> for Answer {
    type Error = String;
    fn try_from(raw: RawAnswer) -> Result<Answer, String> {
        let mismatch = || "answer fields do not match its kind".to_owned();
        let RawAnswer {
            kind,
            values,
            index,
            value,
            key,
            keys,
            text,
            parts,
        } = raw;
        if kind == "composite" {
            let plain = values.is_none()
                && index.is_none()
                && value.is_none()
                && key.is_none()
                && keys.is_none()
                && text.is_none();
            let Some(parts) = parts.filter(|_| plain) else {
                return Err(mismatch());
            };
            if parts.len() > MAX_PARTS || parts.keys().any(|n| check_id(n).is_err()) {
                return Err("invalid answer parts".to_owned());
            }
            let mut out = BTreeMap::new();
            for (name, raw) in parts {
                // A part is never composite: the nesting is one level deep.
                // It is not known or not either: "I don't know" is an answer to the whole.
                if raw.kind == "composite" || raw.kind == UNKNOWN {
                    return Err(mismatch());
                }
                out.insert(name, Answer::try_from(raw)?);
            }
            return Ok(Answer::Composite { parts: out });
        }
        if parts.is_some() {
            return Err(mismatch());
        }
        let only_value = values.is_none() && index.is_none() && key.is_none() && keys.is_none();
        match kind.as_str() {
            UNKNOWN if only_value && value.is_none() && text.is_none() => Ok(Answer::Unknown),
            "numeric" | "integer" if only_value && value.is_none() && text.is_some() => {
                let text = text.unwrap_or_default();
                if text.chars().count() > MAX_TEXT_ANSWER_CHARS {
                    return Err(format!(
                        "a typed number is at most {MAX_TEXT_ANSWER_CHARS} characters"
                    ));
                }
                Ok(Answer::Typed {
                    whole: kind == "integer",
                    text,
                })
            }
            "choice" => match (index, key, values, value, keys, text) {
                (Some(index), None, None, None, None, None) => Ok(Answer::Choice { index }),
                (None, Some(key), None, None, None, None) => {
                    check_id(&key).map_err(|_| "invalid option key".to_owned())?;
                    Ok(Answer::Key { key })
                }
                _ => Err(mismatch()),
            },
            "numeric" if only_value && text.is_none() => value
                .as_ref()
                .and_then(Value::as_f64)
                .and_then(Answer::numeric)
                .ok_or_else(|| "numeric answer must be a finite number".to_owned()),
            "integer" if only_value && text.is_none() => value
                .as_ref()
                .and_then(json_integer)
                .map(|value| Answer::Integer { value })
                .ok_or_else(|| "integer answer must be a whole number up to 2^53".to_owned()),
            "boolean" if only_value && text.is_none() => value
                .as_ref()
                .and_then(Value::as_bool)
                .map(|value| Answer::Boolean { value })
                .ok_or_else(|| "boolean answer must be true or false".to_owned()),
            "multi_select" | "sequence" => match (keys, values, index, value, key, text) {
                (Some(keys), None, None, None, None, None) => {
                    let keys = checked_keys(keys)?;
                    Ok(if kind == "sequence" {
                        Answer::Sequence { keys }
                    } else {
                        Answer::MultiSelect { keys }
                    })
                }
                _ => Err(mismatch()),
            },
            "expression" => match (text, values, index, value, key, keys) {
                (Some(text), None, None, None, None, None) => {
                    if text.chars().count() > MAX_EXPR_CHARS {
                        return Err(format!(
                            "expression longer than {MAX_EXPR_CHARS} characters"
                        ));
                    }
                    Ok(Answer::Expression { text })
                }
                _ => Err(mismatch()),
            },
            "text" => match (text, values, index, value, key, keys) {
                (Some(text), None, None, None, None, None) if text::answer_ok(&text) => {
                    Ok(Answer::Text { text })
                }
                (Some(_), None, None, None, None, None) => Err(format!(
                    "a text answer is 1 to {MAX_TEXT_ANSWER_CHARS} characters on one line"
                )),
                _ => Err(mismatch()),
            },
            scene => match (values, index, value, key, keys, text) {
                (Some(values), None, None, None, None, None) => {
                    let kind = SceneKind::from_name(scene)
                        .ok_or_else(|| "unknown answer kind".to_owned())?;
                    let values: Vec<f64> = values.iter().map(|&v| v as f64).collect();
                    SceneState::from_f64(kind, &values)
                        .map(Answer::Scene)
                        .map_err(|e| e.to_string())
                }
                _ => Err(mismatch()),
            },
        }
    }
}

impl From<Answer> for RawAnswer {
    fn from(a: Answer) -> RawAnswer {
        match a {
            Answer::Scene(s) => RawAnswer {
                values: Some(s.values().iter().map(|&v| i64::from(v)).collect()),
                ..RawAnswer::new(s.kind().name())
            },
            Answer::Choice { index } => RawAnswer {
                index: Some(index),
                ..RawAnswer::new("choice")
            },
            Answer::Numeric { value } => RawAnswer {
                value: Some(Value::from(if value == 0.0 { 0.0 } else { value })),
                ..RawAnswer::new("numeric")
            },
            Answer::Integer { value } => RawAnswer {
                value: Some(Value::from(value)),
                ..RawAnswer::new("integer")
            },
            Answer::Boolean { value } => RawAnswer {
                value: Some(Value::from(value)),
                ..RawAnswer::new("boolean")
            },
            Answer::Key { key } => RawAnswer {
                key: Some(key),
                ..RawAnswer::new("choice")
            },
            Answer::MultiSelect { keys } => RawAnswer {
                keys: Some(keys),
                ..RawAnswer::new("multi_select")
            },
            Answer::Sequence { keys } => RawAnswer {
                keys: Some(keys),
                ..RawAnswer::new("sequence")
            },
            Answer::Expression { text } => RawAnswer {
                text: Some(text),
                ..RawAnswer::new("expression")
            },
            Answer::Text { text } => RawAnswer {
                text: Some(text),
                ..RawAnswer::new("text")
            },
            Answer::Typed { whole, text } => RawAnswer {
                text: Some(text),
                ..RawAnswer::new(if whole { "integer" } else { "numeric" })
            },
            Answer::Unknown => RawAnswer::new(UNKNOWN),
            Answer::Composite { parts } => RawAnswer {
                parts: Some(
                    parts
                        .into_iter()
                        .map(|(name, a)| (name, RawAnswer::from(a)))
                        .collect(),
                ),
                ..RawAnswer::new("composite")
            },
        }
    }
}

impl Answer {
    /// A numeric answer, or `None` when `value` is NaN or infinite. `-0` becomes `0`.
    pub fn numeric(value: f64) -> Option<Answer> {
        value.is_finite().then_some(Answer::Numeric {
            value: if value == 0.0 { 0.0 } else { value },
        })
    }

    /// Short name of the answer kind (`vertex_form`, `choice`, `numeric`, ...).
    pub fn kind_name(&self) -> &'static str {
        match self {
            Answer::Scene(s) => s.kind().name(),
            Answer::Choice { .. } | Answer::Key { .. } => "choice",
            Answer::Numeric { .. } => "numeric",
            Answer::Integer { .. } => "integer",
            Answer::Boolean { .. } => "boolean",
            Answer::MultiSelect { .. } => "multi_select",
            Answer::Sequence { .. } => "sequence",
            Answer::Expression { .. } => "expression",
            Answer::Text { .. } => "text",
            Answer::Typed { whole: true, .. } => "integer",
            Answer::Typed { whole: false, .. } => "numeric",
            Answer::Unknown => UNKNOWN,
            Answer::Composite { .. } => "composite",
        }
    }

    /// SHA-256 of the canonical JSON of the answer. Equal answers have equal digests;
    /// used to tell a replayed submission from a conflicting one.
    pub fn digest(&self) -> String {
        // A multi-select is a set: the same keys in another order are the same answer, so a
        // retried submission with reordered keys replays instead of conflicting.
        let canonical;
        let answer = match self {
            Answer::MultiSelect { keys } => {
                let mut keys = keys.clone();
                keys.sort();
                canonical = Answer::MultiSelect { keys };
                &canonical
            }
            other => other,
        };
        // Serializing an answer cannot fail: it holds only strings and finite numbers.
        sha256_hex(serde_json::to_string(answer).unwrap_or_default().as_bytes())
    }

    /// Refuses an answer that could not have come from the wire: a non-finite number, an
    /// integer beyond 2^53, malformed keys or an over-long expression (possible only when a
    /// variant is built directly).
    pub fn validate(&self) -> Result<(), AnswerError> {
        match self {
            Answer::Numeric { value } if !value.is_finite() => Err(AnswerError::NotFinite),
            Answer::Integer { value } if value.unsigned_abs() > MAX_SAFE_INTEGER as u64 => {
                Err(AnswerError::NotFinite)
            }
            Answer::Key { key } if check_id(key).is_err() => Err(AnswerError::UnknownKey),
            Answer::MultiSelect { keys } | Answer::Sequence { keys }
                if keys.len() > MAX_OPTIONS || keys.iter().any(|k| check_id(k).is_err()) =>
            {
                Err(AnswerError::UnknownKey)
            }
            Answer::Expression { text } if text.chars().count() > MAX_EXPR_CHARS => {
                Err(AnswerError::Expression {
                    error: ExprError::TooLong {
                        chars: text.chars().count(),
                        max: MAX_EXPR_CHARS,
                    },
                })
            }
            Answer::Text { text } if !text::answer_ok(text) => Err(AnswerError::InvalidText),
            Answer::Typed { text, .. } if text.chars().count() > MAX_TEXT_ANSWER_CHARS => {
                Err(AnswerError::InvalidText)
            }
            Answer::Composite { parts } => {
                if parts.len() > MAX_PARTS
                    || parts.keys().any(|n| check_id(n).is_err())
                    || parts
                        .values()
                        .any(|a| matches!(a, Answer::Composite { .. } | Answer::Unknown))
                {
                    return Err(AnswerError::UnknownKey);
                }
                parts.values().try_for_each(Answer::validate)
            }
            _ => Ok(()),
        }
    }

    /// Whether the answer is picked from what is shown (a choice, true/false, a
    /// multi-select or an order), so it can be a guess: weak evidence on its own. The
    /// same set as [`Expected::is_guessable`], except that a composite answer cannot
    /// know which of its parts the contract counts: it is guessable when every part is.
    pub fn is_guessable(&self) -> bool {
        match self {
            Answer::Composite { parts } => parts.values().all(Answer::is_guessable),
            other => matches!(
                other,
                Answer::Choice { .. }
                    | Answer::Key { .. }
                    | Answer::Boolean { .. }
                    | Answer::MultiSelect { .. }
                    | Answer::Sequence { .. }
            ),
        }
    }
}

/// One option of a choice, multi-select or sequence: a stable key and the text shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceOption {
    /// Key, unique in the contract (identifier rules).
    pub key: String,
    /// Text shown to the learner.
    pub text: String,
}

/// Domain of one expression variable: samples are drawn from `[min, max)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VarDomain {
    /// Variable name ([`expr::valid_var_name`]).
    pub name: String,
    /// Lower bound.
    pub min: f64,
    /// Upper bound, greater than `min`.
    pub max: f64,
}

/// The hidden answer key of a task or assessment item. Never part of a view model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expected {
    /// The learner must reach an equivalent scene state.
    Scene {
        /// The goal state.
        goal: SceneState,
    },
    /// The learner must choose one option by index (assessment items built by a caller).
    Choice {
        /// Zero-based index of the correct option.
        correct: u32,
        /// Number of options shown.
        options: u32,
    },
    /// The learner must type a number within `max(tolerance, rel_tolerance · |value|)` of
    /// `value`.
    Numeric {
        /// The exact value.
        value: f64,
        /// Largest accepted absolute difference, at least 0.
        tolerance: f64,
        /// Largest accepted difference relative to `|value|`, at least 0.
        #[serde(default)]
        rel_tolerance: f64,
        /// Unit shown next to the input, for example `A` or `s`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
    /// The learner must type exactly this whole number.
    Integer {
        /// The value.
        value: i64,
    },
    /// The learner must say whether a statement is true.
    Boolean {
        /// The truth value.
        value: bool,
    },
    /// The learner must choose the option with key `correct`.
    KeyedChoice {
        /// Options in display order.
        options: Vec<ChoiceOption>,
        /// Key of the correct option.
        correct: String,
    },
    /// The learner must select exactly the options in `correct`.
    MultiSelect {
        /// Options in display order.
        options: Vec<ChoiceOption>,
        /// Keys of every correct option.
        correct: Vec<String>,
    },
    /// The learner must put `items` in the order `order`.
    Sequence {
        /// Items (shown shuffled by the session seed).
        items: Vec<ChoiceOption>,
        /// Item keys in the correct order.
        order: Vec<String>,
    },
    /// The learner must type an expression equal to `expr` at the sample points.
    Expression {
        /// Reference expression in the grammar of [`crate::expr`].
        expr: String,
        /// Variables and their sampling domains, in evaluation order.
        vars: Vec<VarDomain>,
        /// Number of seeded sample points.
        samples: u32,
        /// Absolute tolerance per point.
        tolerance: f64,
        /// Relative tolerance per point.
        rel_tolerance: f64,
    },
    /// The learner must type one of the accepted answers ([`normalize_text`]).
    Text {
        /// Accepted answers, 1 to [`MAX_TEXT_FORMS`]; the first is the solution shown.
        accept: Vec<String>,
        /// Correct language that was not asked for: neither a success nor a mistake.
        #[serde(default)]
        alt: Vec<String>,
        /// What to write, shown with the input; never holds an accepted answer.
        say: String,
        /// BCP 47 tag of the answer's language.
        #[serde(default)]
        lang: Option<String>,
        /// Whether case counts.
        #[serde(default)]
        case_sensitive: bool,
    },
    /// The learner must answer every named part.
    Composite {
        /// The parts, in display order: 2 to [`MAX_PARTS`], names unique.
        parts: Vec<Part>,
    },
}

/// One part of a composite contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Name, unique in the contract (identifier rules).
    pub name: String,
    /// Label of the input.
    pub label: String,
    /// The part follows from prerequisites without the skill under test: it counts as
    /// one in the guess space.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub given: bool,
    /// The contract of the part: a keyed choice, a number, a whole number or a truth
    /// value.
    pub answer: Expected,
}

/// The input of one part of a composite answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartInput {
    /// Part name.
    pub name: String,
    /// Label.
    pub label: String,
    /// The control.
    pub input: InputSpec,
}

/// What the input control needs to know. Never contains the answer key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InputSpec {
    /// Set the scene's parameters, then submit the scene state.
    Scene {
        /// Scene kind.
        scene: SceneKind,
    },
    /// Choose one of `options` by index.
    ChoiceIndex {
        /// Number of options.
        options: u32,
    },
    /// Type a number.
    Numeric {
        /// Unit label, if any.
        unit: Option<String>,
    },
    /// Type a whole number.
    Integer,
    /// Answer true or false.
    Boolean,
    /// Choose one option by key.
    Choice {
        /// Options in display order.
        options: Vec<ChoiceOption>,
    },
    /// Select every option that applies.
    MultiSelect {
        /// Options in display order.
        options: Vec<ChoiceOption>,
    },
    /// Put the items in order. Shown in a seeded order that is never already correct.
    Sequence {
        /// Items in their starting order.
        items: Vec<ChoiceOption>,
    },
    /// Type an expression in these variables.
    Expression {
        /// Variable names.
        vars: Vec<String>,
    },
    /// Type a word or phrase.
    Text {
        /// What to write.
        say: String,
        /// Language of the answer.
        lang: Option<String>,
    },
    /// Answer every part.
    Composite {
        /// The parts in display order.
        parts: Vec<PartInput>,
    },
}

/// Why an answer cannot be graded against a contract. No attempt is recorded for it.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum AnswerError {
    /// The answer is of another kind than the task expects.
    #[error("expected a {expected} answer, got {found}")]
    KindMismatch {
        /// Expected kind name.
        expected: &'static str,
        /// Submitted kind name.
        found: &'static str,
    },
    /// The chosen option does not exist.
    #[error("option {index} does not exist ({options} options)")]
    ChoiceOutOfRange {
        /// Chosen index.
        index: u32,
        /// Number of options.
        options: u32,
    },
    /// A numeric answer is NaN or infinite, or an integer is too large.
    #[error("a numeric answer must be finite")]
    NotFinite,
    /// The answer key itself is malformed.
    #[error("the answer key is malformed")]
    MalformedKey,
    /// A chosen key is not one of the options.
    #[error("a chosen option does not exist")]
    UnknownKey,
    /// A key was chosen twice.
    #[error("an option was chosen twice")]
    DuplicateKey,
    /// A sequence does not contain every item exactly once.
    #[error("the sequence must contain every item exactly once")]
    NotAPermutation,
    /// A typed answer is blank, too long or holds control characters.
    #[error("a text answer must be one line of 1 to 200 characters")]
    InvalidText,
    /// A typed answer that is close but not what was asked: not graded, try again.
    #[error("that is not what was asked for")]
    NotAsked {
        /// How it is close.
        why: NearMiss,
    },
    /// The expression is not in the accepted grammar.
    #[error("the expression cannot be read: {error}")]
    Expression {
        /// What is wrong with it (stable code via [`ExprError::code`]).
        error: ExprError,
    },
}

/// Feedback that explains the first error without revealing the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Feedback {
    /// The answer is correct.
    Correct,
    /// The first parameter (in scene order) that is not yet right.
    CheckParameter {
        /// Parameter name, for example `h`.
        param: String,
    },
    /// Another option (or set of options, or truth value) is correct.
    WrongChoice,
    /// The number or expression is not within tolerance.
    WrongValue,
    /// The first position (1-based) of a sequence that is not yet right.
    CheckPosition {
        /// Position, starting at 1.
        position: u32,
    },
    /// The learner said they do not know ([`Answer::Unknown`]).
    NotKnown,
}

/// Outcome of grading one answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    /// Whether the answer is correct.
    pub correct: bool,
    /// What to tell the learner (shown only where the mode allows feedback).
    pub feedback: Feedback,
}

fn unique_valid_keys(options: &[ChoiceOption]) -> bool {
    (MIN_OPTIONS..=MAX_OPTIONS).contains(&options.len())
        && options.iter().all(|o| check_id(&o.key).is_ok())
        && options
            .iter()
            .enumerate()
            .all(|(i, o)| options[..i].iter().all(|p| p.key != o.key))
}

fn has_key(options: &[ChoiceOption], key: &str) -> bool {
    options.iter().any(|o| o.key == key)
}

fn tolerance_ok(t: f64) -> bool {
    t.is_finite() && t >= 0.0
}

/// Whether a unit label is acceptable: 1 to [`MAX_UNIT_CHARS`] characters, no control
/// characters, not only whitespace.
pub fn valid_unit(unit: &str) -> bool {
    !unit.trim().is_empty()
        && unit.chars().count() <= MAX_UNIT_CHARS
        && !unit.chars().any(char::is_control)
}

/// Checks a set of keys against options: all known, none twice.
fn check_selection(options: &[ChoiceOption], keys: &[String]) -> Result<(), AnswerError> {
    for (i, k) in keys.iter().enumerate() {
        if !has_key(options, k) {
            return Err(AnswerError::UnknownKey);
        }
        if keys[..i].contains(k) {
            return Err(AnswerError::DuplicateKey);
        }
    }
    Ok(())
}

impl Expected {
    /// Short name of the expected answer kind (the `kind` of a matching [`Answer`]).
    pub fn kind_name(&self) -> &'static str {
        match self {
            Expected::Scene { goal } => goal.kind().name(),
            Expected::Choice { .. } | Expected::KeyedChoice { .. } => "choice",
            Expected::Numeric { .. } => "numeric",
            Expected::Integer { .. } => "integer",
            Expected::Boolean { .. } => "boolean",
            Expected::MultiSelect { .. } => "multi_select",
            Expected::Sequence { .. } => "sequence",
            Expected::Expression { .. } => "expression",
            Expected::Text { .. } => "text",
            Expected::Composite { .. } => "composite",
        }
    }

    /// Variable names of an expression contract (empty for other kinds).
    fn var_names(&self) -> Vec<&str> {
        match self {
            Expected::Expression { vars, .. } => vars.iter().map(|v| v.name.as_str()).collect(),
            _ => Vec::new(),
        }
    }

    /// The reference expression and the sample points, when this is a valid expression
    /// contract.
    fn expression_setup(&self) -> Option<(Expr, Vec<Vec<f64>>)> {
        let Expected::Expression {
            expr,
            vars,
            samples,
            ..
        } = self
        else {
            return None;
        };
        let names = self.var_names();
        let reference = Expr::parse(expr, &names).ok()?;
        let domains: Vec<(f64, f64)> = vars.iter().map(|v| (v.min, v.max)).collect();
        Some((
            reference,
            expr::sample_points(&domains, *samples as usize, EXPR_SEED),
        ))
    }

    /// Checks the key itself (the runtime guard; pack validation reports each rule with
    /// its own code): bounds, unique and known keys, finite numbers, a parsable expression
    /// defined on at least half of its sample points.
    pub fn validate(&self) -> Result<(), AnswerError> {
        let ok = match self {
            Expected::Scene { .. } | Expected::Boolean { .. } => true,
            Expected::Choice { correct, options } => correct < options,
            Expected::Numeric {
                value,
                tolerance,
                rel_tolerance,
                unit,
            } => {
                value.is_finite()
                    && tolerance_ok(*tolerance)
                    && tolerance_ok(*rel_tolerance)
                    && unit.as_deref().is_none_or(valid_unit)
            }
            Expected::Integer { value } => value.unsigned_abs() <= MAX_SAFE_INTEGER as u64,
            Expected::KeyedChoice { options, correct } => {
                unique_valid_keys(options) && has_key(options, correct)
            }
            Expected::MultiSelect { options, correct } => {
                unique_valid_keys(options)
                    && !correct.is_empty()
                    && check_selection(options, correct).is_ok()
            }
            Expected::Sequence { items, order } => {
                unique_valid_keys(items)
                    && order.len() == items.len()
                    && check_selection(items, order).is_ok()
            }
            Expected::Expression {
                vars,
                samples,
                tolerance,
                rel_tolerance,
                ..
            } => {
                let names = self.var_names();
                (1..=MAX_VARS).contains(&vars.len())
                    && names.iter().all(|n| expr::valid_var_name(n))
                    && names
                        .iter()
                        .enumerate()
                        .all(|(i, n)| !names[..i].contains(n))
                    && vars
                        .iter()
                        .all(|v| v.min.is_finite() && v.max.is_finite() && v.min < v.max)
                    && (MIN_SAMPLES..=MAX_SAMPLES).contains(samples)
                    && tolerance_ok(*tolerance)
                    && tolerance_ok(*rel_tolerance)
                    && self.expression_setup().is_some_and(|(r, points)| {
                        let c = expr::compare(&r, &r, &points, 0.0, 0.0);
                        c.defined * 2 >= points.len()
                    })
            }
            Expected::Text {
                accept,
                alt,
                say,
                lang,
                case_sensitive,
            } => {
                (1..=MAX_TEXT_FORMS).contains(&accept.len())
                    && alt.len() <= MAX_TEXT_FORMS
                    && contract_faults(accept, alt, say, lang.as_deref(), *case_sensitive)
                        .is_empty()
            }
            Expected::Composite { parts } => {
                (2..=MAX_PARTS).contains(&parts.len())
                    && parts.iter().enumerate().all(|(i, p)| {
                        check_id(&p.name).is_ok()
                            && parts[..i].iter().all(|q| q.name != p.name)
                            && matches!(
                                p.answer,
                                Expected::KeyedChoice { .. }
                                    | Expected::Numeric { .. }
                                    | Expected::Integer { .. }
                                    | Expected::Boolean { .. }
                            )
                            && p.answer.validate().is_ok()
                    })
            }
        };
        if ok {
            Ok(())
        } else {
            Err(AnswerError::MalformedKey)
        }
    }

    /// Grades `answer`. Pure and deterministic. Refuses a malformed key or answer, an
    /// answer of another kind, unknown or repeated keys and unreadable expressions.
    pub fn check(&self, answer: &Answer) -> Result<Verdict, AnswerError> {
        self.validate()?;
        answer.validate()?;
        // A number not read yet is read first; the other kinds are graded as they are.
        if let Answer::Typed { .. } = answer {
            return self.check(&self.read("", answer.clone())?);
        }
        let verdict = |correct, wrong| Verdict {
            correct,
            feedback: if correct { Feedback::Correct } else { wrong },
        };
        match (self, answer) {
            (Expected::Scene { goal }, Answer::Scene(given)) if goal.kind() == given.kind() => {
                Ok(match given.first_difference(goal) {
                    None => verdict(true, Feedback::Correct),
                    Some(param) => verdict(
                        false,
                        Feedback::CheckParameter {
                            param: param.to_owned(),
                        },
                    ),
                })
            }
            (Expected::Choice { correct, options }, Answer::Choice { index }) => {
                if index >= options {
                    return Err(AnswerError::ChoiceOutOfRange {
                        index: *index,
                        options: *options,
                    });
                }
                Ok(verdict(index == correct, Feedback::WrongChoice))
            }
            (
                Expected::Numeric {
                    value,
                    tolerance,
                    rel_tolerance,
                    ..
                },
                Answer::Numeric { value: given },
            ) => Ok(verdict(
                expr::close(*value, *given, *tolerance, *rel_tolerance),
                Feedback::WrongValue,
            )),
            (Expected::Integer { value }, Answer::Integer { value: given }) => {
                Ok(verdict(value == given, Feedback::WrongValue))
            }
            (Expected::Boolean { value }, Answer::Boolean { value: given }) => {
                Ok(verdict(value == given, Feedback::WrongChoice))
            }
            (Expected::KeyedChoice { options, correct }, Answer::Key { key }) => {
                if !has_key(options, key) {
                    return Err(AnswerError::UnknownKey);
                }
                Ok(verdict(key == correct, Feedback::WrongChoice))
            }
            (Expected::MultiSelect { options, correct }, Answer::MultiSelect { keys }) => {
                check_selection(options, keys)?;
                let same = keys.len() == correct.len() && keys.iter().all(|k| correct.contains(k));
                Ok(verdict(same, Feedback::WrongChoice))
            }
            (Expected::Sequence { items, order }, Answer::Sequence { keys }) => {
                check_selection(items, keys)?;
                if keys.len() != items.len() {
                    return Err(AnswerError::NotAPermutation);
                }
                Ok(match keys.iter().zip(order).position(|(a, b)| a != b) {
                    None => verdict(true, Feedback::Correct),
                    Some(i) => verdict(
                        false,
                        Feedback::CheckPosition {
                            position: i as u32 + 1,
                        },
                    ),
                })
            }
            (
                Expected::Expression {
                    tolerance,
                    rel_tolerance,
                    ..
                },
                Answer::Expression { text },
            ) => {
                let (reference, points) =
                    self.expression_setup().ok_or(AnswerError::MalformedKey)?;
                let given = Expr::parse(text, &self.var_names())
                    .map_err(|error| AnswerError::Expression { error })?;
                let c = expr::compare(&reference, &given, &points, *tolerance, *rel_tolerance);
                Ok(verdict(c.equivalent(), Feedback::WrongValue))
            }
            (
                Expected::Text {
                    accept,
                    alt,
                    lang,
                    case_sensitive,
                    ..
                },
                Answer::Text { text },
            ) => text::grade(accept, alt, lang.as_deref(), *case_sensitive, text)
                .map(|right| verdict(right, Feedback::WrongValue))
                .map_err(|why| AnswerError::NotAsked { why }),
            (Expected::Composite { .. }, Answer::Composite { .. }) => {
                // The verdict is neutral: it does not say which part is wrong.
                let results = self.part_results(answer)?;
                Ok(verdict(
                    results.iter().all(|(_, ok)| *ok),
                    Feedback::WrongValue,
                ))
            }
            _ => Err(AnswerError::KindMismatch {
                expected: self.kind_name(),
                found: answer.kind_name(),
            }),
        }
    }

    /// Whether each part of a composite answer is right, in the contract's order. The
    /// answer must name exactly the parts of the contract. Kept in the record of an
    /// attempt; an automatic verdict never names a part.
    pub fn part_results(&self, answer: &Answer) -> Result<Vec<(String, bool)>, AnswerError> {
        let (Expected::Composite { parts }, Answer::Composite { parts: given }) = (self, answer)
        else {
            return Err(AnswerError::KindMismatch {
                expected: self.kind_name(),
                found: answer.kind_name(),
            });
        };
        if given.len() != parts.len() {
            return Err(AnswerError::UnknownKey);
        }
        parts
            .iter()
            .map(|p| {
                let a = given.get(&p.name).ok_or(AnswerError::UnknownKey)?;
                Ok((p.name.clone(), p.answer.check(a)?.correct))
            })
            .collect()
    }

    /// Whether two answers count as the same answer under this contract (used to match a
    /// submission against a catalogued wrong answer). Both must be gradable.
    pub fn same_answer(&self, a: &Answer, b: &Answer) -> bool {
        if self.check(a).is_err() || self.check(b).is_err() {
            return false;
        }
        match (self, a, b) {
            (_, Answer::Scene(x), Answer::Scene(y)) => x.equivalent(y),
            (
                Expected::Numeric {
                    tolerance,
                    rel_tolerance,
                    ..
                },
                Answer::Numeric { value: x },
                Answer::Numeric { value: y },
            ) => expr::close(*x, *y, *tolerance, *rel_tolerance),
            (_, Answer::MultiSelect { keys: x }, Answer::MultiSelect { keys: y }) => {
                x.len() == y.len() && x.iter().all(|k| y.contains(k))
            }
            (
                Expected::Expression {
                    tolerance,
                    rel_tolerance,
                    vars,
                    samples,
                    ..
                },
                Answer::Expression { text: x },
                Answer::Expression { text: y },
            ) => {
                let names = self.var_names();
                let (Ok(x), Ok(y)) = (Expr::parse(x, &names), Expr::parse(y, &names)) else {
                    return false;
                };
                let domains: Vec<(f64, f64)> = vars.iter().map(|v| (v.min, v.max)).collect();
                let points = expr::sample_points(&domains, *samples as usize, EXPR_SEED);
                expr::compare(&x, &y, &points, *tolerance, *rel_tolerance).equivalent()
            }
            (
                Expected::Text { case_sensitive, .. },
                Answer::Text { text: x },
                Answer::Text { text: y },
            ) => normalize_text(x, *case_sensitive) == normalize_text(y, *case_sensitive),
            (
                Expected::Composite { parts },
                Answer::Composite { parts: x },
                Answer::Composite { parts: y },
            ) => parts
                .iter()
                .all(|p| match (x.get(&p.name), y.get(&p.name)) {
                    (Some(x), Some(y)) => p.answer.same_answer(x, y),
                    _ => false,
                }),
            _ => a == b,
        }
    }

    /// Whether the answer is picked from what is shown (choice, true/false, multi-select,
    /// ordering) rather than produced (a number, an expression, a scene state). Delayed
    /// transfer accepts only produced answers.
    pub fn is_guessable(&self) -> bool {
        self.guess_space().is_some()
    }

    /// How many different answers the input lets a learner submit without producing
    /// anything: the number of options of a choice, 2 for true or false, the number of
    /// subsets of a multi-select, the number of orders of a sequence. `None` for an open
    /// answer (a number, an expression, a scene state), whose space is not enumerable.
    /// Counts past `u64::MAX` saturate.
    ///
    /// For such an answer only the first submission on a task is graded
    /// ([`crate::session::classify`]).
    pub fn guess_space(&self) -> Option<u64> {
        match self {
            Expected::Choice { options, .. } => Some(u64::from(*options)),
            Expected::KeyedChoice { options, .. } => Some(options.len() as u64),
            Expected::Boolean { .. } => Some(2),
            Expected::MultiSelect { options, .. } => Some(
                u32::try_from(options.len())
                    .ok()
                    .and_then(|n| 1u64.checked_shl(n))
                    .unwrap_or(u64::MAX),
            ),
            Expected::Sequence { items, .. } => {
                Some((1..=items.len() as u64).fold(1u64, |acc, k| acc.saturating_mul(k)))
            }
            // The product over the parts that are picked; a part that follows from
            // prerequisites counts as one. An open part does not widen the space: an
            // answer with one part picked from two options is still a guess between
            // two, whatever is typed beside it. Open only when no part is picked.
            Expected::Composite { parts } => {
                let picked: Vec<u64> = parts
                    .iter()
                    .filter(|p| !p.given)
                    .filter_map(|p| p.answer.guess_space())
                    .collect();
                let open = parts
                    .iter()
                    .any(|p| !p.given && p.answer.guess_space().is_none());
                if picked.is_empty() && open {
                    None
                } else {
                    Some(picked.iter().fold(1u64, |acc, n| acc.saturating_mul(*n)))
                }
            }
            Expected::Scene { .. }
            | Expected::Numeric { .. }
            | Expected::Integer { .. }
            | Expected::Expression { .. }
            | Expected::Text { .. } => None,
        }
    }

    /// One correct answer: the worked solution shown at the last hint level and after an
    /// assessment. Keys in it are option keys; a view shows the option texts from the
    /// task's [`InputSpec`], which lists every key the solution can contain.
    pub fn solution(&self) -> Answer {
        match self {
            Expected::Scene { goal } => Answer::Scene(goal.clone()),
            Expected::Choice { correct, .. } => Answer::Choice { index: *correct },
            Expected::Numeric { value, .. } => Answer::Numeric { value: *value },
            Expected::Integer { value } => Answer::Integer { value: *value },
            Expected::Boolean { value } => Answer::Boolean { value: *value },
            Expected::KeyedChoice { correct, .. } => Answer::Key {
                key: correct.clone(),
            },
            Expected::MultiSelect { correct, .. } => Answer::MultiSelect {
                keys: correct.clone(),
            },
            Expected::Sequence { order, .. } => Answer::Sequence {
                keys: order.clone(),
            },
            Expected::Expression { expr, .. } => Answer::Expression { text: expr.clone() },
            Expected::Text { accept, .. } => Answer::Text {
                text: accept.first().cloned().unwrap_or_default(),
            },
            Expected::Composite { parts } => Answer::Composite {
                parts: parts
                    .iter()
                    .map(|p| (p.name.clone(), p.answer.solution()))
                    .collect(),
            },
        }
    }

    /// The answer-free description of the input control. Sequence items are shuffled
    /// with `seed` and never start in the correct order.
    pub fn input(&self, seed: u64) -> InputSpec {
        match self {
            Expected::Scene { goal } => InputSpec::Scene { scene: goal.kind() },
            Expected::Choice { options, .. } => InputSpec::ChoiceIndex { options: *options },
            Expected::Numeric { unit, .. } => InputSpec::Numeric { unit: unit.clone() },
            Expected::Integer { .. } => InputSpec::Integer,
            Expected::Text { say, lang, .. } => InputSpec::Text {
                say: say.clone(),
                lang: lang.clone(),
            },
            Expected::Boolean { .. } => InputSpec::Boolean,
            Expected::KeyedChoice { options, .. } => InputSpec::Choice {
                options: options.clone(),
            },
            Expected::MultiSelect { options, .. } => InputSpec::MultiSelect {
                options: options.clone(),
            },
            Expected::Sequence { items, order } => {
                let mut shown = items.clone();
                SplitMix64::new(seed).shuffle(&mut shown);
                if shown.len() > 1 && shown.iter().map(|o| &o.key).eq(order.iter()) {
                    shown.rotate_left(1);
                }
                InputSpec::Sequence { items: shown }
            }
            Expected::Expression { vars, .. } => InputSpec::Expression {
                vars: vars.iter().map(|v| v.name.clone()).collect(),
            },
            Expected::Composite { parts } => InputSpec::Composite {
                parts: parts
                    .iter()
                    .map(|p| PartInput {
                        name: p.name.clone(),
                        label: p.label.clone(),
                        input: p.answer.input(seed),
                    })
                    .collect(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vf(v: &[i32]) -> SceneState {
        SceneState::new(SceneKind::VertexForm, v).expect("valid")
    }

    fn opts(keys: &[&str]) -> Vec<ChoiceOption> {
        keys.iter()
            .map(|k| ChoiceOption {
                key: (*k).to_owned(),
                text: format!("Option {k}"),
            })
            .collect()
    }

    fn numeric(value: f64, tolerance: f64) -> Expected {
        Expected::Numeric {
            value,
            tolerance,
            rel_tolerance: 0.0,
            unit: None,
        }
    }

    #[test]
    fn wire_forms() {
        let a: Answer =
            serde_json::from_str(r#"{"kind":"vertex_form","values":[2,2,-1]}"#).expect("scene");
        assert_eq!(a, Answer::Scene(vf(&[2, 2, -1])));
        let c: Answer = serde_json::from_str(r#"{"kind":"choice","index":2}"#).expect("choice");
        assert_eq!(c, Answer::Choice { index: 2 });
        let n: Answer = serde_json::from_str(r#"{"kind":"numeric","value":-6}"#).expect("num");
        assert_eq!(n, Answer::Numeric { value: -6.0 });
        let cases = [
            (
                r#"{"kind":"integer","value":1024}"#,
                Answer::Integer { value: 1024 },
            ),
            (
                r#"{"kind":"integer","value":32.0}"#,
                Answer::Integer { value: 32 },
            ),
            (
                r#"{"kind":"boolean","value":false}"#,
                Answer::Boolean { value: false },
            ),
            (
                r#"{"kind":"choice","key":"neg"}"#,
                Answer::Key { key: "neg".into() },
            ),
            (
                r#"{"kind":"multi_select","keys":["a","c"]}"#,
                Answer::MultiSelect {
                    keys: vec!["a".into(), "c".into()],
                },
            ),
            (
                r#"{"kind":"sequence","keys":["c","a"]}"#,
                Answer::Sequence {
                    keys: vec!["c".into(), "a".into()],
                },
            ),
            (
                r#"{"kind":"expression","text":"2x+1"}"#,
                Answer::Expression {
                    text: "2x+1".into(),
                },
            ),
        ];
        for (text, want) in cases {
            let got: Answer = serde_json::from_str(text).expect(text);
            assert_eq!(got, want, "{text}");
            let back: Answer =
                serde_json::from_str(&serde_json::to_string(&got).expect("ser")).expect("de");
            assert_eq!(back, got);
        }
        for bad in [
            r#"{"kind":"choice","value":1}"#,
            r#"{"kind":"choice","index":1,"key":"a"}"#,
            r#"{"kind":"choice","key":"a b"}"#,
            r#"{"kind":"vertex_form","values":[2,2]}"#,
            r#"{"kind":"vertex_form","values":[2,2,-1],"index":0}"#,
            r#"{"kind":"shell","values":[1]}"#,
            r#"{"kind":"choice","index":1,"extra":true}"#,
            r#"{"kind":"integer","value":1.5}"#,
            r#"{"kind":"integer","value":1e300}"#,
            r#"{"kind":"integer","value":"3"}"#,
            r#"{"kind":"boolean","value":1}"#,
            r#"{"kind":"numeric","value":"1"}"#,
            r#"{"kind":"numeric","value":true}"#,
            r#"{"kind":"expression","keys":["a"]}"#,
            r#"{"kind":"sequence","text":"a"}"#,
        ] {
            assert!(serde_json::from_str::<Answer>(bad).is_err(), "{bad}");
        }
        let long = format!(r#"{{"kind":"expression","text":"{}"}}"#, "x".repeat(201));
        assert!(serde_json::from_str::<Answer>(&long).is_err());
        let many: Vec<String> = (0..13).map(|i| format!("k{i}")).collect();
        let many = serde_json::json!({"kind": "multi_select", "keys": many}).to_string();
        assert!(serde_json::from_str::<Answer>(&many).is_err());
    }

    #[test]
    fn scene_feedback_names_first_wrong_parameter_only() {
        let e = Expected::Scene {
            goal: vf(&[2, 2, -1]),
        };
        let v = e.check(&Answer::Scene(vf(&[2, 1, 0]))).expect("gradable");
        assert!(!v.correct);
        assert_eq!(
            v.feedback,
            Feedback::CheckParameter {
                param: "h".to_owned()
            }
        );
        let json = serde_json::to_string(&v).expect("ser");
        assert!(
            !json.contains('2') && !json.contains("-1"),
            "no answer leak: {json}"
        );
        assert!(
            e.check(&Answer::Scene(vf(&[2, 2, -1])))
                .expect("gradable")
                .correct
        );
    }

    #[test]
    fn kind_mismatch_is_an_error_not_a_wrong_answer() {
        let e = Expected::Scene {
            goal: vf(&[2, 2, -1]),
        };
        let line = SceneState::new(SceneKind::Line, &[1, 1]).expect("valid");
        assert_eq!(
            e.check(&Answer::Scene(line)),
            Err(AnswerError::KindMismatch {
                expected: "vertex_form",
                found: "line"
            })
        );
        assert!(e.check(&Answer::Choice { index: 0 }).is_err());
        assert!(
            Expected::Integer { value: 3 }
                .check(&Answer::Numeric { value: 3.0 })
                .is_err()
        );
    }

    #[test]
    fn choice_and_numeric() {
        let c = Expected::Choice {
            correct: 1,
            options: 4,
        };
        assert!(c.check(&Answer::Choice { index: 1 }).expect("ok").correct);
        assert!(!c.check(&Answer::Choice { index: 0 }).expect("ok").correct);
        assert_eq!(
            c.check(&Answer::Choice { index: 4 }),
            Err(AnswerError::ChoiceOutOfRange {
                index: 4,
                options: 4
            })
        );
        let n = numeric(-0.5, 0.001);
        assert!(
            n.check(&Answer::numeric(-0.5004).expect("finite"))
                .expect("ok")
                .correct
        );
        assert!(
            !n.check(&Answer::numeric(0.5).expect("finite"))
                .expect("ok")
                .correct
        );
        assert!(Answer::numeric(f64::NAN).is_none());
        // Review 01 (correctness #6): a directly built non-finite answer is refused.
        for bad in [f64::NAN, f64::INFINITY] {
            let a = Answer::Numeric { value: bad };
            assert_eq!(n.check(&a), Err(AnswerError::NotFinite));
            assert_eq!(a.validate(), Err(AnswerError::NotFinite));
        }
        assert_eq!(
            Answer::Numeric { value: -0.0 }.digest(),
            Answer::Numeric { value: 0.0 }.digest()
        );
        let bad_key = numeric(1.0, -1.0);
        assert_eq!(
            bad_key.check(&Answer::Numeric { value: 1.0 }),
            Err(AnswerError::MalformedKey)
        );
        let no_options = Expected::Choice {
            correct: 0,
            options: 0,
        };
        assert_eq!(no_options.validate(), Err(AnswerError::MalformedKey));
    }

    #[test]
    fn relative_tolerance_and_units() {
        let e = Expected::Numeric {
            value: 1000.0,
            tolerance: 0.0,
            rel_tolerance: 0.01,
            unit: Some("Hz".into()),
        };
        assert!(
            e.check(&Answer::Numeric { value: 1009.0 })
                .expect("ok")
                .correct
        );
        assert!(
            !e.check(&Answer::Numeric { value: 1011.0 })
                .expect("ok")
                .correct
        );
        assert_eq!(
            e.input(0),
            InputSpec::Numeric {
                unit: Some("Hz".into())
            }
        );
        let bad_unit = Expected::Numeric {
            value: 1.0,
            tolerance: 0.0,
            rel_tolerance: 0.0,
            unit: Some("\u{7}".into()),
        };
        assert_eq!(bad_unit.validate(), Err(AnswerError::MalformedKey));
    }

    #[test]
    fn integer_and_boolean() {
        let i = Expected::Integer { value: 1024 };
        assert!(
            i.check(&Answer::Integer { value: 1024 })
                .expect("ok")
                .correct
        );
        let v = i.check(&Answer::Integer { value: 1000 }).expect("ok");
        assert_eq!((v.correct, v.feedback), (false, Feedback::WrongValue));
        assert_eq!(
            i.check(&Answer::Integer { value: i64::MAX }),
            Err(AnswerError::NotFinite)
        );
        let b = Expected::Boolean { value: false };
        assert!(
            b.check(&Answer::Boolean { value: false })
                .expect("ok")
                .correct
        );
        assert!(
            !b.check(&Answer::Boolean { value: true })
                .expect("ok")
                .correct
        );
        assert!(Answer::Boolean { value: true }.is_guessable());
        // Picking several options or an order is picking too (review 04core C1).
        assert!(
            Answer::MultiSelect {
                keys: vec!["a".into()]
            }
            .is_guessable()
        );
        assert!(
            Answer::Sequence {
                keys: vec!["a".into()]
            }
            .is_guessable()
        );
        assert!(!Answer::Numeric { value: 1.0 }.is_guessable());
    }

    #[test]
    fn keyed_choice_multi_select_and_sequence() {
        let c = Expected::KeyedChoice {
            options: opts(&["pos", "neg", "zero"]),
            correct: "neg".into(),
        };
        assert!(
            c.check(&Answer::Key { key: "neg".into() })
                .expect("ok")
                .correct
        );
        assert!(
            !c.check(&Answer::Key { key: "pos".into() })
                .expect("ok")
                .correct
        );
        assert_eq!(
            c.check(&Answer::Key { key: "up".into() }),
            Err(AnswerError::UnknownKey)
        );
        let m = Expected::MultiSelect {
            options: opts(&["a", "b", "c", "d"]),
            correct: vec!["a".into(), "d".into()],
        };
        let sel = |k: &[&str]| Answer::MultiSelect {
            keys: k.iter().map(|s| (*s).to_owned()).collect(),
        };
        assert!(
            m.check(&sel(&["d", "a"])).expect("ok").correct,
            "order-free"
        );
        assert!(!m.check(&sel(&["a"])).expect("ok").correct);
        assert!(!m.check(&sel(&["a", "b", "d"])).expect("ok").correct);
        assert_eq!(m.check(&sel(&["a", "a"])), Err(AnswerError::DuplicateKey));
        assert_eq!(m.check(&sel(&["x"])), Err(AnswerError::UnknownKey));
        let s = Expected::Sequence {
            items: opts(&["a", "b", "c"]),
            order: vec!["c".into(), "a".into(), "b".into()],
        };
        let seq = |k: &[&str]| Answer::Sequence {
            keys: k.iter().map(|s| (*s).to_owned()).collect(),
        };
        assert!(s.check(&seq(&["c", "a", "b"])).expect("ok").correct);
        assert_eq!(
            s.check(&seq(&["c", "b", "a"])).expect("ok").feedback,
            Feedback::CheckPosition { position: 2 }
        );
        assert_eq!(
            s.check(&seq(&["c", "a"])),
            Err(AnswerError::NotAPermutation)
        );
        assert_eq!(
            s.check(&seq(&["c", "c", "a"])),
            Err(AnswerError::DuplicateKey)
        );
        // The shown order is seeded and never already correct.
        for seed in 0..50 {
            let InputSpec::Sequence { items } = s.input(seed) else {
                panic!("sequence input");
            };
            let keys: Vec<&str> = items.iter().map(|o| o.key.as_str()).collect();
            assert_ne!(keys, ["c", "a", "b"], "seed {seed}");
            assert_eq!(s.input(seed), s.input(seed));
        }
        // Malformed keys.
        let dup = Expected::KeyedChoice {
            options: opts(&["a", "a"]),
            correct: "a".into(),
        };
        assert_eq!(dup.validate(), Err(AnswerError::MalformedKey));
        let one = Expected::KeyedChoice {
            options: opts(&["a"]),
            correct: "a".into(),
        };
        assert_eq!(one.validate(), Err(AnswerError::MalformedKey));
    }

    #[test]
    fn expressions_by_sampling() {
        let e = Expected::Expression {
            expr: "(x-2)^2-1".into(),
            vars: vec![VarDomain {
                name: "x".into(),
                min: -5.0,
                max: 5.0,
            }],
            samples: 16,
            tolerance: 1e-9,
            rel_tolerance: 1e-9,
        };
        e.validate().expect("valid");
        let t = |s: &str| Answer::Expression { text: s.into() };
        assert!(e.check(&t("x^2 - 4x + 3")).expect("ok").correct);
        assert!(!e.check(&t("(x+2)^2-1")).expect("ok").correct);
        assert!(matches!(
            e.check(&t("x; rm")),
            Err(AnswerError::Expression {
                error: ExprError::ForbiddenToken { .. }
            })
        ));
        assert!(matches!(
            e.check(&t("y+1")),
            Err(AnswerError::Expression {
                error: ExprError::UnknownName { .. }
            })
        ));
        assert!(e.same_answer(&t("(x+2)^2-1"), &t("x^2+4x+3")));
        assert_eq!(e.solution(), t("(x-2)^2-1"));
        assert_eq!(
            e.input(1),
            InputSpec::Expression {
                vars: vec!["x".into()]
            }
        );
        // Undefined on most of the domain: refused as a key.
        let bad = Expected::Expression {
            expr: "sqrt(x)".into(),
            vars: vec![VarDomain {
                name: "x".into(),
                min: -10.0,
                max: 0.0,
            }],
            samples: 16,
            tolerance: 0.0,
            rel_tolerance: 0.0,
        };
        assert_eq!(bad.validate(), Err(AnswerError::MalformedKey));
    }

    #[test]
    fn same_answer_and_solution() {
        let n = numeric(3.0, 0.01);
        assert!(n.same_answer(
            &Answer::Numeric { value: 48.0 },
            &Answer::Numeric { value: 48.004 }
        ));
        assert!(!n.same_answer(
            &Answer::Numeric { value: 48.0 },
            &Answer::Numeric { value: 47.0 }
        ));
        let e = Expected::Scene {
            goal: SceneState::new(SceneKind::UnitCircle, &[180]).expect("valid"),
        };
        let at = |d| Answer::Scene(SceneState::new(SceneKind::UnitCircle, &[d]).expect("valid"));
        assert!(e.same_answer(&at(0), &at(360)));
        assert_eq!(e.solution(), at(180));
        assert!(e.check(&e.solution()).expect("ok").correct);
    }

    #[test]
    fn digest_ignores_negative_zero() {
        let a = Answer::numeric(-0.0).expect("finite");
        let b = Answer::numeric(0.0).expect("finite");
        assert_eq!(a.digest(), b.digest());
        assert_ne!(a.digest(), Answer::numeric(1.0).expect("finite").digest());
    }
}
