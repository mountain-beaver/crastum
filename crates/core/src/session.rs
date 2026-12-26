//! Learning sessions: one task of one pack revision, in one mode, with one seed.
//!
//! A session owns its draft (sequenced scene edits), the assistance it received and its
//! immutable attempts. Every rule depends only on the arguments: identifiers and time are
//! injected by the caller, so the native host and the web demo compute the same result.
//!
//! Attempt identity: a submission is keyed by its [`ClientEventId`]. Replaying the same
//! event with the same answer returns the original receipt and records nothing new; the
//! same event with a different answer is a [`SessionError::Conflict`].
//!
//! Assistance: hints are recorded before they are shown, counted on the next attempt and
//! never added to an attempt retroactively. Solo, review and exam sessions refuse hints.
//! Hints come from the one ladder of [`crate::pedagogy::ladder`]: the session decides
//! which level is next, a request never names a level. Every grant is keyed by its
//! [`ClientEventId`] and keeps its content, so a repeated delivery returns the same
//! record and a host can show it again after a failure. The solution of the task needs
//! every lower level the task has, an offer and one explicit confirmation.
//!
//! Episode ([`crate::pedagogy::episode`]): the session also keeps the tutor replies shown
//! while the task was open (help, but not a level of the ladder), the "I'm stuck"
//! presses (neither help nor an attempt) and an explicit leave. From these it derives
//! the phase, the outcome and what is allowed next. A task is finished when it is
//! solved, when its solution was shown, or when the learner left it; closing the
//! application finishes nothing, and the restored session continues where it stopped.
//! An exam session takes exactly one answer and withholds correctness from its receipt.

use crate::answer::{Answer, AnswerError, Expected, Feedback, InputSpec};
use crate::model::{
    AssistancePolicy, AttemptId, AttemptMode, ClientEventId, FeedbackTiming, Mode, SessionId,
    TaskId, UtcMillis,
};
use crate::pack::family::{Capability, Interaction, Step};
use crate::pack::{Pack, PackRef, Scene, SceneView, Task, TaskView};
use crate::params::Params;
use crate::pedagogy::capabilities::{self, Stage};
use crate::pedagogy::episode::{
    self, Allowed, Facts, GuidingRefusal, Leave, MAX_STUCK_RECORDS, MAX_TURNS, Origin, Outcome,
    Phase, Settings, Stuck, TurnKind,
};
pub use crate::pedagogy::ladder::HintLevel;
use crate::pedagogy::ladder::{self, Authored, Rungs};
use crate::scene::SceneState;
use crate::scene::view::{self, Board, Mark, MarkRole, Plot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

/// The misconception tag a wrong answer matches (`None` for a correct answer).
fn diagnosis(task: &Task, answer: &Answer, correct: bool) -> Option<String> {
    if correct {
        return None;
    }
    task.diagnose(answer).map(|m| m.tag.clone()).or_else(|| {
        // An instance of a family: the answer equals the answer by exactly one wrong
        // rule. With two, neither is singled out (both stay available through
        // `Task::rule_tags`).
        match task.rule_tags(answer)[..] {
            [tag] => Some(tag.to_owned()),
            _ => None,
        }
    })
}

/// What a hint shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HintContent {
    /// Look at this parameter (`None` when the current draft already matches).
    Focus {
        /// Parameter name.
        param: Option<String>,
        /// The authored text of the level, when the task has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    /// A principle in words.
    Text {
        /// The hint text from the pack.
        text: String,
    },
    /// The mechanism on another instance with other data (authored).
    Example {
        /// The example text.
        text: String,
    },
    /// The full solution of a scene task.
    Solution {
        /// The goal state.
        goal: SceneState,
        /// The authored steps, in order (empty when the task has none).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        steps: Vec<String>,
    },
    /// The full solution of any other task: one correct answer.
    Answer {
        /// A correct answer.
        answer: Answer,
        /// The authored steps, in order (empty when the task has none).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        steps: Vec<String>,
    },
}

/// A catalogued misconception recognised in a wrong answer, with its repair hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repair {
    /// Misconception tag, for example `sign-of-h`.
    pub tag: String,
    /// One-step repair hint from the pack.
    pub repair: String,
}

/// A recorded use of help.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HintUse {
    /// Depth of the hint.
    pub level: HintLevel,
    /// When it was granted (injected).
    pub at: UtcMillis,
    /// Number of attempts that existed when it was granted.
    pub after_attempts: u32,
    /// The client event that asked for it. A repeated delivery of the event returns this
    /// record. `None` in records written before the single ladder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<ClientEventId>,
    /// What was shown, kept so that it can be shown again from the record. `None` in
    /// records written before the single ladder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<HintContent>,
}

/// A granted level of help: what [`Session::hint`] and [`Session::confirm_solution`]
/// return, and what a view lists as already shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Help {
    /// The level.
    pub level: HintLevel,
    /// What to show.
    pub content: HintContent,
    /// `true` when this is the record of an earlier delivery and nothing new was
    /// recorded.
    pub replayed: bool,
}

/// A tutor reply shown while the task was open. It is help on the task, and it is not a
/// level of the ladder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TutorTurn {
    /// The client event of the reply. A repeated delivery returns this record.
    pub event: ClientEventId,
    /// A guiding question, or a direct answer.
    pub kind: TurnKind,
    /// When it was recorded (injected).
    pub at: UtcMillis,
    /// Number of attempts that existed then.
    pub after_attempts: u32,
    /// What was shown, kept so that it can be shown again from the record.
    pub text: String,
}

/// One "I'm stuck".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StuckUse {
    /// The client event of the press.
    pub event: ClientEventId,
    /// When (injected).
    pub at: UtcMillis,
    /// Number of attempts that existed then.
    pub after_attempts: u32,
}

/// The learner closed the unfinished task. Nothing is recorded after it, so the counts
/// are those of the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    /// The client event.
    pub event: ClientEventId,
    /// "Skip" or "Leave".
    pub how: Leave,
    /// When (injected).
    pub at: UtcMillis,
    /// Attempts at that moment.
    pub attempts: u32,
    /// Hints at that moment.
    pub hints: u32,
    /// Tutor replies at that moment.
    pub turns: u32,
}

/// The learner tested a committed prediction on the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observed {
    /// The client event.
    pub event: ClientEventId,
    /// When (injected).
    pub at: UtcMillis,
    /// True when the learner said so ("I've compared them") without the model having
    /// been at the target state.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub declared: bool,
}

/// A prediction as a view shows it. What the learner chose is theirs to see at once;
/// what is true appears only after the test.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PredictionView {
    /// Whether the prediction is graded (one try that counts) or only kept.
    pub graded: bool,
    /// The committed answer, unchanged since.
    pub fixed: Option<Answer>,
    /// The state the model is moved to for the test.
    pub target: Option<SceneState>,
    /// Whether the test was done.
    pub observed: bool,
    /// After the test: a correct answer, to set beside the prediction.
    pub truth: Option<Answer>,
    /// After the test: whether the prediction was right.
    pub correct: Option<bool>,
}

/// Which explanation the marks of a board belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    /// A step before the prompt, by its index.
    Intro(usize),
    /// A level of help that was shown, by its place in the session; for a solution
    /// the step.
    Help {
        /// Index among the recorded hints.
        index: usize,
        /// The step of a solution.
        #[serde(default)]
        step: Option<usize>,
    },
    /// A step of the explanation of a tested prediction.
    Explanation(usize),
}

/// A recorded tutor reply as [`Session::tutor_turn`] returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Turn {
    /// A guiding question, or a direct answer.
    pub kind: TurnKind,
    /// The text to show.
    pub text: String,
    /// `true` when this is the record of an earlier delivery.
    pub replayed: bool,
}

/// What the rules of an episode are applied with: the parameters, the learner's
/// settings with the state of the thread, and whether the context is protected (an
/// open exam, check, solo or review session anywhere).
///
/// There is no default: a host that forgot the protected context or the pause would
/// otherwise get the permissive answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// The parameter set.
    pub params: Params,
    /// Preferences and thread state.
    pub settings: Settings,
    /// The global protected context: every kind of help is off.
    pub protected: bool,
}

