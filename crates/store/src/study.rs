//! Stage 04 learning loop in the store (docs/learning.md): the review queue and review
//! answers under FSRS, the learner's reasoning and confidence as separate evidence,
//! calibration, the knowledge map, the plan graph and mixed-topic checks. Every rule is
//! the core's; this module only gathers the stored evidence and writes the results.

use std::collections::BTreeSet;

use atlas_core::answer::Answer;
use atlas_core::assessment::{AssessmentKind, AssessmentRun, mixed_items};
use atlas_core::digest::sha256_hex;
use atlas_core::evidence::{AnswerEvidence, TopicCalibration, calibration};
pub use atlas_core::history::{EvidenceRecord, ReviewAnswerRecord, review_attempt_id};
use atlas_core::history::{
    GradedReview, RunOf, calibration_records, misconception_events, receipt_for, task_evidence,
};
use atlas_core::map::{KnowledgeMap, PlanGraph, knowledge_map, plan_graph};
use atlas_core::model::{ClientEventId, NodeId, PackId, RunId, TaskId, UtcMillis};
use atlas_core::pack::{Pack, TaskView};
use atlas_core::review::{DAY_MS, Grade, ReviewState};
use atlas_core::schedule::{
    Card, DEFAULT_DAILY_LIMIT, Fsrs, QueueItem, QueueRequest, ReviewError, ReviewKind,
    ReviewReceipt, due_queue, repair_targets, review_answer,
};
use atlas_core::session::{Session, SessionError};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::learning::{
    LoadedRun, insert_run, load_pack, load_plan, load_run, parse_id, run_status,
};
use crate::model::{self, RunStatus};
use crate::threads::{self, require_thread};
use crate::{Store, StoreError};

fn corrupt(detail: &'static str) -> StoreError {
    StoreError::Corrupt { detail }
}

// ---------------------------------------------------------------- evidence

/// Validates evidence through the core and returns its stored form (`None` when empty).
pub(crate) fn checked_evidence(
    e: Option<AnswerEvidence>,
) -> Result<Option<AnswerEvidence>, StoreError> {
    match e {
        None => Ok(None),
        Some(e) => e.normalized().map_err(|cause| StoreError::Invalid {
            field: "evidence",
            reason: match cause {
                atlas_core::evidence::EvidenceError::ReasoningTooLong { .. } => {
                    "reasoning is longer than 2000 characters"
                }
                atlas_core::evidence::EvidenceError::ReasoningControl => {
                    "reasoning contains a control character"
                }
                atlas_core::evidence::EvidenceError::ConfidenceRange { .. } => {
                    "confidence must be 1 to 5"
                }
            },
        }),
    }
}

/// The digest of the evidence stored for an attempt (`""` when none).
pub(crate) fn stored_evidence_digest(
    c: &Connection,
    attempt_id: &str,
) -> Result<String, StoreError> {
    Ok(c.query_row(
        "SELECT digest FROM answer_evidence WHERE attempt_id=?1",
        [attempt_id],
        |r| r.get::<_, String>(0),
    )
    .optional()?
    .unwrap_or_default())
}

pub(crate) fn insert_attempt_evidence(
    c: &Connection,
    attempt_id: &str,
    topic: &str,
    e: &AnswerEvidence,
    now: UtcMillis,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO answer_evidence(id, attempt_id, topic, reasoning, confidence, digest, recorded_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![
            format!("attempt:{attempt_id}"),
            attempt_id,
            topic,
            e.reasoning,
            e.confidence,
            e.digest(),
            now.0
        ],
    )?;
    Ok(())
}

pub(crate) fn insert_run_evidence(
    c: &Connection,
    run_id: &str,
    item: usize,
    topic: &str,
    e: &AnswerEvidence,
    now: UtcMillis,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO answer_evidence(id, run_id, item, topic, reasoning, confidence, digest, recorded_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            format!("run:{run_id}:{item}"),
            run_id,
            item as i64,
            topic,
            e.reasoning,
            e.confidence,
            e.digest(),
            now.0
        ],
    )?;
    Ok(())
}

