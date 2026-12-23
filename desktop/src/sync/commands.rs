//! The commands of the sync (docs/sync.md, "Commands"). A refusal has the code `sync` and
//! its reason in `detail.reason`; no answer carries a key, the passphrase or a text of the
//! storage.

use std::sync::Mutex;

use atlas_store::sync::Link;
use atlas_sync::crypto::{HEADER_NAME, Zeroizing, create_vault, open_vault, random_id};
use atlas_sync::s3::{Bucket, ConfigError, Credentials, Endpoint, PutOutcome};
use serde::{Deserialize, Serialize};
use tauri::State;
use tauri::ipc::Channel;

use super::cycle::{Stop, net, read_header};
use super::secrets::Stored;
use super::{Live, Notice, SyncState, SyncStatus, lock};
use crate::commands::{CommandError, logged};

/// Shortest passphrase of a new vault, in characters: whoever can read the bucket can try
/// passphrases without limit.
pub const MIN_PASSPHRASE: usize = 10;

/// A refusal with its reason.
pub(super) fn refused(reason: &'static str, retryable: bool) -> CommandError {
    let mut e = CommandError::new("sync", "the sync refused the request", retryable);
    e.detail = Some(serde_json::json!({ "reason": reason }));
    e
}

fn stopped(stop: Stop) -> CommandError {
    match stop {
        Stop::Code(code) => refused(code, !super::needs_learner(code)),
        Stop::Cancelled | Stop::Again => CommandError::internal(),
    }
}

/// `sync_config_get`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncConfig {
    /// Whether a bucket is connected.
    pub configured: bool,
    /// Address of the last connection; empty when there was none.
    pub endpoint: String,
    /// Its bucket.
    pub bucket: String,
    /// Its region.
    pub region: String,
    /// Whether the access is in the OS keyring.
    pub remembered: bool,
    /// Whether this system has one.
    pub keyring_available: bool,
}

/// `{ endpoint, bucket, region, access_key_id, secret_access_key }`
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncTestRequest {
    /// Address of the storage.
    pub endpoint: String,
    /// Bucket.
    pub bucket: String,
    /// Region (`auto` for R2).
    pub region: String,
    /// Access key id.
    pub access_key_id: String,
    /// Secret access key.
    pub secret_access_key: String,
}

/// The fields of [`SyncTestRequest`] and `{ passphrase, create, remember }`
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncSaveRequest {
    /// Address of the storage.
    pub endpoint: String,
    /// Bucket.
    pub bucket: String,
    /// Region (`auto` for R2).
    pub region: String,
    /// Access key id.
    pub access_key_id: String,
    /// Secret access key.
    pub secret_access_key: String,
    /// The passphrase of the vault.
    pub passphrase: String,
    /// Create a vault when the bucket has none.
    pub create: bool,
    /// Keep the access in the OS keyring.
    pub remember: bool,
}

impl std::fmt::Debug for SyncTestRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SyncTestRequest(***)")
    }
}

impl std::fmt::Debug for SyncSaveRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SyncSaveRequest(***)")
    }
}

/// `sync_test`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncTest {
    /// Why the bucket can not be used; `null` when it can.
    pub code: Option<&'static str>,
    /// `none`: a new vault would be created. `present`: its passphrase is needed.
    pub vault: &'static str,
}

/// Checked settings: the bucket and the address as it is kept.
struct Access {
    bucket: Bucket,
    endpoint: String,
    name: String,
    region: String,
}

