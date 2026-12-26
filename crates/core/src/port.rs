//! Wire contract between a view and a host, version 1 (reference ARCHITECTURE.md §4 and
//! `contracts/port.json`).
//!
//! Messages are flat JSON objects with `"v": 1` and a `"kind"` tag. Both hosts decode
//! with [`decode_request`], which applies size and depth limits, checks the wire version
//! first and denies unknown fields. Errors carry a stable [`ErrorCode`], a retry flag and
//! a safe user message, never internal detail.

use crate::answer::{Answer, AnswerError, Feedback, InputSpec, NearMiss};
use crate::assessment::AssessmentError;
use crate::expr::ExprError;
use crate::limits::{MAX_WIRE_BYTES, MAX_WIRE_DEPTH, check_json_limits};
use crate::model::{
    AttemptId, ClientEventId, Mode, PackId, RequestId, Revision, SessionId, TaskId,
};
use crate::pack::SceneView;
use crate::plan::PlanError;
use crate::scene::SceneState;
use crate::session::{HintContent, HintLevel, Receipt, Repair, SessionError, SessionView};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// The only wire version.
pub const WIRE_VERSION: u64 = 1;

/// A command from a view to its host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Request {
    /// Start a session on a task.
    SessionBegin(SessionBegin),
    /// Store a sequenced draft of the scene.
    DraftSave(DraftSave),
    /// Ask for a hint.
    HintRequest(HintRequest),
    /// Submit an answer.
    AttemptSubmit(AttemptSubmit),
}

/// `session_begin`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionBegin {
    /// Wire version, always 1.
    pub v: u64,
    /// Request identifier.
    pub request_id: RequestId,
    /// Pack identifier.
    pub pack: PackId,
    /// Pack revision.
    pub rev: Revision,
    /// Task identifier.
    pub task: TaskId,
    /// Mode.
    pub mode: Mode,
}

/// `draft_save`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftSave {
    /// Wire version, always 1.
    pub v: u64,
    /// Request identifier.
    pub request_id: RequestId,
    /// Session.
    pub session_id: SessionId,
    /// Draft sequence, strictly increasing per session.
    pub seq: u64,
    /// The scene state.
    pub scene: SceneState,
}

/// `hint_request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HintRequest {
    /// Wire version, always 1.
    pub v: u64,
    /// Request identifier.
    pub request_id: RequestId,
    /// Session.
    pub session_id: SessionId,
    /// Draft sequence the hint refers to.
    pub scene_rev: u64,
}

/// `attempt_submit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptSubmit {
    /// Wire version, always 1.
    pub v: u64,
    /// Request identifier.
    pub request_id: RequestId,
    /// Session.
    pub session_id: SessionId,
    /// Client event; identical replays return the original receipt.
    pub client_event: ClientEventId,
    /// Draft sequence the answer was taken from.
    pub scene_rev: u64,
    /// The answer.
    pub answer: Answer,
    /// The learner's reasoning and confidence (D-62, stage 04): separate evidence, never
    /// read by grading. Optional; a stage 01 message without it is still valid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<crate::evidence::AnswerEvidence>,
}

/// A response or event from a host to a view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Response {
    /// A session started.
    SessionStarted(SessionStarted),
    /// A draft was stored.
    DraftSaved(DraftSaved),
    /// A hint was recorded and is shown.
    HintGranted(HintGranted),
    /// An attempt was committed (or an identical replay returned the original).
    AttemptCommitted(AttemptCommitted),
    /// The request failed.
    Error(ErrorEnvelope),
}

