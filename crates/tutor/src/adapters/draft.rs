//! The repair loop of the pack drafter (stage 05b): send the approved first draft, check
//! the reply with `Pack::check` and the drafter's rules, and while it is invalid and the
//! approved repair budget lasts, send back only the failing codes, paths and docs rows
//! with the previous reply. Stops on the first valid pack or returns a typed failure.
//! Every request is metered; an invalid draft is never returned as a pack.

use std::time::Instant;

use serde::Serialize;

use super::{Adapter, Cancel, Outcome, StopReason, exchange, meter_record};
use crate::consent::{ApprovedRequest, ConsentError, Preview};
use crate::generate::{
    DraftOrigin, DraftProblem, DraftRequest, GeneratedPack, GeneratedRecord, PROMPT_VERSION,
    approved_budget, check_reply, repair_request,
};
use crate::meter::{MeterRecord, OutcomeKind, Usage};

/// A streamed event of a draft run. `seq` increases over the whole run (all attempts).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftEvent {
    /// Request ID of the first draft (the run's identity for the event gate).
    pub request_id: String,
    /// 1, 2, 3, … within the run.
    pub seq: u64,
    /// Body.
    pub body: DraftEventBody,
}

/// Body of a draft event.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DraftEventBody {
    /// An attempt is about to be sent: the exact payload, destination and digest.
    AttemptStart {
        /// 1 for the first draft.
        attempt: u8,
        /// What is sent, byte for byte.
        preview: Box<Preview>,
    },
    /// Reply text as it arrives (unvalidated draft text, never shown as a lesson).
    Delta {
        /// Text.
        text: String,
    },
    /// An attempt ended.
    AttemptEnd {
        /// 1 for the first draft.
        attempt: u8,
        /// Whether its reply was a valid pack.
        valid: bool,
        /// Its problems (empty when valid or when the request ended without a reply).
        problems: Vec<DraftProblem>,
    },
    /// The single terminal event.
    Done {
        /// How the run ended.
        outcome: Box<DraftOutcome>,
    },
}

/// How a draft run ended. Serializes with a `code` next to the variant's fields:
/// `valid` for an accepted pack, `draft_invalid` when every attempt was invalid, the
/// stopping reason's code otherwise ([`DraftOutcome::code`]).
#[derive(Debug, Clone, PartialEq)]
pub enum DraftOutcome {
    /// A valid pack, marked generated.
    Accepted {
        /// The pack, its canonical JSON and its record.
        pack: Box<GeneratedPack>,
    },
    /// Every attempt was invalid: the last attempt's problems.
    Invalid {
        /// Requests sent.
        attempts: u8,
        /// Problems of the last reply.
        problems: Vec<DraftProblem>,
    },
    /// A request ended without a reply to check (refused, cancelled, timed out, consent
    /// refused at send time, transport failure). No further attempt is made.
    Stopped {
        /// The attempt that ended (1-based).
        attempt: u8,
        /// Why.
        reason: Box<Outcome>,
    },
}

/// The JSON form of [`DraftOutcome`]: the variant's fields plus its reason code.
#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
enum DraftOutcomeJson<'a> {
    Accepted {
        pack: &'a GeneratedPack,
        code: &'static str,
    },
    Invalid {
        attempts: u8,
        problems: &'a [DraftProblem],
        code: &'static str,
    },
    Stopped {
        attempt: u8,
        reason: &'a Outcome,
        code: &'static str,
    },
}

impl Serialize for DraftOutcome {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let code = self.code();
        match self {
            DraftOutcome::Accepted { pack } => DraftOutcomeJson::Accepted { pack, code },
            DraftOutcome::Invalid { attempts, problems } => DraftOutcomeJson::Invalid {
                attempts: *attempts,
                problems,
                code,
            },
            DraftOutcome::Stopped { attempt, reason } => DraftOutcomeJson::Stopped {
                attempt: *attempt,
                reason,
                code,
            },
        }
        .serialize(s)
    }
}

impl DraftOutcome {
    /// The stable reason code (docs/tutor.md, "Reason codes"): `valid` (accepted),
    /// `draft_invalid` (every attempt invalid) or the code of the reason that stopped
    /// the run.
    pub fn code(&self) -> &'static str {
        match self {
            DraftOutcome::Accepted { .. } => "valid",
            DraftOutcome::Invalid { .. } => "draft_invalid",
            DraftOutcome::Stopped { reason, .. } => reason.code(),
        }
    }
}

/// One attempt: its request, meter line and problems.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftAttempt {
    /// 1 for the first draft.
    pub attempt: u8,
    /// Digest of the payload sent.
    pub digest: String,
    /// Meter line (tokens and cost of this request).
    pub record: MeterRecord,
    /// Problems of the reply (empty when valid or without a reply).
    pub problems: Vec<DraftProblem>,
}

/// The result of [`draft_pack`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DraftRun {
    /// How the run ended (also sent as the terminal event).
    pub outcome: DraftOutcome,
    /// Every attempt in order; feed each `record` to the meter.
    pub attempts: Vec<DraftAttempt>,
}

/// Sends one event with the next sequence number.
fn push(
    emit: &mut (dyn FnMut(DraftEvent) + Send),
    run_id: &str,
    seq: &mut u64,
    body: DraftEventBody,
) {
    *seq += 1;
    emit(DraftEvent {
        request_id: run_id.to_string(),
        seq: *seq,
        body,
    });
}

/// The repair budget of `first` when it is the approved first draft of exactly `req`.
fn bound_budget(first: &ApprovedRequest, req: &DraftRequest) -> Option<u8> {
    approved_budget(first, req)
}

