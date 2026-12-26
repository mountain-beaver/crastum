//! CLI adapters: `claude -p`, Gemini CLI, `codex exec` (D-31) and a program the learner
//! chose (MVP v2), each under the learner's own sign-in. The program is started directly (no shell; arguments are passed as a
//! list), in a fresh empty temporary directory that is removed afterwards, with a cleared
//! environment plus an allowlist (home, path, locale, XDG and TLS certificate variables,
//! and the tool's own config directory). API keys and tokens of the parent process are
//! never inherited; a key the learner enters for a CLI is passed explicitly. The prompt
//! goes through stdin, not the argument list. Output is read line by line (JSON events, or
//! plain text for a custom CLI) under a byte cap; on cancel, timeout or drop the whole process
//! tree is killed. A complete reply of Claude Code or Codex ends at its last event; the program
//! then exits in the background ([`super::tail`]). On Windows an npm `.cmd` shim is never run: its target is started.
//!
//! Structured requests ask for one JSON object. A free chat request
//! ([`RequestKind::FreeChat`]) gets no such instruction and its text is streamed as is.
//!
//! Flags checked 2026-12-21 by running each program: `claude` 2.1.337 (signed in; it accepts
//! `--max-turns`, which `--help` does not list), `codex-cli` 0.146.0 and Gemini CLI 0.42.0
//! (both from nixpkgs, not signed in: flags, event stream and error texts only). A version
//! that refuses a flag gives `cli_bad_args`; no isolation flag is ever dropped silently.
//!
//! [`RequestKind::FreeChat`]: crate::consent::RequestKind::FreeChat

use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout, Command};

use super::cli_version;
use super::host_env::{Os, env_get, host_env, put_program_dir_first};
use super::opencode;
use super::probe;
use super::proc::Tree;
use super::shim::{self, Launch};
use super::signin::SignIn;
use super::tail::Tail;
use super::{Adapter, AdapterError, BoxFuture, Collector, LineSplitter, StopReason};
use crate::consent::{ApprovedRequest, Destination, DestinationError, runs_stdin};
use crate::meter::Usage;
use crate::secret::Secret;

mod cache;
mod choice;
mod claude;
mod kind;
mod spare;
mod stderr;
use choice::{push_args, started, stdout_cap};
pub use kind::CliKind;
pub use spare::Spare;
use stderr::read_stderr;

/// Environment variables a CLI may inherit. Nothing else from the parent is passed. Names
/// match without case on Windows only.
pub const ENV_ALLOWLIST: &[&str] = &[
    "HOME",
    "PATH",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "XDG_RUNTIME_DIR",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "NIX_SSL_CERT_FILE",
    // Windows: the profile folders where the CLIs and Node keep their files, and what Node
    // needs to start at all. None of them holds a credential.
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "SystemRoot",
    "SystemDrive",
    // Node's own child processes use it; without it "cmd.exe" would be searched in PATH.
    "ComSpec",
    "PATHEXT",
    "TEMP",
    "TMP",
];

/// An MCP server name that never exists: an allowlist naming only it allows none.
pub const NO_SUCH_SERVER: &str = "atlas-no-mcp-server";

/// Stderr kept for classifying a failure (never shown or logged): half head, half tail.
pub const MAX_STDERR_BYTES: usize = 16 * 1024;

/// One CLI adapter.
pub struct CliAdapter {
    kind: CliKind,
    dest: Destination,
    parent_env: Vec<(String, String)>,
    extra_env: Vec<(String, Secret)>,
    /// What is started; none for a batch file that cannot be resolved.
    launch: Option<Launch>,
    /// Where a program started ahead waits ([`CliAdapter::with_spare`]), and its count of
    /// changes when this adapter was made.
    spare: Option<(u64, Spare)>,
}

/// A running program and what lives as long as it does.
struct Started {
    /// Dropped in this order: the process tree, then its sign-in files, then the folder.
    tree: Tree,
    sign_in: SignIn,
    root: tempfile::TempDir,
    stdin: ChildStdin,
    stdout: ChildStdout,
    stderr: ChildStderr,
}

