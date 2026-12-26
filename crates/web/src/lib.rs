//! WebAssembly bindings for the Atlas web demo (stage 02). Thin wrapper over `atlas-core`:
//! stateless JSON functions over snapshots. The TypeScript bridge keeps the state (in
//! memory and in browser storage); every learning transition (session, answer, hint,
//! assessment, plan) is computed here by the core, so the web demo grades exactly like
//! the native host.
//!
//! Every binding takes one JSON request string and returns one JSON string, either
//! `{"ok": <result>}` or `{"err": <error>}`. The error has the shape of the desktop
//! host's `CommandError` (`code`, `message`, `retryable`, `detail`, `answer`) with the same
//! codes for core refusals (`session`, `assessment`, `plan`, `conflict`, ...), so the UI
//! maps both hosts' errors through one catalog. Snapshots of sessions and runs travel as
//! opaque JSON strings: JavaScript never parses them (64-bit seeds would lose precision).

// Errors are turned into JSON right away at the binding; their size does not matter.
#![allow(clippy::result_large_err)]

use std::collections::BTreeSet;

use atlas_core::answer::Answer;
use atlas_core::assessment::{AssessmentError, AssessmentKind, AssessmentRun, items_from_pack};
use atlas_core::digest::sha256_hex;
use atlas_core::model::{
    AttemptId, ClientEventId, Mode, NodeId, RunId, SessionId, TaskId, UtcMillis,
};
use atlas_core::pack::{Pack, PackError, PackSummary};
use atlas_core::plan::{PlanBook, PlanError, PlanNode, PlanRev, Proposal, StudyConstraints};
use atlas_core::port::ErrorDetail;
use atlas_core::scene::SceneState;
use atlas_core::session::{Session, SessionError};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

/// The built-in packs, compiled in (the same files the desktop host registers).
pub const BUILTIN_PACKS: &[&str] = include!("../../../packs/builtin.rs");

/// Earlier revisions of built-in packs, still read (packs/retired.rs).
pub const RETIRED_PACKS: &[&str] = include!("../../../packs/retired.rs");

/// Largest request accepted by a binding (a plan book with many revisions fits easily).
pub const MAX_REQUEST_BYTES: usize = 2 * 1024 * 1024;
/// Longest plan goal and node title, in characters (as the native store).
const MAX_TITLE_CHARS: usize = 200;
/// Most prerequisites of one plan node (as the native store).
const MAX_REQUIRES: usize = 200;

// ---- errors ---------------------------------------------------------------------------

/// A refused call, shaped like the desktop host's `CommandError`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WebError {
    /// Stable code (docs/storage.md, "Failures"; the same codes as the native host).
    pub code: &'static str,
    /// English message for logs and fallbacks; no learner text.
    pub message: String,
    /// Whether the same call may succeed later. Core refusals never are.
    pub retryable: bool,
    /// The typed error, shaped like the native store error (`{"error": ..., ...}`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Value>,
    /// Structured answer detail (an unreadable expression: code and position).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<ErrorDetail>,
}

impl WebError {
    fn new(code: &'static str, message: impl Into<String>, detail: Value) -> WebError {
        WebError {
            code,
            message: message.into(),
            retryable: false,
            detail: Some(detail),
            answer: None,
        }
    }

    /// A field breaks a rule (`invalid`, as the native store).
    pub fn invalid(field: &'static str, reason: &'static str) -> WebError {
        WebError::new(
            "invalid",
            format!("invalid {field}: {reason}"),
            json!({"error": "invalid", "field": field, "reason": reason}),
        )
    }

    fn not_found(what: &'static str) -> WebError {
        WebError::new(
            "not_found",
            format!("{what} not found"),
            json!({"error": "not_found", "what": what}),
        )
    }

    fn corrupt(detail: &'static str) -> WebError {
        WebError::new(
            "corrupt",
            format!("stored data failed validation: {detail}"),
            json!({"error": "corrupt", "detail": detail}),
        )
    }

    fn session(cause: SessionError) -> WebError {
        let code = match cause {
            SessionError::Conflict { .. } | SessionError::StaleDraft { .. } => "conflict",
            _ => "session",
        };
        WebError {
            code,
            message: format!("session: {cause}"),
            retryable: false,
            answer: ErrorDetail::from_session(&cause),
            detail: Some(json!({"error": "session", "cause": cause})),
        }
    }

    fn assessment(cause: AssessmentError) -> WebError {
        WebError {
            code: "assessment",
            message: format!("assessment: {cause}"),
            retryable: false,
            answer: ErrorDetail::from_assessment(&cause),
            detail: Some(json!({"error": "assessment", "cause": cause})),
        }
    }

