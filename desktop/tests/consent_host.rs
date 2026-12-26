//! What leaves the device and when, on the fixture host with a loopback model server: no
//! reply of any kind waits for an approval, whatever consent policy a stored profile holds
//! (D-115), and the note about the learner (D-116) is reported as it was sent.

mod common;

use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};

/// Any text: what a reply says does not matter here, only that the request was sent.
fn server() -> ModelServer {
    ModelServer::start(|_, _| Reply::ok("application/x-ndjson", ollama_lines("Yes.", 40)))
}

/// Every command that sends something to a model, with a request for it.
fn every_kind(session: &str) -> [(&'static str, Value); 6] {
    let history = json!([{"who": "learner", "text": "I thought sin 150° was negative"}]);
    [
        (
            "chat_send",
            json!({"request_id": "c-1", "thread_id": "t-all", "topic_title": "Sine",
                   "mode": "explain", "ui_locale": "en", "message": "Why?"}),
        ),
        (
            "practice_from_thread",
            json!({"request_id": "p-1", "thread_id": "t-all", "count": 1}),
        ),
        (
            "practice_grade_rubric",
            json!({"request_id": "g-1", "thread_id": "t-all", "prompt": "Why?",
                   "key_points": ["Height"], "learner_answer": "It is a height."}),
        ),
        (
            "tutor_ask",
            json!({"request_id": "a-1", "skill": "hint", "session_id": session,
                   "learner_text": "Help"}),
        ),
        (
            "draft_ask",
            json!({"request_id": "d-1", "topic": "Ohm's law", "goal": "Compute currents.",
                   "source": {"title": "Notes", "text": "I = U / R.",
                              "location": {"pages": [1, 2]}}}),
        ),
        (
            "converse_ask",
            json!({"request_id": "v-1", "request": {"topic": "sine", "angle": 150,
                   "lens": "compare", "history": history, "message": "Why?"}}),
        ),
    ]
}

#[test]
fn no_reply_of_any_kind_waits_for_an_approval_under_any_stored_policy() {
    for policy in ["auto", "topic", "every"] {
        let model = server();
        let h = host(&temp_dir(&format!("consent-{policy}")));
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-local", "kind": "ollama", "label": "Local", "endpoint": model.url,
                   "model": OLLAMA_MODEL, "consent_policy": policy}),
        );
        ok(
            &h,
            "tutor_slots_set",
            json!({"strong": "p-local", "cheap": "p-local"}),
        );
        let session = sine_session(&h, "all", "guided");
        let m = json!({"id": "m-1", "thread_id": "t-all", "kind": "learner",
                       "body": "What is a sine?", "status": "complete"});
        ok(&h, "message_append", m);
        for (command, request) in every_kind(&session) {
            let before = model.seen().len();
            let (reply, _) = stream(&h, command, request);
            let reply = reply.unwrap_or_else(|e| panic!("{policy} {command}: {}", e.code));
            assert_eq!(reply["route"], "finished", "{policy} {command}: {reply}");
            assert!(reply.get("preview").is_none(), "{policy} {command}");
            assert!(model.seen().len() > before, "{policy} {command} sent");
        }
        // Everything that left is in the meter, and the stored policy still reads.
        let meter = ok(&h, "tutor_meter_get", Value::Null);
        assert_eq!(meter["all_time"]["requests"], model.seen().len());
        let config = ok(&h, "tutor_config_get", Value::Null);
        assert_eq!(config["providers"][0]["consent_policy"], policy);
    }
}

