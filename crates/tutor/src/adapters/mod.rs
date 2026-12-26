//! Model adapters behind one streaming trait (D-31), and the runner that applies the
//! limits, cancellation, consent at send time, validation and metering.
//!
//! An adapter turns an [`ApprovedRequest`] into streamed text. It never decides whether
//! the output is right: [`run`] passes the whole reply to [`crate::contract::validate`].
//! Exactly one terminal [`TutorEvent`] ends every run, with increasing sequence numbers
//! before it; nothing follows it.

mod anthropic;
mod chat;
mod claude_usage;
mod cli;
mod cli_version;
mod converse;
mod draft;
mod host_env;
mod http;
mod ollama;
mod openai;
mod opencode;
mod places;
mod practice;
pub mod probe;
mod proc;
mod shim;
mod signin;
mod stream;
pub mod subscription;
mod tail;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::Notify;

pub use anthropic::ANTHROPIC_VERSION;
pub use anthropic::AnthropicAdapter;
pub use chat::{ChatOutcome, ChatRun, ChatStreamRun, chat_run, chat_stream};
pub use cli::{CliAdapter, CliKind, Spare, sweep_stale_runs};
pub use converse::{ConverseOutcome, ConverseRun, converse_run};
pub use draft::{DraftAttempt, DraftEvent, DraftEventBody, DraftOutcome, DraftRun, draft_pack};
pub use host_env::{
    find_all_in_path, find_in_path, host_env, start_path_discovery, wait_path_discovery,
};
pub use ollama::{OLLAMA_DEFAULT, OllamaAdapter};
pub use openai::OpenAiAdapter;
pub use places::{goal_run, label_run, recap_run, redraw_run};
pub use practice::{PracticeRun, practice_run, rubric_run};
pub use stream::{LineSplitter, SseDecoder, SseEvent};
pub use tail::close_exiting;

use crate::consent::{
    ApprovedRequest, ConsentError, Destination, Effort, RequestKind, check_destination,
};
use crate::context::SkillContext;
use crate::contract::{ContractError, ValidatedOutput, validate};
use crate::meter::{Cost, MeterRecord, OutcomeKind, Usage, estimate};

/// Raw wire bytes accepted from a provider (HTTP response body or CLI stdout) at ordinary effort.
pub(crate) const WIRE_CAP_BYTES: usize = 2 * 1024 * 1024;
/// Raw wire bytes accepted at `high` effort and above: thinking events are not reply text.
const WIRE_CAP_HIGH_EFFORT_BYTES: usize = 16 * 1024 * 1024;

/// Shared byte cap for raw wire output (HTTP body or CLI stdout) of `dest`.
pub(crate) fn wire_cap(dest: &Destination) -> usize {
    if dest.effort >= Some(Effort::High) {
        WIRE_CAP_HIGH_EFFORT_BYTES
    } else {
        WIRE_CAP_BYTES
    }
}

/// A boxed future, for an object-safe trait.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Cooperative cancellation shared between the host and a run.
#[derive(Debug, Clone, Default)]
pub struct Cancel {
    inner: Arc<(AtomicBool, Notify)>,
}

