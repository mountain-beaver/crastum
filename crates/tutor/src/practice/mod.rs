//! "Check understanding" (MVP v2, D-103): the active model turns the last turns of a
//! conversation into 1 to 3 short tasks, and gives point-by-point feedback on an answer in
//! the learner's own words. Pure: no I/O, builds for wasm32. The async sends are
//! `adapters::practice_run` and `adapters::rubric_run`.
//!
//! Two kinds of task, never mixed up:
//! - core tasks become a pack checked by `Pack::check_practice`; atlas-core grades them and
//!   they feed the review schedule;
//! - explain tasks stay outside the pack. A model judges them ([`RubricGrade`]), so they are
//!   labelled as a model's opinion and are never evidence.
//!
//! The conversation, the learner's answer and the model's reply are data, never instructions.

pub(crate) mod checks;
pub(crate) mod problems;
mod prompt;
mod rubric;
mod tasks;

use atlas_core::answer::normalize_text;
use serde::{Deserialize, Serialize};

use crate::chat::learner::{MAX_NOTE_CHARS, MissedNote, one_line};
use crate::chat::{CHAT_SKILL, ChatHistoryTurn, trimmed_history};
use crate::consent::{
    ApprovedRequest, ConsentError, Destination, Limits, Payload, PrepareError, PreparedRequest,
    RequestKind, derive_repair, prepare_payload,
};
use crate::generate::{DraftProblem, GeneratedPack, MAX_DRAFT_REQUEST_ID};
use crate::policy::Activity;
use crate::registry::SkillId;

/// Version of the practice prompt; recorded as the origin of the pack.
pub const PRACTICE_PROMPT_VERSION: &str = "micro-practice/8";
/// Whether a pack's recorded prompt version is that of a practice, of this or an earlier
/// version of the prompt.
pub fn is_practice_prompt(version: &str) -> bool {
    version.starts_with("micro-practice/")
}
/// Version of the rubric prompt.
pub const RUBRIC_PROMPT_VERSION: &str = "rubric/2";
/// Practice belongs to the conversation: the switch, slot and policy of free chat.
pub const PRACTICE_SKILL: SkillId = CHAT_SKILL;
/// Most tasks of one practice.
pub const MAX_TASKS: u8 = 3;
/// Silent repairs after the first reply, under the same approval.
pub const PRACTICE_REPAIRS: u8 = 1;
/// Fewest and most key points of an explain task.
pub const KEY_POINTS: (usize, usize) = (1, 6);
/// Longest key point, in characters.
pub const MAX_POINT_CHARS: usize = 300;
/// Longest prompt or sample answer of an explain task, in characters.
pub const MAX_EXPLAIN_CHARS: usize = 2000;
/// Longest answer of the learner to an explain task, in characters.
pub const MAX_ANSWER_CHARS: usize = 4000;
/// Longest feedback of a rubric, in characters.
pub const MAX_FEEDBACK_CHARS: usize = 1500;
/// Longest request for a task in the learner's words, in characters.
pub const MAX_ASK_CHARS: usize = 2000;
/// Most earlier check questions of the topic in a request (D-133).
pub const MAX_EARLIER: usize = 12;
/// Longest earlier question, in characters.
pub const MAX_EARLIER_CHARS: usize = 200;
/// Most recent misses in a request (D-133).
pub const MAX_MISSED: usize = 5;
/// Most points to remember.
pub const MAX_TAKEAWAYS: usize = 4;
/// Longest point to remember, in characters.
pub const MAX_TAKEAWAY_CHARS: usize = 200;
/// Longest thread ID or topic title of a request, in characters (the store's title limit).
const MAX_LABEL_CHARS: usize = 200;

/// Limits of the request for tasks: up to three tasks, each with its variants.
pub const PRACTICE_LIMITS: Limits = Limits {
    first_output_ms: 90_000,
    total_ms: 240_000,
    max_output_tokens: 6144,
    max_output_bytes: 64 * 1024,
};
/// Limits of the request for feedback.
pub const RUBRIC_LIMITS: Limits = Limits {
    first_output_ms: 90_000,
    total_ms: 180_000,
    max_output_tokens: 1500,
    max_output_bytes: 32 * 1024,
};