/// The topic (pack identifier) of item `index` of a run: its source in a mixed check,
/// otherwise the run's pack, otherwise `""`.
pub(crate) fn item_topic(l: &LoadedRun, index: usize) -> String {
    l.run
        .sources()
        .get(index)
        .copied()
        .flatten()
        .map(|s| s.pack.as_str().to_owned())
        .or_else(|| l.pack.as_ref().map(|p| p.0.clone()))
        .unwrap_or_default()
}

pub(crate) fn evidence_all(c: &Connection) -> Result<Vec<EvidenceRecord>, StoreError> {
    evidence_where(c, None)
}

/// The evidence of one attempt, if any.
pub(crate) fn evidence_of(
    c: &Connection,
    attempt: &str,
) -> Result<Option<EvidenceRecord>, StoreError> {
    Ok(evidence_where(c, Some(attempt))?.pop())
}

fn evidence_where(
    c: &Connection,
    attempt: Option<&str>,
) -> Result<Vec<EvidenceRecord>, StoreError> {
    let mut st = c.prepare(
        "SELECT attempt_id, run_id, item, topic, reasoning, confidence, recorded_utc
         FROM answer_evidence WHERE ?1 IS NULL OR attempt_id = ?1 ORDER BY recorded_utc, id",
    )?;
    let rows = st
        .query_map([attempt], |r| {
            Ok(EvidenceRecord {
                attempt_id: r.get(0)?,
                run_id: r.get(1)?,
                item: r
                    .get::<_, Option<i64>>(2)?
                    .map(|i| u32::try_from(i).unwrap_or(u32::MAX)),
                topic: r.get(3)?,
                evidence: AnswerEvidence {
                    reasoning: r.get(4)?,
                    confidence: r.get(5)?,
                },
                recorded_utc: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Inserts an exported evidence record after checking it through the core (it must be
/// in its stored form already) and against its target.
pub(crate) fn insert_evidence_record(c: &Connection, r: &EvidenceRecord) -> Result<(), StoreError> {
    let bad = |detail| StoreError::NotBackup { detail };
    model::text("evidence.topic", &r.topic, 64)
        .map_err(|_| bad("an evidence record fails validation"))?;
    let normal = checked_evidence(Some(r.evidence.clone()))
        .map_err(|_| bad("an evidence record fails validation"))?;
    if normal.as_ref() != Some(&r.evidence) {
        return Err(bad("an evidence record fails validation"));
    }
    let now = UtcMillis(r.recorded_utc);
    match (&r.attempt_id, &r.run_id, r.item) {
        (Some(a), None, None) => insert_attempt_evidence(c, a, &r.topic, &r.evidence, now),
        (None, Some(run), Some(i)) => {
            let l = load_run(c, run).map_err(|_| bad("evidence refers to a missing run"))?;
            if i as usize >= l.run.cursor() {
                return Err(bad("evidence refers to an unanswered item"));
            }
            insert_run_evidence(c, run, i as usize, &r.topic, &r.evidence, now)
        }
        _ => Err(bad("an evidence record names no single answer")),
    }
}

fn kind_str(k: ReviewKind) -> &'static str {
    match k {
        ReviewKind::Review => "review",
        ReviewKind::DelayedTransfer => "delayed_transfer",
    }
}

fn grade_str(g: Grade) -> String {
    serde_json::to_value(g)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn review_error(e: ReviewError) -> StoreError {
    match e {
        ReviewError::UnknownTask => StoreError::NotFound { what: "task" },
        ReviewError::GuessableTransfer => StoreError::Invalid {
            field: "kind",
            reason: "a delayed transfer needs a task with a produced answer",
        },
        ReviewError::InvalidAnswer { error } => StoreError::Session {
            cause: SessionError::InvalidAnswer { error },
        },
        ReviewError::GradeMismatch => corrupt("a review answer's grade does not fit its answer"),
    }
}

fn load_review(c: &Connection, skill: &str) -> Result<Option<ReviewState>, StoreError> {
    c.query_row(
        "SELECT memory_json FROM review WHERE skill=?1",
        [skill],
        |r| r.get::<_, String>(0),
    )
    .optional()?
    .map(|m| serde_json::from_str(&m).map_err(|_| corrupt("a review state does not parse")))
    .transpose()
}

pub(crate) fn write_review(
    c: &Connection,
    skill: &str,
    s: &ReviewState,
    attempt: &str,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO review(skill, due_utc, memory_json, last_attempt) VALUES(?1,?2,?3,?4)
         ON CONFLICT(skill) DO UPDATE SET due_utc=excluded.due_utc,
           memory_json=excluded.memory_json, last_attempt=excluded.last_attempt",
        params![
            skill,
            s.due_utc.0,
            serde_json::to_string(s).map_err(|_| StoreError::WriteFailed)?,
            attempt
        ],
    )?;
    Ok(())
}

/// Writes a graded review answer: the attempt row (mode `review`) and the answer row.
#[allow(clippy::too_many_arguments)]
fn insert_review_answer(
    c: &Connection,
    event: &str,
    pack: &Pack,
    task: &str,
    kind: ReviewKind,
    answer: &Answer,
    receipt: &ReviewReceipt,
    payload: &str,
    now: UtcMillis,
) -> Result<String, StoreError> {
    let attempt = review_attempt_id(event);
    // The attempt may already be here alone, behind a review card (docs/sync.md).
    c.execute(
        "INSERT INTO attempt(id, pack_id, rev, task, mode, state_json, correct, hints, submitted_utc)
         VALUES(?1,?2,?3,?4,'review',?5,?6,0,?7)
         ON CONFLICT(id) DO UPDATE SET state_json=excluded.state_json
           WHERE NOT EXISTS(SELECT 1 FROM submission WHERE attempt_id=excluded.id)
             AND NOT EXISTS(SELECT 1 FROM review_answer WHERE attempt_id=excluded.id)",
        params![
            attempt,
            pack.id().as_str(),
            pack.rev().0,
            task,
            serde_json::to_string(answer).map_err(|_| StoreError::WriteFailed)?,
            i64::from(receipt.correct),
            now.0
        ],
    )?;
    c.execute(
        "INSERT INTO review_answer(client_event, attempt_id, skill, pack_id, rev, task, kind,
           payload_digest, grade, receipt_json, submitted_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            event,
            attempt,
            format!("{}/{task}", pack.id().as_str()),
            pack.id().as_str(),
            pack.rev().0,
            task,
            kind_str(kind),
            payload,
            grade_str(receipt.grade),
            serde_json::to_string(receipt).map_err(|_| StoreError::WriteFailed)?,
            now.0
        ],
    )?;
    Ok(attempt)
}

/// Re-creates an exported review answer: re-graded by the core against its stored pack
/// ([`receipt_for`]: the grade must fit the answer).
/// `evidence` is the evidence the backup holds for this answer: it is part of the
/// request identity, so a retry after the restore still replays.
pub(crate) fn import_review_answer(
    c: &Connection,
    r: &ReviewAnswerRecord,
    evidence: Option<&AnswerEvidence>,
) -> Result<(), StoreError> {
    let bad = |detail| StoreError::NotBackup { detail };
    model::id("client_event", &r.client_event)
        .map_err(|_| bad("a review answer fails validation"))?;
    let pack = load_pack(c, &r.pack.0, r.pack.1)
        .map_err(|_| bad("a review answer refers to a missing pack"))?;
    let receipt = receipt_for(&pack, r).map_err(|e| match e {
        ReviewError::GradeMismatch => bad("a review answer's grade does not fit its answer"),
        _ => bad("a review answer fails validation"),
    })?;
    let payload = review_payload(&pack, &receipt.task, r.kind, &r.answer, evidence);
    insert_review_answer(
        c,
        &r.client_event,
        &pack,
        receipt.task.as_str(),
        r.kind,
        &r.answer,
        &receipt,
        &payload,
        UtcMillis(r.submitted_utc),
    )?;
    Ok(())
}

pub(crate) fn review_answers_all(c: &Connection) -> Result<Vec<ReviewAnswerRecord>, StoreError> {
    review_answers_where(c, None)
}

/// Every review answer, or the one of `event`.
pub(crate) fn review_answers_where(
    c: &Connection,
    event: Option<&str>,
) -> Result<Vec<ReviewAnswerRecord>, StoreError> {
    let mut st = c.prepare(
        "SELECT r.client_event, r.pack_id, r.rev, r.task, r.receipt_json, a.state_json, r.submitted_utc
         FROM review_answer r JOIN attempt a ON a.id = r.attempt_id
         WHERE ?1 IS NULL OR r.client_event = ?1 ORDER BY r.submitted_utc, r.client_event",
    )?;
    let rows = st
        .query_map([event], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, u32>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(event, pack, rev, task, receipt, answer, at)| {
            let receipt: ReviewReceipt = serde_json::from_str(&receipt)
                .map_err(|_| corrupt("a review receipt does not parse"))?;
            Ok(ReviewAnswerRecord {
                client_event: event,
                pack: (pack, rev),
                task,
                kind: receipt.kind,
                answer: serde_json::from_str(&answer)
                    .map_err(|_| corrupt("a review answer does not parse"))?,
                grade: receipt.grade,
                due_utc: receipt.due_utc.0,
                submitted_utc: at,
            })
        })
        .collect()
}

/// Request identity of a review answer: pack, task, kind, answer and evidence.
fn review_payload(
    pack: &Pack,
    task: &TaskId,
    kind: ReviewKind,
    answer: &Answer,
    evidence: Option<&AnswerEvidence>,
) -> String {
    sha256_hex(
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            pack.id().as_str(),
            pack.rev().0,
            task.as_str(),
            kind_str(kind),
            answer.digest(),
            atlas_core::evidence::evidence_digest(evidence)
        )
        .as_bytes(),
    )
}

/// What `review_answer` returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewAnswerOutcome {
    /// The core's receipt (correctness, feedback, repair, grade, next due time).
    pub receipt: ReviewReceipt,
    /// True when this event was already recorded with the same request: nothing new.
    pub replayed: bool,
}

/// One review answer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewAnswerRequest {
    /// Pack.
    pub pack_id: String,
    /// Revision.
    pub pack_rev: u32,
    /// Task.
    pub task_id: String,
    /// Review or delayed transfer (from the queue item).
    pub kind: ReviewKind,
    /// Client event: a retried delivery with the same value replays the receipt.
    pub client_event: String,
    /// The answer.
    pub answer: Answer,
    /// Reasoning and confidence (optional, never graded).
    #[serde(default)]
    pub evidence: Option<AnswerEvidence>,
}

// ---------------------------------------------------------------- queue

/// The day start of the review queue: the given one (the learner's local midnight) or
/// the UTC midnight before `now`; `None` when it is after `now` or more than 26 hours
/// before it (a local day is 23 to 25 hours long). No arithmetic can overflow.
pub(crate) fn check_day_start(day_start: Option<UtcMillis>, now: UtcMillis) -> Option<UtcMillis> {
    atlas_core::schedule::day_start(day_start, now)
}

/// One queue item with what the view shows of its task.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewQueueEntry {
    /// Pack, task, kind, reason, due time.
    #[serde(flatten)]
    pub item: QueueItem,
    /// The revision to answer against (the newest stored one).
    pub pack_rev: u32,
    /// The pack's title (the topic).
    pub pack_title: String,
    /// The task as shown, without its key.
    pub task_view: TaskView,
}

