//! The review cards with their places (D-118): the queue, the list of skills and what the
//! goals read. One loader for all three, so they agree on what is due and what holds.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::sync::Arc;

use atlas_core::board::{self, Home, SkillRow};
use atlas_core::firm::Answers;
use atlas_core::history::misconception_events;
use atlas_core::model::{PackId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::places::{Scope, Subject};
use atlas_core::review::Grade;
use atlas_core::schedule::{DEFAULT_DAILY_LIMIT, MAX_DAILY_LIMIT, repair_targets, today};
use rusqlite::Connection;
use serde::Deserialize;

use crate::learning::packs_asked_now;
use crate::marks::withdrawn;
use crate::places::{Places, corrupt, require_folder};
use crate::study::{History, ReviewQueueView, cards, check_day_start, latest_packs, queue_entry};
use crate::{Store, StoreError, model};

/// What the review queue is asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueAsk {
    /// Answers a day (default [`DEFAULT_DAILY_LIMIT`]); with `ahead` the most items.
    #[serde(default)]
    pub limit: Option<u32>,
    /// The learner's local midnight; the UTC one without it.
    #[serde(default)]
    pub day_start_utc: Option<i64>,
    /// Only the skills of one subject or folder. Every count follows it.
    #[serde(default)]
    pub scope: Option<Scope>,
    /// Practise now: the skills that are not due, the weakest first.
    #[serde(default)]
    pub ahead: bool,
}

/// Every pack a topic asks from, from the weakest tie to the strongest: a built-in topic,
/// the lesson drafted for it, "Check understanding", a session.
fn homes(c: &Connection) -> Result<BTreeMap<String, Home>, StoreError> {
    let mut out: BTreeMap<String, Home> = BTreeMap::new();
    for sql in [
        "SELECT 'atlas.'||topic, id FROM thread WHERE topic IS NOT NULL ORDER BY updated_utc, id",
        "SELECT json_extract(s.view_json,'$.pack.id'), s.thread_id FROM thread_state s
           WHERE json_type(s.view_json,'$.pack.id')='text' ORDER BY s.updated_utc, s.thread_id",
        "SELECT p.pack_id, p.thread_id FROM practice_pack p JOIN thread t ON t.id=p.thread_id
           ORDER BY t.updated_utc, t.id",
        "SELECT pack_id, thread_id FROM session ORDER BY started_utc, id",
    ] {
        let mut st = c.prepare(sql)?;
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (pack, thread) = row?;
            out.entry(pack).or_default().add(thread);
        }
    }
    Ok(out)
}

/// The packs asked last in other topics of the same subject as `thread`. None for a topic
/// without a subject: what lies under `other` has nothing in common. A pack the learner is
/// asked about without help right now is left out ([`packs_asked_now`]): what they missed in
/// it must not reach a model from a topic beside.
pub(crate) fn packs_beside(c: &Connection, thread: &str) -> Result<BTreeSet<String>, StoreError> {
    let threads = Places::load(c)?.threads(c)?;
    let subject = |id: &String| threads.get(id).and_then(|(p, _)| p.subject);
    let own = subject(&thread.to_owned()).filter(|s| *s != Subject::Other);
    let Some(own) = own else {
        return Ok(BTreeSet::new());
    };
    let beside = |h: &Home| h.last.as_ref().is_some_and(|t| subject(t) == Some(own));
    let packs = homes(c)?.into_iter().filter(|(_, h)| beside(h));
    let packs: BTreeSet<String> = packs.map(|(pack, _)| pack).collect();
    if packs.is_empty() {
        return Ok(packs);
    }
    Ok(&packs - &packs_asked_now(c)?)
}

/// The board of the core with what it was read from.
pub(crate) struct Board {
    pub(crate) core: board::Board,
    pub(crate) places: Places,
    history: History,
}

