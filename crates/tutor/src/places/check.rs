//! Checks the two replies. A text is stored on one line, so white space is folded first and
//! every rule is applied to what would be stored.

use atlas_core::goals::{
    GoalDraft, MAX_ABOUT_CHARS, MAX_GOAL_NAME_CHARS, MAX_GOAL_STEPS, MAX_STEP_TITLE_CHARS,
    STEP_MINUTES, StepDraft,
};
use atlas_core::model::check_id;
use atlas_core::places::{MAX_SEARCH_WORD_CHARS, MAX_SEARCH_WORDS, Subject, check_words};
use serde_json::{Map, Value};

use super::{
    GOAL_LIMITS, GoalRequest, LABEL_LIMITS, MAX_LABEL_TITLE_CHARS, MIN_GOAL_STEPS,
    MIN_SEARCH_WORDS, TITLE_WORDS, TopicLabel,
};
use crate::generate::DraftProblem;
use crate::practice::problems::{Problems, prose_fault, reply_object, text_fault, unknown_fields};

/// Most search words of a reply that are looked at: a reply may be full of them.
const MAX_WORDS_READ: usize = 4 * MAX_SEARCH_WORDS;

type Object = Map<String, Value>;

/// Reads a reply with `read`. Its value counts only when nothing was wrong.
fn whole<T>(
    reply: &str,
    max_bytes: usize,
    truncated: bool,
    read: impl FnOnce(&Object, &mut Problems) -> Option<T>,
) -> Result<T, Vec<DraftProblem>> {
    let mut out = Problems::default();
    let value = match reply_object(reply, max_bytes) {
        Ok(root) => read(&root, &mut out),
        Err(code) => {
            out.push(code, "");
            None
        }
    };
    match value {
        Some(value) if out.is_empty() => Ok(value),
        _ => {
            if out.is_empty() {
                out.push("invalid", "");
            }
            Err(out.into_vec(truncated))
        }
    }
}

/// Characters nobody sees that change how a text reads: direction marks, zero-width spaces
/// and tags. The joiners of scripts and emoji stay.
fn hidden(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
        | '\u{e0000}'..='\u{e007f}')
}

/// The rule a one-line text breaks.
fn line_fault(s: &str, max: usize) -> Option<&'static str> {
    text_fault(s, max)
        .or_else(|| s.chars().any(hidden).then_some("control_character"))
        .or_else(|| prose_fault(s))
}

/// A text of the reply as it would be stored.
fn line(v: Option<&Value>, path: &str, max: usize, out: &mut Problems) -> Option<String> {
    let code = match v {
        None => "missing_field",
        Some(Value::String(s)) => {
            let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
            match line_fault(&s, max) {
                None => return Some(s),
                Some(code) => code,
            }
        }
        Some(_) => "wrong_type",
    };
    out.push(code, path);
    None
}

/// [`line`] for a text that may be blank.
fn optional_line(v: Option<&Value>, path: &str, max: usize, out: &mut Problems) -> Option<String> {
    match v {
        Some(Value::String(s)) if s.trim().is_empty() => Some(String::new()),
        v => line(v, path, max, out),
    }
}

fn subject(v: Option<&Value>, out: &mut Problems) -> Option<Subject> {
    let code = match v {
        None => "missing_field",
        Some(Value::String(s)) => match Subject::parse(s) {
            Some(s) => return Some(s),
            None => "unknown_subject",
        },
        Some(_) => "wrong_type",
    };
    out.push(code, "/subject");
    None
}

fn list<'a>(v: Option<&'a Value>, path: &str, out: &mut Problems) -> Option<&'a [Value]> {
    let code = match v {
        None => "missing_field",
        Some(Value::Array(items)) => return Some(items),
        Some(_) => "wrong_type",
    };
    out.push(code, path);
    None
}

fn count(n: usize, (min, max): (usize, usize), path: &str, out: &mut Problems) {
    if n < min {
        out.push("too_few_items", path);
    } else if n > max {
        out.push("too_many_items", path);
    }
}

// ---------------------------------------------------------------- the name of a topic

pub(super) fn label(reply: &str, truncated: bool) -> Result<TopicLabel, Vec<DraftProblem>> {
    whole(
        reply,
        LABEL_LIMITS.max_output_bytes,
        truncated,
        |root, out| {
            unknown_fields(root, &["title", "subject", "words"], "", out);
            let title = title(root, out);
            let subject = subject(root.get("subject"), out);
            let words = words(root, out);
            Some(TopicLabel {
                title: title?,
                subject: subject?,
                words: words?,
            })
        },
    )
}

fn title(root: &Object, out: &mut Problems) -> Option<String> {
    let s = line(root.get("title"), "/title", MAX_LABEL_TITLE_CHARS, out)?;
    let s = s.trim_end_matches('.').trim_end();
    if TITLE_WORDS.contains(&s.split(' ').count()) {
        return Some(s.to_string());
    }
    out.push("title_words", "/title");
    None
}