/// Today's review queue as the view shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewQueueView {
    /// Items in order.
    pub items: Vec<ReviewQueueEntry>,
    /// Items still allowed today after these.
    pub remaining_today: u32,
    /// Due items left for another day by the limit.
    pub held_back: u32,
    /// Review answers given since `day_start_utc`.
    pub answered_today: u32,
    /// The daily limit applied.
    pub limit: u32,
    /// The next due time among the skills not in the queue.
    pub next_due_utc: Option<UtcMillis>,
}

/// The newest stored revision of each pack.
fn latest_packs(c: &Connection, ids: &BTreeSet<String>) -> Result<Vec<Pack>, StoreError> {
    let mut out = Vec::new();
    for id in ids {
        let rev: Option<u32> =
            c.query_row("SELECT max(rev) FROM pack WHERE id=?1", [id], |r| r.get(0))?;
        if let Some(rev) = rev {
            out.push(load_pack(c, id, rev)?);
        }
    }
    Ok(out)
}

fn cards(c: &Connection) -> Result<Vec<Card>, StoreError> {
    let mut st = c.prepare("SELECT skill, memory_json FROM review ORDER BY skill")?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for (skill, memory) in rows {
        let Some((pack, task)) = skill.split_once('/') else {
            return Err(corrupt("a review skill is not pack/task"));
        };
        let (Ok(pack), Ok(task)) = (PackId::new(pack), TaskId::new(task)) else {
            return Err(corrupt("a review skill is not pack/task"));
        };
        let state: ReviewState =
            serde_json::from_str(&memory).map_err(|_| corrupt("a review state does not parse"))?;
        out.push(Card { pack, task, state });
    }
    Ok(out)
}

