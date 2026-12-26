//! The two model requests about where things are kept (D-118, D-121): `topic_label` names a
//! topic of the learner once, after its first complete reply; `goal_draft` drafts the route
//! to a goal, which the learner sees before `goal_save` keeps it.
//!
//! Both take the path of the chat: the same activity check, switch, sealing, meter and
//! request log, and they are sent at once (D-115). A reply is used only when all of it
//! passes the checks of atlas-tutor; a bad one leaves nothing.

use atlas_core::goals::GoalDraft;
use atlas_core::model::check_id;
use atlas_core::places::Subject;
use atlas_store::{Label, LabelSkip};
use atlas_tutor::adapters::{Adapter, Cancel, goal_run, label_run};
use atlas_tutor::consent::{ApprovedRequest, PreparedRequest};
use atlas_tutor::places::{
    GOAL_SKILL, GoalRequest, LabelRequest, PlacesError, TopicLabel, prepare_goal, prepare_label,
};
use atlas_tutor::policy::Activity;
use serde::{Deserialize, Serialize};
use tauri::State;

use super::chat::{MAX_REQUEST_ID_BYTES, answering, answering_as, seal_request, situation};
use super::commands::{RequestRef, blocking, conflict_running, not_found};
use super::practice::meter;
use super::{Inner, Provider, TutorState, codes};
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// `{ request_id, thread_id, ui_locale }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopicLabelRequest {
    /// Request ID chosen by the page.
    pub request_id: String,
    /// The topic.
    pub thread_id: String,
    /// Language of the app.
    pub ui_locale: String,
}

/// `{ request_id, goal, subject, folder_id, ui_locale }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalDraftRequest {
    /// Request ID chosen by the page.
    pub request_id: String,
    /// The goal in the learner's words.
    pub goal: String,
    /// The subject the learner chose.
    pub subject: Option<Subject>,
    /// The folder the plan is for; its subject is that of the plan.
    pub folder_id: Option<String>,
    /// Language of the app.
    pub ui_locale: String,
}

/// What became of a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TopicLabelReply {
    /// The topic is named. These are its title and subject now: the learner's own ones stay.
    Ready {
        /// Title.
        title: String,
        /// Subject.
        subject: Subject,
    },
    /// Nothing was sent, or somebody named the topic meanwhile.
    Skipped {
        /// `built_in`, `labelled`, `no_reply`, `running`, or why no model may answer.
        code: &'static str,
    },
    /// The request was sent and nothing was stored.
    Failed {
        /// Reason code.
        code: &'static str,
    },
}

/// What became of a route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GoalDraftReply {
    /// A checked route. Nothing is stored yet.
    Ready {
        /// The route.
        draft: GoalDraft,
    },
    /// No route.
    Failed {
        /// Reason code.
        code: &'static str,
    },
}

/// A sealed request with what it asks.
pub(super) struct Ready<R> {
    pub(super) request_id: String,
    pub(super) approved: ApprovedRequest,
    pub(super) adapter: Box<dyn Adapter>,
    pub(super) cancel: Cancel,
    pub(super) ask: R,
}

pub(super) fn check_request_id(id: &str, g: &Inner) -> Result<(), CommandError> {
    if check_id(id).is_err() || id.len() > MAX_REQUEST_ID_BYTES {
        return Err(CommandError::tutor("bad_request_id"));
    }
    if g.running.contains_key(id) {
        return Err(conflict_running());
    }
    Ok(())
}

/// Seals the prepared request and registers it as running. The inner error is the code of
/// what the policy or the destination refuses.
pub(super) fn launch<R>(
    store: &AppStore,
    tutor: &TutorState,
    g: &mut Inner,
    p: &Provider,
    request_id: String,
    prepared: Result<PreparedRequest, PlacesError>,
    ask: R,
) -> Result<Result<Ready<R>, &'static str>, CommandError> {
    let prepared = match prepared {
        Ok(prepared) => prepared,
        Err(PlacesError::Prepare(e)) => return Ok(Err(codes::prepare(&e))),
        Err(PlacesError::Invalid { field, reason }) => {
            return Err(CommandError::invalid(field, reason));
        }
    };
    let (approved, adapter) = seal_request(store, tutor, g, prepared, &p.id)?;
    let cancel = Cancel::new();
    g.running.insert(request_id.clone(), cancel.clone());
    Ok(Ok(Ready {
        request_id,
        approved,
        adapter,
        cancel,
        ask,
    }))
}

// ---------------------------------------------------------------- the name of a topic

fn skip_code(skip: LabelSkip) -> &'static str {
    match skip {
        LabelSkip::BuiltIn => "built_in",
        LabelSkip::Labelled => "labelled",
        LabelSkip::NoReply => "no_reply",
    }
}

fn start_label(
    store: &AppStore,
    tutor: &TutorState,
    r: TopicLabelRequest,
) -> Result<Result<Ready<LabelRequest>, &'static str>, CommandError> {
    let mut g = tutor.loaded(store)?;
    check_request_id(&r.request_id, &g)?;
    let (_, activity) = situation(store, &r.thread_id)?;
    let source = match store.with(|s| s.label_source(&r.thread_id))? {
        Ok(source) => source,
        Err(skip) => return Ok(Err(skip_code(skip))),
    };
    if g.labelling.contains(&r.thread_id) {
        return Ok(Err("running"));
    }
    let p = match answering(store, tutor, &g, activity)? {
        Ok(p) => p,
        Err(code) => return Ok(Err(code)),
    };
    let ask = LabelRequest {
        thread_id: r.thread_id,
        question: source.question,
        reply: source.reply,
        ui_locale: r.ui_locale,
    };
    let prepared = prepare_label(&r.request_id, activity, &ask, p.destination());
    let thread = ask.thread_id.clone();
    let ready = launch(store, tutor, &mut g, &p, r.request_id, prepared, ask)?;
    if ready.is_ok() {
        g.labelling.insert(thread);
    }
    Ok(ready)
}

