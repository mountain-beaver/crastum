//! The tutor's Tauri commands (stage 05ui contract). Each request is a snake_case object
//! with unknown fields refused. Errors are `CommandError`; tutor refusals carry code
//! `tutor` and the reason code in `detail.reason`. Logs: command name and code only.

use atlas_core::model::check_id;
use atlas_store::{MeterRow, MeterTotals};
use atlas_tutor::adapters::probe::{ProbeResult, probe};
use atlas_tutor::adapters::{
    DraftEvent, DraftEventBody, DraftOutcome, EventBody, TutorEvent, draft_pack, run,
};
use atlas_tutor::chat::CHAT_SKILL;
use atlas_tutor::consent::{
    Approval, ConsentPolicy, Limits, PrepareError, Preview, ProviderKind, RequestKind, approve,
    prepare,
};
use atlas_tutor::contract::ValidatedOutput;
use atlas_tutor::generate::{
    DEFAULT_REPAIRS, DRAFT_LIMITS, DRAFT_SKILL, DraftPrepareError, DraftProblem, DraftRequest,
    DraftSource, Level, prepare_draft,
};
use atlas_tutor::local::{LocalSupport, local_support};
use atlas_tutor::meter::{OutcomeKind, PRICE_TABLE_DATE, Totals};
use atlas_tutor::policy::{Activity, authorize};
use atlas_tutor::registry::{Group, InstructionOverride, SkillId, output_of};
use atlas_tutor::secret::Secret;
use atlas_tutor::slots::{NetworkLabel, Slot, network_label, slot_for};
use atlas_tutor::task_context::{browsing_context, task_context};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use super::detect::{DetectedLocal, detect};
use super::pdf::{self, PdfText};
use super::{
    GeneratedItem, GeneratedPreview, KEY_KEYRING, KEY_PROVIDERS, KEY_SLOTS, KeyringView,
    MAX_KEY_BYTES, MAX_LEARNER_TEXT_BYTES, MAX_PROVIDERS, Pending, Provider, ProviderView,
    RECENT_METER_ROWS, SlotsView, TutorConfig, TutorState, adapter_for, codes, is_cli, item_of,
    key_binding, kinds, meter_row, new_pack_id, preview_of, record_json, seal, skills_off,
};
use crate::commands::{CommandError, logged};
use crate::store::{AppStore, now};

// ---- helpers --------------------------------------------------------------------------

pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| CommandError::internal())?
}

pub(crate) fn not_found(what: &'static str) -> CommandError {
    CommandError::from(atlas_store::StoreError::NotFound { what })
}

/// The learner's text: bounded and without control characters (also the conversation's).
pub(crate) fn learner_text_ok(text: &str) -> Result<(), CommandError> {
    learner_text(text)
}

fn learner_text(text: &str) -> Result<(), CommandError> {
    if text.len() > MAX_LEARNER_TEXT_BYTES
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(CommandError::invalid(
            "learner_text",
            "must be at most 8 KiB without control characters",
        ));
    }
    Ok(())
}

/// `Some(value)` for a present field, so `null` (unbind) and absent (keep) differ.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

/// A provider kind in either spelling of OpenAI-compatible: the contract's
/// `openai_compatible` or the core's serde form `open_ai_compatible`.
fn kind_any<'de, D: Deserializer<'de>>(d: D) -> Result<ProviderKind, D::Error> {
    let s = String::deserialize(d)?;
    let s = if s == "openai_compatible" {
        "open_ai_compatible"
    } else {
        s.as_str()
    };
    serde_json::from_value(Value::from(s)).map_err(serde::de::Error::custom)
}

/// Removes a profile's keyring entry. While the keyring is enabled a failure is reported
/// (`keyring_failed`) and the caller changes nothing; with it off, an entry left behind is
/// harmless (it is bound to its old kind and origin, and never loaded while off).
fn forget_in_keyring(tutor: &TutorState, g: &super::Inner, id: &str) -> Result<(), CommandError> {
    if let Some(k) = tutor.keyring()
        && k.try_remove(id).is_err()
        && g.keyring_enabled
    {
        return Err(CommandError::tutor("keyring_failed"));
    }
    Ok(())
}

// ---- requests -------------------------------------------------------------------------

/// `{ id, kind, label, endpoint, model, args?, consent_policy? }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderSaveRequest {
    /// Profile ID.
    pub id: String,
    /// Kind (`openai_compatible` is accepted for the core's `open_ai_compatible`).
    #[serde(deserialize_with = "kind_any")]
    pub kind: ProviderKind,
    /// Label.
    pub label: String,
    /// Endpoint or absolute program path.
    pub endpoint: String,
    /// Model (may be empty for a CLI).
    #[serde(default)]
    pub model: String,
    /// Fixed arguments of a custom CLI; absent keeps the stored ones.
    #[serde(default)]
    pub args: Option<Vec<String>>,
    /// Consent policy; absent keeps the stored one (`auto` for a new profile).
    #[serde(default)]
    pub consent_policy: Option<ConsentPolicy>,
}

/// `{ provider_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveSetRequest {
    /// Profile ID.
    pub provider_id: String,
}

/// `{ id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderRef {
    /// Profile ID.
    pub id: String,
}

/// `{ id, key }`. The key is never printed (manual `Debug`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeySetRequest {
    /// Profile ID.
    pub id: String,
    /// The key as typed.
    pub key: String,
}