impl Cancel {
    /// A new, not cancelled token.
    pub fn new() -> Cancel {
        Cancel::default()
    }
    /// Cancels: the run stops at once and ends with `cancelled`.
    pub fn cancel(&self) {
        self.inner.0.store(true, Ordering::SeqCst);
        self.inner.1.notify_waiters();
    }
    /// Whether cancel was called.
    pub fn is_cancelled(&self) -> bool {
        self.inner.0.load(Ordering::SeqCst)
    }
    /// Resolves when cancelled.
    pub async fn cancelled(&self) {
        loop {
            let notified = self.inner.1.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

/// Why a provider stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// Finished normally.
    End,
    /// Hit the token limit.
    MaxTokens,
    /// The provider declined.
    Refusal,
    /// Anything else the provider reported.
    Other(String),
}

/// The raw reply of an adapter, before validation.
#[derive(Debug, Clone, PartialEq)]
pub struct RawReply {
    /// Full reply text.
    pub text: String,
    /// Usage from the provider's own fields.
    pub usage: Usage,
    /// Stop reason.
    pub stop: StopReason,
}

/// Adapter failure. Messages are fixed texts; no provider body, stderr or secret is
/// carried, so an error can be shown or logged as is.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum AdapterError {
    /// HTTP status other than success.
    #[error("the provider answered with HTTP status {status}")]
    Status {
        /// Status code.
        status: u16,
    },
    /// The provider asked to redirect; redirects are never followed.
    #[error("the provider tried to redirect the request; refused")]
    Redirect,
    /// Connection or transfer failure.
    #[error("the connection failed")]
    Network,
    /// The stream broke the provider's protocol.
    #[error("the provider's reply was malformed ({what})")]
    Malformed {
        /// Which rule.
        what: &'static str,
    },
    /// A stream item belongs to another response.
    #[error("the provider's reply mixed response IDs")]
    MismatchedId,
    /// The provider reported an error in the stream.
    #[error("the provider reported an error")]
    ProviderError,
    /// The reply exceeded the byte cap.
    #[error("the reply was larger than allowed")]
    TooLarge,
    /// The CLI program is missing.
    #[error("the program is not installed")]
    NotInstalled,
    /// The CLI program could not start.
    #[error("the program could not be started")]
    Spawn,
    /// The CLI program failed.
    #[error("the program exited with status {code}")]
    Exit {
        /// Exit code (-1 when killed by a signal).
        code: i32,
    },
    /// The CLI program is not signed in.
    #[error("the program is not signed in")]
    NotSignedIn,
    /// The CLI reported a quota, usage or rate limit.
    #[error("the program reported a usage limit")]
    CliRateLimited,
    /// The CLI says that the chosen model does not exist or may not be used.
    #[error("the program does not offer this model")]
    CliModelUnavailable,
    /// The CLI refused its command line (another version than the flags were checked for).
    #[error("the program refused its arguments")]
    CliBadArgs,
    /// The CLI started a tool (a command, a file read, a search) although tools are off:
    /// the request ends and the process group is killed.
    #[error("the program tried to use a tool")]
    ToolUse,
    /// No credential for a provider that needs one.
    #[error("no API key is set for this provider")]
    MissingKey,
}

impl AdapterError {
    /// The stable reason code (docs/tutor.md, "Reason codes"). HTTP statuses fall into
    /// classes: 401 and 403 `http_unauthorized`, 404 `http_not_found`, 429
    /// `http_rate_limited`, 5xx `http_server_error`, anything else `http_status`.
    pub fn code(&self) -> &'static str {
        match self {
            AdapterError::Status { status } => match status {
                401 | 403 => "http_unauthorized",
                404 => "http_not_found",
                429 => "http_rate_limited",
                500..=599 => "http_server_error",
                _ => "http_status",
            },
            AdapterError::Redirect => "redirect_refused",
            AdapterError::Network => "network_unreachable",
            AdapterError::NotInstalled => "cli_not_installed",
            AdapterError::Malformed { .. } => "malformed",
            AdapterError::MismatchedId => "mismatched_id",
            AdapterError::ProviderError => "provider_error",
            AdapterError::TooLarge => "too_large",
            AdapterError::Spawn => "spawn_failed",
            AdapterError::Exit { .. } => "cli_failed",
            AdapterError::NotSignedIn => "cli_not_authenticated",
            AdapterError::CliRateLimited => "cli_rate_limited",
            AdapterError::CliModelUnavailable => "cli_model_unavailable",
            AdapterError::CliBadArgs => "cli_bad_args",
            AdapterError::ToolUse => "tool_use",
            AdapterError::MissingKey => "missing_key",
        }
    }
}

