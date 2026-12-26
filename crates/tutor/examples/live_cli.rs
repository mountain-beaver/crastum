//! One live free chat question to the installed `claude` (D-34; never part of a gate).
//! Usage:
//!   `cargo run -p atlas-tutor --example live_cli`
//!   `cargo run -p atlas-tutor --example live_cli -- --record <dir>`
//!
//! Prints the reason code, sizes and the reply; the program's own sign-in is used and never
//! read. With `--record <dir>`, writes scrubbed stdout JSONL keeping only allowlisted fields
//! so session IDs, paths, emails and names are dropped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use atlas_tutor::adapters::{
    Cancel, CliAdapter, CliKind, chat_run, find_in_path, reported_model_id,
};
use atlas_tutor::chat::{ChatMode, prepare_free_chat};
use atlas_tutor::consent::{
    Approval, ApprovedRequest, Destination, Limits, Payload, ProviderKind, approve,
};
use atlas_tutor::policy::Activity;
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

fn parse_record_dir(args: &[String]) -> Option<PathBuf> {
    let mut it = args.iter().skip(1);
    while let Some(arg) = it.next() {
        if arg == "--record" {
            return it.next().map(PathBuf::from);
        }
        if let Some(rest) = arg.strip_prefix("--record=") {
            return Some(PathBuf::from(rest));
        }
    }
    None
}

fn copy_str(src: &Map<String, Value>, dst: &mut Map<String, Value>, key: &str) {
    if let Some(v) = src.get(key).and_then(Value::as_str) {
        dst.insert(key.to_owned(), Value::String(v.to_owned()));
    }
}

fn copy_u64(src: &Map<String, Value>, dst: &mut Map<String, Value>, key: &str) {
    if let Some(v) = src.get(key).and_then(Value::as_u64) {
        dst.insert(key.to_owned(), Value::from(v));
    }
}

