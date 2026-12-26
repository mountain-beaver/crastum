//! Stage 05ui: "Test connection" for a provider profile. Sends no learner text and no
//! prompt: Anthropic `GET {base}/v1/models`, OpenAI-compatible `GET {base}/models`, Ollama
//! `GET {base}/api/tags`, and for a CLI `<absolute path> --version`, then its own sign-in status where
//! it has one (`claude auth status --json`, `codex login status`; for Gemini CLI the presence
//! of a sign-in file). The same rules as the
//! adapters: no redirect, no proxy, a 10 s limit, a capped body, the body of a failed
//! request never read; a CLI runs without a shell, with the environment allowlist, in a
//! private empty folder, in its own process tree that is killed on timeout or drop.
//!
//! The result is a stable reason code (`ok`, or a code of docs/tutor.md, "Reason
//! codes") and, for the HTTP kinds, the model names the endpoint lists. No
//! provider text, header, key or program output is ever part of it.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderValue};
use serde::Serialize;
use serde_json::Value;
use tokio::io::AsyncReadExt;

use super::anthropic::ANTHROPIC_VERSION;
use super::cli::{CliAdapter, CliKind, PROBE_PREFIX, classify_stderr};
use super::cli_version;
use super::host_env::host_env;
use super::http::{self, secret_header};
use super::opencode;
use super::proc::Tree;
use super::signin::SignIn;
use super::subscription::Model;
use super::{Adapter, AdapterError};
use crate::consent::{Destination, DestinationError, ProviderKind};
use crate::secret::Secret;

/// Time limit of a probe (connect, response and body, or the program's run).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// Largest model list body read.
pub const MAX_PROBE_BYTES: usize = 256 * 1024;
/// Most model names returned.
pub const MAX_MODELS: usize = 200;

/// The result of a connection test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProbeResult {
    /// `ok` or a reason code.
    pub code: &'static str,
    /// Model names the endpoint lists (HTTP kinds, on success).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
}

impl ProbeResult {
    fn code(code: &'static str) -> ProbeResult {
        ProbeResult { code, models: None }
    }
}

/// The reason code of a refused destination.
pub fn destination_code(e: &DestinationError) -> &'static str {
    e.code()
}

/// The reason code of an HTTP status that is not a success.
pub fn status_code(status: u16) -> &'static str {
    match status {
        401 | 403 => "http_unauthorized",
        404 => "http_not_found",
        429 => "http_rate_limited",
        500..=599 => "http_server_error",
        _ => "http_status",
    }
}

/// Tests `dest` with `key` (required for Anthropic, optional for an OpenAI-compatible
/// endpoint, unused otherwise).
pub async fn probe(dest: &Destination, key: Option<&Secret>) -> ProbeResult {
    probe_within(dest, key, PROBE_TIMEOUT).await
}

/// As [`probe`] with another time limit.
pub async fn probe_within(
    dest: &Destination,
    key: Option<&Secret>,
    limit: Duration,
) -> ProbeResult {
    if let Err(e) = dest.check() {
        return ProbeResult::code(destination_code(&e));
    }
    let fut = async {
        match dest.provider {
            ProviderKind::Anthropic => {
                let Some(key) = key.filter(|k| !k.is_empty()) else {
                    return ProbeResult::code("missing_key");
                };
                let mut h = HeaderMap::new();
                if secret_header(&mut h, "x-api-key", "", key).is_err() {
                    return ProbeResult::code("missing_key");
                }
                h.insert(
                    "anthropic-version",
                    HeaderValue::from_static(ANTHROPIC_VERSION),
                );
                http_models(&http::join(&dest.endpoint, "/v1/models"), h, "/data", "id").await
            }
            ProviderKind::OpenAiCompatible => {
                let mut h = HeaderMap::new();
                if let Some(k) = key.filter(|k| !k.is_empty())
                    && secret_header(&mut h, "authorization", "Bearer ", k).is_err()
                {
                    return ProbeResult::code("missing_key");
                }
                http_models(&http::join(&dest.endpoint, "/models"), h, "/data", "id").await
            }
            ProviderKind::Ollama => {
                http_models(
                    &http::join(&dest.endpoint, "/api/tags"),
                    HeaderMap::new(),
                    "/models",
                    "name",
                )
                .await
            }
            ProviderKind::ClaudeCli
            | ProviderKind::GeminiCli
            | ProviderKind::CodexCli
            | ProviderKind::OpenCodeCli
            | ProviderKind::CustomCli => match CliKind::of(dest.provider) {
                Some(kind) => {
                    let has_key = key.is_some_and(|k| !k.is_empty());
                    cli(kind, dest, has_key, host_env()).await
                }
                None => ProbeResult::code("spawn_failed"),
            },
        }
    };
    match tokio::time::timeout(limit, fut).await {
        Ok(r) => r,
        Err(_) if dest.provider.is_cli() => ProbeResult::code("cli_timeout"),
        Err(_) => ProbeResult::code("timed_out_total"),
    }
}

