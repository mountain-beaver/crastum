//! Host commands of "Check understanding" (D-103) on the fixture host with loopback model
//! servers and a fake CLI: consent, what the page gets back, repair, core tasks and Review,
//! feedback that changes nothing, cancelling, refusals and the three connection types.
//! The check of a custom CLI path that was not picked is in `tutor_hub.rs`.

// The fake programs are shell scripts.
#![cfg(unix)]

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use atlas_desktop::commands::CommandError;
use atlas_desktop::store::AppStore;
use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};
use tauri::Manager;

/// The answer key of the core task and its catalogued wrong answer.
const KEY_VALUE: f64 = 7351.5;
const WRONG_KNOWN: &str = "9184.25";
const REPAIR_MARK: &str = "MISCONCEPTION-MARK-51c2";
/// Planted in the conversation: proves a search of files and logs can find what is there.
const TURN_MARK: &str = "TURN-MARK-8a41";
const ANSWER_MARK: &str = "ANSWER-MARK-d07b";
const FEEDBACK_MARK: &str = "FEEDBACK-MARK-66e9";
const INVALID_MARK: &str = "INVALID-MARK-2f90";
/// The distinctive key of the server with a key. Searched for, never printed.
const TEST_KEY: &str = "sk-test-PRACTICE-9e41c7d2-canary";
const CHILD_DIR_ENV: &str = "ATLAS_PRACTICE_CHILD_DIR";

const POINTS: [&str; 3] = ["Same size", "Then count", "Simplify"];
const SAMPLE: &str = "Only parts of the same size can be counted together.";

fn practice_reply() -> String {
    json!({"title": "Fractions check", "locale": "en", "tasks": [
        {"kind": "core", "id": "sum", "title": "Add", "prompt": "What is the sum?",
         "hint": "Add them.", "answer": {"kind": "numeric", "value": KEY_VALUE},
         "misconceptions": [{"tag": "added-wrong", "repair": REPAIR_MARK,
                             "answers": [9184.25]}]},
        {"kind": "explain", "prompt": "Why must the denominators match?",
         "key_points": ["Same size"], "sample_answer": SAMPLE}
    ]})
    .to_string()
}

/// Refused for a field the host does not take; the mark is in a text a pack would keep.
fn invalid_reply() -> String {
    let mut v: Value = serde_json::from_str(&practice_reply()).unwrap();
    v["title"] = json!(INVALID_MARK);
    v["extra"] = json!(true);
    v.to_string()
}

fn rubric_reply(matched: Value) -> String {
    json!({"matched": matched, "feedback": FEEDBACK_MARK}).to_string()
}

fn ndjson(text: &str) -> Reply {
    Reply::ok("application/x-ndjson", ollama_lines(text, 4000))
}

/// An Ollama-shaped server that answers by what was asked: tasks, feedback or chat.
fn model() -> ModelServer {
    ModelServer::start(|_, raw| {
        if raw.contains("rubric/1") {
            ndjson(&rubric_reply(json!([3, 1])))
        } else if raw.contains("micro-practice/1") {
            ndjson(&practice_reply())
        } else {
            ndjson("Yes.")
        }
    })
}

/// A server that sends `replies` in order; the last one repeats.
fn scripted(replies: Vec<Reply>) -> ModelServer {
    ModelServer::start(move |n, _| replies[n.min(replies.len() - 1)].clone())
}

/// A thread with one question of the learner and one reply of the tutor.
fn thread(h: &Host, id: &str) {
    let own = json!({"id": id, "subject": "mine", "title": "Fractions", "kind": "own"});
    ok(h, "thread_create", own);
    append(
        h,
        id,
        "learner",
        &format!("How do I add fractions? {TURN_MARK}"),
    );
    append(h, id, "tutor", "Make the denominators match first.");
}

fn append(h: &Host, thread: &str, kind: &str, body: &str) {
    let m = json!({"id": format!("{thread}.{kind}"), "thread_id": thread, "kind": kind,
                   "body": body, "status": "complete"});
    ok(h, "message_append", m);
}

fn bind(h: &Host, url: &str, policy: &str) {
    ok(
        h,
        "tutor_provider_save",
        json!({"id": "p-local", "kind": "ollama", "label": "Local model", "endpoint": url,
               "model": OLLAMA_MODEL, "consent_policy": policy}),
    );
}

/// A host with the thread `t-1` and a local model under `policy`; also its data folder.
fn practice_host(tag: &str, url: &str, policy: &str) -> (Host, PathBuf) {
    let data = temp_dir(tag);
    let h = host(&data);
    thread(&h, "t-1");
    bind(&h, url, policy);
    (h, data)
}

fn ask_tasks(id: &str, thread: &str) -> Value {
    json!({"request_id": id, "thread_id": thread, "count": 3})
}

fn tasks(h: &Host, id: &str, thread: &str) -> Value {
    ok(h, "practice_from_thread", ask_tasks(id, thread))
}

