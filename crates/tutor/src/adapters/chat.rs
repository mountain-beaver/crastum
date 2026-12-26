//! Sends one approved free chat turn ([`crate::chat`]) and streams the reply as it
//! arrives. No contract is applied: the reply is untrusted text for the view to sanitize.

use std::time::Instant;

use serde::Serialize;

use super::{
    Adapter, AdapterError, Cancel, Outcome, StopReason, StreamPiece, exchange, meter_record,
};
use atlas_core::scene::SceneKind;

use crate::chat::stream::{Piece, ReplySplitter};
use crate::chat::visual::{PlacedVisual, VisualBlock};
use crate::chat::{ChatDone, ChatEvent, ContextSummary};
use crate::consent::{ApprovedRequest, ConsentError};
use crate::meter::{MeterRecord, OutcomeKind};

/// How a chat turn ended.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ChatOutcome {
    /// The provider finished its reply.
    Complete {
        /// The full text.
        text: String,
        /// The provider stopped at its token limit.
        truncated: bool,
    },
    /// The turn ended early; what had been streamed is kept.
    Stopped {
        /// Text received before the end (may be empty).
        partial_text: String,
        /// Why, with its stable code.
        reason: Box<Outcome>,
    },
}

impl ChatOutcome {
    /// Stable code: `valid` for a finished reply, else the code of the reason.
    pub fn code(&self) -> &'static str {
        match self {
            ChatOutcome::Complete { .. } => "valid",
            ChatOutcome::Stopped { reason, .. } => reason.code(),
        }
    }
}

/// The outcome and the meter line of one chat turn.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatRun {
    /// How it ended.
    pub outcome: ChatOutcome,
    /// The meter line (no payload text).
    pub record: MeterRecord,
}

/// Sends `req`, an approved request of kind `free_chat`, on `adapter` under its limits.
/// Each piece of text goes to `emit` as it arrives. Any other kind is refused before
/// anything is sent.
pub async fn chat_run(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    cancel: &Cancel,
    emit: &mut (dyn FnMut(&str) + Send),
) -> ChatRun {
    chat_run_stream(adapter, req, cancel, &mut |piece| {
        if let StreamPiece::Delta(s) = piece {
            emit(s);
        }
    })
    .await
}

async fn chat_run_stream(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    cancel: &Cancel,
    emit: &mut (dyn FnMut(StreamPiece<'_>) + Send),
) -> ChatRun {
    let started = Instant::now();
    let mut partial = String::new();
    let (reply, usage) = if req.kind().is_free_text() {
        let mut forward = |piece: StreamPiece<'_>| {
            match piece {
                StreamPiece::Delta(s) => partial.push_str(s),
                StreamPiece::Reset(s) => {
                    partial.clear();
                    partial.push_str(s);
                }
            }
            emit(piece);
        };
        exchange(adapter, req, cancel, &mut forward).await
    } else {
        let error = ConsentError::WrongKind;
        (Err(Outcome::ConsentRefused { error }), Default::default())
    };
    let reply = reply.and_then(|r| {
        if r.text.trim().is_empty() {
            let error = AdapterError::Malformed { what: "empty" };
            return Err(Outcome::Failed { error });
        }
        Ok(r)
    });
    match reply {
        Ok(reply) => ChatRun {
            // Charged like any completed request (the outcome only selects the cost rule).
            record: meter_record(req, &Outcome::Refused, OutcomeKind::Valid, usage, started),
            outcome: ChatOutcome::Complete {
                truncated: reply.stop == StopReason::MaxTokens,
                text: reply.text,
            },
        },
        Err(reason) => ChatRun {
            record: meter_record(req, &reason, reason.kind(), usage, started),
            outcome: ChatOutcome::Stopped {
                partial_text: partial,
                reason: Box::new(reason),
            },
        },
    }
}

/// The result of [`chat_stream`], for the host to store.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatStreamRun {
    /// `valid`, or the reason the turn ended early.
    pub code: &'static str,
    /// The text without visual blocks: exactly the deltas in order (partial when stopped).
    pub text: String,
    /// The checked visuals.
    pub visuals: Vec<PlacedVisual>,
    /// The provider stopped at its token limit.
    pub truncated: bool,
    /// What was sent, with what it used.
    pub context_summary: ContextSummary,
    /// The meter line (no payload text).
    pub record: MeterRecord,
}

/// Numbers the pieces and passes them on.
struct Sender<'a> {
    seq: u64,
    emit: &'a mut (dyn FnMut(ChatEvent) + Send),
}

