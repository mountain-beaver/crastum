//! Stage 04 bindings (docs/learning.md): review queue and review answers under FSRS,
//! evidence fields, calibration, the knowledge map, the plan graph, mixed-topic checks and
//! the solids lab. Stateless like the rest of this crate: the web store keeps the
//! learner's history in the same shapes as the native export (`reviews` entries
//! `{skill, memory}`, `ReviewAnswerRecord`, `EvidenceRecord`, session and run snapshots)
//! and passes what each call needs. Every rule runs in `atlas_core`, through the same
//! functions the native store calls.

use std::collections::{BTreeMap, BTreeSet};

use atlas_core::answer::Answer;
use atlas_core::assessment::{AssessmentKind, AssessmentRun, mixed_items};
use atlas_core::board::name_of;
use atlas_core::evidence::{AnswerEvidence, EvidenceError, TopicCalibration, calibration};
use atlas_core::history::{
    EvidenceRecord, GradedReview, ReviewAnswerRecord, RunOf, calibration_records, receipt_for,
    review_attempt_id, task_evidence,
};
use atlas_core::lab::{LabControls, LabReading};
use atlas_core::map::{KnowledgeMap, PlanGraph, knowledge_map_without, plan_graph};
use atlas_core::memory::{session_move, variant_to_show};
use atlas_core::model::{NodeId, PackId, RunId, TaskId, UtcMillis};
use atlas_core::pack::{Pack, PackSummary, TaskView};
use atlas_core::places::Scope;
use atlas_core::review::{ReviewScheduler, ReviewState};
use atlas_core::schedule::{
    DEFAULT_DAILY_LIMIT, Fsrs, MAX_DAILY_LIMIT, QueueItem, ReviewError, ReviewKind, ReviewReceipt,
    read_review_answer, review_answer, today,
};
use atlas_core::session::{Session, SessionError};
use atlas_core::withdrawn::{Withdrawn, skill_parts};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::places::{Facts, FolderFact, Loaded, ThreadFact, check_scope, load};
use super::{Res, WebError, builtin, restore_book, seed_for};

/// Most snapshots or records one history request may carry. A resource guard, not a
/// retention limit: the web store revalidates its whole history on every write, so this
/// must stay above anything `localStorage` can hold (about 5 MiB per origin; the smallest
/// stored review answer or evidence record is over 100 bytes plus its key, so well under
/// 50,000 of them fit). A full store ends in `storage_full`, never in a refused history.
pub const MAX_HISTORY_ITEMS: usize = 100_000;
/// Most generated pack texts one request may carry.
pub const MAX_GENERATED_PACKS: usize = 200;
/// Largest request of the history bindings (`reviewQueue`, `knowledgeMap`,
/// `calibration`), which carry session snapshots: 32 MiB, far above what the web store's
/// `localStorage` can hold (a native backup may be larger).
pub const MAX_HISTORY_REQUEST_BYTES: usize = 32 * 1024 * 1024;

/// Parses a history request under its own, larger size limit.
pub(crate) fn parse_history<T: serde::de::DeserializeOwned>(text: &str) -> Res<T> {
    if text.len() > MAX_HISTORY_REQUEST_BYTES {
        return Err(WebError::invalid("request", "is too large"));
    }
    serde_json::from_str(text).map_err(|_| WebError::invalid("request", "does not fit the command"))
}

// ---- shared ---------------------------------------------------------------------------

/// A pack named by the request: a built-in (or the lab) by identifier and revision, or a
/// generated pack by its text (validated by the core).
fn pack_from(id: Option<&str>, rev: Option<u32>, text: Option<&str>) -> Res<Pack> {
    match (id, rev, text) {
        (_, _, Some(t)) => {
            let p = Pack::parse(t).map_err(WebError::pack)?;
            // Built-in and lab packs are authoritative: never taken from request text.
            if p.id().as_str().starts_with("atlas.") {
                return Err(WebError::invalid(
                    "pack",
                    "a built-in pack is named by pack_id and pack_rev, not sent as text",
                ));
            }
            if id.is_some_and(|i| i != p.id().as_str()) || rev.is_some_and(|r| r != p.rev().0) {
                return Err(WebError::invalid(
                    "pack",
                    "does not match pack_id and pack_rev",
                ));
            }
            Ok(p)
        }
        (Some(i), Some(r), None) => builtin(i, r).cloned(),
        _ => Err(WebError::invalid(
            "pack",
            "needs pack_id and pack_rev, or pack",
        )),
    }
}

