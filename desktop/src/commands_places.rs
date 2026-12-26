//! Subjects, folders, goals and skills (D-118; docs/ui-data.md, "Subjects, folders and
//! goals"). The store keeps and checks them, atlas-core decides what holds and what comes
//! next. The two commands that ask a model are in `tutor::places`.

use atlas_core::model::UtcMillis;
use atlas_store::{
    AsideKey, Folder, FolderSave, Goal, GoalSave, GoalStepUpdate, SkillRow, StoreError, TaskRef,
    TaskWithdraw, ThreadPlace, WithdrawnTask,
};
use serde::Deserialize;
use tauri::State;

use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// `{ day_start_utc }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayRequest {
    /// The learner's local midnight in UTC milliseconds.
    pub day_start_utc: i64,
}

/// `{ id }`: a folder or a goal.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceRef {
    /// Identifier.
    pub id: String,
}

/// The folders, oldest first.
#[tauri::command]
pub async fn folder_list(store: State<'_, AppStore>) -> Result<Vec<Folder>, CommandError> {
    logged("folder_list", store.run(|s| s.folder_list()).await)
}

/// Creates a folder or changes one. Its topics follow it to another subject.
#[tauri::command]
pub async fn folder_save(
    store: State<'_, AppStore>,
    request: FolderSave,
) -> Result<Folder, CommandError> {
    let r = store.run(move |s| s.folder_save(&request, now())).await;
    logged("folder_save", r)
}

/// Deletes a folder. Its topics stay, in its subject.
#[tauri::command]
pub async fn folder_delete(
    store: State<'_, AppStore>,
    request: PlaceRef,
) -> Result<(), CommandError> {
    let r = store
        .run(move |s| s.folder_delete(&request.id, now()))
        .await;
    logged("folder_delete", r)
}

/// Puts a topic into a subject or a folder.
#[tauri::command]
pub async fn thread_place(
    store: State<'_, AppStore>,
    request: ThreadPlace,
) -> Result<(), CommandError> {
    let r = store
        .run(move |s| s.thread_place(&request, now()).map(|_| ()))
        .await;
    logged("thread_place", r)
}

/// Every skill of the review with its place, its firmness and when it is due.
#[tauri::command]
pub async fn skill_list(
    store: State<'_, AppStore>,
    request: DayRequest,
) -> Result<Vec<SkillRow>, CommandError> {
    let r = store
        .run(move |s| s.skill_list(Some(UtcMillis(request.day_start_utc)), now()))
        .await;
    logged("skill_list", r)
}

/// Takes a task out of the review: "Something is wrong here" (D-135).
#[tauri::command]
pub async fn task_withdraw(
    store: State<'_, AppStore>,
    request: TaskWithdraw,
) -> Result<(), CommandError> {
    let r = store.run(move |s| s.task_withdraw(&request, now())).await;
    logged("task_withdraw", r)
}

/// Puts a withdrawn task back.
#[tauri::command]
pub async fn task_restore(
    store: State<'_, AppStore>,
    request: TaskRef,
) -> Result<(), CommandError> {
    let r = store.run(move |s| s.task_restore(&request, now())).await;
    logged("task_restore", r)
}

/// The withdrawn tasks, the latest first.
#[tauri::command]
pub async fn withdrawn_list(
    store: State<'_, AppStore>,
) -> Result<Vec<WithdrawnTask>, CommandError> {
    logged("withdrawn_list", store.run(|s| s.withdrawn_list()).await)
}

/// `{ thread_id, key }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsideRef {
    /// The topic.
    pub thread_id: String,
    /// `check`, `answer` or `points`.
    pub key: AsideKey,
}

/// `{ thread_id, key, value }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AsidePut {
    /// The topic.
    pub thread_id: String,
    /// `check`, `answer` or `points`.
    pub key: AsideKey,
    /// What to keep; null forgets it.
    pub value: Option<serde_json::Value>,
}

/// What a topic keeps on this device beside its conversation.
#[tauri::command]
pub async fn thread_aside_get(
    store: State<'_, AppStore>,
    request: AsideRef,
) -> Result<Option<serde_json::Value>, CommandError> {
    let r = store
        .run(move |s| s.thread_aside_get(&request.thread_id, request.key))
        .await;
    logged("thread_aside_get", r)
}

/// Keeps or forgets such a value.
#[tauri::command]
pub async fn thread_aside_put(
    store: State<'_, AppStore>,
    request: AsidePut,
) -> Result<(), CommandError> {
    let r = store
        .run(move |s| {
            s.thread_aside_put(
                &request.thread_id,
                request.key,
                request.value.as_ref(),
                now(),
            )
        })
        .await;
    logged("thread_aside_put", r)
}

/// The goals with the state of every step.
#[tauri::command]
pub async fn goal_list(
    store: State<'_, AppStore>,
    request: DayRequest,
) -> Result<Vec<Goal>, CommandError> {
    let r = store
        .run(move |s| s.goal_list(Some(UtcMillis(request.day_start_utc)), now()))
        .await;
    logged("goal_list", r)
}

/// Saves a route as a goal, or changes one: steps keep their marks by identifier.
#[tauri::command]
pub async fn goal_save(
    store: State<'_, AppStore>,
    request: GoalSave,
) -> Result<Goal, CommandError> {
    let r = store.run(move |s| s.goal_save(&request, now())).await;
    logged("goal_save", r)
}

/// Marks a step as known or ties it to the topic opened for it.
#[tauri::command]
pub async fn goal_step(
    store: State<'_, AppStore>,
    request: GoalStepUpdate,
) -> Result<Goal, CommandError> {
    let r = store.run(move |s| s.goal_step(&request, now())).await;
    logged("goal_step", r)
}

/// Deletes a goal. The topics of its steps stay.
#[tauri::command]
pub async fn goal_delete(
    store: State<'_, AppStore>,
    request: PlaceRef,
) -> Result<(), CommandError> {
    let r: Result<(), CommandError> = store
        .run(move |s| -> Result<(), StoreError> { s.goal_delete(&request.id, now()) })
        .await;
    logged("goal_delete", r)
}
