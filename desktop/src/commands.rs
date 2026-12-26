//! Typed Tauri commands. Each takes at most one `request` object (snake_case fields,
//! unknown fields refused), validates it through `atlas-store` / `atlas-core`, and runs
//! on a blocking worker thread. There is no generic query and no file path parameter:
//! files are chosen only in a native dialog opened by the host (docs/storage.md).

pub use crate::commands_notes::*;
pub use crate::commands_threads::*;
pub use crate::tutor::commands::*;

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;

use atlas_core::answer::Answer;
use atlas_core::assessment::{AssessmentKind, AssessmentResult};
use atlas_core::model::{Mode, NodeId};
use atlas_core::pack::PackSummary;
use atlas_core::plan::{PlanBook, PlanNode, PlanRev, Proposal, StudyConstraints};
use atlas_core::port::ErrorDetail;
use atlas_core::scene::SceneState;
use atlas_core::scene::unit_circle::{self, AngleError};
use atlas_core::session::Help;
use atlas_store::{
    MAX_EXPORT_BYTES, Message, NewMessage, PreferencePatch, Preferences, RestoreMode,
    RestorePreview, RestoreReceipt, RunStatus, SessionOpened, Store, StoreError, StoreStatus,
    SubmitOutcome, ThreadState, ThreadStateSave,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime, State};

use crate::HostState;
use crate::store::{AppStore, Pending, Staged, now};

/// Error payload returned to the UI. `code` is stable; `message` is English text for
/// logs and fallbacks; `retryable` says whether the same call may succeed later;
/// `detail` carries the typed store error (for example `found`/`supported` versions).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandError {
    /// Stable code (docs/storage.md, "Commands").
    pub code: &'static str,
    /// English message without file paths or learner text.
    pub message: String,
    /// The same call may succeed later (busy, disk full, transient write failure).
    pub retryable: bool,
    /// The typed store error, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<serde_json::Value>,
    /// Structured answer detail the view can point at (stage 02, review 01b U3): where an
    /// expression answer could not be read. The same shape as the wire `ErrorEnvelope`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<Box<ErrorDetail>>,
}

impl CommandError {
    pub(crate) fn new(code: &'static str, message: &str, retryable: bool) -> CommandError {
        CommandError {
            code,
            message: message.to_owned(),
            retryable,
            detail: None,
            answer: None,
        }
    }

    /// An argument outside its limits (`invalid`, with the store's detail shape).
    pub(crate) fn invalid(field: &'static str, reason: &'static str) -> CommandError {
        CommandError::from(StoreError::Invalid { field, reason })
    }

    /// A tutor refusal: code `tutor`, the reason code in `detail.reason`.
    pub(crate) fn tutor(reason: &'static str) -> CommandError {
        let mut e = CommandError::new("tutor", "the tutor refused the request", false);
        e.detail = Some(serde_json::json!({ "reason": reason }));
        e
    }

    /// A host defect (worker thread lost). Never expected.
    pub fn internal() -> CommandError {
        CommandError::new("internal", "the host could not finish the call", true)
    }

    pub(crate) fn file(e: &std::io::Error) -> CommandError {
        use std::io::ErrorKind as K;
        match e.kind() {
            K::StorageFull => CommandError::new("storage_full", "the disk is full", true),
            K::PermissionDenied | K::ReadOnlyFilesystem => {
                CommandError::new("read_only", "the chosen location cannot be written", false)
            }
            K::NotFound => CommandError::new("not_found", "the chosen file is gone", false),
            _ => CommandError::new("file_failed", "the file could not be read or written", true),
        }
    }
}

impl From<StoreError> for CommandError {
    fn from(e: StoreError) -> Self {
        let answer = match &e {
            StoreError::Session { cause } => ErrorDetail::from_session(cause).map(Box::new),
            StoreError::Assessment { cause } => ErrorDetail::from_assessment(cause).map(Box::new),
            _ => None,
        };
        CommandError {
            code: e.code(),
            message: e.to_string(),
            retryable: e.retryable(),
            detail: serde_json::to_value(&e).ok(),
            answer,
        }
    }
}

impl From<AngleError> for CommandError {
    fn from(e: AngleError) -> Self {
        let code = match e {
            AngleError::NotFinite => "angle_not_finite",
        };
        CommandError::new(code, &e.to_string(), false)
    }
}

/// Computes the unit-circle height for an angle in degrees.
pub fn compute_sine_height(angle_deg: f64) -> Result<f64, CommandError> {
    Ok(unit_circle::sine_height(angle_deg)?)
}

/// IPC entry point. JS: `invoke<number>('sine_height', { angleDeg })`.
#[tauri::command]
pub fn sine_height(
    state: tauri::State<'_, HostState>,
    angle_deg: f64,
) -> Result<f64, CommandError> {
    let result = compute_sine_height(angle_deg);
    match &result {
        Ok(v) => {
            state.served.store(true, Ordering::SeqCst);
            eprintln!("atlas-desktop: command sine_height angle_deg={angle_deg} result={v}");
        }
        Err(e) => eprintln!(
            "atlas-desktop: command sine_height angle_deg={angle_deg} error={}",
            e.code
        ),
    }
    result
}

/// Logs a command's outcome: name and error code only, never learner text.
pub(crate) fn logged<T>(name: &'static str, r: Result<T, CommandError>) -> Result<T, CommandError> {
    match &r {
        Ok(_) => {
            eprintln!("atlas-desktop: command {name} ok");
            crate::log::event("command", &[("name", name.into())]);
        }
        Err(e) => {
            eprintln!("atlas-desktop: command {name} error={}", e.code);
            crate::log::event(
                "command",
                &[("name", name.into()), ("error", e.code.into())],
            );
        }
    }
    r
}