/// The packs a history may name: built-ins, the lab, and the given generated packs.
pub(crate) fn known_packs(texts: &[String]) -> Res<Vec<Pack>> {
    if texts.len() > MAX_GENERATED_PACKS {
        return Err(WebError::invalid("packs", "has too many entries"));
    }
    let mut out = super::builtin_packs()?.to_vec();
    out.push(atlas_core::lab::solids_pack().map_err(WebError::pack)?);
    // After the current ones: a lookup by identifier alone takes the first match.
    out.extend(super::retired_packs()?);
    for t in texts {
        let p = Pack::parse(t).map_err(WebError::pack)?;
        if p.id().as_str().starts_with("atlas.") {
            return Err(WebError::invalid(
                "packs",
                "a generated pack cannot use the atlas. namespace",
            ));
        }
        out.push(p);
    }
    Ok(out)
}

pub(crate) fn checked(e: Option<AnswerEvidence>) -> Res<Option<AnswerEvidence>> {
    match e {
        None => Ok(None),
        Some(e) => e.normalized().map_err(|cause| {
            WebError::invalid(
                "evidence",
                match cause {
                    EvidenceError::ReasoningTooLong { .. } => {
                        "reasoning is longer than 2000 characters"
                    }
                    EvidenceError::ReasoningControl => "reasoning contains a control character",
                    EvidenceError::ConfidenceRange { .. } => "confidence must be 1 to 5",
                },
            )
        }),
    }
}

pub(crate) fn limit_items<T>(field: &'static str, v: &[T]) -> Res<()> {
    if v.len() > MAX_HISTORY_ITEMS {
        return Err(WebError::invalid(field, "has too many entries"));
    }
    Ok(())
}

/// The withdrawn tasks a request names.
pub(crate) fn withdrawn(skills: &[String]) -> Res<Withdrawn> {
    limit_items("withdrawn", skills)?;
    Ok(Withdrawn::of(skills.iter().map(String::as_str)))
}

/// `withdrawnList`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawnRequest {
    /// The skills to name.
    pub withdrawn: Vec<String>,
    /// Generated packs among them (their text).
    #[serde(default)]
    pub packs: Vec<String>,
}

/// What a withdrawn task is called and asks.
#[derive(Debug, Serialize)]
pub struct WithdrawnName {
    /// Pack.
    pub pack_id: String,
    /// Task.
    pub task_id: String,
    /// Its name.
    pub title: String,
    /// Its question.
    pub prompt: String,
}

/// Names tasks in the order given; one that is not here is left out.
pub fn withdrawn_list(r: WithdrawnRequest) -> Res<Vec<WithdrawnName>> {
    limit_items("withdrawn", &r.withdrawn)?;
    let packs = known_packs(&r.packs)?;
    let name = |skill: &String| {
        let (pack_id, task_id) = skill_parts(skill)?;
        let named = packs.iter().filter(|p| p.id() == &pack_id);
        let pack = named.max_by_key(|p| p.rev())?;
        Some(WithdrawnName {
            title: name_of(pack, &task_id)?,
            prompt: pack.resolve(&task_id)?.prompt.clone(),
            pack_id: pack_id.as_str().to_owned(),
            task_id: task_id.as_str().to_owned(),
        })
    };
    Ok(r.withdrawn.iter().filter_map(name).collect())
}

pub(crate) fn sessions(snapshots: &[String]) -> Res<Vec<Session>> {
    limit_items("sessions", snapshots)?;
    snapshots
        .iter()
        .map(|s| serde_json::from_str(s).map_err(|_| WebError::corrupt("session snapshot")))
        .collect()
}

pub(crate) fn graded(packs: &[Pack], records: &[ReviewAnswerRecord]) -> Res<Vec<GradedReview>> {
    limit_items("review_answers", records)?;
    records
        .iter()
        .map(|r| {
            let p = packs
                .iter()
                .find(|p| p.id().as_str() == r.pack.0 && p.rev().0 == r.pack.1)
                .ok_or_else(|| WebError::corrupt("review answer pack"))?;
            let receipt = receipt_for(p, r).map_err(|_| WebError::corrupt("review answer"))?;
            Ok(GradedReview {
                client_event: r.client_event.clone(),
                receipt,
                at: UtcMillis(r.submitted_utc),
                variant: r.variant,
            })
        })
        .collect()
}

