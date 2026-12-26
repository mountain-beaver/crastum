//! Assessment runs: quick checks, placement checks, exams, reviews and delayed transfer.
//!
//! A run pins its item order from a seed when it starts, keeps a cursor and the pending
//! (typed but not submitted) input, and can be serialized at any point and resumed with
//! the same item and input. While a run is open it is isolated from all help: no hints,
//! no tutor, no answers, no explanations and no solution history. Correctness and the
//! worked explanations appear only after [`AssessmentRun::finish`].

use crate::answer::{Answer, AnswerError, Expected, InputSpec, NearMiss};
use crate::model::{PackId, Revision, RunId, TaskId, UtcMillis};
use crate::pack::{Pack, Scene, SceneView};
use crate::rng::SplitMix64;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Most items in one run: as many as a pack may have tasks, so every valid pack can be
/// turned into a run with [`items_from_pack`].
pub const MAX_ITEMS: usize = crate::limits::MAX_TASKS;
/// Longest pending input kept for an interrupted item, in characters.
pub const MAX_PENDING_CHARS: usize = 256;

/// Type of assessment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssessmentKind {
    /// Short check without hints.
    QuickCheck,
    /// Placement check whose passed topics can reorder the plan.
    Placement,
    /// Exam: explanations after all answers.
    Exam,
    /// Due review of one topic.
    Review,
    /// New application after a delay, without choices or hints.
    DelayedTransfer,
}

/// One item with its hidden key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Item identifier (task or template instance).
    pub id: TaskId,
    /// Question shown to the learner.
    pub prompt: String,
    /// Answer key. Hidden until the run finishes.
    pub expected: Expected,
    /// Worked explanation. Hidden until the run finishes.
    pub explanation: String,
    /// The task's scene (start state or expression, and its non-visual table), shown
    /// with the item. A scene answer's goal has the same kind as a model scene's start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<Scene>,
    /// The pack the item comes from, in a mixed check over several packs
    /// ([`AssessmentRun::start_mixed`]); absent in a single-pack run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ItemSource>,
}

/// The pack and revision of an item in a mixed check.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSource {
    /// Pack (the topic).
    pub pack: PackId,
    /// Revision.
    pub rev: Revision,
}

impl Item {
    /// The key is well formed and fits the scene (review 01b: scene items need their
    /// start state and table to be answerable).
    fn is_well_formed(&self) -> bool {
        let scene_fits = match (&self.expected, self.scene.as_ref().and_then(Scene::start)) {
            (Expected::Scene { goal }, Some(start)) => {
                goal.kind() == start.kind() && !goal.equivalent(start)
            }
            _ => true,
        };
        let reveals = self
            .scene
            .as_ref()
            .is_some_and(|s| crate::pack::plot_reveals_answer(s, &self.expected));
        self.expected.validate().is_ok() && scene_fits && !reveals
    }
}

/// Builds one item per pack task with the task's answer contract; the explanation is its
/// hint.
pub fn items_from_pack(pack: &Pack) -> Vec<Item> {
    // Reserve tasks are never part of an ordinary check.
    pack.listed()
        .map(|t| Item {
            id: t.id.clone(),
            prompt: t.prompt.clone(),
            expected: t.answer.clone(),
            explanation: t.hint.clone(),
            scene: t.scene.clone(),
            source: None,
        })
        .collect()
}

/// Items of `pack` for a mixed check: every task, tagged with the pack as its source.
/// For a delayed transfer, tasks answered by picking are left out (as for a single pack).
pub fn mixed_items(pack: &Pack, kind: AssessmentKind) -> Vec<Item> {
    let source = ItemSource {
        pack: pack.id().clone(),
        rev: pack.rev(),
    };
    items_from_pack(pack)
        .into_iter()
        .filter(|i| kind != AssessmentKind::DelayedTransfer || !i.expected.is_guessable())
        .map(|mut i| {
            i.source = Some(source.clone());
            i
        })
        .collect()
}

/// Most packs in one mixed check.
pub const MAX_MIX_PACKS: usize = 20;

