//! The bucket access in the OS keyring, only after the learner chose "remember". The entry
//! names the endpoint, bucket and vault it is for and works for no other. The passphrase is
//! never stored.

use atlas_store::sync::Link;
use atlas_sync::crypto::VaultKey;
use atlas_sync::s3::{Bucket, Credentials, Endpoint};
use atlas_tutor::secret::Secret;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

use super::Live;
use crate::tutor::keyring::{KeyringFailed, KeyringStore};

/// Service name of the entries.
pub(crate) const SERVICE: &str = "io.github.mountain-beaver.crastum.sync";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stored {
    pub(super) endpoint: String,
    pub(super) bucket: String,
    pub(super) vault_id: String,
    pub(super) access_key_id: String,
    pub(super) secret_access_key: String,
    /// The master key, base64.
    pub(super) key: String,
}

impl Drop for Stored {
    fn drop(&mut self) {
        // Moves the texts into wiping holders.
        for text in [
            &mut self.access_key_id,
            &mut self.secret_access_key,
            &mut self.key,
        ] {
            drop(atlas_sync::crypto::Zeroizing::new(std::mem::take(text)));
        }
    }
}

pub(super) fn write(k: &KeyringStore, id: &str, stored: &Stored) -> Result<(), KeyringFailed> {
    let text = serde_json::to_string(stored).map_err(|_| KeyringFailed)?;
    k.set_in(SERVICE, id, &Secret::new(text))
}

pub(super) fn remove(k: &KeyringStore, id: &str) -> Result<(), KeyringFailed> {
    k.remove_in(SERVICE, id)
}

/// The connection kept for `link`; `None` when there is none that belongs to it.
pub(super) fn read(k: &KeyringStore, link: &Link) -> Option<Live> {
    let secret = k.get_in(SERVICE, &link.secret_id).ok()??;
    let mut stored: Stored = serde_json::from_str(secret.expose()).ok()?;
    if (&stored.endpoint, &stored.bucket, &stored.vault_id)
        != (&link.endpoint, &link.bucket, &link.vault_id)
    {
        return None;
    }
    let key = VaultKey::from_base64(&stored.key).ok()?;
    let credentials = Credentials {
        access_key_id: std::mem::take(&mut stored.access_key_id),
        secret_access_key: std::mem::take(&mut stored.secret_access_key),
    };
    let endpoint = Endpoint::parse(&link.endpoint).ok()?;
    let bucket = Bucket::new(endpoint, &link.bucket, &link.region, credentials).ok()?;
    Some(Live {
        bucket,
        key,
        vault_id: link.vault_id.clone(),
        running: Mutex::new(()),
    })
}
