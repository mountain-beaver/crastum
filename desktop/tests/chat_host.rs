//! Host commands of the free chat (MVP v2) on the fixture host with a loopback model server
//! and a fake CLI: the three consent policies, live events, what is stored and metered,
//! cancelling, the lock during exams, and the thread commands of the sidebar.

// The fake programs are shell scripts.
#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};

const REPLY: &str = "**Счёт**: $2+2=4$.\n\n```atlas-visual\n{\"kind\":\"function_plot\",\"title\":\"P\",\"expr\":\"x^2\",\"x\":[-2,2]}\n```\nКонец.";

fn server(reply: &'static str) -> ModelServer {
    ModelServer::start(move |_, _| Reply::ok("application/x-ndjson", ollama_lines(reply, 5)))
}

/// A host with the thread `t-1` and a local model under `policy`.
fn chat_host(tag: &str, url: &str, policy: &str) -> Host {
    let h = host(&temp_dir(tag));
    thread(&h, "t-1");
    bind(&h, url, policy);
    h
}

fn thread(h: &Host, id: &str) {
    let own = json!({"id": id, "subject": "mine", "title": "Арифметика", "kind": "own"});
    ok(h, "thread_create", own);
}

fn bind(h: &Host, url: &str, policy: &str) {
    ok(
        h,
        "tutor_provider_save",
        json!({"id": "p-local", "kind": "ollama", "label": "Local model", "endpoint": url,
               "model": OLLAMA_MODEL, "consent_policy": policy}),
    );
}

fn message(id: &str, thread: &str, text: &str) -> Value {
    json!({"request_id": id, "thread_id": thread, "topic_title": "Арифметика", "mode": "explain",
           "ui_locale": "ru", "message": text})
}

fn send(h: &Host, id: &str, text: &str) -> (Value, Vec<Value>) {
    let (r, events) = stream(h, "chat_send", message(id, "t-1", text));
    (r.expect("chat_send"), events)
}

fn approve(h: &Host, id: &str, digest: &Value) -> (Value, Vec<Value>) {
    let request = json!({"request_id": id, "digest": digest});
    let (r, events) = stream(h, "chat_approve_and_send", request);
    (r.expect("chat_approve_and_send"), events)
}

fn messages(h: &Host, thread: &str) -> Vec<Value> {
    let d = ok(h, "thread_open", json!({"thread_id": thread}));
    d["messages"].as_array().unwrap().clone()
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|e| e["kind"].as_str().unwrap()).collect()
}

fn reason(e: &atlas_desktop::commands::CommandError) -> &str {
    let detail = e.detail.as_ref().and_then(|d| d.get("reason"));
    detail.and_then(Value::as_str).unwrap_or("")
}

#[test]
fn auto_streams_at_once_stores_both_messages_and_meters_the_request() {
    let model = server(REPLY);
    let h = chat_host("chat-auto", &model.url, "auto");
    let (r, events) = send(&h, "c-1", "Почему 2+2=4?");
    assert_eq!(
        (&r["route"], &r["code"]),
        (&json!("finished"), &json!("valid"))
    );
    assert_eq!(r["stored"], true);
    let kinds = kinds(&events);
    assert_eq!(kinds.last(), Some(&"done"));
    assert_eq!(kinds.iter().filter(|k| **k == "visual").count(), 1);
    assert!(kinds.iter().filter(|k| **k == "delta").count() > 3, "live");
    let text = "**Счёт**: $2+2=4$.\n\nКонец.";
    let done = events.last().unwrap();
    assert_eq!(done["text"], text);
    assert_eq!(done["provider_label"], "Local model");
    assert_eq!(done["context_summary"]["output_tokens"], 30);

    let stored = messages(&h, "t-1");
    assert_eq!(
        r["messages"],
        json!(stored),
        "the reply carries what is stored"
    );
    assert_eq!(stored.len(), 2);
    assert_eq!(
        (&stored[0]["id"], &stored[0]["body"]),
        (&json!("c-1.q"), &json!("Почему 2+2=4?"))
    );
    assert_eq!(
        (&stored[1]["body"], &stored[1]["status"]),
        (&json!(text), &json!("complete"))
    );
    let about = &stored[1]["attachment"];
    assert_eq!(about["visuals"], done["visuals"]);
    let label = format!("Local model · {OLLAMA_MODEL}");
    assert_eq!(about["model_label"], label);
    assert_eq!(
        about["visuals"][0]["block"]["points"]
            .as_array()
            .unwrap()
            .len(),
        201
    );
    assert_eq!(about["context_summary"], done["context_summary"]);

    let meter = ok(&h, "tutor_meter_get", Value::Null);
    assert_eq!(meter["recent"].as_array().unwrap().len(), 1);
    assert_eq!(meter["recent"][0]["code"], "valid");
    let sent = &model.seen()[0];
    assert!(sent.contains("Почему 2+2=4?") && sent.contains("free-chat/"));
    // The same request again is not a second question.
    let e = err(&h, "chat_send", message("c-1", "t-1", "Почему 2+2=4?"));
    assert_eq!(e.code, "conflict");
}