fn ask_feedback(id: &str, thread: &str) -> Value {
    json!({"request_id": id, "thread_id": thread, "prompt": "Why must the denominators match?",
           "key_points": POINTS, "learner_answer": format!("Same size. {ANSWER_MARK}")})
}

fn feedback(h: &Host, id: &str, thread: &str) -> Value {
    ok(h, "practice_grade_rubric", ask_feedback(id, thread))
}

fn approve(h: &Host, id: &str, digest: &Value) -> Value {
    ok(
        h,
        "practice_approve",
        json!({"request_id": id, "digest": digest}),
    )
}

fn reason(e: &CommandError) -> &str {
    let detail = e.detail.as_ref().and_then(|d| d.get("reason"));
    detail.and_then(Value::as_str).unwrap_or("")
}

fn unavailable(code: &str) -> Value {
    json!({"route": "unavailable", "code": code})
}

fn assert_finished(r: &Value, code: &str) {
    assert_eq!(
        (&r["route"], &r["code"]),
        (&json!("finished"), &json!(code)),
        "{r}"
    );
}

/// The codes of the meter rows, sorted (rows of one run can share a millisecond).
fn meter_codes(h: &Host) -> Vec<String> {
    let meter = ok(h, "tutor_meter_get", Value::Null);
    let rows = meter["recent"].as_array().unwrap();
    let mut codes: Vec<String> = rows
        .iter()
        .map(|r| r["code"].as_str().unwrap().to_owned())
        .collect();
    codes.sort();
    codes
}

fn generated(h: &Host) -> Vec<Value> {
    let list = ok(h, "generated_list", Value::Null);
    list.as_array().unwrap().clone()
}

/// The data of a backup taken now: everything the learner has, without the time of export.
fn backup(h: &Host, data: &Path) -> Value {
    ok(h, "backup_export", Value::Null);
    let text = std::fs::read_to_string(data.join("fixture-backup.json")).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["data"].clone()
}

/// `{ thread_id, session_id, pack_id, pack_rev, task_id }` for the core task of a reply.
fn begin_args(reply: &Value, thread: &str, session: &str) -> Value {
    let pack = &reply["value"]["pack"];
    json!({"thread_id": thread, "session_id": session, "pack_id": pack["pack_id"],
           "pack_rev": pack["rev"], "task_id": reply["value"]["steps"][0]["task_id"]})
}

fn attempt(h: &Host, session: &str, event: &str, value: f64) -> Value {
    let answer = json!({"kind": "numeric", "value": value});
    ok(
        h,
        "attempt_submit",
        json!({"session_id": session, "client_event": event, "answer": answer}),
    )
}

/// The `review_queue` command (the fixture host does not serve it by name).
fn queue(h: &Host) -> Value {
    let handle = h.handle();
    let r = tauri::async_runtime::block_on(atlas_desktop::commands_learning::review_queue(
        handle.state(),
        Default::default(),
    ));
    serde_json::to_value(r.unwrap()).unwrap()
}

fn open_session(h: &Host, thread: &str) -> Value {
    ok(h, "thread_open", json!({"thread_id": thread}))["session"].clone()
}

fn contains(hay: &[u8], needle: &str) -> bool {
    hay.windows(needle.len()).any(|w| w == needle.as_bytes())
}

/// Every file under `dir` with its bytes.
fn files_of(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files_of(&path));
        } else {
            out.push((path.display().to_string(), std::fs::read(&path).unwrap()));
        }
    }
    out
}

/// The names (end of path) of the files that hold `needle`.
fn holders(files: &[(String, Vec<u8>)], needle: &str) -> Vec<String> {
    files
        .iter()
        .filter(|(_, bytes)| contains(bytes, needle))
        .map(|(name, _)| name.rsplit('/').next().unwrap_or(name).to_owned())
        .collect()
}

