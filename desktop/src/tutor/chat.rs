//! Host commands of the free chat (MVP v2, D-100, D-101): a learner's message goes to the
//! active provider and the reply streams back as `ChatEvent`s, text at once and visuals
//! checked. Nothing is asked before sending (D-115): an entered key or a connected program
//! is the consent. The host seals the request it prepared itself (digest and destination).
//!
//! The host, not the page, decides what the learner is doing: while an exam, a check, a
//! review or a solo task of the same topic is open, nothing is prepared and nothing is sent.
//! The learner's message is stored when it is sent, and also when nothing can send it; the reply about once a second while it
//! arrives and when it ends (partial text included), and every request leaves one meter row.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use atlas_core::model::{Mode, check_id};
use atlas_core::pedagogy::episode::Phase;
use atlas_core::scene::SceneKind;
use atlas_store::{
    Message, MessageKind, MessageStatus, NewMessage, Store, StoreError, ThreadDetail,
};
use atlas_tutor::adapters::{Adapter, Cancel, ChatStreamRun, chat_stream};
use atlas_tutor::chat::learner::{LearnerNote, MAX_NOTES, MissedNote};
use atlas_tutor::chat::visual::PlacedVisual;
use atlas_tutor::chat::{
    CHAT_SKILL, ChatEvent, ChatRequest, ChatRequestError, ContextSummary, prepare_chat,
};
use atlas_tutor::consent::{Approval, ApprovedRequest, PreparedRequest, approve};
use atlas_tutor::policy::{Activity, authorize};
use atlas_tutor::registry::SkillId;
use atlas_tutor::secret::Secret;
use atlas_tutor::slots::slot_for;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::State;
use tauri::ipc::Channel;

use super::commands::{RequestRef, blocking, conflict_running};
use super::model::Noting;
use super::{Inner, Provider, TutorState, adapter_to, codes, meter_row, recap, skills_off};
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// Longest request ID: the stored messages are `<request_id>.q` and `<request_id>.a`.
pub(super) const MAX_REQUEST_ID_BYTES: usize = 62;
/// How often a reply that is still arriving is written to the store.
const FLUSH_EVERY: Duration = Duration::from_millis(1000);
/// Code of a stored reply whose end never came: the app closed or crashed meanwhile.
pub const CODE_CLOSED: &str = "closed";

/// What became of a chat message.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum ChatReply {
    /// No model may or can answer. Nothing was sent; the learner's message is kept in the
    /// thread.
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
    answering_as(CHAT_SKILL, store, tutor, g, activity)
}

/// [`answering`] for another skill: its own switch, and the provider of its slot or, without
/// one, the provider of the conversation.
pub(super) fn answering_as(
    skill: SkillId,
    store: &AppStore,
    tutor: &TutorState,
    g: &Inner,
    activity: Activity,
) -> Result<Result<Provider, &'static str>, CommandError> {
    if let Err(b) = authorize(skill, activity) {
        return Ok(Err(codes::blocked(&b)));
    }
    let off = store.with(skills_off)?;
    if off.iter().any(|s| s == skill.as_str()) {
        return Ok(Err("skill_off"));
    }
    let own = g.bound(slot_for(skill, false));
    let Some(p) = own.or_else(|| g.bound(slot_for(CHAT_SKILL, false))) else {
        return Ok(Err("needs_model"));
    };
    Ok(match tutor.effective(p) {
        Ok(p) if g.key_missing(&p) => Err("missing_key"),
        other => other,
    })
}

/// Seals exactly the request the host has just prepared ([`seal`]) and gives the adapter that
/// sends it.
pub(super) fn seal_request(
    store: &AppStore,
    tutor: &TutorState,
    g: &Inner,
    prepared: PreparedRequest,
    provider: &str,
) -> Result<(ApprovedRequest, Box<dyn Adapter>), CommandError> {
    let (approved, sent, key) = seal(tutor, g, prepared, provider)?;
    let inner = adapter_to(approved.destination().clone(), key, &tutor.spare)
        .map_err(CommandError::tutor)?;
    let adapter = Box::new(Noting {
        inner,
        tutor: tutor.clone(),
        store: store.clone(),
        sent,
    });
    Ok((approved, adapter))
}

