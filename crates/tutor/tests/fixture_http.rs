//! HTTP adapters against a local fixture server: valid streams, refusal, cancellation,
//! timeouts, malformed and truncated output, split UTF-8, mismatched IDs, late responses,
//! redirects, no secret in errors or logs, no destination change after consent.

mod common;

use std::time::{Duration, Instant};

use atlas_tutor::adapters::{
    AdapterError, AnthropicAdapter, Cancel, EventBody, OllamaAdapter, OpenAiAdapter, Outcome,
};
use atlas_tutor::consent::{Effort, Limits, ProviderKind};
use atlas_tutor::contract::ContractError;
use atlas_tutor::meter::{Cost, UnknownCost};
use atlas_tutor::secret::Secret;
use common::*;
use serde_json::Value;

const MODEL: &str = "claude-haiku-5-5";

fn anthropic(url: &str) -> (AnthropicAdapter, atlas_tutor::consent::ApprovedRequest) {
    let d = dest(ProviderKind::Anthropic, url, MODEL);
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    (a, approved(d, Limits::ORDINARY, "req-a"))
}

fn failed(o: &Outcome) -> &AdapterError {
    match o {
        Outcome::Failed { error } => error,
        other => panic!("expected failure, got {other:?}"),
    }
}

fn one_terminal(events: &[atlas_tutor::adapters::TutorEvent]) {
    let done = events
        .iter()
        .filter(|e| matches!(e.body, EventBody::Done { .. }))
        .count();
    assert_eq!(done, 1, "exactly one terminal event");
    assert!(
        matches!(events.last().unwrap().body, EventBody::Done { .. }),
        "terminal is last"
    );
    for (i, e) in events.iter().enumerate() {
        assert_eq!(e.seq, i as u64 + 1, "sequence numbers increase by one");
    }
}

#[tokio::test]
async fn anthropic_valid_stream_sends_exact_payload() {
    let fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        anthropic_stream("msg_1", HINT_REPLY, "end_turn"),
    )
    .await;
    let (a, req) = anthropic(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    let Outcome::Valid { output } = &r.outcome else {
        panic!("{:?}", r.outcome)
    };
    assert_eq!(output.payload["level"], "attention");
    one_terminal(&ev);
    assert!(ev.len() > 3, "streamed in pieces");
    assert_eq!(r.record.usage.input_tokens, Some(321));
    assert_eq!(r.record.usage.output_tokens, Some(42));
    // A fixture endpoint is not the official API: no price is claimed.
    assert_eq!(
        r.record.cost,
        Cost::Unknown {
            reason: UnknownCost::CustomEndpoint
        }
    );
    let c = fx.requests.lock().unwrap()[0].clone();
    assert_eq!(c.line, "POST /v1/messages HTTP/1.1");
    assert_eq!(c.header("x-api-key"), Some(CANARY_KEY));
    assert_eq!(c.header("anthropic-version"), Some("2026-10-21"));
    let body: Value = serde_json::from_str(&c.body).unwrap();
    assert_eq!(body["model"], MODEL);
    assert_eq!(body["max_tokens"], 400);
    assert_eq!(body["stream"], true);
    assert_eq!(body["system"], req.payload().system.as_str());
    assert_eq!(body["messages"][0]["content"], req.payload().user.as_str());
    assert!(!c.body.contains("(2, 0)"), "hidden answer never sent");
    assert_clean(&r, &ev, CANARY_KEY);
}

#[tokio::test]
async fn anthropic_refusal() {
    let fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        anthropic_stream("msg_1", "I can't help with that.", "refusal"),
    )
    .await;
    let (a, req) = anthropic(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(r.outcome, Outcome::Refused);
    one_terminal(&ev);
}

#[tokio::test]
async fn anthropic_malformed_event() {
    let fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        vec![b("event: message_start\ndata: {not json\n\n")],
    )
    .await;
    let (a, req) = anthropic(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "not_json" }
    );
    one_terminal(&ev);
}

#[tokio::test]
async fn anthropic_truncated_stream() {
    let mut steps = anthropic_stream("msg_1", HINT_REPLY, "end_turn");
    steps.truncate(steps.len() - 2);
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "truncated" }
    );
}

