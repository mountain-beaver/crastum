//! Stage 05ui: the tutor in the desktop host. Provider profiles, slots, the keyring
//! opt-in and instruction overrides persist in the store's `tutor_setting` table; keys
//! live in memory (and, after a separate consent, in the OS keyring), never in SQLite,
//! logs, errors, events or exports. Requests are built from what the store holds
//! (`atlas_tutor::task_context`), previewed, approved by digest and run with the
//! adapters of `atlas-tutor`; every model request leaves one row in `meter_record`.
//!
//! The commands are in [`commands`] and re-exported into `crate::commands`.

pub mod address;
pub mod chat;
pub mod codes;
pub mod commands;
pub mod converse;
pub mod detect;
pub mod keyring;
pub mod pdf;
pub mod practice;
pub mod program;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

use atlas_core::model::check_id;
use atlas_core::pack::{Pack, PackSummary};
use atlas_store::{GeneratedRow, Store};
use atlas_tutor::adapters::{
    Adapter, AnthropicAdapter, Cancel, CliAdapter, CliKind, OllamaAdapter, OpenAiAdapter,
    find_in_path, host_env, wait_path_discovery,
};
use atlas_tutor::consent::{ConsentPolicy, Destination, PreparedRequest, ProviderKind};
use atlas_tutor::context::SkillContext;
use atlas_tutor::generate::{DraftRequest, GeneratedPack, GeneratedRecord, PlacementPass};
use atlas_tutor::meter::{Meter, MeterRecord};
use atlas_tutor::practice::PRACTICE_PROMPT_VERSION;
use atlas_tutor::registry::{Registry, SkillId};
use atlas_tutor::secret::{MemoryStore, Secret, SecretStore};
use atlas_tutor::slots::{ModelSlots, Slot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::CommandError;
use crate::store::{AppStore, now};
use crate::tutor::keyring::{KeyringBackend, KeyringSlot, KeyringStore};

/// Longest wait for the login shell's `PATH` when a program is not found without it.
const PATH_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Profile ID the debug-only native smoke registers (`ATLAS_SMOKE_TUTOR`).
pub const SMOKE_PROVIDER: &str = "p-smoke";
/// Longest key accepted (bytes).
pub const MAX_KEY_BYTES: usize = 512;
/// Longest learner text of one request (bytes).
pub const MAX_LEARNER_TEXT_BYTES: usize = 8 * 1024;
/// Most provider profiles.
pub const MAX_PROVIDERS: usize = 32;
/// Meter rows in `tutor_meter_get`.
pub const RECENT_METER_ROWS: u32 = 50;

const SETTING_PROVIDERS: &str = "providers";
const SETTING_SLOTS: &str = "slots";
const SETTING_KEYRING: &str = "keyring";
const SETTING_INSTRUCTIONS: &str = "instructions";

/// A provider profile as stored (no key).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    /// Profile ID (chosen by the UI, atlas-core ID rules).
    pub id: String,
    /// Adapter kind.
    pub kind: ProviderKind,
    /// The learner's label.
    pub label: String,
    /// Base URL or absolute program path.
    pub endpoint: String,
    /// Model name (may be empty for a CLI's default).
    pub model: String,
    /// Fixed arguments of a custom CLI.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// How often requests are confirmed (D-101); profiles stored before MVP v2 have none.
    #[serde(default)]
    pub consent_policy: ConsentPolicy,
}

impl Provider {
    /// The destination of this profile.
    pub fn destination(&self) -> Destination {
        Destination {
            provider: self.kind,
            endpoint: self.endpoint.clone(),
            model: self.model.clone(),
            args: self.args.clone(),
        }
    }
}

/// Slot bindings by profile ID.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotsView {
    /// Strong slot.
    pub strong: Option<String>,
    /// Cheap slot.
    pub cheap: Option<String>,
    /// Vision slot.
    pub vision: Option<String>,
}

impl SlotsView {
    fn get(&self, slot: Slot) -> Option<&String> {
        match slot {
            Slot::Strong => self.strong.as_ref(),
            Slot::Cheap => self.cheap.as_ref(),
            Slot::Vision => self.vision.as_ref(),
        }
    }

