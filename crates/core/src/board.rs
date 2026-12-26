//! The cards of the review with their places (D-118): the queue, the list of skills and the
//! states of the goals. The native store and the web store fill the same [`Board`], so all
//! of them agree on what is due, what holds and what comes next.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::firm::{Answers, is_shaky, may_go_ahead};
use crate::goals::{NextReason, StepDraft, StepFacts, StepSkill, StepState, route};
use crate::model::{PackId, TaskId, UtcMillis};
use crate::offer::{Offer, ahead_queue, offer};
use crate::pack::Pack;
use crate::places::{LocalDate, Place, Scope, Subject};
use crate::review::DAY_MS;
use crate::schedule::{Card, Queue, QueueRequest, RepairTarget, due_queue_before};

/// Characters of a prompt used where a task has no title.
const PROMPT_CHARS: usize = 200;

/// A card of the review with its place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillRow {
    /// Pack.
    pub pack_id: String,
    /// Task.
    pub task_id: String,
    /// Its title.
    pub title: String,
    /// The topic it was asked in, when it is here.
    pub thread_id: Option<String>,
    /// Subject.
    pub subject: Subject,
    /// Folder.
    pub folder_id: Option<String>,
    /// When it is offered: the due time, or earlier before a test.
    pub due_utc: i64,
    /// Due now, by the rule of the queue.
    pub due: bool,
    /// Can be practised today: due now, or ahead of its day (not answered today).
    pub ready: bool,
    /// How firmly it sits ([`crate::firm`]).
    pub firm: u8,
    /// A slip on it can be worked on now: it is ready, or the task has another variant.
    pub redo: bool,
    /// Missed again and again and still not holding ([`crate::firm::is_shaky`]).
    pub shaky: bool,
}

/// A step with what the learner marked on it, as stored and exported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepRow {
    /// The step.
    #[serde(flatten)]
    pub step: StepDraft,
    /// The learner said they know it.
    #[serde(default)]
    pub known: bool,
    /// The topic opened for it.
    #[serde(default)]
    pub thread_id: Option<String>,
}

/// A goal as stored and exported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalRow {
    /// Identifier.
    pub id: String,
    /// Name.
    pub name: String,
    /// What it is about.
    pub about: String,
    /// Subject, unless a folder decides it.
    pub subject: Subject,
    /// Folder.
    pub folder_id: Option<String>,
    /// Creation time, UTC milliseconds.
    pub created_utc: i64,
    /// Steps in order.
    pub steps: Vec<StepRow>,
}

/// One step as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoalStepView {
    /// The step with the learner's marks. The topic is none when it is not here.
    #[serde(flatten)]
    pub row: StepRow,
    /// What it stands at.
    pub state: StepState,
}

/// A goal as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Goal {
    /// Identifier.
    pub id: String,
    /// Name.
    pub name: String,
    /// What it is about.
    pub about: String,
    /// Subject.
    pub subject: Subject,
    /// Folder.
    pub folder_id: Option<String>,
    /// Steps in order.
    pub steps: Vec<GoalStepView>,
    /// Why the next step was chosen.
    pub reason: Option<NextReason>,
    /// Creation time, UTC milliseconds.
    pub created_utc: i64,
}

/// The topics a pack was asked in.
#[derive(Debug, Clone, Default)]
pub struct Home {
    /// Where it was asked last.
    pub last: Option<String>,
    /// Every one of them.
    pub all: BTreeSet<String>,
}

impl Home {
    /// Adds a topic: the later one counts as the last.
    pub fn add(&mut self, thread: String) {
        self.all.insert(thread.clone());
        self.last = Some(thread);
    }
}

/// What a task is called: its skill, else its title, else the start of its prompt.
pub fn name_of(pack: &Pack, task: &TaskId) -> Option<String> {
    let t = pack.resolve(task)?;
    let skill = t.meta.skill.as_ref().and_then(|id| {
        let skill = pack.skills().iter().find(|s| &s.id == id);
        skill.map(|s| s.title.clone())
    });
    let title = skill.unwrap_or_else(|| t.title.clone());
    Some(if title.trim().is_empty() {
        t.prompt.chars().take(PROMPT_CHARS).collect()
    } else {
        title
    })
}

/// The cards of the review and everything their state is read from.
#[derive(Debug)]
pub struct Board {
    /// Time.
    pub now: UtcMillis,
    /// Start of the learner's day.
    pub day: UtcMillis,
    /// The cards.
    pub cards: Vec<Card>,
    /// The cards of withdrawn tasks: they tell only that a topic had some.
    pub withdrawn: Vec<Card>,
    /// The newest revision of every pack a card or a repair names.
    pub packs: BTreeMap<PackId, Arc<Pack>>,
    /// Repeated misconceptions to repair.
    pub repairs: Vec<RepairTarget>,
    /// What was answered.
    pub answers: Answers,
    /// The topics of every pack, by its identifier.
    pub homes: BTreeMap<String, Home>,
    /// The place of every topic.
    pub threads: BTreeMap<String, Place>,
    /// The test dates of the folders that have one.
    pub tests: BTreeMap<String, LocalDate>,
}

impl Board {
    /// Where the skills of a pack belong. Those of a topic that is gone keep the subject of
    /// a built-in pack.
    pub fn place(&self, pack: &PackId) -> Place {
        let last = self.homes.get(pack.as_str()).and_then(|h| h.last.as_ref());
        match last.and_then(|t| self.threads.get(t)) {
            Some(p) => p.clone(),
            None => Place {
                subject: Subject::of_topic(pack.as_str()),
                folder_id: None,
            },
        }
    }

    fn test(&self, card: &Card) -> Option<LocalDate> {
        self.tests.get(&self.place(&card.pack).folder_id?).copied()
    }