/// A stored run: its snapshot and, for a single-pack run, the pack identifier.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredRun {
    /// The run snapshot.
    pub snapshot: String,
    /// The pack of a single-pack run (as given to `runStart`); absent for a mixed check.
    #[serde(default)]
    pub pack_id: Option<String>,
}

fn runs(stored: &[StoredRun]) -> Res<Vec<(AssessmentRun, Option<PackId>)>> {
    limit_items("runs", stored)?;
    stored
        .iter()
        .map(|r| {
            let run: AssessmentRun =
                serde_json::from_str(&r.snapshot).map_err(|_| WebError::corrupt("run snapshot"))?;
            let pack = r
                .pack_id
                .as_ref()
                .map(|p| {
                    PackId::new(p.clone())
                        .map_err(|_| WebError::invalid("pack_id", "is not an identifier"))
                })
                .transpose()?;
            Ok((run, pack))
        })
        .collect()
}

fn run_refs(v: &[(AssessmentRun, Option<PackId>)]) -> Vec<RunOf<'_>> {
    v.iter()
        .map(|(run, pack)| RunOf {
            run,
            pack: pack.as_ref(),
        })
        .collect()
}

fn review_error(e: ReviewError) -> WebError {
    match e {
        ReviewError::UnknownTask => WebError::not_found("task"),
        ReviewError::GuessableTransfer => WebError::invalid(
            "kind",
            "a delayed transfer needs a task with a produced answer",
        ),
        ReviewError::InvalidAnswer { error } => {
            WebError::session(SessionError::InvalidAnswer { error })
        }
        ReviewError::GradeMismatch => WebError::corrupt("review answer"),
    }
}

// ---- evidence -------------------------------------------------------------------------

/// `{evidence}` → the stored form (`null` when empty) or `invalid`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRequest {
    /// Reasoning and confidence as typed.
    pub evidence: AnswerEvidence,
}

/// Validates and normalizes evidence (CRLF to LF, blank to absent).
pub fn evidence_check(r: EvidenceRequest) -> Res<Option<AnswerEvidence>> {
    checked(Some(r.evidence))
}

/// The evidence record of a session attempt, after a submission that was not a replay.
pub(crate) fn attempt_evidence(
    attempt_id: &str,
    topic: &str,
    e: Option<AnswerEvidence>,
    now: i64,
) -> Option<EvidenceRecord> {
    e.map(|evidence| EvidenceRecord {
        attempt_id: Some(attempt_id.to_owned()),
        run_id: None,
        item: None,
        topic: topic.to_owned(),
        evidence,
        recorded_utc: now,
    })
}

/// Checks evidence of a repeated event against what was stored with it.
pub(crate) fn same_evidence(
    given: Option<&AnswerEvidence>,
    stored: Option<&AnswerEvidence>,
) -> Res<()> {
    let stored = checked(stored.cloned())?;
    if atlas_core::evidence::evidence_digest(given)
        != atlas_core::evidence::evidence_digest(stored.as_ref())
    {
        return Err(WebError::new(
            "conflict",
            "this event was recorded with other reasoning or confidence",
            json!({"error": "conflict", "detail": "this event was recorded with other reasoning or confidence"}),
        ));
    }
    Ok(())
}

pub(crate) use checked as checked_evidence;

// ---- review ---------------------------------------------------------------------------

/// `{snapshot, state?, counted?}` → `{skill, state, counted}`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionReviewRequest {
    /// The session snapshot after a (not replayed) submission or opened solution.
    pub snapshot: String,
    /// The stored review state of the skill, if any.
    #[serde(default)]
    pub state: Option<ReviewState>,
    /// Whether a miss of this session already moved the memory: the store keeps it beside
    /// the session. Absent (a session from before this rule) is no.
    #[serde(default)]
    pub counted: bool,
}

/// The review memory after a lesson submission.
#[derive(Debug, Serialize)]
pub struct SessionReviewReply {
    /// `pack/task`.
    pub skill: String,
    /// The new state to store, or `null` when nothing changes.
    pub state: Option<ReviewState>,
    /// Whether a miss of this session has moved the memory by now, to store beside it.
    pub counted: bool,
}