impl Sender<'_> {
    fn next(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }
    fn pieces(&mut self, pieces: Vec<Piece>) {
        for piece in pieces {
            let seq = self.next();
            (self.emit)(match piece {
                Piece::Text(text) => ChatEvent::Delta { seq, text },
                Piece::Visual(visual) => ChatEvent::Visual { seq, visual },
            });
        }
    }
}

/// [`chat_run`] for the view: visual blocks are taken out of the text and checked while the
/// reply arrives, and exactly one `done` or `error` ends the events. `scene` is the model on
/// the learner's screen, the only one a reply may change. A visual that fails its check is
/// left out and the text goes on.
pub async fn chat_stream(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    scene: Option<SceneKind>,
    summary: ContextSummary,
    cancel: &Cancel,
    emit: &mut (dyn FnMut(ChatEvent) + Send),
) -> ChatStreamRun {
    chat_stream_inner(
        adapter,
        req,
        scene,
        summary,
        cancel,
        process_has_proxy() && leaves_computer(&req.destination().endpoint),
        emit,
    )
    .await
}

async fn chat_stream_inner(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    scene: Option<SceneKind>,
    summary: ContextSummary,
    cancel: &Cancel,
    proxy_present: bool,
    emit: &mut (dyn FnMut(ChatEvent) + Send),
) -> ChatStreamRun {
    let mut splitter = ReplySplitter::new(scene);
    let mut sender = Sender { seq: 0, emit };
    let run = chat_run_stream(adapter, req, cancel, &mut |piece| match piece {
        StreamPiece::Delta(s) => sender.pieces(splitter.push(s)),
        StreamPiece::Reset(kept) => {
            splitter = ReplySplitter::new(scene);
            let seq = sender.next();
            (sender.emit)(ChatEvent::Restart { seq });
            sender.pieces(splitter.push(kept));
        }
    })
    .await;
    let (mut code, truncated) = match &run.outcome {
        ChatOutcome::Complete { truncated, .. } => ("valid", *truncated),
        ChatOutcome::Stopped { reason, .. } => (reason.code(), false),
    };
    sender.pieces(splitter.finish(code == "valid" && !truncated));
    let (text, visuals) = splitter.into_parts();
    let mut record = run.record;
    let has_good_visual = visuals
        .iter()
        .any(|v| !matches!(v.block, VisualBlock::Failed));
    if code == "valid" && text.trim().is_empty() && !has_good_visual {
        // Only broken visual blocks: there is nothing to show.
        code = AdapterError::Malformed { what: "empty" }.code();
        record.outcome = OutcomeKind::Failed;
    }
    let context_summary = summary.metered(&record);
    let seq = sender.next();
    (sender.emit)(if code == "valid" {
        ChatEvent::Done {
            seq,
            reply: Box::new(ChatDone {
                text: text.clone(),
                visuals: visuals.clone(),
                truncated,
                provider_label: context_summary.provider_label.clone(),
                model: context_summary.model.clone(),
                meter: record.clone(),
                context_summary: context_summary.clone(),
            }),
        }
    } else {
        ChatEvent::Error {
            seq,
            code,
            detail_key: format!("chat.error.{code}"),
            partial_text: text.clone(),
            proxy_ignored: proxy_relevant_code(code) && proxy_present,
        }
    });
    ChatStreamRun {
        code,
        text,
        visuals,
        truncated,
        context_summary,
        record,
    }
}

const PROXY_VARS: &[&str] = &["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"];

/// Whether requests to `endpoint` leave this computer: a proxy says nothing about a local
/// server. A program (no parsable endpoint) goes out by itself.
fn leaves_computer(endpoint: &str) -> bool {
    !crate::consent::parse_endpoint(endpoint).is_ok_and(|e| e.is_loopback())
}

/// Whether `code` is a failure that an ignored proxy variable could explain.
fn proxy_relevant_code(code: &str) -> bool {
    matches!(
        code,
        "network_unreachable"
            | "cli_failed"
            | "cli_timeout"
            | "timed_out_first_output"
            | "timed_out_total"
    )
}

/// Whether `code` should set `proxy_ignored` given `env`. Never stores or logs any proxy value.
#[cfg(test)]
pub(crate) fn proxy_ignored_for(code: &str, env: &[(&str, &str)]) -> bool {
    proxy_relevant_code(code)
        && env.iter().any(|(k, v)| {
            PROXY_VARS.iter().any(|p| k.eq_ignore_ascii_case(p)) && !v.trim().is_empty()
        })
}