impl std::fmt::Debug for CliAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CliAdapter")
            .field("kind", &self.kind)
            .field("dest", &self.dest)
            .field(
                "extra_env",
                &self.extra_env.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl CliAdapter {
    /// An adapter for `dest`, whose endpoint is the absolute path of the program.
    /// The parent environment is read once here; only allowlisted variables pass on.
    pub fn new(kind: CliKind, dest: Destination) -> Result<CliAdapter, DestinationError> {
        CliAdapter::with_env(kind, dest, host_env())
    }

    /// As [`CliAdapter::new`] with an explicit parent environment (tests, sandboxed hosts).
    pub fn with_env(
        kind: CliKind,
        dest: Destination,
        parent_env: Vec<(String, String)>,
    ) -> Result<CliAdapter, DestinationError> {
        dest.check()?;
        if dest.provider != kind.provider() || !Path::new(&dest.endpoint).is_file() {
            return Err(DestinationError::RelativeBinary);
        }
        // A link to a shell under another name is still a shell.
        if kind == CliKind::Custom
            && std::fs::canonicalize(&dest.endpoint)
                .is_ok_and(|p| runs_stdin(&p.display().to_string(), &dest.args))
        {
            return Err(DestinationError::ShellProgram);
        }
        let launch = shim::launch(Os::HOST, &dest.endpoint, &parent_env);
        if kind == CliKind::Custom
            && launch.as_ref().is_none_or(|l| {
                // A shim's own script counts as an argument.
                let args = [l.prefix.as_slice(), &dest.args].concat();
                runs_stdin(&l.program.to_string_lossy(), &args)
            })
        {
            return Err(DestinationError::ShellProgram);
        }
        Ok(CliAdapter {
            kind,
            dest,
            parent_env,
            extra_env: Vec::new(),
            launch,
            spare: None,
        })
    }

    /// Passes a credential the learner entered for this CLI (for example
    /// `GEMINI_API_KEY`) as an environment variable of the child only.
    pub fn with_secret_env(mut self, name: &str, value: Secret) -> CliAdapter {
        self.extra_env.push((name.to_string(), value));
        self
    }

    /// The command that starts the program, without the request's arguments; an error for a
    /// batch file that is not an npm shim.
    pub(super) fn command(&self) -> Result<Command, AdapterError> {
        let launch = self.launch.as_ref().ok_or(AdapterError::NotInstalled)?;
        let mut cmd = Command::new(&launch.program);
        cmd.args(&launch.prefix);
        Ok(cmd)
    }

    /// The arguments for a request. The prompt goes to stdin and Claude's system text is
    /// read from `system_file`: a Windows command line is limited to 32767 characters.
    pub fn args(&self, req: &ApprovedRequest, system_file: &Path) -> Vec<String> {
        let gemini_prompt = if req.kind().is_free_text() {
            // Headless mode needs `--prompt`; its text is appended to stdin, so an empty one
            // adds nothing to a free chat.
            ""
        } else {
            "Follow the instructions above and reply with the JSON object only."
        };
        let mut a: Vec<String> = match self.kind {
            CliKind::Claude => [
                "-p",
                "--output-format",
                "stream-json",
                "--verbose",
                "--include-partial-messages",
                // No built-in tools, no MCP servers, no plugins, hooks, skills, slash
                // commands or settings files; anything not pre-approved is denied.
                "--tools",
                "",
                "--strict-mcp-config",
                "--mcp-config",
                r#"{"mcpServers":{}}"#,
                "--safe-mode",
                "--restricted",
                "--disable-slash-commands",
                "--permission-mode",
                "dontAsk",
                "--no-session-persistence",
                "--max-turns",
                "1",
                "--system-prompt-file",
            ]
            .iter()
            .map(|s| s.to_string())
            .chain([system_file.display().to_string()])
            .collect(),
            CliKind::Gemini => [
                "--output-format",
                "stream-json",
                // No extensions and no MCP server (the allowlist names none); built-in
                // tools are switched off by the system settings file (gemini_settings).
                "--extensions",
                "none",
                "--allowed-mcp-server-names",
                NO_SUCH_SERVER,
                "--approval-mode",
                "default",
                "--prompt",
                gemini_prompt,
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            CliKind::Codex => [
                "exec",
                "--json",
                "--sandbox",
                "read-only",
                "--skip-git-repo-check",
                "--ephemeral",
                // No user config (and so no MCP servers or profiles), no rules files; the
                // shell, exec and image tools and web search are off.
                "--ignore-user-config",
                "--ignore-rules",
                "-c",
                "features.shell_tool=false",
                "-c",
                "features.unified_exec=false",
                "-c",
                "features.view_image=false",
                // Tools that newer versions switch on by default (0.146.0); an unknown
                // feature key is ignored by older ones.
                "-c",
                "features.apps=false",
                "-c",
                "features.plugins=false",
                "-c",
                "features.browser_use=false",
                "-c",
                "features.computer_use=false",
                "-c",
                "features.in_app_browser=false",
                "-c",
                "features.image_generation=false",
                "-c",
                "features.multi_agent=false",
                // The helpers of the model, whatever the feature is called.
                "-c",
                "agents.enabled=false",
                "-c",
                r#"web_search="disabled""#,
                // No project instructions (AGENTS.md) and no walk above the working
                // directory for a project root (an empty marker list keeps the root at
                // the working directory).
                "-c",
                "project_doc_max_bytes=0",
                "-c",
                "project_root_markers=[]",
                "--color",
                "never",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            CliKind::OpenCode => opencode::RUN_ARGS.iter().map(|s| s.to_string()).collect(),
            // Exactly the learner's arguments; the model, if any, is only a label.
            CliKind::Custom => return self.dest.args.clone(),
        };
        push_args(self.kind, &self.dest, &mut a);
        if self.kind == CliKind::Codex {
            a.push("-".into());
        }
        a
    }

    /// The text written to stdin.
    pub fn stdin_text(&self, req: &ApprovedRequest) -> String {
        let p = req.payload();
        match self.kind {
            // The system text travels in the --system-prompt-file.
            CliKind::Claude => p.user.clone(),
            // No separate system channel: a free chat names the two parts, so the
            // conversation is not read as instructions.
            _ if req.kind().is_free_text() => format!(
                "# Instructions\n\n{}\n\n# Conversation\n\n{}",
                p.system, p.user
            ),
            _ => format!("{}\n\n{}", p.system, p.user),
        }
    }

    /// The environment of the child. `tmp` becomes its temporary folder.
    pub fn child_env(&self, tmp: &Path) -> Vec<(String, String)> {
        filtered_env(
            Os::HOST,
            &self.parent_env,
            self.kind.own_env(),
            &self.dest.endpoint,
            tmp,
        )
    }
}

fn filtered_env(
    os: Os,
    parent: &[(String, String)],
    own: &[&str],
    program: &str,
    tmp: &Path,
) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = parent
        .iter()
        .filter(|(k, _)| {
            ENV_ALLOWLIST
                .iter()
                .chain(own)
                .any(|allowed| os.same_name(k, allowed))
        })
        .cloned()
        .collect();
    put_program_dir_first(os, &mut env, program);
    let tmp = tmp.display().to_string();
    if os == Os::Windows {
        env.retain(|(k, _)| !os.same_name(k, "TEMP") && !os.same_name(k, "TMP"));
        env.push(("TEMP".into(), tmp.clone()));
        env.push(("TMP".into(), tmp.clone()));
    }
    env.push(("TMPDIR".into(), tmp));
    env.push(("NO_COLOR".into(), "1".into()));
    env
}

/// A 0700 temporary directory under `base` (or the system temp directory).
fn private_dir(base: Option<&Path>, prefix: &str) -> Result<tempfile::TempDir, AdapterError> {
    let mut b = tempfile::Builder::new();
    b.prefix(prefix);
    let dir = match base {
        Some(base) => b.tempdir_in(base),
        None => b.tempdir(),
    }
    .map_err(|_| AdapterError::Spawn)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))
            .map_err(|_| AdapterError::Spawn)?;
    }
    Ok(dir)
}

/// Age at which a private folder of a run cannot belong to a running program any more.
const STALE_RUN: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// Removes private folders that a crashed app left behind (they can hold a sign-in copy).
/// Younger ones may belong to another running instance.
pub fn sweep_stale_runs() {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    for base in runtime.into_iter().chain([std::env::temp_dir()]) {
        sweep(&base, STALE_RUN);
    }
}