/// Pasted values come with spaces and line ends, and storages show the address with the
/// bucket at its end.
fn access(r: &SyncTestRequest) -> Result<Access, &'static str> {
    let name = r.bucket.trim();
    let endpoint = r.endpoint.trim().trim_end_matches('/');
    let endpoint = endpoint
        .strip_suffix(name)
        .and_then(|e| e.strip_suffix('/'))
        .filter(|e| !name.is_empty() && !e.ends_with('/'))
        .unwrap_or(endpoint);
    let region = Some(r.region.trim()).filter(|r| !r.is_empty());
    let region = region.unwrap_or("auto");
    let credentials = Credentials {
        access_key_id: r.access_key_id.trim().to_owned(),
        secret_access_key: r.secret_access_key.trim().to_owned(),
    };
    let bucket = Endpoint::parse(endpoint)
        .and_then(|e| Bucket::new(e, name, region, credentials))
        .map_err(|e| match e {
            ConfigError::Endpoint => "invalid_endpoint",
            ConfigError::Bucket => "invalid_bucket",
            ConfigError::Region => "invalid_region",
            ConfigError::Credentials => "invalid_credentials",
            ConfigError::Client => "unexpected",
        })?;
    Ok(Access {
        bucket,
        endpoint: endpoint.to_owned(),
        name: name.to_owned(),
        region: region.to_owned(),
    })
}

impl SyncState {
    /// See [`SyncConfig`].
    pub fn config(&self) -> Result<SyncConfig, CommandError> {
        let (link, left) = self
            .store
            .with(|s| Ok((s.sync_link()?, s.sync_secrets_left()?)))?;
        let configured = link.as_ref().is_some_and(|(_, connected)| *connected);
        let (endpoint, bucket, region, remembered) = match link {
            Some((l, _)) => (l.endpoint, l.bucket, l.region, l.remember),
            None => Default::default(),
        };
        Ok(SyncConfig {
            configured,
            endpoint,
            bucket,
            region,
            // An entry that could not be deleted is still kept.
            remembered: remembered || (!configured && !left.is_empty()),
            keyring_available: self.keyring().is_some(),
        })
    }

    /// Reads the bucket and says whether it can be used. Writes nothing anywhere.
    pub fn test(&self, request: &SyncTestRequest) -> SyncTest {
        let answer = |code, vault| SyncTest { code, vault };
        let access = match access(request) {
            Ok(a) => a,
            Err(code) => return answer(Some(code), "none"),
        };
        // Reading the header alone does not show that listing is allowed.
        let looked = read_header(&access.bucket)
            .and_then(|h| Ok((h.is_some(), net(access.bucket.list_dirs("ops/"))?)));
        match looked {
            Ok((true, _)) => answer(None, "present"),
            Ok((false, dirs)) if dirs.is_empty() => answer(None, "none"),
            Ok(_) => answer(Some("header_missing"), "none"),
            Err(Stop::Code(code @ ("corrupt_object" | "newer_format"))) => {
                answer(Some(code), "present")
            }
            Err(Stop::Code(code)) => answer(Some(code), "none"),
            Err(_) => answer(Some("unexpected"), "none"),
        }
    }

    /// Opens or creates the vault, then connects and starts to sync. Until the passphrase is
    /// known to be right nothing is written, neither here nor in the bucket.
    pub fn save(&self, r: SyncSaveRequest) -> Result<SyncStatus, CommandError> {
        let passphrase = Zeroizing::new(r.passphrase);
        let settings = SyncTestRequest {
            endpoint: r.endpoint,
            bucket: r.bucket,
            region: r.region,
            access_key_id: r.access_key_id,
            secret_access_key: r.secret_access_key,
        };
        let access = access(&settings).map_err(|code| refused(code, false))?;
        if passphrase.trim().is_empty() {
            return Err(refused("empty_passphrase", false));
        }
        let _one = lock(&self.shared.changing);
        let (header, key) = match read_header(&access.bucket).map_err(stopped)? {
            Some(header) => {
                let key = open_vault(&header, &passphrase).map_err(|e| stopped(e.into()))?;
                (header, key)
            }
            None if !r.create => return Err(refused("no_vault", false)),
            None => self.create(&access.bucket, &passphrase)?,
        };
        let stored = Stored {
            endpoint: access.endpoint.clone(),
            bucket: access.name.clone(),
            vault_id: header.vault_id.clone(),
            access_key_id: settings.access_key_id.trim().to_owned(),
            secret_access_key: settings.secret_access_key.trim().to_owned(),
            key: key.to_base64().to_string(),
        };
        let link = Link {
            endpoint: access.endpoint,
            bucket: access.name,
            region: access.region,
            vault_id: header.vault_id.clone(),
            secret_id: random_id().map_err(|_| CommandError::internal())?,
            remember: r.remember,
        };
        let live = Live {
            bucket: access.bucket,
            key,
            vault_id: header.vault_id,
            running: Mutex::new(()),
        };
        self.connect(live, link, stored)?;
        self.changed();
        self.status()
    }