/// The last message of the learner on this task: its event, and how many tutor replies
/// existed then. A repeated delivery of the same message is the same message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Heard {
    event: ClientEventId,
    turns: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// An immutable attempt, captured at submission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    /// Assigned by the caller.
    pub id: AttemptId,
    /// The client event that created it.
    pub client_event: ClientEventId,
    /// Attempt category for storage.
    pub mode: AttemptMode,
    /// The submitted answer.
    pub answer: Answer,
    /// [`Answer::digest`] of `answer`.
    pub answer_digest: String,
    /// Whether it was correct.
    pub correct: bool,
    /// Feedback computed at submission (shown only where the mode allows).
    pub feedback: Feedback,
    /// Hints received before this submission. Always 0 in exam and solo sessions.
    pub hints: u32,
    /// Whether the worked solution had been shown before this submission.
    pub solution_seen: bool,
    /// Tutor replies shown before this submission.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub turns: u32,
    /// Tag of the catalogued misconception this wrong answer matches, if any.
    #[serde(default)]
    pub misconception: Option<String>,
    /// 1 for the first attempt of the session, then 2, 3, ...
    pub ordinal: u32,
    /// Submission time (injected).
    pub submitted_utc: UtcMillis,
}

/// What the learner may see after a submission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    /// The session.
    pub session_id: SessionId,
    /// The client event.
    pub client_event: ClientEventId,
    /// The committed attempt.
    pub attempt_id: AttemptId,
    /// Correctness, or `None` while feedback is withheld (exam).
    pub correct: Option<bool>,
    /// Feedback, or `None` while withheld (exam).
    pub feedback: Option<Feedback>,
    /// Hints counted on this attempt.
    pub hints_at_submission: u32,
    /// Whether the session is solved after this attempt (`None` while withheld).
    pub solved: Option<bool>,
    /// The misconception a wrong answer revealed, with its repair hint (`None` when
    /// correct, not catalogued or withheld).
    pub misconception: Option<Repair>,
}

/// Result of [`Session::submit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submission {
    /// The receipt for the client.
    pub receipt: Receipt,
    /// `true` when this was an identical replay and nothing new was recorded.
    pub replayed: bool,
}

/// Evidence category of a session (reference PRODUCT.md, measures of value).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    /// No attempt yet. Unknown stays unknown.
    Unknown,
    /// Attempted but not solved.
    NotYet,
    /// Solved on the first attempt without help.
    FirstTry,
    /// Solved without help after more than one attempt.
    AfterRetries,
    /// Solved after hints or a worked solution.
    Assisted,
    /// Solved without help, but the first submission was wrong and the answer is one of
    /// a finite set (a choice, true or false, a multi-select, an order): the right one
    /// can be reached by elimination, so only the first submission is graded. The
    /// correction is kept as learning; it is not an independent success.
    Eliminated,
}

/// One submission as the classification sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trial {
    /// The submission was correct.
    pub correct: bool,
    /// A hint or the worked solution had been shown before it.
    pub helped: bool,
}

/// The one classification rule of a task's submissions, in submission order. `finite`
/// is whether the expected answer has an enumerable space
/// ([`crate::answer::Expected::guess_space`]).
///
/// Only the first correct submission matters, and what came before it:
///
/// | submissions | finite | result |
/// |---|---|---|
/// | none | any | [`Evidence::Unknown`] |
/// | none correct | any | [`Evidence::NotYet`] |
/// | help shown before the correct one | any | [`Evidence::Assisted`] |
/// | the first one correct, no help | any | [`Evidence::FirstTry`] |
/// | a later one correct, no help | yes | [`Evidence::Eliminated`] |
/// | a later one correct, no help | no | [`Evidence::AfterRetries`] |
pub fn classify(finite: bool, trials: impl IntoIterator<Item = Trial>) -> Evidence {
    let mut seen = 0usize;
    for t in trials {
        seen += 1;
        if !t.correct {
            continue;
        }
        return if t.helped {
            Evidence::Assisted
        } else if seen == 1 {
            Evidence::FirstTry
        } else if finite {
            Evidence::Eliminated
        } else {
            Evidence::AfterRetries
        };
    }
    if seen == 0 {
        Evidence::Unknown
    } else {
        Evidence::NotYet
    }
}

/// Why a session operation was refused. Nothing is recorded when an error is returned.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum SessionError {
    /// The task is not in the pack.
    #[error("task {task} is not in the pack")]
    UnknownTask {
        /// The requested task.
        task: TaskId,
    },
    /// The mode does not allow hints.
    #[error("hints are not available in {mode:?} mode")]
    HintsUnavailable {
        /// The session mode.
        mode: Mode,
    },
    /// Every level of help this task has was shown.
    #[error("no hint is left for this task")]
    NoHintLeft,
    /// The next level is the solution of the task: it is never given by a hint request.
    #[error("the next level is the solution; it needs a separate confirmation")]
    SolutionNeedsConfirmation,
    /// The solution was asked for before the lower levels the task has were shown.
    #[error("the {next:?} level comes before the solution")]
    LowerLevelsFirst {
        /// The level that is next.
        next: HintLevel,
    },
    /// A confirmation arrived without a pending offer of the solution in this session.
    #[error("the solution was not offered in this session")]
    SolutionNotOffered,
    /// The task is finished without being solved (its solution was shown, or the
    /// learner left it): a fresh instance is the way on.
    #[error("this task is finished")]
    EpisodeDone,
    /// The mode has no tutor, or the context is protected.
    #[error("the tutor is not available in {mode:?} mode")]
    TutorUnavailable {
        /// The session mode.
        mode: Mode,
    },
    /// A guiding reply is not allowed now. Nothing is recorded and nothing is shown.
    #[error("no guiding question now: {why:?}")]
    GuidingNotAllowed {
        /// Why.
        why: GuidingRefusal,
    },
    /// A tutor reply is empty or longer than the limit, or the task has too many.
    #[error("this reply cannot be recorded")]
    InvalidHelpText,
    /// The task already holds as many tutor replies as a session keeps.
    #[error("too many tutor replies on this task")]
    TooManyReplies,
    /// The session is already solved; start a new one for more practice.
    #[error("the session is already solved")]
    AlreadySolved,
    /// A prediction is committed once: no second answer, no hint and no leaving until
    /// it is tested on the model. The refusal is the same for a right and a wrong
    /// prediction.
    #[error("the prediction is fixed")]
    PredictionFixed,
    /// There is nothing to observe: the task is not a prediction, or nothing is
    /// committed yet.
    #[error("there is no committed prediction to test")]
    NothingToObserve,
    /// An exam item accepts one answer.
    #[error("this exam item already has an answer")]
    ExamAnswerLocked,
    /// The client event was already used with a different answer.
    #[error("client event {event} already has a different answer")]
    Conflict {
        /// The reused event.
        event: ClientEventId,
    },
    /// The attempt identifier is already taken by another submission.
    #[error("attempt id {id} is already used")]
    DuplicateAttemptId {
        /// The reused identifier.
        id: AttemptId,
    },
    /// The answer cannot be graded against this task.
    #[error("{error}")]
    InvalidAnswer {
        /// Why the answer cannot be graded.
        error: AnswerError,
    },
    /// A draft arrived with an old sequence number.
    #[error("draft sequence {got} is not newer than {current}")]
    StaleDraft {
        /// Last accepted sequence.
        current: u64,
        /// Sequence of the refused draft.
        got: u64,
    },
    /// A draft has another scene kind than the task, or the task has no interactive scene.
    #[error("draft scene kind does not match the task")]
    DraftKindMismatch,
    /// A restored snapshot breaks a session invariant.
    #[error("invalid session snapshot: {detail}")]
    InvalidSnapshot {
        /// Which invariant failed.
        detail: &'static str,
    },
}