/// `session_started`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionStarted {
    /// Wire version, always 1.
    pub v: u64,
    /// Correlation: the request identifier.
    pub request_id: RequestId,
    /// Session identifier.
    pub session_id: SessionId,
    /// Task identifier.
    pub task: TaskId,
    /// Task title.
    pub title: String,
    /// Task prompt.
    pub prompt: String,
    /// Mode.
    pub mode: Mode,
    /// Initial scene; absent when the task has no interactive scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<SceneState>,
    /// The answer control (kind, options, unit, sequence items, variables), never the key.
    /// Always set by the core; optional on the wire so `port.json` examples still decode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<InputSpec>,
    /// The task's scene with its non-visual table (`function_plot` as sampled points,
    /// never its expression; `table_only` included); absent when the task has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_scene: Option<SceneView>,
}

impl SessionStarted {
    /// The response for a newly started session, built from its answer-free view and the
    /// task's scene (`Session::task_view().scene`).
    pub fn from_view(
        request_id: RequestId,
        view: &SessionView,
        task_scene: Option<SceneView>,
    ) -> SessionStarted {
        SessionStarted {
            v: WIRE_VERSION,
            request_id,
            session_id: view.session_id.clone(),
            task: view.task.clone(),
            title: view.title.clone(),
            prompt: view.prompt.clone(),
            mode: view.mode,
            scene: view.scene.clone(),
            input: Some(view.input.clone()),
            task_scene,
        }
    }
}

/// `draft_saved`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftSaved {
    /// Wire version, always 1.
    pub v: u64,
    /// Correlation: the request identifier.
    pub request_id: RequestId,
    /// Session.
    pub session_id: SessionId,
    /// The stored sequence.
    pub seq: u64,
}

/// `hint_granted`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HintGranted {
    /// Wire version, always 1.
    pub v: u64,
    /// Correlation: the request identifier.
    pub request_id: RequestId,
    /// Session.
    pub session_id: SessionId,
    /// Hint depth.
    pub level: HintLevel,
    /// What to show.
    pub content: HintContent,
}

/// `attempt_committed`, the receipt of a submission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptCommitted {
    /// Wire version, always 1.
    pub v: u64,
    /// Correlation: the request identifier.
    pub request_id: RequestId,
    /// Session.
    pub session_id: SessionId,
    /// Client event of the submission.
    pub client_event: ClientEventId,
    /// The committed attempt.
    pub attempt_id: AttemptId,
    /// Correctness; absent while an exam withholds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correct: Option<bool>,
    /// Feedback for a wrong answer; absent when correct or withheld.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<Feedback>,
    /// Hints counted on the attempt.
    pub hints_at_submission: u32,
    /// Next task to study; absent when there is none or the answer was wrong.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<TaskId>,
    /// The catalogued misconception a wrong answer revealed, with its repair hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misconception: Option<Repair>,
}

impl AttemptCommitted {
    /// The wire receipt for a session [`Receipt`]. `next` comes from the pack or the plan.
    pub fn from_receipt(
        request_id: RequestId,
        r: &Receipt,
        next: Option<TaskId>,
    ) -> AttemptCommitted {
        AttemptCommitted {
            v: WIRE_VERSION,
            request_id,
            session_id: r.session_id.clone(),
            client_event: r.client_event.clone(),
            attempt_id: r.attempt_id.clone(),
            correct: r.correct,
            feedback: r.feedback.clone().filter(|f| *f != Feedback::Correct),
            hints_at_submission: r.hints_at_submission,
            next: if r.correct == Some(true) { next } else { None },
            misconception: r.misconception.clone(),
        }
    }
}

/// Stable error codes (reference ARCHITECTURE.md §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Malformed or semantically invalid input.
    Invalid,
    /// Conflicts with stored state (changed answer for an event, stale draft or plan).
    Conflict,
    /// Not available in this mode, host or configuration.
    Unavailable,
    /// Cancelled by the user.
    Cancelled,
    /// Took too long.
    Timeout,
    /// The store is full.
    StorageFull,
    /// The wire or schema version is not supported.
    UnsupportedVersion,
}

const NOT_ASKED_MESSAGE: &str = "That is not quite what was asked. Try again.";