    fn plan(cause: PlanError) -> WebError {
        let code = match cause {
            PlanError::Conflict { .. } => "conflict",
            _ => "plan",
        };
        WebError::new(
            code,
            format!("plan: {cause}"),
            json!({"error": "plan", "cause": cause}),
        )
    }

    fn pack(cause: PackError) -> WebError {
        WebError::new(
            "pack",
            format!("pack: {cause}"),
            json!({"error": "pack", "cause": cause}),
        )
    }
}

type Res<T> = Result<T, WebError>;

fn parse<T: DeserializeOwned>(text: &str) -> Res<T> {
    if text.len() > MAX_REQUEST_BYTES {
        return Err(WebError::invalid("request", "is too large"));
    }
    serde_json::from_str(text).map_err(|_| WebError::invalid("request", "does not fit the command"))
}

fn reply<T: Serialize>(r: Res<T>) -> String {
    let v = match r {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "err": e }),
    };
    serde_json::to_string(&v).unwrap_or_else(|_| {
        r#"{"err":{"code":"internal","message":"could not encode the result","retryable":false}}"#
            .to_owned()
    })
}

// ---- packs ----------------------------------------------------------------------------

/// The built-in packs, parsed once: every knowledge map, review queue and write asks for them.
fn builtin_packs() -> Res<&'static [Pack]> {
    static PARSED: std::sync::OnceLock<Vec<Pack>> = std::sync::OnceLock::new();
    if let Some(packs) = PARSED.get() {
        return Ok(packs);
    }
    let packs = BUILTIN_PACKS
        .iter()
        .map(|t| Pack::parse(t).map_err(WebError::pack))
        .collect::<Res<Vec<_>>>()?;
    Ok(PARSED.get_or_init(|| packs))
}

fn retired_packs() -> Res<Vec<Pack>> {
    RETIRED_PACKS
        .iter()
        .map(|t| Pack::parse(t).map_err(WebError::pack))
        .collect()
}

/// Summaries of the earlier revisions: a stored session or run may name one.
pub fn retired_catalog() -> Res<Vec<PackSummary>> {
    Ok(retired_packs()?.iter().map(Pack::summary).collect())
}

/// A built-in pack, or the solids lab pack (`atlas.solids`, stage 04), which is not in
/// the catalog but runs sessions like any built-in.
fn builtin(id: &str, rev: u32) -> Res<&'static Pack> {
    // Parsed once: every session command asks for its pack.
    static ALL: std::sync::OnceLock<Vec<Pack>> = std::sync::OnceLock::new();
    let all = match ALL.get() {
        Some(all) => all,
        None => {
            let mut all = builtin_packs()?.to_vec();
            all.push(atlas_core::lab::solids_pack().map_err(WebError::pack)?);
            all.extend(retired_packs()?);
            ALL.get_or_init(|| all)
        }
    };
    all.iter()
        .find(|p| p.id().as_str() == id && p.rev().0 == rev)
        .ok_or_else(|| WebError::not_found("pack"))
}

/// Key-free summaries of the built-in packs, in topic order (as `pack_list` on desktop).
pub fn catalog() -> Res<Vec<PackSummary>> {
    Ok(builtin_packs()?.iter().map(Pack::summary).collect())
}

/// The seed of a session or run: the one given, or one derived from its identifier
/// (the same rule as the desktop host, so a retried request is the same request).
pub fn seed_for(seed: Option<u64>, id: &str) -> u64 {
    seed.unwrap_or_else(|| {
        let hex = sha256_hex(format!("atlas-seed\n{id}").as_bytes());
        u64::from_str_radix(&hex[..16], 16).unwrap_or(0)
    })
}

/// Attempt identity from the session and the client event (the native store's rule):
/// a repeated delivery of one event is the same attempt.
pub fn attempt_id_for(session: &SessionId, event: &ClientEventId) -> AttemptId {
    let digest = sha256_hex(format!("{}\n{}", session.as_str(), event.as_str()).as_bytes());
    AttemptId::new(format!("a-{}", &digest[..40])).expect("a- and 40 hex digits fit the ID rule")
}

// ---- sessions -------------------------------------------------------------------------

/// `session_begin`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeginRequest {
    /// New session identifier.
    pub session_id: SessionId,
    /// Built-in pack.
    pub pack_id: String,
    /// Pack revision.
    pub pack_rev: u32,
    /// Task.
    pub task_id: TaskId,
    /// Learning mode.
    pub mode: Mode,
    /// Seed; derived from the session identifier when absent.
    #[serde(default)]
    pub seed: Option<u64>,
}

/// A session with what the view shows of it.
#[derive(Debug, Serialize)]
pub struct SessionReply {
    /// The core snapshot (opaque JSON text).
    pub snapshot: String,
    /// `SessionView`.
    pub view: Value,
    /// `TaskView`.
    pub task: Value,
}