/// View of a session for the UI. It never contains the goal or hidden feedback, with one
/// exception the learner asked for: `help` lists what was already shown, so after the
/// confirmed solution it holds that solution.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionView {
    /// Session identifier.
    pub session_id: SessionId,
    /// Pack identity.
    pub pack: PackRef,
    /// Task identifier.
    pub task: TaskId,
    /// Task title.
    pub title: String,
    /// Task prompt.
    pub prompt: String,
    /// Mode.
    pub mode: Mode,
    /// Help rules for the mode.
    pub policy: AssistancePolicy,
    /// Current draft scene (`None` when the task has no interactive scene).
    pub scene: Option<SceneState>,
    /// The answer control (options, unit, variables), without the key.
    pub input: InputSpec,
    /// Sequence of the current draft.
    pub draft_seq: u64,
    /// Hints received so far.
    pub hints_used: u32,
    /// The level a hint request would give next ([`HintLevel::Solution`] means that only
    /// the confirmed solution is left). `None` when nothing is left or the mode has no
    /// hints.
    pub next_hint: Option<HintLevel>,
    /// The solution was offered and waits for its one confirmation.
    pub solution_offered: bool,
    /// The help already shown in this session, oldest first, as recorded (records
    /// written before the single ladder carry no content and are not listed).
    pub help: Vec<Help>,
    /// Attempts so far.
    pub attempts: u32,
    /// Whether the session is solved (`None` while an exam withholds it).
    pub solved: Option<bool>,
    /// Whether another submission would be accepted.
    pub can_submit: bool,
    /// Where the episode is. In an exam it says only whether the answer was given.
    pub phase: Phase,
    /// How the episode ended; `None` while it is open and while an exam withholds it.
    pub outcome: Option<Outcome>,
    /// "I'm stuck" presses on this task.
    pub stuck: u32,
    /// Guiding replies of the tutor on this task.
    pub guiding_turns: u32,
    /// The task is practice and observation: nothing in it is graded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub formative: bool,
    /// The prediction, when the task is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prediction: Option<PredictionView>,
    /// How many steps the explanation of a tested prediction has (zero: none yet).
    #[serde(skip_serializing_if = "no_steps")]
    pub explanation: usize,
}

fn no_steps(n: &usize) -> bool {
    *n == 0
}

/// A learning session. See the module documentation for its rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SessionData", into = "SessionData")]
pub struct Session {
    data: SessionData,
}

/// Serialized form of a session (the host's snapshot). Validated on restore.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionData {
    id: SessionId,
    pack: PackRef,
    task: Task,
    mode: Mode,
    seed: u64,
    draft_seq: u64,
    draft: Option<SceneState>,
    hints: Vec<HintUse>,
    attempts: Vec<Attempt>,
    /// Authored levels of this instance.
    #[serde(default, skip_serializing_if = "Authored::is_empty")]
    ladder: Authored,
    /// The solution was offered and waits for its confirmation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    solution_offered: bool,
    /// Tutor replies shown while the task was open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    turns: Vec<TutorTurn>,
    /// "I'm stuck" presses.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stuck: Vec<StuckUse>,
    /// How many tutor replies existed when the learner last wrote a message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    heard: Option<Heard>,
    /// The learner closed the unfinished task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    closed: Option<Closed>,
    /// The committed prediction was tested on the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    observed: Option<Observed>,
}

/// A tutor reply that can be recorded: not empty, within the limit.
fn reply_text_ok(text: &str) -> bool {
    !text.trim().is_empty() && text.chars().count() <= ladder::MAX_LEVEL_TEXT_CHARS
}

/// The levels `task` has together with the authored ones.
fn rungs(task: &Task, authored: &Authored) -> Rungs {
    Rungs {
        focus: task.goal().is_some() || authored.focus.is_some(),
        principle: !task.hint.trim().is_empty(),
        example: authored.example.is_some(),
        solution: true,
    }
}

impl From<Session> for SessionData {
    fn from(s: Session) -> SessionData {
        s.data
    }
}

impl TryFrom<SessionData> for Session {
    type Error = SessionError;
    fn try_from(data: SessionData) -> Result<Session, SessionError> {
        let bad = |reason| Err(SessionError::InvalidSnapshot { detail: reason });
        let d = &data;
        match (&d.draft, d.task.start()) {
            (Some(draft), Some(start)) if draft.kind() == start.kind() => {}
            (None, None) => {}
            _ => return bad("scene kinds differ"),
        }
        if !d.mode.policy().hints && !d.hints.is_empty() {
            return bad("hints recorded in a mode without hints");
        }
        if let Err(detail) = d.task.check_invariants() {
            return bad(detail);
        }
        if d.mode == Mode::Exam && d.attempts.len() > 1 {
            return bad("exam session with more than one attempt");
        }
        let expected = &d.task.answer;
        let mut events = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (i, a) in d.attempts.iter().enumerate() {
            if a.ordinal as usize != i + 1 {
                return bad("attempt ordinals are not 1, 2, 3, ...");
            }
            if a.mode != d.mode.attempt_mode() {
                return bad("attempt mode differs from the session mode");
            }
            if a.correct && i + 1 != d.attempts.len() {
                return bad("attempt after a correct attempt");
            }
            if a.answer_digest != a.answer.digest() {
                return bad("answer digest mismatch");
            }
            if !events.insert(&a.client_event) || !ids.insert(&a.id) {
                return bad("repeated client event or attempt id");
            }
            if a.mode == AttemptMode::Exam && a.hints != 0 {
                return bad("exam attempt with hints");
            }
            // Assistance counted on an attempt is exactly what was granted before it.
            let before: Vec<&HintUse> = d
                .hints
                .iter()
                .filter(|h| (h.after_attempts as usize) <= i)
                .collect();
            if a.hints as usize != before.len() {
                return bad("attempt hint count differs from the recorded hints");
            }
            let solution = before.iter().any(|h| h.level == HintLevel::Solution);
            if a.solution_seen != solution {
                return bad("attempt solution flag differs from the recorded hints");
            }
            let turns_before = d
                .turns
                .iter()
                .filter(|t| (t.after_attempts as usize) <= i)
                .count();
            if a.turns as usize != turns_before {
                return bad("attempt reply count differs from the recorded tutor replies");
            }
            // Grading is recomputed, never trusted from storage.
            let verdict = match expected.check(&a.answer) {
                Ok(v) => v,
                Err(_) => return bad("an answer does not fit the task"),
            };
            if verdict.correct != a.correct
                || verdict.feedback != a.feedback
                || diagnosis(&d.task, &a.answer, verdict.correct) != a.misconception
            {
                return bad("stored grading differs from the recomputed grading");
            }
        }
        if d.hints
            .iter()
            .any(|h| h.after_attempts as usize > d.attempts.len())
            || d.hints
                .windows(2)
                .any(|w| w[0].after_attempts > w[1].after_attempts)
        {
            return bad("hint records are out of order");
        }
        if d.attempts.iter().any(|a| a.correct)
            && d.hints
                .iter()
                .any(|h| h.after_attempts as usize >= d.attempts.len())
        {
            return bad("hint recorded after the task was solved");
        }
        if let Err(detail) = d.ladder.check() {
            return bad(detail);
        }
        // Records of the single ladder: one per event, each with its content, each the
        // level that was next when it was granted. Older records carry no event and
        // were granted at any level.
        let rungs = rungs(&d.task, &d.ladder);
        let mut shown: Option<HintLevel> = None;
        let mut hint_events = BTreeSet::new();
        for h in &d.hints {
            if let Some(event) = &h.event {
                let fits = matches!(
                    (&h.content, h.level),
                    (Some(HintContent::Focus { .. }), HintLevel::Focus)
                        | (Some(HintContent::Text { .. }), HintLevel::Principle)
                        | (Some(HintContent::Example { .. }), HintLevel::Example)
                        | (
                            Some(HintContent::Solution { .. } | HintContent::Answer { .. }),
                            HintLevel::Solution,
                        )
                );
                if !fits {
                    return bad("hint record without the content of its level");
                }
                if !hint_events.insert(event) || events.contains(event) {
                    return bad("repeated client event in the hint records");
                }
                if ladder::next(rungs, shown) != Some(h.level) {
                    return bad("hint level out of the ladder order");
                }
            }
            shown = shown.max(Some(h.level));
        }
        if d.solution_offered
            && (!d.mode.policy().hints
                || d.attempts.iter().any(|a| a.correct)
                || d.closed.is_some()
                || ladder::next(rungs, shown) != Some(HintLevel::Solution))
        {
            return bad("solution offered where it cannot be given");
        }
        // The episode: tutor replies, "I'm stuck", an explicit leave.
        let solved = d.attempts.iter().any(|a| a.correct);
        let total = d.attempts.len();
        if (!d.turns.is_empty() && !d.mode.policy().tutor)
            || (!d.stuck.is_empty() && !d.mode.policy().hints)
        {
            return bad("help recorded in a mode without it");
        }
        if d.turns.len() > MAX_TURNS || d.stuck.len() > MAX_STUCK_RECORDS {
            return bad("too many tutor replies or stuck records");
        }
        let after: Vec<u32> = d.turns.iter().map(|t| t.after_attempts).collect();
        if after.windows(2).any(|w| w[0] > w[1])
            || d.turns
                .iter()
                .any(|t| t.after_attempts as usize > total || !reply_text_ok(&t.text))
            || d.stuck.iter().any(|x| x.after_attempts as usize > total)
        {
            return bad("tutor replies are out of order or out of bounds");
        }
        if solved
            && (d.turns.iter().any(|t| t.after_attempts as usize >= total)
                || d.stuck.iter().any(|x| x.after_attempts as usize >= total))
        {
            return bad("help recorded after the task was solved");
        }
        for event in d
            .turns
            .iter()
            .map(|t| &t.event)
            .chain(d.stuck.iter().map(|x| &x.event))
            .chain(d.closed.iter().map(|c| &c.event))
            .chain(d.heard.iter().map(|h| &h.event))
        {
            if !hint_events.insert(event) || events.contains(event) {
                return bad("repeated client event in the episode records");
            }
        }
        if d.heard
            .as_ref()
            .is_some_and(|h| h.turns as usize > d.turns.len())
        {
            return bad("learner message counted after replies that do not exist");
        }
        // The solution shown through the ladder finishes the task: no later submission.
        if d.hints.iter().any(|h| {
            h.event.is_some()
                && h.level == HintLevel::Solution
                && (h.after_attempts as usize) < total
        }) {
            return bad("attempt after the solution was shown");
        }
        // A prediction: one answer, no help after it, a test only after it.
        let prediction = d.task.meta.interaction == Interaction::Predict;
        if prediction
            && (total > 1
                || d.hints.iter().any(|h| h.after_attempts > 0)
                || (d.closed.is_some() && total > 0))
        {
            return bad("records after the prediction was fixed");
        }
        if let Some(o) = &d.observed
            && (!prediction
                || total != 1
                || !hint_events.insert(&o.event)
                || events.contains(&o.event))
        {
            return bad("an observation without its prediction");
        }
        if let Some(c) = &d.closed
            && (solved
                || d.hints
                    .iter()
                    .any(|h| h.event.is_some() && h.level == HintLevel::Solution)
                || c.attempts as usize != total
                || c.hints as usize != d.hints.len()
                || c.turns as usize != d.turns.len())
        {
            return bad("records after the task was closed");
        }
        Ok(Session { data })
    }
}

