//! Host commands of the free chat (MVP v2, D-100, D-101): a learner's message goes to the
//! active provider and the reply streams back as `ChatEvent`s, text at once and visuals
//! checked. The provider's consent policy decides whether the learner confirms first:
//! `auto` never asks, `topic` asks once per thread (until a D-79 end), `every` always asks.
//!
//! The host, not the page, decides what the learner is doing: while an exam, a check, a
//! review or a solo task of the same topic is open, nothing is prepared and nothing is sent.
//! The learner's message is stored when it is sent, the reply about once a second while it
//! arrives and when it ends (partial text included), and every request leaves one meter row.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use atlas_core::model::{Mode, check_id};
use atlas_core::pedagogy::episode::Phase;
use atlas_core::scene::SceneKind;
use atlas_store::{
    Message, MessageKind, MessageStatus, NewMessage, Store, StoreError, ThreadDetail,
};
use atlas_tutor::adapters::{Adapter, Cancel, ChatStreamRun, chat_stream};
use atlas_tutor::chat::visual::PlacedVisual;
use atlas_tutor::chat::{
    CHAT_SKILL, ChatEvent, ChatRequest, ChatRequestError, ContextSummary, prepare_chat,
};
use atlas_tutor::consent::{
    Approval, ApprovedRequest, ConsentPolicy, Destination, PreparedRequest, Preview, ProviderKind,
    approve,
};
use atlas_tutor::policy::{Activity, authorize};
use atlas_tutor::slots::{NetworkLabel, network_label, slot_for};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::State;
use tauri::ipc::Channel;

use super::commands::{RequestRef, blocking, conflict_running, not_found};
use super::converse::Grant;
use super::{Inner, Pending, Provider, TutorState, adapter_for, codes, meter_row, skills_off};
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// Longest request ID: the stored messages are `<request_id>.q` and `<request_id>.a`.
pub(super) const MAX_REQUEST_ID_BYTES: usize = 62;
/// How often a reply that is still arriving is written to the store.
const FLUSH_EVERY: Duration = Duration::from_millis(1000);
/// Code of a stored reply whose end never came: the app closed or crashed meanwhile.
pub const CODE_CLOSED: &str = "closed";

/// `{ request_id, digest }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatApproval {
    /// Request ID of the preview.
    pub request_id: String,
    /// The digest the learner approved.
    pub digest: String,
}

/// What became of a chat message.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum ChatReply {
    /// The provider's policy asks the learner first. Nothing was sent or stored.
    NeedsConsent {
        /// The consent sheet content, with the digest to approve.
        preview: Box<Preview>,
        /// Where the data goes.
        network: NetworkLabel,
    },
    /// No model may or can answer. Nothing was sent or stored.
    Unavailable {
        /// Reason code.
        code: &'static str,
    },
    /// The request was sent and has ended; the events told how.
    Finished {
        /// `valid`, or why the reply ended early.
        code: &'static str,
        /// The learner's message and the reply as stored.
        messages: Vec<Message>,
        /// The reply is in the thread (false: the thread was deleted meanwhile or the
        /// write failed, so only the events carried it).
        stored: bool,
    },
}

/// A request ready to be sent.
struct Ready {
    approved: ApprovedRequest,
    adapter: Box<dyn Adapter>,
    cancel: Cancel,
    scene: Option<SceneKind>,
    summary: ContextSummary,
    request: ChatRequest,
    question: Message,
}

/// The next step of a message.
enum Step {
    Reply(ChatReply),
    Send(Box<Ready>),
}

fn unavailable(code: &'static str) -> Step {
    Step::Reply(ChatReply::Unavailable { code })
}

/// What the learner is doing in this thread, from the store: an unfinished check or exam that
/// asks about its topic, or a protected task. A check of other topics locks nothing here
/// (owner decision, D-107 strategy 3.5): a forgotten one must not take the chat away
/// everywhere.
fn activity(d: &ThreadDetail, check_open: bool) -> Activity {
    if check_open {
        return Activity::Assessment;
    }
    if let Some(open) = &d.session
        && open.view.phase != Phase::Done
        && open.view.mode != Mode::Guided
    {
        return Activity::Task(open.view.mode);
    }
    Activity::Browsing
}