    /// Binds `id` to the strong and cheap slots that are empty.
    fn fill(&mut self, id: &str) {
        for s in [&mut self.strong, &mut self.cheap] {
            s.get_or_insert_with(|| id.to_owned());
        }
    }

    /// Makes `id` the active provider. Two different providers in the strong and cheap
    /// slots are the learner's own arrangement: then only the chat slot changes.
    fn activate(&mut self, id: &str) {
        let separate = self.strong.is_some() && self.cheap.is_some() && self.strong != self.cheap;
        self.cheap = Some(id.to_owned());
        if !separate {
            self.strong = Some(id.to_owned());
        }
    }

    fn unbind(&mut self, id: &str) {
        for s in [&mut self.strong, &mut self.cheap, &mut self.vision] {
            if s.as_deref() == Some(id) {
                *s = None;
            }
        }
    }
}

/// A provider profile for the view: never the key, only whether one is set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderView {
    /// Profile ID.
    pub id: String,
    /// Adapter kind.
    pub kind: ProviderKind,
    /// Label.
    pub label: String,
    /// Endpoint or program path.
    pub endpoint: String,
    /// Model.
    pub model: String,
    /// Fixed arguments of a custom CLI.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// How often requests are confirmed.
    pub consent_policy: ConsentPolicy,
    /// A key is held for this profile.
    pub has_key: bool,
    /// The key is also in the OS keyring (survives a restart).
    pub key_persistent: bool,
}

/// The keyring opt-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KeyringView {
    /// A platform keyring is usable on this system.
    pub available: bool,
    /// The learner enabled it (separate consent).
    pub enabled: bool,
}

/// What the Settings > Models form offers per kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KindInfo {
    /// Kind.
    pub kind: ProviderKind,
    /// Offered for new profiles: a known CLI only while its program is found.
    pub offered: bool,
    /// A key is needed (Anthropic) or optional (OpenAI-compatible): true for both.
    pub needs_key: bool,
    /// Suggested endpoint (for a CLI: the program found in PATH, or empty).
    pub default_endpoint: String,
    /// Why it is not offered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    /// What to run in a terminal to sign in to a CLI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<&'static str>,
}

/// `tutor_config_get`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TutorConfig {
    /// Profiles.
    pub providers: Vec<ProviderView>,
    /// Slots.
    pub slots: SlotsView,
    /// The provider that answers in the chat (the cheap slot).
    pub active: Option<String>,
    /// Keyring.
    pub keyring: KeyringView,
    /// Kinds.
    pub kinds: Vec<KindInfo>,
    /// Date of the price table used for cost estimates.
    pub price_table_date: &'static str,
}

/// A request between preview and run (or cancel).
#[derive(Debug, Clone)]
pub enum Pending {
    /// A skill request.
    Skill {
        /// The prepared request (what the preview showed).
        prepared: Box<PreparedRequest>,
        /// Its context (hidden part kept for validation).
        ctx: Box<SkillContext>,
        /// The profile it was prepared for.
        provider: String,
    },
    /// A turn of the Studio conversation (stage MVP).
    Conversation {
        /// The prepared request (what the preview showed).
        prepared: Box<PreparedRequest>,
        /// The profile it was prepared for.
        provider: String,
    },
    /// A free chat message (MVP v2).
    Chat {
        /// The prepared request (what the preview showed).
        prepared: Box<PreparedRequest>,
        /// The learner's message, stored when it is sent.
        request: Box<atlas_tutor::chat::ChatRequest>,
        /// The profile it was prepared for.
        provider: String,
    },
    /// The tasks of a practice or the feedback on an answer (D-103).
    Practice {
        /// The prepared request (what the preview showed).
        prepared: Box<PreparedRequest>,
        /// What it asks for.
        ask: Box<practice::Ask>,
        /// The profile it was prepared for.
        provider: String,
    },
    /// A pack draft.
    Draft {
        /// The prepared first draft.
        prepared: Box<PreparedRequest>,
        /// The learner's request.
        req: Box<DraftRequest>,
        /// The profile it was prepared for.
        provider: String,
    },
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the keys.
        f.debug_struct("Inner")
            .field("providers", &self.providers.len())
            .field("pending", &self.pending.len())
            .field("running", &self.running.len())
            .finish_non_exhaustive()
    }
}