/// `error`: what a view may show about a failure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorEnvelope {
    /// Wire version, always 1.
    pub v: u64,
    /// Correlation: the request identifier, when the request was readable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<RequestId>,
    /// Stable code.
    pub code: ErrorCode,
    /// Whether retrying the same request can succeed.
    pub retryable: bool,
    /// Safe English fallback text (wire contract, `port.json`). No paths, keys or internal
    /// detail. Views show localized text chosen from `code` and the typed error
    /// (`SessionError`, `AssessmentError`, `PlanError` serialize with a `reason` tag) and use
    /// this only when the catalog has no entry.
    pub message: String,
    /// Structured detail a view can point at (review 01b, U3): where an expression answer
    /// failed. Optional on the wire, so the `port.json` examples still decode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ErrorDetail>,
}

/// Structured, answer-free detail of an error, for the view to localize and point at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ErrorDetail {
    /// An expression answer is not in the accepted grammar.
    Expression {
        /// Stable code of [`ExprError::code`] (`expr_syntax`, `expr_unknown_name`, ...).
        code: String,
        /// Character offset where reading failed, when the error has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<u32>,
        /// What the parser expected there (`expr_syntax` only).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected: Option<String>,
        /// The offending character or name (`expr_forbidden_token`, `expr_unknown_name`),
        /// at most 16 characters of the learner's own text.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token: Option<String>,
    },
    /// A typed answer that was not graded: close, but not what was asked. Try again.
    NotAsked {
        /// How it is close.
        why: NearMiss,
    },
}

impl ErrorDetail {
    /// Detail of an expression error.
    pub fn from_expr(e: &ExprError) -> ErrorDetail {
        let short = |s: &str| s.chars().take(16).collect::<String>();
        let (at, expected, token) = match e {
            ExprError::ForbiddenToken { token, at } => (Some(*at), None, Some(short(token))),
            ExprError::UnknownName { name, at } => (Some(*at), None, Some(short(name))),
            ExprError::Syntax { at, expected } => (Some(*at), Some((*expected).to_owned()), None),
            ExprError::BadNumber { at } => (Some(*at), None, None),
            _ => (None, None, None),
        };
        ErrorDetail::Expression {
            code: e.code().to_owned(),
            at: at.map(|a| u32::try_from(a).unwrap_or(u32::MAX)),
            expected,
            token,
        }
    }

    /// Detail of an answer error, when it has one a view can point at.
    pub fn from_answer(e: &AnswerError) -> Option<ErrorDetail> {
        match e {
            AnswerError::Expression { error } => Some(ErrorDetail::from_expr(error)),
            AnswerError::NotAsked { why } => Some(ErrorDetail::NotAsked { why: *why }),
            _ => None,
        }
    }

    /// Detail of a session error.
    pub fn from_session(e: &SessionError) -> Option<ErrorDetail> {
        match e {
            SessionError::InvalidAnswer { error } => ErrorDetail::from_answer(error),
            _ => None,
        }
    }

    /// Detail of an assessment error.
    pub fn from_assessment(e: &AssessmentError) -> Option<ErrorDetail> {
        match e {
            AssessmentError::InvalidAnswer { error } => ErrorDetail::from_answer(error),
            _ => None,
        }
    }
}

impl ErrorEnvelope {
    /// Builds an envelope.
    pub fn new(
        request_id: Option<RequestId>,
        code: ErrorCode,
        retryable: bool,
        message: &str,
    ) -> ErrorEnvelope {
        ErrorEnvelope {
            v: WIRE_VERSION,
            request_id,
            code,
            retryable,
            message: message.to_owned(),
            detail: None,
        }
    }

    /// The same envelope with a structured detail.
    pub fn with_detail(mut self, detail: Option<ErrorDetail>) -> ErrorEnvelope {
        self.detail = detail;
        self
    }

