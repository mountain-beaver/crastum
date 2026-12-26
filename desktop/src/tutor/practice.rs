//! Host commands of "Check understanding" (D-103): `practice_from_thread` turns the last
//! turns of a topic into 1 to 3 tasks, `practice_grade_rubric` asks for feedback on an answer
//! in the learner's own words, and `practice_begin` opens a core task.
//!
//! Both requests take the path of the chat: the same activity check, switch and active
//! provider, and they are sent at once (D-115). The conversation is read from the store, never from the page. Core
//! tasks are saved as a generated pack and graded by atlas-core; feedback is a model's
//! opinion, returned to the page and stored nowhere.

use atlas_core::model::check_id;
use atlas_store::{AsideKey, MessageKind, SessionOpened, Store, StoreError};
use atlas_tutor::adapters::{Adapter, Cancel, DraftAttempt, practice_run, rubric_run};
use atlas_tutor::chat::{ChatHistoryTurn, ChatRole};
use atlas_tutor::consent::ApprovedRequest;
use atlas_tutor::meter::OutcomeKind;
use atlas_tutor::policy::authorize;
use atlas_tutor::practice::{
    MAX_EARLIER, MAX_MISSED, PRACTICE_SKILL, Practice, PracticeError, PracticeRequest,
    RubricRequest, earlier_questions, prepare_practice, prepare_rubric, unchecked_points,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::State;

use super::chat::{MAX_REQUEST_ID_BYTES, answering, remembered, seal_request, situation};
use super::commands::{blocking, conflict_running};
use super::{TutorState, codes, meter_row, new_pack_id};
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// `{ request_id, thread_id, count, ask? }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeAsk {
    /// Request ID chosen by the page.
    pub request_id: String,
    /// The topic.
    pub thread_id: String,
    /// Tasks asked for, 1 to 3.
    pub count: u8,
    /// The learner's own words, when they asked for a task.
    #[serde(default)]
    pub ask: Option<String>,
}

/// `{ request_id, thread_id, prompt, key_points, learner_answer }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubricAsk {
    /// Request ID chosen by the page.
    pub request_id: String,
    /// The topic.
    pub thread_id: String,
    /// The task.
    pub prompt: String,
    /// What a full answer mentions.
    pub key_points: Vec<String>,
    /// The learner's answer.
    pub learner_answer: String,
}

/// `{ thread_id, session_id, pack_id, pack_rev, task_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeBegin {
    /// The topic.
    pub thread_id: String,
    /// Session ID chosen by the page (idempotent).
    pub session_id: String,
    /// The practice's pack.
    pub pack_id: String,
    /// Its revision.
    pub pack_rev: u32,
    /// The task.
    pub task_id: String,
}

/// What became of a request.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum PracticeReply {
    /// No model may or can answer. Nothing was sent.
    Unavailable {
        /// Reason code.
        code: &'static str,
    },
    /// The request was sent and has ended.
    Finished {
        /// `valid`, or why there is no value.
        code: &'static str,
        /// The practice or the feedback; null when none passed its checks.
        value: Value,
    },
}

/// What a request asks for.
enum Ask {
    /// Tasks from the conversation.
    Tasks(PracticeRequest),
    /// Feedback on an answer.
    Rubric(RubricRequest),
}

impl Ask {
    fn thread(&self) -> &str {
        match self {
            Ask::Tasks(r) => &r.thread_id,
            Ask::Rubric(r) => &r.thread_id,
        }
    }
}

struct Ready {
    request_id: String,
    approved: ApprovedRequest,
    adapter: Box<dyn Adapter>,
    cancel: Cancel,
    ask: Ask,
}

enum Step {
    Reply(PracticeReply),
    Send(Box<Ready>),
}

fn unavailable(code: &'static str) -> Step {
    Step::Reply(PracticeReply::Unavailable { code })
}

/// Prepares a request and makes it ready to be sent. `make` builds what is asked from the
/// topic as the store has it, or names why there is nothing to ask.
fn prepare(
    store: &AppStore,
    tutor: &TutorState,
    request_id: String,
    thread: &str,
    make: impl FnOnce(&atlas_store::ThreadDetail) -> Result<Ask, &'static str>,
) -> Result<Step, CommandError> {
    if check_id(&request_id).is_err() || request_id.len() > MAX_REQUEST_ID_BYTES {
        return Err(CommandError::tutor("bad_request_id"));
    }
    let mut g = tutor.loaded(store)?;
    if g.running.contains_key(&request_id) {
        return Err(conflict_running());
    }
    let (detail, activity) = situation(store, thread)?;
    let p = match answering(store, tutor, &g, activity)? {
        Ok(p) => p,
        Err(code) => return Ok(unavailable(code)),
    };
    let ask = match make(&detail) {
        Ok(ask) => ask,
        Err(code) => return Ok(unavailable(code)),
    };
    let destination = p.destination();
    let prepared = match &ask {
        Ask::Tasks(r) => prepare_practice(&request_id, activity, r, destination.clone()),
        Ask::Rubric(r) => prepare_rubric(&request_id, activity, r, destination.clone()),
    };
    let prepared = match prepared {
        Ok(prepared) => prepared,
        Err(PracticeError::Prepare(e)) => return Ok(unavailable(codes::prepare(&e))),
        Err(PracticeError::Invalid { field, reason }) => {
            return Err(CommandError::invalid(field, reason));
        }
    };
    let (approved, adapter) = seal_request(store, tutor, &g, prepared, &p.id)?;
    let cancel = Cancel::new();
    g.running.insert(request_id.clone(), cancel.clone());
    Ok(Step::Send(Box::new(Ready {
        request_id,
        approved,
        adapter,
        cancel,
        ask,
    })))
}

