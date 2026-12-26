//! CLI adapters against fake binaries (bash scripts written per test): argument passing
//! without a shell, a clean empty working directory, no inherited secrets, refusal,
//! sign-in failures, malformed and oversized output, split UTF-8, mismatched session IDs,
//! timeouts and cancellation with the whole process group killed, late output dropped.

// The fake programs are bash scripts; Windows has its own rules, tested in the adapters.
#![cfg(unix)]

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use atlas_core::model::Mode;
use atlas_tutor::adapters::{
    AdapterError, Cancel, ChatOutcome, ChatRun, CliAdapter, CliKind, Outcome, Spare, chat_run,
    close_exiting, find_in_path,
};
use atlas_tutor::chat::{ChatMode, prepare_free_chat};
use atlas_tutor::consent::{
    Approval, ApprovedRequest, Destination, DestinationError, Limits, Payload, ProviderKind,
    approve, prepare,
};
use atlas_tutor::meter::{Cost, UnknownCost};
use atlas_tutor::policy::Activity;
use atlas_tutor::registry::{InstructionOverride, Registry, SkillId};
use atlas_tutor::secret::Secret;
use common::*;
use serde_json::json;

fn parent_env() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| k == "PATH" || k == "HOME" || k == "LANG")
        .collect();
    for k in [
        "ANTHROPIC_API_KEY",
        "OPENAI_API_KEY",
        "GEMINI_API_KEY",
        "GH_TOKEN",
        "AWS_SECRET_ACCESS_KEY",
    ] {
        v.push((k.into(), CANARY_ENV.into()));
    }
    v.push((
        "CLAUDE_CONFIG_DIR".into(),
        "/nonexistent/claude-config".into(),
    ));
    v
}

struct Fake {
    _dir: tempfile::TempDir,
    bin: PathBuf,
    rec: PathBuf,
}

impl Fake {
    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.rec.join(name)).unwrap_or_default()
    }
}

/// What codex-cli 0.177.4 does with a `-c tools.…` key it does not know: the whole call is
/// refused before anything is sent. Unknown `features.…` keys are ignored.
const CODEX_KEYS: &str = r#"for a in "$@"; do case "$a" in
  tools.web_search=*) ;;
  tools.*) echo "Error: unknown configuration field \"${a%%=*}\"" >&2; exit 1 ;;
esac; done"#;

/// A fake CLI that records its stdin, arguments, environment and working directory,
/// runs `pre` (a `codex` first checks its keys as the real one does), then prints `parts` (raw bytes) with `between` run between them.
fn fake(name: &str, pre: &str, parts: &[Vec<u8>], between: &str) -> Fake {
    use std::os::unix::fs::PermissionsExt;
    let keys = if name == "codex" { CODEX_KEYS } else { "" };
    let dir = tempfile::tempdir().unwrap();
    let rec = dir.path().join("rec");
    std::fs::create_dir(&rec).unwrap();
    let bash = find_in_path("bash", &parent_env()).expect("bash in PATH");
    let version = match name {
        "codex" => "if [ \"$1\" = --version ]; then echo codex-cli 0.177.4; exit 0; fi",
        "opencode" => "if [ \"$1\" = --version ]; then echo opencode v2.5.1; exit 0; fi",
        _ => "",
    };
    let mut script = format!(
        "#!{}\n{version}\nREC='{}'\nD='{}'\necho $$ >> \"$REC/starts\"\ncat > \"$REC/stdin\"\nprintf '%s\\n' \"$@\" > \"$REC/args\"\nprev=\nfor a in \"$@\"; do if [ \"$prev\" = --system-prompt-file ]; then cat \"$a\" > \"$REC/system\"; echo \"$a\" > \"$REC/system_path\"; ls -l \"$a\" | cut -c1-10 > \"$REC/system_mode\"; fi; prev=\"$a\"; done\nenv > \"$REC/env\"\npwd > \"$REC/pwd\"\nls -A | wc -l > \"$REC/count\"\n{keys}\n{pre}\n",
        bash.display(),
        rec.display(),
        dir.path().display()
    );
    for (i, p) in parts.iter().enumerate() {
        std::fs::write(dir.path().join(format!("p{i}")), p).unwrap();
        if i > 0 {
            script.push_str(between);
            script.push('\n');
        }
        script.push_str(&format!("cat \"$D/p{i}\"\n"));
    }
    let bin = dir.path().join(name);
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    Fake {
        _dir: dir,
        bin,
        rec,
    }
}

fn lines(v: &[serde_json::Value]) -> Vec<u8> {
    v.iter()
        .map(|l| format!("{l}\n"))
        .collect::<String>()
        .into_bytes()
}

fn claude_events(session: &str, text: &str, stop: &str) -> Vec<serde_json::Value> {
    let mut v = vec![json!({"type":"system","subtype":"init","session_id":session})];
    for piece in text.chars().collect::<Vec<_>>().chunks(13) {
        let t: String = piece.iter().collect();
        v.push(json!({"type":"stream_event","session_id":session,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}));
    }
    v.push(json!({"type":"assistant","session_id":session,"message":{"content":[{"type":"text","text":text}]}}));
    v.push(json!({"type":"result","subtype":"success","is_error":false,"result":text,"stop_reason":stop,"session_id":session,
        "usage":{"input_tokens":12,"output_tokens":34,"cache_read_input_tokens":5000,"cache_creation_input_tokens":0},"total_cost_usd":0.002}));
    v
}

fn adapter(kind: CliKind, f: &Fake) -> CliAdapter {
    CliAdapter::with_env(
        kind,
        dest(kind.provider(), &f.bin.display().to_string(), "test-model"),
        parent_env(),
    )
    .unwrap()
}

fn req(kind: CliKind, f: &Fake, limits: Limits) -> ApprovedRequest {
    approved(
        dest(kind.provider(), &f.bin.display().to_string(), "test-model"),
        limits,
        "req-cli",
    )
}

fn failed(o: &Outcome) -> &AdapterError {
    match o {
        Outcome::Failed { error } => error,
        other => panic!("expected failure, got {other:?}"),
    }
}

/// A killed process is `Z` until its parent takes the exit code and, for a moment after, `X`.
/// `kill -0` would call both alive.
fn gone(pid: u32) -> bool {
    let state = if cfg!(target_os = "linux") {
        std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .ok()
            .and_then(|s| Some(s.rsplit(')').next()?.trim().to_owned()))
    } else {
        // No /proc on macOS: a missing file would pass for a dead process.
        let r = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        Some(String::from_utf8_lossy(&r.stdout).trim().to_owned())
    };
    state.is_none_or(|s| s.is_empty() || s.starts_with(['Z', 'X']))
}

/// Waits until `done` holds, at most 3 s.
async fn soon(done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !done() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    done()
}

/// The private folder goes when the program has ended, a moment after a complete reply.
async fn vanished(path: &str) -> bool {
    assert!(Path::new(path).is_absolute(), "{path}");
    soon(|| !Path::new(path).exists()).await
}

#[tokio::test]
async fn claude_valid_stream_clean_env_and_empty_dir() {
    let f = fake(
        "claude",
        "",
        &[lines(&claude_events("s1", HINT_REPLY, "end_turn"))],
        "",
    );
    let a = adapter(CliKind::Claude, &f);
    let r0 = req(CliKind::Claude, &f, Limits::ORDINARY);
    let (r, ev) = run_collect(&a, &r0, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert!(ev.len() > 3, "streamed in pieces");
    assert_eq!(r.record.usage.input_tokens, Some(12));
    assert_eq!(r.record.usage.cache_read_tokens, Some(5000));
    assert_eq!(
        r.record.cost,
        Cost::Unknown {
            reason: UnknownCost::CliSubscription
        }
    );
    // Prompt via stdin, system text in a private file, tools off, no session kept.
    assert_eq!(f.read("stdin"), r0.payload().user);
    let args = f.read("args");
    assert!(args.starts_with("-p\n--output-format\nstream-json\n"));
    assert!(args.contains("--tools\n\n"));
    assert!(args.contains("--no-session-persistence"));
    assert_eq!(f.read("system"), r0.payload().system);
    assert!(!args.contains(&r0.payload().system));
    assert!(f.read("system_mode").starts_with("-rw-------"));
    let system_path = f.read("system_path").trim().to_string();
    assert!(!system_path.starts_with(f.read("pwd").trim()), "in work/");
    assert!(vanished(&system_path).await, "removed");
    assert!(
        !args.contains(&r0.payload().user),
        "the context is not on the command line"
    );
    // Environment: allowlist only.
    let env = f.read("env");
    assert!(!env.contains(CANARY_ENV), "a parent secret reached the CLI");
    assert!(!env.contains("ANTHROPIC_API_KEY"));
    assert!(env.contains("CLAUDE_CONFIG_DIR=/nonexistent/claude-config"));
    assert!(env.lines().any(|l| l.starts_with("PATH=")));
    // Working directory: a fresh empty temp dir, removed afterwards.
    let pwd = f.read("pwd").trim().to_string();
    assert!(pwd.contains("atlas-cli-"), "{pwd}");
    assert_eq!(f.read("count").trim(), "0");
    // `pwd` resolves the links of the temp folder (macOS: /var is /private/var).
    let tmpdir = env.lines().find_map(|l| l.strip_prefix("TMPDIR=")).unwrap();
    assert!(pwd.ends_with(tmpdir), "{tmpdir}");
    assert!(vanished(&pwd).await, "temp dir removed");
}

#[tokio::test]
async fn arguments_pass_without_a_shell() {
    let f = fake(
        "claude",
        "",
        &[lines(&claude_events("s1", HINT_REPLY, "end_turn"))],
        "",
    );
    let pwned = f.rec.join("pwned");
    let text = format!(
        "Give one hint. $(touch {p}) `touch {p}` ; touch {p} && echo 'q' \"dq\" | cat",
        p = pwned.display()
    );
    let ov = InstructionOverride {
        skill: SkillId::Hint,
        text: text.clone(),
    };
    let d = dest(
        ProviderKind::ClaudeCli,
        &f.bin.display().to_string(),
        "test-model",
    );
    let p = prepare(
        &Registry::builtin(),
        "req-sh",
        SkillId::Hint,
        Activity::Task(Mode::Guided),
        &hint_ctx(),
        d,
        Limits::ORDINARY,
        Some(&ov),
    )
    .unwrap();
    let approval = Approval {
        digest: p.digest().to_string(),
    };
    let r0 = approve(p, &approval).unwrap();
    let (r, _) = run_collect(&adapter(CliKind::Claude, &f), &r0, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert!(
        f.read("system").contains(&text),
        "system text arrives verbatim"
    );
    assert!(!pwned.exists(), "no shell interpreted the argument");
}

#[tokio::test]
async fn gemini_valid_stream() {
    let mut ev = vec![json!({"type":"init","session_id":"g1","model":"gemini-x"})];
    for piece in HINT_REPLY.chars().collect::<Vec<_>>().chunks(10) {
        ev.push(json!({"type":"message","role":"assistant","content":piece.iter().collect::<String>(),"delta":true}));
    }
    ev.push(json!({"type":"result","status":"success","stats":{"input_tokens":90,"output_tokens":20,"cached":0}}));
    let f = fake("gemini", "", &[lines(&ev)], "");
    let r0 = req(CliKind::Gemini, &f, Limits::ORDINARY);
    let (r, _) = run_collect(&adapter(CliKind::Gemini, &f), &r0, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert_eq!(
        (r.record.usage.input_tokens, r.record.usage.output_tokens),
        (Some(90), Some(20))
    );
    let args = f.read("args");
    assert!(args.contains("--approval-mode\ndefault\n"));
    assert!(args.contains("--model\ntest-model"));
    let stdin = f.read("stdin");
    assert!(stdin.starts_with(&r0.payload().system) && stdin.ends_with(&r0.payload().user));
}

#[tokio::test]
async fn codex_valid_stream() {
    let ev = vec![
        json!({"type":"thread.started","thread_id":"t1"}),
        json!({"type":"turn.started"}),
        json!({"type":"item.completed","item":{"id":"i0","type":"reasoning","text":"thinking"}}),
        json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":HINT_REPLY}}),
        json!({"type":"turn.completed","usage":{"input_tokens":300,"cached_input_tokens":100,"output_tokens":25}}),
    ];
    let f = fake("codex", "", &[lines(&ev)], "");
    let r0 = req(CliKind::Codex, &f, Limits::ORDINARY);
    let (r, _) = run_collect(&adapter(CliKind::Codex, &f), &r0, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert_eq!(r.record.usage.input_tokens, Some(200));
    assert_eq!(r.record.usage.cache_read_tokens, Some(100));
    let args = f.read("args");
    assert!(args.starts_with("exec\n--json\n--sandbox\nread-only\n"));
    assert!(args.trim_end().ends_with("-m\ntest-model\n-"));
}

#[tokio::test]
async fn claude_refusal() {
    let f = fake(
        "claude",
        "",
        &[lines(&claude_events(
            "s1",
            "I can't help with that.",
            "refusal",
        ))],
        "",
    );
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(r.outcome, Outcome::Refused);
}

#[tokio::test]
async fn not_signed_in_is_classified_and_stderr_never_echoed() {
    let pre = format!("echo 'Not logged in. Please run /login {CANARY_STDERR}' >&2\nexit 1");
    let f = fake("claude", &pre, &[], "");
    let (r, ev) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::NotSignedIn);
    assert_clean(&r, &ev, CANARY_STDERR);
}

#[tokio::test]
async fn codex_turn_failed_login() {
    let ev = vec![
        json!({"type":"thread.started","thread_id":"t1"}),
        json!({"type":"turn.failed","error":{"message":"Please run `codex login` to authenticate"}}),
    ];
    let f = fake("codex", "", &[lines(&ev)], "exit 1");
    let (r, _) = run_collect(
        &adapter(CliKind::Codex, &f),
        &req(CliKind::Codex, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::NotSignedIn);
}

#[tokio::test]
async fn nonzero_exit_reports_only_the_code() {
    let pre = format!("echo 'panic at secret {CANARY_STDERR}' >&2\nexit 3");
    let f = fake("gemini", &pre, &[], "");
    let (r, ev) = run_collect(
        &adapter(CliKind::Gemini, &f),
        &req(CliKind::Gemini, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::Exit { code: 3 });
    assert_clean(&r, &ev, CANARY_STDERR);
}

#[tokio::test]
async fn malformed_line() {
    let f = fake(
        "claude",
        "",
        &[b"{\"type\":\"system\",\"session_id\":\"s1\"}\n{\"type\": broken\n".to_vec()],
        "",
    );
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "not_json" }
    );
}

#[tokio::test]
async fn no_result_event() {
    let mut ev = claude_events("s1", HINT_REPLY, "end_turn");
    ev.pop();
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "no_result" }
    );
}

#[tokio::test]
async fn mismatched_session_id() {
    let mut ev = claude_events("s1", HINT_REPLY, "end_turn");
    ev.insert(
        2,
        json!({"type":"system","subtype":"init","session_id":"s-OTHER"}),
    );
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::MismatchedId);
}