/// A streamed text update from an adapter to its caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StreamPiece<'a> {
    /// Append this text.
    Delta(&'a str),
    /// Discard everything streamed so far and replace it with this text (may be empty).
    Reset(&'a str),
}

/// Collects streamed text: forwards each piece, enforces the byte cap, records the first
/// output for the first-output timeout.
pub struct Collector<'a> {
    text: String,
    cap: usize,
    first: Arc<AtomicBool>,
    usage: Usage,
    model: Option<String>,
    sink: &'a mut (dyn FnMut(StreamPiece<'_>) + Send),
}

impl std::fmt::Debug for Collector<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Collector")
            .field("bytes", &self.text.len())
            .field("cap", &self.cap)
            .finish()
    }
}

impl<'a> Collector<'a> {
    fn new(
        cap: usize,
        first: Arc<AtomicBool>,
        sink: &'a mut (dyn FnMut(StreamPiece<'_>) + Send),
    ) -> Self {
        Collector {
            text: String::new(),
            cap,
            first,
            usage: Usage::default(),
            model: None,
            sink,
        }
    }

    /// Adds a piece of reply text.
    pub fn push(&mut self, piece: &str) -> Result<(), AdapterError> {
        if piece.is_empty() {
            return Ok(());
        }
        if self.text.len().saturating_add(piece.len()) > self.cap {
            return Err(AdapterError::TooLarge);
        }
        self.first.store(true, Ordering::SeqCst);
        self.text.push_str(piece);
        (self.sink)(StreamPiece::Delta(piece));
        Ok(())
    }

    /// Cuts the collected text back to `len` bytes (clamped to a char boundary) and tells
    /// the sink to replace everything streamed so far with what remains.
    pub fn rewind(&mut self, len: usize) {
        let mut cut = len.min(self.text.len());
        while cut > 0 && !self.text.is_char_boundary(cut) {
            cut -= 1;
        }
        if cut < self.text.len() {
            self.text.truncate(cut);
            (self.sink)(StreamPiece::Reset(&self.text));
        }
    }

    /// Marks that the provider produced output that is not reply text (for example a
    /// start event), which counts for the first-output timeout.
    pub fn alive(&self) {
        self.first.store(true, Ordering::SeqCst);
    }

    /// The text so far.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Records usage the provider has reported so far. Adapters call this the moment a
    /// figure arrives (a later figure replaces an earlier one of the same kind), so the
    /// tokens a provider already counted are kept in the meter record when the request
    /// then fails, is cancelled or times out (stage 05 follow-up 6).
    pub fn report_usage(&mut self, usage: &Usage) {
        self.usage.update(usage);
    }

    /// The usage reported so far.
    pub fn usage(&self) -> Usage {
        self.usage
    }

    /// Records the model the provider named for this reply. The name is untrusted text:
    /// one that is not a plain model ID is dropped.
    pub fn report_model(&mut self, name: &str) {
        if let Some(name) = reported_model_id(name) {
            self.model = Some(name.to_owned());
        }
    }

    /// The model the provider named, when it named one.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// Replaces the text with a final full reply when the provider sends one and no
    /// pieces were streamed.
    pub fn set_final(&mut self, full: &str) -> Result<(), AdapterError> {
        if self.text.is_empty() {
            self.push(full)?;
        }
        Ok(())
    }

    fn into_text(self) -> String {
        self.text
    }
}

/// Longest model ID a provider's own report may have.
pub const MAX_REPORTED_MODEL_BYTES: usize = 128;

/// `name` when it reads as a model ID: bounded, and only the characters model IDs use (no
/// space, control, markup or direction character). It is shown, never used as an argument.
pub fn reported_model_id(name: &str) -> Option<&str> {
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-_:/[]@".contains(c);
    (!name.is_empty()
        && name.len() <= MAX_REPORTED_MODEL_BYTES
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(plain))
    .then_some(name)
}

/// One model adapter.
pub trait Adapter: Send + Sync {
    /// The destination this adapter sends to, compared with the approved one before
    /// anything is sent.
    fn destination(&self) -> &Destination;

