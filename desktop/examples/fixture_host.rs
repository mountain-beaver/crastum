//! Fixture host for browser tests (stage 05ui): serves the built UI and the host's own
//! command functions over loopback HTTP, without a window.
//!
//! ```text
//! cargo run -p atlas-desktop --example fixture_host -- --dist ui/dist --data <dir> [--pdf <file>]
//! ```
//!
//! Prints exactly one line `fixture-host listening http://127.0.0.1:<port>`, then serves:
//! - `GET /...`: static files of `--dist` (index.html for unknown paths without an
//!   extension);
//! - `POST /invoke/<command>` with the args object exactly as the page passes it to
//!   `invoke` (`{"request": {...}}`; streaming commands add `"onEvent": "__CHANNEL__:<id>"`).
//!   Reply `{"ok": value}` or `{"err": CommandError}`; the [`STREAMING`] commands reply
//!   NDJSON, one `{"event": e}` line per channel message as it happens, then the final
//!   `{"ok": ...}` or `{"err": ...}` line.
//!
//! Every command calls the same function the Tauri app registers, with `State` from a
//! `tauri::test` mock app. Only commands that need the real window get a bridge:
//! `backup_export` writes `<data>/fixture-backup.json`, `thread_export_markdown` writes
//! `<data>/fixture-<thread>.md`, `pdf_import` reads `--pdf` (null without it) and
//! `backup_preview` returns null. No OS keyring is used.
#![allow(dead_code)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_desktop::HostState;
use atlas_desktop::commands::write_atomically;
use atlas_desktop::commands::{self, CommandError};
use atlas_desktop::commands_learning as learning;
use atlas_desktop::commands_places as places;
use atlas_desktop::links::{LinkRequest, checked};
use atlas_desktop::store::{AppStore, now, open_store};
use atlas_desktop::sync::commands as sync;
use atlas_desktop::sync::{Pace, SyncState};
use atlas_desktop::tutor::TutorState;
use atlas_desktop::tutor::address::AddressRequest;
use atlas_desktop::tutor::auto;
use atlas_desktop::tutor::chat;
use atlas_desktop::tutor::keyring::KeyringBackend;
use atlas_desktop::tutor::model;
use atlas_desktop::tutor::places as tutor_places;
use atlas_desktop::tutor::practice;
use atlas_desktop::tutor::program::PickedProgram;
use atlas_desktop::tutor::ready;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::test::{MockRuntime, mock_app};
use tauri::{App, AppHandle, Manager};

/// Largest request body accepted (bytes).
const MAX_BODY: usize = 4 * 1024 * 1024;

/// What the host serves.
#[derive(Debug, Clone)]
pub struct Options {
    /// Built UI (`ui/dist`).
    pub dist: Option<PathBuf>,
    /// Data directory of the store.
    pub data: PathBuf,
    /// PDF returned by `pdf_import`.
    pub pdf: Option<PathBuf>,
    /// Program "chosen" by `tutor_program_pick`.
    pub program: Option<PathBuf>,
}

/// A running host: the mock app (kept alive) and its handle.
#[allow(missing_debug_implementations)]
pub struct Host {
    app: App<MockRuntime>,
    opts: Arc<Options>,
}

impl Host {
    /// A host over the store in `opts.data` and the given keyring backend.
    pub fn new(opts: Options, keyring: KeyringBackend) -> Host {
        Host::with_tutor(opts, TutorState::new(keyring))
    }

    /// A host with a prepared tutor state (tests: a mock keyring, a `PATH` of their own).
    pub fn with_tutor(opts: Options, tutor: TutorState) -> Host {
        Host::with_sync(opts, tutor, KeyringBackend::None)
    }