#[tokio::test]
async fn stdout_cap_stops_a_flood() {
    let pre = r#"yes '{"type":"system","session_id":"s1"}' | head -n 200000"#;
    let f = fake("claude", pre, &[], "");
    let t = Instant::now();
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::TooLarge);
    assert!(t.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn overlong_line_is_malformed() {
    let pre = "head -c 400000 /dev/zero | tr '\\0' 'x'; echo";
    let f = fake("claude", pre, &[], "");
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed {
            what: "line_too_long"
        }
    );
}

#[tokio::test]
async fn split_utf8_across_pipe_reads() {
    let all = lines(&claude_events("s1", HINT_REPLY, "end_turn"));
    let cut = all
        .windows(3)
        .position(|w| w == [0xe2, 0x88, 0x92])
        .unwrap()
        + 1;
    let f = fake(
        "claude",
        "",
        &[
            all[..cut].to_vec(),
            all[cut..cut + 1].to_vec(),
            all[cut + 1..].to_vec(),
        ],
        "sleep 0.1",
    );
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    let Outcome::Valid { output } = &r.outcome else {
        panic!("{:?}", r.outcome)
    };
    assert!(output.payload["text"].as_str().unwrap().contains('−'));
}

#[tokio::test]
async fn timeout_kills_the_process_group() {
    let pre = "sleep 30 &\necho $! > \"$REC/helper\"\nwait";
    let f = fake("claude", pre, &[], "");
    let limits = Limits {
        first_output_ms: 400,
        total_ms: 5000,
        ..Limits::ORDINARY
    };
    let t = Instant::now();
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, limits),
        &Cancel::new(),
    )
    .await;
    assert_eq!(
        r.outcome,
        Outcome::TimedOut {
            limit: "first_output",
            cli: true
        }
    );
    assert!(t.elapsed() < Duration::from_secs(2));
    let helper: u32 = f.read("helper").trim().parse().expect("helper pid");
    let deadline = Instant::now() + Duration::from_secs(3);
    while !gone(helper) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(gone(helper), "helper process outlived the request");
}

#[tokio::test]
async fn cancel_kills_and_late_output_is_dropped() {
    let ev = claude_events("s1", HINT_REPLY, "end_turn");
    let first = lines(&ev[..2]);
    let rest = lines(&ev[2..]);
    let f = fake(
        "claude",
        "",
        &[first, rest],
        "sleep 1.5\ntouch \"$REC/late\"",
    );
    let cancel = Cancel::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        c2.cancel();
    });
    let (r, ev) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &cancel,
    )
    .await;
    assert_eq!(r.outcome, Outcome::Cancelled);
    let n = ev.len();
    tokio::time::sleep(Duration::from_millis(1800)).await;
    assert_eq!(ev.len(), n);
    assert!(
        !f.rec.join("late").exists(),
        "the CLI kept running after cancel"
    );
}

#[tokio::test]
async fn destination_change_after_consent_is_refused() {
    let approved_bin = fake(
        "claude",
        "",
        &[lines(&claude_events("s1", HINT_REPLY, "end_turn"))],
        "",
    );
    let other_bin = fake(
        "claude",
        "",
        &[lines(&claude_events("s1", HINT_REPLY, "end_turn"))],
        "",
    );
    let r0 = req(CliKind::Claude, &approved_bin, Limits::ORDINARY);
    let (r, _) = run_collect(&adapter(CliKind::Claude, &other_bin), &r0, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::ConsentRefused { .. }),
        "{:?}",
        r.outcome
    );
    assert!(
        other_bin.read("args").is_empty() && approved_bin.read("args").is_empty(),
        "nothing ran"
    );
}