/// Whether a proxy variable is set and non-empty in the app's environment.
fn process_has_proxy() -> bool {
    std::env::vars_os().any(|(k, v)| {
        k.to_str()
            .is_some_and(|k| PROXY_VARS.iter().any(|p| k.eq_ignore_ascii_case(p)))
            && v.to_str().map_or(!v.is_empty(), |s| !s.trim().is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::BoxFuture;
    use crate::chat::{ChatMode, ChatRequest, prepare_chat};
    use crate::consent::{Approval, Destination, ProviderKind, approve};
    use crate::meter::Usage;
    use crate::policy::Activity;

    struct FailingAdapter {
        dest: Destination,
        err: AdapterError,
    }

    impl Adapter for FailingAdapter {
        fn destination(&self) -> &Destination {
            &self.dest
        }
        fn send<'a>(
            &'a self,
            _req: &'a ApprovedRequest,
            _out: &'a mut super::super::Collector<'_>,
        ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
            let err = self.err.clone();
            Box::pin(async move { Err(err) })
        }
    }

    #[test]
    fn proxy_ignored_matches_only_network_cli_failed_and_timeout_codes() {
        for var in [
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
            "ALL_PROXY",
            "all_proxy",
        ] {
            let env = [(var, "http://user:pass@proxy.secret.example:8080")];
            for code in [
                "network_unreachable",
                "cli_failed",
                "cli_timeout",
                "timed_out_first_output",
                "timed_out_total",
            ] {
                assert!(proxy_ignored_for(code, &env), "{var} {code}");
            }
            for code in [
                "http_unauthorized",
                "http_rate_limited",
                "cancelled",
                "malformed",
                "cli_not_authenticated",
                "cli_rate_limited",
                "cli_bad_args",
                "provider_error",
                "too_large",
                "missing_key",
            ] {
                assert!(!proxy_ignored_for(code, &env), "{var} {code}");
            }
        }
        // Empty, whitespace-only, or unrelated variables do not set proxy_ignored.
        for env in [
            vec![],
            vec![("HTTPS_PROXY", "")],
            vec![("http_proxy", "   ")],
            vec![("NO_PROXY", "localhost")],
        ] {
            assert!(!proxy_ignored_for("network_unreachable", &env), "{env:?}");
        }
    }

    #[test]
    fn a_local_server_has_nothing_to_do_with_a_proxy() {
        assert!(!leaves_computer("http://127.0.0.1:11434"));
        assert!(!leaves_computer("http://localhost:1234/v1"));
        assert!(leaves_computer("https://api.example.com/v1"));
        assert!(leaves_computer(""));
    }

    #[tokio::test]
    async fn chat_stream_error_sets_proxy_ignored_without_leaking_proxy_value() {
        let dest = Destination {
            provider: ProviderKind::Ollama,
            endpoint: "http://127.0.0.1:11434".into(),
            model: "m".into(),
            args: Vec::new(),
            effort: None,
        };
        let req = ChatRequest {
            learner: None,
            recap: None,
            request_id: "r-proxy".into(),
            thread_id: "t-1".into(),
            topic_id: None,
            topic_title: "T".into(),
            mode: ChatMode::Explain,
            ui_locale: "en".into(),
            message: "Hi".into(),
            by_button: false,
            history: Vec::new(),
            attachment: None,
            scene_state: None,
            task_follows: false,
        };
        let p = prepare_chat(&req, Activity::Browsing, dest.clone()).unwrap();
        let summary = ContextSummary::new(&req, &p, "Local");
        let digest = p.digest().to_owned();
        let approved = approve(p, &Approval { digest }).unwrap();

        let net = FailingAdapter {
            dest: dest.clone(),
            err: AdapterError::Network,
        };
        let mut events = Vec::new();
        chat_stream_inner(
            &net,
            &approved,
            None,
            summary.clone(),
            &Cancel::new(),
            true,
            &mut |e| events.push(e),
        )
        .await;
        assert!(matches!(
            events.as_slice(),
            [ChatEvent::Error {
                code: "network_unreachable",
                proxy_ignored: true,
                ..
            }]
        ));

        let auth = FailingAdapter {
            dest,
            err: AdapterError::Status { status: 401 },
        };
        let mut events = Vec::new();
        chat_stream_inner(
            &auth,
            &approved,
            None,
            summary,
            &Cancel::new(),
            true,
            &mut |e| events.push(e),
        )
        .await;
        assert!(matches!(
            events.as_slice(),
            [ChatEvent::Error {
                code: "http_unauthorized",
                proxy_ignored: false,
                ..
            }]
        ));
    }
}