impl Board {
    pub(crate) fn load(
        c: &Connection,
        day_start: Option<UtcMillis>,
        now: UtcMillis,
    ) -> Result<Board, StoreError> {
        let day = check_day_start(day_start, now).ok_or(StoreError::Invalid {
            field: "day_start_utc",
            reason: "must lie within the 26 hours before now",
        })?;
        let gone = withdrawn(c)?;
        let (cards, out) = gone.split(cards(c)?);
        let history = History::load(c, None)?;
        let events = misconception_events(&history.sessions, &history.reviews, &gone);
        let ids: BTreeSet<String> = cards
            .iter()
            .map(|x| x.pack.as_str().to_owned())
            .chain(events.iter().map(|e| e.pack.as_str().to_owned()))
            .collect();
        let packs = latest_packs(c, &ids)?;
        let refs: Vec<&Pack> = packs.iter().map(Arc::as_ref).collect();
        let repairs = repair_targets(&events, &refs, &cards, &gone);
        let mut answers = Answers::read(&history.sessions, &history.reviews);
        logged_answers(c, &mut answers)?;
        let places = Places::load(c)?;
        let threads = places.threads(c)?;
        Ok(Board {
            core: board::Board {
                now,
                day,
                repairs,
                cards,
                withdrawn: out,
                answers,
                homes: homes(c)?,
                threads: threads.into_iter().map(|(id, (p, _))| (id, p)).collect(),
                tests: places.tests(),
                packs: packs.into_iter().map(|p| (p.id().clone(), p)).collect(),
            },
            places,
            history,
        })
    }

    fn queue(
        &self,
        c: &Connection,
        limit: u32,
        ask: &QueueAsk,
    ) -> Result<ReviewQueueView, StoreError> {
        let answered = answered_in(c, &today(self.core.day, self.core.now))?;
        let (q, answered_today) = self
            .core
            .queue(limit, &answered, ask.scope.as_ref(), ask.ahead);
        let refs: Vec<&Pack> = self.core.packs.values().map(Arc::as_ref).collect();
        let runs = self.history.run_refs();
        let entry = |item| queue_entry(item, &refs, &self.core.cards, &self.history, &runs);
        Ok(ReviewQueueView {
            items: q.items.into_iter().filter_map(entry).collect(),
            remaining_today: q.remaining_today,
            held_back: q.held_back,
            answered_today,
            limit,
            next_due_utc: q.next_due_utc,
        })
    }
}

/// Right answers of the sync's log: those of other devices, and of topics that are gone.
fn logged_answers(c: &Connection, answers: &mut Answers) -> Result<(), StoreError> {
    let mut st = c.prepare(
        "SELECT skill, at_utc, grade FROM review_log
         WHERE eliminated=0 AND json_extract(kept_json,'$.mode')<>'exam'
           AND json_extract(kept_json,'$.correct')=1",
    )?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (skill, at, grade) in rows {
        let grade: Grade = serde_json::from_value(serde_json::Value::String(grade))
            .map_err(|_| corrupt("a review log line is damaged"))?;
        if let Some((pack, task)) = skill.split_once('/')
            && let (Ok(pack), Ok(task)) = (PackId::new(pack), TaskId::new(task))
            && atlas_core::firm::is_right(grade)
        {
            answers.add_right(pack, task, UtcMillis(at));
        }
    }
    Ok(())
}

/// Review answers given in `today`, by pack.
fn answered_in(
    c: &Connection,
    today: &RangeInclusive<i64>,
) -> Result<BTreeMap<String, u32>, StoreError> {
    let mut st = c.prepare(
        "SELECT pack_id, count(*) FROM review_answer
         WHERE submitted_utc BETWEEN ?1 AND ?2 GROUP BY pack_id",
    )?;
    let rows = st.query_map([today.start(), today.end()], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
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
        let ask = QueueAsk {
            limit,
            day_start_utc: day_start.map(|d| d.0),
            ..QueueAsk::default()
        };
        self.review_queue_in(&ask, now)
    }

    /// [`Store::review_queue`] of one subject or folder, or practice ahead of time. A
    /// folder with a test brings its skills back the day before at the latest.
    pub fn review_queue_in(
        &mut self,
        ask: &QueueAsk,
        now: UtcMillis,
    ) -> Result<ReviewQueueView, StoreError> {
        let limit = ask.limit.unwrap_or(DEFAULT_DAILY_LIMIT);
        if limit > MAX_DAILY_LIMIT {
            return Err(StoreError::Invalid {
                field: "limit",
                reason: "at most 200 items a day",
            });
        }
        if let Some(Scope::Folder { folder_id }) = &ask.scope {
            model::id("scope.folder_id", folder_id)?;
        }
        self.read(|c| {
            if let Some(Scope::Folder { folder_id }) = &ask.scope {
                require_folder(c, folder_id)?;
            }
            let board = Board::load(c, ask.day_start_utc.map(UtcMillis), now)?;
            board.queue(c, limit, ask)
        })
    }

    /// Every card of the review with its place, firmness and the time it is offered.
    pub fn skill_list(
        &mut self,
        day_start: Option<UtcMillis>,
        now: UtcMillis,
    ) -> Result<Vec<SkillRow>, StoreError> {
        self.read(|c| Ok(Board::load(c, day_start, now)?.core.rows()))
    }
}
