//! The quiet release check (D-109): one anonymous request for the latest release. It tells
//! the server nothing but the app's name, and nothing it answers reaches the page except a
//! checked version number.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::State;

use atlas_store::ui_state::UPDATES_KEY;

use crate::commands::{CommandError, logged};
use crate::store::AppStore;

/// The API of the real release feed.
const API_BASE: &str = "https://api.github.com";
const LATEST_PATH: &str = "/repos/mountain-beaver/crastum/releases/latest";
const TAG_PAGE: &str = "https://github.com/mountain-beaver/crastum/releases/tag/";
const TIMEOUT: Duration = Duration::from_secs(5);
const MAX_BODY: usize = 256 * 1024;

/// The answer to the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateStatus {
    /// `off`, `current`, `available` or `unknown`.
    pub status: &'static str,
    /// The latest release, when it is known.
    pub version: Option<String>,
    /// The page of a newer release, built by the host.
    pub url: Option<String>,
}

impl UpdateStatus {
    fn bare(status: &'static str) -> UpdateStatus {
        UpdateStatus {
            status,
            version: None,
            url: None,
        }
    }
}

/// Where to ask, and the last good answer of this process.
#[derive(Debug)]
pub struct UpdateState {
    base: String,
    last: Mutex<Option<UpdateStatus>>,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState::new(API_BASE)
    }
}

impl UpdateState {
    /// Asks `base` instead of GitHub (tests use a loopback server). The app itself only
    /// uses `default`: neither the environment nor the page can set this.
    pub fn new(base: &str) -> UpdateState {
        UpdateState {
            base: base.to_owned(),
            last: Mutex::new(None),
        }
    }

    fn last(&self) -> std::sync::MutexGuard<'_, Option<UpdateStatus>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// `1.2.3` or `v1.2.3`.
fn parse_version(s: &str) -> Option<[u64; 3]> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut out = [0u64; 3];
    for n in &mut out {
        let part = parts.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// The tag of the latest full release; `None` for anything unexpected.
async fn latest_tag(base: &str) -> Option<String> {
    // reqwest is built without a crypto provider; install ring once per process. An error
    // means a provider is already installed, which is fine.
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(TIMEOUT)
        .user_agent("Crastum")
        .build()
        .ok()?;
    let mut reply = client
        .get(format!("{base}{LATEST_PATH}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?;
    if reply.status() != reqwest::StatusCode::OK {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = reply.chunk().await.ok()? {
        if body.len() + chunk.len() > MAX_BODY {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    let release: Release = serde_json::from_slice(&body).ok()?;
    (!release.draft && !release.prerelease).then_some(release.tag_name)
}

fn compare(tag: &str, running: &str) -> Option<UpdateStatus> {
    let latest = parse_version(tag)?;
    let running = parse_version(running.split(['-', '+']).next()?)?;
    let version = latest.map(|n| n.to_string()).join(".");
    Some(if latest > running {
        UpdateStatus {
            status: "available",
            url: Some(format!("{TAG_PAGE}{tag}")),
            version: Some(version),
        }
    } else {
        UpdateStatus {
            status: "current",
            version: Some(version),
            url: None,
        }
    })
}

/// Whether the learner left the check on; a store that cannot say counts as off.
async fn switched_on(store: &AppStore) -> bool {
    store
        .run(|s| s.ui_state_all())
        .await
        .is_ok_and(|all| all.get(UPDATES_KEY).map(String::as_str) != Some("off"))
}

/// Unless `force`, a switched-off check makes no connection and a good answer is reused.
pub async fn check(store: &AppStore, state: &UpdateState, force: bool) -> UpdateStatus {
    if !force {
        if !switched_on(store).await {
            return UpdateStatus::bare("off");
        }
        if let Some(last) = state.last().clone() {
            return last;
        }
    }
    let answer = latest_tag(&state.base)
        .await
        .and_then(|tag| compare(&tag, env!("CARGO_PKG_VERSION")));
    match answer {
        Some(status) => {
            *state.last() = Some(status.clone());
            status
        }
        None => UpdateStatus::bare("unknown"),
    }
}

/// `{ force }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateRequest {
    /// Ask now, also when switched off (the learner pressed the button).
    pub force: bool,
}

/// Whether a newer release exists. Never fails towards the page.
#[tauri::command]
pub async fn update_check(
    store: State<'_, AppStore>,
    state: State<'_, UpdateState>,
    request: UpdateRequest,
) -> Result<UpdateStatus, CommandError> {
    let status = check(&store, &state, request.force).await;
    logged("update_check", Ok(status))
}