async fn http_models(url: &str, headers: HeaderMap, list: &str, field: &str) -> ProbeResult {
    let Ok(client) = http::client() else {
        return ProbeResult::code("network_unreachable");
    };
    let resp = match client.get(url).headers(headers).send().await {
        Ok(r) => r,
        Err(_) => return ProbeResult::code("network_unreachable"),
    };
    let status = resp.status();
    if status.is_redirection() {
        return ProbeResult::code("redirect_refused");
    }
    if !status.is_success() {
        // The body of a failed request is never read.
        return ProbeResult::code(status_code(status.as_u16()));
    }
    let mut body = Vec::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let Ok(chunk) = chunk else {
            return ProbeResult::code("network_unreachable");
        };
        if body.len() + chunk.len() > MAX_PROBE_BYTES {
            return ProbeResult::code("too_large");
        }
        body.extend_from_slice(&chunk);
    }
    let Ok(v) = serde_json::from_slice::<Value>(&body) else {
        return ProbeResult::code("malformed");
    };
    let Some(items) = v.pointer(list).and_then(Value::as_array) else {
        return ProbeResult::code("malformed");
    };
    let models = items
        .iter()
        .filter_map(|m| m.get(field).and_then(Value::as_str))
        .filter(|n| {
            !n.is_empty()
                && n.len() <= 128
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '/'))
        })
        .take(MAX_MODELS)
        .map(str::to_string)
        .collect();
    ProbeResult {
        code: "ok",
        models: Some(models),
    }
}

/// What `--version` says about a CLI program ([`version_state`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionState {
    /// `--version` succeeded and the version is acceptable (or no minimum applies).
    Good,
    /// `--version` succeeded, a minimum version applies, and this one is too old.
    TooOld,
    /// `--version` succeeded and is refused for another reason: too new to be known, or no version
    /// in it.
    Refused,
    /// The program could not be run, failed, timed out, or printed nothing.
    Unknown,
}

/// Whether this provider kind has a minimum version that Crastum enforces.
pub fn version_matters(kind: ProviderKind) -> bool {
    CliKind::of(kind).is_some_and(cli_version::matters)
}

/// Asks the program at `dest` for its version within `limit`.
pub async fn version_state(dest: &Destination, limit: Duration) -> VersionState {
    let Some(kind) = CliKind::of(dest.provider) else {
        return VersionState::Unknown;
    };
    let fut = async {
        let probe = CliProbe::new(kind, dest, host_env())?;
        probe.check_version().await
    };
    match tokio::time::timeout(limit, fut).await {
        Ok(Ok(state)) => state,
        Ok(Err(_)) | Err(_) => VersionState::Unknown,
    }
}

/// Whether the program at `dest` runs: `--version` succeeds within `limit`. Used by the
/// detection of installed CLIs; says nothing about a sign-in.
pub async fn version_ok(dest: &Destination, limit: Duration) -> bool {
    version_state(dest, limit).await == VersionState::Good
}

/// Longest wait for the version of a program before the first question.
const VERSION_LIMIT: Duration = Duration::from_secs(10);