impl Session {
    /// Starts a session on `task` of `pack`. The draft begins at the task's start state.
    pub fn begin(
        id: SessionId,
        pack: &Pack,
        task: &TaskId,
        mode: Mode,
        seed: u64,
    ) -> Result<Session, SessionError> {
        Session::begin_with_ladder(id, pack, task, mode, seed, Authored::default())
    }

    /// Starts a session whose instance has authored levels of help (an example on
    /// another instance, the steps of the solution).
    pub fn begin_with_ladder(
        id: SessionId,
        pack: &Pack,
        task: &TaskId,
        mode: Mode,
        seed: u64,
        authored: Authored,
    ) -> Result<Session, SessionError> {
        let task = pack
            .resolve(task)
            .ok_or_else(|| SessionError::UnknownTask { task: task.clone() })?
            .clone();
        // A task of schema 3 carries its own levels; they are used unless the caller
        // gives others.
        let authored = if authored.is_empty() {
            let l = &task.meta.ladder;
            Authored {
                focus: l.focus.clone(),
                example: l.examples.first().map(|e| e.text.clone()),
                steps: l.steps.clone(),
            }
        } else {
            authored
        };
        authored
            .check()
            .map_err(|detail| SessionError::InvalidSnapshot { detail })?;
        Ok(Session {
            data: SessionData {
                id,
                pack: pack.reference(),
                draft: task.start().cloned(),
                task,
                mode,
                seed,
                draft_seq: 0,
                hints: Vec::new(),
                attempts: Vec::new(),
                ladder: authored,
                solution_offered: false,
                turns: Vec::new(),
                stuck: Vec::new(),
                heard: None,
                closed: None,
                observed: None,
            },
        })
    }

    /// Checks that a restored session belongs to `pack`: same ID, revision and digest,
    /// and an identical task. A snapshot cannot prove this alone, so a host calls it after
    /// resolving the pack, before accepting any input for the session.
    pub fn verify_against(&self, pack: &Pack) -> Result<(), SessionError> {
        let d = &self.data;
        if pack.reference() != d.pack || pack.resolve(&d.task.id) != Some(&d.task) {
            return Err(SessionError::InvalidSnapshot {
                detail: "session does not match its pack",
            });
        }
        Ok(())
    }

    /// Session identifier.
    pub fn id(&self) -> &SessionId {
        &self.data.id
    }

    /// Mode.
    pub fn mode(&self) -> Mode {
        self.data.mode
    }

    /// Seed for variant selection, fixed for the session's lifetime.
    pub fn seed(&self) -> u64 {
        self.data.seed
    }

    /// The pack revision this session is bound to.
    pub fn pack(&self) -> &PackRef {
        &self.data.pack
    }

    /// Whether the task is formative: it gives an observation and no grade.
    pub fn is_formative(&self) -> bool {
        self.data.task.meta.grading == crate::pack::family::Grading::Formative
    }

    /// Task identifier.
    pub fn task_id(&self) -> &TaskId {
        &self.data.task.id
    }

    /// Recorded attempts, oldest first.
    pub fn attempts(&self) -> &[Attempt] {
        &self.data.attempts
    }

    /// Recorded hints, oldest first.
    pub fn hints(&self) -> &[HintUse] {
        &self.data.hints
    }

    /// Whether a correct attempt exists.
    pub fn is_solved(&self) -> bool {
        self.data.attempts.iter().any(|a| a.correct)
    }

    fn expected(&self) -> &Expected {
        &self.data.task.answer
    }

    /// The task as a view may show it (scene, table, input control), without its key.
    pub fn task_view(&self) -> TaskView {
        self.data.task.view(self.data.seed)
    }

    fn withheld(&self) -> bool {
        self.data.mode.policy().feedback == FeedbackTiming::AfterFinish || self.untested()
    }

    fn can_submit(&self) -> bool {
        self.phase() != Phase::Done && !self.prediction_fixed()
    }

    /// Whether the task is a prediction tested on the model afterwards.
    pub fn is_prediction(&self) -> bool {
        self.data.task.meta.interaction == Interaction::Predict
    }

    /// A prediction that is committed.
    fn prediction_fixed(&self) -> bool {
        self.is_prediction() && !self.data.attempts.is_empty()
    }

    /// A committed prediction that was not tested yet: whether it is right is not
    /// said anywhere until the learner has looked.
    fn untested(&self) -> bool {
        self.prediction_fixed() && self.data.observed.is_none()
    }

    /// Whether a prediction was committed and not yet tested: until then it is no
    /// evidence, no grade and no review.
    pub fn prediction_untested(&self) -> bool {
        self.untested()
    }

    /// Whether the prediction of this task was tested.
    pub fn prediction_tested(&self) -> bool {
        self.is_prediction() && self.data.observed.is_some()
    }