    /// Sends the approved payload and streams the reply into `out`. Dropping the future
    /// aborts the request (the connection is closed, a child process is killed).
    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>>;
}

/// How a run ended. Serializes as `{"outcome": "<variant>", ...fields, "code": "<reason
/// code>"}`: the code is the stable key the UI maps to a text ([`Outcome::code`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// A validated output.
    Valid {
        /// The output.
        output: ValidatedOutput,
    },
    /// The output failed its contract; the learner keeps the draft.
    Invalid {
        /// Why.
        error: ContractError,
    },
    /// The provider declined.
    Refused,
    /// The learner withdrew.
    Cancelled,
    /// A time limit passed.
    TimedOut {
        /// `first_output` or `total`.
        limit: &'static str,
        /// The request ran in a CLI program.
        cli: bool,
    },
    /// The send was refused before anything left the device.
    ConsentRefused {
        /// Why.
        error: ConsentError,
    },
    /// Transport, process or protocol failure.
    Failed {
        /// Why.
        error: AdapterError,
    },
}

/// The JSON form of [`Outcome`]: the variant's fields plus its reason code.
#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
enum OutcomeJson<'a> {
    Valid {
        output: &'a ValidatedOutput,
        code: &'static str,
    },
    Invalid {
        error: &'a ContractError,
        code: &'static str,
    },
    Refused {
        code: &'static str,
    },
    Cancelled {
        code: &'static str,
    },
    TimedOut {
        limit: &'static str,
        code: &'static str,
    },
    ConsentRefused {
        error: &'a ConsentError,
        code: &'static str,
    },
    Failed {
        error: &'a AdapterError,
        code: &'static str,
    },
}

impl Serialize for Outcome {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let code = self.code();
        match self {
            Outcome::Valid { output } => OutcomeJson::Valid { output, code },
            Outcome::Invalid { error } => OutcomeJson::Invalid { error, code },
            Outcome::Refused => OutcomeJson::Refused { code },
            Outcome::Cancelled => OutcomeJson::Cancelled { code },
            Outcome::TimedOut { limit, .. } => OutcomeJson::TimedOut { limit, code },
            Outcome::ConsentRefused { error } => OutcomeJson::ConsentRefused { error, code },
            Outcome::Failed { error } => OutcomeJson::Failed { error, code },
        }
        .serialize(s)
    }
}

impl Outcome {
    /// The stable reason code (docs/tutor.md, "Reason codes"): `valid` for a validated
    /// output, otherwise why the run gave none. A time limit other than `first_output`
    /// is `timed_out_total`, either limit of a CLI is `cli_timeout`; a consent or adapter failure gives that error's code.
    pub fn code(&self) -> &'static str {
        match self {
            Outcome::Valid { .. } => "valid",
            Outcome::Invalid { .. } => "invalid_output",
            Outcome::Refused => "refused",
            Outcome::Cancelled => "cancelled",
            Outcome::TimedOut { cli: true, .. } => "cli_timeout",
            Outcome::TimedOut { limit, .. } if *limit == "first_output" => "timed_out_first_output",
            Outcome::TimedOut { .. } => "timed_out_total",
            Outcome::ConsentRefused { error } => error.code(),
            Outcome::Failed { error } => error.code(),
        }
    }

    /// The meter category.
    pub fn kind(&self) -> OutcomeKind {
        match self {
            Outcome::Valid { .. } => OutcomeKind::Valid,
            Outcome::Invalid { .. } => OutcomeKind::Invalid,
            Outcome::Refused => OutcomeKind::Refused,
            Outcome::Cancelled => OutcomeKind::Cancelled,
            Outcome::TimedOut { .. } => OutcomeKind::TimedOut,
            Outcome::ConsentRefused { .. } | Outcome::Failed { .. } => OutcomeKind::Failed,
        }
    }
}

/// A streamed event for the view.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TutorEvent {
    /// Request it belongs to.
    pub request_id: String,
    /// 1, 2, 3, … within the request.
    pub seq: u64,
    /// Body.
    pub body: EventBody,
}