/// The thread and what the learner is doing in it.
pub(super) fn situation(
    store: &AppStore,
    thread: &str,
) -> Result<(ThreadDetail, Activity), CommandError> {
    store.with(|s| {
        let d = s.thread_open(thread)?;
        let a = activity(&d, s.check_open_for(thread)?);
        Ok((d, a))
    })
}

/// The provider that answers in the conversation now, as it is used (a CLI resolved to its
/// program), or the code of what stands in the way. The one gate of everything sent from a
/// topic: a message, the tasks of a practice, the feedback on an answer.
pub(super) fn answering(
    store: &AppStore,
    tutor: &TutorState,
    g: &Inner,
    activity: Activity,
) -> Result<Result<Provider, &'static str>, CommandError> {
    if let Err(b) = authorize(CHAT_SKILL, activity) {
        return Ok(Err(codes::blocked(&b)));
    }
    let off = store.with(skills_off)?;
    if off.iter().any(|s| s == CHAT_SKILL.as_str()) {
        return Ok(Err("skill_off"));
    }
    let Some(p) = g.bound(slot_for(CHAT_SKILL, false)) else {
        return Ok(Err("needs_model"));
    };
    Ok(match tutor.effective(p) {
        Ok(p) if p.kind == ProviderKind::Anthropic && g.key_for(&p).is_none() => Err("missing_key"),
        other => other,
    })
}

/// Whether the provider's policy lets a request of this topic go without asking.
pub(super) fn covered(
    g: &mut Inner,
    p: &Provider,
    thread: &str,
    destination: &Destination,
    at: SystemTime,
) -> bool {
    match p.consent_policy {
        ConsentPolicy::Auto => true,
        ConsentPolicy::Every => false,
        ConsentPolicy::Topic => match g.chat_grants.get_mut(thread) {
            Some(grant) if grant.covers(&p.id, destination, at) => {
                grant.last = at;
                true
            }
            _ => {
                g.chat_grants.remove(thread);
                false
            }
        },
    }
}

/// After the learner allowed a request: under the `topic` policy the topic's next ones go
/// without asking.
pub(super) fn remember(
    g: &mut Inner,
    provider: &str,
    thread: &str,
    destination: &Destination,
    at: SystemTime,
) {
    let policy = g.provider(provider).map(|p| p.consent_policy);
    if policy == Some(ConsentPolicy::Topic) {
        let grant = Grant {
            provider: provider.to_owned(),
            destination: destination.clone(),
            last: at,
        };
        g.chat_grants.insert(thread.to_owned(), grant);
    }
}

/// Approves exactly the prepared request, when its destination is still the profile's, and
/// gives the adapter that sends it.
pub(super) fn seal(
    tutor: &TutorState,
    g: &mut Inner,
    prepared: PreparedRequest,
    thread: &str,
    provider: &str,
    digest: String,
) -> Result<(ApprovedRequest, Box<dyn Adapter>), CommandError> {
    let approved = approve(prepared, &Approval { digest })
        .map_err(|e| CommandError::tutor(codes::consent(&e)))?;
    let p = g
        .provider(provider)
        .cloned()
        .ok_or_else(|| CommandError::tutor("consent_destination_changed"))?;
    let p = tutor.effective(&p).map_err(CommandError::tutor)?;
    if &p.destination() != approved.destination() {
        g.chat_grants.remove(thread);
        return Err(CommandError::tutor("consent_destination_changed"));
    }
    let adapter = adapter_for(&p, g.key_for(&p)).map_err(CommandError::tutor)?;
    Ok((approved, adapter))
}

