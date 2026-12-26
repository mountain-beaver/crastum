//! Two small requests about where things are kept (D-118, D-121): the name, the subject and
//! the search words of a topic, and the route to a goal. Pure: no I/O, builds for wasm32.
//! The async sends are `adapters::label_run` and `adapters::goal_run`.
//!
//! The learner's texts, the conversation and the reply of the model are data, never
//! instructions. A reply is used only when all of it passes the checks; nothing of a bad
//! one is kept.

mod check;
mod prompt;

use atlas_core::goals::GoalDraft;
use atlas_core::places::Subject;

use crate::chat::CHAT_SKILL;
use crate::consent::{
    ApprovedRequest, ConsentError, Destination, Limits, Payload, PrepareError, PreparedRequest,
    RequestKind, derive_repair, prepare_payload,
};
use crate::generate::{DraftProblem, MAX_DRAFT_REQUEST_ID};
use crate::policy::Activity;
use crate::practice::problems::text_fault;
use crate::registry::SkillId;

/// Version of the prompt that names a topic.
pub const LABEL_PROMPT_VERSION: &str = "topic-label/3";
/// Version of the prompt that drafts a route.
pub const GOAL_PROMPT_VERSION: &str = "goal-draft/3";
/// Naming belongs to the conversation: the switch, slot and policy of free chat.
pub const LABEL_SKILL: SkillId = CHAT_SKILL;
/// A route is planning: the switch and policy of the curriculum skill.
pub const GOAL_SKILL: SkillId = SkillId::Curriculum;
/// Silent repairs of a route after the first reply, under the same approval. A name has none.
pub const GOAL_REPAIRS: u8 = 1;

/// Words of a title.
pub const TITLE_WORDS: std::ops::RangeInclusive<usize> = 2..=5;
/// Longest title, in characters.
pub const MAX_LABEL_TITLE_CHARS: usize = 80;
/// Fewest search words (at most `atlas_core::places::MAX_SEARCH_WORDS`).
pub const MIN_SEARCH_WORDS: usize = 6;
/// Fewest steps of a drafted route (at most `atlas_core::goals::MAX_GOAL_STEPS`). The
/// prompt asks for six to nine; a small goal may take fewer.
pub const MIN_GOAL_STEPS: usize = 2;
/// Longest goal in the learner's words, in characters.
pub const MAX_GOAL_CHARS: usize = 1000;
/// Most characters of the question and of the reply that naming reads; the rest is cut.
const LABEL_TEXT_CHARS: (usize, usize) = (2000, 4000);

/// Limits of naming.
pub const LABEL_LIMITS: Limits = Limits {
    first_output_ms: 60_000,
    total_ms: 120_000,
    max_output_tokens: 1500,
    max_output_bytes: 16 * 1024,
};
/// Limits of drafting a route.
pub const GOAL_LIMITS: Limits = Limits {
    first_output_ms: 90_000,
    total_ms: 240_000,
    max_output_tokens: 6144,
    max_output_bytes: 64 * 1024,
};

/// What naming starts from: the host reads it from the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelRequest {
    /// The topic.
    pub thread_id: String,
    /// The first question.
    pub question: String,
    /// The first complete reply.
    pub reply: String,
    /// Language of the app, for a question that has none of its own.
    pub ui_locale: String,
}

/// The name of a topic as a model gave it, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicLabel {
    /// Two to five words.
    pub title: String,
    /// Subject.
    pub subject: Subject,
    /// Six to twelve words or short phrases, none twice.
    pub words: Vec<String>,
}

/// What a route is drafted for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalRequest {
    /// The goal in the learner's words.
    pub goal: String,
    /// The subject the learner chose; the reply cannot change it.
    pub subject: Option<Subject>,
    /// Language of the app, for a goal that has none of its own.
    pub ui_locale: String,
}

/// Why a request is refused before anything is prepared.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PlacesError {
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

fn invalid(field: &'static str, reason: &'static str) -> PlacesError {
    PlacesError::Invalid { field, reason }
}

/// A language tag as the page gives it: letters, digits and hyphens.
fn check_locale(tag: &str) -> Result<(), PlacesError> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if tag.is_empty() || tag.len() > 35 || !tag.chars().all(plain) {
        return Err(invalid("ui_locale", "is not a language tag"));
    }
    Ok(())
}

