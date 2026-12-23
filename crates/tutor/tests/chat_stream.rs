//! The streamed chat turn as the view gets it: text at once, checked visuals, exactly one
//! terminal event, partial text on a stop; over the HTTP fixture and a fake CLI.

// The fake programs are shell scripts.
#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use atlas_core::scene::SceneKind;
use atlas_tutor::adapters::{
    Adapter, AnthropicAdapter, Cancel, ChatStreamRun, CliAdapter, CliKind, chat_stream,
};
use atlas_tutor::chat::{ChatEvent, ChatMode, ChatRequest, ContextSummary, prepare_chat};
use atlas_tutor::consent::{Approval, ApprovedRequest, Destination, ProviderKind, approve};
use atlas_tutor::policy::Activity;
use atlas_tutor::secret::Secret;
use common::*;

const PLOT: &str = r#"{"kind":"function_plot","title":"Parabola","expr":"x^2","x":[-2,2]}"#;

fn request() -> ChatRequest {
    ChatRequest {
        request_id: "chat-1".into(),
        thread_id: "t-1".into(),
        topic_id: None,
        topic_title: "Арифметика".into(),
        mode: ChatMode::Explain,
        ui_locale: "ru".into(),
        message: "Почему 2+2=4?".into(),
        history: Vec::new(),
        attachment: None,
        scene_state: None,
    }
}

fn ready(d: Destination) -> (ApprovedRequest, ContextSummary) {
    let r = request();
    let p = prepare_chat(&r, Activity::Browsing, d).unwrap();
    let summary = ContextSummary::new(&r, &p, "My tutor");
    let approval = Approval {
        digest: p.digest().to_owned(),
    };
    (approve(p, &approval).unwrap(), summary)
}

async fn stream(
    a: &dyn Adapter,
    d: Destination,
    cancel: &Cancel,
) -> (ChatStreamRun, Vec<ChatEvent>) {
    let (req, summary) = ready(d);
    let mut events = Vec::new();
    let mut emit = |e: ChatEvent| {
        // A learner who presses Stop as soon as the marker is on the screen.
        if matches!(&e, ChatEvent::Delta { text, .. } if text.contains("STOP")) {
            cancel.cancel();
        }
        events.push(e);
    };
    let run = chat_stream(
        a,
        &req,
        Some(SceneKind::UnitCircle),
        summary,
        cancel,
        &mut emit,
    )
    .await;
    println!("code: {} meter: {:?}", run.code, run.record);
    check_order(&run, &events);
    (run, events)
}

/// 1, 2, 3, …; one terminal event and it is last; the deltas add up to the stored text.
fn check_order(run: &ChatStreamRun, events: &[ChatEvent]) {
    let mut text = String::new();
    for (i, e) in events.iter().enumerate() {
        let (seq, terminal) = match e {
            ChatEvent::Delta { seq, text: t } => {
                text.push_str(t);
                (*seq, false)
            }
            ChatEvent::Visual { seq, .. } => (*seq, false),
            ChatEvent::Done { seq, reply } => {
                assert_eq!(reply.text, run.text);
                assert_eq!(reply.visuals, run.visuals);
                (*seq, true)
            }
            ChatEvent::Error {
                seq, partial_text, ..
            } => {
                assert_eq!(*partial_text, run.text);
                (*seq, true)
            }
        };
        assert_eq!(seq, i as u64 + 1);
        assert_eq!(terminal, i + 1 == events.len());
    }
    assert_eq!(text, run.text);
}

fn anthropic(url: &str) -> (AnthropicAdapter, Destination) {
    let d = dest(ProviderKind::Anthropic, url, "claude-haiku-5-5");
    let a = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    (a, d)
}

async fn over_http(steps: Vec<Step>) -> (ChatStreamRun, Vec<ChatEvent>) {
    let fx = serve("200 OK", &[], "text/event-stream", steps).await;
    let (a, d) = anthropic(&fx.url);
    let out = stream(&a, d, &Cancel::new()).await;
    assert!(!format!("{out:?}").contains(CANARY_KEY));
    out
}