// ---- requests ------------------------------------------------------------------------

/// `{ thread_id, session_id, pack_id, pack_rev, task_id, mode, seed }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionBeginRequest {
    /// Thread the session belongs to.
    pub thread_id: String,
    /// Session identifier chosen by the UI (idempotent: the same request returns the same session).
    pub session_id: String,
    /// Pack identifier.
    pub pack_id: String,
    /// Pack revision.
    pub pack_rev: u32,
    /// Task identifier inside the pack.
    pub task_id: String,
    /// `guided` or `solo`.
    pub mode: Mode,
    /// Seed for generated values; when absent the host derives one from `session_id`.
    #[serde(default)]
    pub seed: Option<u64>,
}

/// `{ session_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionRef {
    /// Session identifier.
    pub session_id: String,
}

/// `{ session_id, seq, scene }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftSaveRequest {
    /// Session identifier.
    pub session_id: String,
    /// Increasing sequence number; an older one is refused as stale.
    pub seq: u64,
    /// Scene state (core-validated).
    pub scene: SceneState,
}

/// `{ session_id, client_event }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HintRequest {
    /// Session identifier.
    pub session_id: String,
    /// Client event, generated once per request.
    pub client_event: String,
}

/// `{ session_id, client_event, answer }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptSubmitRequest {
    /// Session identifier.
    pub session_id: String,
    /// Client event identifier: a retried delivery with the same value replays the receipt.
    pub client_event: String,
    /// The answer (core-validated).
    pub answer: Answer,
}

/// `{ run_id, thread_id, kind, pack_id, pack_rev, seed }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunStartRequest {
    /// Run identifier chosen by the UI (idempotent).
    pub run_id: String,
    /// Thread the run belongs to, if any.
    #[serde(default)]
    pub thread_id: Option<String>,
    /// Assessment kind.
    pub kind: AssessmentKind,
    /// Pack identifier.
    pub pack_id: String,
    /// Pack revision.
    pub pack_rev: u32,
    /// Seed; when absent the host derives one from `run_id`.
    #[serde(default)]
    pub seed: Option<u64>,
}

/// `{ run_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunRef {
    /// Run identifier.
    pub run_id: String,
}

/// `{ run_id, text }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunPendingRequest {
    /// Run identifier.
    pub run_id: String,
    /// The unsent answer text for the current item.
    pub text: String,
}

/// `{ run_id, answer }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunAnswerRequest {
    /// Run identifier.
    pub run_id: String,
    /// The answer to the current item.
    pub answer: Answer,
}

/// `{ goal, constraints, nodes }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanProposeRequest {
    /// The learner's goal.
    pub goal: String,
    /// Study time constraints.
    pub constraints: StudyConstraints,
    /// Plan nodes.
    pub nodes: Vec<PlanNode>,
}

/// `{ passed }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanPlacementRequest {
    /// Nodes the placement check passed.
    pub passed: Vec<NodeId>,
}

/// `{ completed }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanApplyRequest {
    /// Completed nodes the new revision must keep.
    #[serde(default)]
    pub completed: Vec<NodeId>,
}

/// `{ token, mode }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupRestoreRequest {
    /// Token from the preview the learner saw.
    pub token: String,
    /// `keep`, `merge` or `replace`.
    pub mode: RestoreMode,
}

/// A file written through the native save dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavedFile {
    /// File name only (never the folder).
    pub file_name: String,
    /// Bytes written.
    pub bytes: u64,
}

/// The seed of a session or run: the one given, or one derived from its identifier, so a
/// retried request without a seed is the same request (idempotent) and not a conflict.
pub fn seed_for(seed: Option<u64>, id: &str) -> u64 {
    seed.unwrap_or_else(|| {
        let hex = atlas_core::digest::sha256_hex(format!("atlas-seed\n{id}").as_bytes());
        u64::from_str_radix(&hex[..16], 16).unwrap_or(0)
    })
}

// ---- packs ----------------------------------------------------------------------------

/// Key-free summaries of the built-in packs, in topic order (stage 02). Read-only: the
/// packs are compiled into the host, nothing is read from the page or the store.
pub fn builtin_summaries() -> Result<Vec<PackSummary>, CommandError> {
    Ok(crate::store::builtin_packs()?
        .iter()
        .map(|p| p.summary())
        .collect())
}

/// IPC entry point. JS: `invoke('pack_list')`.
#[tauri::command]
pub async fn pack_list() -> Result<Vec<PackSummary>, CommandError> {
    logged("pack_list", builtin_summaries())
}

// ---- threads, notes, preferences -----------------------------------------------------

/// The store's schema version, data revision and counts. Fails with the reason the store
/// could not open (for example `unsupported_version` with `detail.found`).
#[tauri::command]
pub async fn store_status(store: State<'_, AppStore>) -> Result<StoreStatus, CommandError> {
    logged("store_status", store.run(|s| s.status()).await)
}

/// Saves the thread's working state (private note, draft, scene, view). `seq` must grow.
#[tauri::command]
pub async fn thread_state_save<R: Runtime>(
    app: AppHandle<R>,
    store: State<'_, AppStore>,
    request: ThreadStateSave,
) -> Result<ThreadState, CommandError> {
    let r = store
        .run(move |s| s.thread_state_save(&request, now()))
        .await;
    if r.is_ok() {
        crate::smoke_store_saved(&app);
    }
    logged("thread_state_save", r)
}