/// Moves the skill's review memory after the latest event of a session (a submission or an
/// opened solution), with the rule the native store applies.
pub fn session_review_next(r: SessionReviewRequest) -> Res<SessionReviewReply> {
    let s: Session =
        serde_json::from_str(&r.snapshot).map_err(|_| WebError::corrupt("session snapshot"))?;
    let next = session_move(&Fsrs::default(), &s, r.state.as_ref(), r.counted);
    Ok(SessionReviewReply {
        skill: format!("{}/{}", s.pack().id.as_str(), s.task_id().as_str()),
        counted: r.counted || next.as_ref().is_some_and(|m| m.miss.is_some()),
        state: next.map(|m| m.state),
    })
}

/// What the web store holds under a review answer's event.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recorded {
    /// The stored record.
    pub record: ReviewAnswerRecord,
    /// The stored evidence, if any.
    #[serde(default)]
    pub evidence: Option<AnswerEvidence>,
}

/// `reviewAnswer`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewAnswerRequest {
    /// Pack.
    pub pack_id: String,
    /// Revision.
    pub pack_rev: u32,
    /// A generated pack's text (absent for built-ins).
    #[serde(default)]
    pub pack: Option<String>,
    /// Task.
    pub task_id: TaskId,
    /// Review or delayed transfer (from the queue item).
    pub kind: ReviewKind,
    /// Client event.
    pub client_event: String,
    /// The answer.
    pub answer: Answer,
    /// Reasoning and confidence (never graded).
    #[serde(default)]
    pub evidence: Option<AnswerEvidence>,
    /// The version of the task that was shown (from the queue item); 0 is the task itself.
    #[serde(default)]
    pub variant: u8,
    /// The skill's stored review state, if any.
    #[serde(default)]
    pub state: Option<ReviewState>,
    /// What the store already holds under `client_event`, if anything.
    #[serde(default)]
    pub recorded: Option<Recorded>,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// A graded review answer and what to store.
#[derive(Debug, Serialize)]
pub struct ReviewAnswerReply {
    /// The core receipt.
    pub receipt: ReviewReceipt,
    /// True when the event was already recorded with this request: store nothing.
    pub replayed: bool,
    /// The skill (`pack/task`).
    pub skill: String,
    /// The skill's new review state (the given one on a replay).
    pub state: Option<ReviewState>,
    /// The record to store under the event.
    pub record: ReviewAnswerRecord,
    /// The evidence record to store, if any.
    pub evidence: Option<EvidenceRecord>,
}

/// Grades one review answer through the core. A repeated event with the same request
/// replays the receipt; with another request it is a `conflict` (as the native store).
pub fn review_answer_web(r: ReviewAnswerRequest) -> Res<ReviewAnswerReply> {
    atlas_core::model::ClientEventId::new(r.client_event.clone()).map_err(|_| {
        WebError::invalid(
            "client_event",
            "must be 1-64 characters of A-Z a-z 0-9 . _ -",
        )
    })?;
    let evidence = checked(r.evidence)?;
    if r.answer == Answer::Unknown && evidence.is_some() {
        return Err(WebError::invalid(
            "evidence",
            "goes with an answer, not with \"I don't know\"",
        ));
    }
    let pack = pack_from(Some(&r.pack_id), Some(r.pack_rev), r.pack.as_deref())?;
    let skill = format!("{}/{}", pack.id().as_str(), r.task_id.as_str());
    // Read once; a repeat of an older record still matches as it was sent.
    let read = read_review_answer(&pack, &r.task_id, r.variant, r.answer.clone());
    if let Some(rec) = r.recorded {
        let same = rec.record.client_event == r.client_event
            && rec.record.pack == (pack.id().as_str().to_owned(), pack.rev().0)
            && rec.record.task == r.task_id.as_str()
            && rec.record.kind == r.kind
            && rec.record.variant == r.variant
            && (rec.record.answer.digest() == r.answer.digest()
                || read
                    .as_ref()
                    .is_ok_and(|a| rec.record.answer.digest() == a.digest()));
        if !same {
            return Err(WebError::new(
                "conflict",
                "another review answer has this client event",
                json!({"error": "conflict", "detail": "another review answer has this client event"}),
            ));
        }
        same_evidence(evidence.as_ref(), rec.evidence.as_ref())?;
        let receipt = receipt_for(&pack, &rec.record).map_err(review_error)?;
        return Ok(ReviewAnswerReply {
            receipt,
            replayed: true,
            skill,
            state: r.state,
            record: rec.record,
            evidence: None,
        });
    }
    let now = UtcMillis(r.now);
    let answer = read.map_err(review_error)?;
    let (receipt, state) = review_answer(
        &Fsrs::default(),
        &pack,
        &r.task_id,
        r.variant,
        r.kind,
        &answer,
        r.state.as_ref(),
        now,
    )
    .map_err(review_error)?;
    let record = ReviewAnswerRecord {
        client_event: r.client_event.clone(),
        pack: (pack.id().as_str().to_owned(), pack.rev().0),
        task: r.task_id.as_str().to_owned(),
        kind: r.kind,
        answer,
        grade: receipt.grade,
        due_utc: receipt.due_utc.0,
        submitted_utc: r.now,
        variant: r.variant,
    };
    let evidence = attempt_evidence(
        &review_attempt_id(&r.client_event),
        pack.id().as_str(),
        evidence,
        r.now,
    );
    Ok(ReviewAnswerReply {
        receipt,
        replayed: false,
        skill,
        state: Some(state),
        record,
        evidence,
    })
}