/// Everything the tutor holds between commands.
#[derive(Default)]
pub struct Inner {
    loaded: bool,
    pub(crate) providers: Vec<Provider>,
    pub(crate) slots: SlotsView,
    pub(crate) keyring_enabled: bool,
    pub(crate) instructions: BTreeMap<SkillId, String>,
    keys: MemoryStore,
    /// What each held key is bound to ([`key_binding`] of its profile when it was set).
    bindings: BTreeMap<String, Binding>,
    persisted: BTreeSet<String>,
    pub(crate) pending: BTreeMap<String, Pending>,
    pub(crate) running: BTreeMap<String, Cancel>,
    pub(crate) session: Meter,
    pub(crate) accepted: BTreeMap<String, GeneratedPack>,
    /// "Allow for this topic" grants of the conversation (D-79), in memory only.
    pub(crate) grants: BTreeMap<atlas_tutor::converse::Topic, converse::Grant>,
    /// The same for free chat under the `topic` policy, by thread.
    pub(crate) chat_grants: BTreeMap<String, converse::Grant>,
    /// Programs the learner chose in the open dialog, for a custom CLI.
    pub(crate) picked: BTreeSet<String>,
    /// Addresses the learner confirmed in the host's dialog, each for one save.
    pub(crate) confirmed: BTreeSet<String>,
}

/// Managed tutor state.
pub struct TutorState {
    inner: Arc<Mutex<Inner>>,
    backend: KeyringBackend,
    keyring: Arc<KeyringSlot>,
    smoke: Option<Provider>,
    registry: Arc<Registry>,
    /// `PATH` used to find CLI programs (tests set their own; the app reads its env).
    path: Option<Arc<str>>,
    /// Where a local Ollama is looked for (tests set their own).
    ollama: Arc<str>,
}

impl std::fmt::Debug for TutorState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TutorState")
    }
}

impl Clone for TutorState {
    fn clone(&self) -> Self {
        TutorState {
            inner: self.inner.clone(),
            backend: self.backend.clone(),
            keyring: self.keyring.clone(),
            smoke: self.smoke.clone(),
            registry: self.registry.clone(),
            path: self.path.clone(),
            ollama: self.ollama.clone(),
        }
    }
}

fn setting<T: serde::de::DeserializeOwned + Default>(
    all: &BTreeMap<String, Value>,
    key: &str,
) -> Result<T, CommandError> {
    match all.get(key) {
        None => Ok(T::default()),
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| {
            CommandError::from(atlas_store::StoreError::Corrupt {
                detail: "a stored tutor setting does not match its shape",
            })
        }),
    }
}

impl TutorState {
    /// A tutor with the given keyring backend.
    pub fn new(backend: KeyringBackend) -> TutorState {
        TutorState {
            inner: Arc::new(Mutex::new(Inner::default())),
            backend,
            keyring: Arc::new(KeyringSlot::default()),
            smoke: None,
            registry: Arc::new(Registry::builtin()),
            path: None,
            ollama: Arc::from(atlas_tutor::adapters::OLLAMA_DEFAULT),
        }
    }

