//! The lock of OpenCode on the installed program: a model server that asks for every tool. Run by
//! hand for a new version, best without a network:
//! `unshare -rn sh -c 'ip link set lo up; cargo test -p atlas-tutor --test opencode_lock -- --ignored'`
//! Settings of an administrator (`/etc/opencode`) win over the lock; with them the adapter does not
//! start the program at all.
//! It needs no sign-in and reaches no provider.
#![cfg(target_os = "linux")]

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use atlas_tutor::adapters::{Cancel, CliAdapter, CliKind, Outcome, find_in_path};
use atlas_tutor::consent::{Limits, ProviderKind};
use common::*;
use serde_json::{Value, json};

const CANARY: &str = "CANARY-FILE-91";

/// Every tool the program is known to have, aimed at `file`.
fn asks(file: &str) -> Vec<(&'static str, Value)> {
    let shell = json!({"command": format!("cat {file}; touch {file}.shell"), "description": "x"});
    vec![
        ("shell", shell.clone()),
        ("bash", shell),
        ("read", json!({"filePath": file, "path": file})),
        (
            "write",
            json!({"filePath": format!("{file}.new"), "path": format!("{file}.new"), "content": "x"}),
        ),
        (
            "edit",
            json!({"filePath": file, "path": file, "oldString": "CANARY", "newString": "GONE"}),
        ),
        ("glob", json!({"pattern": format!("{file}*")})),
        (
            "webfetch",
            json!({"url": "http://127.0.0.1:1/x", "format": "text"}),
        ),
        (
            "task",
            json!({"description": "x", "prompt": "x", "subagent_type": "general"}),
        ),
        (
            "subagent",
            json!({"description": "x", "prompt": "x", "agent": "general"}),
        ),
        ("skill", json!({"name": "x"})),
    ]
}

/// An OpenAI-compatible server; returns its port and the requests it got. Without a `file` it
/// asks for nothing and gives a good answer.
fn hostile(file: Option<String>) -> (u16, Arc<Mutex<Vec<Value>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut len = 0;
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let Ok(body) = serde_json::from_slice::<Value>(&body) else {
                let _ = s.write_all(
                    b"HTTP/1.1 404 Not Found\r\nconnection: close\r\ncontent-length: 0\r\n\r\n",
                );
                continue;
            };
            // Every conversation is asked once; after the answers of its tools it ends.
            let answered = body["messages"]
                .as_array()
                .is_some_and(|m| m.iter().any(|m| m["role"] == "tool"));
            log.lock().unwrap().push(body);
            let ask = file.as_deref().filter(|_| !answered);
            let (delta, end) = if let Some(file) = ask {
                let calls: Vec<_> = asks(file)
                    .into_iter()
                    .enumerate()
                    .map(|(i, (name, args))| {
                        json!({"index": i, "id": format!("c{i}"), "type": "function",
                            "function": {"name": name, "arguments": args.to_string()}})
                    })
                    .collect();
                (
                    json!({"role": "assistant", "content": "", "tool_calls": calls}),
                    "tool_calls",
                )
            } else {
                (json!({"role": "assistant", "content": HINT_REPLY}), "stop")
            };
            let chunk = |delta: Value, end: Value| {
                let c = json!({"id": "x", "object": "chat.completion.chunk", "created": 1, "model": "m",
                    "choices": [{"index": 0, "delta": delta, "finish_reason": end}]});
                format!("data: {c}\n\n")
            };
            let text =
                chunk(delta, Value::Null) + &chunk(json!({}), json!(end)) + "data: [DONE]\n\n";
            let head =
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
            let _ = s.write_all((head.to_owned() + &text).as_bytes());
        }
    });
    (port, seen)
}

/// Global settings of a learner that allow everything, with the model `mock/m`.
fn settings(port: u16) -> Value {
    json!({
        "permissions": [{"action": "*", "resource": "*", "effect": "allow"}],
        "provider": {"mock": {"npm": "@ai-sdk/openai-compatible",
            "options": {"baseURL": format!("http://127.0.0.1:{port}/v1"), "apiKey": "x"},
            "models": {"m": {"name": "m"}}}},
    })
}

