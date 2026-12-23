//! Commands of the library notes. A screen names the text it started from (`base`), so that
//! a text another computer brought meanwhile is never written over (docs/sync.md).

use atlas_store::Note;
use serde::Deserialize;
use tauri::{AppHandle, Runtime, State};

use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// `{ note_id, base }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteRef {
    /// Note identifier.
    pub note_id: String,
    /// The text the screen showed (see [`NoteSaveRequest::base`]).
    #[serde(default)]
    pub base: Option<String>,
}

/// `{ id, topic, thread_id, body, base }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteSaveRequest {
    /// Note identifier.
    pub id: String,
    /// Topic the note is about.
    #[serde(default)]
    pub topic: Option<String>,
    /// Thread the note belongs to.
    #[serde(default)]
    pub thread_id: Option<String>,
    /// Text.
    pub body: String,
    /// The text the screen started from: one that arrived from another device meanwhile
    /// stays beside the new one.
    #[serde(default)]
    pub base: Option<String>,
}

/// Library notes.
#[tauri::command]
pub async fn note_list(store: State<'_, AppStore>) -> Result<Vec<Note>, CommandError> {
    logged("note_list", store.run(|s| s.notes()).await)
}

/// Creates or updates a library note.
#[tauri::command]
pub async fn note_save<R: Runtime>(
    app: AppHandle<R>,
    store: State<'_, AppStore>,
    request: NoteSaveRequest,
) -> Result<Note, CommandError> {
    let r = store
        .run(move |s| {
            let note = Note {
                id: request.id,
                topic: request.topic,
                thread_id: request.thread_id,
                body: request.body,
                updated_utc: 0,
            };
            s.note_save_over(&note, request.base.as_deref(), now())
        })
        .await;
    if r.is_ok() {
        crate::smoke_store_noted(&app);
    }
    logged("note_save", r)
}

/// Deletes a library note. Returns what is left of it: a text from another device that the
/// screen had not shown yet.
#[tauri::command]
pub async fn note_delete(
    store: State<'_, AppStore>,
    request: NoteRef,
) -> Result<Option<Note>, CommandError> {
    let r = store
        .run(move |s| s.note_delete_over(&request.note_id, request.base.as_deref(), now()))
        .await;
    logged("note_delete", r)
}