/// Appends a message (idempotent for the same id and content).
#[tauri::command]
pub async fn message_append(
    store: State<'_, AppStore>,
    request: NewMessage,
) -> Result<Message, CommandError> {
    let r = store.run(move |s| s.message_append(&request, now())).await;
    logged("message_append", r)
}

/// Effective preferences (defaults for anything never set).
#[tauri::command]
pub async fn preferences_get(store: State<'_, AppStore>) -> Result<Preferences, CommandError> {
    logged("preferences_get", store.run(|s| s.preferences()).await)
}

/// Sets the given preferences; absent fields keep their value.
#[tauri::command]
pub async fn preferences_update(
    store: State<'_, AppStore>,
    request: PreferencePatch,
) -> Result<Preferences, CommandError> {
    let r = store
        .run(move |s| s.preferences_update(&request, now()))
        .await;
    logged("preferences_update", r)
}

// ---- screens' working state (stage MVP) ----------------------------------------------

/// `{ key, value }`: `value` null removes the key.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiStatePut {
    /// Key (`atlas.` and lowercase letters, digits, `.`, `-`, `_`).
    pub key: String,
    /// The text to keep, or null to remove it.
    pub value: Option<String>,
}

/// Every key of the screens' working state with its value (the Studio reads it at start).
#[tauri::command]
pub async fn ui_state_load(
    store: State<'_, AppStore>,
) -> Result<std::collections::BTreeMap<String, String>, CommandError> {
    logged("ui_state_load", store.run(|s| s.ui_state_all()).await)
}

/// Writes or removes one key of the screens' working state.
#[tauri::command]
pub async fn ui_state_put(
    store: State<'_, AppStore>,
    request: UiStatePut,
) -> Result<(), CommandError> {
    let r = store
        .run(move |s| s.ui_state_put(&request.key, request.value.as_deref(), now()))
        .await;
    logged("ui_state_put", r)
}

// ---- sessions and assessment runs ----------------------------------------------------

/// Starts (or returns the same) session on a pack task.
#[tauri::command]
pub async fn session_begin(
    store: State<'_, AppStore>,
    request: SessionBeginRequest,
) -> Result<SessionOpened, CommandError> {
    let r = store
        .run(move |s| {
            s.session_begin(
                &request.thread_id,
                &request.session_id,
                (&request.pack_id, request.pack_rev),
                &request.task_id,
                request.mode,
                seed_for(request.seed, &request.session_id),
                now(),
            )
        })
        .await;
    logged("session_begin", r)
}

/// Loads a session, re-validated against its pack.
#[tauri::command]
pub async fn session_open(
    store: State<'_, AppStore>,
    request: SessionRef,
) -> Result<SessionOpened, CommandError> {
    let r = store
        .run(move |s| s.session_open(&request.session_id))
        .await;
    logged("session_open", r)
}

/// Saves the session's scene draft; returns the stored sequence number.
#[tauri::command]
pub async fn draft_save(
    store: State<'_, AppStore>,
    request: DraftSaveRequest,
) -> Result<u64, CommandError> {
    let r = store
        .run(move |s| s.draft_save(&request.session_id, request.seq, request.scene, now()))
        .await;
    logged("draft_save", r)
}

/// Records and returns a hint.
#[tauri::command]
pub async fn hint_request(
    store: State<'_, AppStore>,
    request: HintRequest,
) -> Result<Help, CommandError> {
    let r = store
        .run(move |s| s.hint_request(&request.session_id, &request.client_event, now()))
        .await;
    logged("hint_request", r)
}

/// The learner asked to see the solution: the session waits for the confirmation.
#[tauri::command]
pub async fn solution_offer(
    store: State<'_, AppStore>,
    request: SessionRef,
) -> Result<SessionOpened, CommandError> {
    let r = store
        .run(move |s| {
            s.solution_offer(&request.session_id, now())?;
            s.session_open(&request.session_id)
        })
        .await;
    logged("solution_offer", r)
}

/// The learner declined the offered solution.
#[tauri::command]
pub async fn solution_decline(
    store: State<'_, AppStore>,
    request: SessionRef,
) -> Result<SessionOpened, CommandError> {
    let r = store
        .run(move |s| {
            s.solution_decline(&request.session_id, now())?;
            s.session_open(&request.session_id)
        })
        .await;
    logged("solution_decline", r)
}

/// Records the confirmation of an offered solution and returns it.
#[tauri::command]
pub async fn solution_confirm(
    store: State<'_, AppStore>,
    request: HintRequest,
) -> Result<Help, CommandError> {
    let r = store
        .run(move |s| s.solution_confirm(&request.session_id, &request.client_event, now()))
        .await;
    logged("solution_confirm", r)
}

/// Submits an answer. A repeated `client_event` replays the stored receipt (`replayed`).
#[tauri::command]
pub async fn attempt_submit(
    store: State<'_, AppStore>,
    request: AttemptSubmitRequest,
) -> Result<SubmitOutcome, CommandError> {
    let r = store
        .run(move |s| {
            s.attempt_submit(
                &request.session_id,
                &request.client_event,
                request.answer,
                now(),
            )
        })
        .await;
    logged("attempt_submit", r)
}

/// Starts (or returns the same) assessment run.
#[tauri::command]
pub async fn run_start(
    store: State<'_, AppStore>,
    request: RunStartRequest,
) -> Result<RunStatus, CommandError> {
    let r = store
        .run(move |s| {
            s.run_start(
                &request.run_id,
                request.thread_id.as_deref(),
                request.kind,
                (&request.pack_id, request.pack_rev),
                seed_for(request.seed, &request.run_id),
                now(),
            )
        })
        .await;
    logged("run_start", r)
}