/// Every session snapshot (validated by the core) with its mode.
fn sessions_all(c: &Connection, pack: Option<&str>) -> Result<Vec<Session>, StoreError> {
    let mut st = c.prepare(
        "SELECT snapshot FROM session WHERE ?1 IS NULL OR pack_id = ?1 ORDER BY started_utc, id",
    )?;
    let rows = st
        .query_map([pack], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.iter()
        .map(|s| {
            serde_json::from_str(s).map_err(|_| corrupt("a session snapshot failed validation"))
        })
        .collect()
}

fn reviews_all(c: &Connection, pack: Option<&str>) -> Result<Vec<GradedReview>, StoreError> {
    let mut st = c.prepare(
        "SELECT client_event, receipt_json, submitted_utc FROM review_answer
         WHERE ?1 IS NULL OR pack_id = ?1 ORDER BY submitted_utc, client_event",
    )?;
    let rows = st
        .query_map([pack], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(client_event, r, t)| {
            Ok(GradedReview {
                client_event,
                receipt: serde_json::from_str(&r)
                    .map_err(|_| corrupt("a review receipt does not parse"))?,
                at: UtcMillis(t),
            })
        })
        .collect()
}

/// Everything the derivations of `atlas_core::history` read, loaded and validated.
struct History {
    sessions: Vec<Session>,
    reviews: Vec<GradedReview>,
    runs: Vec<(LoadedRun, Option<PackId>)>,
}

impl History {
    /// The whole history, or (with `pack`) the sessions and review answers of one pack
    /// and every run (a mixed check may hold its items).
    fn load(c: &Connection, pack: Option<&str>) -> Result<History, StoreError> {
        let mut st = c.prepare("SELECT id FROM assessment_run ORDER BY updated_utc, id")?;
        let ids = st
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut runs = Vec::new();
        for id in ids {
            let l = load_run(c, &id)?;
            let pack = match &l.pack {
                Some((p, _)) => {
                    Some(PackId::new(p.clone()).map_err(|_| corrupt("a run names a bad pack"))?)
                }
                None => None,
            };
            runs.push((l, pack));
        }
        Ok(History {
            sessions: sessions_all(c, pack)?,
            reviews: reviews_all(c, pack)?,
            runs,
        })
    }

    fn run_refs(&self) -> Vec<RunOf<'_>> {
        self.runs
            .iter()
            .map(|(l, p)| RunOf {
                run: &l.run,
                pack: p.as_ref(),
            })
            .collect()
    }
}