impl std::fmt::Debug for KeySetRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeySetRequest")
            .field("id", &self.id)
            .field("key", &"***")
            .finish()
    }
}

/// `{ enabled, consent }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyringSetRequest {
    /// Turn the keyring on or off.
    pub enabled: bool,
    /// The learner confirmed the separate keyring consent (needed to enable).
    #[serde(default)]
    pub consent: bool,
}

/// `{ strong?, cheap?, vision? }`: absent keeps a slot, `null` unbinds it.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotsSetRequest {
    /// Strong slot.
    #[serde(default, deserialize_with = "present")]
    pub strong: Option<Option<String>>,
    /// Cheap slot.
    #[serde(default, deserialize_with = "present")]
    pub cheap: Option<Option<String>>,
    /// Vision slot.
    #[serde(default, deserialize_with = "present")]
    pub vision: Option<Option<String>>,
}

/// `{ skill, text }` (`text: null` resets to the shipped instruction).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstructionSetRequest {
    /// Skill.
    pub skill: SkillId,
    /// New instruction, or null.
    pub text: Option<String>,
}

/// `{ request_id, skill, thread_id?, session_id?, learner_text }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskRequest {
    /// Request ID chosen by the UI.
    pub request_id: String,
    /// Skill.
    pub skill: SkillId,
    /// Thread (informational).
    #[serde(default)]
    pub thread_id: Option<String>,
    /// The task session the request is about; none means Browsing.
    #[serde(default)]
    pub session_id: Option<String>,
    /// The learner's words.
    #[serde(default)]
    pub learner_text: String,
}

/// `{ request_id, digest }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunRequest {
    /// Request ID of the preview.
    pub request_id: String,
    /// The digest the learner approved.
    pub digest: String,
}

/// `{ request_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequestRef {
    /// Request ID.
    pub request_id: String,
}

/// `{ request_id, topic, goal?, level?, source? }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftAskRequest {
    /// Request ID (at most 61 characters, so repair IDs fit).
    pub request_id: String,
    /// Topic.
    pub topic: String,
    /// Goal.
    #[serde(default)]
    pub goal: Option<String>,
    /// Level (default beginner).
    #[serde(default)]
    pub level: Option<Level>,
    /// The learner's own excerpt.
    #[serde(default)]
    pub source: Option<DraftSource>,
}

/// `{ pack_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackRef {
    /// Pack ID.
    pub pack_id: String,
}

/// `{ pack_id, run_id }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClearRequest {
    /// Generated pack.
    pub pack_id: String,
    /// The finished placement run.
    pub run_id: String,
}

// ---- replies --------------------------------------------------------------------------

/// What happens to a request.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum AskReply {
    /// Answered on this device by the local tutor.
    Local {
        /// Skill.
        skill: SkillId,
        /// Validated output.
        output: ValidatedOutput,
    },
    /// Needs the learner's consent: show the preview.
    Consent {
        /// The consent sheet content.
        preview: Box<Preview>,
        /// Where the data goes.
        network: NetworkLabel,
    },
    /// Nothing can answer now.
    Unavailable {
        /// Reason code.
        code: &'static str,
    },
}

fn unavailable(code: &'static str) -> AskReply {
    AskReply::Unavailable { code }
}

/// A finished skill run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RunSummary {
    /// The outcome with its `code`.
    pub outcome: Value,
    /// The meter line with its `code`.
    pub record: Value,
    /// Totals of this app session.
    pub session: Totals,
}

/// `tutor_meter_get`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeterView {
    /// This app session.
    pub session: Totals,
    /// Every stored request.
    pub all_time: MeterTotals,
    /// The newest rows, newest first.
    pub recent: Vec<MeterRow>,
    /// Price table date.
    pub price_table_date: &'static str,
}

/// One draft attempt.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftAttemptView {
    /// 1-based attempt.
    pub attempt: u8,
    /// Its digest.
    pub digest: String,
    /// Its meter line with `code`.
    pub record: Value,
    /// Validator problems (codes and paths).
    pub problems: Vec<DraftProblem>,
}

/// A finished pack draft.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftSummary {
    /// `accepted`, `invalid` or `stopped`.
    pub outcome: &'static str,
    /// Reason code (`valid`, `draft_invalid`, or the run outcome code that stopped it).
    pub code: &'static str,
    /// Every request sent.
    pub attempts: Vec<DraftAttemptView>,
    /// The approved budget: one draft plus the repairs.
    pub max_attempts: u8,
    /// The accepted pack, for review (held by the host until saved or discarded).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack: Option<GeneratedPreview>,
    /// The last problems of an invalid draft.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problems: Option<Vec<DraftProblem>>,
}

/// One skill in Settings > Skills.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SkillInfo {
    /// Skill ID.
    pub id: SkillId,
    /// Name.
    pub name: String,
    /// Group.
    pub group: Group,
    /// Switched on.
    pub enabled: bool,
    /// Cannot be switched off (audit).
    pub locked_on: bool,
    /// The instruction in use.
    pub instruction: String,
    /// The shipped instruction.
    pub shipped_instruction: String,
    /// The learner replaced the instruction.
    pub overridden: bool,
    /// Locked: the card's check.
    pub check: String,
    /// Locked: the output type.
    pub output: &'static str,
    /// Locked: the payload keys of the output contract.
    pub payload_keys: Vec<String>,
    /// The local tutor can answer this skill.
    pub local: bool,
    /// Why not, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_code: Option<&'static str>,
    /// The slot it uses.
    pub slot: Slot,
}