/// The search words. The same word in two languages ("atom") is one entry.
fn words(root: &Object, out: &mut Problems) -> Option<Vec<String>> {
    let items = list(root.get("words"), "/words", out)?;
    if items.len() > MAX_WORDS_READ {
        out.push("too_many_items", "/words");
        return None;
    }
    let mut words: Vec<String> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let path = format!("/words/{i}");
        let Some(w) = line(Some(item), &path, MAX_SEARCH_WORD_CHARS, out) else {
            continue;
        };
        if !words.iter().any(|x| x.to_lowercase() == w.to_lowercase()) {
            words.push(w);
        }
    }
    let bounds = (MIN_SEARCH_WORDS, MAX_SEARCH_WORDS);
    count(words.len(), bounds, "/words", out);
    // The rule of the store has the last word.
    check_words(&words).ok().map(|()| words)
}

// ---------------------------------------------------------------- the route to a goal

pub(super) fn goal(
    reply: &str,
    truncated: bool,
    req: &GoalRequest,
) -> Result<GoalDraft, Vec<DraftProblem>> {
    whole(
        reply,
        GOAL_LIMITS.max_output_bytes,
        truncated,
        |root, out| {
            unknown_fields(root, &["name", "about", "subject", "steps"], "", out);
            let name = line(root.get("name"), "/name", MAX_GOAL_NAME_CHARS, out);
            let about = optional_line(root.get("about"), "/about", MAX_ABOUT_CHARS, out);
            let subject = req.subject.or_else(|| subject(root.get("subject"), out));
            let steps = steps(root, out);
            let draft = GoalDraft {
                name: name?,
                about: about?,
                subject: subject?,
                steps: steps?,
            };
            // The rule of the store has the last word.
            draft.check().ok().map(|()| draft)
        },
    )
}

fn steps(root: &Object, out: &mut Problems) -> Option<Vec<StepDraft>> {
    let items = list(root.get("steps"), "/steps", out)?;
    let bounds = (MIN_GOAL_STEPS, MAX_GOAL_STEPS);
    count(items.len(), bounds, "/steps", out);
    let mut before: Vec<&str> = Vec::new();
    let mut steps = Vec::new();
    for (i, item) in items.iter().take(MAX_GOAL_STEPS).enumerate() {
        let path = format!("/steps/{i}");
        let Some(item) = item.as_object() else {
            out.push("wrong_type", &path);
            continue;
        };
        steps.extend(step(item, &path, &before, out));
        // Also of a step with another fault, so that what follows is not blamed for it.
        before.extend(item.get("id").and_then(Value::as_str));
    }
    Some(steps)
}

fn step(item: &Object, path: &str, before: &[&str], out: &mut Problems) -> Option<StepDraft> {
    let at = |field: &str| format!("{path}/{field}");
    let fields = ["id", "title", "about", "minutes", "requires"];
    unknown_fields(item, &fields, path, out);
    let id = match item.get("id") {
        None => Err("missing_field"),
        Some(Value::String(s)) if check_id(s).is_err() => Err("bad_step_id"),
        Some(Value::String(s)) if before.contains(&s.as_str()) => Err("duplicate_step"),
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err("wrong_type"),
    };
    let id = id.map_err(|code| out.push(code, &at("id"))).ok();
    let title = line(item.get("title"), &at("title"), MAX_STEP_TITLE_CHARS, out);
    let about = optional_line(item.get("about"), &at("about"), MAX_ABOUT_CHARS, out);
    let minutes = match item.get("minutes").map(Value::as_u64) {
        None => Err("missing_field"),
        Some(Some(n)) => match u32::try_from(n) {
            Ok(n) if STEP_MINUTES.contains(&n) => Ok(n),
            _ => Err("step_minutes"),
        },
        Some(None) => Err("step_minutes"),
    };
    let minutes = minutes.map_err(|code| out.push(code, &at("minutes"))).ok();
    let requires = requires(item, &at("requires"), before, out);
    Some(StepDraft {
        id: id?,
        title: title?,
        about: about?,
        minutes: minutes?,
        requires: requires?,
    })
}

fn requires(item: &Object, path: &str, before: &[&str], out: &mut Problems) -> Option<Vec<String>> {
    let mut named: Vec<String> = Vec::new();
    for (i, r) in list(item.get("requires"), path, out)?.iter().enumerate() {
        match r.as_str() {
            Some(r) if before.contains(&r) => {
                if !named.iter().any(|n| n == r) {
                    named.push(r.to_string());
                }
            }
            Some(_) => out.push("unknown_step", &format!("{path}/{i}")),
            None => out.push("wrong_type", &format!("{path}/{i}")),
        }
    }
    Some(named)
}