impl Store {
    /// Today's review queue (docs/learning.md): repairs of repeated misconceptions first,
    /// then due reviews and delayed transfers interleaved across topics, at most `limit`
    /// (default [`DEFAULT_DAILY_LIMIT`]) review answers per day counted from
    /// `day_start` (the learner's local midnight; default the UTC midnight before `now`).
    /// The topic order is seeded by the day, so it stays the same all day.
    pub fn review_queue(
        &mut self,
        limit: Option<u32>,
        day_start: Option<UtcMillis>,
        now: UtcMillis,
    ) -> Result<ReviewQueueView, StoreError> {
        let day_start = check_day_start(day_start, now).ok_or(StoreError::Invalid {
            field: "day_start_utc",
            reason: "must lie within the 26 hours before now",
        })?;
        let limit = limit.unwrap_or(DEFAULT_DAILY_LIMIT);
        if limit > atlas_core::schedule::MAX_DAILY_LIMIT {
            return Err(StoreError::Invalid {
                field: "limit",
                reason: "at most 200 items a day",
            });
        }
        self.read(|c| {
            let cards = cards(c)?;
            let h = History::load(c, None)?;
            let events = misconception_events(&h.sessions, &h.reviews);
            let ids: BTreeSet<String> = cards
                .iter()
                .map(|x| x.pack.as_str().to_owned())
                .chain(events.iter().map(|e| e.pack.as_str().to_owned()))
                .collect();
            let packs = latest_packs(c, &ids)?;
            let refs: Vec<&Pack> = packs.iter().collect();
            let answered: i64 = c.query_row(
                "SELECT count(*) FROM review_answer WHERE submitted_utc >= ?1",
                [day_start.0],
                |r| r.get(0),
            )?;
            let answered_today = u32::try_from(answered).unwrap_or(u32::MAX);
            let repairs = repair_targets(&events, &refs, &cards);
            let q = due_queue(
                &cards,
                &repairs,
                &refs,
                QueueRequest {
                    now,
                    limit,
                    answered_today,
                    seed: u64::try_from(day_start.0.div_euclid(DAY_MS)).unwrap_or(0),
                },
            );
            let items = q
                .items
                .into_iter()
                .filter_map(|item| {
                    let p = refs.iter().find(|p| p.id() == &item.pack)?;
                    let t = p.resolve(&item.task)?;
                    Some(ReviewQueueEntry {
                        pack_rev: p.rev().0,
                        pack_title: p.title().to_owned(),
                        task_view: t.view(0),
                        item,
                    })
                })
                .collect();
            Ok(ReviewQueueView {
                items,
                remaining_today: q.remaining_today,
                held_back: q.held_back,
                answered_today,
                limit,
                next_due_utc: q.next_due_utc,
            })
        })
    }