/// Waits for a condition; the limit only ends a broken run.
fn wait_until(what: &str, ready: impl Fn() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(started.elapsed() < Duration::from_secs(10), "no {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The system and user texts of a request a model server got.
fn sent_texts(raw: &str) -> Vec<String> {
    let body = raw.split_once("\r\n\r\n").map(|p| p.1).unwrap();
    let v: Value = serde_json::from_str(body).unwrap();
    v["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["content"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_policy_sends_nothing_until_the_shown_request_is_approved() {
    let server = model();
    let (h, _) = practice_host("practice-every", &server.url, "every");

    let r = tasks(&h, "p-1", "t-1");
    assert_eq!(r["route"], "needs_consent");
    let preview = r["preview"].clone();
    assert_eq!(preview["endpoint"], server.url.as_str());
    assert!(preview["user"].as_str().unwrap().contains(TURN_MARK));
    assert!(server.seen().is_empty(), "nothing sent");
    assert!(meter_codes(&h).is_empty() && generated(&h).is_empty());

    let done = approve(&h, "p-1", &preview["digest"]);
    assert_finished(&done, "valid");
    assert_eq!(done["value"]["title"], "Fractions check");
    assert!(!done.to_string().contains(REPAIR_MARK));
    assert_eq!(generated(&h).len(), 1);
    // What was shown is what was sent.
    let sent = sent_texts(&server.seen()[0]);
    assert_eq!(
        sent,
        [
            preview["system"].as_str().unwrap(),
            preview["user"].as_str().unwrap()
        ]
    );
    // An approval is used once, and the next request asks again.
    let again = json!({"request_id": "p-1", "digest": preview["digest"]});
    assert_eq!(err(&h, "practice_approve", again).code, "not_found");
    assert_eq!(tasks(&h, "p-2", "t-1")["route"], "needs_consent");
    assert_eq!(feedback(&h, "g-1", "t-1")["route"], "needs_consent");
    assert_eq!(server.seen().len(), 1);
}

#[test]
fn a_wrong_or_unknown_approval_sends_nothing() {
    let server = model();
    let (h, _) = practice_host("practice-wrong", &server.url, "every");

    let digest = tasks(&h, "p-1", "t-1")["preview"]["digest"].clone();
    let wrong = json!({"request_id": "p-1", "digest": "0".repeat(64)});
    let e = err(&h, "practice_approve", wrong);
    assert_eq!(reason(&e), "consent_digest_mismatch");
    // As in the chat, a refused approval drops the prepared request.
    let right = json!({"request_id": "p-1", "digest": digest});
    assert_eq!(err(&h, "practice_approve", right).code, "not_found");

    let unknown = json!({"request_id": "p-none", "digest": digest});
    assert_eq!(err(&h, "practice_approve", unknown).code, "not_found");

    // The digest of one request does not approve another.
    let first = tasks(&h, "p-2", "t-1")["preview"]["digest"].clone();
    feedback(&h, "g-2", "t-1");
    let crossed = json!({"request_id": "g-2", "digest": first});
    let e = err(&h, "practice_approve", crossed);
    assert_eq!(reason(&e), "consent_digest_mismatch");

    // Declined on the sheet.
    let digest = tasks(&h, "p-3", "t-1")["preview"]["digest"].clone();
    ok(&h, "chat_cancel", json!({"request_id": "p-3"}));
    let declined = json!({"request_id": "p-3", "digest": digest});
    assert_eq!(err(&h, "practice_approve", declined).code, "not_found");

    assert!(server.seen().is_empty());
    assert!(meter_codes(&h).is_empty() && generated(&h).is_empty());
}

#[test]
fn an_approval_belongs_to_the_command_that_prepared_the_request() {
    let server = model();
    let (h, _) = practice_host("practice-kind", &server.url, "every");
    let message = json!({"request_id": "c-1", "thread_id": "t-1", "topic_title": "Fractions",
                         "mode": "explain", "ui_locale": "en", "message": "Why?"});
    let (chat, _) = stream(&h, "chat_send", message);
    let chat = chat.unwrap()["preview"]["digest"].clone();
    let practice = tasks(&h, "p-1", "t-1")["preview"]["digest"].clone();

    let e = err(
        &h,
        "practice_approve",
        json!({"request_id": "c-1", "digest": chat}),
    );
    assert_eq!(reason(&e), "consent_wrong_kind");
    let (r, _) = stream(
        &h,
        "chat_approve_and_send",
        json!({"request_id": "p-1", "digest": practice}),
    );
    assert_eq!(reason(&r.unwrap_err()), "consent_wrong_kind");
    assert!(server.seen().is_empty());
    // Neither mistake dropped what was prepared.
    assert_finished(&approve(&h, "p-1", &practice), "valid");
    let (r, _) = stream(
        &h,
        "chat_approve_and_send",
        json!({"request_id": "c-1", "digest": chat}),
    );
    assert_eq!(r.unwrap()["code"], "valid");
}

#[test]
fn a_sheet_left_open_sends_nothing_to_a_changed_profile_or_into_an_exam() {
    let (a, b) = (model(), model());
    let (h, _) = practice_host("practice-stale", &a.url, "every");
    let digest = tasks(&h, "p-1", "t-1")["preview"]["digest"].clone();
    bind(&h, &b.url, "every");
    let e = err(
        &h,
        "practice_approve",
        json!({"request_id": "p-1", "digest": digest}),
    );
    assert_eq!(reason(&e), "consent_destination_changed");

    let digest = tasks(&h, "p-2", "t-1")["preview"]["digest"].clone();
    ok(
        &h,
        "run_start",
        json!({"run_id": "r-1", "thread_id": "t-1", "kind": "exam", "pack_id": "atlas.sine",
               "pack_rev": pack_rev(&h, "atlas.sine"), "seed": 3}),
    );
    assert_eq!(
        approve(&h, "p-2", &digest),
        unavailable("blocked_assessment")
    );
    assert!(a.seen().is_empty() && b.seen().is_empty());
    assert!(meter_codes(&h).is_empty() && generated(&h).is_empty());
}

#[test]
fn topic_policy_follows_the_approval_of_the_thread_for_tasks_and_feedback() {
    let server = model();
    let (h, _) = practice_host("practice-topic", &server.url, "topic");
    thread(&h, "t-2");

    assert_eq!(feedback(&h, "g-0", "t-1")["route"], "needs_consent");
    let r = tasks(&h, "p-1", "t-1");
    assert_eq!(r["route"], "needs_consent");
    assert!(server.seen().is_empty());
    assert_finished(&approve(&h, "p-1", &r["preview"]["digest"]), "valid");
    assert_finished(&tasks(&h, "p-2", "t-1"), "valid");
    assert_finished(&feedback(&h, "g-1", "t-1"), "valid");
    // Another thread has no grant, until its own request is approved.
    let r = feedback(&h, "g-2", "t-2");
    assert_eq!(r["route"], "needs_consent");
    assert_finished(&approve(&h, "g-2", &r["preview"]["digest"]), "valid");
    assert_finished(&tasks(&h, "p-3", "t-2"), "valid");
    assert_eq!(server.seen().len(), 5);

    ok(&h, "converse_stop_topic", Value::Null);
    assert_eq!(tasks(&h, "p-4", "t-1")["route"], "needs_consent");
    assert_eq!(feedback(&h, "g-3", "t-2")["route"], "needs_consent");

    // The approval of a chat message covers the topic's practice too.
    let message = json!({"request_id": "c-1", "thread_id": "t-1", "topic_title": "Fractions",
                         "mode": "explain", "ui_locale": "en", "message": "Why?"});
    let (r, _) = stream(&h, "chat_send", message);
    let approval = json!({"request_id": "c-1", "digest": r.unwrap()["preview"]["digest"]});
    stream(&h, "chat_approve_and_send", approval).0.unwrap();
    assert_finished(&tasks(&h, "p-5", "t-1"), "valid");

    // A new destination ends the grant.
    let moved = model();
    bind(&h, &moved.url, "topic");
    assert_eq!(tasks(&h, "p-6", "t-1")["route"], "needs_consent");
    assert!(moved.seen().is_empty());
}

#[test]
fn the_page_never_gets_an_answer_key() {
    let server = model();
    let (h, _) = practice_host("practice-key", &server.url, "auto");
    let r = tasks(&h, "p-1", "t-1");
    assert_finished(&r, "valid");

    let value = &r["value"];
    let fields = |v: &Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(fields(&r), ["code", "route", "value"]);
    assert_eq!(fields(value), ["pack", "steps", "title"]);
    assert_eq!(fields(&value["pack"]), ["pack_id", "rev"]);
    assert_eq!(value["steps"][0], json!({"kind": "core", "task_id": "sum"}));
    assert_eq!(
        value["steps"][1],
        json!({"kind": "explain", "prompt": "Why must the denominators match?",
               "key_points": ["Same size"], "sample_answer": SAMPLE})
    );

    // The same search finds every secret in the pack the host kept, so it can find a leak.
    let secrets = [
        KEY_VALUE.to_string(),
        WRONG_KNOWN.into(),
        REPAIR_MARK.into(),
    ];
    let id = value["pack"]["pack_id"].as_str().unwrap().to_owned();
    let kept = h
        .handle()
        .state::<AppStore>()
        .with(|s| s.generated_get(&id));
    let kept = kept.unwrap().0.canonical_json();
    for secret in &secrets {
        assert!(kept.contains(secret.as_str()), "control: {secret}");
    }
    let opened = ok(&h, "practice_begin", begin_args(&r, "t-1", "s-1"));
    let list = ok(&h, "generated_list", Value::Null);
    let thread = ok(&h, "thread_open", json!({"thread_id": "t-1"}));
    for (name, reply) in [
        ("practice", &r),
        ("begin", &opened),
        ("generated_list", &list),
        ("thread_open", &thread),
    ] {
        let text = reply.to_string();
        for secret in &secrets {
            assert!(!text.contains(secret.as_str()), "{secret} in {name}");
        }
        assert!(!text.contains("misconceptions"), "{name}");
    }
}

#[test]
fn an_invalid_first_reply_is_repaired_and_leaves_no_trace_in_the_data() {
    let server = scripted(vec![ndjson(&invalid_reply()), ndjson(&practice_reply())]);
    let (h, data) = practice_host("practice-repair", &server.url, "auto");

    let r = tasks(&h, "p-1", "t-1");
    assert_finished(&r, "valid");
    assert_eq!(r["value"]["title"], "Fractions check");
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    assert!(seen[1].contains(INVALID_MARK) && seen[1].contains("unknown_field"));
    assert_eq!(meter_codes(&h), ["invalid_output", "valid"]);
    assert_eq!(generated(&h).len(), 1);

    ok(&h, "practice_begin", begin_args(&r, "t-1", "s-1"));
    backup(&h, &data);
    let files = files_of(&data);
    assert!(!holders(&files, "Fractions check").is_empty(), "control");
    assert_eq!(holders(&files, INVALID_MARK), Vec::<String>::new());
}

#[test]
fn a_run_without_a_valid_reply_saves_nothing() {
    for (tag, replies, code, rows) in [
        (
            "practice-twice-invalid",
            vec![ndjson(&invalid_reply())],
            "practice_invalid",
            ["invalid_output", "invalid_output"],
        ),
        (
            "practice-not-json",
            vec![ndjson("Sure! Here are your tasks."), ndjson("")],
            "practice_invalid",
            ["invalid_output", "invalid_output"],
        ),
        // The repair itself fails in the middle of the run.
        (
            "practice-repair-fails",
            vec![
                ndjson(&invalid_reply()),
                Reply::status("429 Too Many Requests"),
            ],
            "http_rate_limited",
            ["http_rate_limited", "invalid_output"],
        ),
    ] {
        let server = scripted(replies);
        let (h, data) = practice_host(tag, &server.url, "auto");
        let r = tasks(&h, "p-1", "t-1");
        assert_finished(&r, code);
        assert_eq!(r["value"], Value::Null, "{tag}");
        assert_eq!(server.seen().len(), 2, "one repair at most: {tag}");
        assert_eq!(meter_codes(&h), rows, "{tag}");
        assert!(generated(&h).is_empty(), "{tag}");
        assert_eq!(backup(&h, &data)["packs"], json!([]), "{tag}");
        assert_eq!(holders(&files_of(&data), INVALID_MARK).len(), 0, "{tag}");
        // The request is over: its ID is free again.
        assert_finished(&tasks(&h, "p-1", "t-1"), code);
    }
}

#[test]
fn a_core_task_enters_review_only_when_solved() {
    let server = model();
    let (h, _) = practice_host("practice-review", &server.url, "auto");
    let r = tasks(&h, "p-1", "t-1");
    let args = begin_args(&r, "t-1", "s-1");
    let opened = ok(&h, "practice_begin", args.clone());
    assert_eq!(opened["view"]["mode"], "guided");
    assert_eq!(ok(&h, "practice_begin", args), opened, "the same request");
    // An unfinished practice is not the thread's task and locks nothing.
    assert_eq!(open_session(&h, "t-1"), Value::Null);
    assert_finished(&feedback(&h, "g-1", "t-1"), "valid");

    let empty = |q: &Value| q["items"] == json!([]) && q["next_due_utc"].is_null();
    let wrong = attempt(&h, "s-1", "e-1", 1.0);
    assert_eq!(wrong["receipt"]["correct"], false);
    assert!(empty(&queue(&h)), "{}", queue(&h));

    let right = attempt(&h, "s-1", "e-2", KEY_VALUE);
    assert_eq!(right["receipt"]["solved"], true);
    let due = queue(&h)["next_due_utc"].as_i64().expect("scheduled");
    let later = h
        .handle()
        .state::<AppStore>()
        .with(|s| s.review_queue(None, None, serde_json::from_value(json!(due)).unwrap()));
    let later = serde_json::to_value(later.unwrap()).unwrap();
    assert_eq!(later["items"].as_array().unwrap().len(), 1);
    assert_eq!(later["items"][0]["pack_title"], "Fractions check");
    assert_eq!(later["items"][0]["pack_rev"], r["value"]["pack"]["rev"]);

    // A repeated delivery records nothing new.
    let again = attempt(&h, "s-1", "e-2", KEY_VALUE);
    assert_eq!(again["replayed"], true);
    assert_eq!(queue(&h)["next_due_utc"], json!(due));
}

#[test]
fn practice_never_moves_the_threads_task_or_lifts_a_solo_lock() {
    let server = model();
    let (h, _) = practice_host("practice-lock", &server.url, "auto");
    let r = tasks(&h, "p-1", "t-1");

    sine_session(&h, "guided", "guided");
    let before = open_session(&h, "t-guided");
    ok(&h, "practice_begin", begin_args(&r, "t-guided", "s-a"));
    attempt(&h, "s-a", "e-1", KEY_VALUE);
    assert_eq!(open_session(&h, "t-guided"), before);
    assert_eq!(before["view"]["session_id"], "s-guided");

    sine_session(&h, "solo", "solo");
    let before = open_session(&h, "t-solo");
    let e = err(&h, "practice_begin", begin_args(&r, "t-solo", "s-b"));
    assert_eq!((e.code, reason(&e)), ("tutor", "blocked_mode_tutor"));
    let blocked = unavailable("blocked_mode_tutor");
    assert_eq!(tasks(&h, "p-2", "t-solo"), blocked);
    assert_eq!(feedback(&h, "g-1", "t-solo"), blocked);
    assert_eq!(open_session(&h, "t-solo"), before);
    assert_eq!(server.seen().len(), 1);
    // The refused request opened no session.
    let e = err(&h, "session_open", json!({"session_id": "s-b"}));
    assert_eq!(e.code, "not_found");
}

#[test]
fn an_unknown_task_or_pack_is_not_opened() {
    let server = model();
    let (h, data) = practice_host("practice-unknown", &server.url, "auto");
    let r = tasks(&h, "p-1", "t-1");
    let good = begin_args(&r, "t-1", "s-1");
    for (field, value, code) in [
        ("task_id", json!("nope"), "session"),
        ("task_id", json!(""), "invalid"),
        ("pack_id", json!("nope"), "not_found"),
        // A built-in pack is not a practice, even with a real task of it.
        ("pack_id", json!("atlas.sine"), "not_found"),
        ("pack_rev", json!(2), "not_found"),
        ("thread_id", json!("t-none"), "not_found"),
    ] {
        let mut args = good.clone();
        args[field] = value;
        let e = err(&h, "practice_begin", args.clone());
        assert_eq!(e.code, code, "{args}: {e:?}");
    }
    assert_eq!(backup(&h, &data)["sessions"], json!([]));
    ok(&h, "practice_begin", good);
}

#[test]
fn feedback_is_derived_by_the_host_and_changes_nothing_learned() {
    let server = scripted(vec![
        ndjson(&practice_reply()),
        ndjson(&rubric_reply(json!([3, 1]))),
        ndjson(&rubric_reply(json!([2, 3, 1]))),
        ndjson(&rubric_reply(json!([]))),
        ndjson(r#"{"matched":[1],"feedback":"Ok.","verdict":"solid"}"#),
    ]);
    let (h, data) = practice_host("practice-rubric", &server.url, "auto");
    // Something is already learned, so a change would show.
    let r = tasks(&h, "p-1", "t-1");
    ok(&h, "practice_begin", begin_args(&r, "t-1", "s-1"));
    let untouched = backup(&h, &data);
    attempt(&h, "s-1", "e-1", KEY_VALUE);
    let before = (backup(&h, &data), queue(&h));
    assert_ne!(before.0, untouched, "control: an attempt changes the data");
    assert_eq!(before.0["reviews"].as_array().unwrap().len(), 1);

    let r = feedback(&h, "g-1", "t-1");
    assert_finished(&r, "valid");
    assert_eq!(
        r["value"],
        json!({"verdict": "partial", "matched_points": [POINTS[0], POINTS[2]],
               "missing_points": [POINTS[1]], "feedback": FEEDBACK_MARK})
    );
    assert_eq!(feedback(&h, "g-2", "t-1")["value"]["verdict"], "solid");
    assert_eq!(feedback(&h, "g-3", "t-1")["value"]["verdict"], "missed");
    // A verdict of the model's own is refused, not repaired.
    let r = feedback(&h, "g-4", "t-1");
    assert_finished(&r, "invalid_output");
    assert_eq!(r["value"], Value::Null);
    assert_eq!(server.seen().len(), 5);

    assert_eq!((backup(&h, &data), queue(&h)), before);
    assert_eq!(meter_codes(&h).len(), 5, "each request is metered");
    let files = files_of(&data);
    assert!(!holders(&files, TURN_MARK).is_empty(), "control");
    for mark in [ANSWER_MARK, FEEDBACK_MARK] {
        assert_eq!(holders(&files, mark), Vec::<String>::new());
    }
}

#[test]
fn the_limits_of_a_request_are_checked_before_anything_is_sent() {
    let server = model();
    let (h, _) = practice_host("practice-limits", &server.url, "auto");
    let count = |n: u8, id: &str| {
        let ask = json!({"request_id": id, "thread_id": "t-1", "count": n});
        call(&h, "practice_from_thread", ask)
    };
    for n in [0, 4, u8::MAX] {
        assert_eq!(count(n, "p-1").unwrap_err().code, "invalid", "{n}");
    }
    let answer = |text: String| {
        let mut ask = ask_feedback("g-1", "t-1");
        ask["learner_answer"] = json!(text);
        call(&h, "practice_grade_rubric", ask)
    };
    for bad in [
        String::new(),
        " \n".into(),
        "é".repeat(4001),
        "a\u{1b}".into(),
    ] {
        assert_eq!(answer(bad).unwrap_err().code, "invalid");
    }
    for points in [
        json!([]),
        json!(["a", "b", "c", "d", "e", "f", "g"]),
        json!(["a", "b", "c", "b"]),
        json!(["a", " "]),
    ] {
        let mut ask = ask_feedback("g-1", "t-1");
        ask["key_points"] = points;
        assert_eq!(err(&h, "practice_grade_rubric", ask).code, "invalid");
    }
    let e = err(
        &h,
        "practice_from_thread",
        ask_tasks(&"x".repeat(63), "t-1"),
    );
    assert_eq!(reason(&e), "bad_request_id");
    // A task request keeps room for the suffix of its repair.
    let e = err(
        &h,
        "practice_from_thread",
        ask_tasks(&"x".repeat(62), "t-1"),
    );
    assert_eq!(e.code, "invalid");
    assert!(server.seen().is_empty() && meter_codes(&h).is_empty());

    // At the limits it goes. The reply has two tasks: too many when one was asked for.
    assert_eq!(answer("é".repeat(4000)).unwrap()["code"], "valid");
    assert_finished(&tasks(&h, &"x".repeat(61), "t-1"), "valid");
    assert_eq!(count(1, "p-2").unwrap()["code"], "practice_invalid");
}

#[test]
fn cancel_stops_a_slow_practice_and_a_second_one_runs_beside_it() {
    // The first reply stops after its first piece for far longer than the test may take.
    let slow = Reply {
        delay: Duration::from_secs(20),
        ..ndjson(&practice_reply())
    };
    let server = scripted(vec![slow, ndjson(&practice_reply())]);
    let (h, _) = practice_host("practice-cancel", &server.url, "auto");

    let handle = h.handle();
    let first = std::thread::spawn(move || {
        let ask = serde_json::from_value(ask_tasks("p-1", "t-1")).unwrap();
        let started = Instant::now();
        let r =
            tauri::async_runtime::block_on(atlas_desktop::tutor::practice::practice_from_thread(
                handle.state(),
                handle.state(),
                ask,
            ));
        (serde_json::to_value(r.unwrap()).unwrap(), started.elapsed())
    });
    wait_until("first request", || server.seen().len() == 1);
    // The same request again is refused; another one of the same thread is not held up.
    let e = err(&h, "practice_from_thread", ask_tasks("p-1", "t-1"));
    assert_eq!(e.code, "conflict");
    let second = tasks(&h, "p-2", "t-1");
    assert_finished(&second, "valid");
    ok(&h, "chat_cancel", json!({"request_id": "p-1"}));

    let (r, took) = first.join().unwrap();
    assert_finished(&r, "cancelled");
    assert_eq!(r["value"], Value::Null);
    assert!(took < Duration::from_secs(10), "{took:?}");
    let saved = generated(&h);
    assert_eq!(saved.len(), 1, "only the second practice");
    assert_eq!(saved[0]["pack_id"], second["value"]["pack"]["pack_id"]);
    assert_eq!(meter_codes(&h), ["cancelled", "valid"]);
    // Cancelling what has ended changes nothing.
    ok(&h, "chat_cancel", json!({"request_id": "p-1"}));
    assert_finished(&tasks(&h, "p-1", "t-1"), "valid");
}

#[test]
fn a_topic_without_a_tutor_reply_has_nothing_to_check() {
    let server = model();
    let (h, _) = practice_host("practice-empty", &server.url, "auto");
    let own = json!({"id": "t-new", "subject": "mine", "title": "New", "kind": "own"});
    ok(&h, "thread_create", own);
    let none = unavailable("practice_no_conversation");
    assert_eq!(tasks(&h, "p-1", "t-new"), none);
    append(&h, "t-new", "learner", "Hello?");
    append(&h, "t-new", "system", "Attempt recorded.");
    assert_eq!(tasks(&h, "p-2", "t-new"), none);
    let e = err(&h, "practice_from_thread", ask_tasks("p-3", "t-none"));
    assert_eq!(e.code, "not_found");
    let e = err(&h, "practice_grade_rubric", ask_feedback("g-1", "t-none"));
    assert_eq!(e.code, "not_found");
    assert!(server.seen().is_empty() && meter_codes(&h).is_empty());
}

#[test]
fn nothing_is_sent_without_a_model_that_may_answer() {
    let server = model();
    let h = host(&temp_dir("practice-none"));
    thread(&h, "t-1");
    let both = |code: &str, id: &str| {
        assert_eq!(tasks(&h, id, "t-1"), unavailable(code), "{code}");
        assert_eq!(feedback(&h, id, "t-1"), unavailable(code), "{code}");
    };
    both("needs_model", "p-1");

    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-nokey", "kind": "anthropic", "label": "A", "endpoint": server.url,
               "model": "m"}),
    );
    both("missing_key", "p-2");
    ok(&h, "tutor_provider_remove", json!({"id": "p-nokey"}));

    bind(&h, &server.url, "auto");
    ok(
        &h,
        "preferences_update",
        json!({"skills_off": ["question"]}),
    );
    both("skill_off", "p-3");
    ok(&h, "preferences_update", json!({"skills_off": []}));

    ok(
        &h,
        "run_start",
        json!({"run_id": "r-1", "thread_id": "t-1", "kind": "exam", "pack_id": "atlas.sine",
               "pack_rev": pack_rev(&h, "atlas.sine"), "seed": 3}),
    );
    both("blocked_assessment", "p-4");
    assert!(server.seen().is_empty());
    assert!(meter_codes(&h).is_empty() && generated(&h).is_empty());
}

/// Both requests over the provider bound in `h`.
fn run_both(h: &Host) {
    thread(h, "t-1");
    let r = tasks(h, "p-1", "t-1");
    assert_finished(&r, "valid");
    assert_eq!(r["value"]["steps"].as_array().unwrap().len(), 2);
    assert!(!r.to_string().contains(REPAIR_MARK));
    let r = feedback(h, "g-1", "t-1");
    assert_finished(&r, "valid");
    assert_eq!(r["value"]["verdict"], "partial");
    assert_eq!(meter_codes(h), ["valid", "valid"]);
    assert_eq!(generated(h).len(), 1);
}

#[test]
fn a_custom_cli_gives_tasks_and_feedback() {
    let bin = temp_dir("practice-cli");
    let script = format!(
        "#!/bin/sh\ninput=$(cat)\necho ran >> \"$0.ran\"\ncase \"$input\" in\n*learner_answer*) cat <<'EOF'\n{}\nEOF\n;;\n*) cat <<'EOF'\n{}\nEOF\n;;\nesac\n",
        rubric_reply(json!([3, 1])),
        practice_reply()
    );
    let program = fake_program(&bin, "my-model", &script);
    let h = host(&temp_dir("practice-cli-data"));
    allow_program(&h, &program);
    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-cli", "kind": "custom_cli", "label": "My tool", "endpoint": program,
               "model": ""}),
    );
    run_both(&h);
    let ran = std::fs::read_to_string(bin.join("my-model.ran")).unwrap();
    assert_eq!(ran.lines().count(), 2);
}