    fn known(&self, card: &Card) -> Option<&Pack> {
        let p = self.packs.get(&card.pack)?;
        p.resolve(&card.task).map(|_| &**p)
    }

    fn offer(&self, card: &Card) -> Offer {
        let refs: Vec<&Pack> = self.known(card).into_iter().collect();
        offer(card, &refs, self.now, Some(self.day), self.test(card))
    }

    fn due(&self, card: &Card, o: &Offer) -> bool {
        let same = |r: &RepairTarget| r.pack == card.pack && r.task == card.task;
        o.open || self.repairs.iter().any(same)
    }

    fn firm(&self, card: &Card) -> u8 {
        self.answers.firmness(card, self.day)
    }

    /// The review of the task can be opened now. A miss of today waits for tomorrow, also when
    /// the task has another variant (D-113).
    fn redo(&self, card: &Card, due: bool) -> bool {
        due || may_go_ahead(&card.state, self.day)
    }

    /// Every card with its place, firmness and the time it is offered.
    pub fn rows(&self) -> Vec<SkillRow> {
        let row = |c: &Card| {
            let title = name_of(self.known(c)?, &c.task)?;
            let home = self.homes.get(c.pack.as_str());
            let place = self.place(&c.pack);
            let o = self.offer(c);
            let due = self.due(c, &o);
            Some(SkillRow {
                pack_id: c.pack.as_str().to_owned(),
                task_id: c.task.as_str().to_owned(),
                title,
                thread_id: home
                    .and_then(|h| h.last.clone())
                    .filter(|t| self.threads.contains_key(t)),
                subject: place.subject.unwrap_or(Subject::Other),
                folder_id: place.folder_id,
                due_utc: o.due_utc.0,
                due,
                ready: due || may_go_ahead(&c.state, self.day),
                firm: self.firm(c),
                redo: self.redo(c, due),
                shaky: is_shaky(&c.state, self.firm(c)),
            })
        };
        self.cards.iter().filter_map(row).collect()
    }

    /// Today's queue of `scope`, or with `ahead` what that queue does not give: what the
    /// limit held back and what is not due yet. `answered` counts the
    /// review answers of today by pack. Returns those that lie in the scope too.
    pub fn queue(
        &self,
        limit: u32,
        answered: &BTreeMap<String, u32>,
        scope: Option<&Scope>,
        ahead: bool,
    ) -> (Queue, u32) {
        let inside = |pack: &PackId| scope.is_none_or(|s| s.holds(&self.place(pack)));
        let cards: Vec<Card> = self
            .cards
            .iter()
            .filter(|x| inside(&x.pack))
            .cloned()
            .collect();
        let refs: Vec<&Pack> = self.packs.values().map(Arc::as_ref).collect();
        let answered_today = answered
            .iter()
            .filter(|(pack, _)| PackId::new(pack.as_str()).is_ok_and(|p| inside(&p)))
            .fold(0u32, |n, (_, of_pack)| n.saturating_add(*of_pack));
        let test = |x: &Card| self.test(x);
        let repairs = self.repairs.iter().filter(|r| inside(&r.pack));
        let repairs: Vec<RepairTarget> = repairs.cloned().collect();
        let req = QueueRequest {
            now: self.now,
            limit,
            answered_today,
            seed: u64::try_from(self.day.0.div_euclid(DAY_MS)).unwrap_or(0),
            day_start: Some(self.day),
        };
        let mut queue = due_queue_before(&cards, &repairs, &refs, req, &test);
        if ahead {
            let when = (self.now, self.day);
            let firm = |x: &Card| self.firm(x);
            queue = ahead_queue(&cards, &refs, when, limit, &queue, &test, &firm);
        }
        (queue, answered_today)
    }

    /// Firmness and "due now" of the skills asked in a topic.
    fn skills_of(&self, thread: &str) -> Vec<StepSkill> {
        let here = |c: &&Card| self.asked_in(c, thread) && self.known(c).is_some();
        let read = |c: &Card| {
            let due = self.due(c, &self.offer(c));
            StepSkill {
                firm: self.firm(c),
                due,
                redo: self.redo(c, due),
            }
        };
        self.cards.iter().filter(here).map(read).collect()
    }

    fn asked_in(&self, card: &Card, thread: &str) -> bool {
        let home = self.homes.get(card.pack.as_str());
        home.is_some_and(|h| h.all.contains(thread))
    }

    /// A goal with the state of every step. A topic that is not here is none.
    pub fn goal(&self, mut g: GoalRow) -> Goal {
        for s in &mut g.steps {
            s.thread_id = s.thread_id.take().filter(|t| self.threads.contains_key(t));
        }
        let facts: Vec<StepFacts<'_>> = g
            .steps
            .iter()
            .map(|s| StepFacts {
                id: &s.step.id,
                requires: s.step.requires.iter().map(String::as_str).collect(),
                known: s.known,
                opened: s.thread_id.is_some(),
                skills: s
                    .thread_id
                    .as_deref()
                    .map_or(Vec::new(), |t| self.skills_of(t)),
                emptied: s
                    .thread_id
                    .as_deref()
                    .is_some_and(|t| self.withdrawn.iter().any(|c| self.asked_in(c, t))),
            })
            .collect();
        let (states, reason) = route(&facts);
        let steps = g.steps.into_iter().zip(states);
        Goal {
            steps: steps
                .map(|(row, state)| GoalStepView { row, state })
                .collect(),
            id: g.id,
            name: g.name,
            about: g.about,
            subject: g.subject,
            folder_id: g.folder_id,
            reason,
            created_utc: g.created_utc,
        }
    }
}
