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
    AdapterError, Cancel, ChatOutcome, ChatRun, CliAdapter, CliKind, Outcome, chat_run,
    find_in_path,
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

/// A fake CLI that records its stdin, arguments, environment and working directory,
/// runs `pre`, then prints `parts` (raw bytes) with `between` run between them.
fn fake(name: &str, pre: &str, parts: &[Vec<u8>], between: &str) -> Fake {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let rec = dir.path().join("rec");
    std::fs::create_dir(&rec).unwrap();
    let bash = find_in_path("bash", &parent_env()).expect("bash in PATH");
    let mut script = format!(
        "#!{}\nREC='{}'\nD='{}'\ncat > \"$REC/stdin\"\nprintf '%s\\n' \"$@\" > \"$REC/args\"\nprev=\nfor a in \"$@\"; do if [ \"$prev\" = --system-prompt-file ]; then cat \"$a\" > \"$REC/system\"; echo \"$a\" > \"$REC/system_path\"; ls -l \"$a\" | cut -c1-10 > \"$REC/system_mode\"; fi; prev=\"$a\"; done\nenv > \"$REC/env\"\npwd > \"$REC/pwd\"\nls -A | wc -l > \"$REC/count\"\n{pre}\n",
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

fn gone(pid: u32) -> bool {
    // Without /proc (macOS) a missing file would pass for a dead process.
    if !cfg!(target_os = "linux") {
        return !std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
    }
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(_) => true,
        Ok(s) => s
            .rsplit(')')
            .next()
            .is_some_and(|r| r.trim_start().starts_with('Z')),
    }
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
    assert!(!Path::new(&system_path).exists(), "removed");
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
    assert!(!Path::new(&pwd).exists(), "temp dir removed");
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
        &[b"{\"type\":\"system\",\"session_id\":\"s1\"}\nWARNING: not json\n".to_vec()],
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
        !Path::new(ch.trim()).exists(),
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
    let payload = Payload {
        system: "You are a patient tutor.".into(),
        user: QUESTION.into(),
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
}

#[tokio::test]
async fn errors_inside_the_event_stream_are_classified() {
    let limit = "You've hit your usage limit.";
    let claude = json!({"type":"result","subtype":"success","is_error":true,"result":limit,"session_id":"s"});
    let gemini = json!({"type":"result","status":"error","error":{"type":"unknown","message":"API key not valid."}});
    let codex = json!({"type":"turn.failed","error":{"message":limit}});
    for (kind, event, code) in [
        (CliKind::Claude, claude, "cli_rate_limited"),
        (CliKind::Gemini, gemini, "cli_not_authenticated"),
        (CliKind::Codex, codex, "cli_rate_limited"),
    ] {
        let f = fake("tool", "", &[lines(&[event])], "");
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
