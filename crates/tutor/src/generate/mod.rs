//! "Teach me X" (stage 05b, D-61): a model drafts a lesson pack on any topic, the core
//! validator accepts it or names the failing rules, and the draft is repaired a bounded
//! number of times. This module is pure (no I/O, builds for wasm32): the request, the
//! versioned prompt, the checks on a reply, the repair text and the host record of a
//! generated pack. The async loop that sends drafts is `adapters::draft_pack`.
//!
//! Flow: [`DraftRequest`] → [`prepare_draft`] (a `PreparedRequest` of kind `pack_draft`,
//! skill `lesson`; the learner sees the exact payload and the repair budget in its
//! preview and approves its digest with `consent::approve`) → `adapters::draft_pack`
//! (sends, runs [`check_reply`] on each reply, derives up to `max_repairs` repairs under
//! the same approval) → a [`GeneratedPack`] with its [`GeneratedRecord`] marked
//! `generated: true`, or a typed failure. Nothing invalid is ever returned as a pack.
//!
//! See docs/generation.md.

pub mod prompt;
pub mod rules;

use std::borrow::Cow;

use atlas_core::assessment::{AssessmentKind, AssessmentRun};
use atlas_core::model::{UtcMillis, check_id};
use atlas_core::pack::{CheckOptions, MAX_TEXT_CHARS, MAX_TITLE_CHARS, Pack};
use atlas_core::withdrawn::Withdrawn;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::consent::{
    ApprovedRequest, ConsentError, Destination, Limits, Payload, PrepareError, PreparedRequest,
    RequestKind, derive_repair, prepare_payload,
};
use crate::contract::extract_json;
use crate::policy::Activity;
use crate::practice::checks::check_task;
use crate::practice::problems::Problems;
use crate::registry::SkillId;

pub use prompt::{PROMPT_VERSION, repair_text, system_text, user_text};
pub use rules::{GENERATION_CODES, rule_for};

/// The skill a pack draft runs under: the lesson designer ("turns a topic into a sequence
/// of actions", trigger "opening a new topic"). Authorization, the model slot (strong)
/// and the meter use it; the output contract is the pack schema, not the lesson payload.
pub const DRAFT_SKILL: SkillId = SkillId::Lesson;

/// Repairs after the first draft unless the host asks for another number.
pub const DEFAULT_REPAIRS: u8 = 2;
/// Most repairs a host may grant with one approval.
pub const MAX_REPAIRS: u8 = 4;

/// Limits of one pack-draft request: a pack is longer than a skill reply, and a local
/// model on a CPU is slow. 120 s to the first output, 600 s in total, 8000 output tokens,
/// and at most the core's pack size (512 KiB): a longer reply is refused before parsing.
pub const DRAFT_LIMITS: Limits = Limits {
    first_output_ms: 120_000,
    total_ms: 600_000,
    max_output_tokens: 8000,
    max_output_bytes: atlas_core::limits::MAX_PACK_BYTES,
};

/// Longest topic, in characters.
pub const MAX_TOPIC_CHARS: usize = 200;
/// Longest goal, in characters.
pub const MAX_GOAL_CHARS: usize = 500;
/// Longest request ID of a first draft: repairs append `.r1` … `.r4` within the 64-byte
/// ID rule.
pub const MAX_DRAFT_REQUEST_ID: usize = 61;

/// The learner's level, as chosen on the start screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// No prior knowledge assumed.
    Beginner,
    /// Knows the basics.
    Intermediate,
    /// Wants harder applications.
    Advanced,
}

/// Where the learner's excerpt comes from (copied into the pack's source location).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SourceLocation {
    /// Pages `[first, last]`.
    Pages([u32; 2]),
    /// Lines `[first, last]`.
    Lines([u32; 2]),
    /// A named section.
    Section(String),
}

/// An excerpt the learner supplied (for example from a PDF, D-64).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftSource {
    /// Title of the material (1–120 characters).
    pub title: String,
    /// The excerpt (1–2000 characters, the pack's excerpt limit).
    pub text: String,
    /// Location inside the material.
    pub location: SourceLocation,
}

impl DraftSource {
    pub(crate) fn location_value(&self) -> Value {
        match &self.location {
            SourceLocation::Pages(p) => json!({ "pages": p }),
            SourceLocation::Lines(l) => json!({ "lines": l }),
            SourceLocation::Section(s) => json!({ "section": s }),
        }
    }
}

