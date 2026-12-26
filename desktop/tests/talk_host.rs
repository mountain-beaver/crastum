//! The summary of a long topic and a drawing made anew (stage 5 of `docs/mvp-v2/ideas/PLAN.md`)
//! on the fixture host with a loopback model server.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use atlas_desktop::tutor::redraw::chat_redraw;
use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};
use tauri::Manager;

const SUMMARY: &str = "SUMMARY-77: the learner takes g = 10.";

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(10), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn is_recap(body: &str) -> bool {
    body.contains("Prompt version: recap/")
}

/// Answers a chat with a word and a summary request with `recap`, after `hold` is released.
fn model(recap: &'static str, hold: Arc<AtomicBool>) -> ModelServer {
    ModelServer::start(move |_, body| {
        let text = if is_recap(body) {
            let started = Instant::now();
            while hold.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(5));
            }
            recap.to_owned()
        } else {
            "Fine.".to_owned()
        };
        Reply::ok("application/x-ndjson", ollama_lines(&text, 4000))
    })
}

fn good() -> &'static str {
    Box::leak(json!({ "recap": SUMMARY }).to_string().into_boxed_str())
}

/// A topic with `count` stored turns, "turn 0" and on.
fn topic(h: &Host, count: usize) {
    let own = json!({"id": "t-1", "subject": "mine", "title": "Falling", "kind": "own"});
    ok(h, "thread_create", own);
    for i in 0..count {
        let kind = if i % 2 == 0 { "learner" } else { "tutor" };
        let m = json!({"id": format!("m-{i}"), "thread_id": "t-1", "kind": kind,
                       "body": format!("turn {i}"), "status": "complete"});
        ok(h, "message_append", m);
    }
}

fn long_topic(h: &Host) {
    topic(h, 0);
    for i in 0..12 {
        let kind = if i % 2 == 0 { "learner" } else { "tutor" };
        let m = json!({"id": format!("m-{i}"), "thread_id": "t-1", "kind": kind,
                       "body": format!("turn {i} {}", "x".repeat(3000)), "status": "complete"});
        ok(h, "message_append", m);
    }
}

/// The message as the page sends it: the first turn and the last sixteen.
fn say(h: &Host, id: &str) -> Value {
    let detail = ok(h, "thread_open", json!({"thread_id": "t-1"}));
    let all = detail["messages"].as_array().unwrap();
    let turn = |m: &Value| json!({"role": m["kind"], "text": m["body"]});
    let from = all.len().saturating_sub(16);
    let mut history: Vec<Value> = all[from..].iter().map(turn).collect();
    if from > 0 {
        history.insert(0, turn(&all[0]));
    }
    let ask = json!({"request_id": id, "thread_id": "t-1", "topic_title": "Falling",
                     "mode": "explain", "ui_locale": "en", "message": format!("ask {id}"),
                     "history": history});
    stream(h, "chat_send", ask).0.unwrap()
}

fn recaps(m: &ModelServer) -> usize {
    m.seen().iter().filter(|b| is_recap(b)).count()
}

/// The summary is over when closing the app would wait for nothing.
fn meter_rows(h: &Host) -> usize {
    let meter = ok(h, "tutor_meter_get", Value::Null);
    usize::try_from(meter["all_time"]["requests"].as_u64().unwrap()).unwrap()
}

#[test]
fn a_long_topic_is_summarised_and_the_next_message_carries_it() {
    let m = model(good(), Arc::default());
    let h = host(&temp_dir("recap"));
    topic(&h, 20);
    bind_ollama(&h, &m.url);
    say(&h, "c-1");
    wait_until("a summary", || meter_rows(&h) == 2);
    let asked = m.seen().into_iter().find(|b| is_recap(b)).unwrap();
    // 22 turns now: the last eight stay out of it.
    assert!(asked.contains("turn 13") && !asked.contains("turn 14"));

    let r = say(&h, "c-2");
    let sent = m.seen();
    let chat = sent.iter().find(|b| b.contains("ask c-2")).unwrap();
    assert!(chat.contains("SUMMARY-77") && !chat.contains("earlier_turns_left_out"));
    let about = &r["messages"][1]["attachment"]["context_summary"];
    assert_eq!(about["recap_turns"], 14);
    // Nothing new is due: one more pair of turns is not eight.
    assert_eq!(recaps(&m), 1);
    // The page can neither read nor write it, and it leaves in no backup.
    let page = json!({"thread_id": "t-1", "key": "recap"});
    assert!(call(&h, "thread_aside_get", page).is_err());
}