    /// The envelope for a session error.
    pub fn from_session(request_id: RequestId, e: &SessionError) -> ErrorEnvelope {
        use SessionError as E;
        let (code, retryable, message) = match e {
            E::Conflict { .. } => (
                ErrorCode::Conflict,
                false,
                "This submission already has a different answer. Reload the attempt.",
            ),
            E::StaleDraft { .. } => (
                ErrorCode::Conflict,
                false,
                "A newer version of this work exists. Reload to continue.",
            ),
            E::HintsUnavailable { .. } => {
                (ErrorCode::Unavailable, false, "Hints are off in this mode.")
            }
            E::NoHintLeft => (
                ErrorCode::Unavailable,
                false,
                "There are no more hints for this task.",
            ),
            E::SolutionNeedsConfirmation | E::SolutionNotOffered => (
                ErrorCode::Unavailable,
                false,
                "The solution is shown only after you confirm it.",
            ),
            E::LowerLevelsFirst { .. } => (
                ErrorCode::Unavailable,
                false,
                "Take the earlier hints before the solution.",
            ),
            E::AlreadySolved => (ErrorCode::Conflict, false, "This task is already solved."),
            E::PredictionFixed => (
                ErrorCode::Conflict,
                false,
                "Your prediction is saved. Test it on the model.",
            ),
            E::NothingToObserve => (ErrorCode::Unavailable, false, "Make a prediction first."),
            E::EpisodeDone => (
                ErrorCode::Conflict,
                false,
                "This task is finished. Try a fresh one.",
            ),
            E::TutorUnavailable { .. } => (
                ErrorCode::Unavailable,
                false,
                "The tutor is off in this mode.",
            ),
            E::GuidingNotAllowed { .. } => (
                ErrorCode::Unavailable,
                false,
                "No more questions on this task. A hint is still available.",
            ),
            E::TooManyReplies => (
                ErrorCode::Unavailable,
                false,
                "This task has reached its limit of tutor replies. Hints are still available.",
            ),
            E::InvalidHelpText => (
                ErrorCode::Invalid,
                false,
                "This reply could not be recorded.",
            ),
            E::ExamAnswerLocked => (
                ErrorCode::Conflict,
                false,
                "This question already has an answer.",
            ),
            E::UnknownTask { .. } => (ErrorCode::Invalid, false, "This task does not exist."),
            E::DuplicateAttemptId { .. } | E::InvalidSnapshot { .. } => (
                ErrorCode::Invalid,
                false,
                "The saved work could not be read.",
            ),
            E::InvalidAnswer {
                error: AnswerError::NotAsked { .. },
            } => (ErrorCode::Invalid, false, NOT_ASKED_MESSAGE),
            E::InvalidAnswer { .. } | E::DraftKindMismatch => (
                ErrorCode::Invalid,
                false,
                "This answer does not fit the question.",
            ),
        };
        ErrorEnvelope::new(Some(request_id), code, retryable, message)
            .with_detail(ErrorDetail::from_session(e))
    }

    /// The envelope for an assessment error.
    pub fn from_assessment(request_id: RequestId, e: &AssessmentError) -> ErrorEnvelope {
        use AssessmentError as E;
        let (code, message) = match e {
            E::HelpLocked => (ErrorCode::Unavailable, "Help is off until you finish."),
            E::Finished | E::NoCurrentItem => {
                (ErrorCode::Conflict, "This check is already finished.")
            }
            E::Incomplete { .. } => (ErrorCode::Invalid, "Answer every question first."),
            E::NotFinished => (ErrorCode::Unavailable, "Results appear after you finish."),
            E::InvalidAnswer {
                error: AnswerError::NotAsked { .. },
            } => (ErrorCode::Invalid, NOT_ASKED_MESSAGE),
            E::InvalidAnswer { .. } => {
                (ErrorCode::Invalid, "This answer does not fit the question.")
            }
            E::PendingTooLong { .. } => (ErrorCode::Invalid, "This answer is too long."),
            E::NoItems
            | E::TooManyItems { .. }
            | E::MalformedItem { .. }
            | E::GuessableItem { .. }
            | E::InvalidMix { .. } => (ErrorCode::Invalid, "This check could not be started."),
            E::InvalidSnapshot { .. } => (ErrorCode::Invalid, "The saved check could not be read."),
        };
        ErrorEnvelope::new(Some(request_id), code, false, message)
            .with_detail(ErrorDetail::from_assessment(e))
    }