fn sweep(base: &Path, age: std::time::Duration) {
    for entry in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // `DirEntry::metadata` does not follow links.
        let stale = (name.starts_with(RUN_PREFIX) || name.starts_with(PROBE_PREFIX))
            && entry.metadata().is_ok_and(|m| {
                m.is_dir()
                    && m.modified()
                        .is_ok_and(|t| t.elapsed().is_ok_and(|e| e >= age))
            });
        if stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Names of the private folders of a run and of a probe.
const RUN_PREFIX: &str = "atlas-cli-";
pub(super) const PROBE_PREFIX: &str = "atlas-probe-";

/// A 0700 directory `name` inside `root`.
fn private_subdir(root: &Path, name: &str) -> Result<PathBuf, AdapterError> {
    let dir = root.join(name);
    std::fs::create_dir(&dir).map_err(|_| AdapterError::Spawn)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| AdapterError::Spawn)?;
    }
    Ok(dir)
}

/// Sign-in files linked into an isolated Gemini home (`<home>/.gemini/`).
pub const GEMINI_SIGN_IN_FILES: &[&str] = &[
    "oauth_creds.json",
    "gemini-credentials.json",
    "google_accounts.json",
];
/// Sign-in file linked into an isolated `CODEX_HOME`.
pub const CODEX_SIGN_IN_FILES: &[&str] = &["auth.json"];

impl CliAdapter {
    fn parent(&self, key: &str) -> Option<&str> {
        env_get(Os::HOST, &self.parent_env, key).filter(|v| Path::new(v).is_absolute())
    }

    fn home(&self) -> Option<&str> {
        self.parent("HOME")
            .or_else(|| cfg!(windows).then(|| self.parent("USERPROFILE")).flatten())
    }

