//! Size and nesting limits for untrusted JSON (packs, port messages, model output), checked
//! before a full parse so oversized or deeply nested input is refused cheaply.

use serde::Serialize;
use thiserror::Error;

/// Largest accepted lesson pack, in bytes (reference DATA.md: 512 KiB).
pub const MAX_PACK_BYTES: usize = 512 * 1024;
/// Deepest accepted nesting of arrays and objects in a pack (reference DATA.md: 16).
pub const MAX_PACK_DEPTH: usize = 16;
/// Most tasks in one pack (reference DATA.md: 100 exercises).
pub const MAX_TASKS: usize = 100;
/// Skills a pack of schema 3 may declare.
pub const MAX_SKILLS: usize = 32;
/// Hypotheses (models of a wrong rule) a pack of schema 3 may declare.
pub const MAX_HYPOTHESES: usize = 32;
/// Families of generated instances a pack of schema 3 may declare.
pub const MAX_FAMILIES: usize = 16;
/// Instances of one family: the product of its parameter value counts. The whole space
/// is enumerated when the pack is checked, so it is small on purpose.
pub const MAX_FAMILY_INSTANCES: usize = 256;
/// Instances of all families of one pack together.
pub const MAX_PACK_INSTANCES: usize = 1024;
/// Parameters of one family (enumerated and derived together).
pub const MAX_FAMILY_PARAMS: usize = 6;
/// Whole numbers in one list value of a family parameter.
pub const MAX_PARAM_LIST: usize = 8;
/// Largest magnitude of a family parameter value.
pub const MAX_PARAM_MAGNITUDE: i64 = 1_000_000;
/// Longest family identifier in bytes: an instance is `<family>.<12 hex digits>` and
/// must itself be a task identifier of at most 64 bytes.
pub const MAX_FAMILY_ID_LEN: usize = 51;
/// Candidate examples of one ladder.
pub const MAX_LADDER_EXAMPLES: usize = 8;
/// Parts of a composite answer.
pub const MAX_ANSWER_PARTS: usize = 4;
/// Largest accepted port message, in bytes.
pub const MAX_WIRE_BYTES: usize = 64 * 1024;
/// Deepest accepted nesting of a port message (reference HARNESS.md: depth ≤ 12).
pub const MAX_WIRE_DEPTH: usize = 12;

/// Why a JSON text was refused before parsing.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum LimitError {
    /// The text is longer than allowed.
    #[error("input has {bytes} bytes, more than {max}")]
    TooLarge {
        /// Actual size in bytes.
        bytes: usize,
        /// Limit in bytes.
        max: usize,
    },
    /// Arrays and objects are nested deeper than allowed.
    #[error("input nests deeper than {max} levels")]
    TooDeep {
        /// Limit in levels.
        max: usize,
    },
}

/// Checks size and bracket nesting of a JSON text without parsing it. Brackets inside
/// strings (including escaped quotes) do not count. Malformed text is left to the parser.
pub fn check_json_limits(text: &str, max_bytes: usize, max_depth: usize) -> Result<(), LimitError> {
    if text.len() > max_bytes {
        return Err(LimitError::TooLarge {
            bytes: text.len(),
            max: max_bytes,
        });
    }
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for b in text.bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'[' | b'{' => {
                depth += 1;
                if depth > max_depth {
                    return Err(LimitError::TooDeep { max: max_depth });
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_counts_only_structure() {
        assert!(check_json_limits("[[[]]]", 100, 3).is_ok());
        assert_eq!(
            check_json_limits("[[[[]]]]", 100, 3),
            Err(LimitError::TooDeep { max: 3 })
        );
        assert!(check_json_limits(r#"["[[[[\"[[[["]"#, 100, 1).is_ok());
        assert!(check_json_limits(r#"{"a\\":[[]]}"#, 100, 3).is_ok());
    }

    #[test]
    fn size_limit() {
        assert_eq!(
            check_json_limits("[1,2]", 4, 3),
            Err(LimitError::TooLarge { bytes: 5, max: 4 })
        );
    }
}
