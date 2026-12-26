//! Programs that connect themselves (D-130, D-131): Claude Code, Codex and OpenCode, when they are installed and
//! say themselves that they are signed in. The program is the consent, as a pressed Connect was
//! before: nothing of the learner goes to it until the learner asks something. One the learner
//! removed stays away until the learner connects it by hand.

use std::sync::Arc;
use std::time::{Duration, Instant};

use atlas_tutor::adapters::probe::{
    Account, VersionState, account, needs_model, version_matters, version_state,
};
use atlas_tutor::adapters::subscription::{Subscription, subscription};
use atlas_tutor::adapters::{CliKind, host_env};
use atlas_tutor::consent::{ConsentPolicy, ProviderKind};
use serde::Serialize;
use tauri::State;

use super::commands::{blocking, reconfiguring};
use super::detect::{VERSION_LIMIT, destination};
use super::{Inner, KEY_AUTO_OFF, KEY_PROVIDERS, MAX_PROVIDERS, Provider, TutorState};
use crate::commands::{CommandError, logged};
use crate::store::AppStore;

/// The programs, in the order in which they would answer when nothing is chosen, each with the
/// ID and the label of its profile.
const PROGRAMS: [(CliKind, &str, &str); 3] = [
    (CliKind::Claude, "p-claude", "Claude Code CLI"),
    (CliKind::Codex, "p-codex", "Codex CLI"),
    (CliKind::OpenCode, "p-opencode", "OpenCode CLI"),
];
/// Time for one program to give its version and its sign-in.
pub(super) const LIMIT: Duration = Duration::from_secs(15);

/// Time for one program to tell about its subscription (Claude Code asks its server: 3 s).
const TELL_LIMIT: Duration = Duration::from_secs(12);

/// `tutor_subscriptions`: one connected program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProgramSubscription {
    /// The kind it is connected as.
    pub kind: ProviderKind,
    /// What it says; empty where it does not.
    #[serde(flatten)]
    pub says: Subscription,
}

/// A signed-in program that may connect itself.
struct Found {
    kind: CliKind,
    path: String,
    model: String,
}

/// What was found out about one program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProgramState {
    /// The kind it connects as.
    pub kind: ProviderKind,
    /// `ok` when it is signed in; `cli_not_installed`, `cli_not_authenticated` or another
    /// reason code; `off` when it was not asked, because the learner removed it.
    pub code: &'static str,
    /// The plan it names (`max`, `chatgpt`), or `api_key` when each use is paid.
    pub plan: Option<String>,
    /// The learner removed it: it does not connect itself.
    pub off: bool,
}

/// `tutor_connect_found`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ConnectFound {
    /// The profiles made by this call.
    pub connected: Vec<String>,
    /// Every program looked at; empty in a host that connects nothing by itself.
    pub programs: Vec<ProgramState>,
}

/// One look at a time: the window may ask again while the programs still answer.
#[derive(Clone, Default)]
pub(super) struct AutoConnect {
    on: bool,
    one: Arc<tauri::async_runtime::Mutex<()>>,
}

impl TutorState {
    /// Programs that are signed in connect themselves (the app; off in tests that do not ask).
    pub fn with_auto_connect(mut self) -> TutorState {
        self.auto.on = true;
        self
    }
}

impl Inner {
    fn has_kind(&self, kind: ProviderKind) -> bool {
        self.providers.iter().any(|p| p.kind == kind)
    }

    /// The learner connected this kind by hand: it may connect itself again.
    pub(super) fn auto_allow(
        &mut self,
        store: &AppStore,
        id: &str,
        kind: ProviderKind,
    ) -> Result<(), CommandError> {
        if self.auto_off.contains(&kind) {
            self.auto_back.push(id.to_owned());
        }
        self.set_auto_off(store, kind, false)
    }

    /// The page takes back the profile `id` it has just saved, because its test failed: a program
    /// that was removed before stays away as before.
    pub(super) fn auto_undo(&mut self, store: &AppStore, id: &str) -> Result<(), CommandError> {
        if self.auto_back.iter().any(|b| b == id) {
            self.auto_refuse(store, id)?;
        }
        Ok(())
    }

    /// The learner is removing the profile `id`: with the last one of its kind, the program
    /// stays away.
    pub(super) fn auto_refuse(&mut self, store: &AppStore, id: &str) -> Result<(), CommandError> {
        let Some(kind) = self.provider(id).map(|p| p.kind) else {
            return Ok(());
        };
        let known = PROGRAMS.iter().any(|(k, ..)| k.provider() == kind);
        let others = self.providers.iter().any(|p| p.kind == kind && p.id != id);
        if known && !others {
            self.set_auto_off(store, kind, true)?;
        }
        Ok(())
    }

    fn set_auto_off(
        &mut self,
        store: &AppStore,
        kind: ProviderKind,
        off: bool,
    ) -> Result<(), CommandError> {
        if self.auto_off.contains(&kind) == off {
            return Ok(());
        }
        let before = self.auto_off.clone();
        self.auto_off.retain(|k| *k != kind);
        if off {
            self.auto_off.push(kind);
        }
        self.persist(store, KEY_AUTO_OFF)
            .inspect_err(|_| self.auto_off = before)
    }