    fn private_base(&self) -> Option<PathBuf> {
        self.parent("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
    }

    /// The CLI's own config directory in the learner's home.
    fn real_config_dir(&self) -> Option<PathBuf> {
        match self.kind {
            CliKind::Claude | CliKind::Custom => None,
            CliKind::Gemini => self
                .parent("GEMINI_CLI_HOME")
                .or(self.home())
                .map(|h| Path::new(h).join(".gemini")),
            CliKind::Codex => self
                .parent("CODEX_HOME")
                .map(PathBuf::from)
                .or(self.home().map(|h| Path::new(h).join(".codex"))),
            CliKind::OpenCode => self
                .parent("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or(self.home().map(|h| Path::new(h).join(opencode::DATA_HOME)))
                .map(|d| d.join("opencode")),
        }
    }

    /// Prepares the isolated config home in `cfg` and returns the variables that point
    /// the CLI at it. Gemini and Codex see a home holding only their sign-in files
    /// (linked, or on Windows written back by the returned guard, so a token refresh
    /// reaches the original), so no user settings, global
    /// context or instruction files, `.env`, hooks, extensions or MCP servers are
    /// loaded. Claude Code keeps its own config directory: `--safe-mode --restricted`
    /// (checked on the installed version) turn those off.
    pub(super) fn isolate(
        &self,
        cfg: &Path,
    ) -> Result<(Vec<(String, String)>, SignIn), AdapterError> {
        let mut env = Vec::new();
        let mut sign_in = SignIn::default();
        let real = self.real_config_dir();
        let mut link = |files: &[&str], into: &Path| -> Result<(), AdapterError> {
            std::fs::create_dir_all(into).map_err(|_| AdapterError::Spawn)?;
            if let Some(real) = &real {
                for f in files {
                    let src = real.join(f);
                    if src.is_file() {
                        sign_in
                            .share(&src, &into.join(f))
                            .map_err(|_| AdapterError::Spawn)?;
                    }
                }
            }
            Ok(())
        };
        match self.kind {
            CliKind::Claude | CliKind::Custom => {}
            CliKind::Gemini => {
                let home = cfg.join("home");
                link(GEMINI_SIGN_IN_FILES, &home.join(".gemini"))?;
                let settings = gemini_settings(self.selected_gemini_auth().as_deref());
                let path = cfg.join("system-settings.json");
                std::fs::write(&path, settings).map_err(|_| AdapterError::Spawn)?;
                let home = home.display().to_string();
                env.push(("GEMINI_CLI_HOME".into(), home.clone()));
                if cfg!(windows) {
                    env.push(("USERPROFILE".into(), home.clone()));
                }
                env.push(("HOME".into(), home));
                env.push((
                    "GEMINI_CLI_SYSTEM_SETTINGS_PATH".into(),
                    path.display().to_string(),
                ));
                // Headless mode refuses an untrusted folder (0.42.0, exit 55). The folder is
                // the empty private one; a variable, because older versions lack the flag.
                env.push(("GEMINI_CLI_TRUST_WORKSPACE".into(), "true".into()));
            }
            CliKind::Codex => {
                // HOME too: Codex also reads home-level files such as ~/.agents/skills.
                let home = cfg.join("home");
                let codex_home = home.join(".codex");
                link(CODEX_SIGN_IN_FILES, &codex_home)?;
                env.push(("CODEX_HOME".into(), codex_home.display().to_string()));
                if cfg!(windows) {
                    env.push(("USERPROFILE".into(), home.display().to_string()));
                }
                env.push(("HOME".into(), home.display().to_string()));
            }
            CliKind::OpenCode => {
                // Not started at all, for a question or for a look at its sign-in.
                if !opencode::lock_holds() {
                    return Err(AdapterError::Exit { code: 1 });
                }
                let home = cfg.join("home");
                let data = home.join(opencode::DATA_HOME).join("opencode");
                link(opencode::SIGN_IN_FILES, &data)?;
                private_subdir(&home, "run")?;
                env.extend(opencode::env(&home));
            }
        }
        Ok((env, sign_in))
    }

    /// Starts the program for `req` in its own private folder. `streamed`: it stays up until
    /// its message arrives as an event (Claude Code ends after three seconds without a plain
    /// one).
    async fn start(&self, req: &ApprovedRequest, streamed: bool) -> Result<Started, AdapterError> {
        // A model nobody chose could be one that is paid for with the learner's data.
        if self.kind == CliKind::OpenCode && self.dest.model.is_empty() {
            return Err(AdapterError::CliBadArgs);
        }
        if cli_version::matters(self.kind) && !cli_version::known_good(&self.dest.endpoint) {
            // Before the first question goes out: an old version would keep its tools.
            probe::is_recent(self.kind, &self.dest, self.parent_env.clone()).await?;
        }
        // One private root per call (0700, under XDG_RUNTIME_DIR when set):
        // `work/` is the empty working directory, `cfg/` the isolated home, and empty
        // `.env` and `.gemini/.env` files in the root end any upward search from the
        // working directory inside the private tree (Gemini CLI loads the first
        // `.gemini/.env` or `.env` it finds walking up), so a file planted in a shared
        // parent such as /tmp is never read.
        let base = self.private_base();
        let root = private_dir(base.as_deref(), RUN_PREFIX)?;
        let tmp = private_subdir(root.path(), "work")?;
        let cfg = private_subdir(root.path(), "cfg")?;
        private_subdir(root.path(), ".gemini")?;
        // A `.git` file marks the private root as the project root for a CLI that
        // walks up for one (Codex stops there even if it ignores the override).
        for stop in [".env", ".gemini/.env", ".git"] {
            std::fs::write(root.path().join(stop), "").map_err(|_| AdapterError::Spawn)?;
        }
        // Outside `work/`, which the program sees as its project.
        let system_file = root.path().join("system-prompt.txt");
        if self.kind == CliKind::Claude {
            write_private(&system_file, &req.payload().system).map_err(|_| AdapterError::Spawn)?;
        }
        // Dropped after the process tree and before the folder.
        let (forced, sign_in) = self.isolate(&cfg)?;
        let mut cmd = self.command()?;
        let mut args = self.args(req, &system_file);
        if streamed {
            args.extend(["--input-format".into(), "stream-json".into()]);
        }
        cmd.args(args)
            .env_clear()
            .envs(self.child_env(&tmp))
            .envs(self.extra_env.iter().map(|(k, v)| (k.as_str(), v.expose())))
            .envs(forced)
            .envs(cache::life(self.kind, req))
            .current_dir(&tmp)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut tree = Tree::spawn(cmd).await?;
        let (Some(stdin), Some(stdout), Some(stderr)) = tree.pipes() else {
            return Err(AdapterError::Spawn);
        };
        Ok(Started {
            tree,
            sign_in,
            root,
            stdin,
            stdout,
            stderr,
        })
    }

    /// Whether Gemini CLI has a sign-in file that an isolated home would carry.
    pub(super) fn gemini_signed_in(&self) -> bool {
        self.real_config_dir().is_some_and(|d| {
            ["oauth_creds.json", "gemini-credentials.json"]
                .iter()
                .any(|f| d.join(f).is_file())
        })
    }

    /// The auth type the learner chose in Gemini CLI (`security.auth.selectedType`),
    /// the one value carried over from their settings.
    fn selected_gemini_auth(&self) -> Option<String> {
        let path = self.real_config_dir()?.join("settings.json");
        let text = std::fs::read_to_string(path).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        v.pointer("/security/auth/selectedType")
            .and_then(Value::as_str)
            .filter(|s| s.len() <= 40 && s.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
            .map(str::to_string)
    }
}

/// Gemini CLI system settings (highest precedence) written for each request: no
/// built-in tool (`tools.core` as an empty allowlist), no MCP server, no context file.
pub fn gemini_settings(selected_auth: Option<&str>) -> String {
    let mut v = serde_json::json!({
        "tools": {"core": []},
        "mcp": {"allowed": [NO_SUCH_SERVER]},
        "context": {"fileName": NO_SUCH_CONTEXT_FILE},
    });
    if let Some(a) = selected_auth {
        v["security"] = serde_json::json!({"auth": {"selectedType": a}});
    }
    v.to_string()
}

/// A context file name that never exists, so Gemini CLI loads no GEMINI.md.
pub const NO_SUCH_CONTEXT_FILE: &str = "atlas-no-context-file.md";

/// Writes a new file only its owner can read (Unix; on Windows the folder is the user's).
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(text.as_bytes())
}

#[derive(Default)]
pub(super) struct Parsed {
    pub(super) usage: Usage,
    pub(super) stop: Option<StopReason>,
    session: Option<String>,
    pub(super) final_text: Option<String>,
    pub(super) result_seen: bool,
    /// The last classified error the CLI reported without ending (a retry, a notice).
    noted: Option<AdapterError>,
    /// Sign-in errors noted so far.
    auth_errors: u32,
    /// The Codex message being streamed: its item ID and the text already passed on.
    item: Option<(String, String)>,
    /// Claude Code block/message state for abandoned-block rollback.
    claude: claude::ClaudeTrack,
}

/// Whether the reply is complete at this event, so nobody has to wait for the program to
/// exit. Only a good end counts, and only with a text: everything else may still be explained
/// by the exit status and stderr. A late non-zero exit does not take a complete reply back.
/// On Windows the sign-in file may be a copy that goes back only after the exit: the next
/// request must not start before that.
fn complete(kind: CliKind, p: &Parsed, out: &Collector<'_>) -> bool {
    cfg!(unix)
        && matches!(kind, CliKind::Claude | CliKind::Codex)
        && matches!(p.stop, Some(StopReason::End | StopReason::MaxTokens))
        && (p.final_text.is_some() || !out.text().is_empty())
}

/// Reads the reply to its end: `true` when it was complete before the output ended.
async fn read_stdout(
    stdout: &mut ChildStdout,
    (kind, free, cap): (CliKind, bool, usize),
    out: &mut Collector<'_>,
) -> Result<(Parsed, bool), AdapterError> {
    let mut split = LineSplitter::new();
    let mut parsed = Parsed::default();
    let mut total = 0usize;
    let mut chunk = vec![0u8; 8192];
    loop {
        let k = stdout
            .read(&mut chunk)
            .await
            .map_err(|_| AdapterError::Network)?;
        if k == 0 {
            break;
        }
        total = total.saturating_add(k);
        if total > cap {
            return Err(AdapterError::TooLarge);
        }
        // Every line that has already come is checked, also one after the end of the reply.
        for line in split.push(&chunk[..k])? {
            take_line(kind, free, &line, &mut parsed, out)?;
        }
        if complete(kind, &parsed, out) {
            return Ok((parsed, true));
        }
    }
    if let Some(rest) = split.finish()? {
        take_line(kind, free, &rest, &mut parsed, out)?;
    }
    Ok((parsed, false))
}

pub(super) fn n(v: &Value, ptr: &str) -> Option<u64> {
    v.pointer(ptr).and_then(Value::as_u64)
}

pub(super) fn same_session(p: &mut Parsed, id: Option<&str>) -> Result<(), AdapterError> {
    if let Some(id) = id {
        match &p.session {
            Some(s) if s != id => return Err(AdapterError::MismatchedId),
            None => p.session = Some(id.to_string()),
            _ => {}
        }
    }
    Ok(())
}

const LOGIN: &[&str] = &[
    "not logged in",
    "not signed in",
    "/login",
    "please log in",
    "log in to",
    "log in again",
    "please sign in",
    "sign in to",
    "sign in again",
    "codex login",
    "login required",
    "authenticat",
    "auth login",
    "auth method",
    "api key",
    "api_key",
    "unauthorized",
    "oauth",
    "invalid_grant",
    // Not the bare word: Gemini CLI prints "Loaded cached credentials." when all is well.
    "no credentials",
    "invalid credentials",
    "missing credentials",
    "token has expired",
    "token expired",
];

const LIMIT: &[&str] = &[
    "rate limit",
    "rate-limit",
    "rate_limit",
    "too many requests",
    "quota",
    "usage limit",
    "usage_limit",
    "session limit",
    "weekly limit",
    "hit your limit",
    "limit reached",
    "resource_exhausted",
    "resource exhausted",
    "credit balance",
];

/// What the programs say about a model that is gone or was never there, recorded 2026-12-26 from
/// Claude Code 2.1.354, Codex 0.177.4 and OpenCode 2.5.1. Whole phrases: the name of the model
/// stands beside them.
const NO_MODEL: &[&str] = &[
    "issue with the selected model",
    "model is not supported when using codex",
    "model unavailable:",
];

const BAD_ARGS: &[&str] = &[
    "unknown option",
    "unknown argument",
    "unknown flag",
    "unknown shorthand flag",
    "unexpected argument",
    "unrecognized option",
    "unrecognized argument",
    "unrecognized flag",
    "unrecognized subcommand",
    "flag provided but not defined",
    "invalid option",
    "invalid values:",
    "invalid value '",
    // Codex, for a `-c` key it does not know.
    "unknown configuration field",
];

const OFFLINE: &[&str] = &[
    "enotfound",
    "econnrefused",
    "enetunreach",
    "eai_again",
    "getaddrinfo",
    "could not resolve",
    "dns error",
    "failed to lookup address",
    "network is unreachable",
    "connection refused",
    "error sending request",
    "fetch failed",
];

/// Whether `s` names the HTTP status `code` (as a whole number, next to a word that says
/// it is a status).
fn mentions_status(s: &str, code: &str) -> bool {
    ["status", "code", "http", "error"]
        .iter()
        .any(|w| s.contains(w))
        && s.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == code)
}

/// The class of an error text a CLI reported. The text itself goes no further.
pub(super) fn classify_message(text: &str) -> Option<AdapterError> {
    let s = text.to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| s.contains(w));
    if any(NO_MODEL) {
        return Some(AdapterError::CliModelUnavailable);
    }
    // Then limits: such texts often also mention the account or the API key.
    if any(LIMIT) || mentions_status(&s, "429") {
        Some(AdapterError::CliRateLimited)
    } else if any(LOGIN) || mentions_status(&s, "401") {
        Some(AdapterError::NotSignedIn)
    } else if any(OFFLINE) {
        Some(AdapterError::Network)
    } else {
        None
    }
}

