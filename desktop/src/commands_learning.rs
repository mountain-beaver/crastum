//! Stage 04 commands (docs/learning.md): the review queue and review answers under FSRS,
//! answers with the learner's reasoning and confidence, calibration, the knowledge map,
//! the plan graph, mixed-topic checks and the solids lab. Same rules as `commands`: one
//! `request` object with snake_case fields, unknown fields refused, every rule in
//! `atlas-core`, every write in one `atlas-store` transaction on a worker thread.

use std::collections::BTreeSet;

use atlas_core::answer::Answer;
use atlas_core::assessment::AssessmentKind;
use atlas_core::evidence::{AnswerEvidence, TopicCalibration};
use atlas_core::lab::{LabControls, LabReading};
use atlas_core::map::{KnowledgeMap, PlanGraph};
use atlas_core::model::{NodeId, UtcMillis};
use atlas_core::pack::PackSummary;
use atlas_store::{
    ReviewAnswerOutcome, ReviewAnswerRequest, ReviewQueueView, RunStatus, StoreError, SubmitOutcome,
};
use serde::Deserialize;
use tauri::State;

use crate::commands::{CommandError, logged, seed_for};
use crate::store::{AppStore, now};

// ---- requests ------------------------------------------------------------------------

/// `{ limit?, day_start_utc? }`
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewQueueRequest {
    /// Daily limit (default 20, at most 200).
    #[serde(default)]
    pub limit: Option<u32>,
    /// The learner's local midnight in UTC milliseconds (default: the UTC midnight).
    #[serde(default)]
    pub day_start_utc: Option<i64>,
}

/// `{ pack_id, pack_rev }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackRef {
    /// Pack identifier.
    pub pack_id: String,
    /// Revision.
    pub pack_rev: u32,
}

/// `{ done? }`
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanGraphRequest {
    /// Plan nodes the learner has completed.
    #[serde(default)]
    pub done: BTreeSet<NodeId>,
}

/// `{ run_id, thread_id?, kind, packs: [{pack_id, pack_rev}], per_pack?, seed? }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixedCheckRequest {
    /// Run identifier (an idempotency key: the same request returns the same run).
    pub run_id: String,
    /// Thread, if the check belongs to one.
    #[serde(default)]
    pub thread_id: Option<String>,
    /// Quick check, exam or delayed transfer.
    pub kind: AssessmentKind,
    /// The packs to mix, each once.
    pub packs: Vec<PackRef>,
    /// At most this many items from each pack.
    #[serde(default)]
    pub per_pack: Option<usize>,
    /// Seed (default derived from the run identifier).
    #[serde(default)]
    pub seed: Option<u64>,
}

/// `{ session_id, client_event, answer, evidence? }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptEvidenceRequest {
    /// Session.
    pub session_id: String,
    /// Client event (a retry with the same value replays the receipt).
    pub client_event: String,
    /// The answer.
    pub answer: Answer,
    /// Reasoning and confidence (never graded).
    #[serde(default)]
    pub evidence: Option<AnswerEvidence>,
}

/// `{ run_id, answer, evidence? }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunEvidenceRequest {
    /// Run.
    pub run_id: String,
    /// The answer to the current item.
    pub answer: Answer,
    /// Reasoning and confidence (never graded).
    #[serde(default)]
    pub evidence: Option<AnswerEvidence>,
}

// ---- review --------------------------------------------------------------------------

/// Today's review queue. JS: `invoke('review_queue', { request: {} })`.
#[tauri::command]
pub async fn review_queue(
    store: State<'_, AppStore>,
    request: ReviewQueueRequest,
) -> Result<ReviewQueueView, CommandError> {
    let r = store
        .run(move |s| s.review_queue(request.limit, request.day_start_utc.map(UtcMillis), now()))
        .await;
    logged("review_queue", r)
}

/// Grades and records one review answer (idempotent per `client_event`).
#[tauri::command]
pub async fn review_answer(
    store: State<'_, AppStore>,
    request: ReviewAnswerRequest,
) -> Result<ReviewAnswerOutcome, CommandError> {
    let r = store.run(move |s| s.review_answer(request, now())).await;
    logged("review_answer", r)
}

/// A lesson answer with the learner's reasoning and confidence.
#[tauri::command]
pub async fn attempt_submit_with_evidence(
    store: State<'_, AppStore>,
    request: AttemptEvidenceRequest,
) -> Result<SubmitOutcome, CommandError> {
    let r = store
        .run(move |s| {
            s.attempt_submit_with_evidence(
                &request.session_id,
                &request.client_event,
                request.answer,
                request.evidence,
                now(),
            )
        })
        .await;
    logged("attempt_submit_with_evidence", r)
}