/// Why an assessment operation was refused. Nothing changes when an error is returned.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum AssessmentError {
    /// A run needs at least one item.
    #[error("an assessment needs at least one item")]
    NoItems,
    /// Too many items.
    #[error("{count} items, more than {max}")]
    TooManyItems {
        /// Number of items.
        count: usize,
        /// Limit.
        max: usize,
    },
    /// Hints, tutor, answers and explanations are locked while the run is open.
    #[error("help is locked until the assessment is finished")]
    HelpLocked,
    /// Every item is already answered.
    #[error("every item is already answered")]
    NoCurrentItem,
    /// The run is finished; it accepts no more input.
    #[error("the assessment is finished")]
    Finished,
    /// Results exist only after finishing.
    #[error("the assessment is not finished")]
    NotFinished,
    /// Finishing needs an answer for every item.
    #[error("{remaining} items still need an answer")]
    Incomplete {
        /// Unanswered items.
        remaining: usize,
    },
    /// The pending input is longer than allowed.
    #[error("pending input longer than {max} characters")]
    PendingTooLong {
        /// Limit in characters.
        max: usize,
    },
    /// The answer cannot be graded against the current item.
    #[error("{error}")]
    InvalidAnswer {
        /// Why the answer cannot be graded.
        error: AnswerError,
    },
    /// An item's answer key is malformed or does not fit its scene.
    #[error("item {index} has a malformed answer key")]
    MalformedItem {
        /// Zero-based index of the item as supplied.
        index: usize,
    },
    /// Delayed transfer needs produced answers (number, expression, scene); this item can
    /// be answered by picking (choice, true/false, multi-select, ordering).
    #[error("item {index} can be guessed; delayed transfer needs a produced answer")]
    GuessableItem {
        /// Zero-based index of the item as supplied.
        index: usize,
    },
    /// A mixed check needs one or more groups of items, each from one pack, every item
    /// tagged with its group's pack, no pack twice, at most [`MAX_MIX_PACKS`].
    #[error("invalid mixed check: {detail}")]
    InvalidMix {
        /// Which rule failed.
        detail: &'static str,
    },
    /// A restored snapshot breaks a run invariant.
    #[error("invalid assessment snapshot: {detail}")]
    InvalidSnapshot {
        /// Which invariant failed.
        detail: &'static str,
    },
}

/// Answer-free view of the current item.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemView {
    /// Zero-based position in the run.
    pub index: usize,
    /// Number of items.
    pub total: usize,
    /// Question.
    pub prompt: String,
    /// Answer kind expected (`numeric`, `choice`, a scene kind).
    pub answer_kind: &'static str,
    /// The answer control (options, unit, variables), without the key.
    pub input: InputSpec,
    /// The item's scene with its start state and non-visual table, when it has one; a
    /// plot as points, never its expression.
    pub scene: Option<SceneView>,
    /// Input typed before an interruption.
    pub pending: String,
    /// The item's pack in a mixed check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ItemSource>,
}

/// Graded item after the run finished.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemResult {
    /// Item identifier.
    pub id: TaskId,
    /// Question.
    pub prompt: String,
    /// The learner's answer.
    pub given: Answer,
    /// Whether it was correct.
    pub correct: bool,
    /// The answer key.
    pub expected: Expected,
    /// Worked explanation.
    pub explanation: String,
    /// The item's pack in a mixed check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<ItemSource>,
}

/// Score and reviewable explanations.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AssessmentResult {
    /// Correct answers.
    pub score: u32,
    /// Items.
    pub total: u32,
    /// Per item, in run order.
    pub items: Vec<ItemResult>,
    /// Finish time (injected).
    pub finished_utc: UtcMillis,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunData {
    id: RunId,
    kind: AssessmentKind,
    seed: u64,
    items: Vec<Item>,
    answers: Vec<Answer>,
    pending: String,
    started_utc: UtcMillis,
    finished_utc: Option<UtcMillis>,
}

/// The rules every run's items keep: 1 to [`MAX_ITEMS`] items, well-formed keys, and
/// produced answers only in a delayed transfer.
fn check_items(kind: AssessmentKind, items: &[Item]) -> Result<(), AssessmentError> {
    if items.is_empty() {
        return Err(AssessmentError::NoItems);
    }
    if items.len() > MAX_ITEMS {
        return Err(AssessmentError::TooManyItems {
            count: items.len(),
            max: MAX_ITEMS,
        });
    }
    if let Some(index) = items.iter().position(|i| !i.is_well_formed()) {
        return Err(AssessmentError::MalformedItem { index });
    }
    if kind == AssessmentKind::DelayedTransfer
        && let Some(index) = items.iter().position(|i| i.expected.is_guessable())
    {
        return Err(AssessmentError::GuessableItem { index });
    }
    Ok(())
}

/// An assessment run. Serializable at any point for interruption and resume.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RunData", into = "RunData")]
pub struct AssessmentRun {
    data: RunData,
}

impl From<AssessmentRun> for RunData {
    fn from(r: AssessmentRun) -> RunData {
        r.data
    }
}