/// The class of a failed run from its bounded stderr. A refused command line comes first:
/// the usage text after it may mention anything.
pub(super) fn classify_stderr(text: &str) -> Option<AdapterError> {
    let s = text.to_lowercase();
    if BAD_ARGS.iter().any(|w| s.contains(w)) {
        return Some(AdapterError::CliBadArgs);
    }
    classify_message(text)
}

/// Notes an error Codex reports while it goes on (it retries a lost connection up to ten
/// times). A second sign-in error ends the run: no retry helps there.
fn note_error(p: &mut Parsed, text: &str) -> Result<(), AdapterError> {
    if let Some(e) = classify_message(text) {
        if e == AdapterError::NotSignedIn {
            p.auth_errors += 1;
            if p.auth_errors >= 2 {
                return Err(e);
            }
        }
        p.noted = Some(e);
    }
    Ok(())
}

/// The text of a Codex `agent_message`. Free chat shows it as it grows and separates
/// messages with a blank line; a structured reply is taken whole, once completed.
fn codex_message(
    v: &Value,
    completed: bool,
    free: bool,
    p: &mut Parsed,
    out: &mut Collector<'_>,
) -> Result<(), AdapterError> {
    let malformed = AdapterError::Malformed {
        what: "agent_message",
    };
    let Some(text) = v.pointer("/item/text").and_then(Value::as_str) else {
        return if completed { Err(malformed) } else { Ok(()) };
    };
    if !free {
        return if completed { out.push(text) } else { Ok(()) };
    }
    let id = v.pointer("/item/id").and_then(Value::as_str).unwrap_or("");
    if p.item.as_ref().is_none_or(|(i, _)| i != id) {
        if text.is_empty() {
            return Ok(());
        }
        if !out.text().is_empty() {
            out.push("\n\n")?;
        }
        p.item = Some((id.to_string(), String::new()));
    }
    if let Some((_, sent)) = &mut p.item {
        match text.strip_prefix(sent.as_str()) {
            Some(rest) => {
                out.push(rest)?;
                *sent = text.to_string();
            }
            // Text already shown cannot be taken back.
            None if completed => return Err(malformed),
            None => {}
        }
    }
    if completed {
        p.item = None;
    }
    Ok(())
}