fn store_label(
    store: &AppStore,
    thread: &str,
    label: TopicLabel,
) -> Result<TopicLabelReply, CommandError> {
    let label = Label {
        title: label.title,
        subject: label.subject,
        words: label.words,
    };
    let stored = store.with(|s| s.label_store(thread, &label, now()))?;
    Ok(match stored {
        Ok(row) => TopicLabelReply::Ready {
            title: row.title,
            subject: row.subject.unwrap_or(label.subject),
        },
        Err(skip) => TopicLabelReply::Skipped {
            code: skip_code(skip),
        },
    })
}

async fn finish_label(
    store: AppStore,
    tutor: TutorState,
    ready: Ready<LabelRequest>,
) -> Result<TopicLabelReply, CommandError> {
    let Ready {
        request_id,
        approved,
        adapter,
        cancel,
        ask,
    } = ready;
    let run = label_run(adapter.as_ref(), &approved, &ask, &cancel).await;
    blocking(move || {
        meter(&store, &tutor, run.code, &run.attempts);
        let reply = match run.value {
            // Cancel may come after the reply was complete: then nothing is kept either.
            _ if cancel.is_cancelled() => Ok(TopicLabelReply::Failed { code: "cancelled" }),
            Some(label) => store_label(&store, &ask.thread_id, label),
            None => Ok(TopicLabelReply::Failed { code: run.code }),
        };
        // Released last: closing the app waits for this before it ends the store.
        let mut g = tutor.lock_plain();
        g.labelling.remove(&ask.thread_id);
        g.running.remove(&request_id);
        reply
    })
    .await
}

/// Names a topic of the learner, once. `chat_cancel` stops it.
#[tauri::command]
pub async fn topic_label(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: TopicLabelRequest,
) -> Result<TopicLabelReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let (s, t) = (store.clone(), tutor.clone());
    let r = match blocking(move || start_label(&s, &t, request)).await {
        Ok(Ok(ready)) => finish_label(store, tutor, ready).await,
        Ok(Err(code)) => Ok(TopicLabelReply::Skipped { code }),
        Err(e) => Err(e),
    };
    logged("topic_label", r)
}

// ---------------------------------------------------------------- the route to a goal

fn start_goal(
    store: &AppStore,
    tutor: &TutorState,
    r: GoalDraftRequest,
) -> Result<Result<Ready<GoalRequest>, &'static str>, CommandError> {
    let mut g = tutor.loaded(store)?;
    check_request_id(&r.request_id, &g)?;
    let subject = match &r.folder_id {
        None => r.subject,
        Some(id) => {
            let folders = store.with(|s| s.folder_list())?;
            let folder = folders.into_iter().find(|f| &f.id == id);
            Some(folder.ok_or_else(|| not_found("folder"))?.subject)
        }
    };
    // A plan belongs to no topic: like a pack draft it is made outside of any task.
    let activity = Activity::Browsing;
    let p = match answering_as(GOAL_SKILL, store, tutor, &g, activity)? {
        Ok(p) => p,
        Err(code) => return Ok(Err(code)),
    };
    let ask = GoalRequest {
        goal: r.goal,
        subject,
        ui_locale: r.ui_locale,
    };
    let prepared = prepare_goal(&r.request_id, activity, &ask, p.destination());
    launch(store, tutor, &mut g, &p, r.request_id, prepared, ask)
}

async fn finish_goal(
    store: AppStore,
    tutor: TutorState,
    ready: Ready<GoalRequest>,
) -> Result<GoalDraftReply, CommandError> {
    let Ready {
        request_id,
        approved,
        adapter,
        cancel,
        ask,
    } = ready;
    let run = goal_run(adapter.as_ref(), &approved, &ask, &cancel).await;
    blocking(move || {
        meter(&store, &tutor, run.code, &run.attempts);
        tutor.lock_plain().running.remove(&request_id);
        Ok(match run.value {
            _ if cancel.is_cancelled() => GoalDraftReply::Failed { code: "cancelled" },
            Some(draft) => GoalDraftReply::Ready { draft },
            None => GoalDraftReply::Failed { code: run.code },
        })
    })
    .await
}

/// Drafts the route to a goal. Nothing is stored.
#[tauri::command]
pub async fn goal_draft(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: GoalDraftRequest,
) -> Result<GoalDraftReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let (s, t) = (store.clone(), tutor.clone());
    let r = match blocking(move || start_goal(&s, &t, request)).await {
        Ok(Ok(ready)) => finish_goal(store, tutor, ready).await,
        Ok(Err(code)) => Ok(GoalDraftReply::Failed { code }),
        Err(e) => Err(e),
    };
    logged("goal_draft", r)
}

/// Stops a route that is being drafted.
#[tauri::command]
pub async fn goal_draft_cancel(
    tutor: State<'_, TutorState>,
    request: RequestRef,
) -> Result<(), CommandError> {
    if let Some(c) = tutor.lock_plain().running.get(&request.request_id) {
        c.cancel();
    }
    logged("goal_draft_cancel", Ok(()))
}
