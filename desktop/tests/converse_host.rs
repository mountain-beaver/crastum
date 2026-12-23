//! Host commands of the Studio conversation (stage MVP, D-98) on the fixture host with a
//! loopback model server: consent, the checked reply, the topic grant of D-79 and its ends,
//! the skill switch, refused texts, and that a key never comes back.

mod common;

use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};

const GOOD: &str = r#"{"text":"Both cabins are on the left, but at 150° the cabin is above the hub, so sin 150° = 0.5. Compare it with 210°.","picture":{"lens":"compare","start":150,"target":210,"marks":[]}}"#;
const WRONG: &str =
    r#"{"text":"On the left the sine is negative, so sin 150° = -0.5.","picture":null}"#;

fn reason(e: &atlas_desktop::commands::CommandError) -> String {
    e.detail
        .as_ref()
        .and_then(|d| d.get("reason"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn server(reply: &'static str) -> ModelServer {
    ModelServer::start(move |_, _| Reply::ok("application/x-ndjson", ollama_lines(reply, 11)))
}

fn message(id: &str, text: &str) -> Value {
    json!({"request_id": id, "request": {
        "topic": "sine", "angle": 150, "lens": "compare",
        "history": [{"who": "learner", "text": "I thought sin 150° was negative"}, {"who": "tutor", "text": "What made you pick a minus sign?"}],
        "message": text}})
}

fn ask(h: &Host, id: &str, text: &str) -> Value {
    ok(h, "converse_ask", message(id, text))
}

fn run(h: &Host, id: &str, digest: &Value, scope: &str) -> Value {
    ok(
        h,
        "converse_run",
        json!({"request_id": id, "digest": digest, "scope": scope}),
    )
}

#[test]
fn without_a_model_the_page_is_told_to_continue_locally() {
    let h = host(&temp_dir("converse-none"));
    assert_eq!(
        ask(&h, "c-1", "Why?"),
        json!({"route": "unavailable", "code": "needs_model"})
    );
}

#[test]
fn a_message_goes_through_consent_and_comes_back_checked() {
    let h = host(&temp_dir("converse-valid"));
    let model = server(GOOD);
    bind_ollama(&h, &model.url);
    let r = ask(&h, "c-1", "It's on the left. Isn't left negative?");
    assert_eq!(r["route"], "consent");
    assert_eq!(r["granted"], false);
    assert_eq!(
        r["preview"]["kind"],
        json!({"kind": "conversation", "topic": "sine"})
    );
    assert_eq!(r["preview"]["skill"], "question");
    assert!(
        model.seen().is_empty(),
        "nothing is sent before the approval"
    );
    let out = run(&h, "c-1", &r["preview"]["digest"], "once");
    assert_eq!(out["outcome"]["code"], "valid");
    assert_eq!(out["outcome"]["reply"]["picture"]["target"], 210);
    assert!(
        out["outcome"]["reply"]["text"]
            .as_str()
            .unwrap()
            .contains("sin 150° = 0.5")
    );
    let seen = model.seen();
    assert_eq!(seen.len(), 1);
    assert!(
        seen[0].contains("Isn't left negative?"),
        "the exact message was sent"
    );
    assert!(seen[0].contains("studio-converse/2"));
    let meter = ok(&h, "tutor_meter_get", Value::Null);
    assert_eq!(meter["recent"][0]["skill"], "question");
    assert_eq!(meter["recent"][0]["code"], "valid");
}

#[test]
fn a_reply_with_a_wrong_value_is_never_returned_as_text() {
    let h = host(&temp_dir("converse-wrong"));
    let model = server(WRONG);
    bind_ollama(&h, &model.url);
    let r = ask(&h, "c-1", "Is sin 150 negative?");
    let out = run(&h, "c-1", &r["preview"]["digest"], "once");
    assert_eq!(out["outcome"]["code"], "invalid_output");
    assert_eq!(out["outcome"]["problems"][0]["code"], "wrong_value");
    assert!(out["outcome"].get("reply").is_none());
    assert!(
        !out.to_string().contains("-0.5"),
        "no part of the refused reply comes back"
    );
    assert!(out["outcome"]["problems"][0].get("detail").is_none());
}

#[test]
fn allow_for_this_topic_covers_the_next_message_until_stop_sending() {
    let h = host(&temp_dir("converse-grant"));
    let model = server(GOOD);
    bind_ollama(&h, &model.url);
    let r = ask(&h, "c-1", "first");
    run(&h, "c-1", &r["preview"]["digest"], "topic");
    let r = ask(&h, "c-2", "second");
    assert_eq!(r["granted"], true, "the grant covers the next message");
    run(&h, "c-2", &r["preview"]["digest"], "once");
    ok(&h, "converse_stop_topic", Value::Null);
    let r = ask(&h, "c-3", "third");
    assert_eq!(r["granted"], false, "Stop sending ends the grant");
    ok(&h, "tutor_cancel", json!({"request_id": "c-3"}));
}

#[test]
fn a_change_of_destination_ends_the_grant() {
    let h = host(&temp_dir("converse-moved"));
    let a = server(GOOD);
    let b = server(GOOD);
    bind_ollama(&h, &a.url);
    let r = ask(&h, "c-1", "first");
    run(&h, "c-1", &r["preview"]["digest"], "topic");
    // The same profile now points elsewhere.
    bind_ollama(&h, &b.url);
    let r = ask(&h, "c-2", "second");
    assert_eq!(r["granted"], false);
    ok(&h, "tutor_cancel", json!({"request_id": "c-2"}));
    assert!(b.seen().is_empty());
}

#[test]
fn a_stale_digest_sends_nothing() {
    let h = host(&temp_dir("converse-digest"));
    let model = server(GOOD);
    bind_ollama(&h, &model.url);
    ask(&h, "c-1", "first");
    let e = err(
        &h,
        "converse_run",
        json!({"request_id": "c-1", "digest": "0".repeat(64)}),
    );
    assert_eq!(reason(&e), "consent_digest_mismatch");
    assert!(model.seen().is_empty());
}

#[test]
fn the_question_skill_switch_and_bad_texts_are_honoured() {
    let h = host(&temp_dir("converse-off"));
    let model = server(GOOD);
    bind_ollama(&h, &model.url);
    ok(
        &h,
        "preferences_update",
        json!({"skills_off": ["question"]}),
    );
    assert_eq!(
        ask(&h, "c-1", "Why?"),
        json!({"route": "unavailable", "code": "skill_off"})
    );
    ok(&h, "preferences_update", json!({"skills_off": []}));
    let e = err(&h, "converse_ask", message("c-2", "bell\u{7}"));
    assert_eq!(e.code, "invalid");
    let e = err(&h, "converse_ask", message("c-3", &"x".repeat(601)));
    assert_eq!(e.code, "invalid");
    let e = err(&h, "converse_ask", message("bad id!", "Why?"));
    assert_eq!(reason(&e), "bad_request_id");
    assert!(model.seen().is_empty());
}

#[test]
fn a_key_never_comes_back_from_the_conversation() {
    let h = host(&temp_dir("converse-key"));
    let model = ModelServer::start(|_, _| {
        Reply::ok(
            "text/event-stream",
            vec![
                format!(
                    "data: {}\n\n",
                    json!({"choices": [{"delta": {"content": GOOD}}]})
                ),
                "data: [DONE]\n\n".to_string(),
            ],
        )
    });
    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-api", "kind": "openai_compatible", "label": "API", "endpoint": format!("{}/v1", model.url), "model": "m-1"}),
    );
    ok(&h, "tutor_key_set", json!({"id": "p-api", "key": CANARY}));
    ok(
        &h,
        "tutor_slots_set",
        json!({"strong": "p-api", "cheap": "p-api"}),
    );
    let r = ask(&h, "c-1", "What is a sine?");
    let out = run(&h, "c-1", &r["preview"]["digest"], "once");
    assert!(
        model.seen().iter().any(|s| s.contains(CANARY)),
        "the key went to its own endpoint"
    );
    for v in [
        &r,
        &out,
        &ok(&h, "tutor_meter_get", Value::Null),
        &ok(&h, "ui_state_load", Value::Null),
    ] {
        assert!(!v.to_string().contains(CANARY));
    }
}

#[test]
fn the_screens_state_is_kept_by_the_host() {
    let dir = temp_dir("converse-ui-state");
    {
        let h = host(&dir);
        ok(
            &h,
            "ui_state_put",
            json!({"key": "atlas.learn.wheel.v1.note", "value": "height"}),
        );
        let e = err(
            &h,
            "ui_state_put",
            json!({"key": "Not.A.Key", "value": "x"}),
        );
        assert_eq!(e.code, "invalid");
    }
    let h = host(&dir);
    assert_eq!(
        ok(&h, "ui_state_load", Value::Null),
        json!({"atlas.learn.wheel.v1.note": "height"})
    );
    ok(
        &h,
        "ui_state_put",
        json!({"key": "atlas.learn.wheel.v1.note", "value": null}),
    );
    assert_eq!(ok(&h, "ui_state_load", Value::Null), json!({}));
}