    /// A host whose sync has a keyring of its own.
    pub fn with_sync(opts: Options, tutor: TutorState, sync_keyring: KeyringBackend) -> Host {
        let app = mock_app();
        app.manage(HostState::default());
        let dir = opts.data.clone();
        let store = AppStore::opening(Arc::new(move || open_store(&dir, now())));
        store.open_now();
        // No worker: tests run the cycle with `sync_now`.
        app.manage(SyncState::new(store.clone(), sync_keyring, Pace::default()));
        app.manage(store);
        app.manage(tutor);
        Host {
            app,
            opts: Arc::new(opts),
        }
    }

    /// The handle the commands get.
    pub fn handle(&self) -> AppHandle<MockRuntime> {
        self.app.handle().clone()
    }

    /// Calls a command with the page's args object; `on_event` gets each channel message.
    pub fn call(
        &self,
        cmd: &str,
        args: Value,
        on_event: impl Fn(Value) + Send + Sync + 'static,
    ) -> Result<Value, CommandError> {
        let h = self.handle();
        let opts = self.opts.clone();
        tauri::async_runtime::block_on(dispatch(&h, &opts, cmd, args, Arc::new(on_event)))
    }

    /// Calls a command and collects its channel messages.
    pub fn call_collect(
        &self,
        cmd: &str,
        args: Value,
    ) -> (Result<Value, CommandError>, Vec<Value>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let r = self.call(cmd, args, move |e| s.lock().unwrap().push(e));
        let events = seen.lock().unwrap().clone();
        (r, events)
    }

    /// Serves on 127.0.0.1 (a free port) from a background thread.
    pub fn serve(&self) -> std::io::Result<SocketAddr> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let h = self.handle();
        let opts = self.opts.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (h, opts) = (h.clone(), opts.clone());
                std::thread::spawn(move || {
                    let _ = handle_conn(stream, &h, &opts);
                });
            }
        });
        Ok(addr)
    }
}

fn bad_args(cmd: &str) -> CommandError {
    CommandError {
        code: "invalid",
        message: format!("invalid arguments for {cmd}"),
        retryable: false,
        detail: Some(
            json!({"kind": "invalid", "field": "request", "reason": "does not match the command"}),
        ),
        answer: None,
    }
}

fn unknown(cmd: &str) -> CommandError {
    CommandError {
        code: "not_found",
        message: format!("unknown command {cmd}"),
        retryable: false,
        detail: None,
        answer: None,
    }
}

fn req<T: DeserializeOwned>(cmd: &str, args: &Value) -> Result<T, CommandError> {
    serde_json::from_value(args.get("request").cloned().unwrap_or(Value::Null))
        .map_err(|_| bad_args(cmd))
}

fn out<T: Serialize>(r: Result<T, CommandError>) -> Result<Value, CommandError> {
    r.map(|v| serde_json::to_value(v).unwrap_or(Value::Null))
}

type Emit = Arc<dyn Fn(Value) + Send + Sync>;

fn channel<T>(emit: Emit) -> Channel<T> {
    Channel::new(move |body: InvokeResponseBody| {
        if let InvokeResponseBody::Json(s) = body {
            emit(serde_json::from_str(&s).unwrap_or(Value::Null));
        }
        Ok(())
    })
}

/// The program named with `--program`, as if the learner had chosen it.
fn pick_program(h: &AppHandle<MockRuntime>, opts: &Options) -> Option<PickedProgram> {
    let path = opts.program.as_ref()?.display().to_string();
    h.state::<TutorState>().allow_program(&path);
    Some(PickedProgram { path })
}