    /// Cancels every running request and waits, at most `limit`, until each has ended its
    /// program, stored what it has and removed its private folder.
    pub fn stop_all(&self, limit: std::time::Duration) {
        let lock = || self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for cancel in lock().running.values() {
            cancel.cancel();
        }
        let end = std::time::Instant::now() + limit;
        while !lock().running.is_empty() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Finds CLI programs in this `PATH` instead of the process environment (tests).
    pub fn with_path(mut self, path: &str) -> TutorState {
        self.path = Some(Arc::from(path));
        self
    }

    /// Looks for a local Ollama at this endpoint instead of its default one (tests).
    pub fn with_ollama(mut self, endpoint: &str) -> TutorState {
        self.ollama = Arc::from(endpoint);
        self
    }

    pub(crate) fn ollama_endpoint(&self) -> &str {
        &self.ollama
    }

    /// The program of a known CLI kind, found by the host in `PATH` (never a path from the
    /// page). A custom CLI has none: its path is the learner's.
    pub fn resolve_program(&self, kind: ProviderKind) -> Option<String> {
        self.find_program(CliKind::of(kind)?.program()?)
    }

    /// The absolute path of `program` in `PATH`. A program not found while the login shell
    /// is still being asked for its `PATH` is looked for again when it has answered, so this
    /// may block for [`PATH_WAIT`].
    pub(crate) fn find_program(&self, program: &str) -> Option<String> {
        let found = match &self.path {
            Some(p) => find_in_path(program, &[("PATH".to_owned(), p.to_string())]),
            None => find_in_path(program, &host_env()).or_else(|| {
                wait_path_discovery(PATH_WAIT);
                find_in_path(program, &host_env())
            }),
        };
        found.map(|p| p.display().to_string())
    }

    /// The profile as it is used now: for a CLI kind the endpoint is the program the host
    /// resolves at this moment (a stored path is never spawned); `cli_not_installed` without
    /// one. A custom CLI keeps the learner's path, which must still be a file.
    pub fn effective(&self, p: &Provider) -> Result<Provider, &'static str> {
        if !is_cli(p.kind) {
            return Ok(p.clone());
        }
        if p.kind == ProviderKind::CustomCli {
            let found = std::path::Path::new(&p.endpoint).is_file();
            return found.then(|| p.clone()).ok_or("cli_not_installed");
        }
        let program = self.resolve_program(p.kind).ok_or("cli_not_installed")?;
        Ok(Provider {
            endpoint: program,
            ..p.clone()
        })
    }

    /// Debug-only native smoke: a loopback provider `p-smoke` bound to the strong and
    /// cheap slots, in memory (not persisted).
    pub fn with_smoke(mut self, p: Provider) -> TutorState {
        self.smoke = Some(p);
        self
    }

    /// The skill registry.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub(crate) fn keyring(&self) -> Option<&KeyringStore> {
        self.keyring.get(&self.backend)
    }

    pub(crate) fn lock_plain(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The state, loaded from the store on first use. Lock order: tutor, then store.
    pub(crate) fn loaded(&self, store: &AppStore) -> Result<MutexGuard<'_, Inner>, CommandError> {
        let mut g = self.lock_plain();
        if !g.loaded {
            let all = store.with(|s| s.tutor_settings())?;
            g.providers = setting(&all, SETTING_PROVIDERS)?;
            g.slots = setting(&all, SETTING_SLOTS)?;
            g.keyring_enabled = setting(&all, SETTING_KEYRING)?;
            let instructions: BTreeMap<String, String> = setting(&all, SETTING_INSTRUCTIONS)?;
            g.instructions = instructions
                .into_iter()
                .filter_map(|(k, v)| SkillId::parse(&k).map(|s| (s, v)))
                .collect();
            if g.keyring_enabled
                && let Some(k) = self.keyring()
            {
                let profiles: Vec<Provider> = g.providers.clone();
                for p in profiles {
                    if let Ok(Some(stored)) = k.try_get(&p.id) {
                        match unseal(&stored, &key_binding(&p)) {
                            Some(secret) => g.set_key(&p.id, secret, key_binding(&p), true),
                            // Bound to another kind or origin (or an old format): never
                            // used, and removed when possible.
                            None => {
                                let _ = k.try_remove(&p.id);
                            }
                        }
                    }
                }
            }
            if let Some(p) = &self.smoke {
                g.providers.retain(|q| q.id != p.id);
                g.providers.push(p.clone());
                g.slots.strong = Some(p.id.clone());
                g.slots.cheap = Some(p.id.clone());
            }
            g.loaded = true;
        }
        Ok(g)
    }
}

impl Inner {
    pub(crate) fn provider(&self, id: &str) -> Option<&Provider> {
        self.providers.iter().find(|p| p.id == id)
    }

    /// The key of a profile, only while it is bound to the profile's current kind and
    /// endpoint origin (pass the effective profile when sending).
    pub(crate) fn key_for(&self, p: &Provider) -> Option<Secret> {
        if self.bindings.get(&p.id) != Some(&key_binding(p)) {
            return None;
        }
        self.keys.get(&p.id)
    }

