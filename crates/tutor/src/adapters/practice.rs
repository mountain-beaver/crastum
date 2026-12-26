//! Sends the requests of [`crate::practice`]: the tasks with one silent repair, the feedback
//! once. Every request leaves a meter record; nothing invalid is ever returned.

use std::time::Instant;

use super::{Adapter, Cancel, DraftAttempt, Outcome, Reply, StopReason, exchange, meter_record};
use crate::consent::{ApprovedRequest, ConsentError};
use crate::generate::{DraftOrigin, DraftProblem, GeneratedPack, GeneratedRecord, MAX_TOPIC_CHARS};
use crate::meter::{OutcomeKind, Usage};
use crate::practice::{
    CheckedPractice, PRACTICE_PROMPT_VERSION, Practice, PracticeRequest, RubricGrade,
    RubricRequest, approved_budget, approved_rubric, check_practice, check_rubric, repair_practice,
    settle_practice,
};

/// The result of a run whose reply is one checked object: a practice, its feedback, the name
/// of a topic, the route to a goal.
#[derive(Debug, Clone, PartialEq)]
pub struct PracticeRun<T> {
    /// What passed its checks; `None` with the reason in `code`.
    pub value: Option<T>,
    /// `valid`, `practice_invalid` (tasks) or `invalid_output` (the others) when no reply
    /// passed its checks, or the code of the outcome that stopped the run.
    pub code: &'static str,
    /// Every request in order; feed each `record` to the meter.
    pub attempts: Vec<DraftAttempt>,
}

impl<T> PracticeRun<T> {
    fn end(value: Option<T>, code: &'static str, attempts: Vec<DraftAttempt>) -> PracticeRun<T> {
        PracticeRun {
            value,
            code,
            attempts,
        }
    }
}

/// The attempt line of a request that ended without a reply to check.
pub(super) fn stopped(
    req: &ApprovedRequest,
    attempt: u8,
    reason: &Outcome,
    usage: Usage,
    started: Instant,
) -> DraftAttempt {
    DraftAttempt {
        attempt,
        digest: req.digest().to_string(),
        record: meter_record(req, reason, reason.kind(), usage, started),
        problems: Vec::new(),
        stopped: Some(reason.code()),
    }
}

/// The attempt line of a reply, charged like any completed request.
fn replied(
    req: &ApprovedRequest,
    attempt: u8,
    problems: &[DraftProblem],
    usage: Usage,
    started: Instant,
) -> DraftAttempt {
    let kind = if problems.is_empty() {
        OutcomeKind::Valid
    } else {
        OutcomeKind::Invalid
    };
    DraftAttempt {
        attempt,
        digest: req.digest().to_string(),
        record: meter_record(req, &Outcome::Refused, kind, usage, started),
        problems: problems.to_vec(),
        stopped: None,
    }
}

/// A request that is not the approved one: recorded, and nothing is sent.
pub(super) fn refused<T>(req: &ApprovedRequest) -> PracticeRun<T> {
    let reason = Outcome::ConsentRefused {
        error: ConsentError::WrongKind,
    };
    let attempt = stopped(req, 1, &reason, Usage::default(), Instant::now());
    PracticeRun::end(None, reason.code(), vec![attempt])
}

async fn send(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    cancel: &Cancel,
) -> (Result<Reply, Outcome>, Usage) {
    // Nothing is shown before it is checked, so the stream is not forwarded.
    exchange(adapter, req, cancel, &mut |_| {}).await
}

/// The pack of the core tasks with its record, marked generated.
fn finish(
    checked: CheckedPractice,
    first: &ApprovedRequest,
    req: &PracticeRequest,
    attempts: u8,
) -> Practice {
    let pack = checked.pack.map(|pack| {
        let origin = DraftOrigin {
            prompt_version: PRACTICE_PROMPT_VERSION.to_string(),
            provider: first.destination().provider,
            model: first.destination().model.clone(),
            request_id: first.request_id().to_string(),
            attempts,
            topic: req.topic_title.chars().take(MAX_TOPIC_CHARS).collect(),
        };
        let record = GeneratedRecord::new(&pack, origin);
        GeneratedPack {
            canonical_json: pack.canonical_json(),
            pack,
            record,
        }
    });
    Practice {
        title: checked.title,
        steps: checked.steps,
        pack,
        takeaways: checked.takeaways,
    }
}

/// A reply that failed its checks.
pub(super) struct Refused<T> {
    /// What the repair is told.
    pub(super) problems: Vec<DraftProblem>,
    /// What can be used of it all the same.
    pub(super) usable: Option<Box<T>>,
}