// ---- event JSON -----------------------------------------------------------------------

/// A tutor event with `outcome.code` in its terminal body.
pub fn event_json(e: &TutorEvent) -> Value {
    let mut v = serde_json::to_value(e).unwrap_or(Value::Null);
    if let EventBody::Done { outcome } = &e.body {
        v["body"]["outcome"] = codes::outcome_json(outcome);
    }
    v
}

/// A draft event; the terminal body carries `outcome.code`, and an accepted pack is shown
/// as its review preview (no answer keys).
pub fn draft_event_json(e: &DraftEvent) -> Value {
    let mut v = serde_json::to_value(e).unwrap_or(Value::Null);
    if let DraftEventBody::Done { outcome } = &e.body {
        v["body"]["outcome"] = draft_outcome_json(outcome);
    }
    v
}

fn draft_outcome_json(o: &DraftOutcome) -> Value {
    match o {
        DraftOutcome::Accepted { pack } => json!({
            "outcome": "accepted",
            "code": codes::draft(o),
            "pack": preview_of(&pack.pack, &pack.record),
        }),
        DraftOutcome::Invalid { attempts, problems } => json!({
            "outcome": "invalid",
            "code": codes::draft(o),
            "attempts": attempts,
            "problems": problems,
        }),
        DraftOutcome::Stopped { attempt, reason } => json!({
            "outcome": "stopped",
            "code": codes::draft(o),
            "attempt": attempt,
            "reason": codes::outcome_json(reason),
        }),
    }
}

// ---- configuration --------------------------------------------------------------------

fn config(t: &TutorState, g: &super::Inner) -> TutorConfig {
    TutorConfig {
        providers: g.providers.iter().map(|p| g.view(p)).collect(),
        slots: g.slots.clone(),
        active: g.bound(slot_for(CHAT_SKILL, false)).map(|p| p.id.clone()),
        keyring: KeyringView {
            available: t.keyring().is_some(),
            enabled: g.keyring_enabled,
        },
        kinds: kinds(t),
        price_table_date: PRICE_TABLE_DATE,
    }
}

/// Providers, slots, the keyring and the kinds on offer.
#[tauri::command]
pub async fn tutor_config_get(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
) -> Result<TutorConfig, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let g = tutor.loaded(&store)?;
        Ok(config(&tutor, &g))
    })
    .await;
    logged("tutor_config_get", r)
}

/// Creates or updates a provider profile (never its key). A new profile is bound to the
/// strong and cheap slots that are empty, an edited one when both are, so a connected
/// provider answers without a visit to the slots (D-102).
#[tauri::command]
pub async fn tutor_provider_save(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ProviderSaveRequest,
) -> Result<ProviderView, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        check_id(&request.id).map_err(|_| {
            CommandError::invalid("id", "must be 1-64 characters of A-Z a-z 0-9 . _ -")
        })?;
        let label = request.label.trim();
        if label.is_empty() || label.chars().count() > 80 || label.chars().any(char::is_control) {
            return Err(CommandError::invalid(
                "label",
                "must be 1-80 characters without control characters",
            ));
        }
        let mut endpoint = request.endpoint.trim().to_owned();
        if is_cli(request.kind) && request.kind != ProviderKind::CustomCli {
            // The program is found by the host in PATH; a path from the page is never run.
            let program = tutor
                .resolve_program(request.kind)
                .ok_or_else(|| CommandError::tutor("cli_not_installed"))?;
            if !endpoint.is_empty() && endpoint != program {
                return Err(CommandError::invalid(
                    "endpoint",
                    "a CLI program is found by Crastum in PATH; leave the location empty",
                ));
            }
            endpoint = program;
        }
        let mut g = tutor.loaded(&store)?;
        let existing = g.provider(&request.id).cloned();
        let p = Provider {
            id: request.id,
            kind: request.kind,
            label: label.to_owned(),
            endpoint,
            model: request.model.trim().to_owned(),
            args: request.args.unwrap_or_else(|| {
                existing
                    .as_ref()
                    .filter(|q| q.kind == request.kind)
                    .map(|q| q.args.clone())
                    .unwrap_or_default()
            }),
            consent_policy: request
                .consent_policy
                .or(existing.as_ref().map(|q| q.consent_policy))
                .unwrap_or_default(),
        };
        p.destination()
            .check()
            .map_err(|e| CommandError::tutor(codes::destination(&e)))?;
        super::check_choice(&mut g, &p, existing.as_ref())?;
        // A key is bound to its kind and endpoint origin: when either changes (or the
        // profile is new), any key held under this ID is forgotten, in memory and in the
        // keyring, so it is never sent to another destination. Label or model edits keep it.
        let keep_key = existing
            .as_ref()
            .is_some_and(|q| key_binding(q) == key_binding(&p));
        if existing.is_none() && g.providers.len() >= MAX_PROVIDERS {
            return Err(CommandError::invalid("id", "too many provider profiles"));
        }
        if !keep_key {
            // First the keyring: if the entry cannot be removed, nothing changes.
            forget_in_keyring(&tutor, &g, &p.id)?;
            g.clear_key(&p.id);
        }
        match g.providers.iter_mut().find(|q| q.id == p.id) {
            Some(q) => *q = p.clone(),
            None => g.providers.push(p.clone()),
        }
        g.persist(&store, KEY_PROVIDERS)?;
        let mut slots = g.slots.clone();
        if existing.is_none() || (slots.strong.is_none() && slots.cheap.is_none()) {
            slots.fill(&p.id);
        }
        if slots != g.slots {
            g.commit_slots(&store, slots)?;
        }
        Ok(g.view(&p))
    })
    .await;
    logged("tutor_provider_save", r)
}