    /// What a prediction closes, whatever was predicted: no help, no tutor reply and
    /// no "I'm stuck" before it is fixed (a prediction that was explained first is not
    /// one), and a fixed one takes none of them at all: its explanation comes after
    /// the test. The answer never changes the refusal.
    fn prediction_gate(&self) -> Result<(), SessionError> {
        if self.is_prediction() && self.data.attempts.is_empty() {
            return Err(SessionError::HintsUnavailable {
                mode: self.data.mode,
            });
        }
        if self.prediction_fixed() {
            return Err(SessionError::PredictionFixed);
        }
        Ok(())
    }

    /// Where the episode is. Finished means: solved, the solution shown, closed by the
    /// learner, or (where the mode takes one answer) answered.
    pub fn phase(&self) -> Phase {
        let d = &self.data;
        if self.is_prediction() {
            return if d.closed.is_some() || self.finished_by_solution() || d.observed.is_some() {
                Phase::Done
            } else if d.attempts.is_empty() {
                Phase::BeforeCommit
            } else {
                Phase::Open
            };
        }
        if self.is_solved()
            || self.finished_by_solution()
            || d.closed.is_some()
            || (!d.mode.policy().retries && !d.attempts.is_empty())
        {
            Phase::Done
        } else if d.attempts.is_empty() {
            Phase::BeforeCommit
        } else {
            Phase::Open
        }
    }

    /// How the episode ended (EVD-2). `None` while it is open: closing the application
    /// is not an outcome. `None` also while an exam withholds correctness.
    pub fn outcome(&self) -> Option<Outcome> {
        if self.withheld() {
            return None;
        }
        if self.finished_by_solution() {
            return Some(Outcome::SolutionViewed);
        }
        if self.prediction_fixed() && !self.is_solved() {
            return Some(Outcome::NotSolved);
        }
        if self.is_solved() {
            return Some(match self.evidence() {
                Evidence::Assisted => Outcome::SolvedWithHelp,
                Evidence::Eliminated => Outcome::SolvedByElimination,
                _ => Outcome::IndependentlySolved,
            });
        }
        let closed = self.data.closed.as_ref()?;
        Some(if !self.data.attempts.is_empty() {
            Outcome::NotSolved
        } else {
            match closed.how {
                Leave::Skip => Outcome::Skipped,
                Leave::Abandon => Outcome::Abandoned,
            }
        })
    }

    /// The confirmed solution of the ladder was shown, which finishes the task. A worked
    /// example of a session written before the ladder is a shown solution too
    /// ([`Session::solution_shown`]: any later success is "assisted"), but such a session
    /// went on taking answers, and it still does.
    fn finished_by_solution(&self) -> bool {
        self.data
            .hints
            .iter()
            .any(|h| h.event.is_some() && h.level == HintLevel::Solution)
    }

    /// Recorded tutor replies, oldest first.
    pub fn turns(&self) -> &[TutorTurn] {
        &self.data.turns
    }

    /// "I'm stuck" presses on this task.
    pub fn stuck_count(&self) -> u32 {
        self.data.stuck.len() as u32
    }

    /// Guiding replies of the tutor on this task.
    pub fn guiding_turns(&self) -> u32 {
        self.data
            .turns
            .iter()
            .filter(|t| t.kind == TurnKind::Guiding)
            .count() as u32
    }

    /// The facts the episode rules read.
    fn facts(&self) -> Facts {
        let d = &self.data;
        let total = d.attempts.len();
        let last_guiding = d.turns.iter().rposition(|t| t.kind == TurnKind::Guiding);
        let new_information = last_guiding.is_none_or(|g| {
            total > d.turns[g].after_attempts as usize
                || d.heard.as_ref().is_some_and(|h| h.turns as usize > g)
        });
        let since = |after: u32| after as usize == total;
        let just_wrong = d.attempts.last().is_some_and(|a| !a.correct)
            && !d.hints.iter().any(|h| since(h.after_attempts))
            && !d.turns.iter().any(|t| since(t.after_attempts))
            && !d.stuck.iter().any(|x| since(x.after_attempts));
        // A prediction closes help and the tutor by its own rule, the same for any answer.
        let closed = self.prediction_gate().is_err();
        Facts {
            phase: self.phase(),
            hints: d.mode.policy().hints && !closed,
            tutor: d.mode.policy().tutor && !closed,
            can_submit: self.can_submit(),
            next_hint: self.next_hint(),
            solution_offered: d.solution_offered,
            guiding_turns: self.guiding_turns(),
            new_information,
            stuck: self.stuck_count(),
            just_wrong,
        }
    }

    /// What the learner and the tutor may do now. A host shows exactly these actions.
    pub fn allowed(&self, rules: &Rules) -> Allowed {
        episode::allowed(
            &self.facts(),
            rules.params.guiding_turns,
            rules.settings,
            rules.protected,
        )
    }

    /// Whether an event already belongs to a record of this session.
    fn event_taken(&self, event: &ClientEventId) -> bool {
        let d = &self.data;
        d.attempts.iter().any(|a| &a.client_event == event)
            || d.hints.iter().any(|h| h.event.as_ref() == Some(event))
            || d.turns.iter().any(|t| &t.event == event)
            || d.stuck.iter().any(|x| &x.event == event)
            || d.closed.as_ref().is_some_and(|c| &c.event == event)
            || d.heard.as_ref().is_some_and(|h| &h.event == event)
            || d.observed.as_ref().is_some_and(|o| &o.event == event)
    }

    /// The learner wrote a message while this task was open. It is the "new
    /// information" that allows one more guiding reply; what the message says is not
    /// read. "I'm stuck" is not a message. `event` is the client event of the message:
    /// a repeated delivery of it is the same message and adds nothing. An event that
    /// already belongs to another record is ignored.
    pub fn learner_wrote(&mut self, event: ClientEventId) {
        if self.phase() != Phase::Done && !self.event_taken(&event) {
            self.data.heard = Some(Heard {
                event,
                turns: self.data.turns.len() as u32,
            });
        }
    }

    /// Records a tutor reply before it is shown: a model's or the local tutor's, a
    /// guiding question or a direct answer. Any reply recorded here is help on the
    /// task. A guiding reply is refused when the rules do not allow one now (P-07, no
    /// new information, "I'm stuck" twice, "Stop questions"): the host then shows
    /// nothing, also when the reply was already on its way. A repeated delivery of
    /// `event` returns the same record. Nothing here depends on which provider wrote
    /// the text. An unprompted reply ([`Origin::Auto`]) is recorded only where
    /// [`Allowed::auto_question`] holds; `kind` comes from the structure of the tutor's
    /// reply, never from its text. A repeated event returns the first record even when
    /// the text differs: the learner saw the first one.
    pub fn tutor_turn(
        &mut self,
        event: ClientEventId,
        kind: TurnKind,
        origin: Origin,
        text: &str,
        now: UtcMillis,
        rules: &Rules,
    ) -> Result<Turn, SessionError> {
        if let Some(t) = self.data.turns.iter().find(|t| t.event == event) {
            return Ok(Turn {
                kind: t.kind,
                text: t.text.clone(),
                replayed: true,
            });
        }
        let mode = self.data.mode;
        if !mode.policy().tutor || rules.protected {
            return Err(SessionError::TutorUnavailable { mode });
        }
        self.prediction_gate()?;
        if self.is_solved() {
            return Err(SessionError::AlreadySolved);
        }
        if self.phase() == Phase::Done {
            return Err(SessionError::EpisodeDone);
        }
        if self.event_taken(&event) {
            return Err(SessionError::Conflict { event });
        }
        if !reply_text_ok(text) {
            return Err(SessionError::InvalidHelpText);
        }
        if self.data.turns.len() >= MAX_TURNS {
            return Err(SessionError::TooManyReplies);
        }
        if origin == Origin::Auto {
            let allowed = self.allowed(rules);
            if !allowed.auto_question {
                return Err(SessionError::GuidingNotAllowed {
                    why: allowed.guiding_refusal.unwrap_or(GuidingRefusal::NotAsked),
                });
            }
        }
        if kind == TurnKind::Guiding {
            episode::guiding(
                &self.facts(),
                rules.params.guiding_turns,
                rules.settings,
                rules.protected,
            )
            .map_err(|why| SessionError::GuidingNotAllowed { why })?;
        }
        self.data.turns.push(TutorTurn {
            event,
            kind,
            at: now,
            after_attempts: self.data.attempts.len() as u32,
            text: text.to_owned(),
        });
        Ok(Turn {
            kind,
            text: text.to_owned(),
            replayed: false,
        })
    }

