//! Subjects, folders, goals and the two model requests about them (D-118, D-121) on the
//! fixture host with a loopback model server.

mod common;

use std::time::{Duration, Instant};

use atlas_desktop::tutor::places::{goal_draft, topic_label};
use atlas_tutor::places::{GOAL_PROMPT_VERSION, LABEL_PROMPT_VERSION};
use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};
use tauri::Manager;

const QUESTION: &str = "How do birds find their way? QUESTION-MARK-51";

fn day() -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    i64::try_from(now.as_millis()).unwrap() - 60 * 60 * 1000
}

fn label_reply(title: &str) -> String {
    json!({"title": title, "subject": "biology",
           "words": ["birds", "migration", "compass", "Zugvögel", "перелёт птиц", "навигация"]})
    .to_string()
}

fn goal_reply() -> String {
    let step = |id: &str, requires: Value| {
        json!({"id": id, "title": format!("Step {id}"), "about": "do it", "minutes": 30,
               "requires": requires})
    };
    json!({"name": "Read a novel", "about": "Read German", "subject": "languages",
           "steps": [step("s1", json!([])), step("s2", json!(["s1"]))]})
    .to_string()
}

/// A model that answers with `replies` in order; the last one repeats.
fn model(replies: Vec<String>) -> ModelServer {
    ModelServer::start(move |n, _| {
        let text = &replies[n.min(replies.len() - 1)];
        Reply::ok("application/x-ndjson", ollama_lines(text, 4000))
    })
}

/// A topic as the page makes it: its title is the question.
fn topic(h: &Host, id: &str, answered: bool) {
    let own = json!({"id": id, "subject": "mine", "title": QUESTION, "kind": "own"});
    ok(h, "thread_create", own);
    for (kind, body) in [("learner", QUESTION), ("tutor", "By the sun.")] {
        if kind == "learner" || answered {
            let m = json!({"id": format!("{id}.{kind}"), "thread_id": id, "kind": kind,
                           "body": body, "status": "complete"});
            ok(h, "message_append", m);
        }
    }
}

fn with_topic(tag: &str, url: &str) -> Host {
    let h = host(&temp_dir(tag));
    topic(&h, "t-1", true);
    bind_ollama(&h, url);
    h
}

fn label(h: &Host, request: &str, thread: &str) -> Value {
    ok(h, "topic_label", label_ask(request, thread))
}

fn label_ask(request: &str, thread: &str) -> Value {
    json!({"request_id": request, "thread_id": thread, "ui_locale": "ru"})
}

fn goal_ask(request: &str) -> Value {
    json!({"request_id": request, "goal": "Read a novel in German", "subject": null,
           "folder_id": null, "ui_locale": "en"})
}

fn row(h: &Host, id: &str) -> Value {
    let list = ok(h, "thread_list", json!({}));
    let found = list.as_array().unwrap().iter().find(|t| t["id"] == id);
    found.unwrap().clone()
}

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

