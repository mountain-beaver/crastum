//! The optional OS keyring for provider keys (D-32): used only after the learner's
//! separate consent (`tutor_keyring_set { enabled: true, consent: true }`). Keys stay in
//! memory ([`atlas_tutor::secret::MemoryStore`]) either way; with the keyring enabled they
//! are also written to the platform store so they survive a restart. Never to SQLite.

use std::sync::{Arc, OnceLock};

use atlas_tutor::secret::{Secret, SecretStore};
use keyring_core::{CredentialStore, Entry, Error};

/// Service name of every Crastum entry in the platform store (one entry per profile ID).
pub const KEYRING_SERVICE: &str = "io.github.mountain-beaver.crastum.tutor";
/// The service name before the product was renamed (D-107). Its entries are read once, when
/// there is none under the new name, and removed together with the new one.
pub const LEGACY_KEYRING_SERVICE: &str = "io.github.mountain-beaver.atlas.tutor";

/// Which store backs [`KeyringStore`].
#[derive(Clone)]
pub enum KeyringBackend {
    /// The platform store chosen by the `keyring` crate (Secret Service on Linux), opened
    /// on first use.
    Native,
    /// A given store (tests use `keyring_core::mock::Store`).
    Store(Arc<CredentialStore>),
    /// No keyring (the fixture host, tests of the unavailable case).
    None,
}

impl std::fmt::Debug for KeyringBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            KeyringBackend::Native => "KeyringBackend::Native",
            KeyringBackend::Store(_) => "KeyringBackend::Store",
            KeyringBackend::None => "KeyringBackend::None",
        })
    }
}

/// Resolves a backend once.
#[derive(Debug, Default)]
pub struct KeyringSlot {
    resolved: OnceLock<Option<KeyringStore>>,
}

impl KeyringSlot {
    /// The store, or `None` when there is no usable keyring on this system.
    pub fn get(&self, backend: &KeyringBackend) -> Option<&KeyringStore> {
        self.resolved
            .get_or_init(|| {
                let store = match backend {
                    KeyringBackend::None => return None,
                    KeyringBackend::Store(s) => s.clone(),
                    KeyringBackend::Native => {
                        // Initialises the platform store once (keyring v1 compatibility).
                        if keyring::Entry::store_status().is_err() {
                            return None;
                        }
                        keyring_core::get_default_store()?
                    }
                };
                Some(KeyringStore { store })
            })
            .as_ref()
    }
}

/// A [`SecretStore`] over a platform credential store. Errors are reported by the `try_`
/// methods; the trait methods treat a failure as "not stored".
#[derive(Clone)]
pub struct KeyringStore {
    store: Arc<CredentialStore>,
}

impl std::fmt::Debug for KeyringStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyringStore")
    }
}

/// A keyring operation failed (the reason is not kept: it may name the platform store).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyringFailed;

impl KeyringStore {
    fn entry(&self, service: &str, profile: &str) -> Result<Entry, KeyringFailed> {
        Entry::new_in_store(&self.store, service, profile).map_err(|_| KeyringFailed)
    }

    fn read(&self, service: &str, profile: &str) -> Result<Option<Secret>, KeyringFailed> {
        match self.entry(service, profile)?.get_password() {
            Ok(p) => Ok(Some(Secret::new(p))),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(KeyringFailed),
        }
    }

    /// Stores a secret of another part of the app under `service`.
    pub(crate) fn set_in(
        &self,
        service: &str,
        name: &str,
        secret: &Secret,
    ) -> Result<(), KeyringFailed> {
        self.entry(service, name)?
            .set_password(secret.expose())
            .map_err(|_| KeyringFailed)
    }

    /// The secret `name` under `service`, if any.
    pub(crate) fn get_in(
        &self,
        service: &str,
        name: &str,
    ) -> Result<Option<Secret>, KeyringFailed> {
        self.read(service, name)
    }

    /// Removes the secret `name` under `service` (nothing stored is not an error).
    pub(crate) fn remove_in(&self, service: &str, name: &str) -> Result<(), KeyringFailed> {
        match self.entry(service, name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(_) => Err(KeyringFailed),
        }
    }

    /// Stores the key of a profile.
    pub fn try_set(&self, profile: &str, secret: &Secret) -> Result<(), KeyringFailed> {
        self.set_in(KEYRING_SERVICE, profile, secret)
    }

    /// The stored key of a profile, if any. A key kept under the earlier service name is
    /// copied to the new one; if that write fails the key still works from where it is.
    pub fn try_get(&self, profile: &str) -> Result<Option<Secret>, KeyringFailed> {
        if let Some(found) = self.read(KEYRING_SERVICE, profile)? {
            return Ok(Some(found));
        }
        let legacy = self.read(LEGACY_KEYRING_SERVICE, profile)?;
        if let Some(secret) = &legacy {
            let _ = self.try_set(profile, secret);
        }
        Ok(legacy)
    }

    /// Removes the key of a profile (nothing stored is not an error), also under the earlier
    /// service name: a key the learner removed must not come back from there.
    pub fn try_remove(&self, profile: &str) -> Result<(), KeyringFailed> {
        // The earlier one first: if it cannot be removed, nothing changes.
        self.remove_in(LEGACY_KEYRING_SERVICE, profile)?;
        self.remove_in(KEYRING_SERVICE, profile)
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, profile: &str) -> Option<Secret> {
        self.try_get(profile).ok().flatten()
    }
    fn set(&mut self, profile: &str, secret: Secret) {
        let _ = self.try_set(profile, &secret);
    }
    fn remove(&mut self, profile: &str) {
        let _ = self.try_remove(profile);
    }
    fn persistent(&self) -> bool {
        true
    }
}