/// The two requests about topics and goals (D-118, D-121).
fn about_places() -> [(&'static str, Value); 2] {
    [
        (
            "topic_label",
            json!({"request_id": "l-1", "thread_id": "t-own", "ui_locale": "en"}),
        ),
        (
            "goal_draft",
            json!({"request_id": "o-1", "goal": "Read a novel", "subject": null,
                   "folder_id": null, "ui_locale": "en"}),
        ),
    ]
}

/// A lesson with a guided task and an own topic that can be named; returns the session.
fn topics(h: &Host) -> String {
    let session = sine_session(h, "all", "guided");
    let own = json!({"id": "t-own", "subject": "mine", "title": "Why?", "kind": "own"});
    ok(h, "thread_create", own);
    for (id, thread, kind) in [
        ("m-1", "t-all", "learner"),
        ("m-2", "t-own", "learner"),
        ("m-3", "t-own", "tutor"),
    ] {
        let m = json!({"id": id, "thread_id": thread, "kind": kind, "body": "Why?",
                       "status": "complete"});
        ok(h, "message_append", m);
    }
    session
}

fn api_profile(h: &Host, endpoint: &str) {
    allow_address(h, endpoint);
    let p = json!({"id": "p-api", "kind": "openai_compatible", "label": "API",
                   "endpoint": endpoint, "model": "m"});
    ok(h, "tutor_provider_save", p);
    ok(
        h,
        "tutor_slots_set",
        json!({"strong": "p-api", "cheap": "p-api"}),
    );
}

/// Invariant: a remote service without its key is sent nothing the learner wrote.
#[test]
fn nothing_is_sent_to_a_remote_service_whose_key_is_gone() {
    const REMOTE: &str = "https://api.example.test/v1";
    let data = temp_dir("consent-no-key");
    let refused = |h: &Host, session: &str, when: &str| {
        for (command, request) in every_kind(session).into_iter().chain(about_places()) {
            let reply = stream(h, command, request).0.expect(command);
            assert_eq!(reply["code"], "missing_key", "{when} {command}: {reply}");
        }
        // Every request that was sent leaves a row, a failed one too.
        let meter = ok(h, "tutor_meter_get", Value::Null);
        assert_eq!(meter["all_time"]["requests"], 0, "{when}");
    };
    let asks_for_a_key = |h: &Host| {
        let c = ok(h, "tutor_config_get", Value::Null);
        let p = &c["providers"][0];
        assert_eq!(
            (&p["needs_key"], &p["has_key"]),
            (&json!(true), &json!(false))
        );
    };
    let key = json!({"id": "p-api", "key": "sk-test-not-a-key"});
    let session = {
        let h = host(&data);
        let session = topics(&h);
        api_profile(&h, REMOTE);
        asks_for_a_key(&h);
        refused(&h, &session, "never had one");
        ok(&h, "tutor_key_set", key.clone());
        ok(&h, "tutor_key_clear", json!({"id": "p-api"}));
        refused(&h, &session, "cleared");
        ok(&h, "tutor_key_set", key);
        session
    };
    // The key was kept only while the app ran.
    let h = host(&data);
    asks_for_a_key(&h);
    refused(&h, &session, "after a restart");
}

#[test]
fn a_server_on_this_computer_needs_no_key() {
    let model = ModelServer::start(|_, _| {
        let chunk = json!({"choices": [{"delta": {"content": "Yes."}}]});
        let lines = vec![format!("data: {chunk}\n\n"), "data: [DONE]\n\n".to_owned()];
        Reply::ok("text/event-stream", lines)
    });
    let h = host(&temp_dir("consent-loopback"));
    let session = topics(&h);
    api_profile(&h, &format!("{}/v1", model.url));
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(c["providers"][0]["needs_key"], false);
    for (command, request) in every_kind(&session).into_iter().chain(about_places()) {
        let before = model.seen().len();
        let reply = stream(&h, command, request).0.expect(command);
        assert!(model.seen().len() > before, "{command}: {reply}");
    }
}

#[test]
fn the_commands_of_the_consent_window_are_gone() {
    let h = host(&temp_dir("consent-gone"));
    for command in [
        "chat_approve_and_send",
        "practice_approve",
        "tutor_run",
        "draft_run",
        "converse_run",
        "converse_stop_topic",
    ] {
        let args = json!({"request_id": "r-1", "digest": "0", "scope": "once"});
        assert!(call(&h, command, args).is_err(), "{command}");
    }
}

// ---- the note about the learner ----------------------------------------------------------

/// The user message of a request the model server saw, as the JSON the app wrote.
fn user_json(raw: &str) -> Value {
    let body = raw.split_once("\r\n\r\n").expect("a body").1;
    let body: Value = serde_json::from_str(body).expect("json");
    let user = body["messages"]
        .as_array()
        .and_then(|m| m.iter().find(|m| m["role"] == "user"))
        .and_then(|m| m["content"].as_str())
        .expect("a user message");
    serde_json::from_str(user).expect("the user text is json")
}

fn begin(h: &Host, session: &str, task: &str) {
    ok(
        h,
        "session_begin",
        json!({"thread_id": "t-l", "session_id": session, "pack_id": "atlas.sine",
               "pack_rev": pack_rev(h, "atlas.sine"), "task_id": task, "mode": "guided"}),
    );
}

fn wrong(h: &Host, session: &str, answer: Value) {
    let event = format!("e-{session}");
    let request = json!({"session_id": session, "client_event": event, "answer": answer});
    ok(h, "attempt_submit", request);
}

/// Sends a chat message and returns the summary of what left, as reported and as stored.
fn chat(h: &Host, id: &str) -> (Value, Value) {
    let request = json!({"request_id": id, "thread_id": "t-l", "topic_title": "Sine",
                         "mode": "guided", "ui_locale": "en", "message": "Explain"});
    let (reply, events) = stream(h, "chat_send", request);
    let reply = reply.expect("chat_send");
    let done = events.last().expect("done")["context_summary"].clone();
    let stored = reply["messages"][1]["attachment"]["context_summary"].clone();
    (done, stored)
}

#[test]
fn recent_misses_are_sent_and_reported_without_any_answer_of_a_task() {
    let model = server();
    let h = host(&temp_dir("learner-note"));
    bind_ollama(&h, &model.url);
    ok(
        &h,
        "thread_create",
        json!({"id": "t-l", "subject": "math", "title": "Sine", "kind": "lesson",
               "topic": "sine"}),
    );
    // Nothing known yet: no note, and a summary without the field.
    let (done, stored) = chat(&h, "c-0");
    assert!(done.get("learner").is_none() && stored.get("learner").is_none());
    assert!(user_json(&model.seen()[0]).get("learner").is_none());

    begin(&h, "s-1", "sine-30");
    wrong(&h, "s-1", json!({"kind": "numeric", "value": 0.8}));
    begin(&h, "s-2", "sign-210");
    wrong(&h, "s-2", json!({"kind": "choice", "key": "pos"}));
    // Open and not answered.
    begin(&h, "s-3", "highest-point");

    let (done, stored) = chat(&h, "c-1");
    let sent = user_json(model.seen().last().expect("a request"));
    let note = &sent["learner"];
    assert_eq!(done["learner"], *note, "reported as it left");
    assert_eq!(stored["learner"], *note);
    let answers: Vec<&str> = note["missed"]
        .as_array()
        .expect("misses")
        .iter()
        .map(|m| m["answer"].as_str().unwrap_or("?"))
        .collect();
    assert_eq!(answers, ["Positive", "0.8"], "{note}");
    assert_eq!(note["holds"], json!([]));
    let text = note.to_string();
    for key in ["0.5", "Negative", "highest", "90"] {
        assert!(!text.contains(key), "{key} in {text}");
    }
}