    /// "I'm stuck". Not an attempt and not help: nothing is shown and nothing is
    /// revealed. The reply says what to offer: after the first press the next hint
    /// (with its price); after the second, or once the guiding replies are used up,
    /// the guiding questions are over and only the next hint and a break are offered.
    /// The solution never opens by itself.
    pub fn stuck(
        &mut self,
        event: ClientEventId,
        now: UtcMillis,
        rules: &Rules,
    ) -> Result<Stuck, SessionError> {
        let replayed = self.data.stuck.iter().any(|x| x.event == event);
        if !replayed {
            let mode = self.data.mode;
            if !mode.policy().hints || rules.protected {
                return Err(SessionError::HintsUnavailable { mode });
            }
            self.prediction_gate()?;
            if self.is_solved() {
                return Err(SessionError::AlreadySolved);
            }
            if self.phase() == Phase::Done {
                return Err(SessionError::EpisodeDone);
            }
            if self.event_taken(&event) {
                return Err(SessionError::Conflict { event });
            }
            if self.data.stuck.len() < MAX_STUCK_RECORDS {
                self.data.stuck.push(StuckUse {
                    event,
                    at: now,
                    after_attempts: self.data.attempts.len() as u32,
                });
            }
        }
        let count = self.stuck_count();
        Ok(Stuck {
            count,
            questions_ended: matches!(
                self.allowed(rules).guiding_refusal,
                Some(GuidingRefusal::Stuck | GuidingRefusal::Budget | GuidingRefusal::Paused)
            ),
            next_hint: self.next_hint(),
            replayed,
        })
    }

    /// The learner closed the unfinished task ("Skip", "Leave"). The outcome is
    /// "skipped" or "abandoned" without a submission and "not solved" after a wrong
    /// one. Closing twice changes nothing. A finished task cannot be closed.
    pub fn close(
        &mut self,
        event: ClientEventId,
        how: Leave,
        now: UtcMillis,
    ) -> Result<(), SessionError> {
        if self.data.closed.is_some() {
            return Ok(());
        }
        // The lock comes first: an exam must not say through the error whether the
        // answer it holds was right.
        if !self.data.mode.policy().retries && !self.data.attempts.is_empty() {
            return Err(SessionError::ExamAnswerLocked);
        }
        if self.prediction_fixed() {
            return Err(SessionError::PredictionFixed);
        }
        if self.is_solved() {
            return Err(SessionError::AlreadySolved);
        }
        if self.phase() == Phase::Done {
            return Err(SessionError::EpisodeDone);
        }
        if self.event_taken(&event) {
            return Err(SessionError::Conflict { event });
        }
        let d = &mut self.data;
        d.solution_offered = false;
        d.closed = Some(Closed {
            event,
            how,
            at: now,
            attempts: d.attempts.len() as u32,
            hints: d.hints.len() as u32,
            turns: d.turns.len() as u32,
        });
        Ok(())
    }

    /// The answer-free view model.
    pub fn view(&self) -> SessionView {
        let d = &self.data;
        SessionView {
            session_id: d.id.clone(),
            pack: d.pack.clone(),
            task: d.task.id.clone(),
            title: d.task.title.clone(),
            prompt: d.task.prompt.clone(),
            mode: d.mode,
            policy: d.mode.policy(),
            scene: d.draft.clone(),
            input: d.task.answer.input(d.seed),
            draft_seq: d.draft_seq,
            hints_used: d.hints.len() as u32,
            next_hint: (d.mode.policy().hints
                && self.phase() != Phase::Done
                && !self.prediction_fixed()
                && !(self.is_prediction() && !self.is_formative()))
            .then(|| self.next_hint())
            .flatten(),
            solution_offered: d.solution_offered,
            help: d
                .hints
                .iter()
                .filter_map(|h| {
                    h.content.clone().map(|content| Help {
                        level: h.level,
                        content,
                        replayed: true,
                    })
                })
                .collect(),
            attempts: d.attempts.len() as u32,
            solved: (!self.withheld()).then(|| self.is_solved()),
            can_submit: self.can_submit(),
            phase: self.phase(),
            outcome: self.outcome(),
            stuck: self.stuck_count(),
            guiding_turns: self.guiding_turns(),
            formative: self.is_formative(),
            prediction: self.prediction(),
            explanation: self.explanation().map_or(0, |e| e.len()),
        }
    }

    /// The prediction of this task as a view shows it; `None` for any other task.
    pub fn prediction(&self) -> Option<PredictionView> {
        if !self.is_prediction() {
            return None;
        }
        let d = &self.data;
        let tested = d.observed.is_some();
        // What the test showed is feedback: a mode that gives feedback after the finish
        // keeps it back like any other verdict.
        let told = tested && !self.withheld();
        let fixed = d.attempts.first().map(|a| a.answer.clone());
        Some(PredictionView {
            graded: !self.is_formative(),
            // Where the test is leaves the core once the prediction is fixed.
            target: fixed.as_ref().and(d.task.meta.observe.clone()),
            fixed,
            observed: tested,
            truth: told.then(|| d.task.answer.solution()),
            correct: told.then(|| self.is_solved()),
        })
    }

    /// Records that the committed prediction was tested. With `state`, the model must
    /// be at the target of the task (`Ok(false)` when it is somewhere else: nothing is
    /// recorded); without it the learner says they compared ("I've compared them").
    /// Testing twice changes nothing.
    pub fn observe(
        &mut self,
        event: ClientEventId,
        state: Option<&SceneState>,
        now: UtcMillis,
    ) -> Result<bool, SessionError> {
        if !self.prediction_fixed() || self.data.closed.is_some() {
            return Err(SessionError::NothingToObserve);
        }
        if self.data.observed.is_some() {
            return Ok(true);
        }
        if let Some(state) = state {
            let at_target = self
                .data
                .task
                .meta
                .observe
                .as_ref()
                .is_some_and(|t| t.equivalent(state));
            if !at_target {
                return Ok(false);
            }
        }
        if self.event_taken(&event) {
            return Err(SessionError::Conflict { event });
        }
        self.data.observed = Some(Observed {
            event,
            at: now,
            declared: state.is_none(),
        });
        Ok(true)
    }

    /// The explanation of a tested prediction: the steps of its solution with what the
    /// model marks beside each. It is not help: the prediction was fixed before it.
    /// `None` until the test, and for any other task.
    pub fn explanation(&self) -> Option<Vec<Step>> {
        if !self.is_prediction() || self.data.observed.is_none() || self.withheld() {
            return None;
        }
        let l = &self.data.task.meta.ladder;
        let steps: Vec<Step> = l
            .steps
            .iter()
            .enumerate()
            .map(|(i, text)| Step {
                text: text.clone(),
                show: l.step_show.get(i).cloned().unwrap_or_default(),
            })
            .collect();
        (!steps.is_empty()).then_some(steps)
    }

    /// Where the episode is for the scene of the task.
    fn stage(&self) -> Stage {
        match self.phase() {
            Phase::Done => Stage::Done,
            Phase::Open if self.is_prediction() => Stage::Observing,
            _ => Stage::Before,
        }
    }

    /// The states an explanation marks, when that explanation may be shown now.
    fn shown_states(&self, show: Show) -> Vec<SceneState> {
        let meta = &self.data.task.meta;
        match show {
            Show::Intro(i) => meta.intro.get(i).map(|s| s.show.clone()),
            Show::Help { index, step } => self.data.hints.get(index).and_then(|h| match h.level {
                HintLevel::Example => meta.ladder.examples.first().map(|e| e.show.clone()),
                // A solution builds its picture up: a step keeps what the steps before
                // it showed, its own states first (the model moves to the first of them).
                HintLevel::Solution => step.map(|s| {
                    let shown = &meta.ladder.step_show;
                    let mut states: Vec<SceneState> = Vec::new();
                    for step in shown.iter().take(s.saturating_add(1)).rev() {
                        for state in step {
                            if !states.contains(state) {
                                states.push(state.clone());
                            }
                        }
                    }
                    states
                }),
                _ => None,
            }),
            Show::Explanation(i) => self
                .explanation()
                .and_then(|steps| steps.get(i).map(|s| s.show.clone())),
        }
        .unwrap_or_default()
    }

