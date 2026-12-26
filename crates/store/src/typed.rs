//! Whether data holds what builds from before it cannot read: a typed text answer, a task
//! with variants, a review answer to a variant, an opened solution behind a card. Such a
//! batch, snapshot or backup gets a newer version number, so an older app stops at it and
//! says so instead of leaving its cards out. A wrong answer that brings its card back
//! tomorrow is written as every build reads it.

use atlas_core::answer::Answer;
use serde::Serialize;
use serde_json::Value;

use crate::export::KeptAttempt;
use crate::study::ReviewAnswerRecord;
use crate::sync::Event;

/// Whether a member named `answer` or `expected`, at any depth, is of kind `text`: the key
/// of a task, a run item or a submitted answer. (A hint of words is `content`, not this.)
fn in_value(v: &Value) -> bool {
    match v {
        Value::Object(map) => map.iter().any(|(k, v)| {
            (matches!(k.as_str(), "answer" | "expected") && v["kind"] == "text") || in_value(v)
        }),
        Value::Array(items) => items.iter().any(in_value),
        _ => false,
    }
}

/// [`in_value`] for a record as it is written. What cannot be checked counts as holding one:
/// an older app then stops, and loses nothing.
pub(crate) fn in_record<T: Serialize>(record: &T) -> bool {
    serde_json::to_value(record).map_or(true, |v| in_value(&v))
}

/// The same for a pack, which travels as JSON text.
pub(crate) fn in_pack(body: &str) -> bool {
    let varies = |v: &Value| {
        let tasks = v["tasks"].as_array().into_iter().flatten();
        tasks.into_iter().any(|t| !t["variants"].is_null())
    };
    serde_json::from_str::<Value>(body).map_or(true, |v| in_value(&v) || varies(&v))
}

/// The same for an answer of the review queue.
pub(crate) fn in_answer(r: &ReviewAnswerRecord) -> bool {
    r.variant != 0 || in_record(r)
}

/// The same for the attempt behind a card.
pub(crate) fn in_kept(a: &KeptAttempt) -> bool {
    a.answer.is_null() || in_record(a)
}

/// Whether the learner said "I don't know": builds before version 3 of a batch and 7 of a
/// backup cannot read it.
fn is_unknown(answer: &Value) -> bool {
    answer["kind"] == "unknown"
}

pub(crate) fn unknown_in_answer(r: &ReviewAnswerRecord) -> bool {
    r.answer == Answer::Unknown
}

pub(crate) fn unknown_in_kept(a: &KeptAttempt) -> bool {
    is_unknown(&a.answer)
}

pub(crate) fn unknown_in_events(events: &[Event]) -> bool {
    events.iter().any(|e| match e {
        Event::ReviewAnswer { record, .. } => unknown_in_answer(record),
        Event::ReviewLog(l) => unknown_in_kept(&l.kept),
        Event::ReviewBaseline { kept, .. } => unknown_in_kept(kept),
        _ => false,
    })
}

pub(crate) fn in_events(events: &[Event]) -> bool {
    events.iter().any(|e| match e {
        Event::Pack { body, .. } => in_pack(body),
        Event::ReviewAnswer { record, .. } => in_answer(record),
        Event::ReviewLog(l) => in_kept(&l.kept),
        Event::ReviewBaseline { kept, .. } => in_kept(kept),
        other => in_record(other),
    })
}
