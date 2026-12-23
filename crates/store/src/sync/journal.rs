//! Records what changed (docs/sync.md, Journal). Triggers mark rows; before a write commits,
//! [`record`] compares each marked row with what is already known of it, gives every
//! difference a clock and puts it in the outbox. [`Store::sync_adopt`] does the same for
//! every row, with the rows' own times.
//!
//! Registers (`sync_field`): `thread`: `created`, `title`, `archived`, `pinned`, `chat_mode`,
//! `pack`, `deleted` and `act:<tombstone>` (the latest activity by a device that knew that
//! tombstone, `act:` for none); `note`: `link`; `setting`: `value`; `pack`: `body` (the
//! digest, only known here) and `record`.

use atlas_core::digest::sha256_hex;
use atlas_core::model::UtcMillis;
use atlas_core::pedagogy::episode::Phase;
use atlas_core::review::{Grade, ReviewState};
use atlas_core::schedule::{Fsrs, ReviewKind};
use atlas_core::session::{Evidence, Session};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use super::aside::{Life, life};
use super::events::event_of;
use super::settle;
use super::*;
use crate::export::RESERVED_PACK_PREFIX;
use crate::learning::load_session;
use crate::model::MessageStatus;
use crate::study;
use crate::{Tx, threads};

/// Where the clocks of a record come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// A change made now.
    Live,
    /// A row that was here before the journal: its own time. With `active`, its topic counts
    /// as active now (a restored backup).
    Adopt { active: bool },
}

fn outbox(
    c: &Connection,
    kind: &str,
    id: &str,
    field: &str,
    now: UtcMillis,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO sync_outbox(kind,id,field,marked_utc) VALUES(?1,?2,?3,?4)
         ON CONFLICT(kind,id,field) DO UPDATE SET marked_utc=excluded.marked_utc",
        params![kind, id, field, now.0],
    )?;
    Ok(())
}

/// A clock for a row: now, or the row's own time (never after a later live change).
fn clock(
    c: &Connection,
    origin: Origin,
    at: i64,
    n: u32,
    now: UtcMillis,
) -> Result<Hlc, StoreError> {
    match origin {
        Origin::Live => tick(c, now),
        Origin::Adopt { .. } => {
            let h = Hlc::new(at, n, &device(c)?);
            observe(c, &h)?;
            Ok(h)
        }
    }
}

/// Sets a register when its value differs from the known one.
fn set_if_new(
    c: &Connection,
    (kind, id, field): (&str, &str, &str),
    value: Value,
    origin: Origin,
    at: i64,
    now: UtcMillis,
) -> Result<bool, StoreError> {
    match field_get(c, kind, id, field)? {
        Some((_, v)) if v == value => return Ok(false),
        // On adoption the bucket's value wins; the row is settled from the register later.
        Some(_) if origin != Origin::Live => return Ok(false),
        _ => {}
    }
    let hlc = clock(c, origin, at, 0, now)?;
    field_set(c, kind, id, field, &hlc, &value)?;
    outbox(c, kind, id, field, now)?;
    Ok(true)
}

/// Notes activity in a topic. It names the tombstone below which this device shows nothing
/// (none: it shows the whole topic), so that work done without knowing of a deletion can be
/// told from a fresh start after it.
fn activity(
    c: &Connection,
    thread: &str,
    updated: i64,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let shown = life(c, thread)?;
    let local = is_local(c, "thread", thread)?;
    let whole = shown == Life::Alive(String::new());
    // Rows from before the connection or from a backup stay, whatever the bucket deleted.
    let hlc = match origin {
        Origin::Adopt { active: false } if whole => clock(c, origin, updated, 0, now)?,
        _ => tick(c, now)?,
    };
    let field = match shown {
        Life::Dead(floor) | Life::Alive(floor) if !local => format!("act:{floor}"),
        _ => "act:".to_owned(),
    };
    set_activity(c, thread, &field, hlc, updated, now)
}

fn set_activity(
    c: &Connection,
    thread: &str,
    field: &str,
    hlc: Hlc,
    updated: i64,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let mut updated = updated;
    if let Some((h, v)) = field_get(c, "thread", thread, field)? {
        if h >= hlc {
            return Ok(());
        }
        updated = updated.max(v.as_i64().unwrap_or(0));
    }
    field_set(c, "thread", thread, field, &hlc, &json!(updated))?;
    outbox(c, "thread", thread, field, now)
}

/// Forgets the copy kept aside: the row itself is here again.
fn untrash(c: &Connection, kind: &str, id: &str) -> Result<(), StoreError> {
    c.execute("DELETE FROM sync_trash WHERE kind=?1 AND id=?2", [kind, id])?;
    Ok(())
}