    fn create(
        &self,
        bucket: &Bucket,
        passphrase: &str,
    ) -> Result<
        (
            atlas_sync::crypto::VaultHeader,
            atlas_sync::crypto::VaultKey,
        ),
        CommandError,
    > {
        if passphrase.chars().count() < MIN_PASSPHRASE {
            return Err(refused("short_passphrase", false));
        }
        // Batches without a header belong to a vault whose header was lost. A new header
        // would make that permanent.
        if !net(bucket.list_dirs("ops/"))
            .map_err(|e| stopped(e.into()))?
            .is_empty()
        {
            return Err(refused("header_missing", false));
        }
        let (header, key) = create_vault(passphrase).map_err(|e| stopped(e.into()))?;
        let put = net(bucket.put_new(HEADER_NAME, &header.to_bytes()));
        let put = put.map_err(|e| stopped(e.into()))?;
        // What is there now counts, whoever wrote it.
        let there = read_header(bucket)
            .map_err(stopped)?
            .ok_or_else(|| refused("unexpected", true))?;
        if there == header {
            return Ok((header, key));
        }
        if put == PutOutcome::Created {
            return Err(refused("unexpected", true));
        }
        // Another computer created the vault in the same moment.
        let key = open_vault(&there, passphrase).map_err(|e| stopped(e.into()))?;
        Ok((there, key))
    }
}

/// Runs `f` on a blocking worker thread.
async fn run<T: Send + 'static>(
    name: &'static str,
    state: &SyncState,
    f: impl FnOnce(&SyncState) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    let state = state.clone();
    let r = tauri::async_runtime::spawn_blocking(move || f(&state))
        .await
        .map_err(|_| CommandError::internal())
        .and_then(|r| r);
    logged(name, r)
}

/// The connection settings without any secret.
#[tauri::command]
pub async fn sync_config_get(state: State<'_, SyncState>) -> Result<SyncConfig, CommandError> {
    run("sync_config_get", &state, SyncState::config).await
}

/// Whether the bucket can be used, and whether it has a vault. Writes nothing.
#[tauri::command]
pub async fn sync_test(
    state: State<'_, SyncState>,
    request: SyncTestRequest,
) -> Result<SyncTest, CommandError> {
    run("sync_test", &state, move |s| Ok(s.test(&request))).await
}

/// Connects to the bucket; the first run follows in the background.
#[tauri::command]
pub async fn sync_config_save(
    state: State<'_, SyncState>,
    request: SyncSaveRequest,
) -> Result<SyncStatus, CommandError> {
    run("sync_config_save", &state, move |s| s.save(request)).await
}

/// Runs the cycle now and returns its result; continues after a replace restore.
#[tauri::command]
pub async fn sync_now(state: State<'_, SyncState>) -> Result<SyncStatus, CommandError> {
    run("sync_now", &state, SyncState::sync_now).await
}

/// How the sync is doing.
#[tauri::command]
pub async fn sync_status(state: State<'_, SyncState>) -> Result<SyncStatus, CommandError> {
    run("sync_status", &state, SyncState::status).await
}

/// Forgets the access and stops. The data here and in the bucket stays.
#[tauri::command]
pub async fn sync_disconnect(state: State<'_, SyncState>) -> Result<SyncStatus, CommandError> {
    run("sync_disconnect", &state, SyncState::disconnect).await
}

/// Sends the status now and on every change, and what a run changed, through `on_event`.
#[tauri::command]
pub async fn sync_watch(
    state: State<'_, SyncState>,
    on_event: Channel<Notice>,
) -> Result<(), CommandError> {
    run("sync_watch", &state, move |s| {
        s.watch(move |notice| {
            let _ = on_event.send(notice);
        });
        Ok(())
    })
    .await
}
