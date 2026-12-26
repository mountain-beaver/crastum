//! What practice replies and requests are checked for in common: the capped problem list,
//! the text rules and the rule each code is repaired by.

use std::borrow::Cow;

use serde_json::{Map, Value};

use super::checks::task_rule;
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
pub(crate) struct Problems {
    list: Vec<DraftProblem>,
    omitted: bool,
}

impl Problems {
    pub(crate) fn push(&mut self, code: &'static str, path: &str) {
        if self.list.len() < MAX_PROBLEMS {
            let path = cut_chars(path, MAX_PATH_CHARS);
            self.list.push(DraftProblem::new(code, path));
        } else {
            self.omitted = true;
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The problems so far.
    pub(super) fn list(&self) -> &[DraftProblem] {
        &self.list
    }

    pub(crate) fn into_vec(mut self, truncated: bool) -> Vec<DraftProblem> {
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
pub(crate) fn key_path(path: &str, key: &str) -> String {
    let key = cut_chars(key, MAX_SEGMENT_CHARS)
        .replace('~', "~0")
        .replace('/', "~1");
    cut_chars(&format!("{path}/{key}"), MAX_PATH_CHARS).to_string()
}

/// The reply as one JSON object: bare or in one code fence, within the limits before
/// parsing. Prose around it is refused, never searched.
pub(crate) fn reply_object(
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
pub(crate) fn unknown_fields(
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
pub(crate) fn text_fault(s: &str, max_chars: usize) -> Option<&'static str> {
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

/// Names Python prints in angle brackets in tracebacks and reprs. None is an element of
/// HTML or SVG.
const PYTHON_NAMES: [&str; 9] = [
    "module", "lambda", "genexpr", "listcomp", "dictcomp", "setcomp", "locals", "stdin", "string",
];
/// Type arguments of generics besides a single capital letter, none an element of HTML or
/// SVG. They count only directly after a name, as in `Vec<u8>`.
const TYPE_NAMES: [&str; 18] = [
    "String", "Integer", "str", "int", "float", "bool", "char", "u8", "u16", "u32", "u64", "usize",
    "i8", "i16", "i32", "i64", "f32", "f64",
];

/// Whether `before` leaves a tag open that already has an attribute: a `>` after it would
/// close that tag, whatever stands inside (`<a onclick=x <module>`).
fn tag_left_open(before: &str) -> bool {
    let b = before.as_bytes();
    // The name is read only after a `<`, so the runs never overlap.
    let opens = |i: usize| {
        if b[i] != b'<' || !b.get(i + 1).is_some_and(u8::is_ascii_alphabetic) {
            return false;
        }
        let name = b[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric())
            .count();
        b.get(i + 1 + name)
            .is_some_and(|&c| c.is_ascii_whitespace() || c == b'/')
    };
    (0..b.len())
        .find(|&i| opens(i))
        .is_some_and(|i| b[i..].contains(&b'='))
}

/// `s` with the angle brackets of code taken out, so that [`has_markup`] judges the rest:
/// only the names above, exactly, with nothing else between the brackets. The text itself
/// is not changed; the page draws it as text. One pass: the look back stops at the last `>`.
fn without_code_brackets(s: &str) -> Cow<'_, str> {
    let b = s.as_bytes();
    let (mut out, mut copied, mut last_close) = (String::new(), 0, 0);
    for (i, &c) in b.iter().enumerate() {
        if c == b'>' {
            last_close = i + 1;
        }
        if c != b'<' {
            continue;
        }
        let len = b[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric())
            .count();
        let end = i + 1 + len;
        if len == 0 || b.get(end) != Some(&b'>') {
            continue;
        }
        let name = &s[i + 1..end];
        let after_name = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let letter = len == 1 && b[i + 1].is_ascii_uppercase();
        let code =
            PYTHON_NAMES.contains(&name) || (after_name && (letter || TYPE_NAMES.contains(&name)));
        if code && !tag_left_open(&s[last_close..i]) {
            out.push_str(&s[copied..i]);
            // Not a space: `Vec<Vec<u8>>` must not turn into the tag `<Vec >`.
            out.push('_');
            copied = end + 1;
        }
    }
    if copied == 0 {
        Cow::Borrowed(s)
    } else {
        out.push_str(&s[copied..]);
        Cow::Owned(out)
    }
}

/// The drafter's prose rules for one text. A traceback and a generic type are not markup.
pub(crate) fn prose_fault(s: &str) -> Option<&'static str> {
    if has_url(s) {
        Some("prose_url")
    } else if has_markup(&without_code_brackets(s)) {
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
        "practice_core_missing" => {
            "The learner asked for a task: at least one task is a core task, graded by the app."
        }
        "practice_task_count" => "\"tasks\" holds at least 1 and at most \"count\" tasks.",
        "variant_accepts_mistake" => {
            "A wrong answer listed in the task's \"misconceptions\" is not plainly wrong in this variant. A variant asks for the same side of the rule as its task and never lists that answer in \"alt\": rewrite or drop the variant."
        }
        "right_option_stands_out" => {
            "The right option is much longer than every wrong one, so its length gives it away. Give the options about the same length and detail."
        }
        "option_without_reason" => {
            "\"misconceptions\" of a choice task has one entry for every wrong option, with a \"repair\" that says why that option is wrong."
        }
        "prompt_reveals_answer" => {
            "The prompt itself holds the accepted answer outside the gap. Ask without that word."
        }
        "choice_asked_before" | "repeats_earlier_question" => {
            "This question is in \"earlier_questions\". Ask about another case or another idea."
        }
        "unknown_task_kind" => "A task's \"kind\" is \"core\" or \"explain\".",
        "duplicate_key_point" => "Key points of one task must differ from each other.",
        "invalid" => "The reply breaks a rule of the app.",
        "goal_only_guessable" => {
            "A true or false or single-choice task (or a multi-select of 2, a sequence of 2) may appear only together with a later core task that cannot be guessed: text, numeric, integer, expression, multi_select of 3 or more, sequence of 3 or more. Otherwise use explain tasks."
        }
        "unknown_answer_kind" => {
            "The answer \"kind\" is one of text, numeric, integer, boolean, choice, multi_select, sequence, expression."
        }
        "scene_answer_mismatch" => "Scenes are not available: use another answer kind.",
        "scene_reveals_answer" => {
            "\"say\" holds an accepted answer. Name what to write without using that word."
        }
        "duplicate_entry" => {
            "Accepted answers differ from each other, and no \"alt\" entry is an accepted answer."
        }
        "unknown_point" => "\"matched\" holds only numbers of the listed key points.",
        _ => return task_rule(code).or_else(|| rule_for(code)),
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
            "practice_core_missing",
            "unknown_task_kind",
            "duplicate_key_point",
            "unknown_point",
            "variant_accepts_mistake",
            "right_option_stands_out",
            "option_without_reason",
            "prompt_reveals_answer",
            "repeats_earlier_question",
            "choice_asked_before",
            "invalid",
            "calc_missing",
            "calc_invalid",
            "calc_mismatch",
            "hint_reveals_answer",
            "same_option_text",
            "scene_reveals_answer",
            "duplicate_entry",
        ] {
            assert!(practice_rule(code).is_some(), "{code}");
        }
    }

    #[test]
    fn angle_brackets_of_code_are_not_markup() {
        for code in [
            "line 23, in <module>",
            "File \"<stdin>\", line 1, in <listcomp>",
            "<function f.<locals>.<lambda> at 0x7f2a>",
            "<generator object <genexpr> at 0x1>",
            "<bound method A.<lambda> of <__main__.A object at 0x1>>",
            "<frozen importlib._bootstrap>",
            "<class 'int'>",
            "Vec<T>",
            "Vec<Vec<u8>>",
            "Option<String> and List<int> and HashMap<K, V>",
            "fn first<T>(x: &[T]) -> Option<T>",
            "a < b > c",
            "0<x<1",
            "x = 1\nif i<n:\n    pass",
        ] {
            assert_eq!(prose_fault(code), None, "{code}");
        }
    }

    #[test]
    fn tags_of_html_and_svg_stay_markup() {
        for markup in [
            "<br>",
            "<b>bold</b>",
            "text<b>bold",
            "<script>alert(1)</script>",
            "<img src=x onerror=alert(1)>",
            "<svg onload=alert(1)>",
            "<svg/onload=alert(1)>",
            "<a href=x>",
            "<!-- c -->",
            "<T>",
            "<String>",
            "<Module>",
            "<module >",
            "<module/>",
            "</module>",
            "text<p>",
            "a<b> c",
            // A code token must not hide the tag around it.
            "<img src=x onerror=alert(1) <module>",
            "<a onmouseover=x <string>",
            "<svg/onload=x v<T>",
            "<a x=1 <T> <module>",
            "&lt;module&gt;",
        ] {
            assert_eq!(prose_fault(markup), Some("prose_markup"), "{markup}");
        }
        assert_eq!(
            prose_fault("<module> at https://evil.example"),
            Some("prose_url")
        );
    }

    #[test]
    fn a_long_run_of_brackets_is_read_in_one_pass() {
        for unit in ["<", "<module>", "<a x=", "v<T", "<<T>"] {
            let text = unit.repeat(200_000);
            let _ = prose_fault(&text);
        }
        let text = format!("{}<module>", "a".repeat(1_000_000));
        assert_eq!(prose_fault(&text), None);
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