/// Asks the program at `dest` for its version, before it gets a question: one that would
/// keep its tools is refused as `cli_bad_args` ("update the program").
pub(super) async fn is_recent(
    kind: CliKind,
    dest: &Destination,
    env: Vec<(String, String)>,
) -> Result<(), AdapterError> {
    let asked = async {
        let probe = CliProbe::new(kind, dest, env)?;
        probe.version().await
    };
    match tokio::time::timeout(VERSION_LIMIT, asked).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err("cli_bad_args")) => Err(AdapterError::CliBadArgs),
        Ok(Err("cli_not_installed")) => Err(AdapterError::NotInstalled),
        Ok(Err("cli_not_authenticated")) => Err(AdapterError::NotSignedIn),
        Ok(Err("cli_failed")) => Err(AdapterError::Exit { code: 1 }),
        Ok(Err(_)) | Err(_) => Err(AdapterError::Spawn),
    }
}

/// Largest output kept from a probed program; only classified, never shown.
const MAX_STATUS_BYTES: u64 = 64 * 1024;

/// What a short run of the program gave.
struct Short {
    success: bool,
    stdout: Vec<u8>,
    stderr: String,
}

/// A CLI being probed: its adapter, its private folder and its isolated home.
pub(super) struct CliProbe {
    kind: CliKind,
    adapter: CliAdapter,
    // Dropped in this order: the sign-in is written back before the folder goes.
    _sign_in: SignIn,
    root: tempfile::TempDir,
    forced: Vec<(String, String)>,
}

impl CliProbe {
    pub(super) fn new(
        kind: CliKind,
        dest: &Destination,
        env: Vec<(String, String)>,
    ) -> Result<CliProbe, &'static str> {
        if !Path::new(&dest.endpoint).is_file() {
            return Err("cli_not_installed");
        }
        let adapter =
            CliAdapter::with_env(kind, dest.clone(), env).map_err(|e| destination_code(&e))?;
        // A private folder (0700, created so by tempfile), removed when the probe ends:
        // `work/` stays empty and is the working folder, `cfg/` holds the isolated home.
        let mut b = tempfile::Builder::new();
        b.prefix(PROBE_PREFIX);
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir());
        let root = match base {
            Some(base) => b.tempdir_in(base),
            None => b.tempdir(),
        }
        .map_err(|_| "spawn_failed")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700))
                .map_err(|_| "spawn_failed")?;
        }
        let cfg = root.path().join("cfg");
        std::fs::create_dir(root.path().join("work"))
            .and_then(|()| std::fs::create_dir(&cfg))
            .map_err(|_| "spawn_failed")?;
        adapter.command().map_err(|e| e.code())?;
        let (forced, sign_in) = adapter.isolate(&cfg).map_err(|e| e.code())?;
        Ok(CliProbe {
            kind,
            adapter,
            _sign_in: sign_in,
            root,
            forced,
        })
    }

    /// The program with `args`, without a shell, with its pipes open.
    pub(super) fn prepared(&self, args: &[&str]) -> Result<tokio::process::Command, &'static str> {
        let work = self.root.path().join("work");
        let mut cmd = self.adapter.command().map_err(|e| e.code())?;
        cmd.args(args)
            .env_clear()
            .envs(self.adapter.child_env(&work))
            .envs(self.forced.iter().map(|(k, v)| (k, v)))
            .current_dir(&work)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(cmd)
    }

    /// Runs the program with `args`, without a shell and without input.
    async fn run(&self, args: &[&str]) -> Result<Short, &'static str> {
        let mut cmd = self.prepared(args)?;
        cmd.stdin(Stdio::null());
        let mut child = Tree::spawn(cmd).await.map_err(|e| e.code())?;
        let (_, stdout, stderr) = child.pipes();
        let (out, err) = tokio::join!(capped(stdout), capped(stderr));
        let status = child.wait().await.map_err(|_| "spawn_failed")?;
        Ok(Short {
            success: status.success(),
            stdout: out,
            stderr: String::from_utf8_lossy(&err).into_owned(),
        })
    }

    /// Runs `--version` and classifies the version; `Err(code)` is a run or output failure.
    async fn check_version(&self) -> Result<VersionState, &'static str> {
        let r = self.run(&["--version"]).await?;
        if !r.success {
            return Err(classify_stderr(&r.stderr).map_or("cli_failed", |e| e.code()));
        }
        if self.kind != CliKind::Custom && r.stdout.iter().all(u8::is_ascii_whitespace) {
            return Err("cli_failed");
        }
        if cli_version::matters(self.kind) {
            if !cli_version::recent(self.kind, &r.stdout) {
                return Ok(if cli_version::too_old(self.kind, &r.stdout) {
                    VersionState::TooOld
                } else {
                    VersionState::Refused
                });
            }
            cli_version::remember(&self.adapter.destination().endpoint);
        }
        Ok(VersionState::Good)
    }

    /// `--version` succeeds and, for a known CLI, prints something.
    async fn version(&self) -> Result<(), &'static str> {
        match self.check_version().await? {
            VersionState::Good => Ok(()),
            VersionState::TooOld | VersionState::Refused => Err("cli_bad_args"),
            VersionState::Unknown => Err("cli_failed"),
        }
    }

    /// What the program says about its sign-in, as far as it can tell without a model request.
    async fn sign_in(&self) -> Result<Said, &'static str> {
        Ok(match self.kind {
            // An older version without `auth` stops at the unknown option and sends nothing.
            CliKind::Claude => {
                let r = self.run(&["auth", "status", "--json"]).await?;
                claude_said(&r.stdout)
            }
            CliKind::Codex => {
                let r = self.run(&["login", "status"]).await?;
                if r.success {
                    // The line goes to either pipe, depending on the version.
                    let line = format!("{}{}", String::from_utf8_lossy(&r.stdout), r.stderr);
                    codex_said(&line)
                } else if classify_stderr(&r.stderr) == Some(AdapterError::NotSignedIn) {
                    Said::Out
                } else {
                    Said::Unclear
                }
            }
            // No status command (0.42.0): without a sign-in file the isolated home has none.
            CliKind::Gemini if self.adapter.gemini_signed_in() => Said::In(None),
            CliKind::Gemini => Said::Out,
            CliKind::OpenCode => {
                let services = self.opencode_services().await?;
                Said::In(Some(opencode::plan(&services).to_owned()))
            }
            CliKind::Custom => Said::Unclear,
        })
    }

    /// The services whose sign-in the program finds in its isolated home. None: it is signed out,
    /// or its sign-in lies where Crastum does not look (see `opencode::SIGN_IN_FILES`).
    async fn opencode_services(&self) -> Result<Vec<String>, &'static str> {
        let args = ["auth", "list", "--standalone", "--format", "json"];
        let services = opencode::services(&self.run(&args).await?.stdout).ok_or("cli_failed")?;
        if services.is_empty() {
            return Err("cli_sign_in_unseen");
        }
        Ok(services)
    }

    /// The plan and the models of a signed-in OpenCode. One command after the other: two servers
    /// that make the database of a new home at the same time stop each other.
    pub(super) async fn opencode_offer(&self) -> Result<(String, Vec<Model>), &'static str> {
        let services = self.opencode_services().await?;
        let list = self.run(&["models", "--standalone"]).await?;
        if !list.success {
            return Err("cli_failed");
        }
        let models = opencode::models(&list.stdout, &services);
        Ok((opencode::plan(&services).to_owned(), models))
    }
}