#[test]
fn topic_asks_once_per_thread_until_stop_sending() {
    let model = server("Да.");
    let h = chat_host("chat-topic", &model.url, "topic");
    let (r, events) = send(&h, "c-1", "first");
    assert_eq!(r["route"], "needs_consent");
    assert!(events.is_empty() && model.seen().is_empty(), "nothing sent");
    assert!(messages(&h, "t-1").is_empty(), "nothing stored");
    let (r, events) = approve(&h, "c-1", &r["preview"]["digest"]);
    assert_eq!(r["code"], "valid");
    assert_eq!(kinds(&events).last(), Some(&"done"));
    assert_eq!(send(&h, "c-2", "second").0["route"], "finished");
    // Another thread has no grant.
    thread(&h, "t-2");
    let (r, _) = stream(&h, "chat_send", message("c-3", "t-2", "elsewhere"));
    assert_eq!(r.unwrap()["route"], "needs_consent");
    ok(&h, "converse_stop_topic", Value::Null);
    assert_eq!(send(&h, "c-4", "third").0["route"], "needs_consent");
}

#[test]
fn a_new_destination_ends_the_topic_grant() {
    let (a, b) = (server("Да."), server("Да."));
    let h = chat_host("chat-moved", &a.url, "topic");
    let (r, _) = send(&h, "c-1", "first");
    approve(&h, "c-1", &r["preview"]["digest"]);
    bind(&h, &b.url, "topic");
    assert_eq!(send(&h, "c-2", "second").0["route"], "needs_consent");
    assert!(b.seen().is_empty());
}

#[test]
fn every_asks_each_time_and_takes_only_the_exact_digest() {
    let model = server("Да.");
    let h = chat_host("chat-every", &model.url, "every");
    let (r, _) = send(&h, "c-1", "first");
    let (r, _) = approve(&h, "c-1", &r["preview"]["digest"]);
    assert_eq!(r["code"], "valid");
    assert_eq!(send(&h, "c-2", "second").0["route"], "needs_consent");
    let e = err(
        &h,
        "chat_approve_and_send",
        json!({"request_id": "c-2", "digest": "0".repeat(64)}),
    );
    assert_eq!(reason(&e), "consent_digest_mismatch");
    // Declined: the prepared request is gone.
    let (r, _) = send(&h, "c-3", "third");
    ok(&h, "chat_cancel", json!({"request_id": "c-3"}));
    let digest = r["preview"]["digest"].clone();
    let e = err(
        &h,
        "chat_approve_and_send",
        json!({"request_id": "c-3", "digest": digest}),
    );
    assert_eq!(e.code, "not_found");
    assert_eq!(model.seen().len(), 1);
}

#[test]
fn a_profile_changed_after_the_preview_is_not_sent_to() {
    let (a, b) = (server("Да."), server("Да."));
    let h = chat_host("chat-swap", &a.url, "every");
    let (r, _) = send(&h, "c-1", "first");
    bind(&h, &b.url, "every");
    let request = json!({"request_id": "c-1", "digest": r["preview"]["digest"]});
    let e = err(&h, "chat_approve_and_send", request);
    assert_eq!(reason(&e), "consent_destination_changed");
    assert!(a.seen().is_empty() && b.seen().is_empty());
    assert!(messages(&h, "t-1").is_empty());
}

/// Sends `text`, cancels at the first delta, and returns the reply, the events and the time.
fn cancelled(h: Host, text: &str) -> (Host, Value, Vec<Value>, Duration) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let (sink, handle) = (events.clone(), h.handle());
    let started = Instant::now();
    let args = json!({"request": message("c-1", "t-1", text), "onEvent": "__CHANNEL__:1"});
    let r = h.call("chat_send", args, move |e| {
        if e["kind"] == "delta" {
            let handle = handle.clone();
            std::thread::spawn(move || {
                use tauri::Manager;
                let r = serde_json::from_value(json!({"request_id": "c-1"})).unwrap();
                tauri::async_runtime::block_on(atlas_desktop::tutor::chat::chat_cancel(
                    handle.state(),
                    r,
                ))
                .unwrap();
            });
        }
        sink.lock().unwrap().push(e);
    });
    let took = started.elapsed();
    let events = events.lock().unwrap().clone();
    (h, r.unwrap(), events, took)
}

