//! Atlas domain core.
//!
//! Pure and deterministic: no I/O, no clock reads, no unseeded randomness, no hash-order
//! iteration, no platform APIs. Identifiers and time are passed in by the caller. The
//! same source is compiled for the native host (`atlas-desktop`) and for
//! `wasm32-unknown-unknown` (`atlas-web`), so both compute identical results.
//!
//! Module map (details in `docs/core.md`):
//!
//! - [`model`]: typed identifiers, injected time, modes and the assistance policy.
//! - [`limits`]: size and nesting limits for untrusted JSON.
//! - [`pack`]: lesson pack schema, parsing, validation, digests and catalog.
//! - [`scene`]: parameter domains, validated scene states, tables and solids.
//! - [`answer`]: answers, answer keys, grading and feedback.
//! - [`expr`]: the safe arithmetic grammar of expression answers and function plots.
//! - [`session`]: sessions, drafts, hints, attempts, receipts and evidence.
//! - [`assessment`]: seeded exam and check runs with locked help.
//! - [`plan`]: budgets, prerequisite order, proposals, placement, apply and undo.
//! - [`review`]: the review scheduler trait, honest grades and their rating rule.
//! - [`schedule`]: FSRS-6, the due queue, delayed transfers and the repair rule.
//! - [`offer`]: when a card is offered, and practice ahead of time.
//! - [`evidence`]: the learner's reasoning and confidence, and calibration.
//! - [`history`]: stored review answers and evidence, and the derivations both hosts share.
//! - [`memory`]: what a miss, a success and a review do to the memory, and which version
//!   of a task comes next.
//! - [`places`]: subjects, folders, test dates and the local calendar.
//! - [`firm`]: how firmly a skill sits.
//! - [`goals`]: goals, their steps and the one that comes next.
//! - [`map`]: the knowledge map and the plan graph.
//! - [`lab`]: the solids lab pack and its live readings.
//! - [`port`]: wire version 1 requests, responses and error envelopes.
//! - [`rng`]: the seeded generator used for item order and variants.
//! - [`digest`]: SHA-256 content digests.
//!
//! # Example
//!
//! Parse the reference pack, start a guided session, submit a wrong and then a correct
//! answer. Identifiers and time are supplied by the caller.
//!
//! ```
//! use atlas_core::answer::{Answer, Feedback};
//! use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
//! use atlas_core::pack::Pack;
//! use atlas_core::scene::{SceneKind, SceneState};
//! use atlas_core::session::{Evidence, Session};
//!
//! let pack = Pack::parse(include_str!("../../../reference/contracts/parabola.json"))?;
//! let task = TaskId::new("shift")?;
//! let mut session = Session::begin(SessionId::new("s1")?, &pack, &task, Mode::Guided, 7)?;
//! let answer = |v: [i32; 3]| SceneState::new(SceneKind::VertexForm, &v).map(Answer::Scene);
//!
//! let wrong = session.submit(ClientEventId::new("e1")?, answer([2, 0, 0])?, AttemptId::new("a1")?, UtcMillis(1))?;
//! assert_eq!(wrong.receipt.correct, Some(false));
//! assert_eq!(wrong.receipt.feedback, Some(Feedback::CheckParameter { param: "h".into() }));
//!
//! let right = session.submit(ClientEventId::new("e2")?, answer([2, 2, -1])?, AttemptId::new("a2")?, UtcMillis(2))?;
//! assert_eq!(right.receipt.solved, Some(true));
//! assert_eq!(session.evidence(), Evidence::AfterRetries);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod answer;
pub mod assessment;
pub mod board;
pub mod digest;
pub mod evidence;
pub mod expr;
pub mod firm;
pub mod goals;
pub mod history;
pub mod lab;
pub mod limits;
pub mod map;
pub mod marks;
pub mod memory;
pub mod model;
pub mod offer;
pub mod pack;
pub mod params;
pub mod pedagogy;
pub mod places;
pub mod plan;
pub mod port;
pub mod review;
pub mod rng;
pub mod scene;
pub mod schedule;
pub mod session;
pub mod withdrawn;
