//! The learner's choice of model and effort, and the model a provider named in its last
//! successful reply.
//!
//! Effort and the named model are stored under their own `tutor_setting` keys, not inside
//! the profiles: an older build refuses a profile with a field it does not know, and simply
//! never reads these keys. Both say which profile shape they belong to, because an older
//! build may have changed the profile under the same ID since.

use std::collections::BTreeMap;

use atlas_tutor::adapters::{
    Adapter, AdapterError, BoxFuture, Collector, StopReason, reported_model_id,
};
use atlas_tutor::consent::{
    ApprovedRequest, Destination, Effort, ProviderKind, default_effort, effort_levels,
};
use atlas_tutor::meter::Usage;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use tauri::State;

use super::commands::{config, not_found, reconfiguring};
use super::{
    Inner, Provider, SETTING_PROVIDERS, SMOKE_PROVIDER, TutorConfig, TutorState, codes, now,
};
use crate::commands::{CommandError, logged};
use crate::store::AppStore;

const SETTING_EFFORTS: &str = "provider_efforts";
const SETTING_REPORTED: &str = "reported_models";

#[derive(Serialize, Deserialize)]
struct StoredEffort {
    kind: ProviderKind,
    effort: Effort,
}

/// A model ID a provider named, with the profile it named it for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Reported {
    kind: ProviderKind,
    endpoint: String,
    model: String,
    name: String,
}

impl Reported {
    fn belongs_to(&self, p: &Provider) -> bool {
        self.kind == p.kind && self.endpoint == p.endpoint && self.model == p.model
    }
}

impl Provider {
    /// The levels this profile's provider and model accept.
    pub fn efforts(&self) -> &'static [Effort] {
        effort_levels(self.kind, &self.endpoint, &self.model)
    }

    /// The level asked for without a choice of the learner; `None`: the provider's own.
    pub fn default_effort(&self) -> Option<Effort> {
        default_effort(self.kind, &self.model)
    }

    /// The destination with the learner's effort, else the app's: for the requests the
    /// learner waits for.
    /// [`Provider::destination`] leaves it out, so other requests are as they were.
    pub fn chosen(&self) -> Destination {
        Destination {
            effort: self.effort.or_else(|| self.default_effort()),
            ..self.destination()
        }
    }

    /// Forgets an effort the provider and model do not accept.
    pub(crate) fn drop_refused_effort(&mut self) {
        let accepted = self.efforts();
        self.effort = self.effort.filter(|e| accepted.contains(e));
    }
}

/// The entries of a stored map that still parse: a value from a newer build, or a damaged
/// one, costs that entry and not the profiles.
fn entries<T: serde::de::DeserializeOwned>(
    all: &BTreeMap<String, Value>,
    key: &str,
) -> impl Iterator<Item = (String, T)> {
    all.get(key)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(id, v)| Some((id.clone(), T::deserialize(v).ok()?)))
}

/// Applies the stored efforts and named models to the profiles just loaded.
pub(super) fn load(all: &BTreeMap<String, Value>, g: &mut Inner) {
    for (id, stored) in entries::<StoredEffort>(all, SETTING_EFFORTS) {
        if let Some(p) = g.providers.iter_mut().find(|p| p.id == id)
            && p.kind == stored.kind
        {
            p.effort = Some(stored.effort);
            p.drop_refused_effort();
        }
    }
    g.reported = entries::<Reported>(all, SETTING_REPORTED)
        .filter(|(_, r)| reported_model_id(&r.name).is_some())
        .collect();
    g.reported = belonging(&g.reported, &g.providers);
}

/// The named models that still belong to their profile.
fn belonging(
    reported: &BTreeMap<String, Reported>,
    providers: &[Provider],
) -> BTreeMap<String, Reported> {
    reported
        .iter()
        .filter(|(id, r)| providers.iter().any(|p| &p.id == *id && r.belongs_to(p)))
        .map(|(id, r)| (id.clone(), r.clone()))
        .collect()
}

/// Writes the profiles with their efforts and named models in one transaction. The smoke
/// profile is never written.
pub(super) fn write_providers(
    store: &AppStore,
    providers: &[Provider],
    reported: &BTreeMap<String, Reported>,
) -> Result<(), CommandError> {
    let real: Vec<&Provider> = providers
        .iter()
        .filter(|p| p.id != SMOKE_PROVIDER)
        .collect();
    let efforts: BTreeMap<&str, StoredEffort> = real
        .iter()
        .filter_map(|p| {
            let effort = p.effort?;
            let kind = p.kind;
            Some((p.id.as_str(), StoredEffort { kind, effort }))
        })
        .collect();
    let values = [
        (SETTING_PROVIDERS, json!(real)),
        (SETTING_EFFORTS, json!(efforts)),
        (SETTING_REPORTED, json!(belonging(reported, providers))),
    ];
    store.with(move |s| s.tutor_settings_set(&values, now()))
}