    /// Grades one review answer through the core and records it in one transaction: the
    /// attempt (mode `review`), the review answer with its receipt, the FSRS state and,
    /// when given, the reasoning and confidence as separate evidence. A repeated delivery
    /// of the same request replays the receipt (`replayed`); another request under the
    /// same event is a conflict.
    pub fn review_answer(
        &mut self,
        r: ReviewAnswerRequest,
        now: UtcMillis,
    ) -> Result<ReviewAnswerOutcome, StoreError> {
        parse_id("client_event", &r.client_event, ClientEventId::new)?;
        model::id("pack_id", &r.pack_id)?;
        let task = parse_id("task_id", &r.task_id, TaskId::new)?;
        let evidence = checked_evidence(r.evidence)?;
        r.answer.validate().map_err(|error| StoreError::Session {
            cause: SessionError::InvalidAnswer { error },
        })?;
        self.write(now, |w| {
            let pack = load_pack(w, &r.pack_id, r.pack_rev)?;
            let payload = review_payload(&pack, &task, r.kind, &r.answer, evidence.as_ref());
            let prior: Option<(String, String)> = w
                .query_row(
                    "SELECT payload_digest, receipt_json FROM review_answer WHERE client_event=?1",
                    [&r.client_event],
                    |x| Ok((x.get(0)?, x.get(1)?)),
                )
                .optional()?;
            if let Some((digest, receipt)) = prior {
                if digest != payload {
                    return Err(StoreError::Conflict {
                        detail: "another review answer has this client event",
                    });
                }
                w.unchanged();
                return Ok(ReviewAnswerOutcome {
                    receipt: serde_json::from_str(&receipt)
                        .map_err(|_| corrupt("a review receipt does not parse"))?,
                    replayed: true,
                });
            }
            let skill = format!("{}/{}", pack.id().as_str(), task.as_str());
            let previous = load_review(w, &skill)?;
            let (receipt, state) = review_answer(
                &Fsrs::default(),
                &pack,
                &task,
                r.kind,
                &r.answer,
                previous.as_ref(),
                now,
            )
            .map_err(review_error)?;
            let attempt = insert_review_answer(
                w,
                &r.client_event,
                &pack,
                task.as_str(),
                r.kind,
                &r.answer,
                &receipt,
                &payload,
                now,
            )?;
            write_review(w, &skill, &state, &attempt)?;
            if let Some(e) = &evidence {
                insert_attempt_evidence(w, &attempt, pack.id().as_str(), e, now)?;
            }
            Ok(ReviewAnswerOutcome {
                receipt,
                replayed: false,
            })
        })
    }