fn session_reply(s: &Session) -> Res<SessionReply> {
    let task = builtin(s.pack().id.as_str(), s.pack().rev.0)?.with_varies(s.task_view());
    Ok(SessionReply {
        snapshot: serde_json::to_string(s).map_err(|_| WebError::corrupt("session"))?,
        view: serde_json::to_value(s.view()).map_err(|_| WebError::corrupt("session"))?,
        task: serde_json::to_value(task).map_err(|_| WebError::corrupt("session"))?,
    })
}

/// Restores a snapshot (re-validated by the core) and checks it against its built-in pack.
fn restore_session(snapshot: &str) -> Res<Session> {
    let s: Session =
        serde_json::from_str(snapshot).map_err(|_| WebError::corrupt("session snapshot"))?;
    let pack = builtin(s.pack().id.as_str(), s.pack().rev.0)
        .map_err(|_| WebError::corrupt("session pack"))?;
    s.verify_against(pack)
        .map_err(|_| WebError::corrupt("session does not match its pack"))?;
    Ok(s)
}

/// Starts a session on a task of a built-in pack.
pub fn session_begin(r: BeginRequest) -> Res<SessionReply> {
    let pack = builtin(&r.pack_id, r.pack_rev)?;
    let seed = seed_for(r.seed, r.session_id.as_str());
    let s =
        Session::begin(r.session_id, pack, &r.task_id, r.mode, seed).map_err(WebError::session)?;
    session_reply(&s)
}

/// `{ snapshot }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRequest {
    /// The core snapshot as stored.
    pub snapshot: String,
}

/// Reopens a stored session.
pub fn session_open(r: SnapshotRequest) -> Res<SessionReply> {
    session_reply(&restore_session(&r.snapshot)?)
}

/// One recorded attempt's receipt, re-derived from the session.
#[derive(Debug, Serialize)]
pub struct DerivedReceipt {
    /// The receipt the core issued (replayed from the attempt).
    pub receipt: Value,
    /// When the attempt was submitted, UTC milliseconds.
    pub submitted_utc: i64,
}

/// The receipts of every attempt a stored session holds, re-derived by the core (a replay of
/// each attempt's event and answer), so a restore never trusts receipts carried beside it.
pub fn session_receipts(r: SnapshotRequest) -> Res<Vec<DerivedReceipt>> {
    let s = restore_session(&r.snapshot)?;
    s.attempts()
        .iter()
        .map(|a| {
            let mut replay = s.clone();
            let sub = replay
                .submit(
                    a.client_event.clone(),
                    a.answer.clone(),
                    a.id.clone(),
                    a.submitted_utc,
                )
                .map_err(WebError::session)?;
            if !sub.replayed {
                return Err(WebError::corrupt("attempt"));
            }
            Ok(DerivedReceipt {
                receipt: serde_json::to_value(&sub.receipt)
                    .map_err(|_| WebError::corrupt("receipt"))?,
                submitted_utc: a.submitted_utc.0,
            })
        })
        .collect()
}

/// `draft_save`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftRequest {
    /// The session snapshot.
    pub snapshot: String,
    /// Draft sequence, strictly increasing.
    pub seq: u64,
    /// The scene the learner set.
    pub scene: SceneState,
}

/// Saves a sequenced scene draft into the session.
pub fn draft_save(r: DraftRequest) -> Res<SessionReply> {
    let mut s = restore_session(&r.snapshot)?;
    s.save_draft(r.seq, r.scene).map_err(WebError::session)?;
    session_reply(&s)
}

/// `hint_request`, `solution_confirm`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HintRequest {
    /// The session snapshot.
    pub snapshot: String,
    /// Client event, generated once per request: a repeated delivery returns the same
    /// record.
    pub client_event: ClientEventId,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// `solution_offer`, `solution_decline`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolutionRequest {
    /// The session snapshot.
    pub snapshot: String,
}

/// A granted level of help with the session that recorded it.
#[derive(Debug, Serialize)]
pub struct HintReply {
    /// The session after recording the hint.
    #[serde(flatten)]
    pub session: SessionReply,
    /// The core `HintContent`.
    pub hint: Value,
    /// The level the core gave.
    pub level: Value,
    /// Whether this is the record of an earlier delivery.
    pub replayed: bool,
}

fn hint_reply(s: &Session, help: atlas_core::session::Help) -> Res<HintReply> {
    let json = |v: Result<Value, serde_json::Error>| v.map_err(|_| WebError::corrupt("hint"));
    Ok(HintReply {
        session: session_reply(s)?,
        hint: json(serde_json::to_value(&help.content))?,
        level: json(serde_json::to_value(help.level))?,
        replayed: help.replayed,
    })
}

