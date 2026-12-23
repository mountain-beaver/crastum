//! Shared by the host tests: the fixture host (the same file as the example), a loopback
//! model server and small helpers. Never the network.
#![allow(dead_code)]

#[path = "../../examples/fixture_host.rs"]
pub mod fixture_host;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_desktop::commands::CommandError;
use atlas_desktop::tutor::keyring::KeyringBackend;
use fixture_host::{Host, Options};
use serde_json::{Value, json};

/// The planted key. Tests assert it never appears; they never print it.
pub const CANARY: &str = "ATLAS-CANARY-KEY-7f3a9c";

/// A fresh directory under the target's temporary folder.
pub fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "{tag}-{}-{}-{nanos}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A host over `data` without a keyring.
pub fn host(data: &std::path::Path) -> Host {
    host_with(data, KeyringBackend::None, None)
}

/// A host with a keyring backend and an optional PDF for `pdf_import`.
pub fn host_with(data: &std::path::Path, keyring: KeyringBackend, pdf: Option<PathBuf>) -> Host {
    Host::new(
        Options {
            dist: None,
            data: data.to_path_buf(),
            pdf,
            program: None,
        },
        keyring,
    )
}

/// Calls `cmd` with `{ request }` (or no args when `request` is null).
pub fn call(h: &Host, cmd: &str, request: Value) -> Result<Value, CommandError> {
    let args = if request.is_null() {
        json!({})
    } else {
        json!({ "request": request })
    };
    h.call(cmd, args, |_| {})
}

/// Like [`call`], panicking on an error (only the code is shown).
pub fn ok(h: &Host, cmd: &str, request: Value) -> Value {
    match call(h, cmd, request) {
        Ok(v) => v,
        Err(e) => panic!("{cmd} failed with {} {:?}", e.code, e.detail),
    }
}

/// Like [`call`], expecting an error.
pub fn err(h: &Host, cmd: &str, request: Value) -> CommandError {
    match call(h, cmd, request) {
        Ok(_) => panic!("{cmd} unexpectedly succeeded"),
        Err(e) => e,
    }
}

/// A streaming call: the result and the channel messages in order.
pub fn stream(h: &Host, cmd: &str, request: Value) -> (Result<Value, CommandError>, Vec<Value>) {
    h.call_collect(
        cmd,
        json!({ "request": request, "onEvent": "__CHANNEL__:1" }),
    )
}

/// One reply of the model server.
#[derive(Debug, Clone)]
pub struct Reply {
    /// Status line tail, e.g. `200 OK`.
    pub status: &'static str,
    /// Content type.
    pub content_type: &'static str,
    /// Body pieces, flushed one by one.
    pub chunks: Vec<String>,
    /// Pause before each piece after the first.
    pub delay: Duration,
}