fn assert_cancelled(h: &Host, r: &Value, events: &[Value], took: Duration) {
    assert!(took < Duration::from_secs(10), "{took:?}");
    assert_eq!(r["code"], "cancelled");
    let last = events.last().unwrap();
    assert_eq!(
        (&last["kind"], &last["code"]),
        (&json!("error"), &json!("cancelled"))
    );
    let stored = messages(h, "t-1");
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[1]["status"], "interrupted");
    assert_eq!(stored[1]["body"], last["partial_text"]);
    assert_eq!(stored[1]["attachment"]["code"], "cancelled");
    assert!(!stored[1]["body"].as_str().unwrap().is_empty());
}

#[test]
fn cancel_stops_an_http_stream_and_keeps_the_partial_text() {
    let model = ModelServer::start(|n, _| Reply {
        delay: if n == 0 {
            Duration::from_secs(20)
        } else {
            Duration::ZERO
        },
        ..Reply::ok("application/x-ndjson", ollama_lines("Начало и конец", 6))
    });
    let h = chat_host("chat-cancel", &model.url, "auto");
    let (h, r, events, took) = cancelled(h, "Почему?");
    assert_cancelled(&h, &r, &events, took);
    let meter = ok(&h, "tutor_meter_get", Value::Null);
    assert_eq!(meter["recent"][0]["code"], "cancelled");
    // Trying again adds the reply, not the question a second time.
    let (r, _) = send(&h, "c-2", "Почему?");
    assert_eq!(r["code"], "valid");
    let ids: Vec<Value> = messages(&h, "t-1")
        .iter()
        .map(|m| m["id"].clone())
        .collect();
    assert_eq!(ids, ["c-1.q", "c-1.a", "c-2.a"]);
}

#[test]
fn a_custom_cli_streams_and_is_killed_by_cancel() {
    let dir = temp_dir("chat-cli");
    let bin = dir.join("mytool");
    let script = format!(
        "#!/usr/bin/env bash\ncat >/dev/null\necho $$ >{0}/pid\necho 'Привет'\nsleep 60\necho late\n",
        dir.display()
    );
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let h = host(&temp_dir("chat-cli-host"));
    thread(&h, "t-1");
    allow_program(&h, &bin.display().to_string());
    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-cli", "kind": "custom_cli", "label": "My tool",
               "endpoint": bin.display().to_string(), "model": ""}),
    );
    let (h, r, events, took) = cancelled(h, "Привет?");
    assert_cancelled(&h, &r, &events, took);
    let pid = std::fs::read_to_string(dir.join("pid")).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).unwrap_or_default();
    assert!(
        stat.is_empty() || stat.contains(") Z "),
        "the process is gone"
    );
}

#[test]
fn a_provider_error_is_stored_with_its_code() {
    let model = ModelServer::start(|_, _| Reply::status("429 Too Many Requests"));
    let h = chat_host("chat-error", &model.url, "auto");
    let (r, events) = send(&h, "c-1", "Почему?");
    assert_eq!(r["code"], "http_rate_limited");
    assert_eq!(kinds(&events), ["error"]);
    assert_eq!(events[0]["detail_key"], "chat.error.http_rate_limited");
    let stored = messages(&h, "t-1");
    assert_eq!(stored[1]["attachment"]["code"], "http_rate_limited");
}

#[test]
fn a_thread_deleted_during_the_reply_stays_deleted() {
    let model = ModelServer::start(|_, _| Reply {
        delay: Duration::from_millis(100),
        ..Reply::ok("application/x-ndjson", ollama_lines("Начало и конец", 6))
    });
    let h = chat_host("chat-deleted", &model.url, "auto");
    let handle = h.handle();
    let once = std::sync::Once::new();
    let args = json!({"request": message("c-1", "t-1", "Почему?"), "onEvent": "__CHANNEL__:1"});
    let r = h
        .call("chat_send", args, move |_| {
            once.call_once(|| {
                use tauri::Manager;
                let store: tauri::State<'_, atlas_desktop::store::AppStore> = handle.state();
                let now = atlas_desktop::store::now();
                store.with(|s| s.thread_delete("t-1", now)).unwrap();
            });
        })
        .unwrap();
    assert_eq!((&r["code"], &r["stored"]), (&json!("valid"), &json!(false)));
    let list = ok(&h, "thread_list", json!({"include_archived": true}));
    assert_eq!(list, json!([]));
}