    pub(crate) fn set_key(&mut self, id: &str, key: Secret, binding: Binding, persisted: bool) {
        self.keys.set(id, key);
        self.bindings.insert(id.to_owned(), binding);
        if persisted {
            self.persisted.insert(id.to_owned());
        } else {
            self.persisted.remove(id);
        }
    }

    pub(crate) fn clear_key(&mut self, id: &str) {
        self.keys.remove(id);
        self.bindings.remove(id);
        self.persisted.remove(id);
    }

    pub(crate) fn set_persisted(&mut self, id: &str, yes: bool) {
        if yes {
            self.persisted.insert(id.to_owned());
        } else {
            self.persisted.remove(id);
        }
    }

    pub(crate) fn provider_ids_with_keys(&self) -> Vec<String> {
        self.providers
            .iter()
            .filter(|p| self.key_for(p).is_some())
            .map(|p| p.id.clone())
            .collect()
    }

    pub(crate) fn view(&self, p: &Provider) -> ProviderView {
        ProviderView {
            id: p.id.clone(),
            kind: p.kind,
            label: p.label.clone(),
            endpoint: p.endpoint.clone(),
            model: p.model.clone(),
            args: p.args.clone(),
            consent_policy: p.consent_policy,
            has_key: self.key_for(p).is_some(),
            key_persistent: self.persisted.contains(&p.id),
        }
    }

    /// The slot bindings as destinations (for `network_label`).
    pub(crate) fn model_slots(&self) -> ModelSlots {
        let d = |id: Option<&String>| {
            id.and_then(|id| self.provider(id))
                .map(Provider::destination)
        };
        ModelSlots {
            strong: d(self.slots.strong.as_ref()),
            cheap: d(self.slots.cheap.as_ref()),
            vision: d(self.slots.vision.as_ref()),
        }
    }

    /// The profile bound to a slot.
    pub(crate) fn bound(&self, slot: Slot) -> Option<&Provider> {
        self.slots.get(slot).and_then(|id| self.provider(id))
    }

    pub(crate) fn instruction_override(
        &self,
        skill: SkillId,
    ) -> Option<atlas_tutor::registry::InstructionOverride> {
        self.instructions
            .get(&skill)
            .map(|t| atlas_tutor::registry::InstructionOverride {
                skill,
                text: t.clone(),
            })
    }

    /// Persists one setting (tutor lock held; store lock taken inside).
    pub(crate) fn persist(&self, store: &AppStore, key: &str) -> Result<(), CommandError> {
        let value = match key {
            SETTING_PROVIDERS => {
                // The smoke profile is never written.
                let real: Vec<&Provider> = self
                    .providers
                    .iter()
                    .filter(|p| p.id != SMOKE_PROVIDER)
                    .collect();
                json!(real)
            }
            SETTING_SLOTS => json!(self.slots),
            SETTING_KEYRING => json!(self.keyring_enabled),
            _ => instructions_json(&self.instructions),
        };
        persist_value(store, key, value)
    }

    /// Replaces the slot bindings: stored first, then swapped in, so a failed write leaves
    /// memory as it was.
    pub(crate) fn commit_slots(
        &mut self,
        store: &AppStore,
        next: SlotsView,
    ) -> Result<(), CommandError> {
        persist_value(store, SETTING_SLOTS, json!(next))?;
        self.slots = next;
        Ok(())
    }

    /// Replaces the instruction overrides: stored first, then swapped in.
    pub(crate) fn commit_instructions(
        &mut self,
        store: &AppStore,
        next: BTreeMap<SkillId, String>,
    ) -> Result<(), CommandError> {
        persist_value(store, SETTING_INSTRUCTIONS, instructions_json(&next))?;
        self.instructions = next;
        Ok(())
    }
}

fn instructions_json(m: &BTreeMap<SkillId, String>) -> Value {
    let m: BTreeMap<&str, &String> = m.iter().map(|(k, v)| (k.as_str(), v)).collect();
    json!(m)
}

/// Writes one setting value (store lock taken inside).
fn persist_value(store: &AppStore, key: &str, value: Value) -> Result<(), CommandError> {
    let key = key.to_owned();
    store.with(move |s| s.tutor_setting_set(&key, &value, now()))
}