/// The page's view of a practice: the pack by name only, never an answer key.
fn practice_view(p: &Practice) -> Value {
    json!({
        "title": p.title,
        "steps": p.steps,
        "takeaways": p.takeaways,
        "pack": p.pack.as_ref().map(|g| json!({"pack_id": g.record.pack_id, "rev": g.record.rev})),
    })
}

/// Saves the core tasks as a generated pack: an answer to one can then enter Review.
/// A topic deleted meanwhile keeps nothing.
fn save(store: &AppStore, p: &Practice, thread: &str) -> Result<(), CommandError> {
    let Some(g) = &p.pack else { return Ok(()) };
    let record = serde_json::to_string(&g.record).map_err(|_| CommandError::internal())?;
    store
        .with(|s| s.practice_save(&g.pack, &record, thread, now()))
        .map(|_| ())
}

/// Sends a ready request, meters every attempt and keeps the core tasks.
async fn finish(
    store: AppStore,
    tutor: TutorState,
    ready: Ready,
) -> Result<PracticeReply, CommandError> {
    let Ready {
        request_id,
        approved,
        adapter,
        cancel,
        ask,
    } = ready;
    let (code, practice, grade, attempts) = match &ask {
        Ask::Tasks(r) => {
            let run = practice_run(adapter.as_ref(), &approved, r, &cancel).await;
            (run.code, run.value, None, run.attempts)
        }
        Ask::Rubric(r) => {
            let run = rubric_run(adapter.as_ref(), &approved, r, &cancel).await;
            (run.code, None, run.value, run.attempts)
        }
    };
    blocking(move || {
        meter(&store, &tutor, code, &attempts);
        // Cancel may come after the reply was complete: then nothing is kept either.
        let withdrawn = cancel.is_cancelled();
        let (code, practice, grade) = if withdrawn {
            ("cancelled", None, None)
        } else {
            (code, practice, grade)
        };
        let saved = practice
            .as_ref()
            .map_or(Ok(()), |p| save(&store, p, ask.thread()));
        // Released last: closing the app waits for this before it ends the store.
        tutor.lock_plain().running.remove(&request_id);
        saved?;
        let value = match (&practice, &grade) {
            (Some(p), _) => practice_view(p),
            (None, Some(g)) => json!(g),
            (None, None) => Value::Null,
        };
        Ok(PracticeReply::Finished { code, value })
    })
    .await
}

/// Meters every request of a run that ended with `code`.
pub(super) fn meter(
    store: &AppStore,
    tutor: &TutorState,
    code: &'static str,
    attempts: &[DraftAttempt],
) {
    let last = attempts.len().saturating_sub(1);
    for (i, a) in attempts.iter().enumerate() {
        tutor.lock_plain().session.record(a.record.clone());
        let row_code = match a.record.outcome {
            OutcomeKind::Valid => "valid",
            OutcomeKind::Invalid => "invalid_output",
            // The run is still valid when what came before a stopped repair could be used.
            _ if i == last && code == "valid" => a.stopped.unwrap_or("invalid_output"),
            // Only the last request can have been stopped.
            _ if i == last => code,
            _ => "invalid_output",
        };
        let row = meter_row(&a.record, row_code);
        if let Err(e) = store.with(|s| s.meter_insert(&row, now())) {
            eprintln!("atlas-desktop: meter row not stored error={}", e.code);
        }
    }
}

/// The conversation as the model needs it: what the learner and the tutor wrote.
fn turns_of(d: &atlas_store::ThreadDetail) -> Vec<ChatHistoryTurn> {
    d.messages
        .iter()
        .filter(|m| !m.body.trim().is_empty())
        .filter_map(|m| {
            let role = match m.kind {
                MessageKind::Learner => ChatRole::Learner,
                MessageKind::Tutor => ChatRole::Tutor,
                _ => return None,
            };
            Some(ChatHistoryTurn {
                role,
                text: m.body.clone(),
            })
        })
        .collect()
}