/// Removes a profile, its key (memory and keyring) and its slot bindings.
#[tauri::command]
pub async fn tutor_provider_remove(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ProviderRef,
) -> Result<(), CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let mut g = tutor.loaded(&store)?;
        if g.provider(&request.id).is_none() {
            return Err(not_found("provider"));
        }
        forget_in_keyring(&tutor, &g, &request.id)?;
        g.providers.retain(|p| p.id != request.id);
        g.clear_key(&request.id);
        g.slots.unbind(&request.id);
        g.persist(&store, KEY_PROVIDERS)?;
        g.persist(&store, KEY_SLOTS)?;
        Ok(())
    })
    .await;
    logged("tutor_provider_remove", r)
}

/// Sets the key of a profile: in memory, and in the keyring when the learner enabled it.
/// The key is never echoed, logged or written to the store.
#[tauri::command]
pub async fn tutor_key_set(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: KeySetRequest,
) -> Result<ProviderView, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let KeySetRequest { id, key } = request;
        // Checked as typed (Secret::new trims surrounding white space).
        let bad = key.len() > MAX_KEY_BYTES || key.chars().any(char::is_control);
        let secret = Secret::new(key);
        if bad || secret.is_empty() {
            return Err(CommandError::invalid(
                "key",
                "must be 1-512 bytes without control characters",
            ));
        }
        let mut g = tutor.loaded(&store)?;
        let p = g
            .provider(&id)
            .cloned()
            .ok_or_else(|| not_found("provider"))?;
        let binding = key_binding(&p);
        let persisted = g.keyring_enabled
            && tutor.keyring().is_some_and(|k| {
                let ok = k.try_set(&id, &seal(&secret, &binding)).is_ok();
                if !ok {
                    // An older key of the same binding must not come back at the next start.
                    let _ = k.try_remove(&id);
                }
                ok
            });
        g.set_key(&id, secret, binding, persisted);
        Ok(g.view(&p))
    })
    .await;
    logged("tutor_key_set", r)
}

/// Forgets the key of a profile (memory and keyring).
#[tauri::command]
pub async fn tutor_key_clear(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ProviderRef,
) -> Result<ProviderView, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let mut g = tutor.loaded(&store)?;
        let p = g
            .provider(&request.id)
            .cloned()
            .ok_or_else(|| not_found("provider"))?;
        // Memory first (never used again), then the keyring, whose failure is reported.
        g.clear_key(&p.id);
        forget_in_keyring(&tutor, &g, &p.id)?;
        Ok(g.view(&p))
    })
    .await;
    logged("tutor_key_clear", r)
}

/// Turns the OS keyring on (only with `consent: true`, D-32) or off. On: the keys held now
/// are written to it. Off: Crastum's entries are removed from it; keys stay in memory.
#[tauri::command]
pub async fn tutor_keyring_set(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: KeyringSetRequest,
) -> Result<KeyringView, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        if request.enabled && !request.consent {
            return Err(CommandError::invalid(
                "consent",
                "the keyring needs the learner's separate consent",
            ));
        }
        let mut g = tutor.loaded(&store)?;
        let keyring = tutor.keyring();
        if request.enabled {
            let Some(k) = keyring else {
                return Err(CommandError::new(
                    "unavailable",
                    "no keyring is available on this system",
                    false,
                ));
            };
            for id in g.provider_ids_with_keys() {
                let p = g.provider(&id).cloned();
                let ok = p.is_some_and(|p| {
                    g.key_for(&p)
                        .is_some_and(|s| k.try_set(&id, &seal(&s, &key_binding(&p))).is_ok())
                });
                g.set_persisted(&id, ok);
            }
        } else {
            let mut failed = false;
            for id in g.providers.iter().map(|p| p.id.clone()).collect::<Vec<_>>() {
                if keyring.is_some_and(|k| k.try_remove(&id).is_err()) {
                    failed = true;
                } else {
                    g.set_persisted(&id, false);
                }
            }
            if failed {
                // Entries are still there: the keyring stays on (and their bindings still
                // apply), and the learner is told.
                return Err(CommandError::tutor("keyring_failed"));
            }
        }
        g.keyring_enabled = request.enabled;
        g.persist(&store, KEY_KEYRING)?;
        Ok(KeyringView {
            available: keyring.is_some(),
            enabled: g.keyring_enabled,
        })
    })
    .await;
    logged("tutor_keyring_set", r)
}

/// Binds or unbinds the strong, cheap and vision slots.
#[tauri::command]
pub async fn tutor_slots_set(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: SlotsSetRequest,
) -> Result<SlotsView, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let mut g = tutor.loaded(&store)?;
        let mut next = g.slots.clone();
        for (want, slot) in [
            (request.strong, &mut next.strong),
            (request.cheap, &mut next.cheap),
            (request.vision, &mut next.vision),
        ] {
            match want {
                None => {}
                Some(None) => *slot = None,
                Some(Some(id)) => {
                    g.provider(&id).ok_or_else(|| not_found("provider"))?;
                    *slot = Some(id);
                }
            }
        }
        g.commit_slots(&store, next)?;
        Ok(g.slots.clone())
    })
    .await;
    logged("tutor_slots_set", r)
}

