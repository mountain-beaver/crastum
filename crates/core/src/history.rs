//! The learner's history as both hosts keep it (stage 04, docs/learning.md): review
//! answers and evidence records in their stored (and exported) shape, and the pure
//! derivations every view reads from them: misconception events for the repair rule, the
//! per-task evidence of the knowledge map and calibration records. The native store and the web bridge call the same
//! functions, so both hosts show the same queue, map and calibration for the same data.

use std::collections::BTreeMap;

use crate::answer::Feedback;
use crate::assessment::{AssessmentKind, AssessmentRun};
use crate::digest::sha256_hex;
use crate::evidence::{AnswerEvidence, CalibrationRecord};
use crate::map::TaskEvidence;
use crate::model::{Mode, PackId, TaskId, UtcMillis};
use crate::pack::Pack;
use crate::review::{Grade, TRANSFER_DELAY_MS};
use crate::schedule::{
    MisconceptionEvent, ReviewError, ReviewKind, ReviewReceipt, review_verdict, right_answer,
};
use crate::session::{Evidence, Repair, Session};
use crate::withdrawn::Withdrawn;
use serde::{Deserialize, Serialize};

/// A review answer as both hosts store and export it. Correctness, feedback and the
/// misconception are recomputed by the core from it ([`receipt_for`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewAnswerRecord {
    /// Client event (identity).
    pub client_event: String,
    /// Pack and revision.
    pub pack: (String, u32),
    /// Task.
    pub task: String,
    /// Review or delayed transfer.
    pub kind: ReviewKind,
    /// The answer.
    pub answer: crate::answer::Answer,
    /// The grade the scheduler used (after the delayed-transfer rule).
    pub grade: Grade,
    /// The due time the answer produced.
    pub due_utc: i64,
    /// When, UTC milliseconds.
    pub submitted_utc: i64,
    /// The version of the task that was shown and graded; 0 is the task itself.
    #[serde(default, skip_serializing_if = "is_base")]
    pub variant: u8,
}

/// Whether a version number names the task itself (not written then).
pub fn is_base(variant: &u8) -> bool {
    *variant == 0
}

/// Reasoning and confidence of one answer as both hosts store and export it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRecord {
    /// The attempt (session attempt or review answer, [`review_attempt_id`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<String>,
    /// The assessment run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    /// The item of the run (zero-based, in run order).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<u32>,
    /// Topic (pack identifier).
    pub topic: String,
    /// Reasoning and confidence.
    #[serde(flatten)]
    pub evidence: AnswerEvidence,
    /// When it was recorded, UTC milliseconds.
    pub recorded_utc: i64,
}

impl EvidenceRecord {
    /// Its key: `attempt:<id>` or `run:<id>:<item>` (`""` when it names no single answer).
    pub fn key(&self) -> String {
        match (&self.attempt_id, &self.run_id, self.item) {
            (Some(a), None, None) => format!("attempt:{a}"),
            (None, Some(run), Some(i)) => format!("run:{run}:{i}"),
            _ => String::new(),
        }
    }
}

/// Attempt identity of a review answer: `a-` and 40 hex digits of SHA-256 over a prefix
/// with a space (never part of an ID, so never a session's attempt ID) and the event.
pub fn review_attempt_id(client_event: &str) -> String {
    let digest = sha256_hex(format!("review answer\n{client_event}").as_bytes());
    format!("a-{}", &digest[..40])
}