/// Records the next level of help before it is shown and returns it. The core decides
/// the level.
pub fn hint_request(r: HintRequest) -> Res<HintReply> {
    let mut s = restore_session(&r.snapshot)?;
    let help = s
        .hint(r.client_event, UtcMillis(r.now), false)
        .map_err(WebError::session)?;
    hint_reply(&s, help)
}

/// The learner asked for the solution: the session waits for the confirmation.
pub fn solution_offer(r: SolutionRequest) -> Res<SessionReply> {
    let mut s = restore_session(&r.snapshot)?;
    s.offer_solution(false).map_err(WebError::session)?;
    session_reply(&s)
}

/// The learner declined the offered solution.
pub fn solution_decline(r: SolutionRequest) -> Res<SessionReply> {
    let mut s = restore_session(&r.snapshot)?;
    s.decline_solution();
    session_reply(&s)
}

/// The one confirmation of an offered solution: records it and returns it.
pub fn solution_confirm(r: HintRequest) -> Res<HintReply> {
    let mut s = restore_session(&r.snapshot)?;
    let help = s
        .confirm_solution(r.client_event, UtcMillis(r.now), false)
        .map_err(WebError::session)?;
    hint_reply(&s, help)
}

/// `attempt_submit`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitRequest {
    /// The session snapshot.
    pub snapshot: String,
    /// Client event, generated once per submission.
    pub client_event: ClientEventId,
    /// The answer in its wire form.
    pub answer: Answer,
    /// Time, UTC milliseconds.
    pub now: i64,
    /// Reasoning and confidence (stage 04; never graded).
    #[serde(default)]
    pub evidence: Option<atlas_core::evidence::AnswerEvidence>,
    /// The evidence the store holds under this attempt, when the event may be a retry:
    /// a replay must carry the same evidence.
    #[serde(default)]
    pub recorded_evidence: Option<atlas_core::evidence::AnswerEvidence>,
}

/// A graded submission.
#[derive(Debug, Serialize)]
pub struct SubmitReply {
    /// The session after the attempt (unchanged on a replay).
    #[serde(flatten)]
    pub session: SessionReply,
    /// The core receipt.
    pub receipt: Value,
    /// True when this event was already recorded with the same answer: nothing new.
    pub replayed: bool,
    /// The next task of the pack after a solved one.
    pub next: Option<TaskId>,
    /// Id of the committed attempt. Only the id: the grading stays in the receipt, which
    /// withholds it while the mode does (an exam), as the desktop host does.
    pub attempt_id: String,
    /// The evidence record to store with the attempt (stage 04; absent without evidence
    /// and on a replay).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<atlas_core::history::EvidenceRecord>,
}

/// Grades and records a submission. A repeated event with the same answer replays the
/// original receipt; with another answer it is a `conflict`.
pub fn attempt_submit(r: SubmitRequest) -> Res<SubmitReply> {
    let evidence = learning::checked_evidence(r.evidence)?;
    let mut s = restore_session(&r.snapshot)?;
    let attempt_id = attempt_id_for(s.id(), &r.client_event);
    let sub = s
        .submit(
            r.client_event,
            r.answer,
            attempt_id.clone(),
            UtcMillis(r.now),
        )
        .map_err(WebError::session)?;
    let next = if sub.receipt.solved == Some(true) {
        let pack = builtin(s.pack().id.as_str(), s.pack().rev.0)?;
        pack.listed()
            .map(|t| &t.id)
            .skip_while(|t| *t != s.task_id())
            .nth(1)
            .cloned()
    } else {
        None
    };
    if !s.attempts().iter().any(|a| a.id == attempt_id) {
        return Err(WebError::corrupt("attempt"));
    }
    if sub.replayed {
        learning::same_evidence(evidence.as_ref(), r.recorded_evidence.as_ref())?;
    }
    let evidence = if sub.replayed {
        None
    } else {
        learning::attempt_evidence(attempt_id.as_str(), s.pack().id.as_str(), evidence, r.now)
    };
    Ok(SubmitReply {
        evidence,
        attempt_id: attempt_id.as_str().to_owned(),
        receipt: serde_json::to_value(&sub.receipt).map_err(|_| WebError::corrupt("receipt"))?,
        replayed: sub.replayed,
        next,
        session: session_reply(&s)?,
    })
}

// ---- assessment runs ------------------------------------------------------------------