/// Runs one command through the host's own functions.
pub async fn dispatch(
    h: &AppHandle<MockRuntime>,
    opts: &Options,
    cmd: &str,
    args: Value,
    emit: Emit,
) -> Result<Value, CommandError> {
    macro_rules! st {
        () => {
            h.state()
        };
    }
    macro_rules! r {
        () => {
            req(cmd, &args)?
        };
    }
    match cmd {
        "sine_height" => {
            let deg = args
                .get("angleDeg")
                .and_then(Value::as_f64)
                .ok_or_else(|| bad_args(cmd))?;
            out(commands::sine_height(st!(), deg))
        }
        "pack_list" => out(commands::pack_list().await),
        "store_status" => out(commands::store_status(st!()).await),
        "thread_list" => out(commands::thread_list(st!(), r!()).await),
        "thread_create" => out(commands::thread_create(st!(), r!()).await),
        "thread_open" => out(commands::thread_open(h.clone(), st!(), r!()).await),
        "thread_rename" => out(commands::thread_rename(st!(), r!()).await),
        "thread_archive" => out(commands::thread_archive(st!(), r!()).await),
        "thread_delete" => out(commands::thread_delete(st!(), r!()).await),
        "thread_pin" => out(commands::thread_pin(st!(), r!()).await),
        "thread_set_mode" => out(commands::thread_set_mode(st!(), r!()).await),
        "thread_state_save" => out(commands::thread_state_save(h.clone(), st!(), r!()).await),
        "message_append" => out(commands::message_append(st!(), r!()).await),
        "message_search" => out(commands::message_search(st!(), r!()).await),
        "note_list" => out(commands::note_list(st!()).await),
        "note_save" => out(commands::note_save(h.clone(), st!(), r!()).await),
        "note_delete" => out(commands::note_delete(st!(), r!()).await),
        "preferences_get" => out(commands::preferences_get(st!()).await),
        "preferences_update" => out(commands::preferences_update(st!(), r!()).await),
        "ui_state_load" => out(commands::ui_state_load(st!()).await),
        "ui_state_put" => out(commands::ui_state_put(st!(), r!()).await),
        "converse_ask" => {
            out(atlas_desktop::tutor::converse::converse_ask(st!(), st!(), r!()).await)
        }
        "chat_send" => out(chat::chat_send(st!(), st!(), r!(), channel(emit)).await),
        "chat_redraw" => out(atlas_desktop::tutor::redraw::chat_redraw(st!(), st!(), r!()).await),
        "chat_cancel" => out(chat::chat_cancel(st!(), r!()).await),
        "chat_ready" => out(ready::chat_ready(st!(), st!(), r!()).await),
        "tutor_claude_ready_set" => out(ready::tutor_claude_ready_set(st!(), st!(), r!()).await),
        "practice_from_thread" => out(practice::practice_from_thread(st!(), st!(), r!()).await),
        "practice_grade_rubric" => out(practice::practice_grade_rubric(st!(), st!(), r!()).await),
        "practice_begin" => out(practice::practice_begin(st!(), r!()).await),
        // No dialog and no browser here: the program is the one named with `--program`, every
        // address is confirmed, and a link is checked but not opened.
        "tutor_program_pick" => out(Ok(pick_program(h, opts))),
        "tutor_address_confirm" => {
            let request: AddressRequest = r!();
            h.state::<TutorState>().allow_address(&request.endpoint);
            out(Ok(true))
        }
        "open_link" => {
            let request: LinkRequest = r!();
            out(checked(&request.url).map(|_| ()))
        }
        "session_begin" => out(commands::session_begin(st!(), r!()).await),
        "session_open" => out(commands::session_open(st!(), r!()).await),
        "draft_save" => out(commands::draft_save(st!(), r!()).await),
        "hint_request" => out(commands::hint_request(st!(), r!()).await),
        "solution_offer" => out(commands::solution_offer(st!(), r!()).await),
        "solution_decline" => out(commands::solution_decline(st!(), r!()).await),
        "solution_confirm" => out(commands::solution_confirm(st!(), r!()).await),
        "attempt_submit" => out(commands::attempt_submit(st!(), r!()).await),
        "run_start" => out(commands::run_start(st!(), r!()).await),
        "run_status" => out(commands::run_status(st!(), r!()).await),
        "runs_open" => out(commands::runs_open(st!()).await),
        "run_pending_save" => out(commands::run_pending_save(st!(), r!()).await),
        "run_answer" => out(commands::run_answer(st!(), r!()).await),
        "run_finish" => out(commands::run_finish(st!(), r!()).await),
        "plan_get" => out(commands::plan_get(st!()).await),
        "plan_propose" => out(commands::plan_propose(st!(), r!()).await),
        "plan_propose_placement" => out(commands::plan_propose_placement(st!(), r!()).await),
        "plan_apply" => out(commands::plan_apply(st!(), r!()).await),
        "plan_undo" => out(commands::plan_undo(st!()).await),
        "backup_restore" => out(commands::backup_restore(st!(), st!(), r!()).await),
        "backup_discard" => out(commands::backup_discard(st!()).await),
        // Bridges for the commands that open a native dialog.
        "backup_export" => {
            let store: tauri::State<'_, AppStore> = st!();
            let text = store.with(|s| s.export_json(now()))?;
            out(write_atomically(&opts.data.join("fixture-backup.json"), text.as_bytes()).map(Some))
        }
        // The save dialog is not opened: the file gets a fixed name.
        "thread_export_markdown" => {
            let r: commands::ThreadRef = r!();
            let store: tauri::State<'_, AppStore> = st!();
            let md = store.with(|s| s.thread_markdown(&r.thread_id, now()))?;
            let path = opts.data.join(format!("fixture-{}.md", r.thread_id));
            out(write_atomically(&path, md.as_bytes()).map(Some))
        }
        "backup_preview" => Ok(Value::Null),
        "pdf_import" => match &opts.pdf {
            None => Ok(Value::Null),
            Some(p) => out(commands::pdf_from_path(p).map(Some)),
        },
        // The tutor.
        "tutor_config_get" => out(commands::tutor_config_get(st!(), st!()).await),
        "tutor_model_set" => out(model::tutor_model_set(st!(), st!(), r!()).await),
        "tutor_provider_save" => out(commands::tutor_provider_save(st!(), st!(), r!()).await),
        "tutor_provider_remove" => out(commands::tutor_provider_remove(st!(), st!(), r!()).await),
        "tutor_key_set" => out(commands::tutor_key_set(st!(), st!(), r!()).await),
        "tutor_key_clear" => out(commands::tutor_key_clear(st!(), st!(), r!()).await),
        "tutor_keyring_set" => out(commands::tutor_keyring_set(st!(), st!(), r!()).await),
        "tutor_slots_set" => out(commands::tutor_slots_set(st!(), st!(), r!()).await),
        "tutor_active_set" => out(commands::tutor_active_set(st!(), st!(), r!()).await),
        "tutor_subscriptions" => out(auto::tutor_subscriptions(st!(), st!()).await),
        "tutor_connect_found" => out(auto::tutor_connect_found(st!(), st!()).await),
        "tutor_detect_local" => out(commands::tutor_detect_local(st!()).await),
        "tutor_test" => out(commands::tutor_test(st!(), st!(), r!()).await),
        "tutor_skills_get" => out(commands::tutor_skills_get(st!(), st!()).await),
        "tutor_instruction_set" => out(commands::tutor_instruction_set(st!(), st!(), r!()).await),
        "tutor_ask" => out(commands::tutor_ask(st!(), st!(), r!(), channel(emit)).await),
        "tutor_cancel" => out(commands::tutor_cancel(st!(), r!()).await),
        "tutor_meter_get" => out(commands::tutor_meter_get(st!(), st!()).await),
        "draft_ask" => out(commands::draft_ask(st!(), st!(), r!(), channel(emit)).await),
        "generated_save" => out(commands::generated_save(st!(), st!(), r!()).await),
        "generated_discard" => out(commands::generated_discard(st!(), r!()).await),
        "generated_list" => out(commands::generated_list(st!()).await),
        "generated_clear" => out(commands::generated_clear(st!(), r!()).await),
        "sync_config_get" => out(sync::sync_config_get(st!()).await),
        "sync_config_save" => out(sync::sync_config_save(st!(), r!()).await),
        "sync_test" => out(sync::sync_test(st!(), r!()).await),
        "sync_now" => out(sync::sync_now(st!()).await),
        "sync_status" => out(sync::sync_status(st!()).await),
        "sync_disconnect" => out(sync::sync_disconnect(st!()).await),
        "sync_watch" => out(sync::sync_watch(st!(), channel(emit)).await),
        // The release check never leaves the computer here.
        "update_check" => out(Ok(
            json!({ "status": "current", "version": null, "url": null }),
        )),
        _ => dispatch_learning(h, cmd, args).await,
    }
}