impl TryFrom<RunData> for AssessmentRun {
    type Error = AssessmentError;
    fn try_from(d: RunData) -> Result<AssessmentRun, AssessmentError> {
        let bad = |reason| Err(AssessmentError::InvalidSnapshot { detail: reason });
        if d.items.is_empty() || d.items.len() > MAX_ITEMS {
            return bad("item count out of range");
        }
        if d.answers.len() > d.items.len() {
            return bad("more answers than items");
        }
        if d.finished_utc.is_some() && d.answers.len() != d.items.len() {
            return bad("finished with unanswered items");
        }
        if d.pending.chars().count() > MAX_PENDING_CHARS {
            return bad("pending input too long");
        }
        if d.items.iter().any(|i| !i.is_well_formed()) {
            return bad("an item has a malformed answer key");
        }
        if d.kind == AssessmentKind::DelayedTransfer
            && d.items.iter().any(|i| i.expected.is_guessable())
        {
            return bad("a delayed transfer item can be guessed");
        }
        if d.items
            .iter()
            .zip(&d.answers)
            .any(|(item, answer)| item.expected.check(answer).is_err())
        {
            return bad("an answer does not fit its item");
        }
        Ok(AssessmentRun { data: d })
    }
}

impl AssessmentRun {
    /// Starts a run. The item order is a seeded shuffle of `items`, fixed for the run.
    pub fn start(
        id: RunId,
        kind: AssessmentKind,
        mut items: Vec<Item>,
        seed: u64,
        now: UtcMillis,
    ) -> Result<AssessmentRun, AssessmentError> {
        check_items(kind, &items)?;
        SplitMix64::new(seed).shuffle(&mut items);
        Ok(AssessmentRun::pinned(id, kind, items, seed, now))
    }

