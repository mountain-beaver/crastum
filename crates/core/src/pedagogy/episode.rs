//! The episode: one learner working on one task instance, from the first look to an
//! outcome. The data lives in the [`crate::session::Session`]; this module holds the
//! vocabulary and the rules that do not depend on a subject, a scene, a provider or an
//! interface.
//!
//! Three things are kept apart on purpose:
//!
//! - whether the learner got help (any level of the ladder, any tutor reply shown while
//!   the task was open);
//! - the position on the help ladder ([`crate::pedagogy::ladder`]);
//! - how many guiding replies the tutor has made ([`TurnKind::Guiding`]).
//!
//! A tutor reply is help but not a level; a level is help but not a reply; "I'm stuck"
//! is neither. Nothing here reads the learner's words: the rules count actions, they do
//! not guess moods or intentions.
//!
//! When the tutor stops asking. A guiding reply is allowed only while all of these hold:
//! fewer than P-07 were made on this task; the learner has added something since the
//! last one (a submission or a message); the learner said "I'm stuck" fewer than
//! [`STUCK_ENDS_QUESTIONS`] times; questions are not paused for the thread. Help on
//! request (the ladder, a direct answer) stays available in every one of those cases:
//! nobody has to guess, or to answer a question, to get an explanation.
//!
//! Who decides what a reply is. The host takes [`TurnKind`] from the structure of the
//! tutor's reply (the contract of the tutor names the kind of every reply), never from
//! its text, and [`Origin`] from what started the request: an action of the learner, or
//! the tutor's own initiative. An unprompted reply is recorded only where
//! [`Allowed::auto_question`] holds.
//!
//! After the task is finished the learner may still ask the tutor ("why?"). Such a
//! reply is not help on the finished task, so it is shown without being recorded:
//! [`Allowed::ask_tutor`] stays true, [`Allowed::reply_counts_as_help`] is false, and
//! the session refuses to record it.

use serde::{Deserialize, Serialize};

use crate::pedagogy::ladder::HintLevel;

/// The second "I'm stuck" on a task ends the guiding questions on it (DLG-5).
pub const STUCK_ENDS_QUESTIONS: u32 = 2;

/// "I'm stuck" presses recorded per task; further ones change nothing.
pub const MAX_STUCK_RECORDS: usize = 8;

/// Tutor replies recorded per task.
pub const MAX_TURNS: usize = 64;

/// Where an episode is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Nothing was submitted yet.
    BeforeCommit,
    /// A submission was wrong; the task is still open.
    Open,
    /// Finished: solved, the solution was viewed, the learner left, or the one answer of
    /// an exam item was given.
    Done,
}

/// How a finished episode ended (EVD-2). Closing the application is not an outcome: the
/// episode is restored and continues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Solved without help, by an own answer.
    IndependentlySolved,
    /// Solved without help, but the answer is one of a finite set and the first
    /// submission was wrong.
    SolvedByElimination,
    /// Solved after help.
    SolvedWithHelp,
    /// The solution of the task was shown.
    SolutionViewed,
    /// Left after a wrong submission.
    NotSolved,
    /// Skipped before any submission.
    Skipped,
    /// Left before any submission.
    Abandoned,
}

/// How the learner closed an unfinished task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leave {
    /// "Skip": on to another task.
    Skip,
    /// "Leave": out of the lesson or the practice.
    Abandon,
}

/// What a tutor reply is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnKind {
    /// A guiding question or remark: counted against P-07.
    Guiding,
    /// A direct answer to what the learner asked: not counted against P-07.
    Reply,
}

/// What started a tutor reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// The learner asked: a message, "Ask tutor", a pressed action.
    Asked,
    /// The tutor speaks on its own after a wrong submission.
    Auto,
}

/// How much the tutor does by itself (a learner's setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Initiative {
    /// The tutor speaks only in answer to the learner's action.
    #[default]
    OnRequest,
    /// The tutor may ask a question on its own, where [`Settings::auto_questions`]
    /// allows it.
    Guided,
}

/// Pedagogy state of a thread, stored by the host with the thread. It outlives a task
/// and a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    /// "Stop questions": no guiding replies in this thread until the learner turns
    /// them on again.
    #[serde(default)]
    pub questions_paused: bool,
}

impl Branch {
    /// "Stop questions". Takes effect at once: a reply that was on its way is refused
    /// when it arrives.
    pub fn stop_questions(self) -> Branch {
        Branch {
            questions_paused: true,
        }
    }

    /// The learner turned the questions on again.
    pub fn resume_questions(self) -> Branch {
        Branch {
            questions_paused: false,
        }
    }
}

/// What the host knows when it asks what is allowed: the learner's preferences and the
/// state of the thread. Two separate consents are not here and do not follow from these:
/// the permission to send data to a model belongs to the host's consent rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    /// Who starts a reply.
    pub initiative: Initiative,
    /// The separate, explicit consent "the tutor may ask a question after a wrong
    /// answer (counts as help)". Off by default; [`Initiative::Guided`] alone does not
    /// give it.
    pub auto_questions: bool,
    /// [`Branch::questions_paused`] of the thread.
    pub questions_paused: bool,
}