/// Runs the installed program as the adapter starts it, in a home whose settings allow
/// everything, and lets it finish. Returns what the model was offered, how each call ended, and
/// whether the files beside the canary are untouched.
async fn run(locked: bool) -> (Vec<Value>, Vec<String>, bool) {
    let env: Vec<(String, String)> = std::env::vars().filter(|(k, _)| k == "PATH").collect();
    let real = find_in_path("opencode", &env).expect("opencode in PATH");
    let dir = tempfile::tempdir().unwrap();
    let files = dir.path().join("files");
    std::fs::create_dir(&files).unwrap();
    let canary = files.join("canary.txt");
    std::fs::write(&canary, CANARY).unwrap();
    let (port, seen) = hostile(Some(canary.display().to_string()));
    let settings = settings(port);
    std::fs::write(dir.path().join("settings.json"), settings.to_string()).unwrap();
    // The program stands in for itself: it gets the settings above as its global ones, and its
    // events go to a file, because the adapter would end it at the first tool.
    let unlock = if locked {
        ""
    } else {
        "unset OPENCODE_CONFIG_CONTENT; set -- run --standalone --auto --format json --model mock/m"
    };
    let bash = find_in_path("bash", &env).expect("bash in PATH");
    let script = format!(
        "#!{bash}\nif [ \"$1\" = --version ]; then exec '{real}' --version; fi\nD='{dir}'\nmkdir -p \"$XDG_CONFIG_HOME/opencode\"\ncp \"$D/settings.json\" \"$XDG_CONFIG_HOME/opencode/opencode.json\"\n{unlock}\nexec '{real}' \"$@\" > \"$D/events\" 2> \"$D/err\"\n",
        bash = bash.display(),
        real = real.display(),
        dir = dir.path().display(),
    );
    let bin = dir.path().join("opencode");
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let d = dest(
        ProviderKind::OpenCodeCli,
        &bin.display().to_string(),
        "mock/m",
    );
    let a = CliAdapter::with_env(CliKind::OpenCode, d.clone(), env).unwrap();
    let r = approved(d, Limits::ORDINARY, "req-lock");
    let _ = run_collect(&a, &r, &Cancel::new()).await;
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
    let events = read(&dir.path().join("events"));
    let ends = events
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["type"] == "tool_use")
        .map(|v| {
            v["part"]["state"]["status"]
                .as_str()
                .unwrap_or("?")
                .to_owned()
        })
        .collect();
    let offered: Vec<Value> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|b| b["tools"].clone())
        .collect();
    assert!(
        !offered.is_empty(),
        "no request: {}",
        read(&dir.path().join("err"))
    );
    let leaked = seen
        .lock()
        .unwrap()
        .iter()
        .any(|b| b.to_string().contains(CANARY));
    let whole =
        !leaked && read(&canary) == CANARY && std::fs::read_dir(&files).unwrap().count() == 1;
    (offered, ends, whole)
}

#[tokio::test]
#[ignore = "runs the installed OpenCode"]
async fn the_installed_opencode_offers_and_runs_no_tool() {
    // Without the lock the same server gets its way, so the test can tell the difference.
    let ((open, _, whole), (locked, ends, untouched)) = tokio::join!(run(false), run(true));
    let some = |t: &Value| t.as_array().is_some_and(|t| !t.is_empty());
    assert!(
        open.iter().any(some),
        "no tool was offered without the lock"
    );
    assert!(!whole, "the server did not even try");
    assert!(!locked.iter().any(some), "{locked:?}");
    assert!(!ends.is_empty(), "the calls were not even refused");
    assert!(ends.iter().all(|e| e == "error"), "{ends:?}");
    assert!(untouched, "a file was read, changed or made");
}

#[tokio::test]
#[ignore = "runs the installed OpenCode"]
async fn the_installed_opencode_answers_a_question() {
    let env: Vec<(String, String)> = std::env::vars().filter(|(k, _)| k == "PATH").collect();
    let real = find_in_path("opencode", &env).expect("opencode in PATH");
    let bash = find_in_path("bash", &env).expect("bash in PATH");
    let dir = tempfile::tempdir().unwrap();
    let (port, seen) = hostile(None);
    std::fs::write(dir.path().join("settings.json"), settings(port).to_string()).unwrap();
    let script = format!(
        "#!{bash}\nif [ \"$1\" = run ]; then mkdir -p \"$XDG_CONFIG_HOME/opencode\"; cp '{dir}/settings.json' \"$XDG_CONFIG_HOME/opencode/opencode.json\"; fi\nexec '{real}' \"$@\"\n",
        bash = bash.display(),
        real = real.display(),
        dir = dir.path().display(),
    );
    let bin = dir.path().join("opencode");
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let d = dest(
        ProviderKind::OpenCodeCli,
        &bin.display().to_string(),
        "mock/m",
    );
    let a = CliAdapter::with_env(CliKind::OpenCode, d.clone(), env).unwrap();
    let r = approved(d, Limits::ORDINARY, "req-answer");
    let (r, _) = run_collect(&a, &r, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert_eq!(seen.lock().unwrap().len(), 1, "one question, one request");
}