#[tokio::test]
async fn http_text_and_visuals_arrive_live_and_end_with_done() {
    let reply = format!(
        "**Счёт**: $2+2=4$.\n\n```atlas-visual\n{PLOT}\n```\n\n```atlas-visual\n{{\"kind\":\"svg\",\"svg\":\"<svg>\"}}\n```\nКонец."
    );
    let (run, events) = over_http(anthropic_stream("m1", &reply, "end_turn")).await;
    assert_eq!(run.code, "valid");
    assert_eq!(run.text, "**Счёт**: $2+2=4$.\n\n\nКонец.");
    assert_eq!(
        run.visuals.len(),
        1,
        "the broken one is dropped, the text stays"
    );
    assert!(events.len() > 5, "in pieces");
    let ChatEvent::Done { reply, .. } = events.last().unwrap() else {
        panic!("done");
    };
    assert_eq!(reply.provider_label, "My tutor");
    assert_eq!(reply.context_summary.input_tokens, Some(321));
    assert_eq!(reply.context_summary.output_tokens, Some(42));
    assert_eq!(reply.context_summary.cost, run.record.cost);
}

#[tokio::test]
async fn a_reply_cut_at_the_token_limit_is_marked() {
    let (run, _) = over_http(anthropic_stream("m1", "Half a", "max_tokens")).await;
    assert_eq!((run.code, run.truncated), ("valid", true));
}

#[tokio::test]
async fn a_reply_of_broken_visuals_only_is_an_error() {
    let reply = "```atlas-visual\n{\"kind\":\"video\"}\n```\n";
    let (run, events) = over_http(anthropic_stream("m1", reply, "end_turn")).await;
    assert_eq!(run.code, "malformed");
    assert!(matches!(
        events.as_slice(),
        [ChatEvent::Error { detail_key, .. }] if detail_key == "chat.error.malformed"
    ));
}

#[tokio::test]
async fn a_provider_error_is_the_only_event() {
    let fx = serve("401 Unauthorized", &[], "application/json", vec![b("{}")]).await;
    let (a, d) = anthropic(&fx.url);
    let (run, events) = stream(&a, d, &Cancel::new()).await;
    assert_eq!((run.code, events.len()), ("http_unauthorized", 1));
}

#[tokio::test]
async fn http_cancel_stops_at_once_and_keeps_the_partial_text() {
    let mut steps = anthropic_stream("m1", "Начало STOP", "end_turn");
    steps.truncate(steps.len() - 2);
    steps.push(Step::Sleep(20_000));
    let t = Instant::now();
    let (run, _) = over_http_cancellable(steps).await;
    assert_eq!(run.code, "cancelled");
    assert!(run.text.starts_with("Начало"));
    assert!(t.elapsed() < Duration::from_secs(5));
}

/// Like [`over_http`]; the marker in the text cancels.
async fn over_http_cancellable(mut steps: Vec<Step>) -> (ChatStreamRun, Vec<ChatEvent>) {
    // The marker in one piece, whatever the chunking of the helper.
    steps.insert(steps.len() - 1, anthropic_deltas(" STOP ", 6).remove(0));
    over_http(steps).await
}

#[tokio::test]
async fn cli_streams_and_cancel_kills_it() {
    let dir = std::env::temp_dir().join(format!("atlas-chat-stream-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bin = dir.join("mytool");
    let env: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| k == "PATH" || k == "HOME")
        .collect();
    for (body, code, text) in [
        (
            "cat >/dev/null; echo '**Да**'; echo 'конец'",
            "valid",
            "**Да**\nконец\n",
        ),
        (
            "cat >/dev/null; echo 'STOP'; sleep 30; echo late",
            "cancelled",
            "STOP\n",
        ),
    ] {
        std::fs::write(&bin, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let d = dest(CliKind::Custom.provider(), &bin.display().to_string(), "");
        let a = CliAdapter::with_env(CliKind::Custom, d.clone(), env.clone()).unwrap();
        let t = Instant::now();
        let (run, _) = stream(&a, d, &Cancel::new()).await;
        assert_eq!((run.code, run.text.as_str()), (code, text));
        assert!(t.elapsed() < Duration::from_secs(10));
    }
}