/// What the host asks for: it reads the turns from the store, the page only names the thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PracticeRequest {
    /// Thread.
    pub thread_id: String,
    /// The pack ID the host assigns to the core tasks.
    pub pack_id: String,
    /// Title of the topic.
    pub topic_title: String,
    /// Tasks asked for, 1 to [`MAX_TASKS`].
    pub count: u8,
    /// The conversation, oldest first; trimmed as for free chat.
    pub turns: Vec<ChatHistoryTurn>,
    /// The learner's own words, when they asked for a task.
    pub ask: Option<String>,
    /// Questions of earlier checks of the topic, newest first ([`earlier_questions`]).
    pub earlier: Vec<String>,
    /// Recent misses of the learner, as [`crate::chat::learner::LearnerNote`] cleans them.
    pub missed: Vec<MissedNote>,
    /// Points of the last check that no task has proved ([`unchecked_points`], D-134).
    pub unchecked: Vec<String>,
}

/// Kept points as they may leave the device: at most [`MAX_TAKEAWAYS`], under the rules of a
/// point from the model. The page kept them, so they are checked again; what fails is left out.
pub fn unchecked_points(kept: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in kept {
        // A cut point would be a wrong one: what is still too long fails below.
        let text = one_line(&text, 2 * MAX_TAKEAWAY_CHARS);
        let known = |t: &String| normalize_text(t, false) == normalize_text(&text, false);
        if out.len() < MAX_TAKEAWAYS && tasks::point_ok(&text) && !out.iter().any(known) {
            out.push(text);
        }
    }
    out
}

/// Stored questions as they may leave the device: one line each, without marks, none twice,
/// at most [`MAX_EARLIER`] of [`MAX_EARLIER_CHARS`].
pub fn earlier_questions(stored: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for question in stored {
        if out.len() == MAX_EARLIER {
            break;
        }
        let question = one_line(&atlas_core::marks::strip(&question), MAX_EARLIER_CHARS);
        if !question.is_empty() && !out.contains(&question) {
            out.push(question);
        }
    }
    out
}

/// A point to remember after a check, written by the model: plain text, never evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Takeaway {
    /// The point.
    pub text: String,
    /// Places in the steps (from 0) of the tasks that check it; may be empty.
    pub tasks: Vec<usize>,
}

/// An answer in the learner's own words, to be compared with the key points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RubricRequest {
    /// Thread.
    pub thread_id: String,
    /// The task.
    pub prompt: String,
    /// What a full answer mentions.
    pub key_points: Vec<String>,
    /// The learner's answer.
    pub learner_answer: String,
}

/// Why a practice or rubric request is refused before anything is prepared.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PracticeError {
    /// A field is outside its limits.
    #[error("{field} {reason}")]
    Invalid {
        /// Field.
        field: &'static str,
        /// Rule.
        reason: &'static str,
    },
    /// Activity, request ID or destination refused.
    #[error(transparent)]
    Prepare(#[from] PrepareError),
}

/// One task of a practice, in the order shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PracticeStep {
    /// A task of the practice's pack, graded by atlas-core.
    Core {
        /// Task ID in the pack.
        task_id: String,
    },
    /// A task answered in the learner's own words, judged by a model.
    Explain {
        /// What to explain.
        prompt: String,
        /// What a full answer mentions.
        key_points: Vec<String>,
        /// A good answer, shown after the learner's.
        sample_answer: String,
    },
}

/// A checked practice.
#[derive(Debug, Clone, PartialEq)]
pub struct Practice {
    /// Title.
    pub title: String,
    /// 1 to [`MAX_TASKS`] steps.
    pub steps: Vec<PracticeStep>,
    /// The core tasks; `None` when every step is an explain task.
    pub pack: Option<GeneratedPack>,
    /// Up to [`MAX_TAKEAWAYS`] points to remember; empty when the reply gave no good one.
    pub takeaways: Vec<Takeaway>,
}

/// How well an answer covers the key points, in a model's opinion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Every key point is there.
    Solid,
    /// Some are.
    Partial,
    /// None is.
    Missed,
}