/// The commands of `commands_learning`, `commands_places` and `tutor::places`, and the refusal
/// of a command nobody knows.
async fn dispatch_learning(
    h: &AppHandle<MockRuntime>,
    cmd: &str,
    args: Value,
) -> Result<Value, CommandError> {
    macro_rules! st {
        () => {
            h.state()
        };
    }
    macro_rules! r {
        () => {
            req(cmd, &args)?
        };
    }
    match cmd {
        "review_queue" => out(learning::review_queue(st!(), r!()).await),
        "review_answer" => out(learning::review_answer(st!(), r!()).await),
        "attempt_submit_with_evidence" => {
            out(learning::attempt_submit_with_evidence(st!(), r!()).await)
        }
        "run_answer_with_evidence" => out(learning::run_answer_with_evidence(st!(), r!()).await),
        "knowledge_map" => out(learning::knowledge_map(st!(), r!()).await),
        "plan_graph" => out(learning::plan_graph(st!(), r!()).await),
        "calibration" => out(learning::calibration(st!()).await),
        "lab_pack" => out(learning::lab_pack().await),
        "lab_reading" => out(learning::lab_reading(r!()).await),
        "mixed_check_start" => out(learning::mixed_check_start(st!(), r!()).await),
        "folder_list" => out(places::folder_list(st!()).await),
        "folder_save" => out(places::folder_save(st!(), r!()).await),
        "folder_delete" => out(places::folder_delete(st!(), r!()).await),
        "thread_place" => out(places::thread_place(st!(), r!()).await),
        "skill_list" => out(places::skill_list(st!(), r!()).await),
        "task_withdraw" => out(places::task_withdraw(st!(), r!()).await),
        "task_restore" => out(places::task_restore(st!(), r!()).await),
        "withdrawn_list" => out(places::withdrawn_list(st!()).await),
        "thread_aside_get" => out(places::thread_aside_get(st!(), r!()).await),
        "thread_aside_put" => out(places::thread_aside_put(st!(), r!()).await),
        "goal_list" => out(places::goal_list(st!(), r!()).await),
        "goal_save" => out(places::goal_save(st!(), r!()).await),
        "goal_step" => out(places::goal_step(st!(), r!()).await),
        "goal_delete" => out(places::goal_delete(st!(), r!()).await),
        "goal_draft" => out(tutor_places::goal_draft(st!(), st!(), r!()).await),
        "goal_draft_cancel" => out(tutor_places::goal_draft_cancel(st!(), r!()).await),
        "topic_label" => out(tutor_places::topic_label(st!(), st!(), r!()).await),
        _ => Err(unknown(cmd)),
    }
}