    /// Makes a profile for each signed-in program that has none; returns their IDs. Who answers
    /// is decided only when nothing at all was connected before: empty slots beside a connected
    /// provider are the learner's choice of the offline tutor.
    fn connect_found(
        &mut self,
        store: &AppStore,
        found: &[Found],
    ) -> Result<Vec<String>, CommandError> {
        let first = self.providers.is_empty();
        let before = self.providers.clone();
        let mut made = Vec::new();
        for (kind, id, label) in PROGRAMS {
            let Some(f) = found.iter().find(|f| f.kind == kind) else {
                continue;
            };
            let provider = kind.provider();
            // Read again under the lock: the learner may have acted while the program answered.
            if self.has_kind(provider)
                || self.auto_off.contains(&provider)
                || self.provider(id).is_some()
                || self.providers.len() >= MAX_PROVIDERS
            {
                continue;
            }
            self.providers.push(Provider {
                id: id.to_owned(),
                kind: provider,
                label: label.to_owned(),
                endpoint: f.path.clone(),
                model: f.model.clone(),
                args: Vec::new(),
                consent_policy: ConsentPolicy::default(),
                effort: None,
            });
            made.push(id.to_owned());
        }
        if made.is_empty() {
            return Ok(made);
        }
        self.persist(store, KEY_PROVIDERS)
            .inspect_err(|_| self.providers = before)?;
        if first {
            let mut slots = self.slots.clone();
            slots.fill(&made[0]);
            self.commit_slots(store, slots)?;
        }
        Ok(made)
    }
}

/// Looks at the programs and connects the ones that are signed in. No model request; asked by
/// the window at its start, when the learner comes back to it, and every few minutes.
#[tauri::command]
pub async fn tutor_connect_found(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
) -> Result<ConnectFound, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    logged("tutor_connect_found", look(store, tutor).await)
}

/// The program that stands for a kind.
pub(super) struct Settled {
    pub path: String,
    /// What it said about its version; `None` where the version does not matter and nobody asked.
    pub version: Option<VersionState>,
    /// What is left of the time.
    pub left: Duration,
}

/// Resolves the program for `kind` within `limit`, of which the first program may take
/// `first_limit` and each later one [`VERSION_LIMIT`], so one that hangs does not hide those
/// behind it. When a minimum version applies and the first
/// candidate is too old, checks later `PATH` candidates in order and remembers the first
/// suitable one. If an already chosen program became too old, forgets it and settles again.
pub(super) async fn settle_program(
    tutor: &TutorState,
    kind: ProviderKind,
    limit: Duration,
    first_limit: Duration,
) -> Option<Settled> {
    let program = CliKind::of(kind)?.program()?;
    let t = tutor.clone();
    // Looking for a program may wait for the login shell, so not on an async worker.
    let first = tauri::async_runtime::spawn_blocking(move || t.find_program(program))
        .await
        .ok()??;
    let deadline = Instant::now() + limit;
    let left = || deadline.saturating_duration_since(Instant::now());
    let settled = |path, version| Settled {
        path,
        version,
        left: left(),
    };
    if !version_matters(kind) {
        return Some(settled(first, None));
    }
    let state = version_state(&destination(kind, &first), left().min(first_limit)).await;
    if state != VersionState::TooOld {
        return Some(settled(first, Some(state)));
    }
    let (t, old) = (tutor.clone(), first.clone());
    let candidates = tauri::async_runtime::spawn_blocking(move || {
        t.forget_program(program, &old);
        t.find_all_programs(program)
    })
    .await
    .unwrap_or_default();
    for candidate in candidates.iter().filter(|c| **c != first) {
        if left().is_zero() {
            break;
        }
        let run = left().min(VERSION_LIMIT);
        if version_state(&destination(kind, candidate), run).await == VersionState::Good {
            tutor.choose_program(program, candidate.clone());
            return Some(settled(candidate.clone(), Some(VersionState::Good)));
        }
    }
    // None will do: the first of `PATH` stands for the refusal.
    let path = candidates.into_iter().next().unwrap_or(first);
    Some(settled(path, Some(state)))
}