impl LabelRequest {
    fn check(&self) -> Result<(), PlacesError> {
        check_locale(&self.ui_locale)?;
        for (field, text) in [("question", &self.question), ("reply", &self.reply)] {
            if text.trim().is_empty() {
                return Err(invalid(field, "must not be empty"));
            }
        }
        Ok(())
    }

    fn payload(&self) -> Payload {
        Payload {
            system: prompt::LABEL_SYSTEM.to_string(),
            user: prompt::label_text(self),
        }
    }
}

impl GoalRequest {
    fn check(&self) -> Result<(), PlacesError> {
        check_locale(&self.ui_locale)?;
        // Typed text may carry Windows line ends.
        match text_fault(&self.goal.replace("\r\n", "\n"), MAX_GOAL_CHARS) {
            None => Ok(()),
            Some("empty_text") => Err(invalid("goal", "must not be empty")),
            Some("text_too_long") => Err(invalid("goal", "is too long")),
            Some(_) => Err(invalid("goal", "must not contain control characters")),
        }
    }

    fn payload(&self) -> Payload {
        Payload {
            system: prompt::GOAL_SYSTEM.to_string(),
            user: prompt::goal_text(self),
        }
    }
}

/// Prepares the request that names a topic.
pub fn prepare_label(
    request_id: &str,
    activity: Activity,
    req: &LabelRequest,
    destination: Destination,
) -> Result<PreparedRequest, PlacesError> {
    req.check()?;
    let kind = RequestKind::TopicLabel {
        thread_id: req.thread_id.clone(),
    };
    Ok(prepare_payload(
        request_id,
        LABEL_SKILL,
        kind,
        activity,
        destination,
        LABEL_LIMITS,
        req.payload(),
    )?)
}

/// Prepares the request for a route ([`GOAL_REPAIRS`] in the digest).
pub fn prepare_goal(
    request_id: &str,
    activity: Activity,
    req: &GoalRequest,
    destination: Destination,
) -> Result<PreparedRequest, PlacesError> {
    req.check()?;
    // The repair appends `.r1` and must still be a valid ID.
    if request_id.len() > MAX_DRAFT_REQUEST_ID {
        return Err(invalid("request_id", "is too long"));
    }
    let kind = RequestKind::GoalDraft {
        attempt: 0,
        max_repairs: GOAL_REPAIRS,
    };
    Ok(prepare_payload(
        request_id,
        GOAL_SKILL,
        kind,
        activity,
        destination,
        GOAL_LIMITS,
        req.payload(),
    )?)
}

/// Whether `approved` is the approved request to name exactly `req`.
#[cfg(feature = "adapters")]
pub(crate) fn approved_label(approved: &ApprovedRequest, req: &LabelRequest) -> bool {
    let kind = RequestKind::TopicLabel {
        thread_id: req.thread_id.clone(),
    };
    approved.kind() == kind
        && approved.skill() == LABEL_SKILL
        && &req.payload().for_destination(approved.destination()) == approved.payload()
}

/// The repair budget of `first` when it is the approved first request of exactly `req`.
pub(crate) fn approved_goal(first: &ApprovedRequest, req: &GoalRequest) -> Option<u8> {
    let RequestKind::GoalDraft {
        attempt: 0,
        max_repairs,
    } = first.kind()
    else {
        return None;
    };
    let bound = first.skill() == GOAL_SKILL
        && max_repairs <= GOAL_REPAIRS
        && &req.payload().for_destination(first.destination()) == first.payload();
    bound.then_some(max_repairs)
}

/// Checks the name of a topic.
pub fn check_label(reply: &str, truncated: bool) -> Result<TopicLabel, Vec<DraftProblem>> {
    check::label(reply, truncated)
}

/// Checks a route. `Err` lists every problem, in the form a repair sends back. The subject
/// of the request wins over that of the reply.
pub fn check_goal(
    reply: &str,
    truncated: bool,
    req: &GoalRequest,
) -> Result<GoalDraft, Vec<DraftProblem>> {
    check::goal(reply, truncated, req)
}

/// The repair of an approved request for a route.
pub fn repair_goal(
    first: &ApprovedRequest,
    req: &GoalRequest,
    attempt: u8,
    previous: &str,
    problems: &[DraftProblem],
) -> Result<ApprovedRequest, ConsentError> {
    let Some(max_repairs) = approved_goal(first, req) else {
        return Err(ConsentError::WrongKind);
    };
    let user = prompt::repair_text(req, attempt, max_repairs, previous, problems);
    derive_repair(first, attempt, user)
}