/// A run's progress and current item.
#[tauri::command]
pub async fn run_status(
    store: State<'_, AppStore>,
    request: RunRef,
) -> Result<RunStatus, CommandError> {
    let r = store.run(move |s| s.run_status(&request.run_id)).await;
    logged("run_status", r)
}

/// Unfinished runs (interrupted exams to resume).
#[tauri::command]
pub async fn runs_open(store: State<'_, AppStore>) -> Result<Vec<RunStatus>, CommandError> {
    logged("runs_open", store.run(|s| s.runs_open()).await)
}

/// Saves the unsent answer of the current item.
#[tauri::command]
pub async fn run_pending_save(
    store: State<'_, AppStore>,
    request: RunPendingRequest,
) -> Result<RunStatus, CommandError> {
    let r = store
        .run(move |s| s.run_pending_save(&request.run_id, &request.text, now()))
        .await;
    logged("run_pending_save", r)
}

/// Answers the current item.
#[tauri::command]
pub async fn run_answer(
    store: State<'_, AppStore>,
    request: RunAnswerRequest,
) -> Result<RunStatus, CommandError> {
    let r = store
        .run(move |s| s.run_answer(&request.run_id, request.answer, now()))
        .await;
    logged("run_answer", r)
}

/// Finishes a run (idempotent) and returns the result.
#[tauri::command]
pub async fn run_finish(
    store: State<'_, AppStore>,
    request: RunRef,
) -> Result<AssessmentResult, CommandError> {
    let r = store
        .run(move |s| s.run_finish(&request.run_id, now()))
        .await;
    logged("run_finish", r)
}

// ---- plan ----------------------------------------------------------------------------

/// The plan book (all revisions and the active one).
#[tauri::command]
pub async fn plan_get(store: State<'_, AppStore>) -> Result<PlanBook, CommandError> {
    logged("plan_get", store.run(|s| s.plan_book()).await)
}

fn hold(p: &mut Pending, proposal: Proposal) -> Proposal {
    p.proposal = Some(proposal.clone());
    proposal
}

/// Proposes a revision; the host keeps it for `plan_apply`.
#[tauri::command]
pub async fn plan_propose(
    store: State<'_, AppStore>,
    request: PlanProposeRequest,
) -> Result<Proposal, CommandError> {
    let r = store
        .run_host(move |s, p| {
            let proposal = s.plan_propose(&request.goal, request.constraints, request.nodes)?;
            Ok(hold(p, proposal))
        })
        .await;
    logged("plan_propose", r)
}

/// Proposes a revision from a placement result; the host keeps it for `plan_apply`.
#[tauri::command]
pub async fn plan_propose_placement(
    store: State<'_, AppStore>,
    request: PlanPlacementRequest,
) -> Result<Proposal, CommandError> {
    let r = store
        .run_host(move |s, p| {
            let proposal = s.plan_propose_placement(&request.passed)?;
            Ok(hold(p, proposal))
        })
        .await;
    logged("plan_propose_placement", r)
}

/// Applies the proposal last shown. `not_found` when there is none.
pub fn apply_held(
    s: &mut Store,
    p: &mut Pending,
    completed: Vec<NodeId>,
) -> Result<PlanRev, CommandError> {
    let proposal = p.proposal.take().ok_or(StoreError::NotFound {
        what: "plan proposal",
    })?;
    let completed: BTreeSet<NodeId> = completed.into_iter().collect();
    match s.plan_apply(proposal.clone(), &completed, now()) {
        Ok(rev) => Ok(rev),
        Err(e) => {
            // Keep it for a retry after a transient failure.
            if e.retryable() {
                p.proposal = Some(proposal);
            }
            Err(e.into())
        }
    }
}

/// Applies the proposal the host holds from the last `plan_propose*` call.
#[tauri::command]
pub async fn plan_apply(
    store: State<'_, AppStore>,
    request: PlanApplyRequest,
) -> Result<PlanRev, CommandError> {
    let r = store
        .run_host(move |s, p| apply_held(s, p, request.completed))
        .await;
    logged("plan_apply", r)
}

/// Reactivates the previous revision.
#[tauri::command]
pub async fn plan_undo(store: State<'_, AppStore>) -> Result<PlanRev, CommandError> {
    logged("plan_undo", store.run(|s| s.plan_undo(now())).await)
}

// ---- files: export, Markdown, backup preview and restore -----------------------------

/// Writes `bytes` to `path` through a temporary file in the same folder, so a crash or a
/// full disk never leaves a half-written file under the chosen name. The temporary file
/// has an unpredictable name and is created exclusively (`create_new`: an existing entry
/// or a planted symlink is never followed or truncated) with mode 0600, which the
/// renamed file keeps: backups and exports hold private notes.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> Result<SavedFile, CommandError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| CommandError::new("invalid", "the chosen file name is not usable", false))?
        .to_owned();
    let dir = path.parent().unwrap_or(Path::new("."));
    let (tmp, mut f) = create_temp(dir, &name).map_err(|e| CommandError::file(&e))?;
    let result = (|| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        // Make the rename itself durable; a folder that cannot be opened is not an error.
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok::<(), std::io::Error>(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(CommandError::file(&e));
    }
    Ok(SavedFile {
        file_name: name,
        bytes: bytes.len() as u64,
    })
}