fn start_exam(h: &Host, run: &str, thread: Value) {
    ok(
        h,
        "run_start",
        json!({"run_id": run, "thread_id": thread, "kind": "exam", "pack_id": "atlas.sine",
               "pack_rev": pack_rev(h, "atlas.sine"), "seed": 3}),
    );
}

#[test]
fn exams_and_solo_tasks_lock_the_chat_of_their_own_topic() {
    let model = server("Да.");
    let h = chat_host("chat-exam", &model.url, "every");
    let (prepared, _) = send(&h, "c-0", "before the exam");
    assert_eq!(prepared["route"], "needs_consent");
    start_exam(&h, "r-1", json!("t-1"));
    let (r, events) = send(&h, "c-1", "help me");
    assert_eq!(
        r,
        json!({"route": "unavailable", "code": "blocked_assessment"})
    );
    assert!(events.is_empty());
    // A sheet opened before the exam sends nothing either.
    let (r, _) = approve(&h, "c-0", &prepared["preview"]["digest"]);
    assert_eq!(r["code"], "blocked_assessment");

    let h = host(&temp_dir("chat-solo"));
    bind(&h, &model.url, "auto");
    let session = sine_session(&h, "solo", "solo");
    assert_eq!(session, "s-solo");
    let (r, _) = stream(&h, "chat_send", message("c-1", "t-solo", "help me"));
    assert_eq!(r.unwrap()["route"], "unavailable");
    sine_session(&h, "guided", "guided");
    let (r, _) = stream(&h, "chat_send", message("c-2", "t-guided", "help me"));
    assert_eq!(r.unwrap()["route"], "finished");
    assert_eq!(model.seen().len(), 1);
}

#[test]
fn an_exam_elsewhere_leaves_the_other_topics_open() {
    let model = server("Да.");
    let h = chat_host("chat-exam-elsewhere", &model.url, "auto");
    thread(&h, "t-2");
    // One exam in another topic and one in Practice, both touched just now.
    start_exam(&h, "r-1", json!("t-2"));
    start_exam(&h, "r-2", Value::Null);
    assert_eq!(send(&h, "c-1", "Почему?").0["code"], "valid");
    let (r, _) = stream(&h, "chat_send", message("c-2", "t-2", "help me"));
    assert_eq!(r.unwrap()["code"], "blocked_assessment");
}

#[test]
fn a_mixed_check_locks_its_topics_until_it_is_discarded() {
    let model = server("Да.");
    let h = chat_host("chat-mixed", &model.url, "auto");
    let topic = |id: &str, topic: &str| {
        ok(
            &h,
            "thread_create",
            json!({"id": id, "subject": "math", "title": topic, "kind": "lesson", "topic": topic}),
        );
    };
    topic("t-sine", "sine");
    topic("t-slope", "slope");
    let packs = ok(&h, "pack_list", json!({}));
    let rev = |id: &str| {
        let all = packs.as_array().unwrap();
        all.iter().find(|p| p["id"] == id).unwrap()["rev"].clone()
    };
    ok(
        &h,
        "mixed_check_start",
        json!({"run_id": "r-mix", "thread_id": "t-1", "kind": "quick_check", "per_pack": 1,
               "packs": [{"pack_id": "atlas.sine", "pack_rev": rev("atlas.sine")},
                         {"pack_id": "atlas.ohm", "pack_rev": rev("atlas.ohm")}]}),
    );
    let ask = |n: &str, thread: &str| {
        let (r, _) = stream(&h, "chat_send", message(n, thread, "help me"));
        r.unwrap()["code"].clone()
    };
    assert_eq!(ask("c-1", "t-sine"), "blocked_assessment");
    assert_eq!(ask("c-2", "t-1"), "blocked_assessment");
    assert_eq!(ask("c-3", "t-slope"), "valid");
    ok(
        &h,
        "thread_state_save",
        json!({"thread_id": "t-1", "seq": 1, "note": "", "draft": "", "scene": {},
               "view": {"discarded": ["r-mix"]}}),
    );
    assert_eq!(ask("c-4", "t-sine"), "valid");
    assert_eq!(ask("c-5", "t-1"), "valid");
}