async fn look(store: AppStore, tutor: TutorState) -> Result<ConnectFound, CommandError> {
    if !tutor.auto.on {
        return Ok(ConnectFound::default());
    }
    let one = tutor.auto.one.clone();
    let _one = one.lock().await;
    let (s, t) = (store.clone(), tutor.clone());
    let away = blocking(move || Ok(t.loaded(&s)?.auto_off.clone())).await?;
    let asked = PROGRAMS.map(|(kind, ..)| {
        let provider = kind.provider();
        let is_away = away.contains(&provider);
        let t = tutor.clone();
        let task = tauri::async_runtime::spawn(async move {
            let refused = |code| Account {
                code,
                plan: None,
                model: None,
            };
            if is_away {
                // One the learner removed is not even started.
                let path =
                    tauri::async_runtime::spawn_blocking(move || t.resolve_program(provider))
                        .await
                        .ok()
                        .flatten();
                let code = if path.is_some() {
                    "off"
                } else {
                    "cli_not_installed"
                };
                return (path, refused(code));
            }
            let Some(s) = settle_program(&t, provider, LIMIT, LIMIT).await else {
                return (None, refused("cli_not_installed"));
            };
            // Known already; the time may be used up by the programs behind it.
            if s.version == Some(VersionState::TooOld) {
                return (Some(s.path), refused("cli_bad_args"));
            }
            let acc = account(&destination(provider, &s.path), s.left).await;
            (Some(s.path), acc)
        });
        (kind, task)
    });
    let mut seen = Vec::new();
    for (kind, task) in asked {
        let (path, account) = task.await.unwrap_or((
            None,
            Account {
                code: "cli_failed",
                plan: None,
                model: None,
            },
        ));
        seen.push((kind, path, account));
    }
    let found: Vec<Found> = seen
        .iter()
        .filter(|(_, _, a)| a.code == "ok")
        // Without a model of a subscription only the learner can say which one may answer.
        .filter(|(kind, _, a)| a.model.is_some() || !needs_model(kind.provider()))
        .filter_map(|(kind, path, a)| {
            Some(Found {
                kind: *kind,
                path: path.clone()?,
                model: a.model.clone().unwrap_or_default(),
            })
        })
        .collect();
    let (s, t) = (store.clone(), tutor.clone());
    let (missing, off) = blocking(move || {
        let g = t.loaded(&s)?;
        let missing = found
            .iter()
            .map(|f| f.kind.provider())
            .any(|k| !g.has_kind(k) && !g.auto_off.contains(&k));
        Ok((missing.then_some(found), g.auto_off.clone()))
    })
    .await?;
    let mut connected = Vec::new();
    // Only a change ends a Claude Code that waits for the learner's message.
    if let Some(found) = missing {
        connected = reconfiguring(tutor.spare.clone(), move || {
            tutor.loaded(&store)?.connect_found(&store, &found)
        })
        .await?;
    }
    Ok(ConnectFound {
        connected,
        programs: seen
            .into_iter()
            .map(|(kind, _, a)| ProgramState {
                kind: kind.provider(),
                code: a.code,
                plan: a.plan,
                off: off.contains(&kind.provider()),
            })
            .collect(),
    })
}

/// Asks the connected programs for their plan, models and limits. No model request; asked when
/// the window shows them. Nothing of it is stored.
#[tauri::command]
pub async fn tutor_subscriptions(
    store: State<'_, AppStore>,
    tutor: State<'_, TutorState>,
) -> Result<Vec<ProgramSubscription>, CommandError> {
    let (store, tutor) = (store.inner().clone(), tutor.inner().clone());
    logged("tutor_subscriptions", tell(store, tutor).await)
}

async fn tell(
    store: AppStore,
    tutor: TutorState,
) -> Result<Vec<ProgramSubscription>, CommandError> {
    if !tutor.auto.on {
        return Ok(Vec::new());
    }
    let one = tutor.auto.one.clone();
    let _one = one.lock().await;
    let connected = blocking(move || {
        let kinds: Vec<ProviderKind> = {
            let g = tutor.loaded(&store)?;
            // With a key of the learner's own the subscription is not what answers.
            let own = |k: ProviderKind| {
                let mut all = g.providers.iter();
                all.any(|p| p.kind == k && g.key_for(p).is_none())
            };
            let all = PROGRAMS.map(|(k, ..)| k.provider());
            all.into_iter().filter(|k| own(*k)).collect()
        };
        let found = kinds
            .into_iter()
            .filter_map(|k| Some((k, tutor.resolve_program(k)?)));
        Ok(found.collect::<Vec<_>>())
    })
    .await?;
    let asked: Vec<_> = connected
        .into_iter()
        .map(|(kind, path)| {
            let dest = destination(kind, &path);
            let answer = async move { subscription(&dest, host_env(), TELL_LIMIT).await };
            (kind, tauri::async_runtime::spawn(answer))
        })
        .collect();
    let mut all = Vec::new();
    for (kind, answer) in asked {
        let says = answer.await.unwrap_or_default();
        all.push(ProgramSubscription { kind, says });
    }
    Ok(all)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::tutor::keyring::KeyringBackend;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_hanging_program_uses_up_the_time_of_its_kind_once() {
        let dir = std::env::temp_dir().join(format!("crastum-hanging-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let codex = dir.join("codex");
        std::fs::write(&codex, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&codex, std::fs::Permissions::from_mode(0o755)).unwrap();
        let tutor = TutorState::new(KeyringBackend::None).with_path(dir.to_str().unwrap());
        let limit = Duration::from_millis(200);
        let s = settle_program(&tutor, ProviderKind::CodexCli, limit, limit);
        let s = tauri::async_runtime::block_on(s).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(s.version, Some(VersionState::Unknown));
        assert!(s.left.is_zero(), "{:?} is left for the sign-in", s.left);
    }
}