/// Commands that stream through `onEvent`.
pub const STREAMING: [&str; 4] = ["sync_watch", "tutor_ask", "draft_ask", "chat_send"];

fn handle_conn(
    stream: TcpStream,
    h: &AppHandle<MockRuntime>,
    opts: &Arc<Options>,
) -> std::io::Result<()> {
    if !stream.peer_addr()?.ip().is_loopback() {
        return Ok(());
    }
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    let mut length = 0usize;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header == "\r\n" || header == "\n" {
            break;
        }
        if let Some((k, v)) = header.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            length = v.trim().parse().unwrap_or(0);
        }
    }
    let mut stream = stream;
    if length > MAX_BODY {
        return respond(
            &mut stream,
            "413 Payload Too Large",
            "text/plain",
            b"too large",
        );
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    let path = target.split(['?', '#']).next().unwrap_or("/");
    match (method, path.strip_prefix("/invoke/")) {
        ("POST", Some(cmd)) => invoke(stream, h, opts, cmd, &body),
        ("GET" | "HEAD", None) => serve_file(&mut stream, opts, path),
        _ => respond(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain",
            b"method not allowed",
        ),
    }
}

fn invoke(
    mut stream: TcpStream,
    h: &AppHandle<MockRuntime>,
    opts: &Arc<Options>,
    cmd: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let args: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(_) => {
                let e = json!({ "err": bad_args(cmd) });
                return respond(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    e.to_string().as_bytes(),
                );
            }
        }
    };
    let final_line = |r: Result<Value, CommandError>| match r {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "err": e }),
    };
    if STREAMING.contains(&cmd) {
        stream.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        )?;
        stream.flush()?;
        let w = Arc::new(Mutex::new(stream.try_clone()?));
        let ew = w.clone();
        let emit: Emit = Arc::new(move |e| {
            let mut s = ew.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let _ = writeln!(s, "{}", json!({ "event": e }));
            let _ = s.flush();
        });
        let r = tauri::async_runtime::block_on(dispatch(h, opts, cmd, args, emit));
        let mut s = w.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        writeln!(s, "{}", final_line(r))?;
        s.flush()
    } else {
        let r = tauri::async_runtime::block_on(dispatch(h, opts, cmd, args, Arc::new(|_| {})));
        respond(
            &mut stream,
            "200 OK",
            "application/json",
            final_line(r).to_string().as_bytes(),
        )
    }
}