/// Body of a streamed event.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventBody {
    /// Reply text as it arrives (unvalidated: show as a draft, never as help).
    Delta {
        /// Text.
        text: String,
    },
    /// Everything streamed so far is void; replace the preview with `text` (may be empty).
    Reset {
        /// Text kept after the cut.
        text: String,
    },
    /// The single terminal event.
    Done {
        /// How the run ended.
        outcome: Box<Outcome>,
    },
}

/// The result of [`run`]: the terminal outcome and the meter record (the log line).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunResult {
    /// Outcome (also sent as the terminal event).
    pub outcome: Outcome,
    /// Meter record.
    pub record: MeterRecord,
}

/// Runs an approved request on `adapter`: consent at send time, limits, cancellation,
/// validation of the whole reply against the skill's contract, metering. Events go to
/// `emit` in order; the last one is the terminal event.
pub async fn run(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    ctx: &SkillContext,
    cancel: &Cancel,
    emit: &mut (dyn FnMut(TutorEvent) + Send),
) -> RunResult {
    let started = Instant::now();
    let request_id = req.request_id().to_string();
    let mut seq = 0u64;
    let (outcome, usage) = if req.kind() != RequestKind::Skill {
        // A pack draft goes through `draft::draft_pack`, never through a skill contract.
        (
            Outcome::ConsentRefused {
                error: ConsentError::WrongKind,
            },
            Usage::default(),
        )
    } else {
        let mut forward = |piece: StreamPiece<'_>| {
            seq += 1;
            let body = match piece {
                StreamPiece::Delta(text) => EventBody::Delta {
                    text: text.to_string(),
                },
                StreamPiece::Reset(text) => EventBody::Reset {
                    text: text.to_string(),
                },
            };
            emit(TutorEvent {
                request_id: request_id.clone(),
                seq,
                body,
            });
        };
        let (reply, usage) = exchange(adapter, req, cancel, &mut forward).await;
        let o = match reply {
            Err(o) => o,
            Ok(reply) => match validate(req.skill(), &reply.text, ctx) {
                Ok(output) => Outcome::Valid { output },
                Err(error) => Outcome::Invalid { error },
            },
        };
        (o, usage)
    };
    seq += 1;
    emit(TutorEvent {
        request_id: request_id.clone(),
        seq,
        body: EventBody::Done {
            outcome: Box::new(outcome.clone()),
        },
    });
    RunResult {
        record: meter_record(req, &outcome, outcome.kind(), usage, started),
        outcome,
    }
}

/// The meter line of one request; `kind` is the category to record (a pack draft records
/// its pack verdict).
pub(crate) fn meter_record(
    req: &ApprovedRequest,
    outcome: &Outcome,
    kind: OutcomeKind,
    usage: Usage,
    started: Instant,
) -> MeterRecord {
    let dest = req.destination();
    let cost = match outcome {
        Outcome::ConsentRefused { .. } => Cost::None,
        _ => estimate(dest, &usage),
    };
    MeterRecord {
        request_id: req.request_id().to_string(),
        skill: req.skill(),
        provider: dest.provider,
        model: dest.model.clone(),
        outcome: kind,
        duration_ms: started.elapsed().as_millis() as u64,
        usage,
        cost,
    }
}

/// A complete reply that ended normally (not refused, cancelled or timed out), before
/// any contract or pack check.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reply {
    /// Full text, with [`crate::consent::CLI_AT`] mapped back to `@` for a CLI.
    pub text: String,
    /// Why the provider stopped (`End` or `MaxTokens` or another non-refusal reason).
    pub stop: StopReason,
}