/// An assessment answer with the learner's reasoning and confidence.
#[tauri::command]
pub async fn run_answer_with_evidence(
    store: State<'_, AppStore>,
    request: RunEvidenceRequest,
) -> Result<RunStatus, CommandError> {
    let r = store
        .run(move |s| {
            s.run_answer_with_evidence(&request.run_id, request.answer, request.evidence, now())
        })
        .await;
    logged("run_answer_with_evidence", r)
}

/// Confidence against correctness per topic.
#[tauri::command]
pub async fn calibration(
    store: State<'_, AppStore>,
) -> Result<Vec<TopicCalibration>, CommandError> {
    logged("calibration", store.run(|s| s.calibration()).await)
}

// ---- maps ----------------------------------------------------------------------------

/// The knowledge map of a stored pack, coloured by the stored evidence.
#[tauri::command]
pub async fn knowledge_map(
    store: State<'_, AppStore>,
    request: PackRef,
) -> Result<KnowledgeMap, CommandError> {
    let r = store
        .run(move |s| s.knowledge_map(&request.pack_id, request.pack_rev))
        .await;
    logged("knowledge_map", r)
}

/// The active plan's graph with node states.
#[tauri::command]
pub async fn plan_graph(
    store: State<'_, AppStore>,
    request: PlanGraphRequest,
) -> Result<PlanGraph, CommandError> {
    let r = store.run(move |s| s.plan_graph(&request.done)).await;
    logged("plan_graph", r)
}

// ---- mixed checks --------------------------------------------------------------------

/// Starts (or returns the same) mixed-topic check.
#[tauri::command]
pub async fn mixed_check_start(
    store: State<'_, AppStore>,
    request: MixedCheckRequest,
) -> Result<RunStatus, CommandError> {
    let r = store
        .run(move |s| {
            let packs: Vec<(String, u32)> = request
                .packs
                .into_iter()
                .map(|p| (p.pack_id, p.pack_rev))
                .collect();
            s.mixed_check_start(
                &request.run_id,
                request.thread_id.as_deref(),
                request.kind,
                &packs,
                request.per_pack,
                seed_for(request.seed, &request.run_id),
                now(),
            )
        })
        .await;
    logged("mixed_check_start", r)
}

// ---- solids lab ----------------------------------------------------------------------

/// The key-free summary of the solids lab pack (`atlas.solids`). Its tasks run as
/// ordinary sessions (`session_begin` with this pack), graded by the core.
pub fn lab_summary() -> Result<PackSummary, CommandError> {
    atlas_core::lab::solids_pack()
        .map(|p| p.summary())
        .map_err(|e| CommandError::from(StoreError::from(e)))
}

/// IPC entry point. JS: `invoke('lab_pack')`.
#[tauri::command]
pub async fn lab_pack() -> Result<PackSummary, CommandError> {
    logged("lab_pack", lab_summary())
}

/// Live measurements and the non-visual table for the lab's controls, from the core.
pub fn lab_measure(c: &LabControls) -> Result<LabReading, CommandError> {
    atlas_core::lab::reading(c).map_err(|fields| CommandError {
        code: "invalid",
        message: format!("out of range: {}", fields.join(", ")),
        retryable: false,
        detail: None,
        answer: None,
    })
}

