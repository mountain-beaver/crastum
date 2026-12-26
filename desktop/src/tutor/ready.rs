//! Claude Code started while the learner types, so the first words come sooner. The learner
//! turns it on in Settings; it is off by default, because the program contacts Anthropic when
//! it starts, before anything was sent. It is told how to answer, and no word of the message.

use atlas_tutor::chat::{ChatRequest, prepare_chat};
use atlas_tutor::consent::ProviderKind;
use serde::Deserialize;
use tauri::State;

use super::chat::{answering, fill_from_store, seal, situation};
use super::commands::{blocking, reconfiguring};
use super::{KEY_CLAUDE_READY, TutorState, program_adapter};
use crate::commands::{CommandError, logged};
use crate::store::AppStore;

/// `{ enabled }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaudeReadySetRequest {
    /// Start Claude Code while the learner types.
    pub enabled: bool,
}

/// Turns the early start on or off. Off also ends a program that is waiting.
#[tauri::command]
pub async fn tutor_claude_ready_set(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ClaudeReadySetRequest,
) -> Result<bool, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = reconfiguring(tutor.spare.clone(), move || {
        let mut g = tutor.loaded(&store)?;
        let before = std::mem::replace(&mut g.claude_ready, request.enabled);
        if let Err(e) = g.persist(&store, KEY_CLAUDE_READY) {
            g.claude_ready = before;
            return Err(e);
        }
        Ok(request.enabled)
    })
    .await;
    logged("tutor_claude_ready_set", r)
}

/// The learner is typing a message: `request` is the one that would be sent now. When it would
/// go to Claude Code and the learner turned this on, the program is started and waits. Whatever
/// stands in the way is said when the message is sent, not here.
#[tauri::command]
pub async fn chat_ready(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ChatRequest,
) -> Result<(), CommandError> {
    let (store, t) = (store.inner().clone(), tutor.inner().clone());
    let start = blocking(move || {
        let g = t.loaded(&store)?;
        if !g.claude_ready || request.check().is_err() {
            return Ok(None);
        }
        let (_, activity) = situation(&store, &request.thread_id)?;
        let p = match answering(&store, &t, &g, activity)? {
            Ok(p) if p.kind == ProviderKind::ClaudeCli => p,
            _ => return Ok(None),
        };
        let mut request = request;
        fill_from_store(&store, &mut request);
        let Ok(prepared) = prepare_chat(&request, activity, p.chosen()) else {
            return Ok(None);
        };
        let (approved, _, key) = seal(&t, &g, prepared, &p.id)?;
        let adapter =
            program_adapter(approved.destination().clone(), key).map_err(CommandError::tutor)?;
        // `g` is still held: a change after this keeps the program out.
        Ok(Some((adapter.with_spare(t.spare.clone()), approved)))
    })
    .await;
    if let Ok(Some((adapter, approved))) = start {
        // A program that does not start says so when it is asked. One whose settings changed
        // meanwhile (turned off, another key, no provider) ends instead of waiting.
        let _ = adapter.make_ready(&approved).await;
    }
    Ok(())
}