pub(crate) const KEY_PROVIDERS: &str = SETTING_PROVIDERS;
pub(crate) const KEY_SLOTS: &str = SETTING_SLOTS;
pub(crate) const KEY_KEYRING: &str = SETTING_KEYRING;

/// Debug-only native smoke (`ATLAS_SMOKE_TUTOR="<kind>|<endpoint>|<model>"`): kind
/// `openai_compatible` or `ollama`, a plain-http loopback endpoint and a model. Anything
/// else is refused.
pub fn parse_smoke_tutor(v: &str) -> Option<Provider> {
    let mut parts = v.splitn(3, '|');
    let (kind, endpoint, model) = (parts.next()?, parts.next()?, parts.next()?);
    let kind = match kind {
        "openai_compatible" => ProviderKind::OpenAiCompatible,
        "ollama" => ProviderKind::Ollama,
        _ => return None,
    };
    let rest = endpoint.strip_prefix("http://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next()?,
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    };
    if !matches!(host, "127.0.0.1" | "localhost" | "::1") {
        return None;
    }
    let p = Provider {
        id: SMOKE_PROVIDER.into(),
        kind,
        label: "Smoke model".into(),
        endpoint: endpoint.into(),
        model: model.into(),
        args: Vec::new(),
        consent_policy: ConsentPolicy::default(),
    };
    p.destination().check().ok()?;
    Some(p)
}

/// A CLI kind (its endpoint is a program: found by the host, or named by the learner for a
/// custom CLI).
pub fn is_cli(kind: ProviderKind) -> bool {
    kind.is_cli()
}

/// What a key is bound to.
pub type Binding = (ProviderKind, String);

/// The keyring value: the key with its binding, so a key is never used for another
/// kind or origin even when an entry outlives its profile.
pub fn seal(secret: &Secret, binding: &Binding) -> Secret {
    Secret::new(
        json!({ "kind": binding.0, "origin": binding.1, "key": secret.expose() }).to_string(),
    )
}

/// The key of a keyring value, only when it is bound to `binding`.
pub fn unseal(stored: &Secret, binding: &Binding) -> Option<Secret> {
    let v: Value = serde_json::from_str(stored.expose()).ok()?;
    let kind: ProviderKind = serde_json::from_value(v.get("kind")?.clone()).ok()?;
    let origin = v.get("origin")?.as_str()?;
    if kind != binding.0 || origin != binding.1 {
        return None;
    }
    Some(Secret::new(v.get("key")?.as_str()?))
}

/// What only the learner may choose, never the page: a program to run, an unknown address.
fn check_choice(
    g: &mut Inner,
    p: &Provider,
    existing: Option<&Provider>,
) -> Result<(), crate::commands::CommandError> {
    program::check_picked(g, p, existing)?;
    address::check_confirmed(g, p, existing)
}

/// What a key is bound to: the kind and the endpoint origin (scheme, host and effective
/// port; for a CLI the program path). A change of either forgets the key.
pub fn key_binding(p: &Provider) -> Binding {
    let origin = match p.kind {
        kind if is_cli(kind) => p.endpoint.clone(),
        _ => match atlas_tutor::consent::parse_endpoint(&p.endpoint) {
            Ok(e) => {
                let port = e.port.unwrap_or(if e.scheme == "https" { 443 } else { 80 });
                format!("{}://{}:{port}", e.scheme, e.host)
            }
            // Unparseable: never equal to anything, so the key is dropped.
            Err(_) => format!("invalid:{}", p.endpoint),
        },
    };
    (p.kind, origin)
}

