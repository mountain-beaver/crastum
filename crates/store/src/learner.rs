//! What the review memory says about the skills of one thread's packs (D-116), and after
//! them of the other topics of its subject (D-118): the last misses and what holds. Read
//! only. The texts are those the learner has been shown (a
//! title, a skill, a prompt, an option, the repair of the learner's own mistake) and the
//! learner's own wrong answer: never an answer key, an accepted form or a hint.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use atlas_core::answer::{Answer, ChoiceOption, InputSpec};
use atlas_core::board::name_of;
use atlas_core::memory::is_missed;
use atlas_core::model::{PackId, TaskId, UtcMillis};
use atlas_core::pack::{Pack, TaskView};
use atlas_core::review::{DAY_MS, ReviewState};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use crate::learning::{load_pack, load_session, view_of};
use crate::marks::withdrawn;
use crate::skills::packs_beside;
use crate::threads::require_thread;
use crate::{Store, StoreError, model};

/// A skill holds when its next review is this many days after the last answer.
const HOLDS_DAYS: i64 = 5;

/// A skill whose last answer was a miss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissedSkill {
    /// The skill's or task's title, else the start of its prompt.
    pub name: String,
    /// The prompt as the attempt showed it; empty when the version cannot be told.
    pub question: String,
    /// The learner's wrong answer as read on the screen; empty when only the solution was
    /// opened, or the answer cannot be read back.
    pub answer: String,
    /// The repair of the catalogued misconception that wrong answer matches, in the version
    /// that was shown; empty when none does.
    pub why: String,
}

/// The review memory of one thread's packs, most recent first, then of its subject. Not yet bounded in length:
/// what leaves the device is cut by its reader.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThreadMemory {
    /// Missed the last time.
    pub missed: Vec<MissedSkill>,
    /// Remembered well.
    pub holds: Vec<String>,
}