/// What the learner asked for. Every text is untrusted: it travels only inside the user
/// payload as JSON data, never in the system text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftRequest {
    /// The pack ID the host assigns (atlas-core ID rules); the draft must use it.
    pub pack_id: String,
    /// BCP 47 locale of the pack, for example `en`.
    pub locale: String,
    /// The topic as typed ("Pythagorean theorem"), 1–200 characters.
    pub topic: String,
    /// What the learner wants to be able to do, 0–500 characters.
    pub goal: String,
    /// The learner's level.
    pub level: Level,
    /// An optional excerpt to build on.
    pub source: Option<DraftSource>,
}

/// Why a draft request is refused before anything is prepared.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum RequestError {
    /// The pack ID breaks the ID rules.
    #[error("the pack ID is not valid")]
    PackId,
    /// The locale is not a BCP 47 tag like `en` or `en-GB`.
    #[error("the locale is not valid")]
    Locale,
    /// A text is empty where it is required, too long, or has control characters.
    #[error("the {field} text is empty, too long or has control characters")]
    Text {
        /// `topic`, `goal`, `source_title`, `source_text` or `source_section`.
        field: &'static str,
    },
    /// The excerpt holds a link or HTML; a pack may not, so the learner removes it first.
    #[error("the {field} text holds a link or HTML")]
    LinkOrMarkup {
        /// `topic`, `goal`, `source_title`, `source_text` or `source_section`.
        field: &'static str,
    },
    /// A page or line range is 0, reversed or beyond 1 000 000.
    #[error("the source location is not valid")]
    Location,
    /// More repairs than [`MAX_REPAIRS`].
    #[error("at most {max} repairs can be granted")]
    TooManyRepairs {
        /// [`MAX_REPAIRS`].
        max: u8,
    },
    /// The request ID is longer than [`MAX_DRAFT_REQUEST_ID`] characters.
    #[error("the request ID is too long for repairs")]
    RequestIdTooLong,
}

fn check_field(
    field: &'static str,
    text: &str,
    min: usize,
    max: usize,
) -> Result<(), RequestError> {
    let n = text.chars().count();
    let control = text
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t');
    if n < min || n > max || control || (min > 0 && text.trim().is_empty()) {
        return Err(RequestError::Text { field });
    }
    if rules::has_url(text) || rules::has_markup(text) {
        return Err(RequestError::LinkOrMarkup { field });
    }
    Ok(())
}

impl DraftRequest {
    /// Checks the request before it is shown or sent.
    pub fn check(&self) -> Result<(), RequestError> {
        check_id(&self.pack_id).map_err(|_| RequestError::PackId)?;
        let lang = self.locale.split('-').next().unwrap_or("");
        let locale_ok = (2..=3).contains(&lang.len())
            && lang.bytes().all(|b| b.is_ascii_lowercase())
            && self.locale.split('-').skip(1).all(|p| {
                (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric())
            })
            && self.locale.split('-').count() <= 4;
        if !locale_ok {
            return Err(RequestError::Locale);
        }
        check_field("topic", &self.topic, 1, MAX_TOPIC_CHARS)?;
        check_field("goal", &self.goal, 0, MAX_GOAL_CHARS)?;
        if let Some(src) = &self.source {
            check_field("source_title", &src.title, 1, MAX_TITLE_CHARS)?;
            check_field("source_text", &src.text, 1, MAX_TEXT_CHARS)?;
            match &src.location {
                SourceLocation::Pages([a, b]) | SourceLocation::Lines([a, b]) => {
                    if *a == 0 || a > b || *b > 1_000_000 {
                        return Err(RequestError::Location);
                    }
                }
                SourceLocation::Section(s) => check_field("source_section", s, 1, MAX_TITLE_CHARS)?,
            }
        }
        Ok(())
    }
}