/// The kinds the form offers, with their default endpoints (for a CLI kind the program
/// the host found in `PATH`, which is the only program it will run).
pub fn kinds(t: &TutorState) -> Vec<KindInfo> {
    let program = |kind: ProviderKind| t.resolve_program(kind).unwrap_or_default();
    ProviderKind::ALL
        .iter()
        .map(|&kind| {
            let default_endpoint = match kind {
                ProviderKind::Anthropic => atlas_tutor::meter::ANTHROPIC_API.to_owned(),
                ProviderKind::OpenAiCompatible => "https://api.openai.com/v1".to_owned(),
                ProviderKind::Ollama => atlas_tutor::adapters::OLLAMA_DEFAULT.to_owned(),
                kind @ (ProviderKind::ClaudeCli
                | ProviderKind::GeminiCli
                | ProviderKind::CodexCli) => program(kind),
                ProviderKind::CustomCli => String::new(),
            };
            let offered =
                kind == ProviderKind::CustomCli || !is_cli(kind) || !default_endpoint.is_empty();
            KindInfo {
                kind,
                offered,
                needs_key: matches!(
                    kind,
                    ProviderKind::Anthropic | ProviderKind::OpenAiCompatible
                ),
                default_endpoint,
                reason: (!offered).then_some("cli_not_installed"),
                sign_in: codes::sign_in_command(kind),
            }
        })
        .collect()
}

/// The adapter for a profile as configured now: pass [`TutorState::effective`] (a change
/// after the preview, including another resolved program, is caught by
/// `check_destination` at send time).
pub fn adapter_for(p: &Provider, key: Option<Secret>) -> Result<Box<dyn Adapter>, &'static str> {
    let dest = p.destination();
    let bad = |e: atlas_tutor::consent::DestinationError| codes::destination(&e);
    Ok(match p.kind {
        ProviderKind::Anthropic => Box::new(AnthropicAdapter::new(dest, key).map_err(bad)?),
        ProviderKind::OpenAiCompatible => Box::new(OpenAiAdapter::new(dest, key).map_err(bad)?),
        ProviderKind::Ollama => Box::new(OllamaAdapter::new(dest).map_err(bad)?),
        ProviderKind::ClaudeCli
        | ProviderKind::GeminiCli
        | ProviderKind::CodexCli
        | ProviderKind::CustomCli => {
            let cli = CliKind::of(p.kind).ok_or("spawn_failed")?;
            if !std::path::Path::new(&dest.endpoint).is_file() {
                return Err("cli_not_installed");
            }
            let a = CliAdapter::new(cli, dest).map_err(bad)?;
            Box::new(match (cli.key_env(), key) {
                (Some(name), Some(k)) => a.with_secret_env(name, k),
                _ => a,
            })
        }
    })
}

/// A meter record as JSON with its reason code.
pub fn record_json(r: &MeterRecord, code: &str) -> Value {
    let mut v = serde_json::to_value(r).unwrap_or(Value::Null);
    if let Value::Object(m) = &mut v {
        m.insert("code".into(), Value::from(code));
    }
    v
}

/// The store row of a meter record.
pub fn meter_row(r: &MeterRecord, code: &str) -> atlas_store::NewMeterRecord {
    let name = |v: Value| v.as_str().unwrap_or("unknown").to_owned();
    atlas_store::NewMeterRecord {
        request_id: r.request_id.clone(),
        skill: r.skill.as_str().to_owned(),
        provider: name(serde_json::to_value(r.provider).unwrap_or(Value::Null)),
        model: r.model.clone(),
        outcome: name(serde_json::to_value(r.outcome).unwrap_or(Value::Null)),
        code: code.to_owned(),
        duration_ms: r.duration_ms,
        usage: serde_json::to_value(r.usage).unwrap_or(Value::Null),
        cost: serde_json::to_value(r.cost).unwrap_or(Value::Null),
    }
}

/// A fresh pack identifier for a draft (`gen.` and 32 hex digits).
pub fn new_pack_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut out = String::from("gen.");
    for i in 0..2u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        h.write_u64(i);
        h.write_u128(now().0 as u128);
        h.write_u32(std::process::id());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    debug_assert!(check_id(&out).is_ok());
    out
}

/// A task of a generated pack in the review screen (no answer key).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewTask {
    /// Task ID.
    pub id: String,
    /// Graph node (the task itself in schema 2).
    pub node: String,
    /// Prompt.
    pub prompt: String,
    /// The kind of answer (`numeric`, `choice`, ...), never the answer.
    pub answer_kind: String,
}

/// A graph node of a generated pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PreviewNode {
    /// ID.
    pub id: String,
    /// Title.
    pub title: String,
    /// Prerequisites.
    pub requires: Vec<String>,
}

