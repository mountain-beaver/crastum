//! Output contracts (HARNESS.md step 5, "validate"). Every skill output, local or from a
//! model, passes [`validate`]: limits before parsing, one JSON object `{type, payload,
//! references}` with unknown keys denied, the type equal to the card's output, a typed
//! payload per output type, text free of markup, code and external resources, references
//! that resolve to the context, and every value the core can recompute recomputed. A model
//! can never mark a wrong answer right: correctness, arithmetic and graph values come from
//! atlas-core, never from the output.

mod types;

use atlas_core::limits::{MAX_WIRE_BYTES, MAX_WIRE_DEPTH, check_json_limits};
use serde::Serialize;
use serde_json::Value;

use crate::context::SkillContext;
use crate::registry::{OutputType, SkillId, output_of};

pub(crate) use types::reveals as types_reveal;
pub use types::{
    AuditReport, Curriculum, Diagnosis, ExamBlueprint, ExerciseSpec, Experiment, Feedback, Hint,
    HintLevel, Lesson, PlanPatch, ProjectBrief, ReviewSet, RubricFeedback, Scene2d, ScenePlan,
    SourceMap, Timeline, Translation, TutorTurn, model_units,
};

/// Largest array anywhere in a payload.
pub const MAX_ARRAY: usize = 50;
/// Largest string anywhere in a payload, in characters.
pub const MAX_TEXT_CHARS: usize = 2000;

/// How much of an output the core could check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verification {
    /// Every claim of the output was recomputed or resolved by the core.
    Verified,
    /// The structure was checked, but the output contains prose the core cannot verify.
    /// The view must mark it as unverified.
    UnverifiedProse,
}

/// A validated skill output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValidatedOutput {
    /// Skill that produced it.
    pub skill: SkillId,
    /// Output type.
    #[serde(rename = "type")]
    pub output: OutputType,
    /// The payload as validated (a JSON object).
    pub payload: Value,
    /// Context identifiers it cites.
    pub references: Vec<String>,
    /// What the core could check.
    pub verification: Verification,
    /// Values the core recomputed for display (for example volumes or a final severity).
    /// Views show these, never the model's own numbers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recomputed: Option<Value>,
}

/// Why an output is refused. Messages name paths and rules, never the output's text.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum ContractError {
    /// Too large or too deep before parsing.
    #[error("output exceeds limits: {0}")]
    Limit(String),
    /// Not one JSON object.
    #[error("output is not a single JSON object")]
    NotJson,
    /// A key outside the contract.
    #[error("unknown key at {path}")]
    UnknownKey {
        /// JSON Pointer.
        path: String,
    },
    /// A required key is missing.
    #[error("missing key at {path}")]
    MissingKey {
        /// JSON Pointer.
        path: String,
    },
    /// `type` is not the card's output type.
    #[error("output type is not {expected}")]
    WrongType {
        /// The card's output.
        expected: OutputType,
    },
    /// The payload does not have the typed shape.
    #[error("payload shape: {0}")]
    Shape(String),
    /// An array is longer than [`MAX_ARRAY`].
    #[error("array too long at {path}")]
    ArrayTooLong {
        /// JSON Pointer.
        path: String,
    },
    /// Markup, code, an external resource or a control character in text.
    #[error("forbidden content ({kind}) at {path}")]
    Forbidden {
        /// JSON Pointer.
        path: String,
        /// `markup`, `code`, `url`, `control`, `too_long`, `empty`.
        kind: &'static str,
    },
    /// A reference that is not in the context.
    #[error("reference not in context at {path}")]
    UnknownReference {
        /// JSON Pointer.
        path: String,
    },
    /// A rule of the output type failed.
    #[error("rule {rule} failed at {path}")]
    Rule {
        /// JSON Pointer.
        path: String,
        /// Stable rule code.
        rule: &'static str,
    },
    /// A value differs from the core's recomputation.
    #[error("value at {path} differs from the core: expected {expected}")]
    Mismatch {
        /// JSON Pointer.
        path: String,
        /// The core's value.
        expected: String,
    },
    /// The output reveals a hidden answer.
    #[error("output reveals the answer at {path}")]
    RevealsAnswer {
        /// JSON Pointer.
        path: String,
    },
}

impl ContractError {
    pub(crate) fn rule(path: impl Into<String>, rule: &'static str) -> ContractError {
        ContractError::Rule {
            path: path.into(),
            rule,
        }
    }
}

/// Extracts the JSON text from a model reply: the whole reply, or the inside of one
/// surrounding Markdown code fence. Anything else around the object is refused.
pub fn extract_json(reply: &str) -> &str {
    let t = reply.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let rest = rest.strip_prefix("json").unwrap_or(rest);
        if let Some(inner) = rest.strip_suffix("```") {
            return inner.trim();
        }
    }
    t
}

/// Validates the reply text of `skill` against its contract and the request context.
pub fn validate(
    skill: SkillId,
    reply: &str,
    ctx: &SkillContext,
) -> Result<ValidatedOutput, ContractError> {
    let text = extract_json(reply);
    check_json_limits(text, MAX_WIRE_BYTES, MAX_WIRE_DEPTH)
        .map_err(|e| ContractError::Limit(e.to_string()))?;
    let value: Value = serde_json::from_str(text).map_err(|_| ContractError::NotJson)?;
    validate_value(skill, value, ctx)
}

