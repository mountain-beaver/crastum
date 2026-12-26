//! OpenCode as a tutor (D-131). It is an agent with a shell and file tools and has no switch that
//! turns them off, so Crastum hands it a configuration that denies every action. Checked on 2.5.1
//! against a mock provider that asked for each tool: without the lock it read, changed and made
//! files; with it no tool is offered to the model and every call is refused.
//!
//! It sees a home that holds only its sign-in file: no settings, plugins, MCP servers, agents,
//! instructions or history of the learner.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::Collector;
use super::cli::{Parsed, classify_message, n};
use super::subscription::{Model, model_id};
use super::{AdapterError, StopReason};

/// Sign-in file linked into the isolated home, below its data folder. Version 2 reads it, but keeps
/// a new sign-in only in `opencode.db`, together with every conversation of the learner. That file
/// is never linked or read.
pub(super) const SIGN_IN_FILES: &[&str] = &["auth.json"];

/// The agent of [`config`].
const AGENT: &str = "crastum";

/// Models that would answer when the learner chose none, the first one offered. All of them
/// belong to OpenCode Go: a paid key never gets a model the learner did not pick.
const PREFERRED: [&str; 1] = ["opencode-go/deepseek-v4.1-flash"];
const GO: &str = "opencode-go";

/// Most models kept.
const MAX_MODELS: usize = 40;

/// The configuration of every run: nothing is allowed, nothing of the learner is loaded, and the
/// program neither updates itself nor shares a conversation.
fn config() -> String {
    let deny = json!([{"action": "*", "resource": "*", "effect": "deny"}]);
    json!({
        "permissions": deny,
        "policies": [
            {"action": "mcp.use", "resource": "*", "effect": "deny"},
            {"action": "plugin.use", "resource": "*", "effect": "deny"},
        ],
        "update": "disable",
        "share": "disabled",
        "agents": {
            AGENT: {"mode": "primary", "system": "You are a tutor.", "permissions": deny},
        },
    })
    .to_string()
}

/// Where the program reads settings of the computer's administrator. They win over [`config`], so
/// they could allow what it denies (checked on 2.5.1).
fn system_settings() -> Vec<PathBuf> {
    if cfg!(windows) {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        return vec![PathBuf::from(format!("{drive}\\ProgramData\\opencode"))];
    }
    if !cfg!(target_os = "macos") {
        return vec!["/etc/opencode".into()];
    }
    let managed = Path::new("/Library/Managed Preferences");
    let plist = "ai.opencode.managed.plist";
    let mut all = vec![
        "/Library/Application Support/opencode".into(),
        managed.join(plist),
    ];
    let users = std::fs::read_dir(managed).into_iter().flatten().flatten();
    all.extend(users.map(|u| u.path().join(plist)));
    all
}

/// Whether the lock holds on this computer: without settings of an administrator.
pub(super) fn lock_holds() -> bool {
    !system_settings().iter().any(|p| present(p))
}