/// What earlier checks of the topic asked (D-133). Questions that cannot be read cost the
/// list, not the check.
fn asked_before(store: &AppStore, thread: &str) -> Vec<String> {
    match store.with(|s| s.practice_questions(thread, MAX_EARLIER)) {
        Ok(questions) => earlier_questions(questions),
        Err(e) => {
            eprintln!("atlas-desktop: earlier questions not read error={}", e.code);
            Vec::new()
        }
    }
}

/// The points of the last check that no task has proved (D-134). An answer in the learner's
/// own words proves nothing: only `solved` does. A missed one comes back in the review and
/// is sent as a miss.
fn unchecked_before(store: &AppStore, thread: &str) -> Vec<String> {
    let kept = match store.with(|s| s.thread_aside_get(thread, AsideKey::Points)) {
        Ok(kept) => kept.unwrap_or_default(),
        Err(e) => {
            eprintln!("atlas-desktop: points not read error={}", e.code);
            return Vec::new();
        }
    };
    let open = |p: &&Value| matches!(p["state"].as_str(), Some("open" | "compared"));
    let texts = kept.as_array().into_iter().flatten().filter(open);
    unchecked_points(texts.filter_map(|p| p["text"].as_str().map(str::to_owned)))
}

async fn run(
    store: AppStore,
    tutor: TutorState,
    step: impl FnOnce(&AppStore, &TutorState) -> Result<Step, CommandError> + Send + 'static,
) -> Result<PracticeReply, CommandError> {
    let (s, t) = (store.clone(), tutor.clone());
    match blocking(move || step(&s, &t)).await? {
        Step::Reply(r) => Ok(r),
        Step::Send(ready) => finish(store, tutor, *ready).await,
    }
}

/// 1 to 3 short tasks on the last turns of a topic, or why there are none. `chat_cancel`
/// stops it.
#[tauri::command]
pub async fn practice_from_thread(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: PracticeAsk,
) -> Result<PracticeReply, CommandError> {
    let r = run(store.inner().clone(), tutor.inner().clone(), move |s, t| {
        let thread = request.thread_id.clone();
        let earlier = asked_before(s, &thread);
        let unchecked = unchecked_before(s, &thread);
        let mut missed = remembered(s, &thread).map_or_else(Vec::new, |note| note.missed);
        missed.truncate(MAX_MISSED);
        let make = move |d: &atlas_store::ThreadDetail| {
            let turns = turns_of(d);
            if !turns.iter().any(|t| t.role == ChatRole::Tutor) {
                return Err("practice_no_conversation");
            }
            Ok(Ask::Tasks(PracticeRequest {
                thread_id: request.thread_id,
                pack_id: new_pack_id(),
                topic_title: d.thread.title.clone(),
                count: request.count,
                turns,
                ask: request.ask,
                earlier,
                missed,
                unchecked,
            }))
        };
        prepare(s, t, request.request_id, &thread, make)
    })
    .await;
    logged("practice_from_thread", r)
}

/// A model's feedback on an answer in the learner's own words. Never evidence: nothing of it
/// is stored.
#[tauri::command]
pub async fn practice_grade_rubric(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: RubricAsk,
) -> Result<PracticeReply, CommandError> {
    let r = run(store.inner().clone(), tutor.inner().clone(), move |s, t| {
        let ask = Ask::Rubric(RubricRequest {
            thread_id: request.thread_id.clone(),
            prompt: request.prompt,
            key_points: request.key_points,
            learner_answer: request.learner_answer,
        });
        prepare(s, t, request.request_id, &request.thread_id, |_| Ok(ask))
    })
    .await;
    logged("practice_grade_rubric", r)
}

/// Opens a guided session on a core task of a practice, beside the topic's own task: an
/// unfinished practice never locks the chat, and never lifts the lock of a solo task.
pub fn begin(store: &AppStore, r: &PracticeBegin) -> Result<SessionOpened, CommandError> {
    let (_, activity) = situation(store, &r.thread_id)?;
    authorize(PRACTICE_SKILL, activity).map_err(|b| CommandError::tutor(codes::blocked(&b)))?;
    store.with(|s: &mut Store| {
        let (_, row) = s.generated_get(&r.pack_id)?;
        if row.rev != r.pack_rev {
            return Err(StoreError::NotFound { what: "pack" });
        }
        s.session_begin_aside(
            &r.thread_id,
            &r.session_id,
            (&r.pack_id, r.pack_rev),
            &r.task_id,
            now(),
        )
    })
}

/// See [`begin`].
#[tauri::command]
pub async fn practice_begin(
    store: State<'_, AppStore>,
    request: PracticeBegin,
) -> Result<SessionOpened, CommandError> {
    let store = store.inner().clone();
    let r = blocking(move || begin(&store, &request)).await;
    logged("practice_begin", r)
}
