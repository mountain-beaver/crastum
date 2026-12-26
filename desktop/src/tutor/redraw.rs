//! `chat_redraw`: the learner says what is wrong with one drawing of a reply and a model draws
//! it anew (stage 5 of `docs/mvp-v2/ideas/PLAN.md`). One request for one press, sent at once
//! (D-115). The first drawing always stays; a failed request changes nothing.

use atlas_store::{Message, MessageKind, MessageStatus, StoreError};
use atlas_tutor::adapters::redraw_run;
use atlas_tutor::chat::VisualBlock;
use atlas_tutor::chat::redraw::{RedrawReason, RedrawRequest, prepare_redraw};
use atlas_tutor::chat::visual::PlacedVisual;
use atlas_tutor::places::PlacesError;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::State;

use super::TutorState;
use super::chat::{answering, situation};
use super::commands::{blocking, not_found};
use super::places::{Ready, check_request_id, launch};
use super::practice::meter;
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// `{ request_id, thread_id, message_id, index, reason }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatRedrawRequest {
    /// Request ID chosen by the page.
    pub request_id: String,
    /// The topic.
    pub thread_id: String,
    /// The reply.
    pub message_id: String,
    /// Place of the drawing in the stored `visuals`.
    pub index: usize,
    /// What is wrong with it.
    pub reason: RedrawReason,
}

/// What became of a drawing.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ChatRedrawReply {
    /// The reply as it is stored now, with the new drawing.
    Ready {
        /// The reply.
        message: Box<Message>,
    },
    /// Nothing was changed.
    Failed {
        /// Reason code.
        code: &'static str,
    },
}

/// A drawing that is being made.
struct Drawing {
    message: String,
    index: usize,
    ask: RedrawRequest,
}

/// The drawing the learner sees at that place: the latest one made anew, else the first.
fn drawing_at(m: &Message, index: usize) -> Option<PlacedVisual> {
    let about = m.attachment.as_ref()?;
    let first = about.get("visuals")?.get(index)?;
    let mut placed: PlacedVisual = serde_json::from_value(first.clone()).ok()?;
    let anew = about.get("redraws").and_then(|r| r.get(index.to_string()));
    if let Some(block) = anew.and_then(|r| r.get("block"))
        && let Ok(block) = serde_json::from_value(block.clone())
    {
        placed.block = block;
    }
    Some(placed)
}

fn start(
    store: &AppStore,
    tutor: &TutorState,
    r: ChatRedrawRequest,
) -> Result<Result<Ready<Drawing>, &'static str>, CommandError> {
    let mut g = tutor.loaded(store)?;
    check_request_id(&r.request_id, &g)?;
    let (detail, activity) = situation(store, &r.thread_id)?;
    let message = detail.messages.into_iter().find(|m| m.id == r.message_id);
    let message = message
        .filter(|m| m.kind == MessageKind::Tutor && m.status == MessageStatus::Complete)
        .ok_or_else(|| not_found("message"))?;
    let placed = drawing_at(&message, r.index)
        .filter(|v| !matches!(v.block, VisualBlock::SceneUpdate { .. }))
        .ok_or_else(|| not_found("visual"))?;
    let place = (r.message_id.clone(), r.index);
    if g.redrawing.contains(&place) {
        return Ok(Err("running"));
    }
    let p = match answering(store, tutor, &g, activity)? {
        Ok(p) => p,
        Err(code) => return Ok(Err(code)),
    };
    let ask = RedrawRequest {
        thread_id: r.thread_id,
        reply: message.body,
        at: placed.at,
        block: placed.block,
        reason: r.reason,
    };
    let prepared = prepare_redraw(&r.request_id, activity, &ask, p.destination());
    let prepared = prepared.map_err(PlacesError::Prepare);
    let drawing = Drawing {
        message: r.message_id,
        index: r.index,
        ask,
    };
    let ready = launch(store, tutor, &mut g, &p, r.request_id, prepared, drawing)?;
    if ready.is_ok() {
        g.redrawing.insert(place);
    }
    Ok(ready)
}

fn keep(
    store: &AppStore,
    d: &Drawing,
    block: &VisualBlock,
) -> Result<ChatRedrawReply, CommandError> {
    let value: Value = json!({ "block": block, "reason": d.ask.reason });
    let thread = &d.ask.thread_id;
    let saved = store.with(|s| {
        let saved = s.message_redraw_save(thread, &d.message, d.index, &value, now());
        Ok::<_, StoreError>(saved)
    })?;
    match saved {
        Ok(message) => Ok(ChatRedrawReply::Ready {
            message: Box::new(message),
        }),
        // The reply has no room for this drawing beside its others.
        Err(StoreError::Invalid { .. }) => Ok(ChatRedrawReply::Failed {
            code: "invalid_output",
        }),
        Err(e) => Err(e.into()),
    }
}

async fn finish(
    store: AppStore,
    tutor: TutorState,
    ready: Ready<Drawing>,
) -> Result<ChatRedrawReply, CommandError> {
    let Ready {
        request_id,
        approved,
        adapter,
        cancel,
        ask: drawing,
    } = ready;
    let run = redraw_run(adapter.as_ref(), &approved, &drawing.ask, &cancel).await;
    blocking(move || {
        meter(&store, &tutor, run.code, &run.attempts);
        let reply = match run.value {
            // Stop may come after the drawing was complete: then nothing is kept either.
            _ if cancel.is_cancelled() => Ok(ChatRedrawReply::Failed { code: "cancelled" }),
            Some(block) => keep(&store, &drawing, &block),
            None => Ok(ChatRedrawReply::Failed { code: run.code }),
        };
        // Released last: closing the app waits for this before it ends the store.
        let mut g = tutor.lock_plain();
        g.redrawing.remove(&(drawing.message, drawing.index));
        g.running.remove(&request_id);
        reply
    })
    .await
}

/// Draws one drawing of a stored reply anew. `chat_cancel` stops it.
#[tauri::command]
pub async fn chat_redraw(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ChatRedrawRequest,
) -> Result<ChatRedrawReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let (s, t) = (store.clone(), tutor.clone());
    let r = match blocking(move || start(&s, &t, request)).await {
        Ok(Ok(ready)) => finish(store, tutor, ready).await,
        Ok(Err(code)) => Ok(ChatRedrawReply::Failed { code }),
        Err(e) => Err(e),
    };
    logged("chat_redraw", r)
}