/// Review of stage 5: the window is bounded in characters too.
#[test]
fn a_few_long_turns_are_summarised_too() {
    let m = model(good(), Arc::default());
    let h = host(&temp_dir("recap-long"));
    long_topic(&h);
    bind_ollama(&h, &m.url);
    say(&h, "c-1");
    wait_until("a summary", || meter_rows(&h) == 2);
    say(&h, "c-2");
    let sent = m.seen();
    let chat = sent.iter().find(|b| b.contains("ask c-2")).unwrap();
    assert!(chat.contains("SUMMARY-77"));
}

#[test]
fn a_short_topic_sends_no_summary() {
    let m = model(good(), Arc::default());
    let h = host(&temp_dir("recap-short"));
    topic(&h, 12);
    bind_ollama(&h, &m.url);
    // 14 turns: six are older than the last eight.
    say(&h, "c-1");
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!((m.seen().len(), meter_rows(&h)), (1, 1));
}

#[test]
fn a_new_question_stops_the_summary() {
    let hold = Arc::new(AtomicBool::new(true));
    let m = model(good(), hold.clone());
    let h = host(&temp_dir("recap-stop"));
    topic(&h, 20);
    bind_ollama(&h, &m.url);
    say(&h, "c-1");
    wait_until("a summary on its way", || recaps(&m) == 1);
    let r = say(&h, "c-2");
    assert_eq!(r["code"], "valid");
    hold.store(false, Ordering::SeqCst);
    // The stopped one kept nothing, so the reply to the second question starts another.
    wait_until("another summary", || recaps(&m) == 2);
    wait_until("its end", || meter_rows(&h) == 4);
    // Asked while the first one ran: without a summary.
    let sent = m.seen();
    let second = sent.iter().find(|b| b.contains("ask c-2") && !is_recap(b));
    assert!(!second.unwrap().contains("SUMMARY-77"));
    say(&h, "c-3");
    let sent = m.seen();
    let third = sent.iter().find(|b| b.contains("ask c-3") && !is_recap(b));
    assert!(third.unwrap().contains("SUMMARY-77"));
}

#[test]
fn a_failed_summary_is_not_tried_after_every_reply() {
    let m = model("I would rather not.", Arc::default());
    let h = host(&temp_dir("recap-bad"));
    topic(&h, 20);
    bind_ollama(&h, &m.url);
    say(&h, "c-1");
    wait_until("the failed summary", || meter_rows(&h) == 2);
    say(&h, "c-2");
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(recaps(&m), 1);
    // The model is told that turns are missing, as before.
    let sent = m.seen();
    let chat = sent.iter().find(|b| b.contains("ask c-2")).unwrap();
    assert!(chat.contains("earlier_turns_left_out"));
}

// ---------------------------------------------------------------- a drawing made anew

fn svg(title: &str) -> Value {
    json!({"kind": "svg", "title": title,
           "svg": "<svg viewBox=\"0 0 400 200\"><circle cx=\"9\" cy=\"9\" r=\"5\"/></svg>"})
}

/// A topic with one reply that holds a diagram, a scene and a lost drawing.
fn drawn(h: &Host) {
    topic(h, 1);
    let visuals = json!([
        {"at": 3, "block": svg("First")},
        {"at": 3, "block": {"kind": "scene_update", "scene": "unit_circle", "params": [30], "marks": []}},
        {"at": 8, "block": {"kind": "failed"}},
    ]);
    let m = json!({"id": "a-1", "thread_id": "t-1", "kind": "tutor", "body": "One. Two.",
                   "status": "complete", "attachment": {"mode": "explain", "visuals": visuals}});
    ok(h, "message_append", m);
}

fn ask(id: &str, index: usize, reason: &str) -> Value {
    json!({"request_id": id, "thread_id": "t-1", "message_id": "a-1", "index": index, "reason": reason})
}

fn drawer(title: &'static str) -> ModelServer {
    ModelServer::start(move |n, _| {
        let text = svg(&format!("{title} {n}")).to_string();
        Reply::ok("application/x-ndjson", ollama_lines(&text, 4000))
    })
}