/// What a program says about its sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    /// Signed in, with the plan when it names one.
    In(Option<String>),
    Out,
    Unclear,
}

/// The reply of `claude auth status --json`. It also holds the e-mail address and the
/// organization of the learner; only the plan is taken.
fn claude_said(stdout: &[u8]) -> Said {
    let Ok(v) = serde_json::from_slice::<Value>(stdout) else {
        return Said::Unclear;
    };
    let word = |k: &str| v.get(k).and_then(Value::as_str).and_then(plan_word);
    match v.get("loggedIn").and_then(Value::as_bool) {
        Some(true) => Said::In(word("subscriptionType").or_else(|| {
            word("authMethod")
                .filter(|m| m.starts_with("api_key"))
                .map(|_| API_KEY.to_owned())
        })),
        Some(false) => Said::Out,
        None => Said::Unclear,
    }
}

/// The line of a successful `codex login status`.
fn codex_said(line: &str) -> Said {
    let line = line.to_ascii_lowercase();
    if line.contains("not logged in") {
        Said::Out
    } else if !line.contains("logged in") {
        Said::Unclear
    } else if line.contains("chatgpt") {
        Said::In(Some("chatgpt".to_owned()))
    } else if line.contains("api key") {
        Said::In(Some(API_KEY.to_owned()))
    } else {
        Said::In(None)
    }
}