/// Makes a provider the active one in one call: it answers in the chat, and in the strong
/// slot too unless the learner bound two different providers.
#[tauri::command]
pub async fn tutor_active_set(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ActiveSetRequest,
) -> Result<SlotsView, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let mut g = tutor.loaded(&store)?;
        g.provider(&request.provider_id)
            .ok_or_else(|| not_found("provider"))?;
        let mut next = g.slots.clone();
        next.activate(&request.provider_id);
        g.commit_slots(&store, next)?;
        Ok(g.slots.clone())
    })
    .await;
    logged("tutor_active_set", r)
}

/// Finds installed CLI programs and a running Ollama. Saves nothing, sends no prompt.
#[tauri::command]
pub async fn tutor_detect_local(
    tutor: State<'_, TutorState>,
) -> Result<DetectedLocal, CommandError> {
    let tutor = tutor.inner().clone();
    logged("tutor_detect_local", Ok(detect(&tutor).await))
}

/// Tests a profile's connection without any learner text: `{ code, models? }`.
#[tauri::command]
pub async fn tutor_test(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ProviderRef,
) -> Result<ProbeResult, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = async move {
        let found = blocking(move || {
            let g = tutor.loaded(&store)?;
            let p = g
                .provider(&request.id)
                .cloned()
                .ok_or_else(|| not_found("provider"))?;
            // A CLI probe runs the program the host resolves now, never a stored path.
            Ok(tutor.effective(&p).map(|p| {
                let key = g.key_for(&p);
                (p, key)
            }))
        })
        .await?;
        match found {
            Err(code) => Ok(ProbeResult { code, models: None }),
            Ok((p, key)) => Ok(probe(&p.destination(), key.as_ref()).await),
        }
    }
    .await;
    logged("tutor_test", r)
}

// ---- skills ---------------------------------------------------------------------------

fn skill_info(t: &TutorState, g: &super::Inner, id: SkillId, off: &[String]) -> SkillInfo {
    let card = t.registry().card(id);
    let output = output_of(id);
    let over = g.instructions.get(&id);
    let local = local_support(id) == LocalSupport::Available;
    SkillInfo {
        id,
        name: card.name.clone(),
        group: card.group(),
        enabled: id == SkillId::Audit || !off.iter().any(|s| s == id.as_str()),
        locked_on: id == SkillId::Audit,
        instruction: over.cloned().unwrap_or_else(|| card.instruction.clone()),
        shipped_instruction: card.instruction.clone(),
        overridden: over.is_some(),
        check: card.check.clone(),
        output: output.as_str(),
        payload_keys: t.registry().payload_keys(output).to_vec(),
        local,
        local_code: (!local).then_some("needs_model"),
        slot: slot_for(id, false),
    }
}

/// The twenty skills with their switches, instructions and locked validators.
#[tauri::command]
pub async fn tutor_skills_get(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
) -> Result<Vec<SkillInfo>, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let off = store.with(skills_off)?;
        let g = tutor.loaded(&store)?;
        Ok(SkillId::ALL
            .iter()
            .map(|id| skill_info(&tutor, &g, *id, &off))
            .collect())
    })
    .await;
    logged("tutor_skills_get", r)
}

/// Replaces a skill's instruction (`text: null` restores the shipped one). The check, the
/// output contract and the untrusted-data rules stay locked.
#[tauri::command]
pub async fn tutor_instruction_set(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: InstructionSetRequest,
) -> Result<SkillInfo, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let off = store.with(skills_off)?;
        let mut g = tutor.loaded(&store)?;
        let mut next = g.instructions.clone();
        match request.text {
            None => {
                next.remove(&request.skill);
            }
            Some(text) => {
                let o = InstructionOverride {
                    skill: request.skill,
                    text,
                };
                o.check()
                    .map_err(|_| CommandError::tutor("override_invalid"))?;
                next.insert(o.skill, o.text);
            }
        }
        g.commit_instructions(&store, next)?;
        Ok(skill_info(&tutor, &g, request.skill, &off))
    })
    .await;
    logged("tutor_instruction_set", r)
}

// ---- asking and running ---------------------------------------------------------------