#[test]
fn an_ollama_server_gives_tasks_and_feedback() {
    let server = model();
    let h = host(&temp_dir("practice-ollama"));
    bind(&h, &server.url, "auto");
    run_both(&h);
    assert_eq!(server.seen().len(), 2);
    assert!(server.seen()[0].starts_with("POST /api/chat "));
}

/// An OpenAI-compatible event stream of `text`.
fn sse(text: &str) -> Reply {
    let chunk = |choices: Value| format!("data: {}\n\n", json!({"id": "c1", "choices": choices}));
    Reply::ok(
        "text/event-stream",
        vec![
            chunk(json!([{"index": 0, "delta": {"content": text}}])),
            chunk(json!([{"index": 0, "delta": {}, "finish_reason": "stop"}])),
            "data: [DONE]\n\n".to_owned(),
        ],
    )
}

/// Runs in a child process (see the next test) so that its stderr, the host's log, can be
/// searched. Does nothing unless the parent set the data folder.
#[test]
fn privacy_child_flow() {
    let Some(data) = std::env::var_os(CHILD_DIR_ENV).map(PathBuf::from) else {
        return;
    };
    atlas_desktop::log::init(&data);
    // Tasks, feedback, then a server that repeats the key in its error text.
    let mut denied = Reply::status("401 Unauthorized");
    denied.chunks = vec![json!({"error": {"message": TEST_KEY}}).to_string()];
    let server = scripted(vec![
        sse(&practice_reply()),
        sse(&rubric_reply(json!([3, 1]))),
        denied,
    ]);
    let h = host(&data);
    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-api", "kind": "openai_compatible", "label": "My API",
               "endpoint": format!("{}/v1", server.url), "model": "m"}),
    );
    ok(&h, "tutor_key_set", json!({"id": "p-api", "key": TEST_KEY}));
    run_both(&h);

    let mut replies = vec![
        ok(&h, "tutor_meter_get", Value::Null),
        ok(&h, "tutor_config_get", Value::Null),
        ok(&h, "generated_list", Value::Null),
    ];
    let denied = tasks(&h, "p-2", "t-1");
    assert_finished(&denied, "http_unauthorized");
    replies.push(denied);
    for reply in &replies {
        assert!(!reply.to_string().contains(TEST_KEY), "key in a reply");
    }
    ok(&h, "thread_export_markdown", json!({"thread_id": "t-1"}));
    ok(&h, "backup_export", Value::Null);
    // The key was really in use.
    let with_key = |r: &String| r.contains(&format!("Bearer {TEST_KEY}"));
    assert!(server.seen().iter().all(with_key) && server.seen().len() == 3);

    // Searched while the store is open, so the write-ahead log is still there.
    let files = files_of(&data);
    for end in [".sqlite3", ".sqlite3-wal"] {
        assert!(files.iter().any(|f| f.0.ends_with(end)), "no {end}");
    }
    assert!(
        holders(&files, TEST_KEY).is_empty(),
        "key in the data folder"
    );
    // The same search finds other known texts in the database, both exports and the log.
    let turn = holders(&files, TURN_MARK);
    for end in ["-wal", "fixture-backup.json", "fixture-t-1.md"] {
        assert!(turn.iter().any(|f| f.ends_with(end)), "control: {turn:?}");
    }
    let logged = holders(&files, "practice_grade_rubric");
    assert_eq!(logged, ["crastum.log"], "control: the log is searched");
    for mark in [ANSWER_MARK, FEEDBACK_MARK] {
        assert_eq!(holders(&files, mark), Vec::<String>::new(), "{mark}");
    }
    eprintln!("privacy child done");
}

#[test]
fn keys_answers_and_feedback_reach_no_file_and_no_log() {
    let data = temp_dir("practice-privacy");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "privacy_child_flow",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_DIR_ENV, &data)
        .output()
        .unwrap();
    // The child asserts on the files; its output may hold a failure, so it is not printed.
    let failure = String::from_utf8_lossy(&out.stderr).replace(TEST_KEY, "<key>");
    assert!(out.status.success(), "the child flow failed: {failure}");
    assert!(contains(&out.stderr, "privacy child done"));
    assert!(contains(
        &out.stderr,
        "atlas-desktop: command practice_grade_rubric ok"
    ));
    for needle in [TEST_KEY, ANSWER_MARK, FEEDBACK_MARK] {
        assert!(!contains(&out.stdout, needle), "found in stdout");
        assert!(!contains(&out.stderr, needle), "found in stderr");
    }
}