/// `run_start`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunStartRequest {
    /// New run identifier.
    pub run_id: RunId,
    /// Quick check, placement, exam, review or delayed transfer.
    pub kind: AssessmentKind,
    /// Skills (`pack/task`) the learner took out of the review.
    #[serde(default)]
    pub withdrawn: Vec<String>,
    /// Built-in pack.
    pub pack_id: String,
    /// Pack revision.
    pub pack_rev: u32,
    /// Seed; derived from the run identifier when absent.
    #[serde(default)]
    pub seed: Option<u64>,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// A run with what the view shows of it (the native `RunStatus` without thread and time).
#[derive(Debug, Serialize)]
pub struct RunReply {
    /// The core snapshot (opaque JSON text).
    pub snapshot: String,
    /// Run identifier.
    pub run_id: String,
    /// Kind.
    pub kind: AssessmentKind,
    /// Items answered so far.
    pub cursor: usize,
    /// Number of items.
    pub total: usize,
    /// Finished.
    pub finished: bool,
    /// The current item without its key (`ItemView`).
    pub current: Value,
}

fn run_reply(run: &AssessmentRun) -> Res<RunReply> {
    Ok(RunReply {
        snapshot: serde_json::to_string(run).map_err(|_| WebError::corrupt("run"))?,
        run_id: run.id().as_str().to_owned(),
        kind: run.kind(),
        cursor: run.cursor(),
        total: run.order().len(),
        finished: run.is_finished(),
        current: serde_json::to_value(run.current()).map_err(|_| WebError::corrupt("run"))?,
    })
}

fn restore_run(snapshot: &str) -> Res<AssessmentRun> {
    serde_json::from_str(snapshot).map_err(|_| WebError::corrupt("run snapshot"))
}

/// Starts a run over the tasks of a built-in pack; delayed transfer leaves out items
/// that can be answered by picking (as the native store).
pub fn run_start(r: RunStartRequest) -> Res<RunReply> {
    let pack = builtin(&r.pack_id, r.pack_rev)?;
    let gone = learning::withdrawn(&r.withdrawn)?;
    let mut items = gone.live_items(pack.id(), items_from_pack(pack));
    if r.kind == AssessmentKind::DelayedTransfer {
        items.retain(|i| !i.expected.is_guessable());
    }
    let seed = seed_for(r.seed, r.run_id.as_str());
    let run = AssessmentRun::start(r.run_id, r.kind, items, seed, UtcMillis(r.now))
        .map_err(WebError::assessment)?;
    run_reply(&run)
}

/// The run as the view resumes it (same order, cursor and pending input).
pub fn run_status(r: SnapshotRequest) -> Res<RunReply> {
    run_reply(&restore_run(&r.snapshot)?)
}

/// `run_pending_save`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingRequest {
    /// The run snapshot.
    pub snapshot: String,
    /// Unsent input of the current item.
    pub text: String,
}

/// Saves the partial input of the current item.
pub fn run_pending_save(r: PendingRequest) -> Res<RunReply> {
    let mut run = restore_run(&r.snapshot)?;
    run.save_pending(&r.text).map_err(WebError::assessment)?;
    run_reply(&run)
}

/// `run_answer`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunAnswerRequest {
    /// The run snapshot.
    pub snapshot: String,
    /// The answer to the current item.
    pub answer: Answer,
    /// Reasoning and confidence for this item (stage 04; never graded).
    #[serde(default)]
    pub evidence: Option<atlas_core::evidence::AnswerEvidence>,
    /// The run's pack (as given to `runStart`), the evidence topic of a single-pack run.
    #[serde(default)]
    pub pack_id: Option<String>,
    /// Time, UTC milliseconds (the evidence record's time; default 0).
    #[serde(default)]
    pub now: i64,
}

/// A run after an answer, with the evidence record to store.
#[derive(Debug, Serialize)]
pub struct RunAnswerReply {
    /// The run.
    #[serde(flatten)]
    pub run: RunReply,
    /// The evidence record of the answered item (absent without evidence).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<atlas_core::history::EvidenceRecord>,
}

/// Answers the current item; the cursor moves on.
pub fn run_answer(r: RunAnswerRequest) -> Res<RunAnswerReply> {
    let evidence = learning::checked_evidence(r.evidence)?;
    let mut run = restore_run(&r.snapshot)?;
    let index = run.cursor();
    run.submit(r.answer).map_err(WebError::assessment)?;
    let topic = run
        .sources()
        .get(index)
        .copied()
        .flatten()
        .map(|s| s.pack.as_str().to_owned())
        .or(r.pack_id)
        .unwrap_or_default();
    let evidence = evidence.map(|evidence| atlas_core::history::EvidenceRecord {
        attempt_id: None,
        run_id: Some(run.id().as_str().to_owned()),
        item: u32::try_from(index).ok(),
        topic,
        evidence,
        recorded_utc: r.now,
    });
    Ok(RunAnswerReply {
        run: run_reply(&run)?,
        evidence,
    })
}