/// Routes a request: the local tutor, a consent preview for the bound slot, or a reason
/// why nothing can answer. The context is built from the store (session and pack), never
/// from the page.
pub fn ask(
    store: &AppStore,
    tutor: &TutorState,
    request: AskRequest,
) -> Result<AskReply, CommandError> {
    check_id(&request.request_id).map_err(|_| CommandError::tutor("bad_request_id"))?;
    if let Some(t) = &request.thread_id {
        check_id(t).map_err(|_| CommandError::invalid("thread_id", "is not a valid identifier"))?;
    }
    learner_text(&request.learner_text)?;
    let skill = request.skill;
    let off = store.with(skills_off)?;
    if skill != SkillId::Audit && off.iter().any(|s| s == skill.as_str()) {
        return Ok(unavailable("skill_off"));
    }
    let built = match &request.session_id {
        Some(sid) => {
            let sid = sid.clone();
            let (session, pack) = store.with(move |s| s.session_with_pack(&sid))?;
            task_context(&pack, &session, &request.learner_text)
        }
        None => browsing_context(&request.learner_text),
    };
    if let Err(b) = authorize(skill, built.activity) {
        return Ok(unavailable(codes::blocked(&b)));
    }
    let mut g = tutor.loaded(store)?;
    let slot = slot_for(skill, false);
    let Some(p) = g.bound(slot).cloned() else {
        return Ok(match local_support(skill) {
            LocalSupport::Available => {
                match atlas_tutor::local::run(skill, built.activity, &built.context) {
                    Ok(output) => AskReply::Local { skill, output },
                    Err(e) => unavailable(codes::local(&e)),
                }
            }
            LocalSupport::Unavailable(_) => unavailable("needs_model"),
        });
    };
    // The destination as it is used now (a CLI program resolved by the host).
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
    let prepared = match prepare(
        tutor.registry(),
        &request.request_id,
        skill,
        built.activity,
        &built.context,
        p.destination(),
        Limits::ORDINARY,
        g.instruction_override(skill).as_ref(),
    ) {
        Ok(p) => p,
        Err(PrepareError::BadRequestId) => return Err(CommandError::tutor("bad_request_id")),
        Err(e) => return Ok(unavailable(codes::prepare(&e))),
    };
    let preview = prepared.preview();
    let network = network_label(skill, &g.model_slots());
    g.pending.insert(
        request.request_id,
        Pending::Skill {
            prepared: Box::new(prepared),
            ctx: Box::new(built.context),
            provider: p.id,
        },
    );
    Ok(AskReply::Consent {
        preview: Box::new(preview),
        network,
    })
}

/// Asks the tutor (local, consent or unavailable).
#[tauri::command]
pub async fn tutor_ask(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: AskRequest,
) -> Result<AskReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || ask(&store, &tutor, request)).await;
    logged("tutor_ask", r)
}

pub(crate) fn conflict_running() -> CommandError {
    CommandError::from(atlas_store::StoreError::Conflict {
        detail: "a request with this identifier is running",
    })
}

/// Runs an approved skill request, streaming `TutorEvent`s to `on_event`, and returns
/// the summary. One meter row is stored for the run.
#[tauri::command]
pub async fn tutor_run(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: RunRequest,
    on_event: Channel<Value>,
) -> Result<RunSummary, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = async move {
        let rid = request.request_id.clone();
        let (t, s) = (tutor.clone(), store.clone());
        let (approved, ctx, adapter, cancel) = blocking(move || {
            let mut g = t.loaded(&s)?;
            if g.running.contains_key(&request.request_id) {
                return Err(conflict_running());
            }
            let pending = g
                .pending
                .remove(&request.request_id)
                .ok_or_else(|| not_found("prepared request"))?;
            let Pending::Skill {
                prepared,
                ctx,
                provider,
            } = pending
            else {
                g.pending.insert(request.request_id, pending);
                return Err(CommandError::tutor("consent_wrong_kind"));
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
            let adapter = adapter_for(&p, g.key_for(&p)).map_err(CommandError::tutor)?;
            let cancel = atlas_tutor::adapters::Cancel::new();
            g.running.insert(request.request_id, cancel.clone());
            Ok((approved, ctx, adapter, cancel))
        })
        .await?;
        let ch = on_event.clone();
        let mut emit = move |e: TutorEvent| {
            let _ = ch.send(event_json(&e));
        };
        let result = run(adapter.as_ref(), &approved, &ctx, &cancel, &mut emit).await;
        blocking(move || {
            let code = codes::outcome(&result.outcome);
            let totals = {
                let mut g = tutor.lock_plain();
                g.running.remove(&rid);
                g.session.record(result.record.clone());
                g.session.totals()
            };
            if let Err(e) = store.with(|s| s.meter_insert(&meter_row(&result.record, code), now()))
            {
                eprintln!("atlas-desktop: meter row not stored error={}", e.code);
            }
            Ok(RunSummary {
                outcome: codes::outcome_json(&result.outcome),
                record: record_json(&result.record, code),
                session: totals,
            })
        })
        .await
    }
    .await;
    logged("tutor_run", r)
}

/// Cancels a running request, or drops a prepared one (consent declined).
#[tauri::command]
pub async fn tutor_cancel(
    tutor: State<'_, TutorState>,
    request: RequestRef,
) -> Result<(), CommandError> {
    let mut g = tutor.lock_plain();
    if let Some(c) = g.running.get(&request.request_id) {
        c.cancel();
    }
    g.pending.remove(&request.request_id);
    drop(g);
    logged("tutor_cancel", Ok(()))
}

/// Session and all-time totals and the newest meter rows.
#[tauri::command]
pub async fn tutor_meter_get(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
) -> Result<MeterView, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let session = tutor.lock_plain().session.totals();
        let (all_time, recent) =
            store.with(|s| Ok((s.meter_totals()?, s.meter_recent(RECENT_METER_ROWS)?)))?;
        Ok(MeterView {
            session,
            all_time,
            recent,
            price_table_date: PRICE_TABLE_DATE,
        })
    })
    .await;
    logged("tutor_meter_get", r)
}

// ---- pack drafts ----------------------------------------------------------------------