/// A stored review state: `{skill, memory}` (the export's `reviews` entry; `due_utc` and
/// `last_attempt` may come along and are not read).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredReview {
    /// `pack/task`.
    pub skill: String,
    /// The review state.
    pub memory: ReviewState,
    /// Ignored (the state's own due time counts).
    #[serde(default)]
    pub due_utc: Option<i64>,
    /// Ignored.
    #[serde(default)]
    pub last_attempt: Option<String>,
}

/// `reviewQueue`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueRequestWeb {
    /// Review states.
    #[serde(default)]
    pub reviews: Vec<StoredReview>,
    /// Session snapshots (for the misconception repair, and for the version of a task
    /// that was shown last).
    #[serde(default)]
    pub sessions: Vec<String>,
    /// Runs (for the version shown last; without them only sessions and review answers
    /// count).
    #[serde(default)]
    pub runs: Vec<StoredRun>,
    /// Review answers.
    #[serde(default)]
    pub review_answers: Vec<ReviewAnswerRecord>,
    /// Generated packs the history names (their text).
    #[serde(default)]
    pub packs: Vec<String>,
    /// Daily limit (default 20, at most 200).
    #[serde(default)]
    pub limit: Option<u32>,
    /// The learner's local midnight (default: the UTC midnight before `now`).
    #[serde(default)]
    pub day_start_utc: Option<i64>,
    /// Topics with their places, for `scope` and the test dates.
    #[serde(default)]
    pub threads: Vec<ThreadFact>,
    /// Folders.
    #[serde(default)]
    pub folders: Vec<FolderFact>,
    /// Skills (`pack/task`) the learner took out of the review.
    #[serde(default)]
    pub withdrawn: Vec<String>,
    /// Only the skills of one subject or folder.
    #[serde(default)]
    pub scope: Option<Scope>,
    /// Practise now: the skills that are not due, the weakest first.
    #[serde(default)]
    pub ahead: bool,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// One queue item with what the view shows of its task (as the native store).
#[derive(Debug, Serialize)]
pub struct QueueEntry {
    /// Pack, task, kind, reason, due time.
    #[serde(flatten)]
    pub item: QueueItem,
    /// The revision to answer against.
    pub pack_rev: u32,
    /// The pack's title.
    pub pack_title: String,
    /// The version of the task to show, sent back with the answer; 0 is the task itself.
    pub variant: u8,
    /// That version, without its key and without the other versions.
    pub task_view: TaskView,
}

/// Today's queue (the native `ReviewQueueView`).
#[derive(Debug, Serialize)]
pub struct QueueReply {
    /// Items in order.
    pub items: Vec<QueueEntry>,
    /// Items still allowed today after these.
    pub remaining_today: u32,
    /// Due items left for another day.
    pub held_back: u32,
    /// Review answers given since the day start.
    pub answered_today: u32,
    /// The limit applied.
    pub limit: u32,
    /// The next due time among the skills not in the queue.
    pub next_due_utc: Option<UtcMillis>,
}