/// A line of a custom CLI without terminal escape sequences and control characters.
fn plain_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            match chars.next() {
                // CSI: parameters up to a final byte.
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                // OSC (a title or a link): up to BEL or ESC \.
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            chars.next_if_eq(&'\\');
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if c == '\t' || !c.is_control() {
            out.push(c);
        }
    }
    out
}

/// One line of output: a JSON event, or text for a custom CLI.
fn take_line(
    kind: CliKind,
    free: bool,
    line: &str,
    p: &mut Parsed,
    out: &mut Collector<'_>,
) -> Result<(), AdapterError> {
    if kind == CliKind::Custom {
        let text = plain_line(line);
        // Blank lines before the reply are dropped.
        if text.trim().is_empty() && out.text().is_empty() {
            return Ok(());
        }
        p.result_seen = true;
        return out.push(&format!("{text}\n"));
    }
    // An event is an object. A notice printed among the events (an update, a warning) is none;
    // a reply without any event is `no_result`.
    if !line.trim_start().starts_with('{') {
        return Ok(());
    }
    let v: Value =
        serde_json::from_str(line).map_err(|_| AdapterError::Malformed { what: "not_json" })?;
    if kind == CliKind::OpenCode {
        same_session(p, v.get("sessionID").and_then(Value::as_str))?;
        return opencode::parse(&v, p, out);
    }
    parse_line(kind, free, &v, p, out)
}

fn parse_line(
    kind: CliKind,
    free: bool,
    v: &Value,
    p: &mut Parsed,
    out: &mut Collector<'_>,
) -> Result<(), AdapterError> {
    match kind {
        CliKind::Claude => claude::parse(v, p, out),
        CliKind::Gemini => parse_gemini(v, p, out),
        CliKind::Codex => parse_codex(free, v, p, out),
        // Plain text, handled by `take_line`.
        CliKind::OpenCode | CliKind::Custom => Ok(()),
    }
}

fn parse_gemini(v: &Value, p: &mut Parsed, out: &mut Collector<'_>) -> Result<(), AdapterError> {
    same_session(p, v.get("session_id").and_then(Value::as_str))?;
    match v.get("type").and_then(Value::as_str).unwrap_or("") {
        "init" => {
            started(v, out);
            // Gemini reports nothing while it thinks: its start is the only sign of life.
            out.alive();
        }
        "tool_use" | "tool_result" => return Err(AdapterError::ToolUse),
        "message" => {
            if v.get("role").and_then(Value::as_str) == Some("assistant") {
                let t =
                    v.get("content")
                        .and_then(Value::as_str)
                        .ok_or(AdapterError::Malformed {
                            what: "message_content",
                        })?;
                out.push(t)?;
            }
        }
        "error" => {
            if v.get("severity").and_then(Value::as_str) == Some("error") {
                let msg = v.get("message").and_then(Value::as_str).unwrap_or("");
                return Err(classify_message(msg).unwrap_or(AdapterError::ProviderError));
            }
        }
        "result" => {
            p.result_seen = true;
            if v.get("status").and_then(Value::as_str) != Some("success") {
                let msg = v
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                return Err(classify_message(msg).unwrap_or(AdapterError::ProviderError));
            }
            let cached = n(v, "/stats/cached");
            p.usage.input_tokens = n(v, "/stats/input").or(n(v, "/stats/input_tokens"));
            p.usage.cache_read_tokens = cached;
            p.usage.output_tokens = n(v, "/stats/output_tokens");
            out.report_usage(&p.usage);
            p.stop = Some(StopReason::End);
        }
        _ => {}
    }
    Ok(())
}

fn parse_codex(
    free: bool,
    v: &Value,
    p: &mut Parsed,
    out: &mut Collector<'_>,
) -> Result<(), AdapterError> {
    same_session(p, v.get("thread_id").and_then(Value::as_str))?;
    let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "thread.started" => {}
        "turn.started" => out.alive(),
        "item.started" | "item.updated" | "item.completed" => {
            // Only reasoning, the reply, the model's own to-do list and notices are
            // expected; a command, file change, MCP call, web search or anything new
            // fails closed.
            out.alive();
            match v.pointer("/item/type").and_then(Value::as_str) {
                Some("reasoning" | "todo_list") => {}
                Some("agent_message") => {
                    codex_message(v, ty == "item.completed", free, p, out)?;
                }
                Some("error") => {
                    let msg = v.pointer("/item/message").and_then(Value::as_str);
                    note_error(p, msg.unwrap_or(""))?;
                }
                _ => return Err(AdapterError::ToolUse),
            }
        }
        "turn.completed" => {
            p.result_seen = true;
            let cached = n(v, "/usage/cached_input_tokens");
            p.usage.input_tokens =
                n(v, "/usage/input_tokens").map(|i| i.saturating_sub(cached.unwrap_or(0)));
            p.usage.cache_read_tokens = cached;
            p.usage.output_tokens = n(v, "/usage/output_tokens");
            out.report_usage(&p.usage);
            p.stop = Some(StopReason::End);
        }
        // "Reconnecting... 2/5 (…)": Codex goes on; `turn.failed` or the exit status
        // says when it gave up.
        "error" => {
            out.alive();
            note_error(p, v.get("message").and_then(Value::as_str).unwrap_or(""))?;
        }
        "turn.failed" => {
            let msg = v
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or("");
            return Err(classify_message(msg)
                .or(p.noted.take())
                .unwrap_or(AdapterError::ProviderError));
        }
        _ => {}
    }
    Ok(())
}

impl Adapter for CliAdapter {
    fn destination(&self) -> &Destination {
        &self.dest
    }

    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            let waiting = self
                .spare
                .as_ref()
                .and_then(|(_, s)| s.take(&self.start_key(req)));
            let mut input = self.stdin_text(req);
            let run = match waiting {
                Some(run) => {
                    input = spare::message(&input);
                    run
                }
                None => self.start(req, false).await?,
            };
            // Bindings drop in reverse: the pipes, the tree, the sign-in, the folder.
            let Started {
                root,
                sign_in,
                tree: mut child,
                mut stdin,
                mut stdout,
                mut stderr,
            } = run;