/// Turns the marks of this transaction into clocks and outbox rows.
pub(crate) fn record(w: &Tx<'_>, now: UtcMillis) -> Result<(), StoreError> {
    // Topics first: what follows may belong to one.
    let marks: Vec<(String, String)> = {
        let mut st = w.prepare(
            "SELECT kind, id FROM sync_mark ORDER BY CASE kind WHEN 'pack' THEN 0 WHEN 'thread' THEN 1 ELSE 2 END, kind,
               (SELECT ordinal FROM message WHERE id=sync_mark.id), id",
        )?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    if marks.is_empty() {
        return Ok(());
    }
    if journal_on(w)? {
        for (kind, id) in &marks {
            record_row(w, kind, id, Origin::Live, now)?;
        }
    }
    clear_marks(w)
}

pub(crate) fn clear_marks(c: &Connection) -> Result<(), StoreError> {
    c.execute("DELETE FROM sync_mark", [])?;
    Ok(())
}

fn record_row(
    c: &Connection,
    kind: &str,
    id: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    match kind {
        "thread" => record_thread(c, id, origin, now),
        "message" => record_message(c, id, origin, now),
        "note" => record_note(c, id, origin, now),
        "setting" => record_setting(c, id, origin, now),
        "session" => record_session(c, id, origin, now),
        "review_answer" => record_review_answer(c, id, now),
        "pack" => record_pack(c, id, origin, now),
        _ => Err(corrupt("an unknown sync mark")),
    }
}

fn record_thread(
    c: &Connection,
    id: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let Some(t) = threads::thread_get(c, id)? else {
        if field_get(c, "thread", id, "created")?.is_some() {
            let hlc = tick(c, now)?;
            field_set(c, "thread", id, "deleted", &hlc, &Value::Bool(true))?;
            outbox(c, "thread", id, "deleted", now)?;
        }
        return Ok(());
    };
    // Fixed at creation; a built-in topic created on two devices keeps the earlier clock.
    let created = json!({"subject": t.subject, "kind": t.kind, "topic": t.topic, "created_utc": t.created_utc});
    if field_get(c, "thread", id, "created")?.is_none() {
        set_if_new(
            c,
            ("thread", id, "created"),
            created,
            origin,
            t.created_utc,
            now,
        )?;
    }
    let shown = life(c, id)?;
    if origin == Origin::Live {
        // A topic opened again after its deletion keeps what was fixed at its creation.
        settle::settle_created(c, &t)?;
    }
    let at = t.updated_utc;
    let set = |field: &str, v: Value| set_if_new(c, ("thread", id, field), v, origin, at, now);
    let renamed = set("title", json!(t.title))?;
    set("archived", json!(t.archived))?;
    set("pinned", json!(t.pinned))?;
    set("chat_mode", json!(t.chat_mode))?;
    // A view without a pack says nothing: the page may not know of the link yet.
    if let Some(s) = threads::state_get(c, id)?
        && s.view["pack"].is_object()
    {
        set("pack", s.view["pack"].clone())?;
    }
    let known: Option<i64> = c.query_row(
        "SELECT max(CAST(value_json AS INTEGER)) FROM sync_field WHERE kind='thread' AND id=?1 AND field LIKE 'act:%'",
        [id],
        |r| r.get(0),
    )?;
    let active = match origin {
        Origin::Live => {
            renamed || known.is_none_or(|k| t.updated_utc > k) || matches!(shown, Life::Dead(_))
        }
        Origin::Adopt { .. } => is_local(c, "thread", id)?,
    };
    if active {
        activity(c, id, t.updated_utc, origin, now)?;
    }
    Ok(())
}

fn record_message(
    c: &Connection,
    id: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let Some(m) = threads::message_get(c, id)? else {
        return Ok(());
    };
    let known: bool = c.query_row("SELECT count(*) FROM sync_message WHERE id=?1", [id], |r| {
        r.get::<_, i64>(0)
    })? > 0;
    if known && origin != Origin::Live {
        return Ok(());
    }
    // An adopted conversation keeps its order: the time never goes back along it.
    let at = match origin {
        Origin::Live => 0,
        Origin::Adopt { .. } => c.query_row(
            "SELECT max(created_utc) FROM message WHERE thread_id=?1 AND ordinal<=?2",
            params![m.thread_id, m.ordinal],
            |r| r.get(0),
        )?,
    };
    let hlc = clock(c, origin, at, m.ordinal, now)?;
    c.execute(
        "INSERT INTO sync_message(id,order_hlc,hlc) VALUES(?1,?2,?2) ON CONFLICT(id) DO UPDATE SET hlc=excluded.hlc",
        [id, hlc.as_str()],
    )?;
    untrash(c, "message", id)?;
    outbox(c, "message", id, "", now)?;
    if origin == Origin::Live {
        activity(c, &m.thread_id, now.0, origin, now)?;
    }
    Ok(())
}

/// Writes a version of a note over `replaced`; every other version stays beside it.
fn note_version(
    c: &Connection,
    id: &str,
    replaced: &[NoteVersion],
    v: &NoteVersion,
) -> Result<(), StoreError> {
    for r in replaced {
        c.execute(
            "DELETE FROM sync_note_version WHERE note_id=?1 AND hlc=?2",
            [id, r.hlc.as_str()],
        )?;
    }
    c.execute(
        "INSERT INTO sync_note_version(note_id,hlc,body,updated_utc) VALUES(?1,?2,?3,?4)",
        params![id, v.hlc.as_str(), v.body, v.updated_utc],
    )?;
    c.execute(
        "INSERT INTO sync_note_seen(note_id,device,hlc) VALUES(?1,?2,?3)
         ON CONFLICT(note_id,device) DO UPDATE SET hlc=max(hlc,excluded.hlc)",
        [id, v.hlc.device(), v.hlc.as_str()],
    )?;
    Ok(())
}

/// The learner saved `body` over the text `base`. Only the versions `base` shows are
/// replaced; returns the text the note has now. `base` `None` means the current text.
pub(crate) fn note_edit(
    c: &Connection,
    id: &str,
    body: Option<&str>,
    base: Option<&str>,
    now: UtcMillis,
) -> Result<Option<String>, StoreError> {
    let heads = note_heads(c, id)?;
    let (shown, versions) = note_shown(&heads);
    if shown.as_deref() == body {
        return Ok(shown);
    }
    let replaced: Vec<NoteVersion> = match base {
        Some(b) if shown.as_deref().unwrap_or("") != b => heads
            .iter()
            .filter(|h| h.body.as_deref().unwrap_or("") == b)
            .cloned()
            .collect(),
        // A version too long to be shown beside the others was not seen: it stays.
        _ => heads
            .iter()
            .filter(|h| h.body.is_none() || versions.contains(&h.hlc))
            .cloned()
            .collect(),
    };
    // An autosave of a text that is already one of the versions adds nothing.
    if replaced.is_empty() && note_heads(c, id)?.iter().any(|h| h.body.as_deref() == body) {
        return Ok(shown);
    }
    let v = NoteVersion {
        hlc: tick(c, now)?,
        body: body.map(str::to_owned),
        updated_utc: now.0,
    };
    note_version(c, id, &replaced, &v)?;
    outbox(c, "note", id, "", now)?;
    Ok(note_text(&note_heads(c, id)?))
}

fn record_note(c: &Connection, id: &str, origin: Origin, now: UtcMillis) -> Result<(), StoreError> {
    let row: Option<(Option<String>, Option<String>, String, i64)> = c
        .query_row(
            "SELECT topic, thread_id, body, updated_utc FROM note WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((topic, thread, body, updated)) = row else {
        if !note_heads(c, id)?.is_empty() {
            note_edit(c, id, None, None, now)?;
            // A version that was not shown is what the note holds now.
            settle::settle_note(c, id)?;
        }
        return Ok(());
    };
    match origin {
        Origin::Live => {
            note_edit(c, id, Some(&body), None, now)?;
        }
        Origin::Adopt { .. } => {
            let heads = note_heads(c, id)?;
            if note_text(&heads).as_deref() != Some(&body)
                && !heads.iter().any(|h| h.body.as_deref() == Some(&body))
            {
                // Beside what the bucket brought, never over it.
                let mut hlc = clock(c, origin, updated, 0, now)?;
                if note_seen(c, id)?
                    .get(hlc.device())
                    .is_some_and(|s| *s >= hlc)
                {
                    hlc = tick(c, now)?;
                }
                note_version(
                    c,
                    id,
                    &[],
                    &NoteVersion {
                        hlc,
                        body: Some(body),
                        updated_utc: updated,
                    },
                )?;
                outbox(c, "note", id, "", now)?;
            }
        }
    }
    // The deletion of a topic only cuts the link here; the topic may come back.
    if thread.is_some() || field_get(c, "note", id, "link")?.is_none() {
        set_if_new(
            c,
            ("note", id, "link"),
            json!({"topic": topic, "thread_id": thread}),
            origin,
            updated,
            now,
        )?;
    }
    Ok(())
}

fn record_setting(
    c: &Connection,
    name: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let value = if name == "skills_off" {
        threads::preferences_set(c)?.skills_off.map(|v| json!(v))
    } else {
        c.query_row(
            "SELECT value_json FROM setting WHERE name=?1",
            [name],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .map(|v| threads::json(&v))
        .transpose()?
    };
    if let Some(v) = value {
        // Settings carry no time: an adopted one is older than any change.
        set_if_new(c, ("setting", name, "value"), v, origin, 1, now)?;
    }
    Ok(())
}

/// The digest of a pack a synced record needs travels once; built-in packs never do.
fn record_pack(
    c: &Connection,
    key: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let Some((id, rev)) = split_pack(key) else {
        return Err(corrupt("a pack mark is damaged"));
    };
    if id.starts_with(RESERVED_PACK_PREFIX) {
        return Ok(());
    }
    let digest: Option<String> = c
        .query_row(
            "SELECT digest FROM pack WHERE id=?1 AND rev=?2",
            params![id, rev],
            |r| r.get(0),
        )
        .optional()?;
    let Some(digest) = digest else { return Ok(()) };
    set_if_new(c, ("pack", key, "body"), json!(digest), origin, 0, now)?;
    let record: Option<(String, i64)> = c
        .query_row(
            "SELECT record_json, updated_utc FROM generated_pack WHERE pack_id=?1 AND rev=?2",
            params![id, rev],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((record, at)) = record {
        set_if_new(
            c,
            ("pack", key, "record"),
            threads::json(&record)?,
            origin,
            at,
            now,
        )?;
    }
    Ok(())
}

pub(crate) fn split_pack(key: &str) -> Option<(&str, u32)> {
    let (id, rev) = key.rsplit_once('@')?;
    Some((id, rev.parse().ok()?))
}

/// What names a finished session on every device: its attempts, or without any its content.
pub(crate) fn session_key(s: &Session) -> Result<String, StoreError> {
    let mut text = String::from("crastum session\n");
    for a in s.attempts() {
        text.push_str(a.id.as_str());
        text.push('\n');
    }
    if s.attempts().is_empty() {
        text.push_str(&serde_json::to_string(s).map_err(|_| StoreError::WriteFailed)?);
    }
    Ok(sha256_hex(text.as_bytes()))
}

fn record_session(
    c: &Connection,
    id: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let exists: i64 = c.query_row("SELECT count(*) FROM session WHERE id=?1", [id], |r| {
        r.get(0)
    })?;
    if exists == 0 {
        return Ok(());
    }
    let l = load_session(c, id)?;
    if l.session.phase() != Phase::Done {
        return Ok(());
    }
    let known: i64 = c.query_row(
        "SELECT count(*) FROM sync_session WHERE session_id=?1",
        [id],
        |r| r.get(0),
    )?;
    let key = session_key(&l.session)?;
    let held: i64 = c.query_row(
        "SELECT count(*) FROM sync_session WHERE key=?1",
        [&key],
        |r| r.get(0),
    )?;
    if known + held > 0 {
        return Ok(());
    }
    untrash(c, "session", &key)?;
    record_pack(
        c,
        &format!("{}@{}", l.pack.id().as_str(), l.pack.rev().0),
        origin,
        now,
    )?;
    let ended = l
        .session
        .attempts()
        .last()
        .map_or(l.started_utc, |a| a.submitted_utc.0);
    let hlc = clock(c, origin, ended, 0, now)?;
    c.execute(
        "INSERT INTO sync_session(key,session_id,hlc) VALUES(?1,?2,?3)",
        [&key, id, hlc.as_str()],
    )?;
    outbox(c, "session", &key, "", now)?;
    if let Some(line) = session_line(&l.session) {
        log_line(c, &line, now)?;
    }
    // Its receipts in the conversation were held back until now.
    let messages: Vec<String> = {
        let mut st = c.prepare(
            "SELECT m.id FROM message m JOIN submission s ON s.attempt_id=m.attempt_id WHERE s.session_id=?1 ORDER BY m.ordinal",
        )?;
        st.query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for m in messages {
        outbox(c, "message", &m, "", now)?;
    }
    // Begun before a deletion the topic outlived: its old receipts belong to what is gone.
    if let Life::Alive(floor) = life(c, &l.thread_id)?
        && !floor.is_empty()
    {
        settle::settle_messages(c, &l.thread_id, &floor)?;
    }
    Ok(())
}

/// The review log line of a finished session, by the rule of `history::session_review`.
pub(crate) fn session_line(s: &Session) -> Option<ReviewLine> {
    let a = s.attempts().last()?;
    let ends = if s.is_prediction() {
        s.prediction_tested()
    } else {
        a.correct || !s.view().policy.retries
    };
    let grade = Grade::from_session(s).filter(|_| ends)?;
    Some(ReviewLine {
        skill: format!("{}/{}", s.pack().id.as_str(), s.task_id().as_str()),
        grade,
        eliminated: s.evidence() == Evidence::Eliminated,
        kept: KeptAttempt {
            id: a.id.as_str().to_owned(),
            pack: (s.pack().id.as_str().to_owned(), s.pack().rev.0),
            task: s.task_id().as_str().to_owned(),
            mode: serde_json::to_value(a.mode).ok()?.as_str()?.to_owned(),
            answer: serde_json::to_value(&a.answer).ok()?,
            correct: a.correct,
            hints: a.hints,
            submitted_utc: a.submitted_utc.0,
        },
    })
}

/// Adds a line to the review log unless it is there.
fn log_line(c: &Connection, l: &ReviewLine, now: UtcMillis) -> Result<(), StoreError> {
    if insert_line(c, l)? {
        outbox(c, "review_log", &l.kept.id, "", now)?;
        settle::settle_review(c, &l.skill)?;
    }
    Ok(())
}

pub(crate) fn insert_line(c: &Connection, l: &ReviewLine) -> Result<bool, StoreError> {
    let text = |v: Value| v.as_str().map(str::to_owned).ok_or(StoreError::WriteFailed);
    Ok(c.execute(
        "INSERT INTO review_log(attempt_id,skill,at_utc,grade,eliminated,kept_json) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(attempt_id) DO NOTHING",
        params![
            l.kept.id,
            l.skill,
            l.kept.submitted_utc,
            text(serde_json::to_value(l.grade).map_err(|_| StoreError::WriteFailed)?)?,
            i64::from(l.eliminated),
            serde_json::to_string(&l.kept).map_err(|_| StoreError::WriteFailed)?
        ],
    )? > 0)
}

fn record_review_answer(c: &Connection, event: &str, now: UtcMillis) -> Result<(), StoreError> {
    let Some(r) = review_answer(c, event)? else {
        return Ok(());
    };
    record_pack(c, &format!("{}@{}", r.pack.0, r.pack.1), Origin::Live, now)?;
    let id = study::review_attempt_id(event);
    let known: i64 = c.query_row(
        "SELECT count(*) FROM review_log WHERE attempt_id=?1",
        [&id],
        |x| x.get(0),
    )?;
    if known > 0 {
        return Ok(());
    }
    outbox(c, "review_answer", event, "", now)?;
    log_line(c, &answer_line(&r)?, now)
}

pub(crate) fn review_answer(
    c: &Connection,
    event: &str,
) -> Result<Option<ReviewAnswerRecord>, StoreError> {
    Ok(study::review_answers_where(c, Some(event))?.pop())
}

/// The log line of a review answer. The stored grade is after the delayed-transfer rule;
/// the scheduler applies that rule again, so the line keeps the grade before it.
pub(crate) fn answer_line(r: &ReviewAnswerRecord) -> Result<ReviewLine, StoreError> {
    let correct = r.grade != Grade::NotYet;
    Ok(ReviewLine {
        skill: format!("{}/{}", r.pack.0, r.task),
        grade: if correct && r.kind == ReviewKind::DelayedTransfer {
            Grade::DelayedTransfer
        } else {
            r.grade
        },
        eliminated: false,
        kept: KeptAttempt {
            id: study::review_attempt_id(&r.client_event),
            pack: r.pack.clone(),
            task: r.task.clone(),
            mode: "review".to_owned(),
            answer: serde_json::to_value(&r.answer).map_err(|_| StoreError::WriteFailed)?,
            correct,
            hints: 0,
            submitted_utc: r.submitted_utc,
        },
    })
}

/// Review memory as the baseline and the log give it: the state and the attempt behind it.
pub(crate) fn replay(
    c: &Connection,
    skill: &str,
) -> Result<Option<(ReviewState, KeptAttempt)>, StoreError> {
    let kept = |s: &str| {
        serde_json::from_str::<KeptAttempt>(s).map_err(|_| corrupt("a review log line is damaged"))
    };
    let base: Option<(i64, String, String, String)> = c
        .query_row(
            "SELECT at_utc, attempt_id, memory_json, kept_json FROM review_baseline WHERE skill=?1",
            [skill],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let mut from = (i64::MIN, String::new());
    let mut state = None;
    if let Some((at, id, memory, k)) = base {
        let memory: ReviewState =
            serde_json::from_str(&memory).map_err(|_| corrupt("a review baseline is damaged"))?;
        state = Some((memory, kept(&k)?));
        from = (at, id);
    }
    let mut st = c.prepare(
        "SELECT at_utc, attempt_id, grade, eliminated, kept_json FROM review_log WHERE skill=?1 ORDER BY at_utc, attempt_id",
    )?;
    let lines = st
        .query_map([skill], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (at, id, grade, eliminated, k) in lines {
        if (at, id) <= from {
            continue;
        }
        let grade: Grade = serde_json::from_value(Value::String(grade))
            .map_err(|_| corrupt("a review log line is damaged"))?;
        state = step(state, grade, eliminated, kept(&k)?);
    }
    Ok(state)
}

type Memory = Option<(ReviewState, KeptAttempt)>;

/// The memory after one more line. A success after a wrong pick never creates a card.
fn step(state: Memory, grade: Grade, eliminated: bool, kept: KeptAttempt) -> Memory {
    if eliminated && state.is_none() {
        return None;
    }
    let previous = state.as_ref().map(|s| &s.0);
    let at = UtcMillis(kept.submitted_utc);
    let next = atlas_core::review::ReviewScheduler::review(&Fsrs::default(), previous, grade, at);
    Some((next, kept))
}

/// Marks the review cards that the finished sessions and answers of this database lead to.
/// Their lines are all the bucket needs: as a baseline such a card would cut off the history
/// other devices have of the skill. Asked before anything is received, as later the rows
/// here are not only this device's own.
pub(super) fn mark_explained(c: &Connection, now: UtcMillis) -> Result<(), StoreError> {
    let mut lines = Vec::new();
    for id in ids(c, "SELECT id FROM session", [])? {
        let l = load_session(c, &id)?;
        if l.session.phase() == Phase::Done {
            lines.extend(session_line(&l.session));
        }
    }
    let of_sessions = lines.clone();
    for r in study::review_answers_where(c, None)? {
        lines.push(answer_line(&r)?);
    }
    lines.sort_by(|a, b| {
        (a.kept.submitted_utc, &a.kept.id).cmp(&(b.kept.submitted_utc, &b.kept.id))
    });
    let mut memory: BTreeMap<String, Memory> = BTreeMap::new();
    for l in lines {
        let state = memory.entry(l.skill).or_default();
        *state = step(state.take(), l.grade, l.eliminated, l.kept);
    }
    let zero = Hlc::new(0, 0, "local");
    for (skill, state) in memory {
        let Some((state, _)) = state else { continue };
        let card: Option<String> = c
            .query_row(
                "SELECT memory_json FROM review WHERE skill=?1",
                [&skill],
                |r| r.get(0),
            )
            .optional()?;
        if card.is_some_and(|m| serde_json::from_str::<ReviewState>(&m).is_ok_and(|m| m == state)) {
            field_set(c, "skill", &skill, LOCAL, &zero, &Value::Bool(true))?;
        }
    }
    // Written at once: a session can go with its topic before the adoption.
    for l in of_sessions {
        if is_local(c, "skill", &l.skill)? && insert_line(c, &l)? {
            outbox(c, "review_log", &l.kept.id, "", now)?;
        }
    }
    Ok(())
}

/// Memory the log does not lead to (a deleted topic, an earlier scheduler) becomes a
/// baseline, so that joining other devices cannot lose it.
fn adopt_reviews(c: &Connection, now: UtcMillis) -> Result<(), StoreError> {
    let cards: Vec<(String, String, String)> = {
        let mut st =
            c.prepare("SELECT skill, memory_json, last_attempt FROM review ORDER BY skill")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (skill, memory, attempt) in cards {
        let memory: ReviewState =
            serde_json::from_str(&memory).map_err(|_| corrupt("a review state does not parse"))?;
        if is_local(c, "skill", &skill)? {
            continue;
        }
        // A baseline is taken only for what this device alone knows: lines and baselines
        // that came from the bucket are part of the comparison.
        if replay(c, &skill)?.is_some_and(|(m, _)| m == memory || m.last_utc.0 > memory.last_utc.0)
        {
            continue;
        }
        let kept = crate::export::attempt_kept(c, &attempt)?;
        let at = memory.last_utc.0;
        let wins: i64 = c.query_row(
            "SELECT count(*) FROM review_baseline WHERE skill=?1 AND (at_utc,attempt_id)>=(?2,?3)",
            params![skill, at, attempt],
            |r| r.get(0),
        )?;
        if wins > 0 {
            continue;
        }
        c.execute(
            "INSERT INTO review_baseline(skill,at_utc,attempt_id,memory_json,kept_json) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(skill) DO UPDATE SET at_utc=excluded.at_utc, attempt_id=excluded.attempt_id,
               memory_json=excluded.memory_json, kept_json=excluded.kept_json",
            params![
                skill,
                at,
                attempt,
                serde_json::to_string(&memory).map_err(|_| StoreError::WriteFailed)?,
                serde_json::to_string(&kept).map_err(|_| StoreError::WriteFailed)?
            ],
        )?;
        outbox(c, "review_baseline", &skill, "", now)?;
    }
    Ok(())
}

/// Puts every row the journal does not know into the outbox.
pub(crate) fn adopt(c: &Connection, active: bool, now: UtcMillis) -> Result<(), StoreError> {
    let active = active || meta(c, "adopt_active")?.as_deref() == Some("1");
    let origin = Origin::Adopt { active };
    for (kind, sql) in [
        (
            "pack",
            "SELECT pack_id||'@'||rev FROM generated_pack ORDER BY 1",
        ),
        ("thread", "SELECT id FROM thread ORDER BY created_utc, id"),
        ("session", "SELECT id FROM session ORDER BY started_utc, id"),
        (
            "message",
            "SELECT id FROM message ORDER BY thread_id, ordinal",
        ),
        ("note", "SELECT id FROM note ORDER BY id"),
        (
            "setting",
            "SELECT name FROM setting UNION SELECT 'skills_off' FROM skill_preference",
        ),
        (
            "review_answer",
            "SELECT client_event FROM review_answer ORDER BY submitted_utc, client_event",
        ),
    ] {
        let ids: Vec<String> = {
            let mut st = c.prepare(sql)?;
            st.query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        for id in ids {
            record_row(c, kind, &id, origin, now)?;
        }
    }
    adopt_reviews(c, now)?;
    c.execute("DELETE FROM sync_field WHERE field=?1", [LOCAL])?;
    set_meta(c, "adopting", "0")?;
    set_meta(c, "adopt_active", "0")?;
    settle::settle_all(c)?;
    clear_marks(c)
}

/// A backup replaced the data. Rows that are gone were not deleted by the learner, so
/// nothing of this transaction is recorded: the journal forgets everything and stops until
/// the learner continues ([`Store::sync_resume`]). The clock stays: it may not go back.
pub(crate) fn replaced(c: &Connection) -> Result<(), StoreError> {
    clear_marks(c)?;
    if !journal_on(c)? {
        return Ok(());
    }
    c.execute_batch(
        "DELETE FROM sync_field; DELETE FROM sync_message; DELETE FROM sync_note_version;
         DELETE FROM sync_note_seen; DELETE FROM sync_session; DELETE FROM review_log;
         DELETE FROM review_baseline; DELETE FROM sync_trash; DELETE FROM sync_pending;
         DELETE FROM sync_outbox; DELETE FROM sync_sealed; DELETE FROM sync_peer;
         DELETE FROM sync_meta WHERE key IN ('device','adopting','adopt_active','seq','last_ts','sent_key','sent_seq','snap_rev','snap_total','synced_utc');",
    )?;
    set_meta(c, "journal", "0")?;
    set_meta(c, "paused", "1")
}

/// A backup was merged. Its rows are new activity: a topic that was deleted here comes back
/// whole. The review cards it brought become baselines unless its own answers explain them.
pub(crate) fn merged(w: &Tx<'_>, now: UtcMillis) -> Result<(), StoreError> {
    if !journal_on(w)? {
        return Ok(());
    }
    mark_explained(w, now)?;
    adopt_reviews(w, now)?;
    if !adopting(w)? {
        w.execute(
            "DELETE FROM sync_field WHERE kind='skill' AND field=?1",
            [LOCAL],
        )?;
    }
    let threads: Vec<String> = {
        let mut st = w.prepare(
            "SELECT id FROM sync_mark WHERE kind='thread' AND id IN (SELECT id FROM thread)",
        )?;
        st.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for id in &threads {
        if life(w, id)? != Life::Alive(String::new()) {
            let updated = threads::require_thread(w, id)?.updated_utc;
            let hlc = tick(w, now)?;
            set_activity(w, id, "act:", hlc, updated, now)?;
        }
    }
    record(w, now)?;
    if !adopting(w)? {
        settle::settle_all(w)?;
    }
    clear_marks(w)
}

impl Store {
    /// Puts every row the journal does not know yet into the outbox, with the rows' own
    /// times. `active`: the topics count as used now (after a restore).
    pub fn sync_adopt(&mut self, active: bool, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| adopt(w, active, now))
    }

    /// Whether a replace restore stopped the sync until the learner decides.
    pub fn sync_paused(&mut self) -> Result<bool, StoreError> {
        self.read(|c| Ok(meta(c, "paused")?.as_deref() == Some("1")))
    }

    /// Continues after a replace restore as the new device `device`. The host then reads the
    /// bucket from the start and calls [`Store::sync_adopt`] with `active`.
    pub fn sync_resume(&mut self, device: &str, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            super::resume(w, device, now)
        })
    }

    /// Changes waiting to be sent, in the outbox or sealed.
    pub fn sync_waiting_out(&mut self) -> Result<u32, StoreError> {
        self.read(|c| {
            Ok(c.query_row(
                "SELECT (SELECT count(*) FROM sync_outbox)+(SELECT count(*) FROM sync_sealed)",
                [],
                |r| r.get(0),
            )?)
        })
    }

    /// The next batch to upload: one already sealed, else a new one from the outbox. `seal`
    /// gets the object name and the plaintext; the bytes are stored with the outbox change,
    /// so a retry sends the same ones. `None` when nothing is ready.
    pub fn sync_next_batch(
        &mut self,
        now: UtcMillis,
        seal: impl FnOnce(&str, &[u8]) -> Result<Vec<u8>, StoreError>,
    ) -> Result<Option<Sealed>, StoreError> {
        self.write(now, |w| {
            // Bookkeeping only: the learner's data and open previews stay as they are.
            w.quiet();
            let ready = w
                .query_row(
                    "SELECT seq, object_key, bytes FROM sync_sealed ORDER BY seq LIMIT 1",
                    [],
                    |r| {
                        Ok(Sealed {
                            seq: r.get::<_, i64>(0)?.unsigned_abs(),
                            key: r.get(1)?,
                            bytes: r.get(2)?,
                        })
                    },
                )
                .optional()?;
            if ready.is_some() {
                return Ok(ready);
            }
            let rows: Vec<(i64, String, String, String, i64)> = {
                let mut st = w.prepare(
                    "SELECT ord, kind, id, field, marked_utc FROM sync_outbox ORDER BY ord",
                )?;
                st.query_map([], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })?
                .collect::<rusqlite::Result<_>>()?
            };
            let (mut events, mut size) = (Vec::new(), 0);
            for (ord, kind, id, field, marked) in rows {
                let event = event_of(w, &kind, &id, &field)?;
                if let Some(Event::Message { message, .. }) = &event
                    && message.status == MessageStatus::Interrupted
                    && (0..REPLY_QUIET_MS).contains(&(now.0 - marked))
                {
                    continue;
                }
                if let Some(e) = event {
                    let len = serde_json::to_string(&e)
                        .map_err(|_| StoreError::WriteFailed)?
                        .len()
                        + 1;
                    if !events.is_empty() && size + len > MAX_BATCH_BYTES {
                        break;
                    }
                    size += len;
                    if kind == "note"
                        && let Some(hlc) = note_seen(w, &id)?.get(&device(w)?)
                    {
                        field_set(w, "note", &id, SEALED, hlc, &Value::Null)?;
                    }
                    events.push(e);
                }
                w.execute("DELETE FROM sync_outbox WHERE ord=?1", [ord])?;
            }
            if events.is_empty() {
                return Ok(None);
            }
            let device = device(w)?;
            let seq = meta_num(w, "seq")? + 1;
            let ts = now.0.max(meta_num(w, "last_ts")? + 1);
            let key = format!("ops/{device}/{ts:013}-{seq:010}.bin.enc");
            let batch = Batch {
                v: BATCH_VERSION,
                device,
                seq: seq.unsigned_abs(),
                events,
            };
            let plain = serde_json::to_vec(&batch).map_err(|_| StoreError::WriteFailed)?;
            let bytes = seal(&key, &plain)?;
            set_meta(w, "seq", &seq.to_string())?;
            set_meta(w, "last_ts", &ts.to_string())?;
            w.execute(
                "INSERT INTO sync_sealed(seq,object_key,bytes) VALUES(?1,?2,?3)",
                params![seq, key, bytes],
            )?;
            Ok(Some(Sealed {
                seq: batch.seq,
                key,
                bytes,
            }))
        })
    }

    /// The upload of a batch was confirmed.
    pub fn sync_batch_sent(&mut self, seq: u64, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            let key: Option<String> = w
                .query_row(
                    "SELECT object_key FROM sync_sealed WHERE seq=?1",
                    [seq as i64],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(k) = key {
                set_meta(w, "sent_key", &k)?;
                set_meta(w, "sent_seq", &seq.to_string())?;
                w.execute("DELETE FROM sync_sealed WHERE seq=?1", [seq as i64])?;
                w.execute(
                    "INSERT OR REPLACE INTO sync_field(kind,id,field,hlc,value_json)
                     SELECT kind, id, ?2, hlc, value_json FROM sync_field WHERE kind='note' AND field=?1",
                    [SEALED, SENT],
                )?;
                w.execute(
                    "DELETE FROM sync_field WHERE kind='note' AND field=?1",
                    [SEALED],
                )?;
            }
            Ok(())
        })
    }
}