#[tokio::test]
async fn anthropic_mismatched_message_id() {
    let mut steps = anthropic_stream("msg_1", HINT_REPLY, "end_turn");
    steps.insert(3, anthropic_stream("msg_OTHER", "", "end_turn").remove(0));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::MismatchedId);
}

#[tokio::test]
async fn anthropic_error_status_never_echoes_the_key() {
    let body = format!(
        r#"{{"type":"error","error":{{"type":"authentication_error","message":"invalid x-api-key {CANARY_KEY}"}}}}"#
    );
    let fx = serve("401 Unauthorized", &[], "application/json", vec![b(&body)]).await;
    let (a, req) = anthropic(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::Status { status: 401 });
    assert_clean(&r, &ev, CANARY_KEY);
    assert!(
        !format!("{a:?}").contains(CANARY_KEY),
        "adapter Debug hides the key"
    );
}

#[tokio::test]
async fn anthropic_stream_error_event() {
    let steps = vec![b(&sse(
        "error",
        r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#,
    ))];
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::ProviderError);
}

#[tokio::test]
async fn redirect_is_refused_and_not_followed() {
    let target = serve(
        "200 OK",
        &[],
        "text/event-stream",
        anthropic_stream("msg_1", HINT_REPLY, "end_turn"),
    )
    .await;
    let loc = format!("{}/v1/messages", target.url);
    let fx = serve(
        "307 Temporary Redirect",
        &[("location", &loc)],
        "text/plain",
        vec![],
    )
    .await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::Redirect);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        target.requests.lock().unwrap().is_empty(),
        "redirect target never contacted"
    );
}

#[tokio::test]
async fn output_failing_its_contract_is_invalid() {
    let bad = r#"{"type":"hint","payload":{"level":"example","text":"The vertex is (2, 0)."},"references":[]}"#;
    let fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        anthropic_stream("msg_1", bad, "end_turn"),
    )
    .await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert!(
        matches!(
            r.outcome,
            Outcome::Invalid {
                error: ContractError::Mismatch { .. }
            }
        ),
        "{:?}",
        r.outcome
    );
}

#[tokio::test]
async fn missing_key_sends_nothing() {
    let fx = serve("200 OK", &[], "text/event-stream", vec![]).await;
    let d = dest(ProviderKind::Anthropic, &fx.url, MODEL);
    let a = AnthropicAdapter::new(d.clone(), None).unwrap();
    let req = approved(d, Limits::ORDINARY, "req-k");
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::MissingKey);
    assert!(fx.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn split_utf8_across_tcp_writes() {
    // The U+2212 minus (e2 88 92) arrives in three separate writes, 20 ms apart.
    let reply = HINT_REPLY.replace('\"', "\\\"");
    let data = format!(
        r#"{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"{reply}"}}}}"#
    );
    let event = sse("content_block_delta", &data).into_bytes();
    let cut = event
        .windows(3)
        .position(|w| w == [0xe2, 0x88, 0x92])
        .unwrap();
    let mut steps = anthropic_stream("msg_1", "", "end_turn");
    let tail = steps.split_off(2);
    steps.push(Step::Bytes(event[..cut + 1].to_vec()));
    steps.push(Step::Sleep(20));
    steps.push(Step::Bytes(event[cut + 1..cut + 2].to_vec()));
    steps.push(Step::Sleep(20));
    steps.push(Step::Bytes(event[cut + 2..].to_vec()));
    steps.extend(tail);
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    let Outcome::Valid { output } = &r.outcome else {
        panic!("{:?}", r.outcome)
    };
    assert!(output.payload["text"].as_str().unwrap().contains('−'));
}

#[tokio::test]
async fn invalid_utf8_is_malformed() {
    let mut steps = anthropic_stream("msg_1", "", "end_turn");
    steps.insert(2, Step::Bytes(b"event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"\xff\"}}\n\n".to_vec()));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "utf8" }
    );
}

#[tokio::test]
async fn cancel_stops_at_once_and_late_data_is_dropped() {
    let mut steps = anthropic_stream("msg_1", HINT_REPLY, "end_turn");
    // First piece, then a long pause before the rest.
    steps.insert(3, Step::Sleep(3000));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let cancel = Cancel::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        c2.cancel();
    });
    let t = Instant::now();
    let (r, ev) = run_collect(&a, &req, &cancel).await;
    assert_eq!(r.outcome, Outcome::Cancelled);
    assert!(
        t.elapsed() < Duration::from_millis(1500),
        "cancel is immediate"
    );
    one_terminal(&ev);
    let n = ev.len();
    // The server would send the rest later; nothing more arrives.
    tokio::time::sleep(Duration::from_millis(3200)).await;
    assert_eq!(ev.len(), n);
}