/// Why a guiding reply is not allowed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GuidingRefusal {
    /// The mode has no tutor, or the context is protected.
    HelpOff,
    /// The task is finished.
    Done,
    /// "Stop questions" is in force for the thread.
    Paused,
    /// The learner said "I'm stuck" twice on this task.
    Stuck,
    /// P-07 guiding replies were made on this task.
    Budget,
    /// The learner has added nothing since the last guiding reply.
    NoNewInformation,
    /// The reply was not asked for, and an unprompted one is not allowed now: no
    /// separate consent, another initiative setting, or not directly after a wrong
    /// submission.
    NotAsked,
}

/// What a learner may do now, and what the tutor may. The host shows exactly these
/// actions and takes no decision of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Allowed {
    /// Another submission is accepted.
    pub submit: bool,
    /// "Hint" gives this level (always below the solution).
    pub hint: Option<HintLevel>,
    /// "Show solution" is available: every lower level was shown.
    pub offer_solution: bool,
    /// The solution was offered and waits for its confirmation.
    pub confirm_solution: bool,
    /// The learner may ask the tutor.
    pub ask_tutor: bool,
    /// A tutor reply shown now counts as help on this task (the price named beside the
    /// input field).
    pub reply_counts_as_help: bool,
    /// Why the tutor may not answer a request with a guiding question now; `None` when
    /// it may.
    pub guiding_refusal: Option<GuidingRefusal>,
    /// The tutor may ask a question on its own right now: only directly after a wrong
    /// submission, with the separate consent, within the same limits.
    pub auto_question: bool,
    /// "I'm stuck" is available.
    pub stuck: bool,
    /// "Stop questions" is available. Always.
    pub stop_questions: bool,
    /// "Skip" and "Leave" close the task.
    pub leave: bool,
}

/// The facts of an episode the rules read. Built by the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    /// Where the episode is.
    pub phase: Phase,
    /// The mode gives hints.
    pub hints: bool,
    /// The mode has a tutor.
    pub tutor: bool,
    /// Another submission would be accepted.
    pub can_submit: bool,
    /// The next level of the ladder.
    pub next_hint: Option<HintLevel>,
    /// The solution was offered.
    pub solution_offered: bool,
    /// Guiding replies made on this task.
    pub guiding_turns: u32,
    /// The learner added something (a submission, a message) since the last guiding
    /// reply.
    pub new_information: bool,
    /// "I'm stuck" presses on this task.
    pub stuck: u32,
    /// The last thing that happened is a wrong submission: nothing was shown since.
    pub just_wrong: bool,
}

/// Whether a guiding reply may be made now, and if not, why. The same check runs when a
/// reply is recorded, so a reply that became disallowed while it was on its way is not
/// shown.
pub fn guiding(
    f: &Facts,
    guiding_limit: u32,
    settings: Settings,
    protected: bool,
) -> Result<(), GuidingRefusal> {
    if !f.tutor || protected {
        Err(GuidingRefusal::HelpOff)
    } else if f.phase == Phase::Done {
        Err(GuidingRefusal::Done)
    } else if settings.questions_paused {
        Err(GuidingRefusal::Paused)
    } else if f.stuck >= STUCK_ENDS_QUESTIONS {
        Err(GuidingRefusal::Stuck)
    } else if f.guiding_turns >= guiding_limit {
        Err(GuidingRefusal::Budget)
    } else if f.guiding_turns > 0 && !f.new_information {
        Err(GuidingRefusal::NoNewInformation)
    } else {
        Ok(())
    }
}

/// What is allowed now. `protected` is the global protected context (an open exam,
/// check, solo or review session anywhere): every kind of help is off in it.
pub fn allowed(f: &Facts, guiding_limit: u32, settings: Settings, protected: bool) -> Allowed {
    let open = f.phase != Phase::Done;
    let help = f.hints && !protected && open;
    let below_solution = f.next_hint.filter(|l| *l != HintLevel::Solution);
    let guiding_refusal = guiding(f, guiding_limit, settings, protected).err();
    Allowed {
        submit: f.can_submit,
        hint: below_solution.filter(|_| help),
        offer_solution: help && f.next_hint == Some(HintLevel::Solution) && !f.solution_offered,
        confirm_solution: help && f.solution_offered,
        ask_tutor: f.tutor && !protected,
        reply_counts_as_help: f.tutor && !protected && open,
        auto_question: guiding_refusal.is_none()
            && settings.initiative == Initiative::Guided
            && settings.auto_questions
            && f.just_wrong,
        guiding_refusal,
        stuck: help,
        stop_questions: true,
        leave: open,
    }
}

/// What "I'm stuck" gives back. It shows nothing and records no help: it only says
/// which action to offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Stuck {
    /// Presses on this task, this one included.
    pub count: u32,
    /// Guiding questions are over for this task: offer only the next hint and a break.
    pub questions_ended: bool,
    /// The level "Hint" would give ([`HintLevel::Solution`]: only the confirmed
    /// solution is left; it never opens by itself).
    pub next_hint: Option<HintLevel>,
    /// `true` when this press was delivered before and nothing new was recorded.
    pub replayed: bool,
}