/// Validates an already parsed output object (used by the local tutor).
pub fn validate_value(
    skill: SkillId,
    value: Value,
    ctx: &SkillContext,
) -> Result<ValidatedOutput, ContractError> {
    let Value::Object(mut obj) = value else {
        return Err(ContractError::NotJson);
    };
    for key in obj.keys() {
        if !matches!(key.as_str(), "type" | "payload" | "references") {
            return Err(ContractError::UnknownKey {
                path: format!("/{}", escape(key)),
            });
        }
    }
    let expected = output_of(skill);
    let ty = obj.remove("type").ok_or(ContractError::MissingKey {
        path: "/type".into(),
    })?;
    if ty.as_str() != Some(expected.as_str()) {
        return Err(ContractError::WrongType { expected });
    }
    let payload = obj.remove("payload").ok_or(ContractError::MissingKey {
        path: "/payload".into(),
    })?;
    let references = match obj.remove("references") {
        None => {
            return Err(ContractError::MissingKey {
                path: "/references".into(),
            });
        }
        Some(Value::Array(items)) => {
            let mut out = Vec::new();
            for (i, item) in items.into_iter().enumerate() {
                let path = format!("/references/{i}");
                let Value::String(id) = item else {
                    return Err(ContractError::Shape(format!("{path} must be a string")));
                };
                if !ctx.data.references.contains(&id) {
                    return Err(ContractError::UnknownReference { path });
                }
                out.push(id);
            }
            if out.len() > MAX_ARRAY {
                return Err(ContractError::ArrayTooLong {
                    path: "/references".into(),
                });
            }
            out
        }
        Some(_) => return Err(ContractError::Shape("/references must be an array".into())),
    };
    if !payload.is_object() {
        return Err(ContractError::Shape("/payload must be an object".into()));
    }
    scan(&payload, "/payload")?;
    let (verification, recomputed) = types::check(expected, &payload, ctx)?;
    Ok(ValidatedOutput {
        skill,
        output: expected,
        payload,
        references,
        verification,
        recomputed,
    })
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// Walks every array and string: bounded arrays, bounded text without control characters,
/// markup, code fences, script schemes or external resources.
fn scan(v: &Value, path: &str) -> Result<(), ContractError> {
    match v {
        Value::Array(items) => {
            if items.len() > MAX_ARRAY {
                return Err(ContractError::ArrayTooLong { path: path.into() });
            }
            for (i, item) in items.iter().enumerate() {
                scan(item, &format!("{path}/{i}"))?;
            }
        }
        Value::Object(map) => {
            for (k, item) in map {
                scan(item, &format!("{path}/{}", escape(k)))?;
            }
        }
        Value::String(s) => check_text(s, path)?,
        Value::Number(n) => {
            if n.as_f64().is_none_or(|f| !f.is_finite()) {
                return Err(ContractError::rule(path, "finite_number"));
            }
        }
        Value::Bool(_) | Value::Null => {}
    }
    Ok(())
}

/// Text rules shared by every string of a payload.
pub fn check_text(s: &str, path: &str) -> Result<(), ContractError> {
    let forbidden = |kind| ContractError::Forbidden {
        path: path.into(),
        kind,
    };
    if s.chars().count() > MAX_TEXT_CHARS {
        return Err(forbidden("too_long"));
    }
    if s.chars().any(|c| c.is_control() && c != '\n') {
        return Err(forbidden("control"));
    }
    let lower = s.to_lowercase();
    // A tag starts with `<` followed by a letter, `/` or `!`; "x < 3" stays allowed.
    let b = lower.as_bytes();
    if b.windows(2)
        .any(|w| w[0] == b'<' && (w[1].is_ascii_alphabetic() || w[1] == b'/' || w[1] == b'!'))
    {
        return Err(forbidden("markup"));
    }
    if lower.contains("```") || lower.contains("$(") || lower.contains("<?") {
        return Err(forbidden("code"));
    }
    for scheme in [
        "http://",
        "https://",
        "ftp://",
        "file:",
        "javascript:",
        "data:",
        "vbscript:",
        "www.",
    ] {
        if lower.contains(scheme) {
            return Err(forbidden("url"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_rules() {
        assert!(check_text("If x < 3 then y > 1.", "/p").is_ok());
        for bad in [
            "<b>bold</b>",
            "see https://example.org",
            "```rm```",
            "a\u{0}b",
            "javascript:alert(1)",
            "</div>",
            "<!-- x -->",
        ] {
            assert!(check_text(bad, "/p").is_err(), "{bad}");
        }
        assert!(check_text(&"x".repeat(MAX_TEXT_CHARS + 1), "/p").is_err());
    }

    #[test]
    fn fence_is_stripped_once() {
        assert_eq!(extract_json("```json\n{\"a\":1}\n```"), "{\"a\":1}");
        assert_eq!(extract_json("  {\"a\":1} "), "{\"a\":1}");
        assert_eq!(extract_json("Sure! {\"a\":1}"), "Sure! {\"a\":1}");
    }
}