/// Why a draft cannot be prepared.
#[derive(Debug, Clone, PartialEq, thiserror::Error, Serialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum DraftPrepareError {
    /// The learner's request is refused.
    #[error(transparent)]
    Request(#[from] RequestError),
    /// Authorization, request ID or destination refused (as for any skill).
    #[error(transparent)]
    Prepare(#[from] PrepareError),
}

/// Prepares the first draft of `req` for the consent sheet: system text of
/// [`PROMPT_VERSION`], the request as user JSON, skill [`DRAFT_SKILL`], kind `pack_draft`
/// with `max_repairs` (part of the digest, shown in the preview). For a CLI destination
/// every `@` becomes U+FF20 as for any skill request.
pub fn prepare_draft(
    request_id: &str,
    activity: Activity,
    req: &DraftRequest,
    destination: Destination,
    limits: Limits,
    max_repairs: u8,
) -> Result<PreparedRequest, DraftPrepareError> {
    req.check()?;
    if max_repairs > MAX_REPAIRS {
        return Err(RequestError::TooManyRepairs { max: MAX_REPAIRS }.into());
    }
    if request_id.len() > MAX_DRAFT_REQUEST_ID {
        return Err(RequestError::RequestIdTooLong.into());
    }
    Ok(prepare_payload(
        request_id,
        DRAFT_SKILL,
        RequestKind::PackDraft {
            attempt: 0,
            max_repairs,
        },
        activity,
        destination,
        limits,
        Payload {
            system: system_text().to_string(),
            user: user_text(req),
        },
    )?)
}

/// Builds repair `repair` (1-based) of the approved first draft `first` of `req`: the
/// [`repair_text`] of the previous reply and its problems, request ID `{id}.r{repair}`,
/// the same destination, limits and system text, its own digest. It is covered by the
/// first approval only while `repair` is within the `max_repairs` the learner approved
/// (`RepairNotGranted` otherwise). `adapters::draft_pack` calls it; a host that runs
/// its own loop can too.
pub fn repair_request(
    first: &ApprovedRequest,
    req: &DraftRequest,
    repair: u8,
    previous: &str,
    problems: &[DraftProblem],
) -> Result<ApprovedRequest, ConsentError> {
    // Review 05b: a repair carries the request's texts again, so it must be the request
    // the learner approved, byte for byte (as `draft_pack` checks before the first send).
    let Some(max_repairs) = approved_budget(first, req) else {
        return Err(ConsentError::WrongKind);
    };
    derive_repair(
        first,
        repair,
        repair_text(req, repair, max_repairs, previous, problems),
    )
}

/// The repair budget of `first` when it is the approved first draft of exactly `req`:
/// kind `pack_draft` with attempt 0, the system text of [`PROMPT_VERSION`] and the user
/// text of `req`, both as sent to the approved destination.
pub fn approved_budget(first: &ApprovedRequest, req: &DraftRequest) -> Option<u8> {
    let RequestKind::PackDraft {
        attempt: 0,
        max_repairs,
    } = first.kind()
    else {
        return None;
    };
    let expected = Payload {
        system: system_text().to_string(),
        user: user_text(req),
    }
    .for_destination(first.destination());
    (&expected == first.payload()).then_some(max_repairs)
}

/// One failing rule of a draft: a code (docs/packs.md or docs/generation.md) and a JSON
/// Pointer into the draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DraftProblem {
    /// Stable code.
    pub code: &'static str,
    /// JSON Pointer (`""` is the whole reply).
    pub path: String,
}

impl DraftProblem {
    pub(crate) fn new(code: &'static str, path: &str) -> DraftProblem {
        DraftProblem {
            code,
            path: path.to_string(),
        }
    }
}

/// Removes the marks of linked meaning from the title and the tasks, keeping them in the
/// explanations. Sources stay: their text is the learner's, word for word.
fn clean_marks(draft: &mut Value) {
    if let Some(Value::String(title)) = draft.get_mut("title") {
        *title = atlas_core::marks::strip(title);
    }
    let tasks = draft.get_mut("tasks").and_then(Value::as_array_mut);
    for task in tasks.into_iter().flatten() {
        if let Some(task) = task.as_object_mut() {
            atlas_core::marks::clean_fields(task);
        }
    }
}