    /// The envelope for a plan error.
    pub fn from_plan(request_id: RequestId, e: &PlanError) -> ErrorEnvelope {
        let (code, message) = match e {
            PlanError::Conflict { .. } => (
                ErrorCode::Conflict,
                "Your plan changed since this preview. Review both versions.",
            ),
            PlanError::RemovesCompleted { .. } => (
                ErrorCode::Conflict,
                "This change would remove finished work.",
            ),
            PlanError::NothingToUndo => (ErrorCode::Conflict, "There is no earlier plan."),
            PlanError::NoActivePlan => (ErrorCode::Conflict, "Choose a plan first."),
            PlanError::EmptyGoal => (ErrorCode::Invalid, "Choose a goal for the plan."),
            PlanError::Constraint { .. } => (
                ErrorCode::Invalid,
                "Choose days per week, minutes per day and weeks within the offered ranges.",
            ),
            PlanError::UnknownNode { .. } => (
                ErrorCode::Invalid,
                "A placement result names a topic that is not in your plan.",
            ),
            PlanError::NodeCount { .. }
            | PlanError::DuplicateNode { .. }
            | PlanError::UnknownPrerequisite { .. }
            | PlanError::ZeroMinutes { .. }
            | PlanError::Cycle { .. }
            | PlanError::OrderViolation { .. } => (
                ErrorCode::Invalid,
                "The topics of this plan do not fit together. Choose another goal.",
            ),
            PlanError::InvalidSnapshot { .. } => {
                (ErrorCode::Invalid, "The saved plan could not be read.")
            }
        };
        ErrorEnvelope::new(Some(request_id), code, false, message)
    }
}

/// Why a wire message could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WireError {
    /// Too large, too deep, not JSON, wrong shape or unknown fields.
    #[error("invalid message: {0}")]
    Invalid(String),
    /// Missing or unsupported `v`.
    #[error("unsupported wire version")]
    UnsupportedVersion,
}

impl WireError {
    /// The error envelope for this decoding failure.
    pub fn envelope(&self, request_id: Option<RequestId>) -> ErrorEnvelope {
        match self {
            WireError::Invalid(_) => ErrorEnvelope::new(
                request_id,
                ErrorCode::Invalid,
                false,
                "The request was not understood.",
            ),
            WireError::UnsupportedVersion => ErrorEnvelope::new(
                request_id,
                ErrorCode::UnsupportedVersion,
                false,
                "This version of Crastum cannot read the request.",
            ),
        }
    }
}

fn decode<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, WireError> {
    check_json_limits(text, MAX_WIRE_BYTES, MAX_WIRE_DEPTH)
        .map_err(|e| WireError::Invalid(e.to_string()))?;
    let value: Value = serde_json::from_str(text).map_err(|e| WireError::Invalid(e.to_string()))?;
    match value.get("v").and_then(Value::as_u64) {
        Some(WIRE_VERSION) => {}
        _ => return Err(WireError::UnsupportedVersion),
    }
    serde_json::from_value(value).map_err(|e| WireError::Invalid(e.to_string()))
}

/// Decodes a request. Never panics; refuses oversized, deep, unversioned or unknown input.
pub fn decode_request(text: &str) -> Result<Request, WireError> {
    decode(text)
}

/// Decodes a response or event.
pub fn decode_response(text: &str) -> Result<Response, WireError> {
    decode(text)
}

/// Encodes any wire message as compact JSON.
pub fn encode<T: Serialize>(message: &T) -> String {
    // Wire types hold only strings, integers, booleans and finite numbers.
    serde_json::to_string(message).unwrap_or_default()
}