/// A new temporary file next to the target, never an existing path.
fn create_temp(dir: &Path, name: &str) -> std::io::Result<(std::path::PathBuf, std::fs::File)> {
    use std::hash::{BuildHasher, Hasher};
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut last = None;
    for _ in 0..16 {
        // RandomState carries per-process random keys; mixing in time and a counter makes
        // every candidate distinct.
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(SEQ.fetch_add(1, Ordering::Relaxed));
        h.write_u32(std::process::id());
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        let tmp = dir.join(format!(".{name}.atlas-{:016x}.part", h.finish()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        match options.open(&tmp) {
            Ok(f) => return Ok((tmp, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::from(std::io::ErrorKind::AlreadyExists)))
}

/// Reads a chosen backup with the size limit applied before reading it whole.
pub fn read_backup(path: &Path) -> Result<String, CommandError> {
    let too_big = || {
        CommandError::from(StoreError::NotBackup {
            detail: "the file is larger than any backup can be",
        })
    };
    let f = std::fs::File::open(path).map_err(|e| CommandError::file(&e))?;
    let len = f.metadata().map_err(|e| CommandError::file(&e))?.len();
    if len > MAX_EXPORT_BYTES as u64 {
        return Err(too_big());
    }
    let mut buf = Vec::new();
    f.take(MAX_EXPORT_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|e| CommandError::file(&e))?;
    if buf.len() > MAX_EXPORT_BYTES {
        return Err(too_big());
    }
    String::from_utf8(buf).map_err(|_| {
        CommandError::from(StoreError::NotBackup {
            detail: "the file is not UTF-8 text",
        })
    })
}

/// Validates a chosen backup: the file of an export, or a copy of the database that the app
/// left in `backups/`.
pub fn stage_file(path: &Path) -> Result<atlas_store::StagedRestore, CommandError> {
    if !atlas_store::is_database(path).map_err(|e| CommandError::file(&e))? {
        return Ok(Store::stage_restore(&read_backup(path)?, now())?);
    }
    let copied = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .map_or_else(now, atlas_core::model::UtcMillis);
    Ok(Store::stage_copy(path, copied, now())?)
}

/// Previews a validated backup against the store and stages it (replacing any earlier
/// staged backup). Validation (`Store::stage_restore`) runs before, outside the store lock.
pub fn stage_backup(
    s: &mut Store,
    p: &mut Pending,
    restore: atlas_store::StagedRestore,
) -> Result<RestorePreview, CommandError> {
    p.staged = None;
    let preview = s.restore_preview(&restore)?;
    p.staged = Some(Staged {
        restore,
        token: preview.token.clone(),
    });
    Ok(preview)
}

/// Applies the learner's choice to the staged backup. The staged backup is dropped
/// after a successful restore or a keep; it stays for another choice after a refusal.
pub fn restore_staged(
    s: &mut Store,
    p: &mut Pending,
    token: &str,
    mode: RestoreMode,
) -> Result<RestoreReceipt, CommandError> {
    let staged = p.staged.as_ref().ok_or(StoreError::NotFound {
        what: "staged backup",
    })?;
    if staged.token != token {
        return Err(StoreError::Conflict {
            detail: "the token is not the one of the preview shown; preview again",
        }
        .into());
    }
    let receipt = s.restore(&staged.restore, mode, token, now())?;
    p.staged = None;
    Ok(receipt)
}

/// `YYYY-MM-DD` of a UTC millisecond instant (file name suggestions only).
pub(crate) fn utc_date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Asks for a file to save in the native dialog; `None` when the learner cancels.
pub(crate) fn save_dialog(
    app: &AppHandle,
    file_name: String,
    filter: (&str, &[&str]),
) -> Result<Option<std::path::PathBuf>, CommandError> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .add_filter(filter.0, filter.1)
        .set_file_name(file_name)
        .blocking_save_file();
    match picked {
        None => Ok(None),
        Some(fp) => fp
            .into_path()
            .map(Some)
            .map_err(|_| CommandError::new("invalid", "the chosen location is not a file", false)),
    }
}

/// The backup text, read on a second connection: a large history takes seconds, and the
/// learner's store must not wait for it. A store without a file is exported under its lock.
fn export_text(store: &AppStore) -> Result<String, CommandError> {
    match store.with(|s| s.export_source())? {
        Some(mut source) => Ok(source.export_json(now())?),
        None => store.with(|s| s.export_json(now())),
    }
}

/// Exports the whole store as a versioned JSON backup to a file the learner picks in
/// the native save dialog. `null` when cancelled.
#[tauri::command]
pub async fn backup_export(
    app: AppHandle,
    store: State<'_, AppStore>,
) -> Result<Option<SavedFile>, CommandError> {
    let store = store.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let text = export_text(&store)?;
        let name = format!("crastum-backup-{}.json", utc_date(now().0));
        match save_dialog(&app, name, ("Crastum backup", &["json"]))? {
            None => Ok(None),
            Some(path) => write_atomically(&path, text.as_bytes()).map(Some),
        }
    })
    .await
    .map_err(|_| CommandError::internal())
    .and_then(|r| r);
    logged("backup_export", r)
}

/// Exports one thread as Markdown to a file the learner picks. `null` when cancelled.
#[tauri::command]
pub async fn thread_export_markdown(
    app: AppHandle,
    store: State<'_, AppStore>,
    request: ThreadRef,
) -> Result<Option<SavedFile>, CommandError> {
    let store = store.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let (md, name) = store.with(|s| {
            Ok((
                s.thread_markdown(&request.thread_id, now())?,
                s.thread_markdown_name(&request.thread_id)?,
            ))
        })?;
        match save_dialog(&app, name, ("Markdown", &["md"]))? {
            None => Ok(None),
            Some(path) => write_atomically(&path, md.as_bytes()).map(Some),
        }
    })
    .await
    .map_err(|_| CommandError::internal())
    .and_then(|r| r);
    logged("thread_export_markdown", r)
}