/// Rebuilds the receipt of a stored review answer by grading it again against its pack.
/// The stored grade must fit the correctness (a wrong answer is [`Grade::NotYet`]; a
/// correct review [`Grade::FirstTry`] or [`Grade::WeakFirstTry`]; a correct delayed
/// transfer [`Grade::FirstTry`] or [`Grade::DelayedTransfer`]), else
/// [`ReviewError::GradeMismatch`].
pub fn receipt_for(pack: &Pack, r: &ReviewAnswerRecord) -> Result<ReviewReceipt, ReviewError> {
    if pack.id().as_str() != r.pack.0 || pack.rev().0 != r.pack.1 {
        return Err(ReviewError::UnknownTask);
    }
    let task = TaskId::new(r.task.clone()).map_err(|_| ReviewError::UnknownTask)?;
    let t = pack
        .version(&task, r.variant)
        .ok_or(ReviewError::UnknownTask)?;
    if r.kind == ReviewKind::DelayedTransfer && t.answer.is_guessable() {
        return Err(ReviewError::GuessableTransfer);
    }
    let verdict = review_verdict(t, &r.answer)?;
    // The grade `schedule::review_answer` gives; a delayed transfer may have been
    // downgraded to a first try by the 24 h rule, which needs the history to check.
    let fits = match (verdict.correct, r.kind) {
        (false, _) => r.grade == Grade::NotYet,
        (true, ReviewKind::Review) if t.answer.is_guessable() => r.grade == Grade::WeakFirstTry,
        (true, ReviewKind::Review) => r.grade == Grade::FirstTry,
        (true, ReviewKind::DelayedTransfer) => {
            matches!(r.grade, Grade::FirstTry | Grade::DelayedTransfer)
        }
    };
    if !fits {
        return Err(ReviewError::GradeMismatch);
    }
    Ok(ReviewReceipt {
        pack: pack.id().clone(),
        rev: pack.rev(),
        task: task.clone(),
        kind: r.kind,
        correct: verdict.correct,
        feedback: verdict.feedback,
        misconception: if verdict.correct {
            None
        } else {
            t.diagnose(&r.answer).map(|m| Repair {
                tag: m.tag.clone(),
                repair: m.repair.clone(),
            })
        },
        grade: r.grade,
        rating: r.grade.outcome(),
        due_utc: UtcMillis(r.due_utc),
        explanation: t.hint.clone(),
        expected: right_answer(&t.answer, verdict.correct),
    })
}

/// A review answer as the derivations read it: its event and its (rebuilt) receipt.
#[derive(Debug, Clone, PartialEq)]
pub struct GradedReview {
    /// Client event.
    pub client_event: String,
    /// The receipt.
    pub receipt: ReviewReceipt,
    /// When.
    pub at: UtcMillis,
    /// The version of the task it was graded against.
    pub variant: u8,
}

/// A finished or open run with the pack its items came from (`None` for a mixed check,
/// whose items name their packs).
#[derive(Debug, Clone, Copy)]
pub struct RunOf<'a> {
    /// The run.
    pub run: &'a AssessmentRun,
    /// The pack of a single-pack run.
    pub pack: Option<&'a PackId>,
}

