//! The topics of the learner as the sidebar lists them. Every answer is the topic with its
//! place: subject, folder and search words (docs/ui-data.md, "Subjects, folders and goals").

use atlas_store::{MessageHit, NewThread, ThreadDetail, ThreadMode, ThreadRow};
use serde::Deserialize;
use tauri::{AppHandle, Runtime, State};

use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// `{ include_archived }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadListRequest {
    /// Also list archived threads.
    #[serde(default)]
    pub include_archived: bool,
}

/// `{ thread_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadRef {
    /// Thread identifier.
    pub thread_id: String,
}

/// `{ thread_id, title }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadRenameRequest {
    /// Thread identifier.
    pub thread_id: String,
    /// New title.
    pub title: String,
}

/// `{ thread_id, archived }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadArchiveRequest {
    /// Thread identifier.
    pub thread_id: String,
    /// Archive (true) or restore (false).
    pub archived: bool,
}

/// `{ thread_id, pinned }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadPinRequest {
    /// Thread identifier.
    pub thread_id: String,
    /// Pin (true) or unpin (false).
    pub pinned: bool,
}

/// `{ thread_id, mode }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadModeRequest {
    /// Thread identifier.
    pub thread_id: String,
    /// Mode of the thread's free chat.
    pub mode: ThreadMode,
}

/// `{ query }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageSearchRequest {
    /// Search words typed in the command palette.
    pub query: String,
}

/// Threads, newest activity first.
#[tauri::command]
pub async fn thread_list(
    store: State<'_, AppStore>,
    request: ThreadListRequest,
) -> Result<Vec<ThreadRow>, CommandError> {
    let r = store
        .run(move |s| s.thread_rows(request.include_archived))
        .await;
    logged("thread_list", r)
}

/// Creates a thread (idempotent for the same content; another content is a conflict).
#[tauri::command]
pub async fn thread_create(
    store: State<'_, AppStore>,
    request: NewThread,
) -> Result<ThreadRow, CommandError> {
    let r = store
        .run(move |s| {
            s.thread_create(&request, now())?;
            s.thread_row(&request.id)
        })
        .await;
    logged("thread_create", r)
}

/// Everything the lesson screen needs to resume a thread.
#[tauri::command]
pub async fn thread_open<R: Runtime>(
    app: AppHandle<R>,
    store: State<'_, AppStore>,
    request: ThreadRef,
) -> Result<ThreadDetail, CommandError> {
    let r = store.run(move |s| s.thread_open(&request.thread_id)).await;
    if let Ok(d) = &r {
        crate::smoke_store_opened(&app, d);
    }
    logged("thread_open", r)
}

/// Renames a thread.
#[tauri::command]
pub async fn thread_rename(
    store: State<'_, AppStore>,
    request: ThreadRenameRequest,
) -> Result<ThreadRow, CommandError> {
    let r = store
        .run(move |s| {
            s.thread_rename(&request.thread_id, &request.title, now())?;
            s.thread_row(&request.thread_id)
        })
        .await;
    logged("thread_rename", r)
}

/// Archives or restores a thread.
#[tauri::command]
pub async fn thread_archive(
    store: State<'_, AppStore>,
    request: ThreadArchiveRequest,
) -> Result<ThreadRow, CommandError> {
    let r = store
        .run(move |s| {
            s.thread_archive(&request.thread_id, request.archived, now())?;
            s.thread_row(&request.thread_id)
        })
        .await;
    logged("thread_archive", r)
}

/// Deletes a thread with its messages, working state, sessions and runs. Library notes and
/// review cards stay.
#[tauri::command]
pub async fn thread_delete(
    store: State<'_, AppStore>,
    request: ThreadRef,
) -> Result<(), CommandError> {
    let r = store
        .run(move |s| s.thread_delete(&request.thread_id, now()))
        .await;
    logged("thread_delete", r)
}

/// Pins a thread to the top of the list, or unpins it.
#[tauri::command]
pub async fn thread_pin(
    store: State<'_, AppStore>,
    request: ThreadPinRequest,
) -> Result<ThreadRow, CommandError> {
    let r = store
        .run(move |s| {
            s.thread_pin(&request.thread_id, request.pinned, now())?;
            s.thread_row(&request.thread_id)
        })
        .await;
    logged("thread_pin", r)
}

/// Sets the mode of a thread's free chat.
#[tauri::command]
pub async fn thread_set_mode(
    store: State<'_, AppStore>,
    request: ThreadModeRequest,
) -> Result<ThreadRow, CommandError> {
    let r = store
        .run(move |s| {
            s.thread_set_mode(&request.thread_id, request.mode, now())?;
            s.thread_row(&request.thread_id)
        })
        .await;
    logged("thread_set_mode", r)
}

/// Searches visible text of learner and tutor messages across non-archived threads.
#[tauri::command]
pub async fn message_search(
    store: State<'_, AppStore>,
    request: MessageSearchRequest,
) -> Result<Vec<MessageHit>, CommandError> {
    let r = store.run(move |s| s.message_search(&request.query)).await;
    logged("message_search", r)
}