/// `run_finish`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinishRequest {
    /// The run snapshot.
    pub snapshot: String,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// A finished run and its result.
#[derive(Debug, Serialize)]
pub struct FinishReply {
    /// The run snapshot after finishing.
    pub snapshot: String,
    /// The core `AssessmentResult`.
    pub result: Value,
}

/// Finishes a run (every item answered); finishing again returns the first result.
pub fn run_finish(r: FinishRequest) -> Res<FinishReply> {
    let mut run = restore_run(&r.snapshot)?;
    let result = if run.is_finished() {
        run.result()
    } else {
        run.finish(UtcMillis(r.now))
    }
    .map_err(WebError::assessment)?;
    Ok(FinishReply {
        snapshot: serde_json::to_string(&run).map_err(|_| WebError::corrupt("run"))?,
        result: serde_json::to_value(result).map_err(|_| WebError::corrupt("result"))?,
    })
}

// ---- plan -----------------------------------------------------------------------------

fn label(field: &'static str, s: &str) -> Res<()> {
    if s.trim().is_empty() {
        return Err(WebError::invalid(field, "must not be empty"));
    }
    if s.chars().count() > MAX_TITLE_CHARS {
        return Err(WebError::invalid(field, "is too long"));
    }
    if s.chars().any(char::is_control) {
        return Err(WebError::invalid(
            field,
            "must not contain control characters",
        ));
    }
    Ok(())
}

fn restore_book(book: Value) -> Res<PlanBook> {
    serde_json::from_value(book).map_err(|_| WebError::corrupt("plan"))
}

/// `plan_propose`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposeRequest {
    /// The stored plan book (`{"revisions": [], "active": null}` when there is none).
    pub book: Value,
    /// The learner's goal.
    pub goal: String,
    /// Study time.
    pub constraints: StudyConstraints,
    /// Plan nodes.
    pub nodes: Vec<PlanNode>,
}

/// A proposal against the active revision (nothing changes).
pub fn plan_propose(r: ProposeRequest) -> Res<Proposal> {
    label("goal", &r.goal)?;
    for n in &r.nodes {
        label("plan node title", &n.title)?;
        if n.requires.len() > MAX_REQUIRES {
            return Err(WebError::invalid("plan node", "has too many prerequisites"));
        }
    }
    restore_book(r.book)?
        .propose(&r.goal, r.constraints, r.nodes)
        .map_err(WebError::plan)
}

/// `plan_propose_placement`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementRequest {
    /// The stored plan book.
    pub book: Value,
    /// Nodes the placement check passed.
    pub passed: Vec<NodeId>,
}

/// A placement proposal: passed nodes move to the end.
pub fn plan_propose_placement(r: PlacementRequest) -> Res<Proposal> {
    restore_book(r.book)?
        .propose_placement(&r.passed)
        .map_err(WebError::plan)
}

/// `plan_apply`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplyRequest {
    /// The stored plan book.
    pub book: Value,
    /// The proposal the learner saw.
    pub proposal: Proposal,
    /// Completed nodes the new revision must keep.
    #[serde(default)]
    pub completed: Vec<NodeId>,
}

/// The plan book after a change, and the revision now active.
#[derive(Debug, Serialize)]
pub struct BookReply {
    /// The new plan book.
    pub book: PlanBook,
    /// The active revision.
    pub rev: PlanRev,
}

/// Applies a proposal if its base is still the active revision.
pub fn plan_apply(r: ApplyRequest) -> Res<BookReply> {
    let mut book = restore_book(r.book)?;
    let completed: BTreeSet<NodeId> = r.completed.into_iter().collect();
    let rev = book.apply(r.proposal, &completed).map_err(WebError::plan)?;
    Ok(BookReply { book, rev })
}

/// `{ book }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BookRequest {
    /// The stored plan book.
    pub book: Value,
}

/// Returns to the parent of the active revision.
pub fn plan_undo(r: BookRequest) -> Res<BookReply> {
    let mut book = restore_book(r.book)?;
    let rev = book.undo().map_err(WebError::plan)?;
    Ok(BookReply { book, rev })
}

/// Validates a stored plan book (as the native store does on load).
pub fn plan_check(r: BookRequest) -> Res<PlanBook> {
    restore_book(r.book)
}

pub mod learning;
pub mod places;

#[cfg(feature = "draft-lesson")]
pub mod draft;

// ---- JavaScript entry points ------------------------------------------------------------