#[test]
fn a_drawing_is_made_anew_and_the_first_one_stays() {
    let m = drawer("New");
    let h = host(&temp_dir("redraw"));
    drawn(&h);
    let none = json!({"status": "failed", "code": "needs_model"});
    assert_eq!(ok(&h, "chat_redraw", ask("w-0", 0, "wrong")), none);
    bind_ollama(&h, &m.url);
    let r = ok(&h, "chat_redraw", ask("w-1", 0, "mistake"));
    assert_eq!(r["status"], "ready");
    let about = &r["message"]["attachment"];
    assert_eq!(about["visuals"][0]["block"]["title"], "First");
    assert_eq!(about["redraws"]["0"]["block"]["title"], "New 0");
    assert_eq!(about["redraws"]["0"]["reason"], "mistake");
    // Again: the drawing the learner sees now is what is complained about.
    ok(&h, "chat_redraw", ask("w-2", 0, "hard_to_read"));
    assert!(m.seen()[1].contains("New 0") && !m.seen()[1].contains("First"));
    // The one that was lost, beside it.
    ok(&h, "chat_redraw", ask("w-3", 2, "missing"));
    let detail = ok(&h, "thread_open", json!({"thread_id": "t-1"}));
    let redraws = &detail["messages"][1]["attachment"]["redraws"];
    assert_eq!(redraws["0"]["block"]["title"], "New 1");
    assert_eq!(redraws["2"]["block"]["title"], "New 2");
    assert_eq!(meter_rows(&h), 3);
}

#[test]
fn a_stopped_drawing_keeps_nothing_and_two_at_once_are_one() {
    let hold = Arc::new(AtomicBool::new(true));
    let held = hold.clone();
    let m = ModelServer::start(move |_, _| {
        let started = Instant::now();
        while held.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
        }
        Reply::ok(
            "application/x-ndjson",
            ollama_lines(&svg("Late").to_string(), 4000),
        )
    });
    let h = host(&temp_dir("redraw-stop"));
    drawn(&h);
    bind_ollama(&h, &m.url);
    std::thread::scope(|s| {
        let handle = h.handle();
        let first = s.spawn(move || {
            let r = serde_json::from_value(ask("w-1", 0, "wrong")).unwrap();
            let run = chat_redraw(handle.state(), handle.state(), r);
            serde_json::to_value(tauri::async_runtime::block_on(run).unwrap()).unwrap()
        });
        wait_until("a request", || m.seen().len() == 1);
        let second = ok(&h, "chat_redraw", ask("w-2", 0, "wrong"));
        assert_eq!(second, json!({"status": "failed", "code": "running"}));
        ok(&h, "chat_cancel", json!({"request_id": "w-1"}));
        let stopped = json!({"status": "failed", "code": "cancelled"});
        assert_eq!(first.join().unwrap(), stopped);
    });
    hold.store(false, Ordering::SeqCst);
    let detail = ok(&h, "thread_open", json!({"thread_id": "t-1"}));
    assert!(detail["messages"][1]["attachment"].get("redraws").is_none());
    // The place is free again.
    assert_eq!(
        ok(&h, "chat_redraw", ask("w-3", 0, "wrong"))["status"],
        "ready"
    );
}

#[test]
fn what_cannot_be_drawn_changes_nothing() {
    let bad = ModelServer::start(|_, _| {
        let text = json!({"kind": "svg", "title": "X", "svg": "<script>1</script>"}).to_string();
        Reply::ok("application/x-ndjson", ollama_lines(&text, 4000))
    });
    let h = host(&temp_dir("redraw-bad"));
    drawn(&h);
    bind_ollama(&h, &bad.url);
    let before = ok(&h, "thread_open", json!({"thread_id": "t-1"}));
    let refused = json!({"status": "failed", "code": "invalid_output"});
    assert_eq!(ok(&h, "chat_redraw", ask("w-1", 0, "wrong")), refused);
    // A scene is right by itself; a place or a reply that is not there.
    for (index, message) in [(1, "a-1"), (9, "a-1"), (0, "m-0"), (0, "a-9")] {
        let mut r = ask("w-2", index, "wrong");
        r["message_id"] = json!(message);
        assert_eq!(
            err(&h, "chat_redraw", r).code,
            "not_found",
            "{index} {message}"
        );
    }
    let after = ok(&h, "thread_open", json!({"thread_id": "t-1"}));
    assert_eq!(before["messages"], after["messages"]);
    assert_eq!(bad.seen().len(), 1);
}