    /// What a host may draw of the scene of the task now (SCN-1, SCN-2): only the open
    /// capabilities, at the state `at` when the controls are open and at the start
    /// state otherwise. `show` adds the states an explanation marks. `None` for a task
    /// with no scene and no model.
    pub fn board(&self, at: Option<&[f64]>, show: Option<Show>) -> Option<Board> {
        let task = &self.data.task;
        let open = capabilities::allowed(&task.meta, self.stage());
        // The states of an introduction are drawn only where the geometry is open: an
        // introduction is not help, so it cannot show what the task keeps closed.
        let stepped = show
            .filter(|s| !matches!(s, Show::Intro(_)) || open.contains(&Capability::Geometry))
            .map(|s| self.shown_states(s))
            .unwrap_or_default();
        // The marks of an explanation carry their values: the explanation is the one
        // that was shown. An intro step shows values only where the readout is open.
        let with_value =
            !matches!(show, Some(Show::Intro(_))) || open.contains(&Capability::Readout);
        let mut marks: Vec<Mark> = stepped
            .iter()
            .map(|s| view::mark(MarkRole::Step, s, with_value))
            .collect();
        match &task.scene {
            Some(Scene::Model { start, table }) => {
                let live = at
                    .filter(|_| open.contains(&Capability::Controls))
                    .and_then(|v| SceneState::from_f64(start.kind(), v).ok())
                    .unwrap_or_else(|| start.clone());
                if self.prediction_fixed() {
                    marks.push(view::mark(MarkRole::Start, start, true));
                    if let Some(t) = &task.meta.observe {
                        marks.push(view::mark(
                            MarkRole::Target,
                            t,
                            self.data.observed.is_some(),
                        ));
                    }
                }
                // An explanation step moves the model itself to its first state.
                let live = match stepped.first() {
                    Some(first) if at.is_none() => first.clone(),
                    _ => live,
                };
                Some(view::model(&live, &open, table.as_ref(), marks))
            }
            Some(scene @ Scene::FunctionPlot { table, .. }) => {
                let plot = match scene.view() {
                    SceneView::FunctionPlot { x, y, points, .. } => Some(Plot { x, y, points }),
                    _ => None,
                };
                Some(view::fixed("function_plot", &open, plot, Some(table)))
            }
            Some(Scene::TableOnly { table }) => {
                Some(view::fixed("table_only", &open, None, Some(table)))
            }
            Some(Scene::Solid { .. }) => None,
            None => task.meta.model.map(|kind| view::frame(kind, marks)),
        }
    }

    /// Stores a newer draft. Sequence numbers must increase; an older or equal one is
    /// refused so a stale write never overwrites newer work.
    pub fn save_draft(&mut self, seq: u64, scene: SceneState) -> Result<(), SessionError> {
        if seq <= self.data.draft_seq {
            return Err(SessionError::StaleDraft {
                current: self.data.draft_seq,
                got: seq,
            });
        }
        if self.data.task.start().map(SceneState::kind) != Some(scene.kind()) {
            return Err(SessionError::DraftKindMismatch);
        }
        self.data.draft_seq = seq;
        self.data.draft = Some(scene);
        Ok(())
    }

    /// The highest level of help shown so far.
    fn shown_level(&self) -> Option<HintLevel> {
        self.data.hints.iter().map(|h| h.level).max()
    }

    /// The level that is next on the ladder of this session, whatever the mode:
    /// [`HintLevel::Solution`] when only the solution is left, `None` when everything
    /// was shown.
    pub fn next_hint(&self) -> Option<HintLevel> {
        if self.prediction_gate().is_err() {
            return None;
        }
        ladder::next(
            rungs(&self.data.task, &self.data.ladder),
            self.shown_level(),
        )
    }

    /// [`ladder::position`] of the next level: what a tutor request carries.
    pub fn ladder_position(&self) -> u8 {
        ladder::position(self.next_hint())
    }

    /// Whether the solution of the task was shown.
    pub fn solution_shown(&self) -> bool {
        self.shown_level() == Some(HintLevel::Solution)
    }

    /// Whether the solution was offered and waits for its confirmation.
    pub fn solution_offered(&self) -> bool {
        self.data.solution_offered
    }

    /// The record of `event`, if a hint was granted for it.
    fn granted(&self, event: &ClientEventId) -> Option<Help> {
        let h = self
            .data
            .hints
            .iter()
            .find(|h| h.event.as_ref() == Some(event))?;
        Some(Help {
            level: h.level,
            content: h.content.clone()?,
            replayed: true,
        })
    }

    /// The checks every help action shares. Nothing is recorded when one fails.
    fn help_allowed(
        &self,
        event: Option<&ClientEventId>,
        protected: bool,
    ) -> Result<(), SessionError> {
        let mode = self.data.mode;
        if !mode.policy().hints || protected {
            return Err(SessionError::HintsUnavailable { mode });
        }
        // A graded prediction is made from memory; a committed one takes no help. The
        // refusal does not depend on whether the prediction is right.
        self.prediction_gate()?;
        if self.is_solved() {
            return Err(SessionError::AlreadySolved);
        }
        if self.data.closed.is_some() {
            return Err(SessionError::EpisodeDone);
        }
        if let Some(event) = event
            && self.event_taken(event)
        {
            return Err(SessionError::Conflict {
                event: event.clone(),
            });
        }
        Ok(())
    }

    fn grant(&mut self, level: HintLevel, event: ClientEventId, now: UtcMillis) -> Help {
        let task = &self.data.task;
        let content = match level {
            HintLevel::Focus => HintContent::Focus {
                param: self
                    .data
                    .draft
                    .as_ref()
                    .zip(task.goal())
                    .and_then(|(draft, goal)| draft.first_difference(goal))
                    .map(str::to_owned),
                text: self.data.ladder.focus.clone(),
            },
            HintLevel::Principle => HintContent::Text {
                text: task.hint.clone(),
            },
            HintLevel::Example => HintContent::Example {
                text: self.data.ladder.example.clone().unwrap_or_default(),
            },
            HintLevel::Solution => {
                let steps = self.data.ladder.steps.clone();
                match task.goal() {
                    Some(goal) => HintContent::Solution {
                        goal: goal.clone(),
                        steps,
                    },
                    None => HintContent::Answer {
                        answer: task.answer.solution(),
                        steps,
                    },
                }
            }
        };
        // The record is made before the content is returned.
        self.data.hints.push(HintUse {
            level,
            at: now,
            after_attempts: self.data.attempts.len() as u32,
            event: Some(event),
            content: Some(content.clone()),
        });
        Help {
            level,
            content,
            replayed: false,
        }
    }

    /// Grants and records the next level of help below the solution. The session
    /// decides the level; the request only says that the learner asked. A repeated
    /// delivery of `event` returns the same record and records nothing.
    ///
    /// Refused in solo, review and exam mode, after the task is solved, when nothing
    /// is left ([`SessionError::NoHintLeft`]) and when the next level is the solution
    /// ([`SessionError::SolutionNeedsConfirmation`]).
    ///
    /// `protected` is the context outside this session (an exam, a check or a reserve
    /// task open anywhere): no help then, in any mode.
    pub fn hint(
        &mut self,
        event: ClientEventId,
        now: UtcMillis,
        protected: bool,
    ) -> Result<Help, SessionError> {
        if let Some(prior) = self.granted(&event) {
            // The event of the confirmation is not a hint request.
            return if prior.level == HintLevel::Solution {
                Err(SessionError::Conflict { event })
            } else {
                Ok(prior)
            };
        }
        self.help_allowed(Some(&event), protected)?;
        match self.next_hint() {
            None => Err(SessionError::NoHintLeft),
            Some(HintLevel::Solution) => Err(SessionError::SolutionNeedsConfirmation),
            Some(level) => Ok(self.grant(level, event, now)),
        }
    }