            let write = async move {
                // A CLI that exits before reading stdin is reported by its exit status.
                let _ = stdin.write_all(input.as_bytes()).await;
                let _ = stdin.shutdown().await;
            };
            let mut errbuf = Vec::new();
            let how = (self.kind, req.kind().is_free_text(), stdout_cap(&self.dest));
            let parsed = {
                let rest = async {
                    tokio::join!(write, read_stderr(&mut stderr, &mut errbuf));
                };
                let reply = read_stdout(&mut stdout, how, out);
                tokio::pin!(rest, reply);
                let (mut rest_done, mut exited) = (false, false);
                let r = loop {
                    tokio::select! {
                        r = &mut reply => break r,
                        () = &mut rest, if !rest_done => rest_done = true,
                        // The program has ended. What it left behind ends with it, so a helper
                        // that holds a pipe cannot keep a whole reply waiting.
                        _ = child.wait(), if !exited => exited = true,
                    }
                };
                // A protocol error ends the request now: kill the tree so stderr closes
                // instead of waiting for the CLI to finish on its own.
                if r.is_err() {
                    child.kill();
                }
                while !matches!(r, Ok((_, true))) && !rest_done {
                    tokio::select! {
                        () = &mut rest => rest_done = true,
                        _ = child.wait(), if !exited => exited = true,
                    }
                }
                r
            };
            let parsed = match parsed {
                Ok((p, true)) => {
                    if let Some(t) = &p.final_text {
                        out.set_final(t)?;
                    }
                    Tail::new(child, sign_in, root).leave(stdout, stderr);
                    return Ok((p.usage, p.stop.unwrap_or(StopReason::End)));
                }
                other => other.map(|(p, _)| p),
            };
            let status = child.wait().await?;
            let stderr_text = String::from_utf8_lossy(&errbuf);
            let parsed = match parsed {
                Ok(p) => p,
                Err(e) => {
                    // An unclassified error, or output that is no event stream at all, may be
                    // explained on stderr; any other error already says what happened.
                    let vague = matches!(
                        e,
                        AdapterError::ProviderError | AdapterError::Malformed { what: "not_json" }
                    );
                    return Err(match classify_stderr(&stderr_text) {
                        Some(better) if vague && !status.success() => better,
                        _ => e,
                    });
                }
            };
            if !status.success() {
                let code = status.code().unwrap_or(-1);
                // Gemini CLI's own exit status for a missing sign-in (0.42.0).
                if self.kind == CliKind::Gemini && code == 41 {
                    return Err(AdapterError::NotSignedIn);
                }
                return Err(parsed
                    .noted
                    .or_else(|| classify_stderr(&stderr_text))
                    .unwrap_or(AdapterError::Exit { code }));
            }
            if !parsed.result_seen {
                return Err(AdapterError::Malformed { what: "no_result" });
            }
            if let Some(t) = &parsed.final_text {
                out.set_final(t)?;
            }
            Ok((parsed.usage, parsed.stop.unwrap_or(StopReason::End)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    use super::super::host_env::find_in_path;
    use crate::consent::Limits;

    fn env() -> Vec<(String, String)> {
        vec![
            (
                "PATH".into(),
                "/nonexistent:relative/dir:/usr/bin:/bin".into(),
            ),
            ("HOME".into(), "/home/learner".into()),
            ("ANTHROPIC_API_KEY".into(), "sk-ant-parent".into()),
            ("CODEX_HOME".into(), "/home/learner/.codex".into()),
            ("CLAUDE_CONFIG_DIR".into(), "/home/learner/.claude".into()),
        ]
    }

    /// Any file with a full path serves as the program; nothing here starts it.
    fn program() -> String {
        std::env::current_exe().unwrap().display().to_string()
    }

    fn adapter(kind: CliKind) -> CliAdapter {
        let d = Destination {
            provider: kind.provider(),
            endpoint: program(),
            model: "m1".into(),
            args: Vec::new(),
            effort: None,
        };
        CliAdapter::with_env(kind, d, env()).unwrap()
    }

    fn request(kind: CliKind) -> ApprovedRequest {
        use crate::consent::{Approval, approve, prepare};
        use crate::context::SkillContext;
        let d = Destination {
            provider: kind.provider(),
            endpoint: program(),
            model: "m1".into(),
            args: Vec::new(),
            effort: None,
        };
        let r = crate::registry::Registry::builtin();
        let ctx = SkillContext::default();
        let p = prepare(
            &r,
            "u1",
            crate::registry::SkillId::Hint,
            crate::policy::Activity::Browsing,
            &ctx,
            d,
            Limits::ORDINARY,
            None,
        )
        .unwrap();
        let a = Approval {
            digest: p.digest().to_string(),
        };
        approve(p, &a).unwrap()
    }

    #[test]
    fn only_old_private_folders_are_swept() {
        let base = tempfile::tempdir().unwrap();
        for name in ["atlas-cli-a", "atlas-probe-b", "atlas-other", "keep"] {
            std::fs::create_dir(base.path().join(name)).unwrap();
            std::fs::write(base.path().join(name).join("auth.json"), "x").unwrap();
        }
        std::fs::write(base.path().join("atlas-cli-file"), "x").unwrap();
        let left = || std::fs::read_dir(base.path()).unwrap().count();
        sweep(base.path(), STALE_RUN);
        assert_eq!(left(), 5);
        sweep(base.path(), std::time::Duration::ZERO);
        assert_eq!(left(), 3);
        assert!(base.path().join("atlas-other/auth.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn path_lookup_skips_relative_entries() {
        let found = find_in_path("sh", &env()).unwrap();
        assert!(found.is_absolute());
        assert!(find_in_path("atlas-no-such-program", &env()).is_none());
        assert!(find_in_path("sh", &[]).is_none());
    }

    #[test]
    fn child_env_is_an_allowlist() {
        let a = adapter(CliKind::Claude);
        let e = a.child_env(Path::new("/tmp/x"));
        let keys: Vec<&str> = e.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains(&"HOME") && keys.contains(&"PATH"));
        assert!(keys.contains(&"CLAUDE_CONFIG_DIR"));
        assert!(!keys.contains(&"ANTHROPIC_API_KEY"));
        // Another tool's config directory is not passed.
        assert!(!keys.contains(&"CODEX_HOME"));
        assert!(e.contains(&("TMPDIR".into(), "/tmp/x".into())));
        let c = adapter(CliKind::Codex).child_env(Path::new("/t"));
        // Codex gets an isolated CODEX_HOME from `isolate`, never the parent one.
        assert!(!c.iter().any(|(k, _)| k == "CODEX_HOME"));
    }

    #[test]
    fn windows_child_env_ignores_case_and_gets_a_private_temp() {
        let parent: Vec<(String, String)> = [
            ("Path", r"C:\tools"),
            ("systemroot", r"C:\Windows"),
            ("UserProfile", r"C:\Users\l"),
            ("Temp", r"C:\shared"),
            ("tmp", r"C:\shared"),
            ("anthropic_api_key", "sk-ant-parent"),
            ("GH_TOKEN", "t"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .to_vec();
        let tmp = Path::new("private");
        let e = filtered_env(Os::Windows, &parent, &[], r"C:\npm\claude.cmd", tmp);
        let get = |k: &str| env_get(Os::Windows, &e, k);
        assert_eq!(get("PATH"), Some(r"C:\npm;C:\tools"));
        assert_eq!(get("SystemRoot"), Some(r"C:\Windows"));
        assert!(get("USERPROFILE").is_some());
        for k in ["TEMP", "TMP"] {
            assert_eq!(get(k), Some("private"), "{k}");
        }
        assert_eq!(
            e.iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case("tmp"))
                .count(),
            1
        );
        assert!(get("ANTHROPIC_API_KEY").is_none() && get("GH_TOKEN").is_none());
        // Unix names are exact.
        let e = filtered_env(Os::Unix, &parent, &[], "/bin/sh", tmp);
        assert!(env_get(Os::Unix, &e, "Path").is_none());
    }

    #[test]
    fn prompt_goes_to_stdin_not_argv() {
        for kind in [CliKind::Claude, CliKind::Gemini, CliKind::Codex] {
            let a = adapter(kind);
            let r = request(kind);
            let args = a.args(&r, Path::new("/s"));
            assert!(!args.iter().any(|x| x.contains(&r.payload().system)));
            assert!(!args.iter().any(|x| x == &r.payload().user), "{kind:?}");
            assert!(a.stdin_text(&r).ends_with(&r.payload().user));
        }
        let r = request(CliKind::Claude);
        assert_eq!(adapter(CliKind::Claude).stdin_text(&r), r.payload().user);
    }

    #[test]
    fn model_flag_per_cli() {
        let r = request(CliKind::Codex);
        let a = adapter(CliKind::Codex).args(&r, Path::new("/s"));
        assert_eq!(&a[a.len() - 3..], ["-m", "m1", "-"]);
        let r = request(CliKind::Gemini);
        let a = adapter(CliKind::Gemini).args(&r, Path::new("/s"));
        assert!(a.windows(2).any(|w| w == ["--model", "m1"]));
    }

    #[test]
    fn error_texts_are_classified() {
        // Real texts of the installed programs, and the traps next to them.
        for (text, want) in [
            (
                "Error: Not logged in. Please run /login",
                Some(AdapterError::NotSignedIn),
            ),
            (
                "Please run `codex login` to authenticate",
                Some(AdapterError::NotSignedIn),
            ),
            (
                "Please set an Auth method in your settings.json",
                Some(AdapterError::NotSignedIn),
            ),
            (
                "unexpected status 401 Unauthorized: Missing bearer or basic authentication",
                Some(AdapterError::NotSignedIn),
            ),
            (
                "You've hit your usage limit.",
                Some(AdapterError::CliRateLimited),
            ),
            (
                "exceeded your current quota, check your API key",
                Some(AdapterError::CliRateLimited),
            ),
            ("last status: 429", Some(AdapterError::CliRateLimited)),
            (
                "getaddrinfo ENOTFOUND api.example",
                Some(AdapterError::Network),
            ),
            (
                "There's an issue with the selected model (claude-opus-9-9). It may not exist or you may not have access to it.",
                Some(AdapterError::CliModelUnavailable),
            ),
            (
                "The 'gpt-9-none' model is not supported when using Codex with a ChatGPT account.",
                Some(AdapterError::CliModelUnavailable),
            ),
            // The name of a model decides nothing.
            (
                "Model unavailable: opencode-go/rate-limit-401 status 0",
                Some(AdapterError::CliModelUnavailable),
            ),
            (
                "Model metadata for `gpt-9-none` not found. Defaulting to fallback metadata; this can degrade performance and cause issues.",
                None,
            ),
            ("Loaded cached credentials.", None),
            ("error in request a4290f", None),
            ("panic", None),
        ] {
            assert_eq!(classify_message(text), want, "{text}");
        }
        for text in [
            "error: unknown option '--safe-mode'",
            "error: unexpected argument '--bogus' found",
            "Unknown argument: bogus\n  -m  Model\n  authenticate",
            "unknown configuration field \"tools.view_image\"",
        ] {
            assert_eq!(
                classify_stderr(text),
                Some(AdapterError::CliBadArgs),
                "{text}"
            );
        }
    }

    #[test]
    fn custom_lines_lose_escapes_only() {
        assert_eq!(plain_line("\u{1b}[1;32mгалка ✓\u{1b}[0m\tx"), "галка ✓\tx");
        assert_eq!(
            plain_line("\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{7}"),
            "link"
        );
        assert_eq!(plain_line("a\rb"), "ab");
    }

    #[test]
    fn gemini_settings_turn_everything_off() {
        let v: Value = serde_json::from_str(&gemini_settings(Some("oauth-personal"))).unwrap();
        assert_eq!(v["context"]["fileName"], NO_SUCH_CONTEXT_FILE);
        assert_eq!(v["security"]["auth"]["selectedType"], "oauth-personal");
        let plain: Value = serde_json::from_str(&gemini_settings(None)).unwrap();
        assert!(plain.get("security").is_none());
        assert_eq!(v["tools"]["core"], serde_json::json!([]));
        assert_eq!(v["mcp"]["allowed"], serde_json::json!([NO_SUCH_SERVER]));
    }
}
