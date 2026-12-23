//! What practice replies and requests are checked for in common: the capped problem list,
//! the text rules and the rule each code is repaired by.

use serde_json::{Map, Value};

use super::{KEY_POINTS, MAX_POINT_CHARS};
use crate::contract::extract_json;
use crate::generate::DraftProblem;
use crate::generate::rules::{MAX_PATH_CHARS, cut_chars, has_markup, has_url, rule_for};

/// Most problems kept of one reply: a hostile reply must not grow past its own size.
const MAX_PROBLEMS: usize = 100;
/// Longest key of a reply kept in a path, in characters.
const MAX_SEGMENT_CHARS: usize = 64;

/// The problems of one reply, capped.
#[derive(Default)]
pub(super) struct Problems {
    list: Vec<DraftProblem>,
    omitted: bool,
}

impl Problems {
    pub(super) fn push(&mut self, code: &'static str, path: &str) {
        if self.list.len() < MAX_PROBLEMS {
            let path = cut_chars(path, MAX_PATH_CHARS);
            self.list.push(DraftProblem::new(code, path));
        } else {
            self.omitted = true;
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub(super) fn into_vec(mut self, truncated: bool) -> Vec<DraftProblem> {
        if self.omitted {
            self.list.push(DraftProblem::new("too_many_issues", ""));
        }
        if truncated {
            self.list
                .insert(0, DraftProblem::new("reply_truncated", ""));
        }
        self.list
    }
}

/// `path` with one more key of a reply, cut and escaped as in a JSON Pointer.
pub(super) fn key_path(path: &str, key: &str) -> String {
    let key = cut_chars(key, MAX_SEGMENT_CHARS)
        .replace('~', "~0")
        .replace('/', "~1");
    cut_chars(&format!("{path}/{key}"), MAX_PATH_CHARS).to_string()
}

/// The reply as one JSON object: bare or in one code fence, within the limits before
/// parsing. Prose around it is refused, never searched.
pub(super) fn reply_object(
    reply: &str,
    max_bytes: usize,
) -> Result<Map<String, Value>, &'static str> {
    let text = extract_json(reply);
    atlas_core::limits::check_json_limits(text, max_bytes, atlas_core::limits::MAX_PACK_DEPTH)
        .map_err(|e| match e {
            atlas_core::limits::LimitError::TooLarge { .. } => "too_large",
            atlas_core::limits::LimitError::TooDeep { .. } => "too_deep",
        })?;
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => Ok(map),
        Ok(_) => Err("wrong_type"),
        Err(_) => Err("json_syntax"),
    }
}

/// Reports every field of `map` that is not in `allowed`.
pub(super) fn unknown_fields(
    map: &Map<String, Value>,
    allowed: &[&str],
    path: &str,
    out: &mut Problems,
) {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            out.push("unknown_field", &key_path(path, key));
        }
    }
}

/// The rule a plain text breaks, in the order the core checks them.
pub(super) fn text_fault(s: &str, max_chars: usize) -> Option<&'static str> {
    if s.trim().is_empty() {
        Some("empty_text")
    } else if s.chars().nth(max_chars).is_some() {
        Some("text_too_long")
    } else if s.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        Some("control_character")
    } else {
        None
    }
}

/// The rules of a list of key points, the same for a reply and for a rubric request:
/// `(index, code)`, `None` for the list itself. Only the first [`KEY_POINTS`] are read.
pub(super) fn point_faults(points: &[&str]) -> Vec<(Option<usize>, &'static str)> {
    let mut out = Vec::new();
    if points.len() < KEY_POINTS.0 {
        out.push((None, "too_few_items"));
    } else if points.len() > KEY_POINTS.1 {
        out.push((None, "too_many_items"));
    }
    let mut seen: Vec<String> = Vec::new();
    for (i, point) in points.iter().take(KEY_POINTS.1).enumerate() {
        if let Some(code) = text_fault(point, MAX_POINT_CHARS) {
            out.push((Some(i), code));
            continue;
        }
        let folded = point.trim().to_lowercase();
        if seen.contains(&folded) {
            out.push((Some(i), "duplicate_key_point"));
        }
        seen.push(folded);
    }
    out
}

/// The drafter's prose rules for one text.
pub(super) fn prose_fault(s: &str) -> Option<&'static str> {
    if has_url(s) {
        Some("prose_url")
    } else if has_markup(s) {
        Some("prose_markup")
    } else {
        None
    }
}

/// [`prose_fault`] for every string of a parsed reply (the depth is already bounded).
pub(super) fn prose_walk(v: &Value, path: &str, out: &mut Problems) {
    match v {
        Value::String(s) => {
            if let Some(code) = prose_fault(s) {
                out.push(code, path);
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                prose_walk(item, &format!("{path}/{i}"), out);
            }
        }
        Value::Object(map) => {
            for (key, item) in map {
                prose_walk(item, &key_path(path, key), out);
            }
        }
        _ => {}
    }
}

/// The rule of `code` as told to the model: the practice's own words where the drafter's
/// row speaks of a lesson pack, otherwise the drafter's row.
pub(super) fn practice_rule(code: &str) -> Option<&'static str> {
    let own = match code {
        "json_syntax" => "The reply must be exactly one JSON object, with no text around it.",
        "reply_truncated" => {
            "The reply stopped at the output limit, so the JSON is cut off. Write fewer tasks and shorter texts."
        }
        "practice_task_count" => "\"tasks\" holds at least 1 and at most \"count\" tasks.",
        "unknown_task_kind" => "A task's \"kind\" is \"core\" or \"explain\".",
        "duplicate_key_point" => "Key points of one task must differ from each other.",
        "invalid" => "The reply breaks a rule of the app.",
        "goal_only_guessable" => {
            "A true or false or single-choice task (or a multi-select of 2, a sequence of 2) may appear only together with a later core task that cannot be guessed: numeric, integer, expression, multi_select of 3 or more, sequence of 3 or more. Otherwise use explain tasks."
        }
        "unknown_answer_kind" => {
            "The answer \"kind\" is one of numeric, integer, boolean, choice, multi_select, sequence, expression."
        }
        "scene_answer_mismatch" => "Scenes are not available: use another answer kind.",
        "unknown_point" => "\"matched\" holds only numbers of the listed key points.",
        _ => return rule_for(code),
    };
    Some(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_of_this_module_has_a_rule() {
        for code in [
            "json_syntax",
            "too_large",
            "too_deep",
            "wrong_type",
            "missing_field",
            "unknown_field",
            "empty_text",
            "text_too_long",
            "control_character",
            "too_few_items",
            "too_many_items",
            "too_many_issues",
            "prose_url",
            "prose_markup",
            "reply_truncated",
            "practice_task_count",
            "unknown_task_kind",
            "duplicate_key_point",
            "unknown_point",
            "invalid",
        ] {
            assert!(practice_rule(code).is_some(), "{code}");
        }
    }

    #[test]
    fn the_problem_list_is_capped() {
        let mut p = Problems::default();
        for _ in 0..MAX_PROBLEMS + 5 {
            p.push("empty_text", &"x".repeat(1000));
        }
        let list = p.into_vec(false);
        assert_eq!(list.len(), MAX_PROBLEMS + 1);
        assert_eq!(list[MAX_PROBLEMS].code, "too_many_issues");
        assert!(list[0].path.chars().count() <= MAX_PATH_CHARS);
    }
}
