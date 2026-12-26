//! Sends one approved Studio conversation turn (stage MVP, [`crate::converse`]) and checks
//! the whole reply before anything is returned for display. Streamed pieces are not
//! forwarded: a reply that has not passed the contract is never shown, not even as a
//! draft.

use std::time::Instant;

use serde::Serialize;

use super::{Adapter, Cancel, Outcome, StopReason, StreamPiece, exchange, meter_record};
use crate::consent::{ApprovedRequest, ConsentError, RequestKind};
use crate::converse::{ConverseReply, Problem, check_reply};
use crate::meter::{MeterRecord, OutcomeKind};

/// How a conversation turn ended.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ConverseOutcome {
    /// The reply passed the contract.
    Valid {
        /// The checked reply.
        reply: ConverseReply,
    },
    /// A reply arrived and failed the contract.
    Invalid {
        /// Why.
        problems: Vec<Problem>,
    },
    /// No reply: refused, cancelled, timed out, consent refused or failed.
    Stopped {
        /// The reason, with its stable code.
        reason: Box<Outcome>,
    },
}

impl ConverseOutcome {
    /// Stable code: `valid`, `invalid_output`, or the code of the reason.
    pub fn code(&self) -> &'static str {
        match self {
            ConverseOutcome::Valid { .. } => "valid",
            ConverseOutcome::Invalid { .. } => "invalid_output",
            ConverseOutcome::Stopped { reason } => reason.code(),
        }
    }
}

/// The outcome and the meter line of one turn.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConverseRun {
    /// How it ended.
    pub outcome: ConverseOutcome,
    /// The meter line (no payload text).
    pub record: MeterRecord,
}

/// Sends `req`, an approved request of kind `conversation`, on `adapter` under its limits
/// and checks the whole reply with [`check_reply`]. Any other kind is refused before
/// anything is sent.
pub async fn converse_run(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    cancel: &Cancel,
) -> ConverseRun {
    let started = Instant::now();
    if !matches!(req.kind(), RequestKind::Conversation { .. }) {
        let reason = Outcome::ConsentRefused {
            error: ConsentError::WrongKind,
        };
        return ConverseRun {
            record: meter_record(req, &reason, reason.kind(), Default::default(), started),
            outcome: ConverseOutcome::Stopped {
                reason: Box::new(reason),
            },
        };
    }
    let mut ignore = |_: StreamPiece<'_>| {};
    let (reply, usage) = exchange(adapter, req, cancel, &mut ignore).await;
    match reply {
        Err(reason) => ConverseRun {
            record: meter_record(req, &reason, reason.kind(), usage, started),
            outcome: ConverseOutcome::Stopped {
                reason: Box::new(reason),
            },
        },
        Ok(reply) => {
            let checked = check_reply(&reply.text, reply.stop == StopReason::MaxTokens);
            // A reply arrived, so the request is charged like any completed one.
            let charged = Outcome::Refused;
            let (kind, outcome) = match checked {
                Ok(reply) => (OutcomeKind::Valid, ConverseOutcome::Valid { reply }),
                Err(problems) => (OutcomeKind::Invalid, ConverseOutcome::Invalid { problems }),
            };
            ConverseRun {
                record: meter_record(req, &charged, kind, usage, started),
                outcome,
            }
        }
    }
}