macro_rules! binding {
    ($(#[$doc:meta])* $js:literal, $name:ident, $inner:path) => {
        $(#[$doc])*
        #[wasm_bindgen(js_name = $js)]
        pub fn $name(request: &str) -> String {
            reply(parse(request).and_then($inner))
        }
    };
}

/// A binding whose request carries the learner's history (larger size limit).
macro_rules! history_binding {
    ($(#[$doc:meta])* $js:literal, $name:ident, $inner:path) => {
        $(#[$doc])*
        #[wasm_bindgen(js_name = $js)]
        pub fn $name(request: &str) -> String {
            reply(learning::parse_history(request).and_then($inner))
        }
    };
}

/// Key-free summaries of the built-in packs (`{"ok": PackSummary[]}`).
#[wasm_bindgen(js_name = packCatalog)]
pub fn pack_catalog() -> String {
    reply(catalog())
}

#[wasm_bindgen(js_name = packRetired)]
pub fn pack_retired() -> String {
    reply(retired_catalog())
}

binding!(
    /// `{session_id, pack_id, pack_rev, task_id, mode, seed?}` → `{snapshot, view, task}`.
    "sessionBegin",
    js_session_begin,
    session_begin
);
binding!(
    /// `{snapshot}` → `{snapshot, view, task}` (re-validated against its pack).
    "sessionOpen",
    js_session_open,
    session_open
);
binding!(
    /// `{snapshot}` → `[{receipt, submitted_utc}]`: every attempt's receipt, re-derived.
    "sessionReceipts",
    js_session_receipts,
    session_receipts
);
binding!(
    /// `{snapshot, seq, scene}` → `{snapshot, view, task}`.
    "draftSave",
    js_draft_save,
    draft_save
);
binding!(
    /// `{snapshot, client_event, now}` → `{snapshot, view, task, hint, level, replayed}`.
    "hintRequest",
    js_hint_request,
    hint_request
);
binding!(
    /// `{snapshot}` → `{snapshot, view, task}`.
    "solutionOffer",
    js_solution_offer,
    solution_offer
);
binding!(
    /// `{snapshot}` → `{snapshot, view, task}`.
    "solutionDecline",
    js_solution_decline,
    solution_decline
);
binding!(
    /// `{snapshot, client_event, now}` → `{snapshot, view, task, hint, level, replayed}`.
    "solutionConfirm",
    js_solution_confirm,
    solution_confirm
);
binding!(
    /// `{snapshot, client_event, answer, now, evidence?, recorded_evidence?}` →
    /// `{snapshot, view, task, receipt, replayed, next, attempt_id, evidence?}`.
    "attemptSubmit",
    js_attempt_submit,
    attempt_submit
);
binding!(
    /// `{run_id, kind, pack_id, pack_rev, seed?, now}` → run.
    "runStart",
    js_run_start,
    run_start
);
binding!(
    /// `{snapshot}` → run.
    "runStatus",
    js_run_status,
    run_status
);
binding!(
    /// `{snapshot, text}` → run.
    "runPendingSave",
    js_run_pending_save,
    run_pending_save
);
binding!(
    /// `{snapshot, answer, evidence?, pack_id?, now?}` → run (and `evidence` to store).
    "runAnswer",
    js_run_answer,
    run_answer
);
binding!(
    /// `{snapshot, now}` → `{snapshot, result}`.
    "runFinish",
    js_run_finish,
    run_finish
);
binding!(
    /// `{book, goal, constraints, nodes}` → `Proposal`.
    "planPropose",
    js_plan_propose,
    plan_propose
);
binding!(
    /// `{book, passed}` → `Proposal`.
    "planProposePlacement",
    js_plan_propose_placement,
    plan_propose_placement
);
binding!(
    /// `{book, proposal, completed?}` → `{book, rev}`.
    "planApply",
    js_plan_apply,
    plan_apply
);
binding!(
    /// `{book}` → `{book, rev}`.
    "planUndo",
    js_plan_undo,
    plan_undo
);
binding!(
    /// `{book}` → the validated book.
    "planCheck",
    js_plan_check,
    plan_check
);
binding!(
    /// `{evidence}` → the stored form of reasoning and confidence (`null` when empty).
    "evidenceCheck",
    js_evidence_check,
    learning::evidence_check
);
binding!(
    /// `{snapshot, state?}` → `{skill, state}`: review memory after a lesson submission.
    "sessionReview",
    js_session_review,
    learning::session_review_next
);
binding!(
    /// `{state?, grade, now}` → the next `ReviewState` (FSRS).
    "scheduleNext",
    js_schedule_next,
    learning::schedule_next
);
history_binding!(
    /// `{reviews, sessions, review_answers, packs?, limit?, day_start_utc?, threads?, folders?,
    /// scope?, ahead?, now}` → queue.
    "reviewQueue",
    js_review_queue,
    learning::review_queue
);
history_binding!(
    /// `{reviews, sessions, review_answers, threads, folders, day_start_utc?, now}` →
    /// `SkillRow[]`.
    "skillList",
    js_skill_list,
    places::skill_list
);
history_binding!(
    /// `{withdrawn, packs?}` → `{pack_id, task_id, title, prompt}[]`.
    "withdrawnList",
    js_withdrawn_list,
    learning::withdrawn_list
);
history_binding!(
    /// The request of `skillList` with `goals` → `Goal[]` in the same order.
    "goalView",
    js_goal_view,
    places::goal_view
);
binding!(
    /// `{name, about, subject, steps}` → `null`, or why `goal_save` would refuse it.
    "goalCheck",
    js_goal_check,
    places::goal_check
);
binding!(
    /// `{name, subject, test_date}` → `null`, or why `folder_save` would refuse it.
    "folderCheck",
    js_folder_check,
    places::folder_check
);
binding!(
    /// `{pack_id, pack_rev, pack?, task_id, kind, client_event, answer, evidence?, state?,
    /// recorded?, now}` → `{receipt, replayed, skill, state, record, evidence}`.
    "reviewAnswer",
    js_review_answer,
    learning::review_answer_web
);
history_binding!(
    /// `{pack_id, pack_rev | pack, sessions, review_answers, runs, packs?}` → `KnowledgeMap`.
    "knowledgeMap",
    js_knowledge_map,
    learning::knowledge_map_web
);
history_binding!(
    /// `{evidence, sessions, review_answers, runs, packs?}` → `TopicCalibration[]`.
    "calibration",
    js_calibration,
    learning::calibration_web
);
binding!(
    /// `{book, done?}` → `PlanGraph`.
    "planGraph",
    js_plan_graph,
    learning::plan_graph_web
);
binding!(
    /// `{run_id, kind, packs, per_pack?, seed?, pack_texts?, now}` → run.
    "mixedCheckStart",
    js_mixed_check_start,
    learning::mixed_check_start
);
binding!(
    /// `{}` → the solids lab `PackSummary`.
    "labPack",
    js_lab_pack,
    learning::lab_pack
);
binding!(
    /// `{shape, radius_cm, height_cm, slice_percent}` → `{measurements, table}`.
    "labReading",
    js_lab_reading,
    learning::lab_reading
);

/// Height of the unit-circle point at `angle_deg` degrees (`sin`). Throws on NaN or infinity.
#[wasm_bindgen(js_name = sineHeight)]
pub fn sine_height(angle_deg: f64) -> Result<f64, JsError> {
    atlas_core::scene::unit_circle::sine_height(angle_deg).map_err(|e| JsError::new(&e.to_string()))
}

/// Version of the core compiled into this module, for diagnostics.
#[wasm_bindgen(js_name = coreVersion)]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[cfg(test)]
mod tests;

mod tutor;

// ---- the draft lesson (development builds only) -------------------------------------------

#[cfg(feature = "draft-lesson")]
mod draft_bindings {
    use super::{draft, parse, reply};
    use wasm_bindgen::prelude::*;

    binding!(
        /// The identity of the draft pack.
        "draftPack",
        js_draft_pack,
        draft::summary
    );
    binding!(
        /// The course of the draft lesson.
        "draftCourse",
        js_draft_course,
        draft::course
    );
    binding!(
        /// Starts a session of the draft lesson.
        "draftBegin",
        js_draft_begin,
        draft::begin
    );
    binding!(
        /// Reopens a session of the draft lesson.
        "draftOpen",
        js_draft_open,
        draft::open
    );
    binding!(
        /// Grades a submission.
        "draftSubmit",
        js_draft_submit,
        draft::submit
    );
    binding!(
        /// The next level of help.
        "draftHint",
        js_draft_hint,
        draft::hint
    );
    binding!(
        /// Offers the solution.
        "draftSolutionOffer",
        js_draft_solution_offer,
        draft::solution_offer
    );
    binding!(
        /// Declines the offered solution.
        "draftSolutionDecline",
        js_draft_solution_decline,
        draft::solution_decline
    );
    binding!(
        /// Confirms the offered solution.
        "draftSolutionConfirm",
        js_draft_solution_confirm,
        draft::solution_confirm
    );
    binding!(
        /// Records the test of a prediction.
        "draftObserve",
        js_draft_observe,
        draft::observe
    );
    binding!(
        /// Passes over a task.
        "draftClose",
        js_draft_close,
        draft::close
    );
    binding!(
        /// What may be drawn of the scene.
        "draftBoard",
        js_draft_board,
        draft::board
    );
    binding!(
        /// A fresh instance of a practice family.
        "draftPractice",
        js_draft_practice,
        draft::practice
    );
}