/// Lets the learner pick a backup in the native open dialog, validates it and returns
/// the preview (counts, what a merge adds, conflicts, new packs). `null` when cancelled.
#[tauri::command]
pub async fn backup_preview(
    app: AppHandle,
    store: State<'_, AppStore>,
) -> Result<Option<RestorePreview>, CommandError> {
    let store = store.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let picked = app
            .dialog()
            .file()
            .add_filter("Crastum backup", &["json", "sqlite3"])
            .blocking_pick_file();
        let Some(fp) = picked else {
            return Ok(None);
        };
        let path = fp
            .into_path()
            .map_err(|_| CommandError::new("invalid", "the chosen item is not a file", false))?;
        // Parsing and re-validating the backup does not need the store: other commands
        // (autosave) keep running meanwhile.
        let restore = stage_file(&path)?;
        store
            .with_host(|s, p| stage_backup(s, p, restore))
            .map(Some)
    })
    .await
    .map_err(|_| CommandError::internal())
    .and_then(|r| r);
    logged("backup_preview", r)
}

/// Applies keep / merge / replace to the staged backup, with the preview's token.
#[tauri::command]
pub async fn backup_restore(
    store: State<'_, AppStore>,
    sync: State<'_, crate::sync::SyncState>,
    request: BackupRestoreRequest,
) -> Result<RestoreReceipt, CommandError> {
    let r = store
        .run_host(move |s, p| restore_staged(s, p, &request.token, request.mode))
        .await;
    if r.is_ok() {
        // A replace restore pauses the sync.
        let sync = sync.inner().clone();
        let _ = tauri::async_runtime::spawn_blocking(move || sync.changed()).await;
    }
    logged("backup_restore", r)
}