/// Prepares a "Teach me X" draft for the strong slot: a consent preview with the repair
/// budget, or why it cannot run.
pub fn ask_draft(
    store: &AppStore,
    tutor: &TutorState,
    request: DraftAskRequest,
) -> Result<AskReply, CommandError> {
    check_id(&request.request_id).map_err(|_| CommandError::tutor("bad_request_id"))?;
    let off = store.with(skills_off)?;
    if off.iter().any(|s| s == DRAFT_SKILL.as_str()) {
        return Ok(unavailable("skill_off"));
    }
    let mut g = tutor.loaded(store)?;
    let Some(p) = g.bound(slot_for(DRAFT_SKILL, false)).cloned() else {
        return Ok(unavailable("needs_model"));
    };
    // The destination as it is used now (a CLI program resolved by the host).
    let p = match tutor.effective(&p) {
        Ok(p) => p,
        Err(code) => return Ok(unavailable(code)),
    };
    if p.kind == ProviderKind::Anthropic && g.key_for(&p).is_none() {
        return Ok(unavailable("missing_key"));
    }
    if g.running.contains_key(&request.request_id) {
        return Err(conflict_running());
    }
    let req = DraftRequest {
        pack_id: new_pack_id(),
        locale: "en".into(),
        topic: request.topic,
        goal: request.goal.unwrap_or_default(),
        level: request.level.unwrap_or(Level::Beginner),
        source: request.source,
    };
    let prepared = match prepare_draft(
        &request.request_id,
        Activity::Browsing,
        &req,
        p.destination(),
        DRAFT_LIMITS,
        DEFAULT_REPAIRS,
    ) {
        Ok(p) => p,
        Err(DraftPrepareError::Request(e)) => {
            let mut err = CommandError::tutor("request_invalid");
            if let Some(d) = &mut err.detail {
                d["rule"] = serde_json::to_value(&e).unwrap_or(Value::Null);
            }
            return Err(err);
        }
        Err(DraftPrepareError::Prepare(PrepareError::BadRequestId)) => {
            return Err(CommandError::tutor("bad_request_id"));
        }
        Err(DraftPrepareError::Prepare(e)) => return Ok(unavailable(codes::prepare(&e))),
    };
    let preview = prepared.preview();
    let network = network_label(DRAFT_SKILL, &g.model_slots());
    g.pending.insert(
        request.request_id,
        Pending::Draft {
            prepared: Box::new(prepared),
            req: Box::new(req),
            provider: p.id,
        },
    );
    Ok(AskReply::Consent {
        preview: Box::new(preview),
        network,
    })
}

/// Prepares a pack draft (consent route or unavailable).
#[tauri::command]
pub async fn draft_ask(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: DraftAskRequest,
) -> Result<AskReply, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || ask_draft(&store, &tutor, request)).await;
    logged("draft_ask", r)
}

/// The code of one draft attempt's meter row.
fn attempt_code(a: &atlas_tutor::adapters::DraftAttempt, outcome: &DraftOutcome) -> &'static str {
    match (a.record.outcome, outcome) {
        (OutcomeKind::Valid, _) => "valid",
        (_, DraftOutcome::Stopped { attempt, reason }) if *attempt == a.attempt => {
            codes::outcome(reason)
        }
        _ => "invalid_output",
    }
}

/// Runs an approved pack draft with its repair budget, streaming `DraftEvent`s. One meter
/// row per attempt. An accepted pack is held until `generated_save` or `generated_discard`.
#[tauri::command]
pub async fn draft_run(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: RunRequest,
    on_event: Channel<Value>,
) -> Result<DraftSummary, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = async move {
        let rid = request.request_id.clone();
        let (t, s) = (tutor.clone(), store.clone());
        let (approved, req, adapter, cancel) = blocking(move || {
            let mut g = t.loaded(&s)?;
            if g.running.contains_key(&request.request_id) {
                return Err(conflict_running());
            }
            let pending = g
                .pending
                .remove(&request.request_id)
                .ok_or_else(|| not_found("prepared request"))?;
            let Pending::Draft {
                prepared,
                req,
                provider,
            } = pending
            else {
                g.pending.insert(request.request_id, pending);
                return Err(CommandError::tutor("consent_wrong_kind"));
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
            let adapter = adapter_for(&p, g.key_for(&p)).map_err(CommandError::tutor)?;
            let cancel = atlas_tutor::adapters::Cancel::new();
            g.running.insert(request.request_id, cancel.clone());
            Ok((approved, req, adapter, cancel))
        })
        .await?;
        let max_attempts = match approved.kind() {
            RequestKind::PackDraft { max_repairs, .. } => max_repairs.saturating_add(1),
            RequestKind::Skill
            | RequestKind::Conversation { .. }
            | RequestKind::FreeChat { .. }
            | RequestKind::Practice { .. }
            | RequestKind::Rubric { .. } => 1,
        };
        let ch = on_event.clone();
        let mut emit = move |e: DraftEvent| {
            let _ = ch.send(draft_event_json(&e));
        };
        let result = draft_pack(adapter.as_ref(), &approved, &req, &cancel, &mut emit).await;
        blocking(move || {
            let attempts: Vec<DraftAttemptView> = result
                .attempts
                .iter()
                .map(|a| {
                    let code = attempt_code(a, &result.outcome);
                    DraftAttemptView {
                        attempt: a.attempt,
                        digest: a.digest.clone(),
                        record: record_json(&a.record, code),
                        problems: a.problems.clone(),
                    }
                })
                .collect();
            {
                let mut g = tutor.lock_plain();
                g.running.remove(&rid);
                for a in &result.attempts {
                    g.session.record(a.record.clone());
                }
            }
            for a in &result.attempts {
                let row = meter_row(&a.record, attempt_code(a, &result.outcome));
                if let Err(e) = store.with(|s| s.meter_insert(&row, now())) {
                    eprintln!("atlas-desktop: meter row not stored error={}", e.code);
                }
            }
            let code = codes::draft(&result.outcome);
            let mut summary = DraftSummary {
                outcome: "stopped",
                code,
                attempts,
                max_attempts,
                pack: None,
                problems: None,
            };
            match result.outcome {
                DraftOutcome::Accepted { pack } => {
                    summary.outcome = "accepted";
                    summary.pack = Some(preview_of(&pack.pack, &pack.record));
                    tutor
                        .lock_plain()
                        .accepted
                        .insert(pack.record.pack_id.clone(), *pack);
                }
                DraftOutcome::Invalid { problems, .. } => {
                    summary.outcome = "invalid";
                    summary.problems = Some(problems);
                }
                DraftOutcome::Stopped { .. } => {}
            }
            Ok(summary)
        })
        .await
    }
    .await;
    logged("draft_run", r)
}

