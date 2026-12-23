//! Checks the feedback on an answer. The reply only picks numbers of the request's key
//! points; their texts and the verdict are the host's.

use serde_json::{Map, Value};

use super::problems::{Problems, prose_fault, reply_object, text_fault, unknown_fields};
use super::{MAX_FEEDBACK_CHARS, RUBRIC_LIMITS, RubricGrade, RubricRequest, Verdict};
use crate::generate::DraftProblem;

pub(super) fn check(reply: &str, req: &RubricRequest) -> Result<RubricGrade, Vec<DraftProblem>> {
    let mut out = Problems::default();
    let grade = match reply_object(reply, RUBRIC_LIMITS.max_output_bytes) {
        Ok(root) => check_object(&root, req, &mut out),
        Err(code) => {
            out.push(code, "");
            None
        }
    };
    match grade {
        Some(grade) if out.is_empty() => Ok(grade),
        _ => Err(out.into_vec(false)),
    }
}

/// Which key points the reply names, by their place in the request.
fn matched(root: &Map<String, Value>, points: usize, out: &mut Problems) -> Vec<bool> {
    let mut hit = vec![false; points];
    let list = match root.get("matched") {
        Some(Value::Array(list)) => list,
        Some(_) => {
            out.push("wrong_type", "/matched");
            return hit;
        }
        None => {
            out.push("missing_field", "/matched");
            return hit;
        }
    };
    for (i, v) in list.iter().enumerate() {
        let path = format!("/matched/{i}");
        if !(v.is_u64() || v.is_i64()) {
            out.push("wrong_type", &path);
            continue;
        }
        let index = v
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .and_then(|n| n.checked_sub(1));
        match index.and_then(|n| hit.get_mut(n)) {
            Some(slot) => *slot = true,
            None => out.push("unknown_point", &path),
        }
    }
    hit
}

fn feedback(root: &Map<String, Value>, out: &mut Problems) -> Option<String> {
    let code = match root.get("feedback") {
        None => "missing_field",
        Some(Value::String(s)) => {
            match text_fault(s, MAX_FEEDBACK_CHARS).or_else(|| prose_fault(s)) {
                None => return Some(s.trim().to_string()),
                Some(code) => code,
            }
        }
        Some(_) => "wrong_type",
    };
    out.push(code, "/feedback");
    None
}

fn check_object(
    root: &Map<String, Value>,
    req: &RubricRequest,
    out: &mut Problems,
) -> Option<RubricGrade> {
    unknown_fields(root, &["matched", "feedback"], "", out);
    let hit = matched(root, req.key_points.len(), out);
    let feedback = feedback(root, out)?;
    let pick = |wanted: bool| -> Vec<String> {
        req.key_points
            .iter()
            .zip(&hit)
            .filter(|(_, h)| **h == wanted)
            .map(|(p, _)| p.clone())
            .collect()
    };
    let (matched_points, missing_points) = (pick(true), pick(false));
    let verdict = if matched_points.is_empty() {
        Verdict::Missed
    } else if missing_points.is_empty() {
        Verdict::Solid
    } else {
        Verdict::Partial
    };
    Some(RubricGrade {
        verdict,
        matched_points,
        missing_points,
        feedback,
    })
}