    /// Confidence against correctness per topic, from every answer with a stated
    /// confidence whose correctness the learner has seen: session attempts outside exams,
    /// review answers, and items of finished runs.
    pub fn calibration(&mut self) -> Result<Vec<TopicCalibration>, StoreError> {
        self.read(|c| {
            let h = History::load(c, None)?;
            let records =
                calibration_records(&evidence_all(c)?, &h.sessions, &h.reviews, &h.run_refs());
            Ok(calibration(&records))
        })
    }

    /// The knowledge map of a stored pack (built-in or generated), coloured by the
    /// evidence on its tasks: lesson sessions (not exams, whose correctness stays
    /// withheld), review answers and the items of finished runs.
    pub fn knowledge_map(&mut self, pack_id: &str, rev: u32) -> Result<KnowledgeMap, StoreError> {
        model::id("pack_id", pack_id)?;
        self.read(|c| {
            let pack = load_pack(c, pack_id, rev)?;
            let h = History::load(c, Some(pack_id))?;
            let evidence = task_evidence(&pack, &h.sessions, &h.reviews, &h.run_refs());
            Ok(knowledge_map(&pack, &evidence))
        })
    }

    /// The active plan's prerequisite graph with node states; `done` lists completed
    /// nodes (the UI's record), placed nodes count as done. `not_found` without a plan.
    pub fn plan_graph(&mut self, done: &BTreeSet<NodeId>) -> Result<PlanGraph, StoreError> {
        self.read(|c| {
            let book = load_plan(c)?;
            let active = book.active().ok_or(StoreError::NotFound { what: "plan" })?;
            Ok(plan_graph(&active.content, done))
        })
    }

    /// Starts a mixed-topic check over several stored packs (docs/learning.md): seeded,
    /// interleaved, with the exam rules of every run; at most `per_pack` items of each.
    /// The same request again returns the run as it is; another request under the same
    /// identifier is a conflict.
    #[allow(clippy::too_many_arguments)]
    pub fn mixed_check_start(
        &mut self,
        run_id: &str,
        thread_id: Option<&str>,
        kind: AssessmentKind,
        packs: &[(String, u32)],
        per_pack: Option<usize>,
        seed: u64,
        now: UtcMillis,
    ) -> Result<RunStatus, StoreError> {
        let rid = parse_id("run_id", run_id, RunId::new)?;
        if let Some(t) = thread_id {
            model::id("thread_id", t)?;
        }
        if packs.len() > atlas_core::assessment::MAX_MIX_PACKS {
            return Err(StoreError::Invalid {
                field: "packs",
                reason: "at most 20 packs",
            });
        }
        for (p, _) in packs {
            model::id("packs", p)?;
        }
        self.write(now, |w| {
            if let Some(t) = thread_id {
                require_thread(w, t)?;
            }
            let mut groups = Vec::new();
            for (id, rev) in packs {
                groups.push(mixed_items(&load_pack(w, id, *rev)?, kind));
            }
            let run = AssessmentRun::start_mixed(rid, kind, groups, per_pack, seed, now)?;
            let exists: i64 = w.query_row(
                "SELECT count(*) FROM assessment_run WHERE id=?1",
                [run_id],
                |r| r.get(0),
            )?;
            if exists > 0 {
                let l = load_run(w, run_id)?;
                let same = l.thread_id.as_deref() == thread_id
                    && l.pack.is_none()
                    && l.run.kind() == kind
                    && l.run.order() == run.order()
                    && l.run.sources() == run.sources();
                if !same {
                    return Err(StoreError::Conflict {
                        detail: "another assessment run has this identifier",
                    });
                }
                w.unchanged();
                return Ok(run_status(&l));
            }
            let l = LoadedRun {
                run,
                thread_id: thread_id.map(str::to_owned),
                session_id: None,
                pack: None,
                updated_utc: now.0,
            };
            insert_run(w, &l)?;
            if let Some(t) = thread_id {
                threads::touch_thread(w, t, now)?;
            }
            Ok(run_status(&l))
        })
    }
}
