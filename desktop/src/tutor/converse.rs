//! Host commands of the Studio conversation (stage MVP, D-98): one learner message goes to the
//! model bound to the conversation's slot after the consent sheet, and comes back only as a
//! reply that passed `atlas_tutor::converse::check_reply`. "Allow for this topic" (D-79) is
//! held here, in memory: it ends when the app closes, on "Stop sending", when the destination
//! changes, and two hours after the learner's last message.

use std::time::{Duration, SystemTime};

use atlas_core::model::check_id;
use atlas_tutor::adapters::{ConverseOutcome, converse_run as send_turn};
use atlas_tutor::consent::{Approval, Destination, Preview, ProviderKind, RequestKind, approve};
use atlas_tutor::converse::{
    CONVERSE_SKILL, ConverseRequest, RequestError, Topic, prepare_converse,
};
use atlas_tutor::slots::{NetworkLabel, network_label, slot_for};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use super::commands::{blocking, learner_text_ok, not_found};
use super::{Pending, TutorState, adapter_for, codes, meter_row, record_json, skills_off};
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

/// A topic grant ends this long after the learner's last message (D-79).
pub const GRANT_IDLE: Duration = Duration::from_secs(2 * 60 * 60);

/// "Allow for this topic": what was granted and when the learner last wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    /// The profile the grant was given for.
    pub provider: String,
    /// The destination as it was shown.
    pub destination: Destination,
    /// The learner's last message under the grant.
    /// Wall-clock time of the last learner message under the grant: a suspended computer
    /// counts (a monotonic clock stops while suspended), and a clock moved backwards ends it.
    pub last: SystemTime,
}

impl Grant {
    /// Whether the grant still covers a request to `destination` of `provider` at `now`.
    pub fn covers(&self, provider: &str, destination: &Destination, now: SystemTime) -> bool {
        self.provider == provider
            && &self.destination == destination
            && now
                .duration_since(self.last)
                .is_ok_and(|idle| idle <= GRANT_IDLE)
    }
}

/// `{ request_id, request }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConverseAsk {
    /// Request ID chosen by the page.
    pub request_id: String,
    /// The message and what the model needs to answer it.
    pub request: ConverseRequest,
}

/// The route of a conversation message.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum ConverseAskReply {
    /// The preview for the consent sheet. `granted`: the learner allowed this topic for
    /// this destination and the grant still holds, so the page may send without asking.
    Consent {
        /// The consent sheet content.
        preview: Box<Preview>,
        /// Where the data goes.
        network: NetworkLabel,
        /// A topic grant covers this request.
        granted: bool,
    },
    /// No model can answer: the page continues with its local tutor.
    Unavailable {
        /// Reason code.
        code: &'static str,
    },
}

/// What the learner allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// This message only.
    #[default]
    Once,
    /// This topic, until a D-79 end.
    Topic,
}

/// `{ request_id, digest, scope }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConverseRunRequest {
    /// Request ID of the preview.
    pub request_id: String,
    /// The digest the learner approved (or the grant covers).
    pub digest: String,
    /// What the learner allowed.
    #[serde(default)]
    pub scope: Scope,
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

fn unavailable(code: &'static str) -> ConverseAskReply {
    ConverseAskReply::Unavailable { code }
}

/// Prepares one conversation turn (no I/O to a model).
pub fn ask(
    store: &AppStore,
    tutor: &TutorState,
    request: ConverseAsk,
    at: SystemTime,
) -> Result<ConverseAskReply, CommandError> {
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
    if p.kind == ProviderKind::Anthropic && g.key_for(&p).is_none() {
        return Ok(unavailable("missing_key"));
    }
    if g.running.contains_key(&request.request_id) {
        return Err(CommandError::from(atlas_store::StoreError::Conflict {
            detail: "a request with this identifier is running",
        }));
    }
    let destination = p.destination();
    let prepared =
        match prepare_converse(&request.request_id, &request.request, destination.clone()) {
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
    let topic = request.request.topic;
    let granted = match g.grants.get_mut(&topic) {
        Some(grant) if grant.covers(&p.id, &destination, at) => {
            // A message from the learner: the grant's two hours start again.
            grant.last = at;
            true
        }
        Some(_) => {
            // Another destination, or idle too long: the grant has ended.
            g.grants.remove(&topic);
            false
        }
        None => false,
    };
    let preview = prepared.preview();
    let network = network_label(CONVERSE_SKILL, &g.model_slots());
    g.pending.insert(
        request.request_id,
        Pending::Conversation {
            prepared: Box::new(prepared),
            provider: p.id,
        },
    );
    Ok(ConverseAskReply::Consent {
        preview: Box::new(preview),
        network,
        granted,
    })
}

/// Prepares a conversation turn: the consent preview, or why no model can answer.
#[tauri::command]
pub async fn converse_ask(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ConverseAsk,
) -> Result<ConverseAskReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || ask(&store, &tutor, request, SystemTime::now())).await;
    logged("converse_ask", r)
}