#[test]
fn a_reply_is_stored_while_it_arrives_so_a_crash_keeps_it() {
    // About four seconds of reply: long enough for two writes a second apart.
    let model = ModelServer::start(|_, _| Reply {
        delay: Duration::from_millis(500),
        ..Reply::ok(
            "application/x-ndjson",
            ollama_lines("Раз два три четыре", 2),
        )
    });
    let h = chat_host("chat-flush", &model.url, "auto");
    let handle = h.handle();
    let (done, stop) = std::sync::mpsc::channel::<()>();
    // What another start of the app would find, read while the reply is arriving.
    let watch = std::thread::spawn(move || {
        use tauri::Manager;
        let store: tauri::State<'_, atlas_desktop::store::AppStore> = handle.state();
        let mut seen = Vec::new();
        while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
            stop.recv_timeout(Duration::from_millis(100))
        {
            let all = store.with(|s| s.messages("t-1")).unwrap();
            if let Some(m) = all.into_iter().find(|m| m.id == "c-1.a") {
                seen.push(serde_json::to_value(m).unwrap());
            }
        }
        seen
    });
    let (r, _) = send(&h, "c-1", "Почему?");
    done.send(()).unwrap();
    let seen = watch.join().unwrap();
    let part = seen.first().expect("a part was stored before the end");
    assert_eq!(part["status"], "interrupted");
    assert_eq!(part["attachment"]["code"], "closed");
    let text = part["body"].as_str().unwrap();
    assert!(!text.is_empty() && "Раз два три четыре".starts_with(text));
    // The end replaces the part: one reply, complete, at the same place.
    assert_eq!(r["code"], "valid");
    let stored = messages(&h, "t-1");
    assert_eq!(stored.len(), 2);
    assert_eq!(
        (&stored[1]["status"], &stored[1]["body"]),
        (&json!("complete"), &json!("Раз два три четыре"))
    );
    assert!(stored[1]["attachment"].get("code").is_none());
}

#[test]
fn leaving_the_app_ends_a_running_reply_and_keeps_its_part() {
    let model = ModelServer::start(|_, _| Reply {
        delay: Duration::from_secs(5),
        ..Reply::ok("application/x-ndjson", ollama_lines("Раз два три", 2))
    });
    let h = chat_host("chat-exit", &model.url, "auto");
    let handle = h.handle();
    let leave = std::thread::spawn(move || {
        use tauri::Manager;
        std::thread::sleep(Duration::from_millis(800));
        let start = Instant::now();
        handle
            .state::<atlas_desktop::tutor::TutorState>()
            .stop_all(Duration::from_secs(3));
        start.elapsed()
    });
    let (r, _) = send(&h, "c-1", "Почему?");
    assert_eq!(r["code"], "cancelled");
    assert!(leave.join().unwrap() < Duration::from_secs(2));
    assert_eq!(messages(&h, "t-1")[0]["id"], "c-1.q");
}

#[test]
fn without_a_model_or_a_thread_the_page_is_told_why() {
    let h = host(&temp_dir("chat-none"));
    let e = err(&h, "chat_send", message("c-1", "t-none", "Hi"));
    assert_eq!(e.code, "not_found");
    thread(&h, "t-1");
    let (r, _) = send(&h, "c-1", "Hi");
    assert_eq!(r, json!({"route": "unavailable", "code": "needs_model"}));
    assert_eq!(
        err(&h, "chat_send", message("c-1", "t-1", " ")).code,
        "invalid"
    );
    let e = err(&h, "chat_send", message(&"x".repeat(63), "t-1", "Hi"));
    assert_eq!(reason(&e), "bad_request_id");
    let model = server("Да.");
    bind(&h, &model.url, "auto");
    ok(
        &h,
        "preferences_update",
        json!({"skills_off": ["question"]}),
    );
    assert_eq!(send(&h, "c-1", "Hi").0["code"], "skill_off");
}

#[test]
fn threads_are_pinned_given_a_mode_and_deleted() {
    let h = host(&temp_dir("chat-threads"));
    thread(&h, "t-1");
    thread(&h, "t-2");
    let t = ok(
        &h,
        "thread_pin",
        json!({"thread_id": "t-1", "pinned": true}),
    );
    assert_eq!(t["pinned"], true);
    let t = ok(
        &h,
        "thread_set_mode",
        json!({"thread_id": "t-1", "mode": "guided"}),
    );
    assert_eq!(t["chat_mode"], "guided");
    let e = err(
        &h,
        "thread_set_mode",
        json!({"thread_id": "t-1", "mode": "exam"}),
    );
    assert_eq!(e.code, "invalid");
    let list = ok(&h, "thread_list", json!({"include_archived": false}));
    assert_eq!(list[0]["id"], "t-1");
    assert_eq!(
        ok(&h, "thread_delete", json!({"thread_id": "t-1"})),
        Value::Null
    );
    let e = err(&h, "thread_open", json!({"thread_id": "t-1"}));
    assert_eq!(e.code, "not_found");
    let p = ok(&h, "preferences_update", json!({"locale": "ru"}));
    assert_eq!(p["locale"], "ru");
}