/// The checks of model-written tasks on a draft ([`check_task`]), the same as in a practice,
/// and the draft as a pack: without `calc`, which no pack has. A text that is no schema 2
/// object within the limits is left to the core as it is.
fn check_tasks(text: &str) -> (Cow<'_, str>, Vec<DraftProblem>) {
    let limits = (
        atlas_core::limits::MAX_PACK_BYTES,
        atlas_core::limits::MAX_PACK_DEPTH,
    );
    let as_it_is = (Cow::Borrowed(text), Vec::new());
    if atlas_core::limits::check_json_limits(text, limits.0, limits.1).is_err() {
        return as_it_is;
    }
    let Ok(mut draft) = serde_json::from_str::<Value>(text) else {
        return as_it_is;
    };
    if draft.get("schema").and_then(Value::as_u64) != Some(2) {
        return as_it_is;
    }
    let mut out = Problems::default();
    clean_marks(&mut draft);
    let tasks = draft.get_mut("tasks").and_then(Value::as_array_mut);
    for (i, task) in tasks.into_iter().flatten().enumerate() {
        let Some(task) = task.as_object_mut() else {
            continue;
        };
        let path = format!("/tasks/{i}");
        check_task(task, &path, &mut out);
        // The core knows variants, a lesson draft is not asked for them: unchecked ones
        // must not come in with it.
        if task.contains_key("variants") {
            out.push("unknown_field", &format!("{path}/variants"));
        }
    }
    (Cow::Owned(draft.to_string()), out.into_vec(false))
}

/// Checks one reply: the JSON is the whole reply or the inside of one surrounding code
/// fence (as for skill outputs; prose around it is refused as `json_syntax`, never
/// searched), then `Pack::check_generated` (size and depth limits before parsing, every
/// schema rule, 3 to 8 tasks, no goal that rests on guessable answers alone), then the drafter's rules ([`GENERATION_CODES`])
/// and the checks of model-written tasks. `truncated` is true when the
/// provider stopped at the token limit. Returns the validated pack or every problem.
pub fn check_reply(
    reply: &str,
    truncated: bool,
    req: &DraftRequest,
) -> Result<Pack, Vec<DraftProblem>> {
    let (draft, task_problems) = check_tasks(extract_json(reply));
    let text = draft.as_ref();
    let report = Pack::check_generated(text);
    let mut problems: Vec<DraftProblem> = report
        .problems
        .iter()
        .map(|p| DraftProblem {
            code: p.code,
            path: rules::cut_chars(&p.path, rules::MAX_PATH_CHARS).to_string(),
        })
        .collect();
    // The drafter's rules run only on a draft the core could read as a schema 2 object:
    // a text over the limits is never parsed, and a refusal of the whole document
    // (syntax, schema, shape) or a capped report is repaired first.
    let structural = problems.iter().any(|p| {
        matches!(
            p.code,
            "too_large"
                | "too_deep"
                | "json_syntax"
                | "unsupported_schema"
                | "shape"
                | "too_many_issues"
        )
    });
    if !structural && let Ok(v) = serde_json::from_str::<Value>(text) {
        let (extra, omitted) = rules::generation_problems(&v, req);
        problems.extend(extra);
        problems.extend(task_problems);
        if omitted > 0 {
            // The core's code for a capped report; the rest are counted in the repair text.
            problems.push(DraftProblem::new("too_many_issues", ""));
        }
    }
    if problems.is_empty() {
        return Pack::parse_with(text, &CheckOptions::GENERATED)
            .map_err(|_| vec![DraftProblem::new("invalid", "")]);
    }
    if truncated {
        problems.insert(0, DraftProblem::new("reply_truncated", ""));
    }
    Err(problems)
}

/// Where a generated pack came from (the host keeps it with the pack).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftOrigin {
    /// [`PROMPT_VERSION`] of the prompt that drafted it.
    pub prompt_version: String,
    /// Provider of the destination.
    pub provider: crate::consent::ProviderKind,
    /// Model name.
    pub model: String,
    /// Request ID of the first draft.
    pub request_id: String,
    /// Requests sent (1 = valid on the first try).
    pub attempts: u8,
    /// The learner's topic, as typed.
    pub topic: String,
}

/// The placement run that cleared the generated mark.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementPass {
    /// Assessment run ID.
    pub run_id: String,
    /// When the run finished.
    pub finished_utc: UtcMillis,
    /// Correct items.
    pub score: u32,
    /// Items.
    pub total: u32,
}

/// The host record of a generated pack (D-61), stored next to the pack by digest.
/// `generated` stays true until the learner passes the pack's placement check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedRecord {
    /// Pack ID.
    pub pack_id: String,
    /// Pack revision.
    pub rev: u32,
    /// Pack digest (`Pack::digest`).
    pub digest: String,
    /// True while the pack is unconfirmed: views label it "generated".
    pub generated: bool,
    /// How it was drafted.
    pub origin: DraftOrigin,
    /// The placement run that cleared the mark, once it did.
    pub placement: Option<PlacementPass>,
}