/// Runs an approved conversation turn and returns the checked reply (never raw text).
#[tauri::command]
pub async fn converse_run(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ConverseRunRequest,
) -> Result<ConverseRunReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = run(store, tutor, request).await;
    logged("converse_run", r)
}

/// The body of [`converse_run`], callable from tests and the fixture host.
pub async fn run(
    store: AppStore,
    tutor: TutorState,
    request: ConverseRunRequest,
) -> Result<ConverseRunReply, CommandError> {
    let rid = request.request_id.clone();
    let (t, s) = (tutor.clone(), store.clone());
    let (approved, adapter, cancel) = blocking(move || {
        let mut g = t.loaded(&s)?;
        if g.running.contains_key(&request.request_id) {
            return Err(CommandError::from(atlas_store::StoreError::Conflict {
                detail: "a request with this identifier is running",
            }));
        }
        let pending = g
            .pending
            .remove(&request.request_id)
            .ok_or_else(|| not_found("prepared request"))?;
        let Pending::Conversation { prepared, provider } = pending else {
            g.pending.insert(request.request_id, pending);
            return Err(CommandError::tutor("consent_wrong_kind"));
        };
        let topic = match prepared.kind() {
            RequestKind::Conversation { topic } => topic,
            _ => return Err(CommandError::tutor("consent_wrong_kind")),
        };
        let approved = approve(
            *prepared,
            &Approval {
                digest: request.digest,
            },
        )
        .map_err(|e| CommandError::tutor(codes::consent(&e)))?;
        let p = g
            .provider(&provider)
            .cloned()
            .ok_or_else(|| CommandError::tutor("consent_destination_changed"))?;
        let p = t.effective(&p).map_err(CommandError::tutor)?;
        if &p.destination() != approved.destination() {
            g.grants.remove(&topic);
            return Err(CommandError::tutor("consent_destination_changed"));
        }
        if request.scope == Scope::Topic {
            g.grants.insert(
                topic,
                Grant {
                    provider: p.id.clone(),
                    destination: p.destination(),
                    last: SystemTime::now(),
                },
            );
        }
        let adapter = adapter_for(&p, g.key_for(&p)).map_err(CommandError::tutor)?;
        let cancel = atlas_tutor::adapters::Cancel::new();
        g.running.insert(request.request_id, cancel.clone());
        Ok((approved, adapter, cancel))
    })
    .await?;
    let result = send_turn(adapter.as_ref(), &approved, &cancel).await;
    blocking(move || {
        let code = result.outcome.code();
        {
            let mut g = tutor.lock_plain();
            g.running.remove(&rid);
            g.session.record(result.record.clone());
        }
        if let Err(e) = store.with(|s| s.meter_insert(&meter_row(&result.record, code), now())) {
            eprintln!("atlas-desktop: meter row not stored error={}", e.code);
        }
        Ok(ConverseRunReply {
            outcome: outcome_json(&result.outcome),
            record: record_json(&result.record, code),
        })
    })
    .await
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

/// "Stop sending": every topic grant ends now.
#[tauri::command]
pub async fn converse_stop_topic(tutor: State<'_, TutorState>) -> Result<(), CommandError> {
    let mut g = tutor.lock_plain();
    g.grants.clear();
    g.chat_grants.clear();
    drop(g);
    logged("converse_stop_topic", Ok(()))
}

/// Whether a grant is held for `topic` (tests and the fixture host).
pub fn has_grant(tutor: &TutorState, topic: Topic) -> bool {
    tutor.lock_plain().grants.contains_key(&topic)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dest(model: &str) -> Destination {
        Destination {
            provider: ProviderKind::Ollama,
            endpoint: "http://127.0.0.1:11434".into(),
            model: model.into(),
            args: Vec::new(),
        }
    }

    #[test]
    fn a_grant_ends_two_hours_after_the_last_message_or_on_another_destination() {
        let start = SystemTime::now();
        let g = Grant {
            provider: "p".into(),
            destination: dest("m"),
            last: start,
        };
        assert!(g.covers("p", &dest("m"), start + GRANT_IDLE));
        assert!(!g.covers("p", &dest("m"), start + GRANT_IDLE + Duration::from_secs(1)));
        assert!(!g.covers("p", &dest("other"), start));
        assert!(!g.covers("q", &dest("m"), start));
        // A clock moved backwards ends the grant rather than extending it.
        assert!(!g.covers("p", &dest("m"), start - Duration::from_secs(1)));
    }
}