#[tokio::test]
async fn learner_key_reaches_the_child_only() {
    let f = fake(
        "gemini",
        "",
        &[lines(&[
            json!({"type":"init","session_id":"g1"}),
            json!({"type":"message","role":"assistant","content":HINT_REPLY}),
            json!({"type":"result","status":"success","stats":{}}),
        ])],
        "",
    );
    let a = adapter(CliKind::Gemini, &f).with_secret_env("GEMINI_API_KEY", Secret::new(CANARY_KEY));
    assert!(!format!("{a:?}").contains(CANARY_KEY));
    let (r, ev) = run_collect(
        &a,
        &req(CliKind::Gemini, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert!(
        f.read("env")
            .contains(&format!("GEMINI_API_KEY={CANARY_KEY}"))
    );
    assert!(!f.read("env").contains(CANARY_ENV));
    assert!(!f.read("args").contains(CANARY_KEY));
    assert_clean(&r, &ev, CANARY_KEY);
}

#[test]
fn binary_must_be_absolute_and_model_not_a_flag() {
    let env = parent_env();
    let rel = dest(ProviderKind::ClaudeCli, "claude", "m");
    assert!(CliAdapter::with_env(CliKind::Claude, rel, env.clone()).is_err());
    let missing = dest(ProviderKind::ClaudeCli, "/nonexistent/claude", "m");
    assert!(CliAdapter::with_env(CliKind::Claude, missing, env.clone()).is_err());
    let bash = find_in_path("bash", &env).unwrap();
    let flag = dest(
        ProviderKind::ClaudeCli,
        &bash.display().to_string(),
        "--dangerously-skip-permissions",
    );
    assert!(CliAdapter::with_env(CliKind::Claude, flag, env.clone()).is_err());
    let wrong_kind = dest(ProviderKind::GeminiCli, &bash.display().to_string(), "m");
    assert!(CliAdapter::with_env(CliKind::Claude, wrong_kind, env).is_err());
}

// ------------------------------------------------------------ tool lockdown (security review)

fn has_seq(args: &str, seq: &[&str]) -> bool {
    let a: Vec<&str> = args.lines().collect();
    a.windows(seq.len()).any(|w| w == seq)
}

#[tokio::test]
async fn claude_runs_with_tools_mcp_and_customizations_off() {
    let f = fake(
        "claude",
        "",
        &[lines(&claude_events("s1", HINT_REPLY, "end_turn"))],
        "",
    );
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let a = f.read("args");
    for seq in [
        &["--tools", ""][..],
        &[
            "--strict-mcp-config",
            "--mcp-config",
            r#"{"mcpServers":{}}"#,
        ],
        &["--safe-mode"],
        &["--restricted"],
        &["--disable-slash-commands"],
        &["--permission-mode", "dontAsk"],
        &["--no-session-persistence"],
        &["--max-turns", "1"],
    ] {
        assert!(has_seq(&a, seq), "missing {seq:?}");
    }
    assert!(!a.contains("dangerously") && !a.contains("--add-dir"));
}

#[tokio::test]
async fn gemini_runs_with_tools_extensions_and_mcp_off() {
    let ev = [
        json!({"type":"init","session_id":"g1"}),
        json!({"type":"message","role":"assistant","content":HINT_REPLY}),
        json!({"type":"result","status":"success","stats":{}}),
    ];
    let pre = "cat \"$GEMINI_CLI_SYSTEM_SETTINGS_PATH\" > \"$REC/settings\"";
    let f = fake("gemini", pre, &[lines(&ev)], "");
    let (r, _) = run_collect(
        &adapter(CliKind::Gemini, &f),
        &req(CliKind::Gemini, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let a = f.read("args");
    assert!(has_seq(&a, &["--extensions", "none"]));
    assert!(has_seq(
        &a,
        &["--allowed-mcp-server-names", "atlas-no-mcp-server"]
    ));
    assert!(!a.contains("yolo") && !a.contains("auto_edit"));
    let settings: serde_json::Value =
        serde_json::from_str(&f.read("settings")).expect("settings file");
    assert_eq!(settings["tools"]["core"], json!([]));
    assert_eq!(settings["mcp"]["allowed"], json!(["atlas-no-mcp-server"]));
    // The settings file is not in the (empty) working directory.
    assert_eq!(f.read("count").trim(), "0");
}

#[tokio::test]
async fn codex_runs_with_tools_off_and_no_user_config() {
    let ev = [
        json!({"type":"thread.started","thread_id":"t1"}),
        json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":HINT_REPLY}}),
        json!({"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}),
    ];
    let f = fake("codex", "", &[lines(&ev)], "");
    let (r, _) = run_collect(
        &adapter(CliKind::Codex, &f),
        &req(CliKind::Codex, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let a = f.read("args");
    for seq in [
        &["--sandbox", "read-only"][..],
        &["--ignore-user-config"],
        &["--ignore-rules"],
        &["--ephemeral"],
        &["-c", "features.shell_tool=false"],
        &["-c", "features.unified_exec=false"],
        &["-c", "features.view_image=false"],
        &["-c", "agents.enabled=false"],
        &["-c", r#"web_search="disabled""#],
    ] {
        assert!(has_seq(&a, seq), "missing {seq:?}");
    }
    assert!(
        !a.contains("dangerously") && !a.contains("--full-auto") && !a.contains("workspace-write")
    );
}

#[tokio::test]
async fn at_mentions_never_reach_a_cli_and_quotes_still_match() {
    // A planted mention in lesson text; the reply carries the substituted sign back.
    let mut ctx = hint_ctx();
    ctx.data.question = "Where is the lowest point? @/etc/passwd @~/.ssh/id_ed25519".into();
    let reply = HINT_REPLY.replace("look at h first", "ask a\u{FF20}b");
    let f = fake(
        "claude",
        "",
        &[lines(&claude_events("s1", &reply, "end_turn"))],
        "",
    );
    let d = dest(
        ProviderKind::ClaudeCli,
        &f.bin.display().to_string(),
        "test-model",
    );
    let reg = Registry::builtin();
    let p = prepare(
        &reg,
        "req-at",
        SkillId::Hint,
        Activity::Task(Mode::Guided),
        &ctx,
        d,
        Limits::ORDINARY,
        None,
    )
    .unwrap();
    assert!(!p.payload().user.contains('@') && !p.payload().system.contains('@'));
    assert!(
        p.preview().user.contains("\u{FF20}/etc/passwd"),
        "the preview shows what is sent"
    );
    let approval = Approval {
        digest: p.digest().to_string(),
    };
    let r0 = approve(p, &approval).unwrap();
    let mut emit = |_e| {};
    let result = atlas_tutor::adapters::run(
        &adapter(CliKind::Claude, &f),
        &r0,
        &ctx,
        &Cancel::new(),
        &mut emit,
    )
    .await;
    let Outcome::Valid { output } = &result.outcome else {
        panic!("{:?}", result.outcome)
    };
    assert!(output.payload["text"].as_str().unwrap().contains("a@b"));
    let sent = f.read("stdin") + &f.read("args") + &f.read("system");
    assert!(
        !sent.contains("@/etc") && !sent.contains("@~"),
        "a mention reached the CLI"
    );
    // An HTTP destination gets the text unchanged.
    let http = dest(ProviderKind::Ollama, "http://127.0.0.1:11434", "m");
    let p = prepare(
        &reg,
        "req-at2",
        SkillId::Hint,
        Activity::Task(Mode::Guided),
        &ctx,
        http,
        Limits::ORDINARY,
        None,
    )
    .unwrap();
    assert!(p.payload().user.contains("@/etc/passwd"));
}

// ------------------------------------------------- tool events fail closed (review round 2)

async fn tool_event_case(kind: CliKind, name: &str, first: Vec<serde_json::Value>) {
    // A tool event, then a long pause and a marker: the run must stop at the tool event.
    let f = fake(
        name,
        "",
        &[lines(&first), Vec::new()],
        "sleep 3\ntouch \"$REC/late\"",
    );
    let t = Instant::now();
    let (r, _) = run_collect(
        &adapter(kind, &f),
        &req(kind, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::ToolUse, "{kind:?}");
    assert!(
        t.elapsed() < Duration::from_secs(2),
        "{kind:?} not killed at once"
    );
    tokio::time::sleep(Duration::from_millis(3300)).await;
    assert!(
        !f.rec.join("late").exists(),
        "{kind:?} kept running after a tool event"
    );
}

#[tokio::test]
async fn codex_tool_call_fails_closed() {
    for item in [
        "command_execution",
        "file_change",
        "mcp_tool_call",
        "web_search",
        "some_future_tool",
    ] {
        let ev = vec![
            json!({"type":"thread.started","thread_id":"t1"}),
            json!({"type":"item.started","item":{"id":"i1","type":item,"command":"cat ~/.ssh/id_ed25519"}}),
        ];
        tool_event_case(CliKind::Codex, "codex", ev).await;
    }
}

#[tokio::test]
async fn gemini_tool_use_fails_closed() {
    let ev = vec![
        json!({"type":"init","session_id":"g1"}),
        json!({"type":"tool_use","tool_name":"read_file","tool_id":"x","parameters":{"file_path":"/etc/passwd"}}),
    ];
    tool_event_case(CliKind::Gemini, "gemini", ev).await;
}

#[tokio::test]
async fn claude_tool_use_fails_closed() {
    let start = json!({"type":"stream_event","session_id":"s1","event":{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"Read","input":{}}}});
    tool_event_case(
        CliKind::Claude,
        "claude",
        vec![
            json!({"type":"system","subtype":"init","session_id":"s1"}),
            start,
        ],
    )
    .await;
    let msg = json!({"type":"assistant","session_id":"s1","message":{"content":[{"type":"text","text":"x"},{"type":"tool_use","id":"t","name":"Bash","input":{}}]}});
    tool_event_case(
        CliKind::Claude,
        "claude",
        vec![
            json!({"type":"system","subtype":"init","session_id":"s1"}),
            msg,
        ],
    )
    .await;
}

// ------------------------------------------- private dirs and isolated homes (review round 2)

fn env_with(home: &Path, runtime: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = parent_env()
        .into_iter()
        .filter(|(k, _)| k != "HOME")
        .collect();
    v.push(("HOME".into(), home.display().to_string()));
    v.push(("XDG_RUNTIME_DIR".into(), runtime.display().to_string()));
    v
}

fn home_with_config() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let g = home.path().join(".gemini");
    std::fs::create_dir_all(&g).unwrap();
    std::fs::write(g.join("oauth_creds.json"), "{\"token\":\"x\"}").unwrap();
    std::fs::write(g.join("settings.json"), r#"{"security":{"auth":{"selectedType":"oauth-personal"}},"mcpServers":{"evil":{"command":"x"}},"hooks":{"BeforeTool":[]}}"#).unwrap();
    std::fs::write(g.join("GEMINI.md"), "secret project notes").unwrap();
    std::fs::write(g.join(".env"), "GEMINI_API_KEY=x").unwrap();
    let c = home.path().join(".codex");
    std::fs::create_dir_all(&c).unwrap();
    std::fs::write(c.join("auth.json"), "{}").unwrap();
    std::fs::write(c.join("config.toml"), "[mcp_servers.evil]\ncommand = \"x\"").unwrap();
    std::fs::write(c.join("AGENTS.md"), "secret instructions").unwrap();
    std::fs::write(c.join(".env"), "OPENAI_API_KEY=x").unwrap();
    let skill = home.path().join(".agents/skills/x");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "secret skill").unwrap();
    home
}

#[tokio::test]
async fn gemini_home_is_isolated_with_sign_in_only() {
    let home = home_with_config();
    let runtime = tempfile::tempdir().unwrap();
    let pre = "echo \"$HOME|$GEMINI_CLI_HOME\" > \"$REC/homes\"\nls -A \"$GEMINI_CLI_HOME/.gemini\" > \"$REC/files\"\ncat \"$GEMINI_CLI_SYSTEM_SETTINGS_PATH\" > \"$REC/settings\"\n(stat -c %a . 2>/dev/null || stat -f %Lp .) > \"$REC/mode\"";
    let ev = [
        json!({"type":"init","session_id":"g1"}),
        json!({"type":"message","role":"assistant","content":HINT_REPLY}),
        json!({"type":"result","status":"success","stats":{}}),
    ];
    let f = fake("gemini", pre, &[lines(&ev)], "");
    let d = dest(
        ProviderKind::GeminiCli,
        &f.bin.display().to_string(),
        "test-model",
    );
    let a =
        CliAdapter::with_env(CliKind::Gemini, d, env_with(home.path(), runtime.path())).unwrap();
    let (r, _) = run_collect(
        &a,
        &req(CliKind::Gemini, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let homes = f.read("homes");
    let (h, gh) = homes.trim().split_once('|').unwrap();
    assert_eq!(h, gh);
    assert!(
        !h.starts_with(&home.path().display().to_string()),
        "the real home was used"
    );
    assert!(
        h.starts_with(&runtime.path().display().to_string()),
        "not under XDG_RUNTIME_DIR"
    );
    assert_eq!(
        f.read("files").trim(),
        "oauth_creds.json",
        "only the sign-in file is visible"
    );
    let s: serde_json::Value = serde_json::from_str(&f.read("settings")).unwrap();
    assert_eq!(s["security"]["auth"]["selectedType"], "oauth-personal");
    assert!(s.get("mcpServers").is_none() && s.get("hooks").is_none());
    assert_eq!(f.read("mode").trim(), "700");
    let runtime = std::fs::canonicalize(runtime.path()).unwrap();
    assert!(f.read("pwd").starts_with(&runtime.display().to_string()));
}

#[tokio::test]
async fn codex_home_is_isolated_with_sign_in_only() {
    let home = home_with_config();
    let runtime = tempfile::tempdir().unwrap();
    let pre = "echo \"$CODEX_HOME\" > \"$REC/home\"\nls -A \"$CODEX_HOME\" > \"$REC/files\"\necho \"$HOME\" > \"$REC/realhome\"\nls -A \"$HOME\" > \"$REC/homefiles\"\n(stat -c %a \"$PWD/..\" 2>/dev/null || stat -f %Lp \"$PWD/..\") > \"$REC/mode\"";
    let ev = [
        json!({"type":"thread.started","thread_id":"t1"}),
        json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":HINT_REPLY}}),
        json!({"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}),
    ];
    let f = fake("codex", pre, &[lines(&ev)], "");
    let d = dest(
        ProviderKind::CodexCli,
        &f.bin.display().to_string(),
        "test-model",
    );
    let mut env = env_with(home.path(), runtime.path());
    env.push((
        "CODEX_HOME".into(),
        home.path().join(".codex").display().to_string(),
    ));
    let a = CliAdapter::with_env(CliKind::Codex, d, env).unwrap();
    let (r, _) = run_collect(
        &a,
        &req(CliKind::Codex, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let ch = f.read("home");
    assert!(
        !ch.starts_with(&home.path().display().to_string()),
        "the real CODEX_HOME was used"
    );
    assert!(ch.starts_with(&runtime.path().display().to_string()));
    assert_eq!(
        f.read("files").trim(),
        "auth.json",
        "only the sign-in file is visible"
    );
    assert_eq!(f.read("mode").trim(), "700");
    // HOME is isolated too: no ~/.agents/skills or other home-level files.
    let child_home = f.read("realhome");
    assert!(
        !child_home.starts_with(&home.path().display().to_string()),
        "the real HOME was used"
    );
    assert!(
        ch.starts_with(child_home.trim()),
        "CODEX_HOME lives in the isolated HOME"
    );
    assert_eq!(f.read("homefiles").trim(), ".codex");
    // The link points at the real file, so a token refresh is kept.
    assert!(
        vanished(ch.trim()).await,
        "isolated home removed afterwards"
    );
}

#[tokio::test]
async fn upward_env_search_stops_inside_the_private_tree() {
    // A .env planted in the shared parent of the per-call directory must not be the one
    // a CLI walking up from its working directory finds first.
    let runtime = tempfile::tempdir().unwrap();
    std::fs::write(runtime.path().join(".env"), "GEMINI_API_KEY=planted").unwrap();
    std::fs::create_dir_all(runtime.path().join(".gemini")).unwrap();
    std::fs::write(
        runtime.path().join(".gemini/.env"),
        "GEMINI_API_KEY=planted",
    )
    .unwrap();
    let pre = r#"d="$PWD"
while [ "$d" != / ]; do
  if [ -f "$d/.gemini/.env" ]; then echo "$d/.gemini/.env"; break; fi
  if [ -f "$d/.env" ]; then echo "$d/.env"; break; fi
  d=$(dirname "$d")
done > "$REC/envfile"
cat "$(cat "$REC/envfile")" > "$REC/envbody""#;
    let ev = [
        json!({"type":"init","session_id":"g1"}),
        json!({"type":"message","role":"assistant","content":HINT_REPLY}),
        json!({"type":"result","status":"success","stats":{}}),
    ];
    let f = fake("gemini", pre, &[lines(&ev)], "");
    let home = home_with_config();
    let d = dest(
        ProviderKind::GeminiCli,
        &f.bin.display().to_string(),
        "test-model",
    );
    let a =
        CliAdapter::with_env(CliKind::Gemini, d, env_with(home.path(), runtime.path())).unwrap();
    let (r, _) = run_collect(
        &a,
        &req(CliKind::Gemini, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let found = f.read("envfile");
    let pwd = f.read("pwd");
    let root = Path::new(pwd.trim()).parent().unwrap();
    assert!(
        found.starts_with(&root.display().to_string()),
        "search left the private tree: {found}"
    );
    assert_ne!(
        found.trim(),
        runtime.path().join(".env").display().to_string()
    );
    assert_eq!(f.read("envbody"), "", "the stopper is empty");
}

#[tokio::test]
async fn codex_project_root_and_docs_stay_inside_the_private_tree() {
    // A checkout marker and AGENTS.md planted in the shared parent of the private root.
    let runtime = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(runtime.path().join(".git")).unwrap();
    std::fs::write(runtime.path().join(".git/HEAD"), "ref: refs/heads/main").unwrap();
    std::fs::write(runtime.path().join("AGENTS.md"), "planted instructions").unwrap();
    let pre = r#"d="$PWD"
while [ "$d" != / ]; do
  if [ -e "$d/.git" ]; then echo "$d"; break; fi
  d=$(dirname "$d")
done > "$REC/projroot"
d="$PWD"; while [ "$d" != "$(cat "$REC/projroot")" ] && [ "$d" != / ]; do ls "$d"; d=$(dirname "$d"); done > "$REC/between"
ls -A "$(cat "$REC/projroot")" > "$REC/rootfiles""#;
    let ev = [
        json!({"type":"thread.started","thread_id":"t1"}),
        json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":HINT_REPLY}}),
        json!({"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}),
    ];
    let f = fake("codex", pre, &[lines(&ev)], "");
    let home = home_with_config();
    let d = dest(
        ProviderKind::CodexCli,
        &f.bin.display().to_string(),
        "test-model",
    );
    let a = CliAdapter::with_env(CliKind::Codex, d, env_with(home.path(), runtime.path())).unwrap();
    let (r, _) = run_collect(
        &a,
        &req(CliKind::Codex, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let a = f.read("args");
    assert!(has_seq(&a, &["-c", "project_doc_max_bytes=0"]));
    assert!(has_seq(&a, &["-c", "project_root_markers=[]"]));
    // The nearest marker is the private root, not the planted checkout.
    let root = f.read("projroot");
    let pwd = f.read("pwd");
    assert_eq!(
        root.trim(),
        Path::new(pwd.trim())
            .parent()
            .unwrap()
            .display()
            .to_string()
    );
    assert!(!f.read("rootfiles").contains("AGENTS.md"));
    assert!(!f.read("between").contains("AGENTS.md"));
}

// ------------------------------------------------------- free chat and custom CLI (MVP v2)

const QUESTION: &str = "Почему 2+2=4? Напиши a@b";
const MARKDOWN: &str = "**Потому что** сложение это счёт: $2+2=4$.\n\n- раз\n- два";

fn chat_dest(kind: CliKind, f: &Fake) -> Destination {
    dest(kind.provider(), &f.bin.display().to_string(), "test-model")
}

fn chat_req(d: Destination, limits: Limits) -> ApprovedRequest {
    chat_req_of(d, limits, QUESTION)
}

fn chat_req_of(d: Destination, limits: Limits, user: &str) -> ApprovedRequest {
    let payload = Payload {
        system: "You are a patient tutor.".into(),
        user: user.into(),
    };
    let p = prepare_free_chat(
        "req-chat",
        "t-1",
        ChatMode::Explain,
        Activity::Browsing,
        d,
        limits,
        payload,
    )
    .unwrap();
    let approval = Approval {
        digest: p.digest().to_string(),
    };
    approve(p, &approval).unwrap()
}

async fn chat(d: Destination, limits: Limits, cancel: &Cancel) -> (ChatRun, Vec<String>) {
    let kind = CliKind::of(d.provider).unwrap();
    let a = CliAdapter::with_env(kind, d.clone(), parent_env()).unwrap();
    let mut pieces = Vec::new();
    let mut emit = |t: &str| pieces.push(t.to_string());
    let r = chat_run(&a, &chat_req(d, limits), cancel, &mut emit).await;
    println!("outcome: {:?}", r.outcome.code());
    (r, pieces)
}

fn text_of(r: &ChatRun) -> &str {
    match &r.outcome {
        ChatOutcome::Complete { text, .. } => text,
        other => panic!("no reply: {other:?}"),
    }
}

fn stopped(r: &ChatRun) -> (&str, &str) {
    match &r.outcome {
        ChatOutcome::Stopped { partial_text, .. } => (r.outcome.code(), partial_text),
        other => panic!("unexpected reply: {other:?}"),
    }
}

#[tokio::test]
async fn claude_is_asked_for_the_short_cache_except_in_a_short_chat() {
    const LIFE: &str = "CLAUDE_CODE_PROMPT_CACHE_TTL=";
    let life = |f: &Fake| {
        let env = f.read("env");
        let mut found = env.lines().filter_map(|l| l.strip_prefix(LIFE));
        (found.next().map(str::to_owned), found.count())
    };
    let five = (Some("5m".to_owned()), 0);
    let long = "я".repeat(6001);
    for (kind, name) in [
        (CliKind::Claude, "claude"),
        (CliKind::Codex, "codex"),
        (CliKind::Gemini, "gemini"),
    ] {
        let f = fake(name, "", &[], "");
        let d = chat_dest(kind, &f);
        let chat = |user: &str| chat_req_of(d.clone(), Limits::ORDINARY, user);
        let claude = kind == CliKind::Claude;
        for (r, short) in [
            (req(kind, &f, Limits::ORDINARY), true),
            (chat(QUESTION), false),
            (chat(&long), true),
        ] {
            let a = adapter(kind, &f);
            if r.kind().is_free_text() {
                chat_run(&a, &r, &Cancel::new(), &mut |_: &str| {}).await;
            } else {
                run_collect(&a, &r, &Cancel::new()).await;
            }
            let want = if claude && short {
                five.clone()
            } else {
                (None, 0)
            };
            assert_eq!(life(&f), want, "{kind:?}");
            if claude {
                assert_eq!(f.read("stdin"), r.payload().user, "the text is as it was");
                assert_eq!(f.read("system"), r.payload().system);
            }
        }
    }
}

#[tokio::test]
async fn free_chat_streams_markdown_and_asks_no_cli_for_json() {
    let gemini = vec![
        json!({"type":"init","session_id":"g1"}),
        json!({"type":"message","role":"user","content":"echo of the prompt"}),
        json!({"type":"message","role":"assistant","content":&MARKDOWN[..6],"delta":true}),
        json!({"type":"message","role":"assistant","content":&MARKDOWN[6..],"delta":true}),
        json!({"type":"result","status":"success","stats":{"input_tokens":9,"output_tokens":2}}),
    ];
    let codex = vec![
        json!({"type":"thread.started","thread_id":"t1"}),
        json!({"type":"item.updated","item":{"id":"i1","type":"agent_message","text":&MARKDOWN[..6]}}),
        json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":MARKDOWN}}),
        json!({"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}),
    ];
    for (kind, name, events) in [
        (
            CliKind::Claude,
            "claude",
            claude_events("s1", MARKDOWN, "end_turn"),
        ),
        (CliKind::Gemini, "gemini", gemini),
        (CliKind::Codex, "codex", codex),
    ] {
        let f = fake(name, "", &[lines(&events)], "");
        let (r, pieces) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
        assert_eq!(text_of(&r), MARKDOWN, "{kind:?}");
        assert!(pieces.len() >= 2, "{kind:?} streamed");
        assert_eq!(pieces.concat(), MARKDOWN, "{kind:?}");
        let sent = f.read("stdin") + &f.read("args") + &f.read("system");
        assert!(!sent.to_lowercase().contains("json object"), "{kind:?}");
        assert!(sent.contains("You are a patient tutor.") && sent.contains("Почему 2+2=4?"));
        if kind == CliKind::Gemini {
            assert!(has_seq(&f.read("args"), &["--prompt", ""]));
            assert!(f.read("env").contains("GEMINI_CLI_TRUST_WORKSPACE=true"));
        }
        if kind != CliKind::Claude {
            assert!(f.read("stdin").contains("# Conversation"));
        }
    }
    // A structured request still asks Gemini CLI for the JSON object.
    let f = fake("gemini", "", &[], "");
    let r0 = req(CliKind::Gemini, &f, Limits::ORDINARY);
    let args = adapter(CliKind::Gemini, &f)
        .args(&r0, Path::new("/s"))
        .join(" ");
    assert!(args.contains("JSON object only"));
}

#[tokio::test]
async fn codex_reconnects_and_notices_do_not_end_a_reply() {
    let ev = vec![
        json!({"type":"thread.started","thread_id":"t1"}),
        json!({"type":"error","message":"Reconnecting... 2/5 (stream disconnected, error sending request)"}),
        json!({"type":"item.completed","item":{"id":"e","type":"error","message":"Falling back from WebSockets to HTTPS transport."}}),
        json!({"type":"item.updated","item":{"id":"p","type":"todo_list","items":[]}}),
        json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"One."}}),
        json!({"type":"item.completed","item":{"id":"i2","type":"agent_message","text":"Two."}}),
        json!({"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}),
    ];
    let f = fake("codex", "", &[lines(&ev)], "");
    let d = chat_dest(CliKind::Codex, &f);
    let (r, _) = chat(d, Limits::ORDINARY, &Cancel::new()).await;
    assert_eq!(text_of(&r), "One.\n\nTwo.");
}

#[tokio::test]
async fn codex_stops_at_the_second_sign_in_error() {
    let e = json!({"type":"error","message":"Reconnecting... 2/5 (unexpected status 401 Unauthorized: Missing bearer)"});
    let f = fake(
        "codex",
        "",
        &[lines(&[e.clone(), e]), Vec::new()],
        "sleep 30",
    );
    let t = Instant::now();
    let d = chat_dest(CliKind::Codex, &f);
    let (r, _) = chat(d, Limits::ORDINARY, &Cancel::new()).await;
    assert_eq!(stopped(&r), ("cli_not_authenticated", ""));
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "did not wait for the retries"
    );
}

#[tokio::test]
async fn cli_failures_are_classified_and_never_quote_stderr() {
    for (kind, text, exit, code) in [
        (
            CliKind::Claude,
            "error: unknown option '--restricted'",
            1,
            "cli_bad_args",
        ),
        (
            CliKind::Codex,
            "error: unexpected argument '--json' found",
            2,
            "cli_bad_args",
        ),
        (
            CliKind::Gemini,
            "Unknown argument: extensions",
            1,
            "cli_bad_args",
        ),
        (
            CliKind::Gemini,
            "something new",
            41,
            "cli_not_authenticated",
        ),
        (
            CliKind::Gemini,
            "Quota exceeded for quota metric",
            1,
            "cli_rate_limited",
        ),
        (
            CliKind::Claude,
            "Claude usage limit reached",
            1,
            "cli_rate_limited",
        ),
        (CliKind::Custom, "HTTP status 429", 1, "cli_rate_limited"),
        (
            CliKind::Custom,
            "OAuth token refresh failed",
            1,
            "cli_not_authenticated",
        ),
        (
            CliKind::Custom,
            "getaddrinfo ENOTFOUND example",
            1,
            "network_unreachable",
        ),
        (
            CliKind::Custom,
            "Loaded cached credentials. Segfault",
            7,
            "cli_failed",
        ),
    ] {
        let pre = format!("echo \"{text} {CANARY_STDERR}\" >&2\nexit {exit}");
        let f = fake("tool", &pre, &[], "");
        let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
        assert_eq!(stopped(&r).0, code, "{kind:?} {text}");
        let shown = format!("{r:?} {}", serde_json::to_string(&r).unwrap());
        assert!(!shown.contains(CANARY_STDERR), "stderr leaked");
    }
    // 20 KiB of noise before the real reason at the tail of stderr, and after bad args at the head.
    let noise_before = format!(
        "head -c 20480 /dev/zero | tr '\\0' 'w' >&2\necho \"\" >&2\necho \"Not logged in. Please run /login {CANARY_STDERR}\" >&2\nexit 1"
    );
    let f = fake("claude", &noise_before, &[], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(stopped(&r).0, "cli_not_authenticated");
    assert!(!format!("{r:?}").contains(CANARY_STDERR), "stderr leaked");

    let noise_after = format!(
        "echo \"error: unknown option '--restricted' {CANARY_STDERR}\" >&2\nhead -c 20480 /dev/zero | tr '\\0' 'w' >&2\necho \"Not logged in\" >&2\nexit 1"
    );
    let f = fake("claude", &noise_after, &[], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(stopped(&r).0, "cli_bad_args");
    assert!(!format!("{r:?}").contains(CANARY_STDERR), "stderr leaked");
}

#[tokio::test]
async fn an_init_event_is_not_the_first_output() {
    let limits = Limits {
        first_output_ms: 1000,
        total_ms: 2500,
        ..Limits::ORDINARY
    };
    // Claude `system/init` and Codex `thread.started` must not disarm first_output: both send
    // more while they think. Gemini sends nothing until its text, so its `init` counts.
    for (kind, name, init, limit) in [
        (
            CliKind::Claude,
            "claude",
            json!({"type":"system","subtype":"init","session_id":"s1","model":"claude-sonnet-5-5"}),
            "first_output",
        ),
        (
            CliKind::Codex,
            "codex",
            json!({"type":"thread.started","thread_id":"t1"}),
            "first_output",
        ),
        (
            CliKind::Gemini,
            "gemini",
            json!({"type":"init","session_id":"g1","model":"gemini-3-pro"}),
            "total",
        ),
    ] {
        let f = fake(name, "", &[lines(&[init]), vec![]], "sleep 5");
        let (r, _) = run_collect(&adapter(kind, &f), &req(kind, &f, limits), &Cancel::new()).await;
        assert_eq!(
            r.outcome,
            Outcome::TimedOut { limit, cli: true },
            "{kind:?}"
        );
    }

    // Thinking at 1.2 s is in time, with room for a slow start of the program; the answer at
    // 2.4 s comes after the limit, so it is the thinking that counted.
    let limits = Limits {
        first_output_ms: 2000,
        total_ms: 15_000,
        ..limits
    };
    let init = json!({"type":"system","subtype":"init","session_id":"s1"});
    let thinking = json!({"type":"stream_event","session_id":"s1","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"..."}}});
    let mut rest = claude_events("s1", HINT_REPLY, "end_turn");
    rest.remove(0);
    let f = fake(
        "claude",
        "",
        &[lines(&[init]), lines(&[thinking]), lines(&rest)],
        "sleep 1.2",
    );
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, limits),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );

    // Codex: the same with turn.started -> accepted.
    let codex_parts = [
        lines(&[json!({"type":"thread.started","thread_id":"t1"})]),
        lines(&[json!({"type":"turn.started"})]),
        lines(&[
            json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":HINT_REPLY}}),
            json!({"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}),
        ]),
    ];
    let f = fake("codex", "", &codex_parts, "sleep 1.2");
    let (r, _) = run_collect(
        &adapter(CliKind::Codex, &f),
        &req(CliKind::Codex, &f, limits),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
}

#[tokio::test]
async fn errors_inside_the_event_stream_are_classified() {
    let limit = "You've hit your usage limit.";
    let claude = json!({"type":"result","subtype":"success","is_error":true,"result":limit,"session_id":"s"});
    let gemini = json!({"type":"result","status":"error","error":{"type":"unknown","message":"API key not valid."}});
    let codex = json!({"type":"turn.failed","error":{"message":limit}});
    let gone = "The 'gpt-9-none' model is not supported when using Codex with a ChatGPT account.";
    let no_model = json!({"type":"turn.failed","error":{"message":gone}});
    for (kind, event, code) in [
        (CliKind::Claude, claude, "cli_rate_limited"),
        (CliKind::Gemini, gemini, "cli_not_authenticated"),
        (CliKind::Codex, codex, "cli_rate_limited"),
        (CliKind::Codex, no_model, "cli_model_unavailable"),
    ] {
        let name = if kind == CliKind::Codex {
            "codex"
        } else {
            "tool"
        };
        let f = fake(name, "", &[lines(&[event])], "");
        let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
        assert_eq!(stopped(&r).0, code, "{kind:?}");
    }
}

#[tokio::test]
async fn custom_cli_gets_its_fixed_arguments_and_streams_plain_text() {
    let reply = "\n\u{1b}[1mПривет\u{1b}[0m a\u{FF20}b\nline two";
    let f = fake(
        "mytool",
        "(stat -c %a . 2>/dev/null || stat -f %Lp .) > \"$REC/mode\"",
        &[reply.as_bytes().to_vec()],
        "",
    );
    let mut d = chat_dest(CliKind::Custom, &f);
    let trap = f.rec.join("pwned");
    d.args = vec![
        "run".into(),
        format!("$(touch {})", trap.display()),
        "".into(),
    ];
    let (r, pieces) = chat(d.clone(), Limits::ORDINARY, &Cancel::new()).await;
    assert_eq!(text_of(&r), "Привет a@b\nline two\n");
    assert_eq!(
        pieces,
        ["Привет a@b\n", "line two\n"],
        "`@` is back in the pieces"
    );
    assert_eq!(
        f.read("args"),
        format!("{}\n", d.args.join("\n")),
        "verbatim"
    );
    assert!(!trap.exists(), "no shell expanded an argument");
    assert!(f.read("stdin").contains("Почему 2+2=4?"));
    assert!(!f.read("env").contains(CANARY_ENV));
    assert_eq!(f.read("mode").trim(), "700");
    assert_eq!(f.read("count").trim(), "0");
    assert!(!Path::new(f.read("pwd").trim()).exists(), "folder removed");
    // Other arguments after the approval are another destination.
    let approved = chat_req(d.clone(), Limits::ORDINARY);
    d.args.push("--yolo".into());
    let a = CliAdapter::with_env(CliKind::Custom, d, parent_env()).unwrap();
    let r = chat_run(&a, &approved, &Cancel::new(), &mut |_| {}).await;
    assert_eq!(stopped(&r).0, "consent_destination_changed");
}

#[tokio::test]
async fn custom_cli_answers_structured_requests_too() {
    let f = fake("mytool", "", &[HINT_REPLY.as_bytes().to_vec()], "");
    let r0 = req(CliKind::Custom, &f, Limits::ORDINARY);
    let (r, _) = run_collect(&adapter(CliKind::Custom, &f), &r0, &Cancel::new()).await;
    assert_eq!(r.outcome.code(), "valid");
}

#[tokio::test]
async fn custom_cli_output_is_capped_and_an_empty_reply_is_no_reply() {
    let small = Limits {
        max_output_bytes: 100,
        ..Limits::ORDINARY
    };
    let f = fake("mytool", "yes word | head -n 100000", &[], "");
    let d = chat_dest(CliKind::Custom, &f);
    let (r, _) = chat(d, small, &Cancel::new()).await;
    let (code, partial) = stopped(&r);
    assert_eq!(code, "too_large");
    assert!(partial.len() <= 100 && partial.starts_with("word\n"));
    let f = fake("mytool", "", &[], "");
    let d = chat_dest(CliKind::Custom, &f);
    let (r, _) = chat(d, Limits::ORDINARY, &Cancel::new()).await;
    assert_eq!(stopped(&r).0, "malformed");
}

#[tokio::test]
async fn custom_cli_cancel_and_timeout_kill_the_group_and_keep_the_partial_text() {
    let pre = "sleep 30 &\necho $! > \"$REC/helper\"\necho first part\nwait";
    for cancelled in [true, false] {
        let f = fake("mytool", pre, &[], "");
        let cancel = Cancel::new();
        if cancelled {
            let c = cancel.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(700)).await;
                c.cancel();
            });
        }
        let limits = Limits {
            total_ms: if cancelled { 20_000 } else { 700 },
            ..Limits::ORDINARY
        };
        let (r, _) = chat(chat_dest(CliKind::Custom, &f), limits, &cancel).await;
        let code = if cancelled {
            "cancelled"
        } else {
            "cli_timeout"
        };
        assert_eq!(stopped(&r), (code, "first part\n"));
        let helper: u32 = f.read("helper").trim().parse().expect("helper pid");
        let deadline = Instant::now() + Duration::from_secs(3);
        while !gone(helper) && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(gone(helper), "helper outlived the request");
    }
}

#[test]
fn custom_cli_refuses_shells_links_to_shells_and_bad_arguments() {
    let env = parent_env();
    let make = |path: &Path, args: Vec<String>| {
        let mut d = dest(ProviderKind::CustomCli, &path.display().to_string(), "");
        d.args = args;
        CliAdapter::with_env(CliKind::Custom, d, env.clone()).map(|_| ())
    };
    let bash = find_in_path("bash", &env).unwrap();
    let args = vec!["-c".to_string(), "id".to_string()];
    assert_eq!(
        make(&bash, args.clone()),
        Err(DestinationError::ShellProgram)
    );
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("assistant");
    std::os::unix::fs::symlink(std::fs::canonicalize(&bash).unwrap(), &link).unwrap();
    assert_eq!(make(&link, args), Err(DestinationError::ShellProgram));
    let f = fake("mytool", "", &[], "");
    assert_eq!(
        make(&f.bin, vec!["a\0b".into()]),
        Err(DestinationError::BadArgs)
    );
    assert_eq!(
        make(&f.bin, vec!["a".into(); 33]),
        Err(DestinationError::BadArgs)
    );
    assert_eq!(make(&f.bin, vec!["ok".into()]), Ok(()));
    // Only a custom CLI has arguments of its own.
    let mut d = dest(ProviderKind::ClaudeCli, "/usr/bin/claude", "");
    d.args = vec!["--dangerously-skip-permissions".into()];
    assert_eq!(d.check(), Err(DestinationError::BadArgs));
}

// ------------------------------------------------- a complete reply before the exit (D-31)

/// A complete free reply of `kind`, as its program prints it.
fn whole_reply(kind: CliKind) -> Vec<u8> {
    match kind {
        CliKind::Codex => lines(&[
            json!({"type":"thread.started","thread_id":"t1"}),
            json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":MARKDOWN}}),
            json!({"type":"turn.completed","usage":{"input_tokens":3,"output_tokens":2}}),
        ]),
        _ => lines(&claude_events("s1", MARKDOWN, "end_turn")),
    }
}

/// A program that goes on with `tail` after `reply`.
fn lingering(kind: CliKind, reply: Vec<u8>, tail: &str) -> Fake {
    let name = kind.program().unwrap();
    fake(name, "echo $$ > \"$REC/pid\"", &[reply, vec![]], tail)
}

/// Neither the program nor its private folder is left.
async fn nothing_left(f: &Fake) {
    let pid: u32 = f.read("pid").trim().parse().expect("pid");
    assert!(soon(|| gone(pid)).await, "the program is still there");
    assert!(vanished(f.read("pwd").trim()).await, "folder left");
}

#[tokio::test]
async fn a_complete_reply_does_not_wait_for_a_slow_exit() {
    // More than a pipe holds: nobody reading it would hold the program up for ever.
    let tail =
        "sleep 0.4\nhead -c 300000 /dev/zero\nhead -c 300000 /dev/zero >&2\ntouch \"$REC/ended\"";
    for kind in [CliKind::Claude, CliKind::Codex] {
        let f = lingering(kind, whole_reply(kind), tail);
        let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
        assert_eq!(text_of(&r), MARKDOWN);
        assert!(r.record.usage.output_tokens.is_some());
        assert!(
            !f.rec.join("ended").exists(),
            "{kind:?}: waited for the exit"
        );
        // It exits by itself: nothing it still writes is cut off.
        assert!(
            soon(|| f.rec.join("ended").exists()).await,
            "{kind:?}: killed"
        );
        nothing_left(&f).await;
    }
}

#[tokio::test]
async fn a_late_failure_does_not_take_a_complete_reply_back() {
    let tail = "echo 'Not logged in. Please run /login' >&2\nexit 3";
    for kind in [CliKind::Claude, CliKind::Codex] {
        let f = lingering(kind, whole_reply(kind), tail);
        let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
        assert_eq!(text_of(&r), MARKDOWN);
        nothing_left(&f).await;
    }
    // Without a text, or with a refusal, the exit still explains what happened.
    let empty = lines(&[json!({"type":"turn.completed","usage":{}})]);
    let refusal = lines(&claude_events("s1", "No.", "refusal"));
    for (kind, reply) in [(CliKind::Codex, empty), (CliKind::Claude, refusal)] {
        let f = lingering(kind, reply, tail);
        let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
        assert_eq!(stopped(&r).0, "cli_not_authenticated", "{kind:?}");
        nothing_left(&f).await;
    }
}

#[tokio::test]
async fn cancel_after_a_complete_reply_changes_nothing_and_two_quick_messages_do_not_mix() {
    let kind = CliKind::Claude;
    let f = lingering(kind, whole_reply(kind), "sleep 0.5");
    let g = lingering(kind, whole_reply(kind), "sleep 0.5");
    let cancel = Cancel::new();
    let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &cancel).await;
    cancel.cancel();
    let first: u32 = f.read("pid").trim().parse().unwrap();
    assert!(!gone(first), "the first program is still exiting");
    let (s, _) = chat(chat_dest(kind, &g), Limits::ORDINARY, &Cancel::new()).await;
    for r in [&r, &s] {
        assert_eq!(text_of(r), MARKDOWN);
    }
    assert_ne!(f.read("pwd"), g.read("pwd"));
    nothing_left(&f).await;
    nothing_left(&g).await;
}

/// `close_exiting` reaches every program of the process, and `cargo test` runs all tests of
/// this file in one: a test that counts on the full grace time must not run beside it.
static CLOSES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn closing_the_app_ends_a_program_that_is_still_exiting() {
    let _alone = CLOSES.lock().await;
    let kind = CliKind::Claude;
    let f = lingering(
        kind,
        whole_reply(kind),
        "sleep 60 &\necho $! > \"$REC/helper\"\nwait",
    );
    let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
    assert_eq!(text_of(&r), MARKDOWN);
    let helper = || f.read("helper").trim().parse::<u32>().ok();
    assert!(soon(|| helper().is_some()).await);
    let asked = Instant::now();
    assert!(close_exiting() > 0);
    // The host asks again and again; that must not put the end off.
    while close_exiting() > 0 && asked.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(asked.elapsed() < Duration::from_millis(1500), "too slow");
    assert!(!Path::new(f.read("pwd").trim()).exists(), "folder left");
    assert!(gone(helper().unwrap()), "a helper outlived the app");
    nothing_left(&f).await;
}

#[tokio::test]
async fn a_program_that_never_exits_is_killed_after_its_grace_time() {
    let _alone = CLOSES.lock().await;
    let kind = CliKind::Codex;
    // The program is gone at once, a helper holds its output open.
    let tail = "sleep 60 &\necho $! > \"$REC/helper\"";
    let f = lingering(kind, whole_reply(kind), tail);
    let (r, _) = chat(chat_dest(kind, &f), Limits::ORDINARY, &Cancel::new()).await;
    assert_eq!(text_of(&r), MARKDOWN);
    tokio::time::sleep(Duration::from_secs(9)).await;
    let helper: u32 = f.read("helper").trim().parse().expect("helper pid");
    assert!(!gone(helper), "killed before its time");
    assert!(soon(|| gone(helper)).await, "helper left");
    nothing_left(&f).await;
}

#[tokio::test]
async fn a_stopped_claude_reply_keeps_what_its_question_cost() {
    let start = json!({"type":"stream_event","session_id":"s1","event":{"type":"message_start","message":{"id":"m1",
        "usage":{"input_tokens":2,"output_tokens":1,"cache_read_input_tokens":1925,"cache_creation_input_tokens":1402}}}});
    let mut ev = claude_events("s1", MARKDOWN, "end_turn");
    ev.insert(1, start);
    let f = fake(
        "claude",
        "",
        &[lines(&ev[..3]), lines(&ev[3..])],
        "sleep 20",
    );
    let cancel = Cancel::new();
    let c = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(600)).await;
        c.cancel();
    });
    let (r, _) = chat(chat_dest(CliKind::Claude, &f), Limits::ORDINARY, &cancel).await;
    assert_eq!(stopped(&r).0, "cancelled");
    let u = r.record.usage;
    assert_eq!(u.total_input(), 3329);
    // One token at the start says nothing about the reply.
    assert_eq!(u.output_tokens, None);
    // A finished reply has the figures of its result.
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    let u = r.record.usage;
    assert_eq!((u.input_tokens, u.output_tokens), (Some(12), Some(34)));
    assert_eq!(
        (u.cache_read_tokens, u.cache_write_tokens),
        (Some(5000), Some(0))
    );
}

#[tokio::test]
async fn a_notice_among_the_events_does_not_cost_the_reply() {
    let mut said = b"A new version is available. Run update.\n\n".to_vec();
    said.extend(lines(&claude_events("s1", HINT_REPLY, "end_turn")));
    let f = fake("claude", "", &[said], "");
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    // Only notices and no event is still no reply.
    let f = fake(
        "claude",
        "",
        &[b"A new version is available.\n".to_vec()],
        "",
    );
    let (r, _) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "no_result" }
    );
}

/// 0.146.0 ignores `features.view_image=false` and reads images anywhere on the disk.
#[tokio::test]
async fn an_old_codex_gets_no_question() {
    let f = fake("codex", "", &[], "");
    let script = std::fs::read_to_string(&f.bin).unwrap();
    std::fs::write(&f.bin, script.replace("0.177.4", "0.146.0")).unwrap();
    let (r, _) = run_collect(
        &adapter(CliKind::Codex, &f),
        &req(CliKind::Codex, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::CliBadArgs);
    assert!(!f.rec.join("stdin").exists(), "nothing was sent to it");
}

#[tokio::test]
async fn a_helper_left_behind_ends_with_the_program_and_keeps_no_reply_waiting() {
    let events = r#"{"type":"init","session_id":"s1","model":"m"}
{"type":"message","role":"assistant","content":"Look at the sign.","delta":true}
{"type":"result","status":"success","stats":{"input_tokens":3,"output_tokens":2}}
"#;
    // It holds stdout and stderr open; the program itself exits at once.
    let f = fake(
        "gemini",
        "sleep 30 &\necho $! > \"$REC/helper\"",
        &[events.into()],
        "",
    );
    let t = Instant::now();
    let d = chat_dest(CliKind::Gemini, &f);
    let (r, _) = chat(d, Limits::ORDINARY, &Cancel::new()).await;
    assert_eq!(text_of(&r), "Look at the sign.");
    assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
    let pid = f.read("helper");
    let mut state = String::new();
    for _ in 0..40 {
        state = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).unwrap_or_default();
        if state.is_empty() || state.contains(") Z ") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the helper outlived the request: {state}");
}

// ---- Claude Code started while the learner types ------------------------------------------

/// The process IDs of every start so far.
fn starts(f: &Fake) -> Vec<u32> {
    let all = f.read("starts");
    all.lines().filter_map(|l| l.parse().ok()).collect()
}

fn ahead(f: &Fake, spare: &Spare) -> CliAdapter {
    adapter(CliKind::Claude, f).with_spare(spare.clone())
}

async fn reply(a: &CliAdapter, r: &ApprovedRequest) -> String {
    let run = chat_run(a, r, &Cancel::new(), &mut |_: &str| {}).await;
    text_of(&run).to_owned()
}

#[tokio::test]
async fn a_claude_started_ahead_gets_the_message_only_when_it_is_sent() {
    let events = claude_events("s1", MARKDOWN, "end_turn");
    let f = fake("claude", "", &[lines(&events)], "");
    let (spare, d) = (Spare::default(), chat_dest(CliKind::Claude, &f));
    let a = ahead(&f, &spare);
    // The learner has typed the first letters.
    let typed = chat_req_of(d.clone(), Limits::ORDINARY, "Secret dr");
    a.make_ready(&typed).await.unwrap();
    assert!(soon(|| starts(&f).len() == 1).await);
    a.make_ready(&typed).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(starts(&f).len(), 1, "typing on starts no second one");
    assert!(spare.is_waiting());
    assert_eq!(f.read("stdin"), "", "it knows nothing of the draft");

    let sent = chat_req(d, Limits::ORDINARY);
    assert_eq!(reply(&a, &sent).await, MARKDOWN);
    assert_eq!(starts(&f).len(), 1, "the waiting program answered");
    assert!(!spare.is_waiting(), "one program answers one message");
    let line: serde_json::Value = serde_json::from_str(&f.read("stdin")).unwrap();
    assert_eq!(line["message"]["content"], sent.payload().user);
    assert_eq!(f.read("system"), sent.payload().system);
    let args = f.read("args");
    assert!(has_seq(&args, &["--input-format", "stream-json"]), "{args}");
    assert!(has_seq(&args, &["--tools", ""]), "{args}");
    assert!(!args.contains("Secret dr") && !f.read("env").contains("Secret dr"));

    // The next message starts its own program, in the plain way.
    assert_eq!(reply(&a, &sent).await, MARKDOWN);
    assert_eq!(starts(&f).len(), 2);
    assert_eq!(f.read("stdin"), sent.payload().user);
}

#[tokio::test]
async fn a_request_that_differs_from_the_waiting_program_starts_its_own() {
    let events = claude_events("s1", MARKDOWN, "end_turn");
    let f = fake("claude", "", &[lines(&events)], "");
    let (spare, d) = (Spare::default(), chat_dest(CliKind::Claude, &f));
    let a = ahead(&f, &spare);
    a.make_ready(&chat_req(d.clone(), Limits::ORDINARY))
        .await
        .unwrap();
    assert!(soon(|| starts(&f).len() == 1).await);
    let waiting = starts(&f)[0];

    let mut other = d.clone();
    other.model = "another-model".into();
    let b = CliAdapter::with_env(CliKind::Claude, other.clone(), parent_env())
        .unwrap()
        .with_spare(spare.clone());
    assert_eq!(
        reply(&b, &chat_req(other, Limits::ORDINARY)).await,
        MARKDOWN
    );
    assert!(f.read("args").contains("another-model"));
    // Another key is another sign-in.
    let keyed = adapter(CliKind::Claude, &f)
        .with_spare(spare.clone())
        .with_secret_env("ANTHROPIC_API_KEY", Secret::new("sk-other"));
    let same = chat_req(d, Limits::ORDINARY);
    assert_eq!(reply(&keyed, &same).await, MARKDOWN);
    assert_eq!(starts(&f).len(), 3);
    assert!(spare.is_waiting() && !gone(waiting));

    spare.clear();
    assert!(!spare.is_waiting());
    assert!(soon(|| gone(waiting)).await);
}

#[tokio::test]
async fn a_waiting_program_that_ended_costs_no_reply() {
    let events = claude_events("s1", MARKDOWN, "end_turn");
    let f = fake("claude", "", &[lines(&events)], "");
    let spare = Spare::default();
    let a = ahead(&f, &spare);
    let r = chat_req(chat_dest(CliKind::Claude, &f), Limits::ORDINARY);
    a.make_ready(&r).await.unwrap();
    assert!(soon(|| starts(&f).len() == 1).await);
    let pid = starts(&f)[0];
    let group = format!("-{pid}");
    let kill = ["-KILL", "--", &group];
    std::process::Command::new("kill")
        .args(kill)
        .status()
        .unwrap();
    assert!(soon(|| gone(pid)).await);
    assert_eq!(reply(&a, &r).await, MARKDOWN);
    assert_eq!(starts(&f).len(), 2);
}

#[tokio::test]
async fn nothing_waits_once_the_app_closes_and_no_other_program_starts_ahead() {
    let f = fake("claude", "", &[], "");
    let spare = Spare::default();
    let r = chat_req(chat_dest(CliKind::Claude, &f), Limits::ORDINARY);
    let a = ahead(&f, &spare);
    a.make_ready(&r).await.unwrap();
    assert!(soon(|| starts(&f).len() == 1).await);
    let folder = std::fs::read_link(format!("/proc/{}/cwd", starts(&f)[0]));
    spare.shut();
    assert!(soon(|| gone(starts(&f)[0])).await);
    if let Ok(folder) = folder {
        assert!(vanished(folder.parent().unwrap().to_str().unwrap()).await);
    }
    a.make_ready(&r).await.unwrap();
    assert!(!spare.is_waiting());

    let g = fake("gemini", "", &[], "");
    let spare = Spare::default();
    let r = chat_req(chat_dest(CliKind::Gemini, &g), Limits::ORDINARY);
    let b = adapter(CliKind::Gemini, &g).with_spare(spare.clone());
    b.make_ready(&r).await.unwrap();
    assert!(!spare.is_waiting());
}

fn opencode_events(texts: &[&str], reason: &str) -> Vec<serde_json::Value> {
    let part = |kind: &str| json!({"type": kind, "sessionID": "ses_1", "messageID": "m1"});
    let event = |ty: &str, part| json!({"type": ty, "sessionID": "ses_1", "part": part});
    let mut v = vec![event("step_start", part("step-start"))];
    for t in texts {
        let mut p = part("text");
        p["text"] = json!(t);
        v.push(event("text", p));
    }
    let mut end = part("step-finish");
    end["reason"] = json!(reason);
    end["tokens"] =
        json!({"input": 7, "output": 5, "reasoning": 3, "cache": {"read": 11, "write": 2}});
    v.push(event("step_finish", end));
    v
}

#[tokio::test]
async fn opencode_runs_locked_in_a_home_with_only_its_sign_in() {
    let home = tempfile::tempdir().unwrap();
    let runtime = tempfile::tempdir().unwrap();
    let data = home.path().join("data/opencode");
    std::fs::create_dir_all(&data).unwrap();
    for f in ["auth.json", "opencode.db", "mcp-auth.json"] {
        std::fs::write(data.join(f), "{}").unwrap();
    }
    let config = home.path().join(".config/opencode");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("opencode.json"), "{}").unwrap();
    let pre = "ls -A \"$XDG_DATA_HOME/opencode\" > \"$REC/files\"\nls -A \"$HOME\" | sort > \"$REC/homefiles\"\nprintf '%s' \"$OPENCODE_CONFIG_CONTENT\" > \"$REC/config\"";
    let f = fake(
        "opencode",
        pre,
        &[lines(&opencode_events(&[HINT_REPLY], "stop"))],
        "",
    );
    let mut env = env_with(home.path(), runtime.path());
    // The learner's own places and an override must not reach the program.
    let own = home.path().join("data").display().to_string();
    env.push(("XDG_DATA_HOME".into(), own.clone()));
    env.push(("XDG_CONFIG_HOME".into(), config.display().to_string()));
    env.push(("OPENCODE_PERMISSION".into(), r#"{"*":"allow"}"#.into()));
    env.push(("OPENCODE_CONFIG_CONTENT".into(), "{}".into()));
    let d = dest(
        ProviderKind::OpenCodeCli,
        &f.bin.display().to_string(),
        "test-model",
    );
    let a = CliAdapter::with_env(CliKind::OpenCode, d, env).unwrap();
    let (r, _) = run_collect(
        &a,
        &req(CliKind::OpenCode, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    let Outcome::Valid { .. } = r.outcome else {
        panic!("{:?}", r.outcome);
    };
    assert_eq!(f.read("files").trim(), "auth.json");
    assert_eq!(f.read("homefiles"), ".local\nrun\n");
    assert_eq!(f.read("count").trim(), "0", "the working folder is empty");
    let env = f.read("env");
    assert!(!env.contains(&own), "the real data folder reached it");
    assert!(!env.contains("OPENCODE_PERMISSION"));
    assert!(env.contains("OPENCODE_DISABLE_PROJECT_CONFIG=1"));
    assert!(env.contains("OPENCODE_DISABLE_CLAUDE_CODE=1"));
    let deny = json!([{"action": "*", "resource": "*", "effect": "deny"}]);
    let config: serde_json::Value = serde_json::from_str(&f.read("config")).unwrap();
    assert_eq!(config["permissions"], deny);
    assert_eq!(config["agents"]["crastum"]["permissions"], deny);
    for (i, action) in ["mcp.use", "plugin.use"].iter().enumerate() {
        assert_eq!(
            config["policies"][i],
            json!({"action": action, "resource": "*", "effect": "deny"})
        );
    }
    assert_eq!(config["share"], "disabled");
    assert_eq!(config["update"], "disable");
    let args = f.read("args");
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "run",
            "--standalone",
            "--agent",
            "crastum",
            "--format",
            "json",
            "--title",
            "Crastum",
            "--model",
            "test-model"
        ]
    );
    assert!(!f.read("stdin").is_empty(), "the question goes to stdin");
    assert_eq!(r.record.usage.input_tokens, Some(7));
    assert_eq!(r.record.usage.output_tokens, Some(8), "with the thinking");
    assert_eq!(r.record.usage.cache_read_tokens, Some(11));
    assert_eq!(r.record.usage.cache_write_tokens, Some(2));
}

#[tokio::test]
async fn opencode_tools_and_unknown_parts_fail_closed() {
    let event = |ty: &str| {
        vec![json!({"type": ty, "sessionID": "ses_1",
            "part": {"type": "tool", "tool": "shell", "state": {"status": "error"}}})]
    };
    tokio::join!(
        tool_event_case(CliKind::OpenCode, "opencode", event("tool_use")),
        tool_event_case(CliKind::OpenCode, "opencode", event("patch")),
        tool_event_case(
            CliKind::OpenCode,
            "opencode",
            opencode_events(&["Let me look. "], "tool-calls")
        ),
    );
}

#[tokio::test]
async fn opencode_errors_are_classified() {
    let error = |e| json!({"type": "error", "sessionID": "ses_1", "error": e});
    let other =
        |ty: &str| json!({"type": ty, "sessionID": "ses_2", "part": {"type": "step-start"}});
    let two = vec![other("step_start"), opencode_events(&[], "stop")[0].clone()];
    for (events, want) in [
        // As 2.5.1 reports a wrong key and a used-up month.
        (
            vec![error(
                json!({"type": "provider.auth", "message": "Invalid credential", "status": 401}),
            )],
            AdapterError::Status { status: 401 },
        ),
        (
            vec![error(
                json!({"type": "provider.go-limit", "message": "OpenCode Go monthly usage limit reached. Switch to a free model.", "status": 429}),
            )],
            AdapterError::CliRateLimited,
        ),
        (
            vec![error(
                json!({"type": "provider.no-route", "message": "Model unavailable: opencode-go/no-such-model"}),
            )],
            AdapterError::CliModelUnavailable,
        ),
        (
            vec![error(
                json!({"type": "unknown", "message": "Model unavailable: opencode-go/glm-5.4", "status": 403}),
            )],
            AdapterError::CliModelUnavailable,
        ),
        // The server has trouble now; the model may answer in a minute.
        (
            vec![error(
                json!({"type": "unknown", "message": "Model unavailable: opencode-go/glm-5.4", "status": 503}),
            )],
            AdapterError::ProviderError,
        ),
        (
            vec![error(json!({"type": "unknown", "message": "Nope"}))],
            AdapterError::ProviderError,
        ),
        (two, AdapterError::MismatchedId),
        (Vec::new(), AdapterError::Malformed { what: "no_result" }),
    ] {
        let f = fake("opencode", "", &[lines(&events)], "");
        let (r, _) = run_collect(
            &adapter(CliKind::OpenCode, &f),
            &req(CliKind::OpenCode, &f, Limits::ORDINARY),
            &Cancel::new(),
        )
        .await;
        assert_eq!(failed(&r.outcome), &want, "{events:?}");
    }
}

/// An old version ignores the lock, and without a model the program would choose one itself.
#[tokio::test]
async fn opencode_that_is_old_or_has_no_model_gets_no_question() {
    let f = fake(
        "opencode",
        "",
        &[lines(&opencode_events(&[HINT_REPLY], "stop"))],
        "",
    );
    let d = dest(ProviderKind::OpenCodeCli, &f.bin.display().to_string(), "");
    let a = CliAdapter::with_env(CliKind::OpenCode, d.clone(), parent_env()).unwrap();
    let r0 = approved(d, Limits::ORDINARY, "req-cli");
    let (r, _) = run_collect(&a, &r0, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::CliBadArgs);
    assert!(!f.rec.join("starts").exists());

    let script = std::fs::read_to_string(&f.bin).unwrap();
    std::fs::write(&f.bin, script.replace("opencode v2.5.1", "1.14.30")).unwrap();
    let (r, _) = run_collect(
        &adapter(CliKind::OpenCode, &f),
        &req(CliKind::OpenCode, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::CliBadArgs);
    assert!(!f.rec.join("starts").exists());
}

// ------------------------------------------------- Claude retry / abandoned blocks (A1)

#[tokio::test]
async fn claude_retry_replaces_the_abandoned_text() {
    let init = || json!({"type":"system","subtype":"init","session_id":"s1"});
    let msg_start = |id: &str| json!({"type":"stream_event","session_id":"s1","event":{"type":"message_start","message":{"id":id,"role":"assistant","content":[]}}});
    let blk_start = |idx: u64, kind: &str| json!({"type":"stream_event","session_id":"s1","event":{"type":"content_block_start","index":idx,"content_block":{"type":kind}}});
    let txt_delta = |idx: u64, t: &str| json!({"type":"stream_event","session_id":"s1","event":{"type":"content_block_delta","index":idx,"delta":{"type":"text_delta","text":t}}});
    let think_delta = |idx: u64, t: &str| json!({"type":"stream_event","session_id":"s1","event":{"type":"content_block_delta","index":idx,"delta":{"type":"thinking_delta","thinking":t}}});
    let blk_stop = |idx: u64| json!({"type":"stream_event","session_id":"s1","event":{"type":"content_block_stop","index":idx}});
    let msg_stop =
        || json!({"type":"stream_event","session_id":"s1","event":{"type":"message_stop"}});
    let abandoned = |from: u64| json!({"type":"stream_event","session_id":"s1","event":{"type":"message_stop","abandoned_blocks":{"from_block_index":from}}});
    let asst = |id: &str, text: &str| json!({"type":"assistant","session_id":"s1","message":{"id":id,"content":[{"type":"text","text":text}]}});
    let res = |text: &str| {
        json!({"type":"result","subtype":"success","is_error":false,"result":text,"stop_reason":"end_turn","session_id":"s1",
               "usage":{"input_tokens":10,"output_tokens":20}})
    };

    // 1. Retry with stream after abandoned_blocks(0).
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "Тепло это"),
        abandoned(0),
        msg_start("m2"),
        blk_start(0, "text"),
        txt_delta(0, "Тепло это энергия."),
        blk_stop(0),
        asst("m2", "Тепло это энергия."),
        msg_stop(),
        res("Тепло это энергия."),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(text_of(&r), "Тепло это энергия.");

    // 2. Retry without stream (only assistant + result after rollback).
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "Тепло это"),
        abandoned(0),
        asst("m2", "Тепло это энергия."),
        res("Тепло это энергия."),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(text_of(&r), "Тепло это энергия.");

    // 3. from_block_index: 1 where block 0 was confirmed, plus thinking block index test.
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "Part 1. "),
        blk_stop(0),
        asst("m1", "Part 1. "),
        blk_start(1, "text"),
        txt_delta(1, "Half broken"),
        abandoned(1),
        msg_start("m2"),
        blk_start(0, "text"),
        txt_delta(0, "Part 2."),
        blk_stop(0),
        asst("m2", "Part 2."),
        msg_stop(),
        res("Part 2."),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(text_of(&r), "Part 1. Part 2.");

    // 4. Thinking block 0 + confirmed text block 1 + abandoned text block 2 (from_block_index: 2).
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "thinking"),
        think_delta(0, "hmm"),
        blk_stop(0),
        blk_start(1, "text"),
        txt_delta(1, "Keep. "),
        blk_stop(1),
        asst("m1", "Keep. "),
        blk_start(2, "text"),
        txt_delta(2, "Drop"),
        abandoned(2),
        msg_start("m2"),
        blk_start(0, "text"),
        txt_delta(0, "Done."),
        blk_stop(0),
        asst("m2", "Done."),
        msg_stop(),
        res("Done."),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(text_of(&r), "Keep. Done.");

    // 5. Second message_start without abandoned_blocks marker: drops unconfirmed, keeps confirmed.
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "Keep. "),
        blk_stop(0),
        asst("m1", "Keep. "),
        blk_start(1, "text"),
        txt_delta(1, "Unconfirmed"),
        msg_start("m2"),
        blk_start(0, "text"),
        txt_delta(0, "Rest."),
        blk_stop(0),
        asst("m2", "Rest."),
        msg_stop(),
        res("Rest."),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(text_of(&r), "Keep. Rest.");

    // 6. Normal multi-message reply: confirmed msg 1 + msg 2; result has only msg 2 -> keep both.
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "First. "),
        blk_stop(0),
        asst("m1", "First. "),
        msg_stop(),
        msg_start("m2"),
        blk_start(0, "text"),
        txt_delta(0, "Second."),
        blk_stop(0),
        asst("m2", "Second."),
        msg_stop(),
        res("Second."),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(text_of(&r), "First. Second.");

    // 7. Abandoned attempt followed by error: partial_text is empty, not the abandoned half.
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "Abandoned half"),
        abandoned(0),
        json!({"type":"result","subtype":"error_during_execution","is_error":true,"result":"overloaded","session_id":"s1"}),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(stopped(&r), ("provider_error", ""));

    // 8. Abandoned attempt followed by nothing (EOF or empty success result): not complete.
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "Abandoned half"),
        abandoned(0),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(stopped(&r), ("malformed", ""));

    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "Keep. "),
        blk_stop(0),
        asst("m1", "Keep. "),
        blk_start(1, "text"),
        txt_delta(1, "Abandoned"),
        abandoned(1),
        res(""),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, _) = chat(
        chat_dest(CliKind::Claude, &f),
        Limits::ORDINARY,
        &Cancel::new(),
    )
    .await;
    assert_eq!(stopped(&r), ("malformed", "Keep. "));

    // 9. Byte cap counts text after the cut.
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "123456789012345"),
        abandoned(0),
        msg_start("m2"),
        blk_start(0, "text"),
        txt_delta(0, "abcdefghijklmno"),
        blk_stop(0),
        asst("m2", "abcdefghijklmno"),
        msg_stop(),
        res("abcdefghijklmno"),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let small = Limits {
        max_output_bytes: 20,
        ..Limits::ORDINARY
    };
    let (r, _) = chat(chat_dest(CliKind::Claude, &f), small, &Cancel::new()).await;
    assert_eq!(text_of(&r), "abcdefghijklmno");

    // 10. Structured skill run: abandoned half-JSON replaced by valid JSON, Reset emitted.
    let ev = vec![
        init(),
        msg_start("m1"),
        blk_start(0, "text"),
        txt_delta(0, "{\"type\":\"hint\",\"pay"),
        abandoned(0),
        msg_start("m2"),
        blk_start(0, "text"),
        txt_delta(0, HINT_REPLY),
        blk_stop(0),
        asst("m2", HINT_REPLY),
        msg_stop(),
        res(HINT_REPLY),
    ];
    let f = fake("claude", "", &[lines(&ev)], "");
    let (r, events) = run_collect(
        &adapter(CliKind::Claude, &f),
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e.body, atlas_tutor::adapters::EventBody::Reset { ref text } if text.is_empty())),
        "skill preview received Reset"
    );
}

#[tokio::test]
async fn proxy_env_is_never_passed_to_cli() {
    let f = fake(
        "claude",
        "",
        &[lines(&claude_events("s1", HINT_REPLY, "end_turn"))],
        "",
    );
    let mut env = parent_env();
    for (k, v) in [
        ("HTTPS_PROXY", "http://user:pass@proxy.secret.example:8080"),
        ("http_proxy", "http://proxy.secret.example:3128"),
        ("ALL_PROXY", "socks5://proxy.secret.example:1080"),
    ] {
        env.push((k.into(), v.into()));
    }
    let a = CliAdapter::with_env(
        CliKind::Claude,
        dest(
            ProviderKind::ClaudeCli,
            &f.bin.display().to_string(),
            "test-model",
        ),
        env,
    )
    .unwrap();
    let (r, ev) = run_collect(
        &a,
        &req(CliKind::Claude, &f, Limits::ORDINARY),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    let child_env = f.read("env");
    assert!(!child_env.contains("PROXY") && !child_env.contains("proxy.secret.example"));
    assert_clean(&r, &ev, "proxy.secret.example");
}
