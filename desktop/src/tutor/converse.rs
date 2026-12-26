//! Host commands of the Studio conversation (stage MVP, D-98): one learner message goes to the
//! model bound to the conversation's slot, at once (D-115), and comes back only as a reply
//! that passed `atlas_tutor::converse::check_reply`. No screen uses it.

use atlas_core::model::check_id;
use atlas_tutor::adapters::{Adapter, Cancel, ConverseOutcome, converse_run as send_turn};
use atlas_tutor::consent::ApprovedRequest;
use atlas_tutor::converse::{CONVERSE_SKILL, ConverseRequest, RequestError, prepare_converse};
use atlas_tutor::slots::slot_for;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use super::chat::seal_request;
use super::commands::{blocking, conflict_running, learner_text_ok};
use super::{TutorState, codes, meter_row, record_json, skills_off};
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// `{ request_id, request }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConverseAsk {
    /// Request ID chosen by the page.
    pub request_id: String,
    /// The message and what the model needs to answer it.
    pub request: ConverseRequest,
}

/// What became of a conversation message.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum ConverseReply {
    /// No model can answer: the page continues with its local tutor.
    Unavailable {
        /// Reason code.
        code: &'static str,
    },
    /// The request was sent and has ended.
    Finished(ConverseRunReply),
}

/// A finished conversation turn.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConverseRunReply {
    /// The outcome with its `code`: `{outcome: "valid", reply}`, `{outcome: "invalid",
    /// problems}` or `{outcome: "stopped", reason}`.
    pub outcome: Value,
    /// The meter line with its `code`.
    pub record: Value,
}

struct Ready {
    request_id: String,
    approved: ApprovedRequest,
    adapter: Box<dyn Adapter>,
    cancel: Cancel,
}

enum Step {
    Reply(ConverseReply),
    Send(Box<Ready>),
}

fn unavailable(code: &'static str) -> Step {
    Step::Reply(ConverseReply::Unavailable { code })
}

/// Prepares one conversation turn and makes it ready to be sent.
fn prepare(
    store: &AppStore,
    tutor: &TutorState,
    request: ConverseAsk,
) -> Result<Step, CommandError> {
    check_id(&request.request_id).map_err(|_| CommandError::tutor("bad_request_id"))?;
    learner_text_ok(&request.request.message)?;
    for turn in &request.request.history {
        learner_text_ok(&turn.text)?;
    }
    let off = store.with(skills_off)?;
    if off.iter().any(|s| s == CONVERSE_SKILL.as_str()) {
        return Ok(unavailable("skill_off"));
    }
    let mut g = tutor.loaded(store)?;
    let Some(p) = g.bound(slot_for(CONVERSE_SKILL, false)).cloned() else {
        return Ok(unavailable("needs_model"));
    };
    let p = match tutor.effective(&p) {
        Ok(p) => p,
        Err(code) => return Ok(unavailable(code)),
    };
    if g.key_missing(&p) {
        return Ok(unavailable("missing_key"));
    }
    if g.running.contains_key(&request.request_id) {
        return Err(conflict_running());
    }
    let prepared = match prepare_converse(&request.request_id, &request.request, p.destination()) {
        Ok(prepared) => prepared,
        Err(RequestError::Prepare(atlas_tutor::consent::PrepareError::BadRequestId)) => {
            return Err(CommandError::tutor("bad_request_id"));
        }
        Err(RequestError::Prepare(e)) => return Ok(unavailable(codes::prepare(&e))),
        Err(_) => {
            return Err(CommandError::invalid(
                "request",
                "is outside the conversation's bounds",
            ));
        }
    };
    let (approved, adapter) = seal_request(store, tutor, &g, prepared, &p.id)?;
    let cancel = Cancel::new();
    g.running.insert(request.request_id.clone(), cancel.clone());
    Ok(Step::Send(Box::new(Ready {
        request_id: request.request_id,
        approved,
        adapter,
        cancel,
    })))
}

/// The body of [`converse_ask`], callable from tests and the fixture host.
pub async fn ask(
    store: AppStore,
    tutor: TutorState,
    request: ConverseAsk,
) -> Result<ConverseReply, CommandError> {
    let (t, s) = (tutor.clone(), store.clone());
    let ready = match blocking(move || prepare(&s, &t, request)).await? {
        Step::Reply(r) => return Ok(r),
        Step::Send(ready) => ready,
    };
    let result = send_turn(ready.adapter.as_ref(), &ready.approved, &ready.cancel).await;
    blocking(move || {
        let code = result.outcome.code();
        {
            let mut g = tutor.lock_plain();
            g.running.remove(&ready.request_id);
            g.session.record(result.record.clone());
        }
        if let Err(e) = store.with(|s| s.meter_insert(&meter_row(&result.record, code), now())) {
            eprintln!("atlas-desktop: meter row not stored error={}", e.code);
        }
        Ok(ConverseReply::Finished(ConverseRunReply {
            outcome: outcome_json(&result.outcome),
            record: record_json(&result.record, code),
        }))
    })
    .await
}

/// Sends a conversation turn and returns the checked reply (never raw text), or why no
/// model can answer. `tutor_cancel` stops it.
#[tauri::command]
pub async fn converse_ask(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ConverseAsk,
) -> Result<ConverseReply, CommandError> {
    let r = ask(store.inner().clone(), tutor.inner().clone(), request).await;
    logged("converse_ask", r)
}

fn outcome_json(o: &ConverseOutcome) -> Value {
    let mut v = serde_json::to_value(o).unwrap_or(Value::Null);
    if let Some(m) = v.as_object_mut() {
        m.insert("code".into(), Value::from(o.code()));
        // A refused reply's problems go back as codes only: their details quote the model's
        // text, which never crosses to the page unchecked.
        if let Some(Value::Array(problems)) = m.get_mut("problems") {
            for p in problems.iter_mut() {
                if let Some(p) = p.as_object_mut() {
                    p.remove("detail");
                }
            }
        }
    }
    v
}
