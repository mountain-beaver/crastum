//! Sends one approved free chat turn ([`crate::chat`]) and streams the reply as it
//! arrives. No contract is applied: the reply is untrusted text for the view to sanitize.

use std::time::Instant;

use serde::Serialize;

use super::{Adapter, AdapterError, Cancel, Outcome, StopReason, exchange, meter_record};
use atlas_core::scene::SceneKind;

use crate::chat::stream::{Piece, ReplySplitter};
use crate::chat::visual::PlacedVisual;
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
    let started = Instant::now();
    let mut partial = String::new();
    let (reply, usage) = if req.kind().is_free_text() {
        let mut forward = |piece: &str| {
            partial.push_str(piece);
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
    let mut splitter = ReplySplitter::new(scene);
    let mut sender = Sender { seq: 0, emit };
    let run = chat_run(adapter, req, cancel, &mut |piece| {
        sender.pieces(splitter.push(piece));
    })
    .await;
    let (mut code, truncated) = match &run.outcome {
        ChatOutcome::Complete { truncated, .. } => ("valid", *truncated),
        ChatOutcome::Stopped { reason, .. } => (reason.code(), false),
    };
    sender.pieces(splitter.finish(code == "valid" && !truncated));
    let (text, visuals) = splitter.into_parts();
    let mut record = run.record;
    if code == "valid" && text.trim().is_empty() && visuals.is_empty() {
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
