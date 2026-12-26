//! The summary of a long topic (D-132 d): made after a complete reply, kept on this device,
//! given to the model that answers next. The page is not asked and not told: a summary that
//! fails or is stopped costs nothing but itself, the conversation goes on as without one.

use atlas_store::{AsideKey, MessageKind, StoreError};
use atlas_tutor::adapters::recap_run;
use atlas_tutor::chat::recap::{
    RECENT_TURNS, RecapRequest, StoredRecap, StoredTurn, attach, due, prepare_recap,
};
use atlas_tutor::chat::{ChatRequest, ChatRole, MAX_HISTORY_TURNS, history_left_out};
use atlas_tutor::places::PlacesError;

use super::chat::{answering, situation};
use super::commands::blocking;
use super::places::{Ready, launch};
use super::practice::meter;
use super::{TutorState, places};
use crate::commands::CommandError;
use crate::store::{AppStore, now};

/// After a failed summary the next one is tried when the topic has so many more turns.
const PAUSE_TURNS: usize = RECENT_TURNS;
/// A message that waited for the reply is sent first; then nothing is asked for in vain.
const REST: std::time::Duration = std::time::Duration::from_millis(500);

/// The turns with text, as the page takes them for the conversation, and the summary kept.
fn read(
    store: &AppStore,
    thread: &str,
) -> Result<(Vec<StoredTurn>, Option<StoredRecap>), CommandError> {
    store.with(|s| {
        let messages = s.messages(thread)?;
        let kept = s.thread_aside_get(thread, AsideKey::Recap)?;
        let turns = messages.into_iter().filter_map(|m| {
            let role = match m.kind {
                MessageKind::Learner => ChatRole::Learner,
                MessageKind::Tutor => ChatRole::Tutor,
                MessageKind::System => return None,
            };
            let said = !m.body.trim().is_empty();
            said.then_some(StoredTurn {
                id: m.id,
                role,
                text: m.body,
            })
        });
        let kept = kept.and_then(|v| serde_json::from_value(v).ok());
        Ok::<_, StoreError>((turns.collect(), kept))
    })
}

/// Adds the kept summary to a request whose window leaves turns out. What cannot be read
/// costs the summary, not the message.
pub(super) fn attach_stored(store: &AppStore, request: &mut ChatRequest) {
    // Few long turns may not fit either.
    if request.history.len() < MAX_HISTORY_TURNS && !history_left_out(&request.history) {
        return;
    }
    match read(store, &request.thread_id) {
        Ok((turns, Some(kept))) => attach(request, &turns, &kept),
        Ok((_, None)) => {}
        Err(e) => eprintln!("atlas-desktop: summary not read error={}", e.code),
    }
}

/// Prepares the summary that is due now; none is no error.
fn prepare(
    store: &AppStore,
    tutor: &TutorState,
    request_id: &str,
    thread: &str,
) -> Result<Option<(Ready<RecapRequest>, usize)>, CommandError> {
    let (turns, kept) = read(store, thread)?;
    let Some(ask) = due(thread, &turns, kept.as_ref()) else {
        return Ok(None);
    };
    let mut g = tutor.loaded(store)?;
    let tried = g.recap_failed.get(thread);
    if g.answering.contains(thread)
        || g.recapping.contains_key(thread)
        || tried.is_some_and(|n| turns.len() < n + PAUSE_TURNS)
    {
        return Ok(None);
    }
    places::check_request_id(request_id, &g)?;
    let (_, activity) = situation(store, thread)?;
    let Ok(p) = answering(store, tutor, &g, activity)? else {
        return Ok(None);
    };
    let prepared = prepare_recap(request_id, activity, &ask, p.destination());
    let prepared = prepared.map_err(PlacesError::Prepare);
    let id = request_id.to_owned();
    let Ok(ready) = launch(store, tutor, &mut g, &p, id, prepared, ask)? else {
        return Ok(None);
    };
    g.recapping.insert(thread.to_owned(), ready.cancel.clone());
    Ok(Some((ready, turns.len())))
}

/// After a complete reply: makes the summary that is due, in the background. `reply` is the
/// request that was answered.
pub(super) fn start(store: AppStore, tutor: TutorState, reply: &str, thread: String) {
    let id = format!("{reply}.s");
    tauri::async_runtime::spawn(async move {
        let (s, t) = (store.clone(), tutor.clone());
        let step = blocking(move || {
            std::thread::sleep(REST);
            prepare(&s, &t, &id, &thread)
        })
        .await;
        match step {
            Ok(Some((ready, turns))) => finish(store, tutor, ready, turns).await,
            Ok(None) => {}
            Err(e) => eprintln!("atlas-desktop: summary not prepared error={}", e.code),
        }
    });
}

async fn finish(store: AppStore, tutor: TutorState, ready: Ready<RecapRequest>, turns: usize) {
    let Ready {
        request_id,
        approved,
        adapter,
        cancel,
        ask,
    } = ready;
    let run = recap_run(adapter.as_ref(), &approved, &ask, &cancel).await;
    let done = blocking(move || {
        meter(&store, &tutor, run.code, &run.attempts);
        let stopped = cancel.is_cancelled();
        let made = run.value.filter(|_| !stopped).and_then(|t| ask.stored(t));
        let failed = made.is_none() && !stopped;
        let thread = &ask.thread_id;
        // Its digest says what it covers: turns that changed meanwhile make it useless, not wrong.
        let kept = made.map_or(Ok(()), |recap| {
            let value = serde_json::to_value(recap).unwrap_or_default();
            store.with(|s| s.thread_aside_put(thread, AsideKey::Recap, Some(&value), now()))
        });
        // Released last: closing the app waits for this before it ends the store.
        let mut g = tutor.lock_plain();
        if failed {
            g.recap_failed.insert(thread.clone(), turns);
        } else if !stopped {
            g.recap_failed.remove(thread);
        }
        g.recapping.remove(thread);
        g.running.remove(&request_id);
        kept
    });
    if let Err(e) = done.await {
        eprintln!("atlas-desktop: summary not kept error={}", e.code);
    }
}