/// Checks a message and prepares its request; sends on when the policy needs no question.
fn prepare(
    store: &AppStore,
    tutor: &TutorState,
    request: ChatRequest,
    at: SystemTime,
) -> Result<Step, CommandError> {
    if check_id(&request.request_id).is_err() || request.request_id.len() > MAX_REQUEST_ID_BYTES {
        return Err(CommandError::tutor("bad_request_id"));
    }
    request.check().map_err(refused)?;
    let mut g = tutor.loaded(store)?;
    if g.running.contains_key(&request.request_id) {
        return Err(conflict_running());
    }
    let (detail, activity) = situation(store, &request.thread_id)?;
    let answer = answer_id(&request.request_id);
    if detail.messages.iter().any(|m| m.id == answer) {
        return Err(CommandError::from(StoreError::Conflict {
            detail: "this request was already answered",
        }));
    }
    let p = match answering(store, tutor, &g, activity)? {
        Ok(p) => p,
        Err(code) => return Ok(unavailable(code)),
    };
    let destination = p.destination();
    let prepared = match prepare_chat(&request, activity, destination.clone()) {
        Ok(prepared) => prepared,
        Err(ChatRequestError::Prepare(e)) => return Ok(unavailable(codes::prepare(&e))),
        Err(e) => return Err(refused(e)),
    };
    if covered(&mut g, &p, &request.thread_id, &destination, at) {
        let digest = prepared.digest().to_owned();
        return launch(store, tutor, &mut g, prepared, request, &p.id, digest);
    }
    let preview = Box::new(prepared.preview());
    let network = network_label(CHAT_SKILL, &g.model_slots());
    g.pending.insert(
        request.request_id.clone(),
        Pending::Chat {
            prepared: Box::new(prepared),
            request: Box::new(request),
            provider: p.id,
        },
    );
    Ok(Step::Reply(ChatReply::NeedsConsent { preview, network }))
}

/// Takes a prepared request the learner approved.
fn confirm(
    store: &AppStore,
    tutor: &TutorState,
    approval: ChatApproval,
    at: SystemTime,
) -> Result<Step, CommandError> {
    let mut g = tutor.loaded(store)?;
    if g.running.contains_key(&approval.request_id) {
        return Err(conflict_running());
    }
    let (prepared, request, provider) = match g.pending.remove(&approval.request_id) {
        None => return Err(not_found("prepared request")),
        Some(Pending::Chat {
            prepared,
            request,
            provider,
        }) => (prepared, request, provider),
        Some(other) => {
            g.pending.insert(approval.request_id, other);
            return Err(CommandError::tutor("consent_wrong_kind"));
        }
    };
    // The learner may have opened an exam while the sheet was up.
    let (_, activity) = situation(store, &request.thread_id)?;
    if let Err(b) = authorize(CHAT_SKILL, activity) {
        return Ok(unavailable(codes::blocked(&b)));
    }
    let digest = approval.digest;
    let step = launch(store, tutor, &mut g, *prepared, *request, &provider, digest)?;
    if let Step::Send(ready) = &step {
        let destination = ready.approved.destination();
        remember(&mut g, &provider, &ready.request.thread_id, destination, at);
    }
    Ok(step)
}

/// Approves the exact prepared request, checks that its destination is still the profile's,
/// stores the learner's message and registers the request as running.
fn launch(
    store: &AppStore,
    tutor: &TutorState,
    g: &mut Inner,
    prepared: PreparedRequest,
    request: ChatRequest,
    provider: &str,
    digest: String,
) -> Result<Step, CommandError> {
    let p = g
        .provider(provider)
        .cloned()
        .ok_or_else(|| CommandError::tutor("consent_destination_changed"))?;
    let summary = ContextSummary::new(&request, &prepared, &p.label);
    let (approved, adapter) = seal(tutor, g, prepared, &request.thread_id, provider, digest)?;
    let question = store.with(|s| store_question(s, &request))?;
    let cancel = Cancel::new();
    g.running.insert(request.request_id.clone(), cancel.clone());
    Ok(Step::Send(Box::new(Ready {
        approved,
        adapter,
        cancel,
        scene: request.scene_state.as_ref().map(|s| s.kind),
        summary,
        request,
        question,
    })))
}

fn answer_id(request_id: &str) -> String {
    format!("{request_id}.a")
}

/// Stores the learner's message. A message sent again after a reply that never came or
/// stopped early is the same message: it is not stored twice.
fn store_question(s: &mut Store, r: &ChatRequest) -> Result<Message, StoreError> {
    let last = s
        .messages(&r.thread_id)?
        .into_iter()
        .rev()
        .find(|m| !(m.kind == MessageKind::Tutor && m.status == MessageStatus::Interrupted));
    if let Some(m) = last
        && m.kind == MessageKind::Learner
        && m.body == r.message
    {
        return Ok(m);
    }
    let mut about = json!({ "mode": r.mode });
    if let Some(a) = &r.attachment {
        about["attachment"] = json!(a);
    }
    if let Some(scene) = &r.scene_state {
        about["scene"] = json!(scene);
    }
    s.message_append(
        &NewMessage {
            id: format!("{}.q", r.request_id),
            thread_id: r.thread_id.clone(),
            kind: MessageKind::Learner,
            body: r.message.clone(),
            attachment: Some(about),
            status: MessageStatus::Complete,
        },
        now(),
    )
}