    /// The learner asked to see the solution ("Show solution"). Allowed once every
    /// lower level the task has was shown; no attempt is needed. Nothing is shown and
    /// nothing counts as help yet: the session waits for [`Session::confirm_solution`].
    /// Asking again changes nothing. After the solution was shown this does nothing.
    pub fn offer_solution(&mut self, protected: bool) -> Result<(), SessionError> {
        if self.solution_shown() {
            return Ok(());
        }
        self.help_allowed(None, protected)?;
        match self.next_hint() {
            Some(HintLevel::Solution) => {
                self.data.solution_offered = true;
                Ok(())
            }
            Some(next) => Err(SessionError::LowerLevelsFirst { next }),
            None => Err(SessionError::NoHintLeft),
        }
    }

    /// The learner declined the offered solution. Nothing is recorded. Without a pending
    /// offer (any mode, any state) this does nothing; the return value says whether an
    /// offer was withdrawn.
    pub fn decline_solution(&mut self) -> bool {
        std::mem::take(&mut self.data.solution_offered)
    }

    /// The one explicit confirmation of an offered solution: records it and returns it.
    /// The offer is used up. A repeated delivery of `event`, and any later confirmation
    /// in this session, returns the same record and records nothing. Never derived from
    /// the learner's words: only a host action calls this.
    pub fn confirm_solution(
        &mut self,
        event: ClientEventId,
        now: UtcMillis,
        protected: bool,
    ) -> Result<Help, SessionError> {
        if let Some(prior) = self.granted(&event) {
            // The event of an earlier hint is not a confirmation of anything.
            return if prior.level == HintLevel::Solution {
                Ok(prior)
            } else {
                Err(SessionError::Conflict { event })
            };
        }
        let shown = self.data.hints.iter().find_map(|h| {
            (h.level == HintLevel::Solution).then(|| h.content.clone().map(|c| (h.level, c)))
        });
        if let Some(Some((level, content))) = shown {
            return Ok(Help {
                level,
                content,
                replayed: true,
            });
        }
        self.help_allowed(Some(&event), protected)?;
        match self.next_hint() {
            Some(HintLevel::Solution) if self.data.solution_offered => {
                self.data.solution_offered = false;
                Ok(self.grant(HintLevel::Solution, event, now))
            }
            Some(HintLevel::Solution) => Err(SessionError::SolutionNotOffered),
            Some(next) => Err(SessionError::LowerLevelsFirst { next }),
            None => Err(SessionError::NoHintLeft),
        }
    }

    /// Grades and records a submission. See the module documentation for replay,
    /// conflict and exam rules. `attempt_id` and `now` are injected by the caller.
    pub fn submit(
        &mut self,
        client_event: ClientEventId,
        answer: Answer,
        attempt_id: AttemptId,
        now: UtcMillis,
    ) -> Result<Submission, SessionError> {
        answer
            .validate()
            .map_err(|error| SessionError::InvalidAnswer { error })?;
        // What was written is read once, here. A repeat of an older record matches as sent.
        let sent = answer.digest();
        let (answer, refused) = match self.expected().read(&self.data.task.prompt, answer.clone()) {
            Ok(read) => (read, None),
            Err(error) => (answer, Some(error)),
        };
        let digest = answer.digest();
        if let Some(prior) = self
            .data
            .attempts
            .iter()
            .find(|a| a.client_event == client_event)
        {
            if prior.answer_digest == sent || prior.answer_digest == digest {
                return Ok(Submission {
                    receipt: self.receipt(prior),
                    replayed: true,
                });
            }
            return Err(SessionError::Conflict {
                event: client_event,
            });
        }
        // The lock comes first: in an exam, "already solved" would reveal correctness.
        if !self.data.mode.policy().retries && !self.data.attempts.is_empty() {
            return Err(SessionError::ExamAnswerLocked);
        }
        // So does the lock of a prediction, for the same reason.
        if self.prediction_fixed() {
            return Err(SessionError::PredictionFixed);
        }
        if self.is_solved() {
            return Err(SessionError::AlreadySolved);
        }
        // The solution was shown, or the learner left: the task takes no more answers.
        if self.phase() == Phase::Done {
            return Err(SessionError::EpisodeDone);
        }
        if self.event_taken(&client_event) {
            return Err(SessionError::Conflict {
                event: client_event,
            });
        }
        if self.data.attempts.iter().any(|a| a.id == attempt_id) {
            return Err(SessionError::DuplicateAttemptId { id: attempt_id });
        }
        if let Some(error) = refused {
            return Err(SessionError::InvalidAnswer { error });
        }
        let verdict = self
            .expected()
            .check(&answer)
            .map_err(|error| SessionError::InvalidAnswer { error })?;
        let misconception = diagnosis(&self.data.task, &answer, verdict.correct);
        let attempt = Attempt {
            id: attempt_id,
            client_event,
            mode: self.data.mode.attempt_mode(),
            misconception,
            answer,
            answer_digest: digest,
            correct: verdict.correct,
            feedback: verdict.feedback,
            hints: self.data.hints.len() as u32,
            solution_seen: self
                .data
                .hints
                .iter()
                .any(|h| h.level == HintLevel::Solution),
            turns: self.data.turns.len() as u32,
            ordinal: self.data.attempts.len() as u32 + 1,
            submitted_utc: now,
        };
        let receipt = self.receipt(&attempt);
        self.data.attempts.push(attempt);
        // A confirmation is about the state it was offered in.
        self.data.solution_offered = false;
        Ok(Submission {
            receipt,
            replayed: false,
        })
    }

    /// Receipt for attempt `a`. No attempt follows a correct one, so the session is
    /// solved right after `a` exactly when `a` is correct.
    fn receipt(&self, a: &Attempt) -> Receipt {
        // The receipt of a prediction is written before its attempt is stored, so the
        // rule is stated here again: nothing about correctness until the test.
        let show = !self.withheld() && !(self.is_prediction() && self.data.observed.is_none());
        Receipt {
            session_id: self.data.id.clone(),
            client_event: a.client_event.clone(),
            attempt_id: a.id.clone(),
            correct: show.then_some(a.correct),
            feedback: show.then(|| a.feedback.clone()),
            hints_at_submission: a.hints,
            solved: show.then_some(a.correct),
            misconception: a.misconception.as_ref().filter(|_| show).and_then(|tag| {
                self.data.task.repair(tag).map(|repair| Repair {
                    tag: tag.clone(),
                    repair: repair.to_owned(),
                })
            }),
        }
    }

    /// The evidence category of this session, by [`classify`].
    pub fn evidence(&self) -> Evidence {
        classify(
            self.has_finite_answer(),
            self.data.attempts.iter().map(|a| Trial {
                correct: a.correct,
                helped: a.hints > 0 || a.solution_seen || a.turns > 0,
            }),
        )
    }

    /// Whether the task's answer is picked from a finite set, so that only the first
    /// submission is graded and a first-try success is weak evidence on its own.
    pub fn has_finite_answer(&self) -> bool {
        self.data.task.answer.guess_space().is_some()
    }

    /// Whether the session is solved by picking (a possible guess). `false` while
    /// unsolved.
    pub fn is_weak_evidence(&self) -> bool {
        self.is_solved() && self.has_finite_answer()
    }

    /// Whether a correct first submission is strong evidence although the answer is
    /// picked from a finite set: the task is an instance of the primary form of its
    /// skill and one uniform random submission hits the key with a chance of at most
    /// one in `params.strong_guess_space` (EVD-12).
    pub fn first_try_is_strong(&self, params: &crate::params::Params) -> bool {
        let task = &self.data.task;
        task.instance().is_some_and(|i| i.primary)
            && task
                .answer
                .guess_space()
                .is_some_and(|n| n >= params.strong_guess_space)
    }
}