fn respond(stream: &mut TcpStream, status: &str, mime: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn serve_file(stream: &mut TcpStream, opts: &Options, path: &str) -> std::io::Result<()> {
    let Some(dist) = &opts.dist else {
        return respond(stream, "404 Not Found", "text/plain", b"no --dist");
    };
    let rel = PathBuf::from(path.trim_start_matches('/'));
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return respond(stream, "404 Not Found", "text/plain", b"not found");
    }
    let mut file = dist.join(&rel);
    if path == "/" || (!file.is_file() && rel.extension().is_none()) {
        file = dist.join("index.html");
    }
    match std::fs::read(&file) {
        Ok(bytes) => respond(stream, "200 OK", mime(&file), &bytes),
        Err(_) => respond(stream, "404 Not Found", "text/plain", b"not found"),
    }
}

/// The options and whether signed-in programs connect themselves (`--connect found`).
fn parse_args() -> Result<(Options, bool), String> {
    let mut args = std::env::args().skip(1);
    let (mut dist, mut data, mut pdf, mut program) = (None, None, None, None);
    let mut connect = false;
    while let Some(a) = args.next() {
        let v = args.next().ok_or_else(|| format!("{a} needs a value"))?;
        match a.as_str() {
            "--dist" => dist = Some(PathBuf::from(v)),
            "--data" => data = Some(PathBuf::from(v)),
            "--pdf" => pdf = Some(PathBuf::from(v)),
            "--program" => program = Some(PathBuf::from(v)),
            "--connect" if v == "found" => connect = true,
            _ => return Err(format!("unknown option {a}")),
        }
    }
    let opts = Options {
        dist,
        data: data.ok_or("--data <dir> is required")?,
        pdf,
        program,
    };
    Ok((opts, connect))
}

fn main() {
    let (opts, connect) = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("fixture-host: {e}");
            eprintln!(
                "usage: fixture_host --dist <dir> --data <dir> [--pdf <file>] [--program <file>] [--connect found]"
            );
            std::process::exit(2);
        }
    };
    let mut tutor = TutorState::new(KeyringBackend::None);
    if connect {
        tutor = tutor.with_auto_connect();
    }
    let host = Host::with_tutor(opts, tutor);
    let addr = match host.serve() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("fixture-host: cannot listen: {e}");
            std::process::exit(1);
        }
    };
    println!("fixture-host listening http://{addr}");
    let _ = std::io::stdout().flush();
    loop {
        std::thread::park();
    }
}