/// The reply as a row of the thread. `code` is `valid` for a finished one.
fn answer_message(
    r: &ChatRequest,
    summary: &ContextSummary,
    code: &str,
    text: &str,
    visuals: &[PlacedVisual],
    truncated: bool,
) -> NewMessage {
    let complete = code == "valid";
    let model_label = if summary.model.is_empty() {
        summary.provider_label.clone()
    } else {
        format!("{} · {}", summary.provider_label, summary.model)
    };
    let mut about = json!({
        "mode": r.mode,
        "model_label": model_label,
        "visuals": visuals,
        "context_summary": summary,
    });
    if !complete {
        about["code"] = json!(code);
    }
    if truncated {
        about["truncated"] = Value::Bool(true);
    }
    NewMessage {
        id: answer_id(&r.request_id),
        thread_id: r.thread_id.clone(),
        kind: MessageKind::Tutor,
        body: text.to_owned(),
        attachment: Some(about),
        status: if complete {
            MessageStatus::Complete
        } else {
            MessageStatus::Interrupted
        },
    }
}

/// Stores the reply, complete or as far as it came, over the part stored meanwhile.
fn store_answer(
    s: &mut Store,
    r: &ChatRequest,
    run: &ChatStreamRun,
) -> Result<Message, StoreError> {
    let m = answer_message(
        r,
        &run.context_summary,
        run.code,
        &run.text,
        &run.visuals,
        run.truncated,
    );
    s.message_reply_save(&m, now())
}

/// Writes a reply to the store while it arrives, on its own thread: the stream never waits
/// for the disk. Until the reply ends its row reads as interrupted (`closed`), which is what
/// the learner finds, with Retry, if the app does not live to see the end.
struct Flusher {
    pieces: Sender<ChatEvent>,
    thread: JoinHandle<()>,
}

impl Flusher {
    fn start(store: AppStore, request: ChatRequest, summary: ContextSummary) -> Flusher {
        let (pieces, arriving) = channel();
        let thread = std::thread::spawn(move || {
            flush_loop(&arriving, FLUSH_EVERY, |text, visuals| {
                let m = answer_message(&request, &summary, CODE_CLOSED, text, visuals, false);
                // A failed write (a deleted thread, a busy database) costs only this part: the
                // end of the reply is stored, or reported, on its own.
                let _ = store.with(|s| s.message_reply_save(&m, now()));
            });
        });
        Flusher { pieces, thread }
    }

    /// Ends the writing. When this returns no part can follow the final row.
    fn stop(self) {
        drop(self.pieces);
        let _ = self.thread.join();
    }
}