/// The packs of a thread's lessons: of its sessions, of its built-in topic and the lesson a
/// model drafted for it.
pub(crate) fn lesson_packs(
    c: &Connection,
    thread_id: &str,
) -> Result<BTreeSet<String>, StoreError> {
    let topic = require_thread(c, thread_id)?.topic;
    let view = view_of(c, thread_id)?;
    let mut packs: BTreeSet<String> = {
        let mut st = c.prepare("SELECT DISTINCT pack_id FROM session WHERE thread_id=?1")?;
        st.query_map([thread_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    packs.extend(topic.map(|t| format!("atlas.{t}")));
    packs.extend(view["pack"]["id"].as_str().map(str::to_owned));
    Ok(packs)
}

/// A card of the review memory.
struct Card {
    pack: String,
    task: TaskId,
    state: ReviewState,
    attempt: String,
}

/// The cards of the packs that are still asked, the latest answered first.
fn cards(c: &Connection, packs: &BTreeSet<String>) -> Result<Vec<Card>, StoreError> {
    let corrupt = |detail| StoreError::Corrupt { detail };
    let gone = withdrawn(c)?;
    // `0` follows `/`: exactly the skills `<pack>/...`.
    let mut st = c.prepare(
        "SELECT skill, memory_json, last_attempt FROM review WHERE skill > ?1 AND skill < ?2",
    )?;
    let mut out = Vec::new();
    for pack in packs {
        let rows = st
            .query_map(params![format!("{pack}/"), format!("{pack}0")], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (skill, memory, attempt) in rows {
            let task = skill
                .split_once('/')
                .and_then(|(_, t)| TaskId::new(t).ok())
                .ok_or(corrupt("a review skill is not pack/task"))?;
            if PackId::new(pack.as_str()).is_ok_and(|p| gone.holds(&p, &task)) {
                continue;
            }
            out.push(Card {
                pack: pack.clone(),
                task,
                state: serde_json::from_str(&memory)
                    .map_err(|_| corrupt("a review state does not parse"))?,
                attempt: attempt.unwrap_or_default(),
            });
        }
    }
    out.sort_by(|a, b| {
        (b.state.last_utc, &a.pack, &a.task).cmp(&(a.state.last_utc, &b.pack, &b.task))
    });
    Ok(out)
}

fn holds(state: &ReviewState) -> bool {
    !is_missed(state) && interval_ms(state.last_utc, state.due_utc) >= HOLDS_DAYS * DAY_MS
}

fn interval_ms(last: UtcMillis, due: UtcMillis) -> i64 {
    due.0.saturating_sub(last.0)
}

/// Stored packs, each read once.
#[derive(Default)]
struct Packs(BTreeMap<(String, u32), Option<Arc<Pack>>>);

impl Packs {
    /// The revision, or none for a pack that is gone.
    fn get(&mut self, c: &Connection, id: &str, rev: u32) -> Result<Option<&Pack>, StoreError> {
        let key = (id.to_owned(), rev);
        if !self.0.contains_key(&key) {
            let pack = match load_pack(c, id, rev) {
                Ok(p) => Some(p),
                Err(StoreError::NotFound { .. }) => None,
                Err(e) => return Err(e),
            };
            self.0.insert(key.clone(), pack);
        }
        Ok(self.0.get(&key).and_then(Option::as_deref))
    }
}

/// The attempt behind a card, when it is an attempt at this card's task.
struct Behind {
    rev: u32,
    answer: Option<Answer>,
    correct: bool,
}

fn behind(c: &Connection, card: &Card) -> Result<Option<Behind>, StoreError> {
    let row = c
        .query_row(
            "SELECT rev, state_json, correct FROM attempt WHERE id=?1 AND pack_id=?2 AND task=?3",
            params![card.attempt, card.pack, card.task.as_str()],
            |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, bool>(2)?,
                ))
            },
        )
        .optional()?;
    Ok(row.map(|(rev, answer, correct)| Behind {
        rev,
        // `null` is an opened solution; an unreadable answer is left out the same way.
        answer: serde_json::from_str(&answer).ok(),
        correct,
    }))
}

/// The task as the attempt showed it: the version of a review answer or of its session.
/// None when the version cannot be told.
fn shown(
    c: &Connection,
    card: &Card,
    pack: &Pack,
    rev: u32,
) -> Result<Option<TaskView>, StoreError> {
    let variant: Option<u8> = c
        .query_row(
            "SELECT variant FROM review_answer WHERE attempt_id=?1 AND pack_id=?2 AND task=?3",
            params![card.attempt, card.pack, card.task.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(v) = variant {
        return Ok(pack.version(&card.task, v).map(|t| t.view(0)));
    }
    let session: Option<String> = c
        .query_row(
            "SELECT session_id FROM submission WHERE attempt_id=?1",
            [&card.attempt],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = session {
        let l = load_session(c, &id)?;
        let same = l.session.pack().id.as_str() == card.pack
            && l.session.pack().rev.0 == rev
            && l.session.task_id() == &card.task;
        return Ok(same.then(|| l.session.task_view()));
    }
    // An attempt that arrived alone: readable only when the task has one version.
    let only = pack.version(&card.task, 1).is_none();
    Ok(pack.resolve(&card.task).filter(|_| only).map(|t| t.view(0)))
}

fn texts(options: &[ChoiceOption], keys: &[String], between: &str) -> String {
    let found: Option<Vec<&str>> = keys
        .iter()
        .map(|k| {
            options
                .iter()
                .find(|o| &o.key == k)
                .map(|o| o.text.as_str())
        })
        .collect();
    found.map(|t| t.join(between)).unwrap_or_default()
}

/// An answer as words; options by their text, empty when they cannot be found.
fn readable(answer: &Answer, input: Option<&InputSpec>) -> String {
    match answer {
        Answer::Key { key } => match input {
            Some(InputSpec::Choice { options }) => texts(options, std::slice::from_ref(key), ""),
            _ => String::new(),
        },
        Answer::MultiSelect { keys } => match input {
            Some(InputSpec::MultiSelect { options }) => texts(options, keys, "; "),
            _ => String::new(),
        },
        Answer::Sequence { keys } => match input {
            Some(InputSpec::Sequence { items }) => texts(items, keys, " > "),
            _ => String::new(),
        },
        Answer::Unknown => String::new(),
        Answer::Numeric { value } => value.to_string(),
        Answer::Integer { value } => value.to_string(),
        Answer::Boolean { value } => value.to_string(),
        Answer::Expression { text } | Answer::Text { text } | Answer::Typed { text, .. } => {
            text.clone()
        }
        Answer::Composite { parts } => parts
            .iter()
            .map(|(name, part)| format!("{name}: {}", readable(part, None)))
            .collect::<Vec<_>>()
            .join("; "),
        // A position of a model and an option's place say nothing on their own.
        Answer::Scene(_) | Answer::Choice { .. } => match serde_json::to_value(answer) {
            Ok(v) => v["values"].as_array().map_or(String::new(), |values| {
                let values: Vec<String> = values.iter().map(Value::to_string).collect();
                values.join(", ")
            }),
            Err(_) => String::new(),
        },
    }
}

/// What stands behind a missed card: the question, the wrong answer and why it is wrong. A
/// correct attempt (solved with help) is never repeated: it is the answer.
fn miss(
    c: &Connection,
    card: &Card,
    pack: &Pack,
    b: &Behind,
    name: String,
) -> Result<MissedSkill, StoreError> {
    let view = match shown(c, card, pack, b.rev) {
        Ok(view) => view,
        Err(StoreError::Corrupt { .. }) => None,
        Err(e) => return Err(e),
    };
    let question = view.as_ref().map_or_else(String::new, |v| v.prompt.clone());
    let Some(answer) = b.answer.as_ref().filter(|_| !b.correct) else {
        return Ok(MissedSkill {
            name,
            question,
            answer: String::new(),
            why: String::new(),
        });
    };
    // Only the version with the very question shown: another one has other wrong answers.
    let why = view
        .as_ref()
        .and_then(|v| {
            (0..=u8::MAX)
                .map_while(|n| pack.version(&card.task, n))
                .find(|t| t.prompt == v.prompt)
        })
        .and_then(|t| t.diagnose(answer))
        .map_or_else(String::new, |m| m.repair.clone());
    Ok(MissedSkill {
        name,
        question,
        answer: readable(answer, view.as_ref().map(|v| &v.input)),
        why,
    })
}

fn memory(c: &Connection, thread_id: &str, limit: usize) -> Result<ThreadMemory, StoreError> {
    let mut packs = lesson_packs(c, thread_id)?;
    {
        let mut st = c.prepare("SELECT pack_id FROM practice_pack WHERE thread_id=?1")?;
        for id in st.query_map([thread_id], |r| r.get(0))? {
            packs.insert(id?);
        }
    }
    let mut out = ThreadMemory::default();
    let mut loaded = Packs::default();
    // The topic's own skills first; those beside it only fill what is left of the limit.
    let beside: BTreeSet<String> = packs_beside(c, thread_id)?
        .into_iter()
        .filter(|p| !packs.contains(p))
        .collect();
    let mut both = cards(c, &packs)?;
    both.extend(cards(c, &beside)?);
    for card in both {
        let missed = is_missed(&card.state);
        let wanted = if missed {
            out.missed.len() < limit
        } else {
            holds(&card.state) && out.holds.len() < limit
        };
        if !wanted {
            continue;
        }
        let behind = behind(c, &card)?;
        let rev = match &behind {
            Some(b) => Some(b.rev),
            None => c.query_row("SELECT max(rev) FROM pack WHERE id=?1", [&card.pack], |r| {
                r.get(0)
            })?,
        };
        let Some(rev) = rev else {
            continue;
        };
        let Some(pack) = loaded.get(c, &card.pack, rev)? else {
            continue;
        };
        let Some(name) = name_of(pack, &card.task) else {
            continue;
        };
        if !missed {
            out.holds.push(name);
            continue;
        }
        out.missed.push(match &behind {
            Some(b) => miss(c, &card, pack, b, name)?,
            None => MissedSkill {
                name,
                question: String::new(),
                answer: String::new(),
                why: String::new(),
            },
        });
    }
    Ok(out)
}

impl Store {
    /// The last misses and what holds among the skills of this thread's packs (its lessons
    /// and its practice), then among the other topics of its subject, at most `limit` of
    /// each. A topic without a subject has only its own.
    pub fn thread_memory(
        &mut self,
        thread_id: &str,
        limit: usize,
    ) -> Result<ThreadMemory, StoreError> {
        model::id("thread_id", thread_id)?;
        self.read(|c| memory(c, thread_id, limit))
    }
}