impl<T> From<Vec<DraftProblem>> for Refused<T> {
    fn from(problems: Vec<DraftProblem>) -> Refused<T> {
        Refused {
            problems,
            usable: None,
        }
    }
}

/// Sends `first` and, while a reply fails `check`, a repair made by `repair` from the reply
/// and its problems. What can be used of a refused reply is returned, as `valid`, when no later
/// reply is better or the repair does not arrive. `invalid` is the code when no reply can be used.
pub(super) async fn repaired_run<T>(
    adapter: &dyn Adapter,
    first: &ApprovedRequest,
    max_repairs: u8,
    invalid: &'static str,
    cancel: &Cancel,
    check: impl Fn(&str, bool) -> Result<T, Refused<T>>,
    repair: impl Fn(u8, &str, &[DraftProblem]) -> Result<ApprovedRequest, ConsentError>,
) -> PracticeRun<T> {
    let mut current = first.clone();
    let mut attempts = Vec::new();
    let mut attempt: u8 = 1;
    let mut spare: Option<T> = None;
    loop {
        let started = Instant::now();
        let (reply, usage) = send(adapter, &current, cancel).await;
        let reply = match reply {
            Ok(reply) => reply,
            Err(reason) => {
                attempts.push(stopped(&current, attempt, &reason, usage, started));
                let spare = spare.filter(|_| !cancel.is_cancelled());
                let code = spare.as_ref().map_or(reason.code(), |_| "valid");
                return PracticeRun::end(spare, code, attempts);
            }
        };
        let truncated = reply.stop == StopReason::MaxTokens;
        let Refused { problems, usable } = match check(&reply.text, truncated) {
            Ok(value) => {
                attempts.push(replied(&current, attempt, &[], usage, started));
                return PracticeRun::end(Some(value), "valid", attempts);
            }
            Err(refused) => refused,
        };
        attempts.push(replied(&current, attempt, &problems, usage, started));
        spare = usable.map(|value| *value).or(spare);
        if attempt > max_repairs {
            let code = spare.as_ref().map_or(invalid, |_| "valid");
            return PracticeRun::end(spare, code, attempts);
        }
        if cancel.is_cancelled() {
            return PracticeRun::end(None, Outcome::Cancelled.code(), attempts);
        }
        current = match repair(attempt, &reply.text, &problems) {
            Ok(next) => next,
            Err(error) => return PracticeRun::end(None, error.code(), attempts),
        };
        attempt += 1;
    }
}

/// Sends the approved request for tasks and, when its reply fails the checks, one repair.
pub async fn practice_run(
    adapter: &dyn Adapter,
    first: &ApprovedRequest,
    req: &PracticeRequest,
    cancel: &Cancel,
) -> PracticeRun<Practice> {
    let Some(max_repairs) = approved_budget(first, req) else {
        return refused(first);
    };
    let run = repaired_run(
        adapter,
        first,
        max_repairs,
        "practice_invalid",
        cancel,
        |reply, truncated| {
            check_practice(reply, truncated, req).map_err(|problems| Refused {
                problems,
                usable: settle_practice(reply, req).map(Box::new),
            })
        },
        |attempt, reply, problems| repair_practice(first, req, attempt, reply, problems),
    )
    .await;
    // One attempt and its repairs: a handful.
    let sent = u8::try_from(run.attempts.len()).unwrap_or(u8::MAX);
    PracticeRun {
        value: run.value.map(|checked| finish(checked, first, req, sent)),
        code: run.code,
        attempts: run.attempts,
    }
}

/// Sends the approved request for feedback.
pub async fn rubric_run(
    adapter: &dyn Adapter,
    approved: &ApprovedRequest,
    req: &RubricRequest,
    cancel: &Cancel,
) -> PracticeRun<RubricGrade> {
    if !approved_rubric(approved, req) {
        return refused(approved);
    }
    let started = Instant::now();
    let (reply, usage) = send(adapter, approved, cancel).await;
    let reply = match reply {
        Ok(reply) => reply,
        Err(reason) => {
            let attempt = stopped(approved, 1, &reason, usage, started);
            return PracticeRun::end(None, reason.code(), vec![attempt]);
        }
    };
    let (value, problems) = match check_rubric(&reply.text, req) {
        Ok(grade) => (Some(grade), Vec::new()),
        Err(problems) => (None, problems),
    };
    let code = if value.is_some() {
        "valid"
    } else {
        "invalid_output"
    };
    let attempt = replied(approved, 1, &problems, usage, started);
    PracticeRun::end(value, code, vec![attempt])
}