/// Runs the approved first draft of `req` and its repairs on `adapter`.
///
/// The approved request must be the first draft of exactly `req` (kind `pack_draft`,
/// attempt 0, the system text of [`crate::generate::PROMPT_VERSION`] and the user text
/// of `req` as sent to its destination); otherwise nothing is sent and the run stops
/// with `consent_refused`. Repairs derive from it (`{id}.r1`, `{id}.r2`, …) within the
/// approved `max_repairs`, each announced with its preview before it is sent.
pub async fn draft_pack(
    adapter: &dyn Adapter,
    first: &ApprovedRequest,
    req: &DraftRequest,
    cancel: &Cancel,
    emit: &mut (dyn FnMut(DraftEvent) + Send),
) -> DraftRun {
    let run_id = first.request_id().to_string();
    let mut seq = 0u64;
    let mut attempts: Vec<DraftAttempt> = Vec::new();

    let Some(max_repairs) = bound_budget(first, req) else {
        let reason = Outcome::ConsentRefused {
            error: ConsentError::WrongKind,
        };
        attempts.push(DraftAttempt {
            attempt: 1,
            digest: first.digest().to_string(),
            record: meter_record(
                first,
                &reason,
                reason.kind(),
                Usage::default(),
                Instant::now(),
            ),
            problems: Vec::new(),
        });
        let outcome = DraftOutcome::Stopped {
            attempt: 1,
            reason: Box::new(reason),
        };
        push(
            emit,
            &run_id,
            &mut seq,
            DraftEventBody::Done {
                outcome: Box::new(outcome.clone()),
            },
        );
        return DraftRun { outcome, attempts };
    };

    let mut current = first.clone();
    let mut attempt: u8 = 1;
    let outcome = loop {
        push(
            emit,
            &run_id,
            &mut seq,
            DraftEventBody::AttemptStart {
                attempt,
                preview: Box::new(preview_of(&current)),
            },
        );
        let started = Instant::now();
        let (reply, usage) = {
            let mut forward = |t: &str| {
                push(
                    emit,
                    &run_id,
                    &mut seq,
                    DraftEventBody::Delta {
                        text: t.to_string(),
                    },
                )
            };
            exchange(adapter, &current, cancel, &mut forward).await
        };
        let reply = match reply {
            Ok(r) => r,
            Err(reason) => {
                attempts.push(DraftAttempt {
                    attempt,
                    digest: current.digest().to_string(),
                    record: meter_record(&current, &reason, reason.kind(), usage, started),
                    problems: Vec::new(),
                });
                push(
                    emit,
                    &run_id,
                    &mut seq,
                    DraftEventBody::AttemptEnd {
                        attempt,
                        valid: false,
                        problems: Vec::new(),
                    },
                );
                break DraftOutcome::Stopped {
                    attempt,
                    reason: Box::new(reason),
                };
            }
        };
        let checked = check_reply(&reply.text, reply.stop == StopReason::MaxTokens, req);
        let (kind, problems) = match &checked {
            Ok(_) => (OutcomeKind::Valid, Vec::new()),
            Err(p) => (OutcomeKind::Invalid, p.clone()),
        };
        // A reply arrived, so the request is charged like any completed one.
        let charged = Outcome::Refused;
        attempts.push(DraftAttempt {
            attempt,
            digest: current.digest().to_string(),
            record: meter_record(&current, &charged, kind, usage, started),
            problems: problems.clone(),
        });
        push(
            emit,
            &run_id,
            &mut seq,
            DraftEventBody::AttemptEnd {
                attempt,
                valid: checked.is_ok(),
                problems,
            },
        );
        match checked {
            Ok(pack) => {
                let origin = DraftOrigin {
                    prompt_version: PROMPT_VERSION.to_string(),
                    provider: first.destination().provider,
                    model: first.destination().model.clone(),
                    request_id: first.request_id().to_string(),
                    attempts: attempt,
                    topic: req.topic.clone(),
                };
                let record = GeneratedRecord::new(&pack, origin);
                break DraftOutcome::Accepted {
                    pack: Box::new(GeneratedPack {
                        canonical_json: pack.canonical_json(),
                        pack,
                        record,
                    }),
                };
            }
            Err(problems) => {
                if attempt > max_repairs {
                    break DraftOutcome::Invalid {
                        attempts: attempt,
                        problems,
                    };
                }
                if cancel.is_cancelled() {
                    break DraftOutcome::Stopped {
                        attempt,
                        reason: Box::new(Outcome::Cancelled),
                    };
                }
                match repair_request(first, req, attempt, &reply.text, &problems) {
                    Ok(next) => current = next,
                    Err(error) => {
                        break DraftOutcome::Stopped {
                            attempt,
                            reason: Box::new(Outcome::ConsentRefused { error }),
                        };
                    }
                }
                attempt += 1;
            }
        }
    };
    push(
        emit,
        &run_id,
        &mut seq,
        DraftEventBody::Done {
            outcome: Box::new(outcome.clone()),
        },
    );
    DraftRun { outcome, attempts }
}

fn preview_of(req: &ApprovedRequest) -> Preview {
    let d = req.destination();
    Preview {
        request_id: req.request_id().to_string(),
        skill: req.skill(),
        kind: req.kind(),
        provider: d.provider,
        destination: d.label(),
        endpoint: d.endpoint.clone(),
        model: d.model.clone(),
        args: d.args.clone(),
        data_path: d.provider.data_path(),
        limits: req.limits(),
        system: req.payload().system.clone(),
        user: req.payload().user.clone(),
        digest: req.digest().to_string(),
    }
}