/// Today's review queue, with the native store's rules.
pub fn review_queue(r: QueueRequestWeb) -> Res<QueueReply> {
    let limit = r.limit.unwrap_or(DEFAULT_DAILY_LIMIT);
    if limit > MAX_DAILY_LIMIT {
        return Err(WebError::invalid("limit", "at most 200 items a day"));
    }
    check_scope(r.scope.as_ref(), &r.folders)?;
    let Loaded {
        board,
        sessions,
        reviews,
    } = load(&Facts {
        reviews: &r.reviews,
        sessions: &r.sessions,
        review_answers: &r.review_answers,
        packs: &r.packs,
        threads: &r.threads,
        folders: &r.folders,
        withdrawn: &r.withdrawn,
        day_start_utc: r.day_start_utc,
        now: r.now,
    })?;
    let mut answered: BTreeMap<String, u32> = BTreeMap::new();
    let today = today(board.day, board.now);
    for a in &r.review_answers {
        if today.contains(&a.submitted_utc) {
            *answered.entry(a.pack.0.clone()).or_default() += 1;
        }
    }
    let (q, answered_today) = board.queue(limit, &answered, r.scope.as_ref(), r.ahead);
    let runs = runs(&r.runs)?;
    let runs = run_refs(&runs);
    let items = q
        .items
        .into_iter()
        .filter_map(|item| {
            let p = board.packs.get(&item.pack)?;
            let card = board
                .cards
                .iter()
                .find(|c| c.pack == item.pack && c.task == item.task)
                .map(|c| &c.state);
            let variant = variant_to_show(p, &item.task, card, &sessions, &reviews, &runs);
            let t = p.version(&item.task, variant)?;
            Some(QueueEntry {
                pack_rev: p.rev().0,
                pack_title: p.title().to_owned(),
                variant,
                task_view: p.with_varies(t.view(0)),
                item,
            })
        })
        .collect();
    Ok(QueueReply {
        items,
        remaining_today: q.remaining_today,
        held_back: q.held_back,
        answered_today,
        limit,
        next_due_utc: q.next_due_utc,
    })
}

/// `{state?, grade, now}` → the next review state (any honest grade).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleRequest {
    /// The stored state, if any.
    #[serde(default)]
    pub state: Option<ReviewState>,
    /// The honest evidence category.
    pub grade: atlas_core::review::Grade,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// The scheduler on its own: the next state for a grade (FSRS, docs/learning.md).
pub fn schedule_next(r: ScheduleRequest) -> Res<ReviewState> {
    Ok(Fsrs::default().review(r.state.as_ref(), r.grade, UtcMillis(r.now)))
}

// ---- history views --------------------------------------------------------------------

/// `knowledgeMap` and `calibration`: the history the derivations read.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryRequest {
    /// The pack to map (built-in or lab), by identifier and revision.
    #[serde(default)]
    pub pack_id: Option<String>,
    /// Its revision.
    #[serde(default)]
    pub pack_rev: Option<u32>,
    /// A generated pack's text, to map it (and to read its review answers).
    #[serde(default)]
    pub pack: Option<String>,
    /// Session snapshots.
    #[serde(default)]
    pub sessions: Vec<String>,
    /// Review answers.
    #[serde(default)]
    pub review_answers: Vec<ReviewAnswerRecord>,
    /// Runs.
    #[serde(default)]
    pub runs: Vec<StoredRun>,
    /// Evidence records (calibration only).
    #[serde(default)]
    pub evidence: Vec<EvidenceRecord>,
    /// Skills (`pack/task`) the learner took out of the review.
    #[serde(default)]
    pub withdrawn: Vec<String>,
    /// Generated packs the history names (their text).
    #[serde(default)]
    pub packs: Vec<String>,
}

/// The knowledge map of one pack, coloured by the history.
pub fn knowledge_map_web(r: HistoryRequest) -> Res<KnowledgeMap> {
    let pack = pack_from(r.pack_id.as_deref(), r.pack_rev, r.pack.as_deref())?;
    let mut texts = r.packs.clone();
    if let Some(t) = &r.pack
        && !pack.id().as_str().starts_with("atlas.")
    {
        texts.push(t.clone());
    }
    let packs = known_packs(&texts)?;
    let reviews = graded(&packs, &r.review_answers)?;
    let sessions = sessions(&r.sessions)?;
    let runs = runs(&r.runs)?;
    let gone = withdrawn(&r.withdrawn)?;
    let evidence = task_evidence(&pack, &sessions, &reviews, &run_refs(&runs), &gone);
    Ok(knowledge_map_without(&pack, &evidence, &gone))
}