/// The tag of a wrong answer that only has its explanation: no rule stands behind the mistake
/// (micro-practice/7). `slip`, or `slip-2` for the next one of the same task.
pub fn is_slip(tag: &str) -> bool {
    tag == "slip"
        || tag
            .strip_prefix("slip-")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Misconception tags recorded on session attempts (exam attempts included: they keep
/// their tag) and on review answers, in that order; a slip is none
/// ([`is_slip`]), nor is one on a withdrawn task. The source is `session:<id>` or
/// `review:<event>`.
pub fn misconception_events(
    sessions: &[Session],
    reviews: &[GradedReview],
    gone: &Withdrawn,
) -> Vec<MisconceptionEvent> {
    let mut out = Vec::new();
    for s in sessions {
        for a in s.attempts() {
            if let Some(tag) = a.misconception.as_ref().filter(|t| !is_slip(t)) {
                out.push(MisconceptionEvent {
                    pack: s.pack().id.clone(),
                    task: s.task_id().clone(),
                    tag: tag.clone(),
                    source: format!("session:{}", s.id().as_str()),
                    at: a.submitted_utc,
                });
            }
        }
    }
    for r in reviews {
        if let Some(m) = (r.receipt.misconception.as_ref()).filter(|m| !is_slip(&m.tag)) {
            out.push(MisconceptionEvent {
                pack: r.receipt.pack.clone(),
                task: r.receipt.task.clone(),
                tag: m.tag.clone(),
                source: format!("review:{}", r.client_event),
                at: r.at,
            });
        }
    }
    out.retain(|e| !gone.holds(&e.pack, &e.task));
    out
}

/// The evidence on the tasks of `pack` (any revision with its identifier): lesson
/// sessions with an attempt (exams left out: their correctness stays withheld), review
/// answers, and the items of finished runs. A correct item of a finished delayed-transfer
/// run is [`Grade::DelayedTransfer`] when the run started at least 24 hours after the
/// task's first independent success; otherwise a correct item is
/// [`Grade::WeakFirstTry`] for a picked answer and [`Grade::FirstTry`] for a produced
/// one, a wrong item [`Grade::NotYet`]. A withdrawn task has none.
pub fn task_evidence(
    pack: &Pack,
    sessions: &[Session],
    reviews: &[GradedReview],
    runs: &[RunOf<'_>],
    gone: &Withdrawn,
) -> Vec<TaskEvidence> {
    let id = pack.id();
    let mut out = Vec::new();
    for s in sessions {
        if &s.pack().id != id || s.mode() == Mode::Exam {
            continue;
        }
        let Some(grade) = Grade::from_session(s) else {
            continue;
        };
        let at = s
            .attempts()
            .iter()
            .map(|a| a.submitted_utc)
            .max()
            .unwrap_or(UtcMillis(0));
        out.push(TaskEvidence {
            task: s.task_id().clone(),
            grade,
            at,
            corrected: s.evidence() == Evidence::Eliminated,
        });
    }
    for r in reviews {
        if &r.receipt.pack == id {
            out.push(TaskEvidence {
                task: r.receipt.task.clone(),
                grade: r.receipt.grade,
                at: r.at,
                corrected: false,
            });
        }
    }
    let mut first: BTreeMap<TaskId, UtcMillis> = BTreeMap::new();
    for e in &out {
        if e.grade.is_independent_success() {
            let f = first.entry(e.task.clone()).or_insert(e.at);
            *f = (*f).min(e.at);
        }
    }
    let mut finished: Vec<&RunOf<'_>> = runs.iter().filter(|r| r.run.is_finished()).collect();
    finished.sort_by_key(|r| {
        r.run
            .result()
            .map(|x| x.finished_utc)
            .unwrap_or(UtcMillis(0))
    });
    for r in finished {
        let Ok(result) = r.run.result() else {
            continue;
        };
        let started = r.run.started_utc();
        let sources = r.run.sources();
        for (i, item) in result.items.iter().enumerate() {
            let of_pack = match sources.get(i).copied().flatten() {
                Some(src) => &src.pack == id,
                None => r.pack == Some(id),
            };
            if !of_pack || pack.resolve(&item.id).is_none() {
                continue;
            }
            let grade = if !item.correct {
                Grade::NotYet
            } else if r.run.kind() == AssessmentKind::DelayedTransfer
                && first
                    .get(&item.id)
                    .is_some_and(|f| started.0 >= f.0.saturating_add(TRANSFER_DELAY_MS))
            {
                Grade::DelayedTransfer
            } else if item.given.is_guessable() {
                Grade::WeakFirstTry
            } else {
                Grade::FirstTry
            };
            // Runs are taken in finishing order, so a success in an earlier run counts
            // as the first success for a later delayed-transfer run (review 04core C6).
            if grade.is_independent_success() {
                let f = first.entry(item.id.clone()).or_insert(result.finished_utc);
                *f = (*f).min(result.finished_utc);
            }
            out.push(TaskEvidence {
                task: item.id.clone(),
                grade,
                at: result.finished_utc,
                corrected: false,
            });
        }
    }
    out.retain(|e| !gone.holds(id, &e.task));
    out
}

/// The calibration records of the stored evidence: every record with a confidence
/// whose answer's correctness the learner has seen. Session attempts outside exams (by
/// attempt identifier), review answers ([`review_attempt_id`] of their event) and items
/// of finished runs; anything else (an exam attempt, an open run, a record whose answer
/// is not in the history, an answer to a withdrawn task, "I don't know") is left out.
pub fn calibration_records(
    evidence: &[EvidenceRecord],
    sessions: &[Session],
    reviews: &[GradedReview],
    runs: &[RunOf<'_>],
    gone: &Withdrawn,
) -> Vec<CalibrationRecord> {
    let mut correct: BTreeMap<String, bool> = BTreeMap::new();
    let asked = |s: &&Session| s.mode() != Mode::Exam && !gone.holds(&s.pack().id, s.task_id());
    for s in sessions.iter().filter(asked) {
        for a in s.attempts() {
            correct.insert(a.id.as_str().to_owned(), a.correct);
        }
    }
    let said = |r: &&GradedReview| {
        r.receipt.feedback != Feedback::NotKnown && !gone.holds(&r.receipt.pack, &r.receipt.task)
    };
    for r in reviews.iter().filter(said) {
        correct.insert(review_attempt_id(&r.client_event), r.receipt.correct);
    }
    let mut results = BTreeMap::new();
    for r in runs {
        if let Ok(result) = r.run.result() {
            results.insert(r.run.id().as_str().to_owned(), (*r, result));
        }
    }
    let mut out = Vec::new();
    for e in evidence {
        let Some(confidence) = e.evidence.confidence else {
            continue;
        };
        let ok = match (&e.attempt_id, &e.run_id, e.item) {
            (Some(a), None, None) => correct.get(a).copied(),
            (None, Some(run), Some(i)) => results.get(run).and_then(|(r, result)| {
                let item = result.items.get(i as usize)?;
                let source = r.run.sources().get(i as usize).copied().flatten();
                let pack = source.map(|s| &s.pack).or(r.pack);
                let live = pack.is_none_or(|p| !gone.holds(p, &item.id));
                live.then_some(item.correct)
            }),
            _ => None,
        };
        if let Some(c) = ok {
            out.push(CalibrationRecord {
                topic: e.topic.clone(),
                confidence,
                correct: c,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assessment::items_from_pack;
    use crate::model::RunId;
    use crate::review::DAY_MS;

    #[test]
    fn a_slip_is_told_from_a_named_mistake() {
        for tag in ["slip", "slip-2", "slip-12"] {
            assert!(is_slip(tag), "{tag}");
        }
        for tag in ["", "slips", "slip-", "slip-of-sign", "slip-2x", "sign-slip"] {
            assert!(!is_slip(tag), "{tag}");
        }
    }

    fn solved_run(pack: &Pack, id: &str, kind: AssessmentKind, start: i64) -> AssessmentRun {
        let mut items = items_from_pack(pack);
        if kind == AssessmentKind::DelayedTransfer {
            items.retain(|i| !i.expected.is_guessable());
        }
        let mut run = AssessmentRun::start(
            RunId::new(id).expect("id"),
            kind,
            items,
            3,
            UtcMillis(start),
        )
        .expect("run");
        let order: Vec<TaskId> = run.order().into_iter().cloned().collect();
        for t in order {
            let answer = pack.task(&t).expect("task").answer.solution();
            run.submit(answer).expect("answer");
        }
        run.finish(UtcMillis(start + 60_000)).expect("finish");
        run
    }

    #[test]
    fn a_success_in_an_earlier_run_opens_the_delayed_transfer_of_a_later_one() {
        let pack = Pack::parse(include_str!("../../../packs/sine.json")).expect("pack");
        let quick = solved_run(&pack, "q-1", AssessmentKind::QuickCheck, 0);
        let transfer = solved_run(&pack, "t-1", AssessmentKind::DelayedTransfer, 2 * DAY_MS);
        let runs = [
            RunOf {
                run: &transfer,
                pack: Some(pack.id()),
            },
            RunOf {
                run: &quick,
                pack: Some(pack.id()),
            },
        ];
        let ev = task_evidence(&pack, &[], &[], &runs, &Withdrawn::default());
        let sine30: Vec<Grade> = ev
            .iter()
            .filter(|e| e.task.as_str() == "sine-30")
            .map(|e| e.grade)
            .collect();
        assert_eq!(sine30, [Grade::FirstTry, Grade::DelayedTransfer]);
        // A picked answer in a run is weak evidence, never a first success.
        assert!(
            ev.iter()
                .filter(|e| e.task.as_str() == "same-sine")
                .all(|e| e.grade == Grade::WeakFirstTry)
        );
    }
}