// ---- generated packs ------------------------------------------------------------------

/// Saves an accepted draft: pack body and record in one transaction.
#[tauri::command]
pub async fn generated_save(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: PackRef,
) -> Result<GeneratedItem, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = blocking(move || {
        let gp = tutor
            .lock_plain()
            .accepted
            .remove(&request.pack_id)
            .ok_or_else(|| not_found("accepted draft"))?;
        let record = serde_json::to_string(&gp.record).map_err(|_| CommandError::internal())?;
        let saved = store.with(|s| s.generated_save(&gp.pack, &record, now()));
        match saved {
            Ok(row) => Ok(item_of(&row)?.0),
            Err(e) => {
                // Kept for another try (a full disk, a busy database).
                tutor.lock_plain().accepted.insert(request.pack_id, gp);
                Err(e)
            }
        }
    })
    .await;
    logged("generated_save", r)
}

/// Drops an accepted draft without saving it.
#[tauri::command]
pub async fn generated_discard(
    tutor: State<'_, TutorState>,
    request: PackRef,
) -> Result<(), CommandError> {
    tutor.lock_plain().accepted.remove(&request.pack_id);
    logged("generated_discard", Ok(()))
}

/// Saved generated packs, newest first.
#[tauri::command]
pub async fn generated_list(
    store: State<'_, AppStore>,
) -> Result<Vec<GeneratedItem>, CommandError> {
    let store = store.inner().clone();
    let r = blocking(move || {
        let rows = store.with(|s| s.generated_list())?;
        rows.iter().map(|r| item_of(r).map(|(i, _)| i)).collect()
    })
    .await;
    logged("generated_list", r)
}

/// Clears the generated flag with a finished placement run of this exact pack in which
/// every goal was answered correctly. Refusals: code `tutor`, `detail.reason` the
/// `ClearError` tag (`wrong_pack`, `not_placement`, `not_finished`, `duplicate_item`,
/// `foreign_item`, `goal_not_checked`, `goal_not_passed`) and `detail.id` where it has one.
pub fn clear(store: &AppStore, request: &ClearRequest) -> Result<GeneratedItem, CommandError> {
    let pid = request.pack_id.clone();
    let (pack, row) = store.with(move |s| s.generated_get(&pid))?;
    let (_, mut record) = item_of(&row)?;
    let rid = request.run_id.clone();
    let (run, _) = store.with(move |s| s.assessment_run(&rid))?;
    if let Err(e) = record.clear_with_placement(&pack, &run) {
        let mut err = CommandError::tutor("clear_refused");
        err.detail = serde_json::to_value(&e).ok();
        err.message = e.to_string();
        return Err(err);
    }
    let text = serde_json::to_string(&record).map_err(|_| CommandError::internal())?;
    let (pid, rev) = (request.pack_id.clone(), row.rev);
    let row = store.with(move |s| s.generated_update(&pid, rev, &text, now()))?;
    Ok(item_of(&row)?.0)
}

/// Clears the generated flag after a passing placement run.
#[tauri::command]
pub async fn generated_clear(
    store: State<'_, AppStore>,
    request: ClearRequest,
) -> Result<GeneratedItem, CommandError> {
    let store = store.inner().clone();
    let r = blocking(move || clear(&store, &request)).await;
    logged("generated_clear", r)
}

// ---- PDF import -----------------------------------------------------------------------

/// Reads a PDF the learner chose (also used by the fixture host's `--pdf`).
pub fn pdf_from_path(path: &std::path::Path) -> Result<PdfText, CommandError> {
    pdf::read_pdf(path).map_err(|e| match e {
        pdf::PdfError::Io(kind) => CommandError::file(&std::io::Error::from(kind)),
        other => CommandError::tutor(other.code()),
    })
}

/// Lets the learner pick a PDF in the native open dialog and returns its text; `null`
/// when cancelled. Errors: `not_pdf`, `no_text`, `too_large` in `detail.reason`.
#[tauri::command]
pub async fn pdf_import(app: AppHandle) -> Result<Option<PdfText>, CommandError> {
    let r = blocking(move || {
        use tauri_plugin_dialog::DialogExt;
        let picked = app
            .dialog()
            .file()
            .add_filter("PDF", &["pdf"])
            .blocking_pick_file();
        let Some(fp) = picked else {
            return Ok(None);
        };
        let path = fp
            .into_path()
            .map_err(|_| CommandError::invalid("file", "the chosen item is not a file"))?;
        pdf_from_path(&path).map(Some)
    })
    .await;
    logged("pdf_import", r)
}