/// A file, or a folder that is not empty; what cannot be read counts as present.
fn present(path: &Path) -> bool {
    match std::fs::read_dir(path) {
        Ok(mut entries) => entries.next().is_some(),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

/// The variables that point the program at `home` and lock it. They win over inherited ones.
pub(super) fn env(home: &Path) -> Vec<(String, String)> {
    let dir = |p: &str| home.join(p).display().to_string();
    let mut env = vec![
        ("HOME".to_owned(), dir("")),
        ("XDG_CONFIG_HOME".to_owned(), dir(".config")),
        ("XDG_DATA_HOME".to_owned(), dir(DATA_HOME)),
        ("XDG_CACHE_HOME".to_owned(), dir(".cache")),
        ("XDG_STATE_HOME".to_owned(), dir(".local/state")),
        ("XDG_RUNTIME_DIR".to_owned(), dir("run")),
        ("OPENCODE_CONFIG_CONTENT".to_owned(), config()),
        ("OPENCODE_DISABLE_PROJECT_CONFIG".to_owned(), "1".to_owned()),
        ("OPENCODE_DISABLE_CLAUDE_CODE".to_owned(), "1".to_owned()),
    ];
    if cfg!(windows) {
        env.push(("USERPROFILE".to_owned(), dir("")));
    }
    env
}

/// The data folder below a home, where the program keeps `opencode/auth.json`.
pub(super) const DATA_HOME: &str = ".local/share";

/// A private server for this one run (never the background service, which has the learner's own
/// settings), the locked agent, and a title, so that no request is spent on inventing one.
pub(super) const RUN_ARGS: [&str; 8] = [
    "run",
    "--standalone",
    "--agent",
    AGENT,
    "--format",
    "json",
    "--title",
    "Crastum",
];

/// One event of `run --format json`. A text comes whole, when the model has finished it.
pub(super) fn parse(
    v: &Value,
    p: &mut Parsed,
    out: &mut Collector<'_>,
) -> Result<(), AdapterError> {
    out.alive();
    match v.get("type").and_then(Value::as_str).unwrap_or("") {
        "step_start" | "reasoning" => {}
        "text" => {
            let text = v.pointer("/part/text").and_then(Value::as_str);
            out.push(text.ok_or(AdapterError::Malformed { what: "text" })?)?;
        }
        "step_finish" => {
            p.usage.input_tokens = n(v, "/part/tokens/input");
            p.usage.cache_read_tokens = n(v, "/part/tokens/cache/read");
            p.usage.cache_write_tokens = n(v, "/part/tokens/cache/write");
            // Thinking is billed as output.
            p.usage.output_tokens = n(v, "/part/tokens/output")
                .map(|o| o.saturating_add(n(v, "/part/tokens/reasoning").unwrap_or(0)));
            out.report_usage(&p.usage);
            p.result_seen = true;
            p.stop = Some(match v.pointer("/part/reason").and_then(Value::as_str) {
                Some("length") => StopReason::MaxTokens,
                Some("content-filter") => StopReason::Refusal,
                Some("tool-calls") => return Err(AdapterError::ToolUse),
                Some("error") => return Err(AdapterError::ProviderError),
                _ => StopReason::End,
            });
        }
        "error" => {
            // `provider.auth`, `provider.go-limit`; the server's reply below it is not read.
            let text = |k: &str| v.pointer(k).and_then(Value::as_str).unwrap_or_default();
            let status = n(v, "/error/status").unwrap_or_default();
            // The key was refused. Signing in again would not help: see `SIGN_IN_FILES`.
            if text("/error/type") == "provider.auth" || status == 401 {
                return Err(AdapterError::Status { status: 401 });
            }
            let said = format!("{} status {status}", text("/error/message"));
            let known = match classify_message(&said) {
                // With such a status this is a failure of the moment, not a gone model.
                Some(AdapterError::CliModelUnavailable)
                    if matches!(status, 408 | 429 | 500..=599) =>
                {
                    classify_message(&format!("status {status}"))
                }
                known => known,
            };
            return Err(known.unwrap_or(AdapterError::ProviderError));
        }
        // A tool, a changed file, a helper, or something this version does not know.
        _ if v.get("part").is_some() => return Err(AdapterError::ToolUse),
        _ => {}
    }
    Ok(())
}

/// The services the program is signed in to, from `auth list --format json`; `None` when the
/// answer cannot be read. Only their IDs are taken.
pub(super) fn services(stdout: &[u8]) -> Option<Vec<String>> {
    let v: Value = serde_json::from_slice(stdout).ok()?;
    let connected = |s: &&Value| {
        s.get("connections")
            .and_then(Value::as_array)
            .is_some_and(|c| !c.is_empty())
    };
    let all = v.as_array()?.iter().filter(connected);
    Some(
        all.filter_map(|s| s.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect(),
    )
}

/// The plan these services stand for: the subscription, or a key that is paid by use.
pub(super) fn plan(services: &[String]) -> &'static str {
    if services.iter().any(|s| s == GO) {
        "go"
    } else {
        super::probe::API_KEY
    }
}

/// Whether a model costs nothing because its maker may keep and learn from what is sent.
fn pays_with_data(id: &str) -> bool {
    id.split(['/', '-', ':'])
        .any(|w| matches!(w, "free" | "contributor"))
        || id.ends_with("/big-pickle")
}

/// The models of the signed-in services, from the lines of `models`: those of the subscription
/// first, the preferred one at the top. Models that are paid for with the learner's data are
/// never offered, nor those of services without a sign-in.
pub(super) fn models(stdout: &[u8], services: &[String]) -> Vec<Model> {
    let text = String::from_utf8_lossy(stdout);
    let mut ids: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|id| model_id(id) && !pays_with_data(id))
        .filter(|id| {
            id.split_once('/')
                .is_some_and(|(s, _)| services.iter().any(|known| known == s))
        })
        .collect();
    let rank = |id: &str| {
        let place = PREFERRED.iter().position(|p| *p == id);
        let go = id.split('/').next() == Some(GO);
        (place.unwrap_or(PREFERRED.len()), !go)
    };
    ids.sort_by_key(|id| rank(id));
    ids.into_iter()
        .take(MAX_MODELS)
        .map(|id| Model {
            id: id.to_owned(),
            name: id.rsplit('/').next().unwrap_or(id).to_owned(),
        })
        .collect()
}

/// The model of a connection nobody chose one for: only one of the subscription.
pub(super) fn default_model(models: &[Model]) -> Option<String> {
    let first = models.first()?;
    first
        .id
        .strip_prefix(GO)
        .is_some_and(|rest| rest.starts_with('/'))
        .then(|| first.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(models: &[Model]) -> Vec<&str> {
        models.iter().map(|m| m.id.as_str()).collect()
    }

    #[test]
    fn settings_of_an_administrator_are_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let place = dir.path().join("opencode");
        assert!(!present(&place));
        std::fs::create_dir(&place).unwrap();
        assert!(!present(&place), "an empty folder says nothing");
        let file = place.join("opencode.json");
        std::fs::write(&file, "{}").unwrap();
        assert!(present(&place) && present(&file));
        assert!(!system_settings().is_empty());
    }

    #[test]
    fn only_services_with_a_sign_in_count() {
        let list = br#"[
            {"id":"opencode-go","name":"OpenCode Go","connections":[{"type":"credential","id":"secret-id","label":"API key","method":"key"}]},
            {"id":"openrouter","name":"OpenRouter","connections":[]}]"#;
        let go = services(list).unwrap();
        assert_eq!(go, ["opencode-go"]);
        assert_eq!(plan(&go), "go");
        assert_eq!(plan(&["openrouter".to_owned()]), "api_key");
        assert_eq!(services(b"[]"), Some(vec![]));
        assert_eq!(services(b"No authenticated integrations"), None);
    }

    #[test]
    fn models_paid_with_data_or_without_a_sign_in_are_not_offered() {
        let list = b"opencode-go/claude-haiku-5-5\nopencode-go/beam-contributor\nopencode-go/iceman-contributor-free\nopencode-go/deepseek-v4.1-flash\nopencode/big-pickle\nopencode/hy4-flash-free\nopenrouter/some/model:free\nopenrouter/some/model\n--auto\nopencode-go/freedom-1\n";
        let go = models(list, &["opencode-go".to_owned()]);
        assert_eq!(
            ids(&go),
            [
                "opencode-go/deepseek-v4.1-flash",
                "opencode-go/claude-haiku-5-5",
                "opencode-go/freedom-1"
            ]
        );
        assert_eq!(go[0].name, "deepseek-v4.1-flash");
        assert_eq!(
            default_model(&go).as_deref(),
            Some("opencode-go/deepseek-v4.1-flash")
        );
        // A key that is paid by use offers its models but chooses none.
        let paid = models(list, &["openrouter".to_owned(), "opencode".to_owned()]);
        assert_eq!(ids(&paid), ["openrouter/some/model"]);
        assert_eq!(default_model(&paid), None);
        assert_eq!(default_model(&[]), None);
    }
}
