//! # atlas-tutor
//!
//! The tutor of Atlas (stage 05, adapter layer): the twenty skills of the registry, mode
//! gating, consent, output contracts, a deterministic local tutor, model slots, a usage
//! and cost meter and, with the default `adapters` feature, adapters for the Anthropic
//! Messages API, OpenAI-compatible chat completions, Ollama, `claude -p`, Gemini CLI,
//! Codex CLI and a custom CLI behind one streaming trait.
//!
//! The request lifecycle of reference HARNESS.md maps onto this crate:
//!
//! 1. Authorize: [`policy::authorize`] (solo, review, exam and running assessments are
//!    refused before any context is built).
//! 2. Select: the host builds a [`context::SkillContext`]; [`local::run`] answers locally
//!    where it can.
//! 3. Preview: [`consent::prepare`] builds the exact payload and destination and its
//!    digest; [`consent::approve`] needs an approval naming that digest.
//! 4. Generate: `adapters::run` streams from an adapter under the limits, with
//!    cancellation and exactly one terminal event.
//! 5. Validate: [`contract::validate`] parses and recomputes; a model never decides
//!    correctness.
//! 6. Commit: the host stores the validated output; [`meter::MeterRecord`] is the log line.
//!
//! Without default features the crate has no I/O and builds for wasm32.
//!
//! See docs/tutor.md for the API the UI and the pack drafter (stage 05b) use.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod chat;
pub mod consent;
pub mod context;
pub mod contract;
pub mod converse;
pub mod generate;
pub mod local;
pub mod meter;
pub mod places;
pub mod policy;
pub mod practice;
pub mod registry;
pub mod secret;
pub mod slots;
pub mod task_context;

#[cfg(feature = "adapters")]
pub mod adapters;