    /// Starts a mixed check over several packs (out/02: checks ran over one pack). Each
    /// group holds the items of one pack, every item tagged with that pack
    /// ([`mixed_items`]). The order is seeded and interleaved: each group is shuffled,
    /// then cut to `per_pack` items when given, the groups are put in a shuffled order,
    /// and items are taken one per group in turn, so two items of one pack are adjacent
    /// only when the other packs have run out. The same exam rules as [`Self::start`]:
    /// help locked until finish, no verdict before it, delayed transfer refuses items
    /// that can be answered by picking.
    pub fn start_mixed(
        id: RunId,
        kind: AssessmentKind,
        mut groups: Vec<Vec<Item>>,
        per_pack: Option<usize>,
        seed: u64,
        now: UtcMillis,
    ) -> Result<AssessmentRun, AssessmentError> {
        let mix = |detail| Err(AssessmentError::InvalidMix { detail });
        if groups.is_empty() || groups.iter().any(Vec::is_empty) {
            return Err(AssessmentError::NoItems);
        }
        if groups.len() > MAX_MIX_PACKS {
            return mix("too many packs");
        }
        if per_pack == Some(0) {
            return mix("per_pack must be at least 1");
        }
        let mut packs = std::collections::BTreeSet::new();
        for g in &groups {
            let Some(first) = g[0].source.as_ref() else {
                return mix("an item has no source pack");
            };
            if g.iter().any(|i| i.source.as_ref() != Some(first)) {
                return mix("a group mixes packs");
            }
            if !packs.insert(first.pack.clone()) {
                return mix("a pack appears twice");
            }
        }
        let mut rng = SplitMix64::new(seed);
        for g in &mut groups {
            rng.shuffle(g);
            if let Some(n) = per_pack {
                g.truncate(n);
            }
        }
        rng.shuffle(&mut groups);
        let mut lanes: Vec<std::collections::VecDeque<Item>> =
            groups.into_iter().map(Into::into).collect();
        let mut items = Vec::new();
        loop {
            let mut moved = false;
            for lane in &mut lanes {
                if let Some(i) = lane.pop_front() {
                    items.push(i);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        check_items(kind, &items)?;
        Ok(AssessmentRun::pinned(id, kind, items, seed, now))
    }

    fn pinned(
        id: RunId,
        kind: AssessmentKind,
        items: Vec<Item>,
        seed: u64,
        now: UtcMillis,
    ) -> AssessmentRun {
        AssessmentRun {
            data: RunData {
                id,
                kind,
                seed,
                items,
                answers: Vec::new(),
                pending: String::new(),
                started_utc: now,
                finished_utc: None,
            },
        }
    }

    /// When the run started.
    pub fn started_utc(&self) -> UtcMillis {
        self.data.started_utc
    }

    /// The source pack of each item in run order (`None` in a single-pack run).
    pub fn sources(&self) -> Vec<Option<&ItemSource>> {
        self.data.items.iter().map(|i| i.source.as_ref()).collect()
    }

    /// Run identifier.
    pub fn id(&self) -> &RunId {
        &self.data.id
    }

    /// Assessment type.
    pub fn kind(&self) -> AssessmentKind {
        self.data.kind
    }

    /// Item identifiers in the pinned order.
    pub fn order(&self) -> Vec<&TaskId> {
        self.data.items.iter().map(|i| &i.id).collect()
    }

    /// Number of answered items (the cursor).
    pub fn cursor(&self) -> usize {
        self.data.answers.len()
    }

    /// Whether the run has finished.
    pub fn is_finished(&self) -> bool {
        self.data.finished_utc.is_some()
    }

    /// The current item without its key, or `None` when every item is answered.
    pub fn current(&self) -> Option<ItemView> {
        let index = self.cursor();
        let item = self.data.items.get(index)?;
        Some(ItemView {
            index,
            total: self.data.items.len(),
            prompt: item.prompt.clone(),
            answer_kind: item.expected.kind_name(),
            input: item.expected.input(self.data.seed ^ index as u64),
            scene: item.scene.as_ref().map(Scene::view),
            pending: self.data.pending.clone(),
            source: item.source.clone(),
        })
    }

    /// Keeps typed but unsubmitted input so an interrupted run resumes with it.
    pub fn save_pending(&mut self, text: &str) -> Result<(), AssessmentError> {
        self.ensure_open()?;
        if text.chars().count() > MAX_PENDING_CHARS {
            return Err(AssessmentError::PendingTooLong {
                max: MAX_PENDING_CHARS,
            });
        }
        self.data.pending = text.to_owned();
        Ok(())
    }

    /// Records the answer to the current item and moves the cursor. Reveals nothing
    /// about correctness. Returns the new cursor.
    pub fn submit(&mut self, answer: Answer) -> Result<usize, AssessmentError> {
        self.ensure_open()?;
        let item = self
            .data
            .items
            .get(self.cursor())
            .ok_or(AssessmentError::NoCurrentItem)?;
        let answer = match item.expected.read(&item.prompt, answer.clone()) {
            // "Only capital letters differ" would confirm the word before the run ends.
            Err(AnswerError::NotAsked {
                why: NearMiss::Case,
            }) if item.expected.check(&answer).is_ok_and(|v| v.correct) => answer,
            read => read.map_err(|error| AssessmentError::InvalidAnswer { error })?,
        };
        // Validate the kind now so a malformed answer is refused, not scored as wrong.
        item.expected
            .check(&answer)
            .map_err(|error| AssessmentError::InvalidAnswer { error })?;
        self.data.answers.push(answer);
        self.data.pending.clear();
        Ok(self.cursor())
    }

    /// Hints, tutor and solution history are refused while the run is open, even when a
    /// host command asks directly.
    pub fn request_help(&self) -> Result<(), AssessmentError> {
        if self.is_finished() {
            Ok(())
        } else {
            Err(AssessmentError::HelpLocked)
        }
    }

    /// Finishes the run once every item is answered. Calling it again returns the same
    /// result with the original finish time.
    pub fn finish(&mut self, now: UtcMillis) -> Result<AssessmentResult, AssessmentError> {
        if !self.is_finished() {
            let remaining = self.data.items.len() - self.cursor();
            if remaining > 0 {
                return Err(AssessmentError::Incomplete { remaining });
            }
            self.data.finished_utc = Some(now);
        }
        self.result()
    }

    /// Score and explanations; only after [`AssessmentRun::finish`].
    pub fn result(&self) -> Result<AssessmentResult, AssessmentError> {
        let finished_utc = self.data.finished_utc.ok_or(AssessmentError::NotFinished)?;
        let items: Vec<ItemResult> = self
            .data
            .items
            .iter()
            .zip(&self.data.answers)
            .map(|(item, given)| ItemResult {
                id: item.id.clone(),
                prompt: item.prompt.clone(),
                given: given.clone(),
                correct: item.expected.check(given).is_ok_and(|v| v.correct),
                expected: item.expected.clone(),
                explanation: item.explanation.clone(),
                source: item.source.clone(),
            })
            .collect();
        Ok(AssessmentResult {
            score: items.iter().filter(|i| i.correct).count() as u32,
            total: items.len() as u32,
            items,
            finished_utc,
        })
    }

    fn ensure_open(&self) -> Result<(), AssessmentError> {
        if self.is_finished() {
            Err(AssessmentError::Finished)
        } else {
            Ok(())
        }
    }
}