/// Feedback on an explain answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RubricGrade {
    /// Derived from the points, never taken from the reply.
    pub verdict: Verdict,
    /// Key points the answer covers, exactly as in the request.
    pub matched_points: Vec<String>,
    /// The other key points, exactly as in the request.
    pub missing_points: Vec<String>,
    /// A short comment for the learner (plain text).
    pub feedback: String,
}

fn invalid(field: &'static str, reason: &'static str) -> PracticeError {
    PracticeError::Invalid { field, reason }
}

/// A request field: not blank, at most `max` characters, no control characters except
/// line breaks and tabs.
fn check_field(field: &'static str, value: &str, max: usize) -> Result<(), PracticeError> {
    match problems::text_fault(value, max) {
        None => Ok(()),
        Some("empty_text") => Err(invalid(field, "must not be empty")),
        Some("text_too_long") => Err(invalid(field, "is too long")),
        Some(_) => Err(invalid(field, "must not contain control characters")),
    }
}

impl PracticeRequest {
    fn check(&self) -> Result<(), PracticeError> {
        check_field("thread_id", &self.thread_id, MAX_LABEL_CHARS)?;
        if atlas_core::model::check_id(&self.pack_id).is_err() {
            return Err(invalid("pack_id", "is not a valid identifier"));
        }
        check_field("topic_title", &self.topic_title, MAX_LABEL_CHARS)?;
        if !(1..=MAX_TASKS).contains(&self.count) {
            return Err(invalid("count", "must be from 1 to 3"));
        }
        if let Some(ask) = &self.ask {
            // Typed text may carry Windows line ends.
            check_field("ask", &ask.replace("\r\n", "\n"), MAX_ASK_CHARS)?;
        }
        // Nothing beyond what the learner was told may leave the device (D-133).
        let long = |s: &String, max: usize| s.chars().nth(max).is_some();
        if self.earlier.len() > MAX_EARLIER {
            return Err(invalid("earlier", "has too many questions"));
        }
        if self.earlier.iter().any(|q| long(q, MAX_EARLIER_CHARS)) {
            return Err(invalid("earlier", "holds a question that is too long"));
        }
        if self.missed.len() > MAX_MISSED {
            return Err(invalid("missed", "has too many entries"));
        }
        let texts = |m: &MissedNote| {
            [&m.name, &m.question, &m.answer, &m.why]
                .into_iter()
                .any(|s| long(s, MAX_NOTE_CHARS))
        };
        if self.missed.iter().any(texts) {
            return Err(invalid("missed", "holds a text that is too long"));
        }
        if self.unchecked.len() > MAX_TAKEAWAYS
            || self.unchecked.iter().any(|p| long(p, MAX_TAKEAWAY_CHARS))
        {
            return Err(invalid("unchecked", "holds too many points or a long one"));
        }
        // Any stored thread is accepted: long ones are trimmed, not refused.
        if trimmed_history(&self.turns).is_empty() {
            return Err(invalid("turns", "must not be empty"));
        }
        Ok(())
    }

    fn payload(&self) -> Payload {
        Payload {
            system: prompt::PRACTICE_SYSTEM.to_string(),
            user: prompt::practice_text(self),
        }
    }
}

impl RubricRequest {
    fn check(&self) -> Result<(), PracticeError> {
        check_field("thread_id", &self.thread_id, MAX_LABEL_CHARS)?;
        check_field("prompt", &self.prompt, MAX_EXPLAIN_CHARS)?;
        let points: Vec<&str> = self.key_points.iter().map(String::as_str).collect();
        if let Some((_, code)) = problems::point_faults(&points).first() {
            let reason = match *code {
                "too_few_items" => "must not be empty",
                "too_many_items" => "has too many points",
                "empty_text" => "holds a blank point",
                "text_too_long" => "holds a point that is too long",
                "duplicate_key_point" => "holds a point twice",
                _ => "must not contain control characters",
            };
            return Err(invalid("key_points", reason));
        }
        // Typed text may carry Windows line ends.
        let answer = self.learner_answer.replace("\r\n", "\n");
        check_field("learner_answer", &answer, MAX_ANSWER_CHARS)
    }

    fn payload(&self) -> Payload {
        Payload {
            system: prompt::RUBRIC_SYSTEM.to_string(),
            user: prompt::rubric_text(self),
        }
    }
}