/// Collects the pieces and calls `write` with everything so far, at most once per `every`,
/// until the sender is gone. What came after the last write is left to the final row.
fn flush_loop(
    arriving: &Receiver<ChatEvent>,
    every: Duration,
    mut write: impl FnMut(&str, &[PlacedVisual]),
) {
    let (mut text, mut visuals) = (String::new(), Vec::new());
    // Set by the first piece that is not stored yet.
    let mut due: Option<Instant> = None;
    loop {
        let next = match due {
            Some(at) => arriving.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => arriving.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match next {
            Ok(ChatEvent::Delta { text: piece, .. }) => text.push_str(&piece),
            Ok(ChatEvent::Visual { visual, .. }) => visuals.push(visual),
            Ok(_) => continue,
            Err(RecvTimeoutError::Timeout) => {
                write(&text, &visuals);
                due = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        due.get_or_insert_with(|| Instant::now() + every);
    }
}

/// Streams a ready request and stores what came of it.
async fn finish(
    store: AppStore,
    tutor: TutorState,
    ready: Ready,
    on_event: Channel<ChatEvent>,
) -> Result<ChatReply, CommandError> {
    let Ready {
        approved,
        adapter,
        cancel,
        scene,
        summary,
        request,
        question,
    } = ready;
    let flusher = Flusher::start(store.clone(), request.clone(), summary.clone());
    let pieces = flusher.pieces.clone();
    // A closed page only loses the events: the reply is still stored.
    let mut emit = move |e: ChatEvent| {
        if matches!(e, ChatEvent::Delta { .. } | ChatEvent::Visual { .. }) {
            let _ = pieces.send(e.clone());
        }
        let _ = on_event.send(e);
    };
    let run = chat_stream(
        adapter.as_ref(),
        &approved,
        scene,
        summary,
        &cancel,
        &mut emit,
    )
    .await;
    drop(emit);
    blocking(move || {
        flusher.stop();
        tutor.lock_plain().session.record(run.record.clone());
        if let Err(e) = store.with(|s| s.meter_insert(&meter_row(&run.record, run.code), now())) {
            eprintln!("atlas-desktop: meter row not stored error={}", e.code);
        }
        let answer = store.with(|s| store_answer(s, &request, &run));
        tutor.lock_plain().running.remove(&request.request_id);
        let mut messages = vec![question];
        let stored = match answer {
            Ok(m) => {
                messages.push(m);
                true
            }
            Err(e) => {
                eprintln!("atlas-desktop: chat reply not stored error={}", e.code);
                false
            }
        };
        Ok(ChatReply::Finished {
            code: run.code,
            messages,
            stored,
        })
    })
    .await
}

fn refused(e: ChatRequestError) -> CommandError {
    match e {
        ChatRequestError::Invalid { field, reason } => CommandError::invalid(field, reason),
        ChatRequestError::Prepare(e) => CommandError::tutor(codes::prepare(&e)),
    }
}

/// Sends a chat message, or returns what is needed first. Events go to `on_event` only when
/// the request is sent; the last one is `done` or `error`.
#[tauri::command]
pub async fn chat_send(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ChatRequest,
    on_event: Channel<ChatEvent>,
) -> Result<ChatReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let (s, t) = (store.clone(), tutor.clone());
    let r = match blocking(move || prepare(&s, &t, request, SystemTime::now())).await {
        Ok(Step::Reply(r)) => Ok(r),
        Ok(Step::Send(ready)) => finish(store, tutor, *ready, on_event).await,
        Err(e) => Err(e),
    };
    logged("chat_send", r)
}

/// Sends the prepared message the learner approved on the consent sheet. Under the `topic`
/// policy the thread's next messages go without asking.
#[tauri::command]
pub async fn chat_approve_and_send(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ChatApproval,
    on_event: Channel<ChatEvent>,
) -> Result<ChatReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let (s, t) = (store.clone(), tutor.clone());
    let r = match blocking(move || confirm(&s, &t, request, SystemTime::now())).await {
        Ok(Step::Reply(r)) => Ok(r),
        Ok(Step::Send(ready)) => finish(store, tutor, *ready, on_event).await,
        Err(e) => Err(e),
    };
    logged("chat_approve_and_send", r)
}

/// Stops a running reply at once (the connection is closed, a CLI's process group killed;
/// the text so far stays), or drops a prepared message (consent declined).
#[tauri::command]
pub async fn chat_cancel(
    tutor: State<'_, TutorState>,
    request: RequestRef,
) -> Result<(), CommandError> {
    let mut g = tutor.lock_plain();
    if let Some(c) = g.running.get(&request.request_id) {
        c.cancel();
    }
    g.pending.remove(&request.request_id);
    drop(g);
    logged("chat_cancel", Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta(seq: u64, text: &str) -> ChatEvent {
        ChatEvent::Delta {
            seq,
            text: text.into(),
        }
    }

    #[test]
    fn a_reply_is_written_in_batches_and_never_after_its_end() {
        let (tx, rx) = channel();
        let (seen, written) = channel();
        let every = Duration::from_millis(60);
        let t = std::thread::spawn(move || {
            flush_loop(&rx, every, |text, _| seen.send(text.to_owned()).unwrap());
        });
        for (i, piece) in ["one ", "two ", "three "].iter().enumerate() {
            tx.send(delta(i as u64, piece)).unwrap();
        }
        // Three pieces, one write, with everything so far.
        let limit = Duration::from_secs(5);
        assert_eq!(written.recv_timeout(limit).unwrap(), "one two three ");
        // Nothing new: nothing is written again.
        assert!(written.recv_timeout(every * 3).is_err());
        tx.send(delta(4, "four")).unwrap();
        assert_eq!(written.recv_timeout(limit).unwrap(), "one two three four");
        // The end of the stream leaves the rest to the final row.
        tx.send(delta(5, " five")).unwrap();
        drop(tx);
        t.join().unwrap();
        assert!(written.try_recv().is_err());
    }
}