/// The plan of a program that is paid by use.
pub(super) const API_KEY: &str = "api_key";

/// A plan as the program names it (`max`, `pro`): one short word, or nothing.
pub(super) fn plan_word(s: &str) -> Option<String> {
    let ok = !s.is_empty()
        && s.len() <= 32
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    ok.then(|| s.to_ascii_lowercase())
}

/// Whether a program can be used without asking the learner ([`account`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// `ok` only when the program itself says that it is signed in; else a reason code.
    pub code: &'static str,
    /// The plan it names: one word (`max`), `chatgpt`, or `api_key` when each use is paid.
    pub plan: Option<String>,
    /// The model to connect it with, for a program that must not choose by itself
    /// ([`needs_model`]); none when only the learner can choose.
    pub model: Option<String>,
}

/// Whether a connection to this kind of program is of no use without a model.
pub fn needs_model(kind: ProviderKind) -> bool {
    kind == ProviderKind::OpenCodeCli
}

/// The models the program at `dest` offers, the best default first; for OpenCode only.
pub async fn offered_models(dest: &Destination, limit: Duration) -> Vec<String> {
    let fut = async {
        let probe = CliProbe::new(CliKind::OpenCode, dest, host_env())?;
        probe.opencode_offer().await
    };
    match tokio::time::timeout(limit, fut).await {
        Ok(Ok((_, models))) => models.into_iter().map(|m| m.id).collect(),
        _ => Vec::new(),
    }
}

/// Asks the program at `dest` for its version and its sign-in, within `limit`. Unlike
/// [`probe`], an unclear answer is `cli_failed`: nothing is connected on a guess. No model
/// request, and nothing that names the learner is kept.
pub async fn account(dest: &Destination, limit: Duration) -> Account {
    let refused = |code| Account {
        code,
        plan: None,
        model: None,
    };
    let Some(kind) = CliKind::of(dest.provider) else {
        return refused("cli_failed");
    };
    let fut = async {
        let probe = CliProbe::new(kind, dest, host_env())?;
        probe.version().await?;
        if kind == CliKind::OpenCode {
            let (plan, models) = probe.opencode_offer().await?;
            return Ok((Said::In(Some(plan)), opencode::default_model(&models)));
        }
        Ok((probe.sign_in().await?, None))
    };
    match tokio::time::timeout(limit, fut).await {
        Ok(Ok((Said::In(plan), model))) => Account {
            code: "ok",
            plan,
            model,
        },
        Ok(Ok((Said::Out, _))) => refused("cli_not_authenticated"),
        Ok(Ok((Said::Unclear, _))) => refused("cli_failed"),
        Ok(Err(code)) => refused(code),
        Err(_) => refused("cli_timeout"),
    }
}

/// Reads a pipe to its end and keeps the first [`MAX_STATUS_BYTES`]; the rest is drained,
/// so a talkative program is not stopped by a closed pipe.
async fn capped(pipe: Option<impl tokio::io::AsyncRead + Unpin>) -> Vec<u8> {
    let mut kept = Vec::new();
    if let Some(mut pipe) = pipe {
        let _ = (&mut pipe)
            .take(MAX_STATUS_BYTES)
            .read_to_end(&mut kept)
            .await;
        let _ = tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await;
    }
    kept
}