impl Reply {
    pub fn ok(content_type: &'static str, chunks: Vec<String>) -> Reply {
        Reply {
            status: "200 OK",
            content_type,
            chunks,
            delay: Duration::ZERO,
        }
    }
    pub fn status(status: &'static str) -> Reply {
        Reply {
            status,
            content_type: "application/json",
            chunks: vec![r#"{"error":{"message":"denied"}}"#.into()],
            delay: Duration::ZERO,
        }
    }
}

/// A loopback model server; `requests` keeps each raw request (head and body).
pub struct ModelServer {
    pub url: String,
    pub requests: Arc<Mutex<Vec<String>>>,
}

type Handler = dyn Fn(usize, &str) -> Reply + Send + Sync;

impl ModelServer {
    /// Serves `handler(n, raw_request)` for the n-th request (0-based).
    pub fn start(handler: impl Fn(usize, &str) -> Reply + Send + Sync + 'static) -> ModelServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        let handler: Arc<Handler> = Arc::new(handler);
        std::thread::spawn(move || {
            for (n, s) in listener.incoming().flatten().enumerate() {
                let (seen, handler) = (seen.clone(), handler.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(s.try_clone().unwrap());
                    let mut head = String::new();
                    let mut len = 0usize;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        if let Some(v) = line
                            .to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().to_owned())
                        {
                            len = v.parse().unwrap_or(0);
                        }
                        head.push_str(&line);
                        if line == "\r\n" {
                            break;
                        }
                    }
                    let mut body = vec![0u8; len];
                    if reader.read_exact(&mut body).is_err() {
                        return;
                    }
                    let raw = format!("{head}{}", String::from_utf8_lossy(&body));
                    seen.lock().unwrap().push(raw.clone());
                    let reply = handler(n, &raw);
                    let mut s = s;
                    let _ = write!(
                        s,
                        "HTTP/1.1 {}\r\nContent-Type: {}\r\nConnection: close\r\n\r\n",
                        reply.status, reply.content_type
                    );
                    for (i, c) in reply.chunks.iter().enumerate() {
                        if i > 0 && !reply.delay.is_zero() {
                            std::thread::sleep(reply.delay);
                        }
                        if s.write_all(c.as_bytes()).and_then(|_| s.flush()).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        ModelServer { url, requests }
    }

    /// Requests seen so far.
    pub fn seen(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

/// Model used with Ollama fixtures.
pub const OLLAMA_MODEL: &str = "qwen2.5:7b";

/// An Ollama `/api/chat` NDJSON stream of `text` in pieces of `piece` characters.
pub fn ollama_lines(text: &str, piece: usize) -> Vec<String> {
    let mut out: Vec<String> = text
        .chars()
        .collect::<Vec<_>>()
        .chunks(piece.max(1))
        .map(|c| {
            let p: String = c.iter().collect();
            format!(
                "{}\n",
                json!({"model": OLLAMA_MODEL, "message": {"role": "assistant", "content": p}, "done": false})
            )
        })
        .collect();
    out.push(format!(
        "{}\n",
        json!({"model": OLLAMA_MODEL, "message": {"role": "assistant", "content": ""}, "done": true, "done_reason": "stop", "prompt_eval_count": 120, "eval_count": 30})
    ));
    out
}

/// A valid hint for the built-in sine task `highest-point`.
pub const HINT_REPLY: &str = r#"{"type":"hint","payload":{"level":"attention","text":"Watch where the curve turns around before you read any value."},"references":["highest-point"]}"#;

/// Saves an Ollama profile `p-local` at `url` and binds it to the strong and cheap slots.
pub fn bind_ollama(h: &Host, url: &str) {
    ok(
        h,
        "tutor_provider_save",
        json!({"id": "p-local", "kind": "ollama", "label": "Local model", "endpoint": url, "model": OLLAMA_MODEL}),
    );
    ok(
        h,
        "tutor_slots_set",
        json!({"strong": "p-local", "cheap": "p-local"}),
    );
}

/// The revision of a built-in or stored pack.
pub fn pack_rev(h: &Host, pack_id: &str) -> u64 {
    ok(h, "pack_list", Value::Null)
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == pack_id)
        .and_then(|p| p["rev"].as_u64())
        .unwrap_or(1)
}

/// A lesson thread and a session on the sine task `highest-point` in `mode`.
pub fn sine_session(h: &Host, id: &str, mode: &str) -> String {
    let thread = format!("t-{id}");
    ok(
        h,
        "thread_create",
        json!({"id": thread, "subject": "math", "title": "Sine", "kind": "lesson", "topic": "sine"}),
    );
    let session = format!("s-{id}");
    ok(
        h,
        "session_begin",
        json!({"thread_id": thread, "session_id": session, "pack_id": "atlas.sine",
               "pack_rev": pack_rev(h, "atlas.sine"), "task_id": "highest-point", "mode": mode}),
    );
    session
}

/// A host with a prepared tutor state.
pub fn host_tutor(data: &std::path::Path, tutor: atlas_desktop::tutor::TutorState) -> Host {
    Host::with_tutor(
        Options {
            dist: None,
            data: data.to_path_buf(),
            pdf: None,
            program: None,
        },
        tutor,
    )
}

/// A folder with a fake `claude` program: it appends a line to `claude.ran` next to
/// itself and prints a version. Returns the folder.
pub fn fake_claude_dir(tag: &str) -> PathBuf {
    let dir = temp_dir(tag);
    fake_program(
        &dir,
        "claude",
        "#!/bin/sh\necho ran >> \"$0.ran\"\necho '2.1.0 (Claude Code)'\n",
    );
    dir
}

/// Writes an executable script `name` into `dir`. Returns its path.
pub fn fake_program(dir: &std::path::Path, name: &str, script: &str) -> String {
    let program = dir.join(name);
    std::fs::write(&program, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    program.display().to_string()
}

/// The learner confirmed this provider address in the host's dialog.
#[allow(dead_code)]
pub fn allow_address(h: &Host, endpoint: &str) {
    use tauri::Manager;
    h.handle()
        .state::<atlas_desktop::tutor::TutorState>()
        .allow_address(endpoint);
}

/// The learner chose this program in the open dialog.
#[allow(dead_code)]
pub fn allow_program(h: &Host, path: &str) {
    use tauri::Manager;
    h.handle()
        .state::<atlas_desktop::tutor::TutorState>()
        .allow_program(path);
}