/// Waits until the model has the first request; the limit only ends a broken run.
fn first_request(m: &ModelServer) {
    let started = Instant::now();
    while m.seen().is_empty() {
        assert!(started.elapsed() < Duration::from_secs(10), "no request");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_topic_is_named_once() {
    let m = model(vec![label_reply("How birds find their way")]);
    let h = with_topic("label", &m.url);
    let before = row(&h, "t-1");
    assert_eq!(
        (&before["subject"], &before["search_words"]),
        (&Value::Null, &Value::Null)
    );
    let r = label(&h, "l-1", "t-1");
    let ready =
        json!({"status": "ready", "title": "How birds find their way", "subject": "biology"});
    assert_eq!(r, ready);
    let t = row(&h, "t-1");
    assert_eq!(
        (&t["title"], &t["subject"]),
        (&ready["title"], &ready["subject"])
    );
    assert_eq!(t["search_words"].as_array().unwrap().len(), 6);
    assert_eq!(
        ok(&h, "thread_open", json!({"thread_id": "t-1"}))["thread"],
        t
    );
    // Once.
    let again = json!({"status": "skipped", "code": "labelled"});
    assert_eq!(label(&h, "l-2", "t-1"), again);
    let sent = m.seen();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains(LABEL_PROMPT_VERSION) && sent[0].contains("QUESTION-MARK-51"));
    assert_eq!(meter_codes(&h), ["valid"]);
}

#[test]
fn the_choice_of_the_learner_stays() {
    let m = model(vec![label_reply("How birds find their way")]);
    let h = with_topic("label-own", &m.url);
    ok(
        &h,
        "thread_rename",
        json!({"thread_id": "t-1", "title": "My birds"}),
    );
    ok(
        &h,
        "thread_place",
        json!({"thread_id": "t-1", "subject": "history", "folder_id": null}),
    );
    let r = label(&h, "l-1", "t-1");
    assert_eq!(
        r,
        json!({"status": "ready", "title": "My birds", "subject": "history"})
    );
    let t = row(&h, "t-1");
    assert_eq!(
        (&t["title"], &t["subject"]),
        (&json!("My birds"), &json!("history"))
    );
    assert_eq!(t["search_words"][0], "birds");
}

#[test]
fn nothing_is_sent_for_what_is_not_named() {
    let m = model(vec![label_reply("How birds find their way")]);
    let h = host(&temp_dir("label-skip"));
    topic(&h, "t-1", true);
    topic(&h, "t-new", false);
    let skipped = |code: &str| json!({"status": "skipped", "code": code});
    assert_eq!(label(&h, "l-1", "t-1"), skipped("needs_model"));
    let failed = json!({"status": "failed", "code": "needs_model"});
    assert_eq!(ok(&h, "goal_draft", goal_ask("g-1")), failed);
    bind_ollama(&h, &m.url);
    assert_eq!(label(&h, "l-1", "t-new"), skipped("no_reply"));
    // A lesson, and a solo task in it.
    sine_session(&h, "solo", "solo");
    assert_eq!(label(&h, "l-1", "t-solo"), skipped("built_in"));
    assert_eq!(
        err(&h, "topic_label", label_ask("l-1", "t-none")).code,
        "not_found"
    );
    assert_eq!(
        err(&h, "topic_label", label_ask("bad id", "t-1")).code,
        "tutor"
    );
    let mut bad = label_ask("l-1", "t-1");
    bad["ui_locale"] = json!("en\" }");
    assert_eq!(err(&h, "topic_label", bad).code, "invalid");
    // A solo task of the topic itself, and an unfinished check on what it is about.
    let begin = json!({"thread_id": "t-1", "session_id": "s-1", "pack_id": "atlas.sine",
        "pack_rev": pack_rev(&h, "atlas.sine"), "task_id": "highest-point", "mode": "solo"});
    ok(&h, "session_begin", begin);
    assert_eq!(label(&h, "l-1", "t-1"), skipped("blocked_mode_tutor"));
    assert!(m.seen().is_empty());
    assert!(meter_codes(&h).is_empty());
}

#[test]
fn a_bad_name_changes_nothing() {
    let hostile = json!({"title": "<img src=x> birds", "subject": "biology", "words": []});
    let m = model(vec![hostile.to_string()]);
    let h = with_topic("label-bad", &m.url);
    let before = row(&h, "t-1");
    let r = label(&h, "l-1", "t-1");
    assert_eq!(r, json!({"status": "failed", "code": "invalid_output"}));
    assert_eq!(row(&h, "t-1"), before);
    assert_eq!(meter_codes(&h), ["invalid_output"]);
}

#[test]
fn a_second_request_for_the_same_topic_waits_for_nothing() {
    let slow = ModelServer::start(|_, _| {
        let mut r = Reply::ok(
            "application/x-ndjson",
            ollama_lines(&label_reply("How birds fly"), 30),
        );
        r.delay = Duration::from_millis(80);
        r
    });
    let h = with_topic("label-twice", &slow.url);
    let handle = h.handle();
    let first = std::thread::spawn(move || {
        let ask = serde_json::from_value(label_ask("l-1", "t-1")).unwrap();
        let run = topic_label(handle.state(), handle.state(), ask);
        serde_json::to_value(tauri::async_runtime::block_on(run).unwrap()).unwrap()
    });
    first_request(&slow);
    let running = json!({"status": "skipped", "code": "running"});
    assert_eq!(label(&h, "l-2", "t-1"), running);
    assert_eq!(first.join().unwrap()["status"], "ready");
    assert_eq!(slow.seen().len(), 1);
}

#[test]
fn a_route_is_drafted_repaired_and_saved() {
    let m = model(vec!["{\"name\":\"x\"}".into(), goal_reply()]);
    let h = host(&temp_dir("goal"));
    bind_ollama(&h, &m.url);
    let folder = ok(
        &h,
        "folder_save",
        json!({"name": "Finals", "subject": "physics", "test_date": "2027-05-01"}),
    );
    let mut ask = goal_ask("g-1");
    ask["folder_id"] = folder["id"].clone();
    let r = ok(&h, "goal_draft", ask);
    assert_eq!(r["status"], "ready");
    assert_eq!(r["draft"]["subject"], "physics", "that of the folder");
    assert!(m.seen()[0].contains(GOAL_PROMPT_VERSION));
    assert_eq!(meter_codes(&h), ["invalid_output", "valid"]);
    let today = json!({"day_start_utc": day()});
    assert_eq!(
        ok(&h, "goal_list", today.clone()),
        json!([]),
        "a draft is not stored"
    );
    let goal = ok(
        &h,
        "goal_save",
        json!({"draft": r["draft"], "folder_id": folder["id"]}),
    );
    let states = |g: &Value| {
        [
            g["steps"][0]["state"].clone(),
            g["steps"][1]["state"].clone(),
        ]
    };
    assert_eq!(states(&goal), ["next", "planned"]);
    assert_eq!(goal["reason"], "order");
    let known = json!({"goal_id": goal["id"], "step_id": "s1", "known": true});
    assert_eq!(states(&ok(&h, "goal_step", known)), ["settled", "next"]);
    // The plan stays when its folder goes.
    assert_eq!(
        ok(&h, "folder_delete", json!({"id": folder["id"]})),
        Value::Null
    );
    let goals = ok(&h, "goal_list", today.clone());
    assert_eq!(
        (&goals[0]["subject"], &goals[0]["folder_id"]),
        (&json!("physics"), &Value::Null)
    );
    assert_eq!(
        ok(&h, "goal_delete", json!({"id": goal["id"]})),
        Value::Null
    );
    assert_eq!(ok(&h, "goal_list", today), json!([]));
}

#[test]
fn a_route_can_be_stopped_and_a_bad_one_fails() {
    let slow = ModelServer::start(|_, _| {
        let mut r = Reply::ok("application/x-ndjson", ollama_lines(&goal_reply(), 5));
        r.delay = Duration::from_millis(100);
        r
    });
    let h = host(&temp_dir("goal-stop"));
    bind_ollama(&h, &slow.url);
    let handle = h.handle();
    let first = std::thread::spawn(move || {
        let ask = serde_json::from_value(goal_ask("g-1")).unwrap();
        let run = goal_draft(handle.state(), handle.state(), ask);
        serde_json::to_value(tauri::async_runtime::block_on(run).unwrap()).unwrap()
    });
    first_request(&slow);
    assert_eq!(err(&h, "goal_draft", goal_ask("g-1")).code, "conflict");
    ok(&h, "goal_draft_cancel", json!({"request_id": "g-1"}));
    let cancelled = json!({"status": "failed", "code": "cancelled"});
    assert_eq!(first.join().unwrap(), cancelled);
    let bad = model(vec!["No.".into()]);
    let h = host(&temp_dir("goal-bad"));
    bind_ollama(&h, &bad.url);
    let failed = json!({"status": "failed", "code": "invalid_output"});
    assert_eq!(ok(&h, "goal_draft", goal_ask("g-1")), failed);
    assert_eq!(bad.seen().len(), 2, "one repair");
    let mut ask = goal_ask("g-2");
    ask["folder_id"] = json!("f-none");
    assert_eq!(err(&h, "goal_draft", ask).code, "not_found");
    let mut ask = goal_ask("g-2");
    ask["goal"] = json!(" ");
    assert_eq!(err(&h, "goal_draft", ask).code, "invalid");
}

#[test]
fn places_scope_the_review() {
    let h = host(&temp_dir("scope"));
    sine_session(&h, "1", "guided");
    let answer = json!({"pack_id": "atlas.sine", "pack_rev": pack_rev(&h, "atlas.sine"),
        "task_id": "sine-30", "kind": "review", "client_event": "e-1",
        "answer": {"kind": "numeric", "value": 0.5}});
    ok(&h, "review_answer", answer);
    let today = json!({"day_start_utc": day()});
    let skills = ok(&h, "skill_list", today.clone());
    assert_eq!(skills[0]["subject"], "mathematics");
    assert_eq!(skills[0]["thread_id"], "t-1");
    assert!(skills[0]["firm"].is_u64());
    let folder = ok(
        &h,
        "folder_save",
        json!({"name": "Finals", "subject": "physics", "test_date": null}),
    );
    ok(
        &h,
        "thread_place",
        json!({"thread_id": "t-1", "subject": "physics", "folder_id": folder["id"]}),
    );
    let skills = ok(&h, "skill_list", today);
    assert_eq!(
        (&skills[0]["subject"], &skills[0]["folder_id"]),
        (&json!("physics"), &folder["id"])
    );
    let scope = json!({"kind": "folder", "folder_id": folder["id"]});
    for ahead in [true, false] {
        let q = ok(
            &h,
            "review_queue",
            json!({"day_start_utc": day(), "scope": scope, "ahead": ahead}),
        );
        assert!(q["items"].is_array());
    }
    let nowhere = json!({"scope": {"kind": "folder", "folder_id": "f-none"}});
    assert_eq!(err(&h, "review_queue", nowhere).code, "not_found");
    assert_eq!(
        err(
            &h,
            "folder_save",
            json!({"name": " ", "subject": "physics", "test_date": null})
        )
        .code,
        "invalid"
    );
    // Every command about a topic answers with its place.
    for (cmd, more) in [
        ("thread_pin", json!({"pinned": true})),
        ("thread_archive", json!({"archived": false})),
        ("thread_rename", json!({"title": "Waves"})),
    ] {
        let mut r = more;
        r["thread_id"] = json!("t-1");
        assert_eq!(ok(&h, cmd, r)["folder_id"], folder["id"], "{cmd}");
    }
}