impl Inner {
    /// The model the provider named for this profile as it is now.
    pub(crate) fn reported_model(&self, p: &Provider) -> Option<String> {
        self.reported
            .get(&p.id)
            .filter(|r| r.belongs_to(p))
            .map(|r| r.name.clone())
    }

    /// Forgets the named models of profiles that changed or are gone.
    pub(crate) fn prune_reported(&mut self) {
        self.reported = belonging(&self.reported, &self.providers);
    }
}

impl TutorState {
    /// Records the model named in a reply to a request sent for `sent`, unless the profile
    /// has changed since. A failed write costs the name, not the reply.
    fn note_model(&self, store: &AppStore, sent: &Provider, name: String) {
        let Ok(mut g) = self.loaded(store) else {
            return;
        };
        let entry = Reported {
            kind: sent.kind,
            endpoint: sent.endpoint.clone(),
            model: sent.model.clone(),
            name,
        };
        let current = g.provider(&sent.id).is_some_and(|p| entry.belongs_to(p));
        if !current || g.reported.get(&sent.id) == Some(&entry) {
            return;
        }
        let mut next = g.reported.clone();
        next.insert(sent.id.clone(), entry);
        // Only its own key: a reply must not write the profiles over again.
        let value = json!(next);
        match store.with(move |s| s.tutor_setting_set(SETTING_REPORTED, &value, now())) {
            Ok(()) => g.reported = next,
            Err(e) => eprintln!("atlas-desktop: model name not stored error={}", e.code),
        }
    }
}

/// An adapter that keeps the model its provider named after a successful reply.
pub(super) struct Noting {
    pub(super) inner: Box<dyn Adapter>,
    pub(super) tutor: TutorState,
    pub(super) store: AppStore,
    /// The stored profile the request is for.
    pub(super) sent: Provider,
}

impl Adapter for Noting {
    fn destination(&self) -> &Destination {
        self.inner.destination()
    }

    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            let (usage, stop) = self.inner.send(req, out).await?;
            if stop != StopReason::Refusal
                && let Some(name) = out.model().map(str::to_owned)
            {
                let (tutor, store) = (self.tutor.clone(), self.store.clone());
                let sent = self.sent.clone();
                // Stored before the reply ends, so the view that asks next sees it.
                let _ = tauri::async_runtime::spawn_blocking(move || {
                    tutor.note_model(&store, &sent, name);
                })
                .await;
            }
            Ok((usage, stop))
        })
    }
}

/// `Some(value)` for a present field, so `null` (reset or unbind) and absent (keep) differ.
pub(super) fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

/// `{ provider_id, model?, effort? }`: absent keeps, `null` resets to the default.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSetRequest {
    /// Profile ID.
    pub provider_id: String,
    /// Model name.
    #[serde(default, deserialize_with = "present")]
    pub model: Option<Option<String>>,
    /// One of the profile's `efforts`.
    #[serde(default, deserialize_with = "present")]
    pub effort: Option<Option<String>>,
}

/// The profile as it would be after the request.
fn changed(p: &Provider, request: ModelSetRequest) -> Result<Provider, CommandError> {
    let mut next = p.clone();
    if let Some(model) = request.model {
        next.model = model.unwrap_or_default().trim().to_owned();
    }
    next.destination()
        .check()
        .map_err(|e| CommandError::tutor(codes::destination(&e)))?;
    match request.effort {
        None => next.drop_refused_effort(),
        Some(None) => next.effort = None,
        Some(Some(word)) => {
            let found = next.efforts().iter().copied().find(|e| e.as_str() == word);
            next.effort = Some(found.ok_or_else(|| {
                CommandError::invalid("effort", "this provider and model do not accept it")
            })?);
        }
    }
    Ok(next)
}

/// Changes the model and effort of a profile and nothing else: the endpoint and the program
/// stay, so nothing needs to be confirmed again and the key is kept.
#[tauri::command]
pub async fn tutor_model_set(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
    request: ModelSetRequest,
) -> Result<TutorConfig, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    let r = reconfiguring(tutor.spare.clone(), move || {
        let mut g = tutor.loaded(&store)?;
        let p = g
            .provider(&request.provider_id)
            .ok_or_else(|| not_found("provider"))?;
        let next = changed(p, request)?;
        let mut providers = g.providers.clone();
        if let Some(q) = providers.iter_mut().find(|q| q.id == next.id) {
            *q = next;
        }
        // Stored first, then swapped in, so a failed write leaves memory as it was.
        write_providers(&store, &providers, &g.reported)?;
        g.providers = providers;
        g.prune_reported();
        Ok(config(&tutor, &g))
    })
    .await;
    logged("tutor_model_set", r)
}