fn copy_usage(src: &Value) -> Option<Value> {
    let obj = src.as_object()?;
    let mut out = Map::new();
    for k in [
        "input_tokens",
        "output_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
    ] {
        copy_u64(obj, &mut out, k);
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

fn placeholder_id(ids: &mut BTreeMap<String, String>, raw: &str) -> String {
    let next = ids.len() + 1;
    ids.entry(raw.to_owned())
        .or_insert_with(|| format!("msg-{next}"))
        .clone()
}

fn scrub_system(obj: &Map<String, Value>, out: &mut Map<String, Value>) {
    copy_str(obj, out, "subtype");
    if let Some(m) = obj
        .get("model")
        .and_then(Value::as_str)
        .and_then(reported_model_id)
    {
        out.insert("model".into(), json!(m));
    }
}

fn scrub_message_header(msg: &Map<String, Value>, ids: &mut BTreeMap<String, String>) -> Value {
    let mut out = Map::new();
    if let Some(id) = msg.get("id").and_then(Value::as_str) {
        out.insert("id".into(), json!(placeholder_id(ids, id)));
    }
    copy_str(msg, &mut out, "type");
    copy_str(msg, &mut out, "role");
    if let Some(m) = msg
        .get("model")
        .and_then(Value::as_str)
        .and_then(reported_model_id)
    {
        out.insert("model".into(), json!(m));
    }
    if let Some(u) = msg.get("usage").and_then(copy_usage) {
        out.insert("usage".into(), u);
    }
    Value::Object(out)
}

fn scrub_stream_event(
    obj: &Map<String, Value>,
    out: &mut Map<String, Value>,
    ids: &mut BTreeMap<String, String>,
) -> Option<()> {
    let ev = obj.get("event")?.as_object()?;
    let mut clean = Map::new();
    copy_str(ev, &mut clean, "type");
    copy_u64(ev, &mut clean, "index");
    // Claude Code 2.1.354 puts the mark beside `event`, not in it.
    if let Some(ab) = obj.get("abandoned_blocks").and_then(Value::as_object) {
        let mut ab_out = Map::new();
        copy_u64(ab, &mut ab_out, "from_block_index");
        out.insert("abandoned_blocks".into(), Value::Object(ab_out));
    }
    if let Some(msg) = ev.get("message").and_then(Value::as_object) {
        clean.insert("message".into(), scrub_message_header(msg, ids));
    }
    if let Some(cb) = ev.get("content_block").and_then(Value::as_object) {
        let mut cb_out = Map::new();
        copy_str(cb, &mut cb_out, "type");
        if cb.get("type").and_then(Value::as_str) == Some("text") {
            copy_str(cb, &mut cb_out, "text");
        }
        clean.insert("content_block".into(), Value::Object(cb_out));
    }
    if let Some(delta) = ev.get("delta").and_then(Value::as_object) {
        let mut d_out = Map::new();
        copy_str(delta, &mut d_out, "type");
        copy_str(delta, &mut d_out, "text");
        if delta.get("type").and_then(Value::as_str) == Some("thinking_delta") {
            // Omit raw thinking text to avoid capturing stray identifiers.
            d_out.insert("thinking".into(), json!(""));
        }
        copy_str(delta, &mut d_out, "stop_reason");
        clean.insert("delta".into(), Value::Object(d_out));
    }
    if let Some(u) = ev.get("usage").and_then(copy_usage) {
        clean.insert("usage".into(), u);
    }
    out.insert("event".into(), Value::Object(clean));
    Some(())
}

fn scrub_assistant(
    obj: &Map<String, Value>,
    out: &mut Map<String, Value>,
    ids: &mut BTreeMap<String, String>,
) -> Option<()> {
    let msg = obj.get("message")?.as_object()?;
    // An error text may name the account or the request: only its class is kept.
    let failed = obj.get("error").is_some_and(Value::is_string);
    copy_str(obj, out, "error");
    if let Some(e) = obj.get("is_api_error_message").and_then(Value::as_bool) {
        out.insert("is_api_error_message".into(), json!(e));
    }
    let mut m_out = Map::new();
    if let Some(id) = msg.get("id").and_then(Value::as_str) {
        m_out.insert("id".into(), json!(placeholder_id(ids, id)));
    }
    if let Some(blocks) = msg.get("content").and_then(Value::as_array) {
        let clean_blocks: Vec<Value> = blocks
            .iter()
            .filter_map(|b| {
                let b = b.as_object()?;
                let btype = b.get("type")?.as_str()?;
                let mut b_out = Map::new();
                b_out.insert("type".into(), json!(btype));
                if btype == "text" && failed {
                    b_out.insert("text".into(), json!("[error text]"));
                } else if btype == "text" {
                    copy_str(b, &mut b_out, "text");
                }
                Some(Value::Object(b_out))
            })
            .collect();
        m_out.insert("content".into(), Value::Array(clean_blocks));
    }
    out.insert("message".into(), Value::Object(m_out));
    Some(())
}

fn scrub_result(obj: &Map<String, Value>, out: &mut Map<String, Value>) {
    copy_str(obj, out, "subtype");
    if let Some(e) = obj.get("is_error").and_then(Value::as_bool) {
        out.insert("is_error".into(), json!(e));
    }
    copy_str(obj, out, "stop_reason");
    if obj.get("is_error").and_then(Value::as_bool) == Some(false) {
        copy_str(obj, out, "result");
    } else {
        out.insert("result".into(), json!("[error text]"));
    }
    if let Some(u) = obj.get("usage").and_then(copy_usage) {
        out.insert("usage".into(), u);
    }
}

/// Scrubs one stdout JSONL line by allowlist: drops all unknown event types and fields,
/// replaces session and message IDs with deterministic placeholders, and validates model IDs.
fn scrub_line(line: &str, ids: &mut BTreeMap<String, String>) -> Option<String> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    let obj = v.as_object()?;
    let ty = obj.get("type")?.as_str()?;
    let mut out = Map::new();
    out.insert("type".into(), json!(ty));
    if obj.get("session_id").is_some() {
        out.insert("session_id".into(), json!("session-redacted"));
    }
    match ty {
        "system" => scrub_system(obj, &mut out),
        "stream_event" => scrub_stream_event(obj, &mut out, ids)?,
        "assistant" => scrub_assistant(obj, &mut out, ids)?,
        "result" => scrub_result(obj, &mut out),
        _ => return None,
    }
    serde_json::to_string(&Value::Object(out)).ok()
}

async fn record_run(
    program: &Path,
    adapter: &CliAdapter,
    req: &ApprovedRequest,
    dir: &Path,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let root = tempfile::tempdir()?;
    let work = root.path().join("work");
    std::fs::create_dir(&work)?;
    let system_file = root.path().join("system-prompt.txt");
    std::fs::write(&system_file, &req.payload().system)?;
    let mut child = Command::new(program)
        .args(adapter.args(req, &system_file))
        .env_clear()
        .envs(adapter.child_env(&work))
        .current_dir(&work)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(adapter.stdin_text(req).as_bytes()).await;
        let _ = stdin.shutdown().await;
    }
    let stdout = child.stdout.take().expect("piped stdout");
    let mut lines = BufReader::new(stdout).lines();
    let mut ids = BTreeMap::new();
    let mut kept = String::new();
    while let Some(line) = lines.next_line().await? {
        if let Some(clean) = scrub_line(&line, &mut ids) {
            kept.push_str(&clean);
            kept.push('\n');
        }
    }
    let _ = child.wait().await;
    let out_path = dir.join("claude-recorded.jsonl");
    std::fs::write(&out_path, kept)?;
    Ok(out_path)
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let record_dir = parse_record_dir(&args);
    let env: Vec<(String, String)> = std::env::vars().collect();
    let Some(program) = find_in_path("claude", &env) else {
        println!("claude: not installed");
        return;
    };
    let dest = Destination {
        provider: ProviderKind::ClaudeCli,
        endpoint: program.display().to_string(),
        model: "haiku".into(),
        args: Vec::new(),
        effort: None,
    };
    let payload = Payload {
        system: "You are a tutor. Answer in the learner's language, in Markdown, in two short sentences.".into(),
        user: "Почему 2 + 2 = 4?".into(),
    };
    let prepared = prepare_free_chat(
        "live-chat",
        "t-live",
        ChatMode::Explain,
        Activity::Browsing,
        dest.clone(),
        Limits::ORDINARY,
        payload,
    )
    .expect("a valid request");
    let digest = prepared.digest().to_string();
    let req = approve(prepared, &Approval { digest }).expect("approval of its own digest");
    let adapter = CliAdapter::new(CliKind::Claude, dest).expect("a valid destination");
    if let Some(dir) = record_dir {
        match record_run(&program, &adapter, &req, &dir).await {
            Ok(path) => println!("recorded: {}", path.display()),
            Err(e) => eprintln!("record failed: {e}"),
        }
        return;
    }
    let mut pieces = 0usize;
    let run = chat_run(&adapter, &req, &Cancel::new(), &mut |_| pieces += 1).await;
    println!("code: {} · pieces: {pieces}", run.outcome.code());
    println!("{:?}", run.outcome);
    println!("{:?}", run.record);
}