/// Seals exactly the request the host has just prepared, when its destination is still the
/// profile's. With it come the stored profile and the key.
pub(super) fn seal(
    tutor: &TutorState,
    g: &Inner,
    prepared: PreparedRequest,
    provider: &str,
) -> Result<(ApprovedRequest, Provider, Option<Secret>), CommandError> {
    let digest = prepared.digest().to_owned();
    let approved = approve(prepared, &Approval { digest })
        .map_err(|e| CommandError::tutor(codes::consent(&e)))?;
    let stored = g
        .provider(provider)
        .ok_or_else(|| CommandError::tutor("consent_destination_changed"))?;
    let p = tutor.effective(stored).map_err(CommandError::tutor)?;
    // A request carries the learner's effort or none at all, never another one.
    let current = match approved.destination().effort {
        Some(_) => p.chosen(),
        None => p.destination(),
    };
    if &current != approved.destination() {
        return Err(CommandError::tutor("consent_destination_changed"));
    }
    // Every request passes here; the commands say it earlier, as a reply of their own.
    if g.key_missing(&p) {
        return Err(CommandError::tutor("missing_key"));
    }
    Ok((approved, stored.clone(), g.key_for(&p)))
}

/// What the tutor is told about the learner, from this thread's review memory. A memory
/// that cannot be read costs the note, not the message.
pub(super) fn remembered(store: &AppStore, thread: &str) -> Option<LearnerNote> {
    // More than a note holds: entries that read the same are said once.
    match store.with(|s| s.thread_memory(thread, 2 * MAX_NOTES)) {
        Ok(m) => LearnerNote {
            missed: m
                .missed
                .into_iter()
                .map(|m| MissedNote {
                    name: m.name,
                    question: m.question,
                    answer: m.answer,
                    why: m.why,
                })
                .collect(),
            holds: m.holds,
        }
        .cleaned(),
        Err(e) => {
            eprintln!("atlas-desktop: learner note not built error={}", e.code);
            None
        }
    }
}

/// What the host itself adds to a request: the note about the learner and the summary of the
/// turns the model does not see. The same for a program that is only started ahead.
pub(super) fn fill_from_store(store: &AppStore, request: &mut ChatRequest) {
    request.learner = remembered(store, &request.thread_id);
    recap::attach_stored(store, request);
}

/// Checks a message, prepares its request and makes it ready to be sent.
fn prepare(
    store: &AppStore,
    tutor: &TutorState,
    mut request: ChatRequest,
) -> Result<Step, CommandError> {
    if check_id(&request.request_id).is_err() || request.request_id.len() > MAX_REQUEST_ID_BYTES {
        return Err(CommandError::tutor("bad_request_id"));
    }
    request.check().map_err(refused)?;
    let mut g = match tutor.loaded(store) {
        Ok(g) => g,
        Err(e) => {
            keep_question(store, &request);
            return Err(e);
        }
    };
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
    let step = compose(store, tutor, &mut g, activity, &mut request);
    if !matches!(step, Ok(Step::Send(_))) {
        keep_question(store, &request);
    }
    step
}

/// What the learner wrote is never lost: a message nothing could send is stored too, and
/// Retry finds it there. A failed write leaves the reason for the refusal as the answer.
fn keep_question(store: &AppStore, request: &ChatRequest) {
    if let Err(e) = store.with(|s| store_question(s, request)) {
        eprintln!("atlas-desktop: refused message not stored error={}", e.code);
    }
}

/// Chooses who answers and prepares the request.
fn compose(
    store: &AppStore,
    tutor: &TutorState,
    g: &mut Inner,
    activity: Activity,
    request: &mut ChatRequest,
) -> Result<Step, CommandError> {
    let p = match answering(store, tutor, g, activity)? {
        Ok(p) => p,
        Err(code) => return Ok(unavailable(code)),
    };
    fill_from_store(store, request);
    let prepared = match prepare_chat(request, activity, p.chosen()) {
        Ok(prepared) => prepared,
        Err(ChatRequestError::Prepare(e)) => return Ok(unavailable(codes::prepare(&e))),
        Err(e) => return Err(refused(e)),
    };
    launch(store, tutor, g, prepared, request.clone(), &p)
}