/// Drops the staged backup (the dialog was closed).
#[tauri::command]
pub async fn backup_discard(store: State<'_, AppStore>) -> Result<(), CommandError> {
    let r = store
        .run_host(|_, p| {
            p.staged = None;
            Ok(())
        })
        .await;
    logged("backup_discard", r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Slot, builtin_packs};
    use atlas_store::NewThread;
    use serde_json::json;

    #[test]
    fn computes_through_core() {
        assert_eq!(compute_sine_height(90.0), Ok(1.0));
        assert_eq!(compute_sine_height(-90.0), Ok(-1.0));
    }

    #[test]
    fn reports_stable_error_code() {
        let err = compute_sine_height(f64::NAN).unwrap_err();
        assert_eq!(err.code, "angle_not_finite");
    }

    fn app_store() -> AppStore {
        let mut s = Store::open_in_memory(now()).unwrap();
        s.register_builtin_packs(builtin_packs().unwrap(), now())
            .unwrap();
        AppStore::new(Slot::Ready(Box::new(s)))
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/tmp"))
            .join(format!("desktop-{name}-{}-{}", std::process::id(), now().0));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn store_errors_map_to_stable_codes_with_typed_detail() {
        let e = CommandError::from(StoreError::NewerSchema {
            found: 9,
            supported: 3,
        });
        assert_eq!(e.code, "unsupported_version");
        assert!(!e.retryable);
        assert_eq!(e.detail.as_ref().unwrap()["found"], 9);
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["code"], "unsupported_version");
        assert_eq!(v["detail"]["error"], "newer_schema");
        let busy = CommandError::from(StoreError::Busy);
        assert!(busy.retryable);
        assert_eq!(busy.code, "busy");
    }

    #[test]
    fn pack_list_returns_key_free_summaries_of_the_built_in_packs() {
        let list = builtin_summaries().unwrap();
        let ids: Vec<&str> = list.iter().map(|p| p.id.as_str()).collect();
        // The seven topics first, then the lessons (packs/builtin.rs).
        assert_eq!(ids.len(), crate::store::BUILTIN_PACKS.len());
        assert_eq!(
            ids[..7],
            [
                "atlas.sine",
                "atlas.parabola",
                "atlas.slope",
                "atlas.harmonic",
                "atlas.ohm",
                "atlas.binary-search",
                "atlas.powers-of-two"
            ]
        );
        let text = serde_json::to_string(&list).unwrap();
        // No answer key, catalogued wrong answer or hint leaves the host.
        for word in [
            "\"goal\"",
            "\"correct\"",
            "\"misconceptions\"",
            "\"hint\"",
            "\"answers\"",
        ] {
            assert!(!text.contains(word), "{word} in pack_list");
        }
        assert!(
            list.iter()
                .all(|p| p.tasks.len() >= 4 && p.digest.len() == 64)
        );
    }

    #[test]
    fn an_unreadable_expression_answer_carries_the_structured_detail() {
        let store = app_store();
        store
            .with(|s| {
                s.thread_create(
                    &NewThread {
                        id: "t-u3".into(),
                        subject: "math".into(),
                        title: "U3".into(),
                        kind: atlas_store::ThreadKind::Lesson,
                        topic: Some("parabola".into()),
                    },
                    now(),
                )
            })
            .unwrap();
        store
            .with(|s| {
                s.session_begin(
                    "t-u3",
                    "s-u3",
                    ("atlas.parabola", 2),
                    "write-shifted",
                    Mode::Guided,
                    1,
                    now(),
                )
            })
            .unwrap();
        let answer: Answer =
            serde_json::from_value(json!({"kind": "expression", "text": "(x - 2)^2 -"})).unwrap();
        let err = store
            .with(|s| s.attempt_submit("s-u3", "e-u3", answer, now()))
            .unwrap_err();
        assert_eq!(err.code, "session");
        let v = serde_json::to_value(&err).unwrap();
        assert_eq!(v["answer"]["kind"], "expression");
        assert_eq!(v["answer"]["code"], "expr_syntax");
        assert_eq!(v["answer"]["at"], 11);
        // Other errors carry no answer detail.
        let busy = serde_json::to_value(CommandError::from(StoreError::Busy)).unwrap();
        assert!(busy.get("answer").is_none());
    }

    #[test]
    fn an_unavailable_store_fails_every_command_with_its_reason() {
        let store = AppStore::new(Slot::Unavailable(StoreError::NewerSchema {
            found: 4,
            supported: 3,
        }));
        let err = store.with(|s| s.status()).unwrap_err();
        assert_eq!(err.code, "unsupported_version");
        assert_eq!(store.unavailable().unwrap().code(), "unsupported_version");
        let err = tauri::async_runtime::block_on(store.run(|s| s.thread_list(false))).unwrap_err();
        assert_eq!(err.code, "unsupported_version");
    }

    #[test]
    fn requests_refuse_unknown_fields_and_paths() {
        assert!(serde_json::from_value::<ThreadRef>(json!({"thread_id": "t"})).is_ok());
        assert!(
            serde_json::from_value::<ThreadRef>(json!({"thread_id": "t", "path": "/etc"})).is_err()
        );
        assert!(
            serde_json::from_value::<BackupRestoreRequest>(
                json!({"token": "x", "mode": "merge", "file": "/tmp/a.json"})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<BackupRestoreRequest>(json!({"token": "x", "mode": "all"}))
                .is_err()
        );
        let r: SessionBeginRequest = serde_json::from_value(json!({
            "thread_id": "t", "session_id": "s", "pack_id": "atlas.sine", "pack_rev": 1,
            "task_id": "sine-30", "mode": "guided"
        }))
        .unwrap();
        assert_eq!(r.seed, None);
    }

    #[test]
    fn commands_run_on_a_worker_and_persist_through_the_store() {
        let store = app_store();
        let thread: NewThread = serde_json::from_value(json!({
            "id": "t-sine", "subject": "math", "title": "Sine as height",
            "kind": "lesson", "topic": "sine"
        }))
        .unwrap();
        tauri::async_runtime::block_on(store.run(move |s| s.thread_create(&thread, now())))
            .unwrap();
        let save: ThreadStateSave = serde_json::from_value(json!({
            "thread_id": "t-sine", "seq": 1, "note": "n", "draft": "d",
            "scene": {"param": 58}, "view": {"route": "lesson"}
        }))
        .unwrap();
        tauri::async_runtime::block_on(store.run(move |s| s.thread_state_save(&save, now())))
            .unwrap();
        let state = store.with(|s| s.thread_state("t-sine")).unwrap().unwrap();
        assert_eq!(state.scene["param"], 58);
    }

    #[test]
    fn plan_apply_uses_the_proposal_the_host_holds() {
        let store = app_store();
        let err = store
            .with_host(|s, p| apply_held(s, p, Vec::new()))
            .unwrap_err();
        assert_eq!(err.code, "not_found");
    }

    #[test]
    fn backup_round_trip_through_files_preview_and_token() {
        let a = app_store();
        a.with(|s| {
            s.thread_create(
                &NewThread {
                    id: "t-1".into(),
                    subject: "math".into(),
                    title: "One".into(),
                    kind: atlas_store::ThreadKind::Own,
                    topic: None,
                },
                now(),
            )
        })
        .unwrap();
        let dir = tmp("backup");
        let file = dir.join("atlas-backup.json");
        let text = a.with(|s| s.export_json(now())).unwrap();
        let saved = write_atomically(&file, text.as_bytes()).unwrap();
        assert_eq!(saved.file_name, "atlas-backup.json");
        assert_eq!(saved.bytes, text.len() as u64);
        // No temporary file is left next to it.
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["atlas-backup.json".to_owned()]);

        let b = app_store();
        let staged = stage_file(&file).unwrap();
        let preview = b.with_host(|s, p| stage_backup(s, p, staged)).unwrap();
        assert_eq!(preview.incoming.threads, 1);
        let err = b
            .with_host(|s, p| restore_staged(s, p, "not-the-token", RestoreMode::Merge))
            .unwrap_err();
        assert_eq!(err.code, "conflict");
        let receipt = b
            .with_host(|s, p| restore_staged(s, p, &preview.token, RestoreMode::Merge))
            .unwrap();
        assert!(receipt.changed);
        assert_eq!(receipt.inventory.threads, 1);
        // The staged backup is gone after the restore.
        let err = b
            .with_host(|s, p| restore_staged(s, p, &preview.token, RestoreMode::Merge))
            .unwrap_err();
        assert_eq!(err.code, "not_found");
    }

    #[test]
    fn a_daily_copy_is_a_file_that_import_takes() {
        let dir = tmp("copy");
        let mut s = crate::store::open_store(&dir, now()).unwrap();
        let text = "a thought of today";
        s.note_save(
            &atlas_store::Note {
                id: "n-1".into(),
                topic: None,
                thread_id: None,
                body: text.into(),
                updated_utc: 0,
            },
            now(),
        )
        .unwrap();
        let name = atlas_store::daily_copy(&dir, now()).unwrap().unwrap();
        let file = dir.join(atlas_store::BACKUP_DIR).join(name);
        let store = app_store();
        let staged = stage_file(&file).unwrap();
        let p = store.with_host(|s, p| stage_backup(s, p, staged)).unwrap();
        assert!((now().0 - p.exported_utc).abs() < 60_000);
        store
            .with_host(|s, p2| restore_staged(s, p2, &p.token, RestoreMode::Merge))
            .unwrap();
        let notes = store.with(|s| s.notes()).unwrap();
        assert_eq!(notes[0].body, text);
        std::fs::write(&file, b"SQLite format 3\0").unwrap();
        assert_eq!(stage_file(&file).unwrap_err().code, "not_backup");
    }

    #[test]
    fn oversized_or_binary_files_are_not_backups() {
        let dir = tmp("big");
        let big = dir.join("big.json");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(MAX_EXPORT_BYTES as u64 + 1).unwrap();
        assert_eq!(read_backup(&big).unwrap_err().code, "not_backup");
        let bin = dir.join("bin.json");
        std::fs::write(&bin, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read_backup(&bin).unwrap_err().code, "not_backup");
        assert_eq!(
            read_backup(&dir.join("missing.json")).unwrap_err().code,
            "not_found"
        );
    }

    #[test]
    fn the_store_takes_a_write_in_the_middle_of_an_export() {
        let dir = tmp("source");
        let mut file = Store::open(&dir, now()).unwrap();
        file.register_builtin_packs(builtin_packs().unwrap(), now())
            .unwrap();
        let thread = |id: &str| NewThread {
            id: id.into(),
            subject: "math".into(),
            title: id.into(),
            kind: atlas_store::ThreadKind::Own,
            topic: None,
        };
        file.thread_create(&thread("t-before"), now()).unwrap();
        let store = AppStore::new(Slot::Ready(Box::new(file)));
        let (other, during) = (store.clone(), thread("t-during"));
        let (done, wrote) = std::sync::mpsc::channel();
        store
            .with(|s| {
                s.on_mid_export(move || {
                    let (other, during, done) = (other.clone(), during.clone(), done.clone());
                    let (sent, seen) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let r = other.with(|s| s.thread_create(&during, now()));
                        sent.send(r.is_ok()).ok();
                    });
                    // A store held by the export answers only after it: not in time.
                    done.send(seen.recv_timeout(std::time::Duration::from_secs(5)))
                        .ok();
                });
                Ok(())
            })
            .unwrap();
        let text = export_text(&store).unwrap();
        assert_eq!(wrote.try_recv().unwrap(), Ok(true));
        // The backup is the state at its first read; the write is in the store.
        assert!(text.contains("t-before") && !text.contains("t-during"));
        assert!(export_text(&store).unwrap().contains("t-during"));
    }

    #[test]
    fn a_write_that_fails_at_the_end_leaves_neither_the_file_nor_its_part() {
        let dir = tmp("part");
        // The text is written and synced, then the rename finds a folder in its place.
        let taken = dir.join("backup.json");
        std::fs::create_dir_all(taken.join("kept")).unwrap();
        write_atomically(&taken, b"{}").unwrap_err();
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["backup.json"]);
        assert!(taken.join("kept").is_dir());
    }

    #[test]
    fn writes_into_a_read_only_folder_fail_typed_and_leave_nothing() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = tmp("ro");
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
            let err = write_atomically(&dir.join("x.json"), b"{}").unwrap_err();
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(err.code, "read_only");
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        }
    }

    #[test]
    fn a_missing_seed_is_derived_from_the_id_so_retries_match() {
        assert_eq!(seed_for(Some(7), "s-1"), 7);
        assert_eq!(seed_for(None, "s-1"), seed_for(None, "s-1"));
        assert_ne!(seed_for(None, "s-1"), seed_for(None, "s-2"));
        // A retried session_begin without a seed returns the same session.
        let store = app_store();
        store
            .with(|s| {
                s.thread_create(
                    &NewThread {
                        id: "t".into(),
                        subject: "math".into(),
                        title: "Sine".into(),
                        kind: atlas_store::ThreadKind::Lesson,
                        topic: Some("sine".into()),
                    },
                    now(),
                )
            })
            .unwrap();
        let begin = || {
            store.with(|s| {
                s.session_begin(
                    "t",
                    "s-1",
                    ("atlas.sine", 1),
                    "sine-30",
                    Mode::Guided,
                    seed_for(None, "s-1"),
                    now(),
                )
            })
        };
        let first = begin().unwrap();
        assert_eq!(begin().unwrap(), first);
    }

    #[test]
    fn an_existing_file_is_replaced_whole() {
        let dir = tmp("overwrite");
        let file = dir.join("atlas-backup.json");
        std::fs::write(
            &file,
            "an older, longer backup that must disappear entirely",
        )
        .unwrap();
        write_atomically(&file, b"{}").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"{}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn written_files_are_private_even_over_a_public_one() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tmp("mode");
        let file = dir.join("atlas-backup.json");
        std::fs::write(&file, "old").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_atomically(&file, b"{}").unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let fresh = dir.join("atlas-session.md");
        write_atomically(&fresh, b"# s").unwrap();
        assert_eq!(
            std::fs::metadata(&fresh).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_planted_symlink_at_the_temporary_path_is_never_followed() {
        let dir = tmp("symlink");
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "keep me").unwrap();
        // The old scheme's predictable name, and the exclusive-create rule for any name.
        let old_name = dir.join(format!(
            ".atlas-backup.json.atlas-{}.part",
            std::process::id()
        ));
        std::os::unix::fs::symlink(&victim, &old_name).unwrap();
        write_atomically(&dir.join("atlas-backup.json"), b"{}").unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep me");
        // create_temp refuses an existing entry: a symlink at its candidate is an error,
        // not a write through it.
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        assert_eq!(
            options.open(&old_name).unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep me");
        // Two temporary names are never the same.
        let (a, _fa) = create_temp(&dir, "x").unwrap();
        let (b, _fb) = create_temp(&dir, "x").unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn file_name_dates_are_utc_calendar_dates() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400_000), "2000-02-29");
        assert_eq!(utc_date(1_797_411_600_000), "2026-12-16");
    }
}