/// A cited source (the learner's own excerpt).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PreviewSource {
    /// Title.
    pub title: String,
    /// Location of the excerpt.
    pub location: Value,
}

/// An accepted draft as the review screen shows it: no answer keys, no misconceptions.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GeneratedPreview {
    /// Pack ID.
    pub pack_id: String,
    /// Revision.
    pub rev: u32,
    /// Digest.
    pub digest: String,
    /// Title.
    pub title: String,
    /// Goal task IDs.
    pub goals: Vec<String>,
    /// Graph.
    pub nodes: Vec<PreviewNode>,
    /// Tasks.
    pub tasks: Vec<PreviewTask>,
    /// Sources.
    pub sources: Vec<PreviewSource>,
    /// Where it came from (prompt version, provider, model, attempts, topic).
    pub origin: Value,
}

/// The review view of a generated pack.
pub fn preview_of(pack: &Pack, record: &GeneratedRecord) -> GeneratedPreview {
    let kind = |t: &atlas_core::pack::Task| {
        serde_json::to_value(&t.answer)
            .ok()
            .and_then(|v| v.get("kind").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_default()
    };
    GeneratedPreview {
        pack_id: pack.id().as_str().to_owned(),
        rev: pack.rev().0,
        digest: pack.digest().to_owned(),
        title: pack.title().to_owned(),
        goals: pack.goals().iter().map(|g| g.as_str().to_owned()).collect(),
        nodes: pack
            .tasks()
            .iter()
            .map(|t| PreviewNode {
                id: t.id.as_str().to_owned(),
                title: t.title.clone(),
                requires: t.requires.iter().map(|r| r.as_str().to_owned()).collect(),
            })
            .collect(),
        tasks: pack
            .tasks()
            .iter()
            .map(|t| PreviewTask {
                id: t.id.as_str().to_owned(),
                node: t.id.as_str().to_owned(),
                prompt: t.prompt.clone(),
                answer_kind: kind(t),
            })
            .collect(),
        sources: pack
            .sources()
            .iter()
            .flat_map(|s| {
                s.excerpts.iter().map(|e| PreviewSource {
                    title: s.title.clone(),
                    location: serde_json::to_value(&e.location).unwrap_or(Value::Null),
                })
            })
            .collect(),
        origin: serde_json::to_value(&record.origin).unwrap_or(Value::Null),
    }
}

/// A stored generated pack for the library and the lesson.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GeneratedItem {
    /// Pack ID.
    pub pack_id: String,
    /// Revision.
    pub rev: u32,
    /// Digest.
    pub digest: String,
    /// Title.
    pub title: String,
    /// Still marked generated (no passing placement yet).
    pub generated: bool,
    /// Short tasks of "Check understanding", not a lesson.
    pub practice: bool,
    /// When it was saved (UTC ms).
    pub saved_utc: i64,
    /// The placement run that cleared the flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<PlacementPass>,
    /// Key-free summary (tasks as shown, no answers).
    pub summary: PackSummary,
}

/// The item of a stored row; its record is re-read with unknown fields refused.
pub fn item_of(row: &GeneratedRow) -> Result<(GeneratedItem, GeneratedRecord), CommandError> {
    let record: GeneratedRecord = serde_json::from_value(row.record.clone()).map_err(|_| {
        CommandError::from(atlas_store::StoreError::Corrupt {
            detail: "a generated record does not match its shape",
        })
    })?;
    if record.digest != row.digest || record.pack_id != row.pack_id || record.rev != row.rev {
        return Err(atlas_store::StoreError::Corrupt {
            detail: "a generated record does not match its pack",
        }
        .into());
    }
    Ok((
        GeneratedItem {
            pack_id: row.pack_id.clone(),
            rev: row.rev,
            digest: row.digest.clone(),
            title: row.summary.title.clone(),
            generated: record.generated,
            practice: record.origin.prompt_version == PRACTICE_PROMPT_VERSION,
            saved_utc: row.saved_utc,
            placement: record.placement.clone(),
            summary: row.summary.clone(),
        },
        record,
    ))
}

/// Skills the learner turned off.
pub fn skills_off(s: &mut Store) -> Result<Vec<String>, atlas_store::StoreError> {
    Ok(s.preferences()?.skills_off)
}
