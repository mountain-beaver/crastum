//! The learner's effort: without one every destination, digest and body is as before; with
//! one the provider is asked for it. Also the model a reply names.

mod common;

use std::sync::Mutex;

use atlas_tutor::adapters::{
    Adapter, AdapterError, AnthropicAdapter, BoxFuture, Cancel, Collector, OllamaAdapter,
    OpenAiAdapter, StopReason,
};
use atlas_tutor::consent::{ApprovedRequest, Destination, Effort, Limits, ProviderKind};
use atlas_tutor::meter::Usage;
use atlas_tutor::secret::Secret;
use common::*;
use serde_json::{Value, json};

#[test]
fn without_an_effort_the_destination_and_the_digest_are_as_before() {
    let plain = dest(ProviderKind::ClaudeCli, "/usr/bin/claude", "");
    let as_before = r#"{"provider":"claude_cli","endpoint":"/usr/bin/claude","model":""}"#;
    assert_eq!(serde_json::to_string(&plain).unwrap(), as_before);
    let old: Destination = serde_json::from_str(as_before).unwrap();
    assert_eq!(old, plain);

    let before = approved(plain.clone(), Limits::ORDINARY, "r-1");
    // The canonical form of the earlier builds, written out by hand.
    let canonical = json!({
        "v": 1,
        "request_id": "r-1",
        "skill": "hint",
        "destination": serde_json::from_str::<Value>(as_before).unwrap(),
        "limits": before.limits(),
        "payload": before.payload(),
    });
    let digest = atlas_core::digest::sha256_hex(canonical.to_string().as_bytes());
    assert_eq!(before.digest(), digest);

    let high = Destination {
        effort: Some(Effort::High),
        ..plain
    };
    assert!(
        serde_json::to_string(&high)
            .unwrap()
            .contains(r#""effort":"high""#)
    );
    let after = approved(high, Limits::ORDINARY, "r-1");
    assert_ne!(after.digest(), before.digest(), "an approval covers it");
}

/// Keeps the model the inner adapter's reply named.
struct Named<A>(A, Mutex<Option<String>>);

impl<A: Adapter> Adapter for Named<A> {
    fn destination(&self) -> &Destination {
        self.0.destination()
    }

    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            let r = self.0.send(req, out).await;
            *self.1.lock().unwrap() = out.model().map(str::to_owned);
            r
        })
    }
}

/// Sends one request and gives the body the server got and the model the reply named.
async fn exchange<A: Adapter>(
    provider: ProviderKind,
    model: &str,
    effort: Option<Effort>,
    (content_type, steps): (&str, Vec<Step>),
    make: impl FnOnce(Destination) -> A,
) -> (Value, Option<String>) {
    let fx = serve("200 OK", &[], content_type, steps).await;
    let d = Destination {
        effort,
        ..dest(provider, &fx.url, model)
    };
    let a = Named(make(d.clone()), Mutex::new(None));
    let req = approved(d, Limits::ORDINARY, "r-1");
    run_collect(&a, &req, &Cancel::new()).await;
    let body = serde_json::from_str(&fx.requests.lock().unwrap()[0].body).unwrap();
    let named = a.1.lock().unwrap().clone();
    (body, named)
}

async fn anthropic(model: &str, effort: Option<Effort>) -> (Value, Option<String>) {
    let stream = (
        "text/event-stream",
        anthropic_stream("msg_1", HINT_REPLY, "end_turn"),
    );
    exchange(ProviderKind::Anthropic, model, effort, stream, |d| {
        AnthropicAdapter::new(d, Some(Secret::new(CANARY_KEY))).unwrap()
    })
    .await
}

#[tokio::test]
async fn anthropic_keeps_low_by_default_and_omits_it_where_it_is_refused() {
    let (body, named) = anthropic("claude-opus-5-6", None).await;
    assert_eq!(body["output_config"], json!({"effort": "low"}));
    assert_eq!(named.as_deref(), Some("m"), "the model of message_start");
    let (body, _) = anthropic("claude-opus-5-6", Some(Effort::Max)).await;
    assert_eq!(body["output_config"], json!({"effort": "max"}));
    let (body, _) = anthropic("claude-haiku-4-5", None).await;
    assert_eq!(body.get("output_config"), None);
}

#[tokio::test]
async fn ollama_and_a_compatible_server_name_their_model_and_take_what_they_know() {
    let ollama = |effort| {
        let line = json!({"model": "gpt-oss:20b", "message": {"content": "ok"}, "done": true});
        let stream = ("application/x-ndjson", vec![b(&format!("{line}\n"))]);
        exchange(ProviderKind::Ollama, "gpt-oss:20b", effort, stream, |d| {
            OllamaAdapter::new(d).unwrap()
        })
    };
    let (body, named) = ollama(None).await;
    assert_eq!(body.get("think"), None);
    assert_eq!(named.as_deref(), Some("gpt-oss:20b"));
    assert_eq!(ollama(Some(Effort::Medium)).await.0["think"], "medium");

    let chunk = json!({"id": "c-1", "model": "served/model-7",
                       "choices": [{"index": 0, "delta": {"content": "ok"}}]});
    let stream = vec![b(&format!("data: {chunk}\n\ndata: [DONE]\n\n"))];
    let (body, named) = exchange(
        ProviderKind::OpenAiCompatible,
        "asked",
        // Never offered for this address; even so nothing unknown is sent to it.
        Some(Effort::High),
        ("text/event-stream", stream),
        |d| OpenAiAdapter::new(d, None).unwrap(),
    )
    .await;
    assert_eq!(body.get("reasoning_effort"), None);
    assert_eq!(body.get("reasoning"), None);
    assert_eq!(named.as_deref(), Some("served/model-7"));
}