/// Why a placement run does not clear the generated mark. Nothing changes on error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum ClearError {
    /// The pack is not the one of this record (ID, revision or digest differ).
    #[error("the pack is not the one of this record")]
    WrongPack,
    /// The run is not a placement check.
    #[error("the run is not a placement check")]
    NotPlacement,
    /// The run has not finished.
    #[error("the placement run has not finished")]
    NotFinished,
    /// An item of the run is not a task of this pack (prompt or answer key differ).
    #[error("item {id} is not a task of this pack")]
    ForeignItem {
        /// Item ID.
        id: String,
    },
    /// A goal of the pack was not part of the run.
    #[error("goal {id} was not checked")]
    GoalNotChecked {
        /// Goal task ID.
        id: String,
    },
    /// The run holds two items with the same ID.
    #[error("item {id} appears more than once")]
    DuplicateItem {
        /// Item ID.
        id: String,
    },
    /// A goal was answered wrong.
    #[error("goal {id} was not passed")]
    GoalNotPassed {
        /// Goal task ID.
        id: String,
    },
}

impl GeneratedRecord {
    /// The record of a freshly accepted draft: `generated: true`, no placement yet.
    pub fn new(pack: &Pack, origin: DraftOrigin) -> GeneratedRecord {
        GeneratedRecord {
            pack_id: pack.id().as_str().to_string(),
            rev: pack.rev().0,
            digest: pack.digest().to_string(),
            generated: true,
            origin,
            placement: None,
        }
    }

    /// Clears the generated mark with a placement run. Business rule: the mark clears
    /// only when a finished placement run built from this exact pack (every item has the
    /// prompt and answer key of the pack task with its ID, and no ID twice) included every
    /// goal of the pack and the learner answered every goal item correctly. Prerequisite
    /// items may be wrong. Idempotent: a cleared record keeps its first passing run.
    pub fn clear_with_placement(
        &mut self,
        pack: &Pack,
        run: &AssessmentRun,
        gone: &Withdrawn,
    ) -> Result<(), ClearError> {
        if pack.id().as_str() != self.pack_id
            || pack.rev().0 != self.rev
            || pack.digest() != self.digest
        {
            return Err(ClearError::WrongPack);
        }
        if !self.generated {
            return Ok(());
        }
        if run.kind() != AssessmentKind::Placement {
            return Err(ClearError::NotPlacement);
        }
        let result = run.result().map_err(|_| ClearError::NotFinished)?;
        // Review 05b: every item once, so a second, wrong copy of a goal cannot hide.
        let mut seen = std::collections::BTreeSet::new();
        for item in &result.items {
            if !seen.insert(item.id.as_str()) {
                return Err(ClearError::DuplicateItem {
                    id: item.id.as_str().to_string(),
                });
            }
        }
        for item in &result.items {
            let matches = pack
                .task(&item.id)
                .is_some_and(|t| t.prompt == item.prompt && t.answer == item.expected);
            if !matches {
                return Err(ClearError::ForeignItem {
                    id: item.id.as_str().to_string(),
                });
            }
        }
        // A goal task the learner withdrew is in no run; one of the others must be there.
        let all_gone = pack.goals().iter().all(|g| gone.holds(pack.id(), g));
        for goal in pack.goals() {
            if !all_gone && gone.holds(pack.id(), goal) {
                continue;
            }
            match result.items.iter().find(|i| &i.id == goal) {
                None => {
                    return Err(ClearError::GoalNotChecked {
                        id: goal.as_str().to_string(),
                    });
                }
                Some(i) if !i.correct => {
                    return Err(ClearError::GoalNotPassed {
                        id: goal.as_str().to_string(),
                    });
                }
                Some(_) => {}
            }
        }
        self.generated = false;
        self.placement = Some(PlacementPass {
            run_id: run.id().as_str().to_string(),
            finished_utc: result.finished_utc,
            score: result.score,
            total: result.total,
        });
        Ok(())
    }
}

/// A validated generated pack: the pack, its canonical JSON (what the host stores, by
/// digest) and its record with `generated: true`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedPack {
    /// The validated pack.
    pub pack: Pack,
    /// `Pack::canonical_json`, the stored body.
    pub canonical_json: String,
    /// The host record.
    pub record: GeneratedRecord,
}

impl Serialize for GeneratedPack {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("GeneratedPack", 2)?;
        st.serialize_field("canonical_json", &self.canonical_json)?;
        st.serialize_field("record", &self.record)?;
        st.end()
    }
}