/// `--version`, then the sign-in state unless the learner entered a key.
async fn cli(
    kind: CliKind,
    dest: &Destination,
    has_key: bool,
    env: Vec<(String, String)>,
) -> ProbeResult {
    let check = async {
        let probe = CliProbe::new(kind, dest, env)?;
        probe.version().await?;
        // Anything unclear counts as signed in: the first request will tell.
        if !has_key && probe.sign_in().await? == Said::Out {
            return Err("cli_not_authenticated");
        }
        Ok("ok")
    };
    ProbeResult::code(check.await.unwrap_or_else(|code| code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpListener;

    const CANARY: &str = "ATLAS-CANARY-KEY-7f3a9c";

    /// One scripted HTTP/1.1 reply per connection; captures the request head.
    async fn fixture(status: &str, body: &str) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let heads = Arc::new(Mutex::new(Vec::new()));
        let seen = heads.clone();
        let reply = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = vec![0u8; 8192];
                let mut n = 0;
                loop {
                    let k = sock.read(&mut buf[n..]).await.unwrap_or(0);
                    if k == 0 {
                        break;
                    }
                    n += k;
                    if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") || n == buf.len() {
                        break;
                    }
                }
                seen.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&buf[..n]).to_lowercase());
                let _ = sock.write_all(reply.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        });
        (url, heads)
    }

    fn dest(provider: ProviderKind, endpoint: &str) -> Destination {
        Destination {
            provider,
            endpoint: endpoint.into(),
            model: "m".into(),
            args: Vec::new(),
            effort: None,
        }
    }

    fn clean(r: &ProbeResult) -> bool {
        !format!("{r:?} {}", serde_json::to_string(r).unwrap()).contains(CANARY)
    }

    #[tokio::test]
    async fn probe_anthropic_lists_models_with_the_key_header() {
        let (url, heads) = fixture(
            "200 OK",
            r#"{"data":[{"id":"claude-haiku-5-5","type":"model"},{"id":"bad id"}],"has_more":false}"#,
        )
        .await;
        let key = Secret::new(CANARY);
        let r = probe(&dest(ProviderKind::Anthropic, &url), Some(&key)).await;
        assert_eq!(r.code, "ok");
        assert_eq!(r.models, Some(vec!["claude-haiku-5-5".to_string()]));
        assert!(clean(&r));
        let head = heads.lock().unwrap()[0].clone();
        assert!(head.starts_with("get /v1/models http/1.1"));
        assert!(head.contains("anthropic-version: 2026-10-21"));
        assert!(head.contains("x-api-key:"));
        assert!(!head.contains("content-length: 1"), "no body is sent");
    }

    #[tokio::test]
    async fn probe_unauthorized_maps_to_http_unauthorized_and_never_shows_the_key() {
        let (url, _) = fixture("401 Unauthorized", &format!(r#"{{"echo":"{CANARY}"}}"#)).await;
        let key = Secret::new(CANARY);
        for kind in [ProviderKind::Anthropic, ProviderKind::OpenAiCompatible] {
            let r = probe(&dest(kind, &url), Some(&key)).await;
            assert_eq!(r.code, "http_unauthorized");
            assert_eq!(r.models, None);
            assert!(clean(&r));
        }
        let r = probe(&dest(ProviderKind::Anthropic, &url), None).await;
        assert_eq!(r.code, "missing_key");
    }

    #[tokio::test]
    async fn probe_status_redirect_and_malformed_codes() {
        for (status, body, code) in [
            ("404 Not Found", "{}", "http_not_found"),
            ("429 Too Many Requests", "{}", "http_rate_limited"),
            ("503 Service Unavailable", "{}", "http_server_error"),
            ("418 I'm a teapot", "{}", "http_status"),
            ("200 OK", "not json", "malformed"),
            ("200 OK", r#"{"models":7}"#, "malformed"),
        ] {
            let (url, _) = fixture(status, body).await;
            let r = probe(&dest(ProviderKind::Ollama, &url), None).await;
            assert_eq!(r.code, code, "{status}");
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut b = [0u8; 2048];
                let _ = s.read(&mut b).await;
                let _ = s
                    .write_all(b"HTTP/1.1 302 Found\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                    .await;
            }
        });
        let r = probe(&dest(ProviderKind::OpenAiCompatible, &url), None).await;
        assert_eq!(r.code, "redirect_refused");
    }

    #[tokio::test]
    async fn probe_ollama_and_openai_list_models() {
        let (url, heads) = fixture(
            "200 OK",
            r#"{"models":[{"name":"qwen2.5:7b","size":1},{"name":"llama3:8b"}]}"#,
        )
        .await;
        let r = probe(&dest(ProviderKind::Ollama, &url), None).await;
        assert_eq!(r.code, "ok");
        assert_eq!(r.models.unwrap(), ["qwen2.5:7b", "llama3:8b"]);
        assert!(heads.lock().unwrap()[0].starts_with("get /api/tags "));
        let (url, heads) = fixture("200 OK", r#"{"object":"list","data":[{"id":"gpt-x"}]}"#).await;
        let r = probe(
            &dest(ProviderKind::OpenAiCompatible, &format!("{url}/v1")),
            None,
        )
        .await;
        assert_eq!(r.code, "ok");
        let head = heads.lock().unwrap()[0].clone();
        assert!(head.starts_with("get /v1/models "));
        assert!(!head.contains("authorization"), "no key, no header");
    }

    #[tokio::test]
    async fn probe_refuses_bad_destinations_and_closed_ports() {
        let r = probe(&dest(ProviderKind::Ollama, "http://10.1.2.3:11434"), None).await;
        assert_eq!(r.code, "destination_not_loopback");
        let r = probe(&dest(ProviderKind::Anthropic, "http://example.com"), None).await;
        assert_eq!(r.code, "destination_insecure_remote");
        let r = probe(&dest(ProviderKind::Ollama, "http://127.0.0.1:1"), None).await;
        assert_eq!(r.code, "network_unreachable");
    }

    #[cfg(unix)]
    fn script(name: &str, body: &str) -> (tempfile::TempDir, String) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        (dir, path.display().to_string())
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_cli_runs_version_without_a_shell_in_a_private_folder() {
        let (_d, path) = script(
            "claude",
            "#!/bin/sh\n[ \"$1\" = \"--version\" ] || exit 3\n[ -z \"$ANTHROPIC_API_KEY\" ] || exit 4\n[ \"$(ls -A .)\" = \"\" ] || exit 5\necho 2.1.337\n",
        );
        let r = probe(&dest(ProviderKind::ClaudeCli, &path), None).await;
        assert_eq!(r.code, "ok");
        let (_d, path) = script("claude", "#!/bin/sh\nexit 1\n");
        let r = probe(&dest(ProviderKind::ClaudeCli, &path), None).await;
        assert_eq!(r.code, "cli_failed");
        let r = probe(&dest(ProviderKind::ClaudeCli, "/nonexistent/claude"), None).await;
        assert_eq!(r.code, "cli_not_installed");
        let r = probe(&dest(ProviderKind::ClaudeCli, "claude"), None).await;
        assert_eq!(r.code, "destination_relative_binary");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_cli_tells_signed_out_from_bad_arguments_and_failure() {
        let ok = "[ \"$1\" = --version ] && { echo tool 1.0.0; exit 0; }\n";
        let claude = |json: &str| format!("#!/bin/sh\n{ok}echo '{json}'\nexit 1\n");
        let codex = |text: &str| format!("#!/bin/sh\n{ok}echo '{text}' >&2\nexit 1\n");
        use ProviderKind::{ClaudeCli, CodexCli, CustomCli};
        for (kind, body, code) in [
            (
                ClaudeCli,
                claude(r#"{"loggedIn": false}"#),
                "cli_not_authenticated",
            ),
            (ClaudeCli, claude(r#"{"loggedIn": true}"#), "ok"),
            (ClaudeCli, claude("error: unknown option"), "ok"),
            (CodexCli, codex("Not logged in"), "cli_not_authenticated"),
            (CodexCli, codex("some notice"), "ok"),
            // It would keep its tools: refused before any question.
            (
                CodexCli,
                "#!/bin/sh\necho codex-cli 0.146.0\n".into(),
                "cli_bad_args",
            ),
            (CustomCli, "#!/bin/sh\nexit 0\n".into(), "ok"),
            (
                CustomCli,
                "#!/bin/sh\necho 'unknown option --version' >&2\nexit 2\n".into(),
                "cli_bad_args",
            ),
        ] {
            let (_d, path) = script("tool", &body);
            let r = probe(&dest(kind, &path), None).await;
            assert_eq!(r.code, code, "{kind:?} {body}");
        }
        // A key the learner entered replaces the program's own sign-in.
        let (_d, path) = script("tool", &codex("Not logged in"));
        let r = probe(&dest(CodexCli, &path), Some(&Secret::new(CANARY))).await;
        assert_eq!(r.code, "ok");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_account_needs_a_clear_yes_and_keeps_only_the_plan() {
        use ProviderKind::{ClaudeCli, CodexCli};
        let claude = |json: &str| {
            format!(
                "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 2.1.354; else echo '{json}'; fi\n"
            )
        };
        let codex = |said: &str| {
            format!(
                "#!/bin/sh\nif [ \"$1\" = --version ]; then echo codex-cli 0.177.4; else {said}; fi\n"
            )
        };
        let ok = |plan: &str| ("ok", Some(plan.to_owned()));
        for (kind, body, want) in [
            (
                ClaudeCli,
                claude(
                    r#"{"loggedIn":true,"subscriptionType":"max","email":"someone@example.org"}"#,
                ),
                ok("max"),
            ),
            (
                ClaudeCli,
                claude(r#"{"loggedIn":true,"authMethod":"api_key"}"#),
                ok("api_key"),
            ),
            // Not a word: shown as no plan, never as the program's text.
            (
                ClaudeCli,
                claude(r#"{"loggedIn":true,"subscriptionType":"<b>max</b> someone"}"#),
                ("ok", None),
            ),
            (
                ClaudeCli,
                claude(r#"{"loggedIn":false}"#),
                ("cli_not_authenticated", None),
            ),
            (ClaudeCli, claude("unknown command"), ("cli_failed", None)),
            (
                CodexCli,
                codex("echo Logged in using ChatGPT >&2"),
                ok("chatgpt"),
            ),
            (
                CodexCli,
                codex("echo Logged in using an API key - sk-x"),
                ok("api_key"),
            ),
            (
                CodexCli,
                codex("echo Not logged in >&2; exit 1"),
                ("cli_not_authenticated", None),
            ),
            (
                CodexCli,
                codex("echo Not logged in"),
                ("cli_not_authenticated", None),
            ),
            (CodexCli, codex("echo hello"), ("cli_failed", None)),
        ] {
            let (_d, path) = script("tool", &body);
            let a = account(&dest(kind, &path), PROBE_TIMEOUT).await;
            assert_eq!((a.code, a.plan), want, "{body}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn probe_gemini_needs_a_sign_in_file() {
        let (d, path) = script("gemini", "#!/bin/sh\necho 0.42.0\n");
        let gemini = dest(ProviderKind::GeminiCli, &path);
        let env = || {
            let mut v: Vec<_> = std::env::vars().filter(|(k, _)| k == "PATH").collect();
            v.push(("HOME".into(), d.path().display().to_string()));
            v
        };
        let r = cli(CliKind::Gemini, &gemini, false, env()).await;
        assert_eq!(r.code, "cli_not_authenticated");
        std::fs::create_dir(d.path().join(".gemini")).unwrap();
        std::fs::write(d.path().join(".gemini/oauth_creds.json"), "{}").unwrap();
        assert_eq!(cli(CliKind::Gemini, &gemini, false, env()).await.code, "ok");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_hanging_program_times_out() {
        let (_d, path) = script("claude", "#!/bin/sh\nsleep 30\n");
        let d = dest(ProviderKind::ClaudeCli, &path);
        let limit = Duration::from_millis(200);
        assert_eq!(probe_within(&d, None, limit).await.code, "cli_timeout");
        assert!(!version_ok(&d, limit).await);
        assert_eq!(version_state(&d, limit).await, VersionState::Unknown);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn version_state_distinguishes_good_too_old_and_unknown() {
        let (_d, good) = script("codex", "#!/bin/sh\necho codex-cli 0.177.4\n");
        let (_d, old) = script("codex", "#!/bin/sh\necho codex-cli 0.146.0\n");
        let (_d, bad_args) = script(
            "codex",
            "#!/bin/sh\necho 'unknown option --version' >&2\nexit 2\n",
        );
        let (_d, empty) = script("codex", "#!/bin/sh\nexit 0\n");
        assert_eq!(
            version_state(&dest(ProviderKind::CodexCli, &good), PROBE_TIMEOUT).await,
            VersionState::Good
        );
        assert_eq!(
            version_state(&dest(ProviderKind::CodexCli, &old), PROBE_TIMEOUT).await,
            VersionState::TooOld
        );
        // Refused arguments and empty output are Unknown, never TooOld.
        assert_eq!(
            version_state(&dest(ProviderKind::CodexCli, &bad_args), PROBE_TIMEOUT).await,
            VersionState::Unknown
        );
        assert_eq!(
            version_state(&dest(ProviderKind::CodexCli, &empty), PROBE_TIMEOUT).await,
            VersionState::Unknown
        );
    }
}