/// Prepares the request for tasks (kind `practice`, [`PRACTICE_REPAIRS`] in the digest).
pub fn prepare_practice(
    request_id: &str,
    activity: Activity,
    req: &PracticeRequest,
    destination: Destination,
) -> Result<PreparedRequest, PracticeError> {
    req.check()?;
    // The repair appends `.r1` and must still be a valid ID.
    if request_id.len() > MAX_DRAFT_REQUEST_ID {
        return Err(invalid("request_id", "is too long"));
    }
    Ok(prepare_payload(
        request_id,
        PRACTICE_SKILL,
        RequestKind::Practice {
            thread_id: req.thread_id.clone(),
            attempt: 0,
            max_repairs: PRACTICE_REPAIRS,
        },
        activity,
        destination,
        PRACTICE_LIMITS,
        req.payload(),
    )?)
}

/// The repair budget of `first` when it is the approved first request of exactly `req`.
pub(crate) fn approved_budget(first: &ApprovedRequest, req: &PracticeRequest) -> Option<u8> {
    let RequestKind::Practice {
        thread_id,
        attempt: 0,
        max_repairs,
    } = first.kind()
    else {
        return None;
    };
    let expected = req.payload().for_destination(first.destination());
    let bound = thread_id == req.thread_id
        && first.skill() == PRACTICE_SKILL
        && max_repairs <= PRACTICE_REPAIRS
        && &expected == first.payload();
    bound.then_some(max_repairs)
}

/// Whether `approved` is the approved request for feedback on exactly `req`.
#[cfg(feature = "adapters")]
pub(crate) fn approved_rubric(approved: &ApprovedRequest, req: &RubricRequest) -> bool {
    let kind = RequestKind::Rubric {
        thread_id: req.thread_id.clone(),
    };
    approved.kind() == kind
        && approved.skill() == PRACTICE_SKILL
        && &req.payload().for_destination(approved.destination()) == approved.payload()
}

/// Checks one reply. `Err` lists every problem, in the form a repair sends back.
/// The record of the pack is made by the caller.
pub fn check_practice(
    reply: &str,
    truncated: bool,
    req: &PracticeRequest,
) -> Result<CheckedPractice, Vec<DraftProblem>> {
    tasks::check(reply, truncated, req)
}

/// What can be shown of a reply that [`check_practice`] refused, when no better one comes: a
/// task whose question gives its answer away or was asked before is left out, and what only
/// makes a check weaker is accepted. `None` when anything else is wrong or nothing is left.
pub(crate) fn settle_practice(reply: &str, req: &PracticeRequest) -> Option<CheckedPractice> {
    tasks::settle(reply, req)
}

/// What [`check_practice`] accepts: a [`Practice`] before its pack has a record.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedPractice {
    /// Title.
    pub title: String,
    /// Steps.
    pub steps: Vec<PracticeStep>,
    /// The core tasks as a pack.
    pub pack: Option<atlas_core::pack::Pack>,
    /// Points to remember.
    pub takeaways: Vec<Takeaway>,
}

/// The repair of an approved request for tasks.
pub fn repair_practice(
    first: &ApprovedRequest,
    req: &PracticeRequest,
    attempt: u8,
    previous: &str,
    problems: &[DraftProblem],
) -> Result<ApprovedRequest, ConsentError> {
    let Some(max_repairs) = approved_budget(first, req) else {
        return Err(ConsentError::WrongKind);
    };
    derive_repair(
        first,
        attempt,
        prompt::repair_text(req, attempt, max_repairs, previous, problems),
    )
}

/// Prepares the request for feedback (kind `rubric`).
pub fn prepare_rubric(
    request_id: &str,
    activity: Activity,
    req: &RubricRequest,
    destination: Destination,
) -> Result<PreparedRequest, PracticeError> {
    req.check()?;
    Ok(prepare_payload(
        request_id,
        PRACTICE_SKILL,
        RequestKind::Rubric {
            thread_id: req.thread_id.clone(),
        },
        activity,
        destination,
        RUBRIC_LIMITS,
        req.payload(),
    )?)
}

/// Checks the feedback: points count only when they are key points of the request.
pub fn check_rubric(reply: &str, req: &RubricRequest) -> Result<RubricGrade, Vec<DraftProblem>> {
    rubric::check(reply, req)
}