/// Confidence against correctness per topic.
pub fn calibration_web(r: HistoryRequest) -> Res<Vec<TopicCalibration>> {
    limit_items("evidence", &r.evidence)?;
    let packs = known_packs(&r.packs)?;
    let reviews = graded(&packs, &r.review_answers)?;
    let sessions = sessions(&r.sessions)?;
    let runs = runs(&r.runs)?;
    for e in &r.evidence {
        if checked(Some(e.evidence.clone()))?.as_ref() != Some(&e.evidence) || e.key().is_empty() {
            return Err(WebError::corrupt("evidence record"));
        }
    }
    let records = calibration_records(
        &r.evidence,
        &sessions,
        &reviews,
        &run_refs(&runs),
        &withdrawn(&r.withdrawn)?,
    );
    Ok(calibration(&records))
}

/// `{book, done?}`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanGraphRequest {
    /// The stored plan book.
    pub book: Value,
    /// Completed plan nodes.
    #[serde(default)]
    pub done: BTreeSet<NodeId>,
}

/// The active plan's graph with node states (`not_found` without an active plan).
pub fn plan_graph_web(r: PlanGraphRequest) -> Res<PlanGraph> {
    let book = restore_book(r.book)?;
    let active = book.active().ok_or_else(|| WebError::not_found("plan"))?;
    Ok(plan_graph(&active.content, &r.done))
}

// ---- mixed checks ---------------------------------------------------------------------

/// `{pack_id, pack_rev}`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackRef {
    /// Pack.
    pub pack_id: String,
    /// Revision.
    pub pack_rev: u32,
}

/// `mixedCheckStart`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixedRequest {
    /// New run identifier.
    pub run_id: RunId,
    /// Quick check, exam or delayed transfer.
    pub kind: AssessmentKind,
    /// The packs to mix, each once.
    pub packs: Vec<PackRef>,
    /// At most this many items from each pack.
    #[serde(default)]
    pub per_pack: Option<usize>,
    /// Seed; derived from the run identifier when absent.
    #[serde(default)]
    pub seed: Option<u64>,
    /// Skills (`pack/task`) the learner took out of the review.
    #[serde(default)]
    pub withdrawn: Vec<String>,
    /// Generated packs among `packs` (their text).
    #[serde(default)]
    pub pack_texts: Vec<String>,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// Starts a mixed-topic check; the run then goes through `runAnswer` and `runFinish`.
pub fn mixed_check_start(r: MixedRequest) -> Res<super::RunReply> {
    if r.packs.len() > atlas_core::assessment::MAX_MIX_PACKS
        || r.pack_texts.len() > atlas_core::assessment::MAX_MIX_PACKS
    {
        return Err(WebError::invalid("packs", "at most 20 packs"));
    }
    let known = known_packs(&r.pack_texts)?;
    let gone = withdrawn(&r.withdrawn)?;
    let mut groups = Vec::new();
    for p in &r.packs {
        let pack = known
            .iter()
            .find(|k| k.id().as_str() == p.pack_id && k.rev().0 == p.pack_rev)
            .ok_or_else(|| WebError::not_found("pack"))?;
        groups.extend(gone.live_group(pack.id(), mixed_items(pack, r.kind)));
    }
    let seed = seed_for(r.seed, r.run_id.as_str());
    let run =
        AssessmentRun::start_mixed(r.run_id, r.kind, groups, r.per_pack, seed, UtcMillis(r.now))
            .map_err(WebError::assessment)?;
    super::run_reply(&run)
}

// ---- solids lab -----------------------------------------------------------------------

/// The key-free summary of the solids lab pack (`atlas.solids`); its tasks run as
/// ordinary sessions (`sessionBegin`).
pub fn lab_pack(_: Value) -> Res<PackSummary> {
    Ok(atlas_core::lab::solids_pack()
        .map_err(WebError::pack)?
        .summary())
}

/// Live measurements and the non-visual table for the lab's controls.
pub fn lab_reading(c: LabControls) -> Res<LabReading> {
    atlas_core::lab::reading(&c).map_err(|fields| {
        WebError::new(
            "invalid",
            format!("out of range: {}", fields.join(", ")),
            json!({"error": "invalid", "field": fields.first().copied().unwrap_or("controls"), "reason": "is out of range"}),
        )
    })
}

#[cfg(test)]
mod tests;