#[tokio::test]
async fn first_output_timeout() {
    let fx = serve("200 OK", &[], "text/event-stream", vec![Step::Sleep(5000)]).await;
    let d = dest(ProviderKind::Anthropic, &fx.url, MODEL);
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    let limits = Limits {
        first_output_ms: 300,
        total_ms: 3000,
        ..Limits::ORDINARY
    };
    let req = approved(d, limits, "req-t");
    let t = Instant::now();
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        r.outcome,
        Outcome::TimedOut {
            limit: "first_output",
            cli: false
        }
    );
    assert!(t.elapsed() < Duration::from_millis(1500));
    one_terminal(&ev);
}

#[tokio::test]
async fn total_timeout() {
    let mut steps = vec![anthropic_stream("msg_1", "", "end_turn").remove(0)];
    for _ in 0..40 {
        steps.push(b(&sse("ping", r#"{"type":"ping"}"#)));
        steps.push(Step::Sleep(100));
    }
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let d = dest(ProviderKind::Anthropic, &fx.url, MODEL);
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    let limits = Limits {
        first_output_ms: 2000,
        total_ms: 800,
        ..Limits::ORDINARY
    };
    let req = approved(d, limits, "req-t2");
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        r.outcome,
        Outcome::TimedOut {
            limit: "total",
            cli: false
        }
    );
}

#[tokio::test]
async fn reply_over_the_byte_cap() {
    let big = "x".repeat(5000);
    let fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        anthropic_stream("msg_1", &big, "end_turn"),
    )
    .await;
    let d = dest(ProviderKind::Anthropic, &fx.url, MODEL);
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    let limits = Limits {
        max_output_bytes: 1000,
        ..Limits::ORDINARY
    };
    let req = approved(d, limits, "req-big");
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::TooLarge);
}

#[tokio::test]
async fn destination_change_after_consent_is_refused() {
    let approved_fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        anthropic_stream("msg_1", HINT_REPLY, "end_turn"),
    )
    .await;
    let other_fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        anthropic_stream("msg_1", HINT_REPLY, "end_turn"),
    )
    .await;
    let req = approved(
        dest(ProviderKind::Anthropic, &approved_fx.url, MODEL),
        Limits::ORDINARY,
        "req-d",
    );
    // Settings changed after the preview: the adapter now points elsewhere.
    let moved = AnthropicAdapter::new(
        dest(ProviderKind::Anthropic, &other_fx.url, MODEL),
        Some(Secret::new(CANARY_KEY)),
    )
    .unwrap();
    let (r, ev) = run_collect(&moved, &req, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::ConsentRefused { .. }),
        "{:?}",
        r.outcome
    );
    one_terminal(&ev);
    // Another model at the same endpoint is a change too.
    let other_model = AnthropicAdapter::new(
        dest(ProviderKind::Anthropic, &approved_fx.url, "claude-opus-5-5"),
        Some(Secret::new(CANARY_KEY)),
    )
    .unwrap();
    let (r, _) = run_collect(&other_model, &req, &Cancel::new()).await;
    assert!(matches!(r.outcome, Outcome::ConsentRefused { .. }));
    assert!(approved_fx.requests.lock().unwrap().is_empty());
    assert!(other_fx.requests.lock().unwrap().is_empty());
}

// ------------------------------------------------------------------ OpenAI-compatible