/// IPC entry point. JS: `invoke('lab_reading', { request: { shape, radius_cm, ... } })`.
#[tauri::command]
pub async fn lab_reading(request: LabControls) -> Result<LabReading, CommandError> {
    logged("lab_reading", lab_measure(&request))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Slot, builtin_packs};
    use atlas_store::Store;
    use serde_json::json;

    fn app_store() -> AppStore {
        let mut s = Store::open_in_memory(now()).unwrap();
        s.register_builtin_packs(&builtin_packs().unwrap(), now())
            .unwrap();
        AppStore::new(Slot::Ready(Box::new(s)))
    }

    fn block<T: Send + 'static>(
        store: &AppStore,
        f: impl FnOnce(&mut atlas_store::Store) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, CommandError> {
        tauri::async_runtime::block_on(store.run(f))
    }

    #[test]
    fn requests_refuse_unknown_fields() {
        for (name, v) in [
            ("queue", json!({"limit": 5, "extra": 1})),
            (
                "map",
                json!({"pack_id": "atlas.sine", "pack_rev": 1, "x": 0}),
            ),
        ] {
            let ok = match name {
                "queue" => serde_json::from_value::<ReviewQueueRequest>(v).is_ok(),
                _ => serde_json::from_value::<PackRef>(v).is_ok(),
            };
            assert!(!ok, "{name}");
        }
        let r: ReviewAnswerRequest = serde_json::from_value(json!({
            "pack_id": "atlas.sine", "pack_rev": 1, "task_id": "sine-30", "kind": "review",
            "client_event": "r-1", "answer": {"kind": "numeric", "value": 0.5},
            "evidence": {"reasoning": "half", "confidence": 4}
        }))
        .unwrap();
        assert_eq!(r.evidence.and_then(|e| e.confidence), Some(4));
        assert!(
            serde_json::from_value::<AttemptEvidenceRequest>(json!({
                "session_id": "s", "client_event": "e", "answer": {"kind": "numeric", "value": 1},
                "evidence": {"confidence": 3, "mood": "fine"}
            }))
            .is_err(),
            "evidence fields are closed"
        );
    }

    #[test]
    fn the_learning_commands_reach_the_store() {
        let store = app_store();
        let q = block(&store, |s| s.review_queue(None, None, now())).unwrap();
        assert!(q.items.is_empty());
        assert_eq!(q.limit, 20);
        let req: ReviewAnswerRequest = serde_json::from_value(json!({
            "pack_id": "atlas.sine", "pack_rev": 1, "task_id": "sine-30", "kind": "review",
            "client_event": "r-1", "answer": {"kind": "numeric", "value": 0.5},
            "evidence": {"confidence": 5}
        }))
        .unwrap();
        let again: ReviewAnswerRequest = serde_json::from_value(
            serde_json::to_value(json!({
                "pack_id": "atlas.sine", "pack_rev": 1, "task_id": "sine-30", "kind": "review",
                "client_event": "r-1", "answer": {"kind": "numeric", "value": 0.5},
                "evidence": {"confidence": 5}
            }))
            .unwrap(),
        )
        .unwrap();
        let first = block(&store, move |s| s.review_answer(req, now())).unwrap();
        assert!(first.receipt.correct);
        let second = block(&store, move |s| s.review_answer(again, now())).unwrap();
        assert!(second.replayed);
        let cal = block(&store, |s| s.calibration()).unwrap();
        assert_eq!(cal[0].topic, "atlas.sine");
        let map = block(&store, |s| s.knowledge_map("atlas.sine", 1)).unwrap();
        assert_eq!(map.nodes.len(), 6);
        let e = block(&store, |s| s.plan_graph(&BTreeSet::new())).unwrap_err();
        assert_eq!(e.code, "not_found");
        let run = block(&store, |s| {
            s.mixed_check_start(
                "m-1",
                None,
                AssessmentKind::QuickCheck,
                &[("atlas.sine".into(), 1), ("atlas.ohm".into(), 1)],
                Some(2),
                seed_for(None, "m-1"),
                now(),
            )
        })
        .unwrap();
        assert_eq!(run.total, 4);
        // The lab pack is registered with the built-ins.
        let lab = lab_summary().unwrap();
        assert_eq!(lab.id.as_str(), "atlas.solids");
        let map = block(&store, |s| s.knowledge_map("atlas.solids", 1)).unwrap();
        assert_eq!(map.nodes.len(), lab.tasks.len());
    }

    #[test]
    fn the_lab_reads_through_the_core() {
        let r = lab_measure(&LabControls {
            shape: atlas_core::scene::solid::SolidKind::Cone,
            radius_cm: 3.0,
            height_cm: 6.0,
            slice_percent: 50.0,
        })
        .unwrap();
        assert_eq!(r.measurements.volume_in_pi_cm3, 18.0);
        let e = lab_measure(&LabControls {
            shape: atlas_core::scene::solid::SolidKind::Cone,
            radius_cm: 30.0,
            height_cm: 6.0,
            slice_percent: 50.0,
        })
        .unwrap_err();
        assert_eq!(e.code, "invalid");
        assert!(e.message.contains("radius_cm"));
        // The slice control is named as the request names it.
        let e = lab_measure(&LabControls {
            shape: atlas_core::scene::solid::SolidKind::Cone,
            radius_cm: 3.0,
            height_cm: 6.0,
            slice_percent: 150.0,
        })
        .unwrap_err();
        assert_eq!(e.message, "out of range: slice_percent");
    }
}