/// Seals the request, stores the learner's message and registers the request as running.
fn launch(
    store: &AppStore,
    tutor: &TutorState,
    g: &mut Inner,
    prepared: PreparedRequest,
    request: ChatRequest,
    provider: &Provider,
) -> Result<Step, CommandError> {
    let summary = ContextSummary::new(&request, &prepared, &provider.label);
    let (approved, adapter) = seal_request(store, tutor, g, prepared, &provider.id)?;
    let question = store.with(|s| store_question(s, &request))?;
    // What the learner asks now comes first; the summary is made after the reply to it.
    if let Some(c) = g.recapping.get(&request.thread_id) {
        c.cancel();
    }
    let cancel = Cancel::new();
    g.running.insert(request.request_id.clone(), cancel.clone());
    g.answering.insert(request.thread_id.clone());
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

fn attached(m: &Message) -> Option<serde_json::Value> {
    m.attachment.as_ref()?.get("attachment").cloned()
}

/// Stores the learner's message. A message sent again after a reply that never came or
/// stopped early is the same message: it is not stored twice. The same words with another
/// attachment are a new one.
fn store_question(s: &mut Store, r: &ChatRequest) -> Result<Message, StoreError> {
    let last = s
        .messages(&r.thread_id)?
        .into_iter()
        .rev()
        .find(|m| !(m.kind == MessageKind::Tutor && m.status == MessageStatus::Interrupted));
    if let Some(m) = last
        && m.kind == MessageKind::Learner
        && m.body == r.message
        && attached(&m) == r.attachment.as_ref().map(|a| json!(a))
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
            Ok(ChatEvent::Restart { .. }) => {
                text.clear();
                visuals.clear();
            }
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
        if matches!(
            e,
            ChatEvent::Delta { .. } | ChatEvent::Visual { .. } | ChatEvent::Restart { .. }
        ) {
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
    let complete = run.code == "valid" && !cancel.is_cancelled();
    let (s, t) = (store.clone(), tutor.clone());
    let (id, thread) = (request.request_id.clone(), request.thread_id.clone());
    let reply = blocking(move || {
        flusher.stop();
        tutor.lock_plain().session.record(run.record.clone());
        if let Err(e) = store.with(|s| s.meter_insert(&meter_row(&run.record, run.code), now())) {
            eprintln!("atlas-desktop: meter row not stored error={}", e.code);
        }
        let answer = store.with(|s| store_answer(s, &request, &run));
        {
            let mut g = tutor.lock_plain();
            g.running.remove(&request.request_id);
            g.answering.remove(&request.thread_id);
        }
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
    .await;
    if complete && matches!(reply, Ok(ChatReply::Finished { stored: true, .. })) {
        recap::start(s, t, &id, thread);
    }
    reply
}

fn refused(e: ChatRequestError) -> CommandError {
    match e {
        ChatRequestError::Invalid { field, reason } => CommandError::invalid(field, reason),
        ChatRequestError::Prepare(e) => CommandError::tutor(codes::prepare(&e)),
    }
}

/// Sends a chat message at once, or says why nothing can answer. Events go to `on_event`
/// only when the request is sent; the last one is `done` or `error`.
#[tauri::command]
pub async fn chat_send(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ChatRequest,
    on_event: Channel<ChatEvent>,
) -> Result<ChatReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let (s, t) = (store.clone(), tutor.clone());
    let r = match blocking(move || prepare(&s, &t, request)).await {
        Ok(Step::Reply(r)) => Ok(r),
        Ok(Step::Send(ready)) => finish(store, tutor, *ready, on_event).await,
        Err(e) => Err(e),
    };
    logged("chat_send", r)
}

/// Stops a running reply at once (the connection is closed, a CLI's process group killed;
/// the text so far stays).
#[tauri::command]
pub async fn chat_cancel(
    tutor: State<'_, TutorState>,
    request: RequestRef,
) -> Result<(), CommandError> {
    if let Some(c) = tutor.lock_plain().running.get(&request.request_id) {
        c.cancel();
    }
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

    #[test]
    fn restart_clears_flushed_text_and_visuals_and_writes_empty_state() {
        use atlas_tutor::chat::VisualBlock;
        let (tx, rx) = channel();
        let (seen, written) = channel();
        let every = Duration::from_millis(40);
        let t = std::thread::spawn(move || {
            flush_loop(&rx, every, |text, visuals| {
                seen.send((text.to_owned(), visuals.len())).unwrap()
            });
        });
        let limit = Duration::from_secs(5);
        tx.send(delta(1, "abandoned")).unwrap();
        tx.send(ChatEvent::Visual {
            seq: 2,
            visual: PlacedVisual {
                at: 9,
                block: VisualBlock::Svg {
                    title: "T".into(),
                    svg: "<svg viewBox='0 0 1 1'/>".into(),
                },
            },
        })
        .unwrap();
        assert_eq!(
            written.recv_timeout(limit).unwrap(),
            ("abandoned".into(), 1)
        );
        // Restart clears both text and visuals and schedules a write even when nothing follows.
        tx.send(ChatEvent::Restart { seq: 3 }).unwrap();
        assert_eq!(written.recv_timeout(limit).unwrap(), (String::new(), 0));
        // A second reply after Restart writes only the new text.
        tx.send(delta(4, "fresh")).unwrap();
        assert_eq!(written.recv_timeout(limit).unwrap(), ("fresh".into(), 0));
        drop(tx);
        t.join().unwrap();
    }
}