fn openai_chunks(id: &str, text: &str) -> Vec<Step> {
    let mut s: Vec<Step> = text
        .chars()
        .collect::<Vec<_>>()
        .chunks(9)
        .map(|c| {
            let piece: String = c.iter().collect();
            let v = serde_json::json!({"id": id, "object": "chat.completion.chunk", "choices": [{"index": 0, "delta": {"content": piece}, "finish_reason": null}]});
            b(&format!("data: {v}\n\n"))
        })
        .collect();
    s.push(b(&format!(r#"data: {{"id":"{id}","object":"chat.completion.chunk","choices":[{{"index":0,"delta":{{}},"finish_reason":"stop"}}]}}"#)));
    s.push(b("\n\n"));
    s.push(b(&format!(r#"data: {{"id":"{id}","object":"chat.completion.chunk","choices":[],"usage":{{"prompt_tokens":250,"completion_tokens":30,"total_tokens":280,"prompt_tokens_details":{{"cached_tokens":50}}}}}}"#)));
    s.push(b("\n\ndata: [DONE]\n\n"));
    s
}

fn openai(url: &str) -> (OpenAiAdapter, atlas_tutor::consent::ApprovedRequest) {
    let d = dest(
        ProviderKind::OpenAiCompatible,
        &format!("{url}/v1"),
        "local-model",
    );
    let a = OpenAiAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    (a, approved(d, Limits::ORDINARY, "req-o"))
}

#[tokio::test]
async fn openai_valid_stream() {
    let fx = serve(
        "200 OK",
        &[],
        "text/event-stream",
        openai_chunks("chatcmpl-1", HINT_REPLY),
    )
    .await;
    let (a, req) = openai(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    one_terminal(&ev);
    assert_eq!(r.record.usage.input_tokens, Some(200));
    assert_eq!(r.record.usage.cache_read_tokens, Some(50));
    assert_eq!(r.record.usage.output_tokens, Some(30));
    assert_eq!(
        r.record.cost,
        Cost::Unknown {
            reason: UnknownCost::CustomEndpoint
        }
    );
    let c = fx.requests.lock().unwrap()[0].clone();
    assert_eq!(c.line, "POST /v1/chat/completions HTTP/1.1");
    assert_eq!(
        c.header("authorization"),
        Some(format!("Bearer {CANARY_KEY}").as_str())
    );
    let body: Value = serde_json::from_str(&c.body).unwrap();
    assert_eq!(body["max_tokens"], 400);
    assert_eq!(body["stream_options"]["include_usage"], true);
    assert_eq!(body["messages"][0]["role"], "system");
    assert_clean(&r, &ev, CANARY_KEY);
}

#[tokio::test]
async fn openai_refusal() {
    let v = serde_json::json!({"id": "c1", "choices": [{"index": 0, "delta": {"refusal": "I can't help with that."}, "finish_reason": null}]});
    let steps = vec![
        b(&format!("data: {v}\n\n")),
        b(r#"data: {"id":"c1","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#),
        b("\n\ndata: [DONE]\n\n"),
    ];
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = openai(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(r.outcome, Outcome::Refused);
}

#[tokio::test]
async fn openai_mismatched_chunk_id() {
    let mut steps = openai_chunks("chatcmpl-1", HINT_REPLY);
    steps.insert(2, openai_chunks("chatcmpl-OTHER", "x").remove(0));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = openai(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::MismatchedId);
}

#[tokio::test]
async fn openai_without_done_but_with_finish_reason_is_accepted() {
    let mut steps = openai_chunks("chatcmpl-1", HINT_REPLY);
    // Drop only the trailing `[DONE]` marker; keep `finish_reason` and the usage chunk.
    steps.pop();
    steps.push(b("\n\n"));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = openai(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    assert_eq!(r.record.usage.input_tokens, Some(200));
    assert_eq!(r.record.usage.output_tokens, Some(30));
}

#[tokio::test]
async fn openai_connection_lost_after_finish_reason_keeps_the_reply() {
    let mut steps = openai_chunks("chatcmpl-1", HINT_REPLY);
    steps.pop();
    steps.push(b("\n\n"));
    // The announced body never comes in full: reading it ends with an error.
    let long = [("content-length", "9999999")];
    let fx = serve("200 OK", &long, "text/event-stream", steps).await;
    let (a, req) = openai(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );

    let mut steps = openai_chunks("chatcmpl-1", HINT_REPLY);
    steps.truncate(steps.len() - 4);
    let fx = serve("200 OK", &long, "text/event-stream", steps).await;
    let (a, req) = openai(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::Network);
}

#[tokio::test]
async fn openai_an_empty_finish_reason_is_no_end() {
    let mut steps = openai_chunks("chatcmpl-1", HINT_REPLY);
    steps.truncate(steps.len() - 4);
    steps.push(b(
        "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"\"}]}\n\n",
    ));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = openai(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "truncated" }
    );
}

#[tokio::test]
async fn openai_truncated_without_done_or_finish_reason() {
    let mut steps = openai_chunks("chatcmpl-1", HINT_REPLY);
    // Drop `[DONE]`, usage chunk, newline, and `finish_reason` chunk.
    steps.truncate(steps.len() - 4);
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = openai(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "truncated" }
    );
}

#[tokio::test]
async fn openai_server_error_status() {
    let fx = serve(
        "500 Internal Server Error",
        &[],
        "application/json",
        vec![b(&format!("{{\"error\":\"{CANARY_KEY}\"}}"))],
    )
    .await;
    let (a, req) = openai(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::Status { status: 500 });
    assert_clean(&r, &ev, CANARY_KEY);
}

#[test]
fn remote_plain_http_is_refused_before_any_adapter() {
    let d = dest(ProviderKind::OpenAiCompatible, "http://203.0.113.5/v1", "m");
    assert!(OpenAiAdapter::new(d, None).is_err());
}

// ------------------------------------------------------------------ Ollama

fn ollama_lines(text: &str) -> Vec<Step> {
    let mut s: Vec<Step> = text
        .chars()
        .collect::<Vec<_>>()
        .chunks(11)
        .map(|c| {
            let piece: String = c.iter().collect();
            let v = serde_json::json!({"model": "qwen2.5:7b", "created_at": "2026-12-16T00:00:00Z", "message": {"role": "assistant", "content": piece}, "done": false});
            b(&format!("{v}\n"))
        })
        .collect();
    s.push(b(r#"{"model":"qwen2.5:7b","message":{"role":"assistant","content":""},"done":true,"done_reason":"stop","prompt_eval_count":180,"eval_count":40}"#));
    s.push(b("\n"));
    s
}

fn ollama(url: &str) -> (OllamaAdapter, atlas_tutor::consent::ApprovedRequest) {
    let d = dest(ProviderKind::Ollama, url, "qwen2.5:7b");
    (
        OllamaAdapter::new(d.clone()).unwrap(),
        approved(d, Limits::ORDINARY, "req-l"),
    )
}

#[tokio::test]
async fn ollama_valid_stream() {
    let fx = serve(
        "200 OK",
        &[],
        "application/x-ndjson",
        ollama_lines(HINT_REPLY),
    )
    .await;
    let (a, req) = ollama(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
    one_terminal(&ev);
    assert_eq!(
        (r.record.usage.input_tokens, r.record.usage.output_tokens),
        (Some(180), Some(40))
    );
    assert_eq!(r.record.cost, Cost::Local);
    let c = fx.requests.lock().unwrap()[0].clone();
    assert_eq!(c.line, "POST /api/chat HTTP/1.1");
    let body: Value = serde_json::from_str(&c.body).unwrap();
    assert_eq!(body["format"], "json");
    assert_eq!(body["options"]["num_predict"], 400);
    assert!(c.header("authorization").is_none());
}

#[tokio::test]
async fn ollama_error_mid_stream() {
    let mut steps = ollama_lines(HINT_REPLY);
    steps.insert(2, b("{\"error\":\"model runner crashed\"}\n"));
    let fx = serve("200 OK", &[], "application/x-ndjson", steps).await;
    let (a, req) = ollama(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::ProviderError);
}

#[tokio::test]
async fn ollama_mismatched_model() {
    let mut steps = ollama_lines(HINT_REPLY);
    steps.insert(
        1,
        b("{\"model\":\"other:1b\",\"message\":{\"content\":\"x\"},\"done\":false}\n"),
    );
    let fx = serve("200 OK", &[], "application/x-ndjson", steps).await;
    let (a, req) = ollama(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::MismatchedId);
}

#[test]
fn ollama_is_loopback_only() {
    assert!(OllamaAdapter::new(dest(ProviderKind::Ollama, "http://192.0.2.7:11434", "m")).is_err());
    assert!(OllamaAdapter::new(dest(ProviderKind::Ollama, "http://localhost:11434", "m")).is_ok());
    // A name that only looks like loopback is remote (security review finding 1).
    let fake_local = dest(
        ProviderKind::OpenAiCompatible,
        "http://127.evil.example.com/v1",
        "m",
    );
    assert!(OpenAiAdapter::new(fake_local, None).is_err());
    assert!(
        OllamaAdapter::new(dest(
            ProviderKind::Ollama,
            "http://127.evil.example.com",
            "m"
        ))
        .is_err()
    );
}

#[tokio::test]
async fn sse_event_without_end_is_capped() {
    // Many data lines and never a blank line: the decoder must not grow without bound.
    let mut steps = vec![anthropic_stream("msg_1", "", "end_turn").remove(0)];
    let line = format!("data: {}\n", "x".repeat(1000));
    steps.push(Step::Bytes(line.repeat(400).into_bytes()));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed {
            what: "event_too_long"
        }
    );
}

#[tokio::test]
async fn response_body_is_capped() {
    // Endless small keep-alive events: the body cap ends the request.
    let mut steps = vec![anthropic_stream("msg_1", "", "end_turn").remove(0)];
    let ping = sse("ping", r#"{"type":"ping"}"#);
    steps.push(Step::Bytes(
        ping.repeat(3 * 1024 * 1024 / ping.len()).into_bytes(),
    ));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::TooLarge);
}

#[tokio::test]
async fn response_body_cap_grows_with_high_effort() {
    // ~3 MiB of framing before a valid reply: rejected at ordinary effort, accepted at high.
    let anthropic_3m = {
        let mut s = anthropic_stream("msg_1", HINT_REPLY, "end_turn");
        let ping = sse("ping", r#"{"type":"ping"}"#);
        s.insert(
            1,
            Step::Bytes(ping.repeat(3 * 1024 * 1024 / ping.len()).into_bytes()),
        );
        s
    };
    let fx = serve("200 OK", &[], "text/event-stream", anthropic_3m).await;
    let mut d = dest(ProviderKind::Anthropic, &fx.url, MODEL);
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    let (r, _) = run_collect(
        &a,
        &approved(d.clone(), Limits::ORDINARY, "req-ord"),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::TooLarge);
    d.effort = Some(Effort::High);
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    let (r, _) = run_collect(&a, &approved(d, Limits::ORDINARY, "req-hi"), &Cancel::new()).await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );

    // OpenAI-compatible: ~3 MiB of empty-content chunks before the reply.
    let openai_3m = {
        let mut s = openai_chunks("chatcmpl-big", HINT_REPLY);
        let pad = "data: {\"id\":\"chatcmpl-big\",\"choices\":[{\"index\":0,\"delta\":{}}]}\n\n";
        s.insert(
            0,
            Step::Bytes(pad.repeat(3 * 1024 * 1024 / pad.len()).into_bytes()),
        );
        s
    };
    let fx = serve("200 OK", &[], "text/event-stream", openai_3m).await;
    let mut d = dest(
        ProviderKind::OpenAiCompatible,
        &format!("{}/v1", fx.url),
        "local-model",
    );
    let a = OpenAiAdapter::new(d.clone(), None).unwrap();
    let (r, _) = run_collect(
        &a,
        &approved(d.clone(), Limits::ORDINARY, "req-o-ord"),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::TooLarge);
    d.effort = Some(Effort::High);
    let a = OpenAiAdapter::new(d.clone(), None).unwrap();
    let (r, _) = run_collect(
        &a,
        &approved(d, Limits::ORDINARY, "req-o-hi"),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );

    // Ollama: ~3 MiB of thinking/empty lines before the reply.
    let ollama_3m = {
        let mut s = ollama_lines(HINT_REPLY);
        let pad = "{\"model\":\"qwen2.5:7b\",\"message\":{\"role\":\"assistant\",\"content\":\"\"},\"done\":false}\n";
        s.insert(
            0,
            Step::Bytes(pad.repeat(3 * 1024 * 1024 / pad.len()).into_bytes()),
        );
        s
    };
    let fx = serve("200 OK", &[], "application/x-ndjson", ollama_3m).await;
    let mut d = dest(ProviderKind::Ollama, &fx.url, "qwen2.5:7b");
    let a = OllamaAdapter::new(d.clone()).unwrap();
    let (r, _) = run_collect(
        &a,
        &approved(d.clone(), Limits::ORDINARY, "req-l-ord"),
        &Cancel::new(),
    )
    .await;
    assert_eq!(failed(&r.outcome), &AdapterError::TooLarge);
    d.effort = Some(Effort::High);
    let a = OllamaAdapter::new(d.clone()).unwrap();
    let (r, _) = run_collect(
        &a,
        &approved(d, Limits::ORDINARY, "req-l-hi"),
        &Cancel::new(),
    )
    .await;
    assert!(
        matches!(r.outcome, Outcome::Valid { .. }),
        "{:?}",
        r.outcome
    );
}

/// Stage 05 follow-up 6: the usage a provider already reported is kept when the request
/// then ends without a reply, and nothing is invented for what it did not report.
#[tokio::test]
async fn usage_then_cancel_keeps_the_reported_usage() {
    // message_start carries 321 input and 1 output tokens; then the stream stalls.
    let mut steps = anthropic_stream("msg_1", HINT_REPLY, "end_turn");
    steps.truncate(2);
    steps.push(Step::Sleep(3000));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let cancel = Cancel::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        c2.cancel();
    });
    let (r, ev) = run_collect(&a, &req, &cancel).await;
    assert_eq!(r.outcome, Outcome::Cancelled);
    assert_eq!(r.outcome.code(), "cancelled");
    one_terminal(&ev);
    assert_eq!(r.record.usage.input_tokens, Some(321));
    assert_eq!(r.record.usage.output_tokens, Some(1));
    assert_eq!(
        r.record.cost,
        Cost::Unknown {
            reason: UnknownCost::CustomEndpoint
        }
    );
    let line = serde_json::to_string(&r.record).unwrap();
    assert!(
        line.contains("\"outcome\":\"cancelled\"") && line.contains("321"),
        "{line}"
    );
}

#[tokio::test]
async fn usage_then_malformed_keeps_the_reported_usage() {
    let mut steps = anthropic_stream("msg_1", HINT_REPLY, "end_turn");
    steps.truncate(2);
    steps.push(b(&sse("content_block_delta", "{not json")));
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, req) = anthropic(&fx.url);
    let (r, ev) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        failed(&r.outcome),
        &AdapterError::Malformed { what: "not_json" }
    );
    assert_eq!(r.outcome.code(), "malformed");
    one_terminal(&ev);
    assert_eq!(r.record.usage.input_tokens, Some(321));
    assert_eq!(r.record.usage.output_tokens, Some(1));
    assert_eq!(r.record.outcome, atlas_tutor::meter::OutcomeKind::Failed);
    assert_clean(&r, &ev, CANARY_KEY);
}

#[tokio::test]
async fn usage_then_timeout_and_a_later_figure_replaces_an_earlier_one() {
    // The final output count of message_delta replaces the one of message_start; a
    // total timeout before it keeps the start figures.
    let mut steps = vec![anthropic_stream("msg_1", "", "end_turn").remove(0)];
    for _ in 0..40 {
        steps.push(Step::Sleep(100));
        steps.push(b(&sse("ping", r#"{"type":"ping"}"#)));
    }
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let d = dest(ProviderKind::Anthropic, &fx.url, MODEL);
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    let limits = Limits {
        first_output_ms: 2000,
        total_ms: 600,
        ..Limits::ORDINARY
    };
    let req = approved(d, limits, "req-ut");
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(
        r.outcome,
        Outcome::TimedOut {
            limit: "total",
            cli: false
        }
    );
    assert_eq!(r.outcome.code(), "timed_out_total");
    assert_eq!(r.record.usage.input_tokens, Some(321));
    assert_eq!(r.record.usage.output_tokens, Some(1));
}

/// A provider that failed with an HTTP status reported no usage: none is invented.
#[tokio::test]
async fn an_http_failure_reports_no_usage_and_a_class_code() {
    let fx = serve(
        "429 Too Many Requests",
        &[],
        "text/plain",
        vec![b("slow down")],
    )
    .await;
    let (a, req) = anthropic(&fx.url);
    let (r, _) = run_collect(&a, &req, &Cancel::new()).await;
    assert_eq!(failed(&r.outcome), &AdapterError::Status { status: 429 });
    assert_eq!(r.outcome.code(), "http_rate_limited");
    assert!(r.record.usage.is_empty());
    let json = serde_json::to_value(&r.outcome).unwrap();
    assert_eq!(json["outcome"], "failed");
    assert_eq!(json["code"], "http_rate_limited");
    assert_eq!(json["error"]["status"], 429);
}