/// Sends one approved request under its limits: consent at send time, cancellation, the
/// first-output and total timeouts, the byte cap. Every streamed piece goes to `forward`.
/// Returns the reply, or the outcome that ended the request without one (refused,
/// cancelled, timed out, consent refused, failed), and the provider's usage.
pub(crate) async fn exchange(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    cancel: &Cancel,
    forward: &mut (dyn FnMut(StreamPiece<'_>) + Send),
) -> (Result<Reply, Outcome>, Usage) {
    if let Err(error) = check_destination(req, adapter.destination()) {
        return (Err(Outcome::ConsentRefused { error }), Usage::default());
    }
    let limits = req.limits();
    let first = Arc::new(AtomicBool::new(false));
    let cli = req.destination().provider.is_cli();
    // The payload carried U+FF20 for `@` (see consent::CLI_AT): streamed pieces show `@`.
    let mut forward = |piece: StreamPiece<'_>| {
        let clean = |s: &str| {
            (cli && s.contains(crate::consent::CLI_AT))
                .then(|| s.replace(crate::consent::CLI_AT, "@"))
        };
        match piece {
            StreamPiece::Delta(s) => match clean(s) {
                Some(r) => forward(StreamPiece::Delta(&r)),
                None => forward(StreamPiece::Delta(s)),
            },
            StreamPiece::Reset(s) => match clean(s) {
                Some(r) => forward(StreamPiece::Reset(&r)),
                None => forward(StreamPiece::Reset(s)),
            },
        }
    };
    let mut collector = Collector::new(limits.max_output_bytes, first.clone(), &mut forward);
    let result = {
        let fut = adapter.send(req, &mut collector);
        tokio::pin!(fut);
        let first_deadline = tokio::time::sleep(Duration::from_millis(limits.first_output_ms));
        let total_deadline = tokio::time::sleep(Duration::from_millis(limits.total_ms));
        tokio::pin!(first_deadline);
        tokio::pin!(total_deadline);
        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => break Err(Outcome::Cancelled),
                r = &mut fut => break Ok(r),
                _ = &mut first_deadline, if !first.load(Ordering::SeqCst) => {
                    break Err(Outcome::TimedOut { limit: "first_output", cli });
                }
                _ = &mut total_deadline => break Err(Outcome::TimedOut { limit: "total", cli }),
                // Re-check the first-output flag regularly.
                _ = tokio::time::sleep(Duration::from_millis(50)), if !first.load(Ordering::SeqCst) => {}
            }
        }
        // The adapter future is dropped here: connection closed, child killed.
    };
    let partial = collector.usage();
    let mut text = collector.into_text();
    if cli {
        // A quote of the learner's text must match the original.
        text = text.replace(crate::consent::CLI_AT, "@");
    }
    match result {
        // Whatever the provider had reported before the request ended is kept.
        Err(o) => (Err(o), partial),
        Ok(Err(error)) => (Err(Outcome::Failed { error }), partial),
        Ok(Ok((usage, stop))) => {
            let mut total = partial;
            total.update(&usage);
            let usage = total;
            let r = if cancel.is_cancelled() {
                Err(Outcome::Cancelled)
            } else if stop == StopReason::Refusal {
                Err(Outcome::Refused)
            } else {
                Ok(Reply { text, stop })
            };
            (r, usage)
        }
    }
}

/// The view side of a stream: accepts events of the active request only, in sequence,
/// and nothing after its terminal event. An outdated response may be stored in its own
/// thread but never changes the active view (reference ARCHITECTURE.md §4).
#[derive(Debug, Clone, Default)]
pub struct EventGate {
    active: Option<String>,
    next_seq: u64,
    done: bool,
}

impl EventGate {
    /// A gate with no active request.
    pub fn new() -> EventGate {
        EventGate::default()
    }
    /// Makes `request_id` the active request.
    pub fn start(&mut self, request_id: &str) {
        self.active = Some(request_id.to_string());
        self.next_seq = 1;
        self.done = false;
    }
    /// Whether the event may change the active view.
    pub fn accept(&mut self, e: &TutorEvent) -> bool {
        if self.done
            || self.active.as_deref() != Some(e.request_id.as_str())
            || e.seq != self.next_seq
        {
            return false;
        }
        self.next_seq += 1;
        if matches!(e.body, EventBody::Done { .. }) {
            self.done = true;
        }
        true
    }
}
