//! Makes the learner's tables equal to what the registers say.

use std::collections::BTreeSet;

use atlas_core::digest::sha256_hex;
use atlas_core::pedagogy::episode::Phase;
use atlas_core::review::ReviewState;
use atlas_core::session::Session;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use super::events::{self};
use super::journal::{self, session_key, split_pack};
use super::*;
use crate::export::insert_kept;
use crate::learning::{self, load_pack, load_session};
use crate::model::{
    Locale, MAX_MESSAGES_PER_THREAD, Note, PreferencePatch, ThreadMode, ThreadSummary,
};
use crate::{device, study, threads, tutor};

use super::aside::*;
use super::merge::{Touched, created_of, keep_unseen, merge};

/// The fixed part of a topic and its last activity as the registers have them, written
/// into its row.
pub(crate) fn settle_created(c: &Connection, t: &ThreadSummary) -> Result<(), StoreError> {
    let Some((_, v)) = field_get(c, "thread", &t.id, "created")? else {
        return Ok(());
    };
    let Some((subject, kind, topic)) = created_of(&v) else {
        return Err(corrupt("a topic register is damaged"));
    };
    let created = v["created_utc"].as_i64().unwrap_or(t.created_utc);
    let updated = t.updated_utc.max(last_active(c, &t.id)?.unwrap_or(0));
    if (&t.subject, t.kind, &t.topic, t.created_utc, t.updated_utc)
        != (&subject, kind, &topic, created, updated)
    {
        c.execute(
            "UPDATE thread SET subject=?2, kind=?3, topic=?4, created_utc=?5, updated_utc=?6 WHERE id=?1",
            params![t.id, subject, kind.as_str(), topic, created, updated],
        )?;
    }
    Ok(())
}

/// The latest activity in a topic on any device.
fn last_active(c: &Connection, id: &str) -> Result<Option<i64>, StoreError> {
    Ok(c.query_row(
        "SELECT max(CAST(value_json AS INTEGER)) FROM sync_field
         WHERE kind='thread' AND id=?1 AND substr(field,1,4)='act:'",
        [id],
        |r| r.get(0),
    )?)
}

pub(crate) fn settle_thread(c: &Connection, id: &str) -> Result<(), StoreError> {
    let local = is_local(c, "thread", id)?;
    let row = threads::thread_get(c, id)?;
    let floor = match life(c, id)? {
        Life::Dead(_) => {
            if row.is_some() && !local {
                events::trash(c, id)?;
                threads::delete_rows(c, id)?;
            }
            return Ok(());
        }
        Life::Alive(floor) => floor,
    };
    let Some((_, created)) = field_get(c, "thread", id, "created")? else {
        // Its first event is not here yet.
        return Ok(());
    };
    settle_row(c, id, row, &created)?;
    settle_sessions(c, id, &floor)?;
    settle_messages(c, id, &floor)?;
    // Notes of the topic find it again.
    for note in ids(
        c,
        "SELECT id FROM sync_field WHERE kind='note' AND field='link' AND json_extract(value_json,'$.thread_id')=?1",
        [id],
    )? {
        settle_note(c, &note)?;
    }
    Ok(())
}

fn settle_row(
    c: &Connection,
    id: &str,
    row: Option<ThreadSummary>,
    created: &Value,
) -> Result<(), StoreError> {
    let Some((subject, kind, topic)) = created_of(created) else {
        return Err(corrupt("a topic register is damaged"));
    };
    let created_utc = created["created_utc"].as_i64().unwrap_or(0);
    let value = |f: &str| -> Result<Option<Value>, StoreError> {
        Ok(field_get(c, "thread", id, f)?.map(|x| x.1))
    };
    let active = last_active(c, id)?;
    let base = row.clone().unwrap_or(ThreadSummary {
        id: id.to_owned(),
        // Until its title arrives.
        title: topic.clone().unwrap_or_else(|| subject.clone()),
        subject: String::new(),
        kind,
        topic: None,
        created_utc,
        updated_utc: created_utc,
        archived: false,
        pinned: false,
        chat_mode: ThreadMode::default(),
    });
    let chat_mode = match value("chat_mode")?.as_ref().and_then(Value::as_str) {
        Some(m) => ThreadMode::parse(m)?,
        None => base.chat_mode,
    };
    let flag = |f: &str, or: bool| -> Result<bool, StoreError> {
        Ok(value(f)?.and_then(|v| v.as_bool()).unwrap_or(or))
    };
    let next = ThreadSummary {
        id: id.to_owned(),
        subject,
        kind,
        topic,
        created_utc,
        updated_utc: base.updated_utc.max(active.unwrap_or(0)),
        title: value("title")?
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or(base.title),
        archived: flag("archived", base.archived)?,
        pinned: flag("pinned", base.pinned)?,
        chat_mode,
    };
    match &row {
        None => threads::insert_thread(c, &next)?,
        Some(r) if *r != next => {
            c.execute(
                "UPDATE thread SET subject=?2, title=?3, updated_utc=?4, archived=?5, kind=?6,
                   topic=?7, created_utc=?8, pinned=?9, chat_mode=?10 WHERE id=?1",
                params![
                    id,
                    next.subject,
                    next.title,
                    next.updated_utc,
                    i64::from(next.archived),
                    next.kind.as_str(),
                    next.topic,
                    next.created_utc,
                    i64::from(next.pinned),
                    next.chat_mode.as_str()
                ],
            )?;
        }
        Some(_) => {}
    }
    places::settle_columns(c, id)?;
    match value("pack")? {
        Some(pack) => settle_shown_pack(c, id, pack, next.updated_utc),
        None => Ok(()),
    }
}

/// The pack the lesson of a topic shows, in its working state.
fn settle_shown_pack(
    c: &Connection,
    id: &str,
    pack: Value,
    updated: i64,
) -> Result<(), StoreError> {
    match threads::state_get(c, id)? {
        None => {
            c.execute(
                "INSERT INTO thread_state(thread_id, session_id, note, draft, scene_json, view_json, seq, updated_utc)
                 VALUES(?1,NULL,'','','{}',?2,0,?3)",
                params![id, json!({"pack": pack}).to_string(), updated],
            )?;
        }
        Some(s) if s.view["pack"] != pack => {
            let mut view = if s.view.is_object() {
                s.view
            } else {
                json!({})
            };
            view["pack"] = pack;
            c.execute(
                "UPDATE thread_state SET view_json=?2 WHERE thread_id=?1",
                [id, &view.to_string()],
            )?;
        }
        Some(_) => {}
    }
    Ok(())
}

fn settle_sessions(c: &Connection, thread: &str, floor: &str) -> Result<(), StoreError> {
    let below = ids(
        c,
        "SELECT y.key FROM sync_session y JOIN session s ON s.id=y.session_id WHERE s.thread_id=?1 AND y.hlc<=?2",
        [thread, floor],
    )?;
    for key in &below {
        session_aside(c, thread, key)?;
    }
    if !below.is_empty() {
        // An attempt that a session set aside shared with another one is that one's now.
        for id in ids(c, "SELECT id FROM session WHERE thread_id=?1", [thread])? {
            write_attempts(c, &load_session(c, &id)?.session)?;
        }
    }
    for e in aside_of(c, thread, "session")? {
        if let Event::Session { hlc, .. } = &e
            && hlc.as_str() > floor
        {
            place_session(c, thread, &e)?;
        }
    }
    Ok(())
}

/// Moves a finished session with its attempts out of the learner's tables.
fn session_aside(c: &Connection, thread: &str, key: &str) -> Result<(), StoreError> {
    let Some(e) = events::session_event(c, key)? else {
        return Ok(());
    };
    let id: String = c.query_row(
        "SELECT session_id FROM sync_session WHERE key=?1",
        [key],
        |r| r.get(0),
    )?;
    let attempts = ids(
        c,
        "SELECT attempt_id FROM submission WHERE session_id=?1",
        [&id],
    )?;
    aside_put(c, thread, "session", key, &e)?;
    c.execute(
        "UPDATE thread_state SET session_id=NULL WHERE session_id=?1",
        [&id],
    )?;
    c.execute(
        "UPDATE assessment_run SET session_id=NULL WHERE session_id=?1",
        [&id],
    )?;
    c.execute("DELETE FROM submission WHERE session_id=?1", [&id])?;
    for a in &attempts {
        for m in ids(c, "SELECT id FROM message WHERE attempt_id=?1", [a])? {
            if !message_aside(c, &m)? {
                c.execute("UPDATE message SET attempt_id=NULL WHERE id=?1", [&m])?;
            }
        }
        c.execute("DELETE FROM answer_evidence WHERE attempt_id=?1", [a])?;
        c.execute("DELETE FROM diagnostic_evidence WHERE attempt_id=?1", [a])?;
        c.execute(
            "DELETE FROM attempt WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM review WHERE last_attempt=?1)",
            [a],
        )?;
    }
    c.execute("DELETE FROM sync_session WHERE key=?1", [key])?;
    c.execute("DELETE FROM session WHERE id=?1", [&id])?;
    Ok(())
}

/// Writes the attempts of a session that no other session holds.
fn write_attempts(c: &Connection, s: &Session) -> Result<(), StoreError> {
    for (i, a) in s.attempts().iter().enumerate() {
        let taken: i64 = c.query_row(
            "SELECT count(*) FROM submission WHERE attempt_id=?1 OR client_event=?2",
            [a.id.as_str(), a.client_event.as_str()],
            |r| r.get(0),
        )?;
        if taken == 0 {
            learning::record_attempt(c, s, i, false, |_| Ok(()))?;
        }
    }
    Ok(())
}

/// Brings a session back from aside, unless its pack is not here (or is another one).
fn place_session(c: &Connection, thread: &str, e: &Event) -> Result<(), StoreError> {
    let Event::Session {
        key,
        hlc,
        started_utc,
        snapshot,
        evidence,
        ..
    } = e
    else {
        return Ok(());
    };
    let parse = |v: &Value| -> Result<Session, StoreError> {
        serde_json::from_value(v.clone()).map_err(|_| corrupt("a kept sync event is damaged"))
    };
    let mut session = parse(snapshot)?;
    let pack = match load_pack(c, session.pack().id.as_str(), session.pack().rev.0) {
        Ok(p) => p,
        Err(StoreError::NotFound { .. }) => return Ok(()),
        Err(e) => return Err(e),
    };
    if session.verify_against(&pack).is_err() {
        return Ok(());
    }
    // The same session may be here already without a register (a copy of one backup).
    let mut here: BTreeSet<String> = ids(
        c,
        "SELECT id FROM session WHERE id=?1",
        [session.id().as_str()],
    )?
    .into_iter()
    .collect();
    let taken = !here.is_empty();
    if let Some(a) = session.attempts().first() {
        here.extend(ids(
            c,
            "SELECT session_id FROM submission WHERE attempt_id=?1",
            [a.id.as_str()],
        )?);
    }
    let mut name = None;
    for id in here {
        let known: i64 = c.query_row(
            "SELECT count(*) FROM sync_session WHERE session_id=?1",
            [&id],
            |r| r.get(0),
        )?;
        let l = load_session(c, &id)?;
        if known == 0 && l.session.phase() == Phase::Done && session_key(&l.session)? == *key {
            name = Some(id);
            break;
        }
    }
    let name = match name {
        Some(id) => id,
        None => {
            if taken {
                let mut v = snapshot.clone();
                v["id"] = json!(format!("sv-{}", &key[..40]));
                session = parse(&v)?;
            }
            learning::insert_session(c, thread, &session, *started_utc)?;
            write_attempts(c, &session)?;
            session.id().as_str().to_owned()
        }
    };
    for e in evidence {
        let Some(a) = e.attempt_id.as_deref() else {
            continue;
        };
        let here: i64 = c.query_row("SELECT count(*) FROM attempt WHERE id=?1", [a], |r| {
            r.get(0)
        })?;
        if here > 0 && study::evidence_of(c, a)?.is_none() {
            study::insert_evidence_record(c, e)?;
        }
    }
    c.execute(
        "INSERT INTO sync_session(key,session_id,hlc) VALUES(?1,?2,?3)",
        [key, &name, hlc.as_str()],
    )?;
    aside_drop(c, "session", key)
}

pub(crate) fn settle_messages(c: &Connection, thread: &str, floor: &str) -> Result<(), StoreError> {
    for m in ids(
        c,
        // The receipts of an open session stay with it: neither travels before its end.
        "SELECT m.id FROM message m JOIN sync_message y ON y.id=m.id WHERE m.thread_id=?1 AND y.order_hlc<=?2
           AND (m.attempt_id IS NULL OR EXISTS(SELECT 1 FROM submission s JOIN sync_session f
             ON f.session_id=s.session_id WHERE s.attempt_id=m.attempt_id))",
        [thread, floor],
    )? {
        message_aside(c, &m)?;
    }
    let mut next: i64 = c.query_row(
        "SELECT coalesce(max(ordinal),0) FROM message WHERE thread_id=?1",
        [thread],
        |r| r.get(0),
    )?;
    for e in aside_of(c, thread, "message")? {
        let Event::Message {
            order,
            hlc,
            mut message,
        } = e
        else {
            continue;
        };
        // A receipt waits for its session.
        let ready = match &message.attempt_id {
            None => true,
            Some(a) => {
                c.query_row(
                    "SELECT count(*) FROM submission WHERE attempt_id=?1",
                    [a],
                    |r| r.get::<_, i64>(0),
                )? > 0
            }
        };
        if order.as_str() <= floor || !ready {
            continue;
        }
        next += 1;
        message.ordinal = u32::try_from(next).unwrap_or(u32::MAX);
        threads::insert_message(c, &message)?;
        c.execute(
            "INSERT INTO sync_message(id,order_hlc,hlc) VALUES(?1,?2,?3)
             ON CONFLICT(id) DO UPDATE SET order_hlc=excluded.order_hlc, hlc=excluded.hlc",
            [&message.id, order.as_str(), hlc.as_str()],
        )?;
        aside_drop(c, "message", &message.id)?;
    }
    // One order on every device; rows not adopted yet stay last, as they were.
    let mut rows: Vec<(String, i64, bool)> = {
        let mut st = c.prepare(
            "SELECT m.id, m.ordinal, y.id IS NOT NULL FROM message m LEFT JOIN sync_message y ON y.id=m.id
             WHERE m.thread_id=?1 ORDER BY y.order_hlc IS NULL, y.order_hlc, CASE WHEN y.id IS NULL THEN m.ordinal END, m.id",
        )?;
        st.query_map([thread], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    // More than a topic may hold: the oldest wait aside.
    let over = rows.len().saturating_sub(MAX_MESSAGES_PER_THREAD as usize);
    let mut kept = Vec::with_capacity(rows.len());
    for (i, r) in rows.drain(..).enumerate() {
        if !(i < over && r.2 && message_aside(c, &r.0)?) {
            kept.push(r);
        }
    }
    if kept.iter().zip(1..).any(|(r, n)| r.1 != n) {
        // Numbers are unique in a topic: through negative ones, in two passes.
        for ((id, ..), n) in kept.iter().zip(1i64..) {
            c.execute("UPDATE message SET ordinal=?2 WHERE id=?1", params![id, -n])?;
        }
        c.execute(
            "UPDATE message SET ordinal=-ordinal WHERE thread_id=?1 AND ordinal<0",
            [thread],
        )?;
    }
    Ok(())
}

/// Writes the note its versions show; removes it when only deletions are left.
pub(crate) fn settle_note(c: &Connection, id: &str) -> Result<(), StoreError> {
    let heads = note_heads(c, id)?;
    if heads.is_empty() || is_local(c, "note", id)? {
        return Ok(());
    }
    let Some(body) = note_text(&heads) else {
        c.execute("DELETE FROM note WHERE id=?1", [id])?;
        return Ok(());
    };
    let link = field_get(c, "note", id, "link")?.map_or(Value::Null, |x| x.1);
    let of = |k: &str| link[k].as_str().map(str::to_owned);
    let thread_id = match of("thread_id") {
        Some(t) if threads::thread_get(c, &t)?.is_some() => Some(t),
        _ => None,
    };
    let n = Note {
        id: id.to_owned(),
        topic: of("topic"),
        thread_id,
        body,
        updated_utc: note_time(&heads),
    };
    c.execute(
        "INSERT INTO note(id, topic, thread_id, body, updated_utc) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(id) DO UPDATE SET topic=excluded.topic, thread_id=excluded.thread_id,
           body=excluded.body, updated_utc=excluded.updated_utc",
        params![n.id, n.topic, n.thread_id, n.body, n.updated_utc],
    )?;
    Ok(())
}

fn settle_setting(c: &Connection, name: &str) -> Result<(), StoreError> {
    let Some((_, v)) = field_get(c, "setting", name, "value")? else {
        return Ok(());
    };
    // A name or value of a later build stays in its register only.
    let patch: Result<PreferencePatch, _> = serde_json::from_value(json!({ name: v }));
    match patch {
        // A language is each computer's own when one of the two does not know the other's.
        Ok(p) if p.locale.is_some_and(Locale::only_here) => Ok(()),
        Ok(p) if p.locale.is_some() && device::language(c)?.is_some() => Ok(()),
        Ok(p) if p.validate().is_ok() => threads::write_preferences(c, &p),
        _ => Ok(()),
    }
}

fn settle_pack(c: &Connection, key: &str) -> Result<(), StoreError> {
    let (Some((id, rev)), Some((hlc, record))) =
        (split_pack(key), field_get(c, "pack", key, "record")?)
    else {
        return Ok(());
    };
    let pack = match load_pack(c, id, rev) {
        Ok(p) => p,
        Err(StoreError::NotFound { .. }) => return Ok(()),
        Err(e) => return Err(e),
    };
    // A record of another body under this name is kept in its register only.
    let Ok(record) = tutor::check_record(&pack, &record.to_string()) else {
        return Ok(());
    };
    c.execute(
        "INSERT INTO generated_pack(pack_id, rev, digest, record_json, saved_utc, updated_utc) VALUES(?1,?2,?3,?4,?5,?5)
         ON CONFLICT(pack_id,rev) DO UPDATE SET record_json=excluded.record_json, updated_utc=excluded.updated_utc
           WHERE generated_pack.record_json<>excluded.record_json",
        params![id, rev, pack.digest(), record.to_string(), hlc.ms()],
    )?;
    Ok(())
}

/// Recomputes the review memory of a skill from its baseline and log. A memory the log
/// does not explain is never removed, and before the adoption nothing is written over it.
/// A card the same lines gave under the rule before D-113 keeps its date.
pub(crate) fn settle_review(c: &Connection, skill: &str) -> Result<(), StoreError> {
    if adopting(c)? {
        return Ok(());
    }
    let Some((state, kept)) = journal::replay(c, skill, false)? else {
        return Ok(());
    };
    let row: Option<(String, String)> = c
        .query_row(
            "SELECT memory_json, last_attempt FROM review WHERE skill=?1",
            [skill],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((m, a)) = row
        && a == kept.id
        && let Ok(m) = serde_json::from_str::<ReviewState>(&m)
        && (m == state || journal::explains(c, skill, &m)?)
    {
        return Ok(());
    }
    let here: i64 = c.query_row(
        "SELECT count(*) FROM attempt WHERE id=?1",
        [&kept.id],
        |r| r.get(0),
    )?;
    if here == 0 {
        match insert_kept(c, &kept) {
            Ok(()) => {}
            // Its pack is not here (or is another one): the card waits in the log.
            Err(StoreError::NotBackup { .. }) => return Ok(()),
            Err(e) => return Err(e),
        }
    }
    study::write_review(c, skill, &state, &kept.id)
}

const SKILLS: &str = "SELECT skill FROM review_log UNION SELECT skill FROM review_baseline";
pub(super) const WAITING_TOPICS: &str = "SELECT DISTINCT thread_id FROM sync_trash";

/// Settles everything: after the adoption, a merged backup, or an update of the app.
pub(crate) fn settle_all(c: &Connection) -> Result<(), StoreError> {
    let mut t = Touched::default();
    let of = |kind: &str| {
        ids(
            c,
            &format!("SELECT DISTINCT id FROM sync_field WHERE kind=?1 AND {TRAVELS}"),
            [kind],
        )
    };
    t.threads.extend(of("thread")?);
    t.threads.extend(ids(c, WAITING_TOPICS, [])?);
    t.settings.extend(of("setting")?);
    t.packs.extend(of("pack")?);
    t.folders.extend(of("folder")?);
    t.goals.extend(of("goal")?);
    t.tasks.extend(of("task")?);
    t.notes.extend(ids(
        c,
        "SELECT DISTINCT note_id FROM sync_note_version",
        [],
    )?);
    t.skills.extend(ids(c, SKILLS, [])?);
    settle(c, t)?;
    Ok(())
}

pub(super) fn settle(c: &Connection, mut t: Touched) -> Result<Applied, StoreError> {
    if !t.packs.is_empty() {
        for (device, text) in {
            let mut st =
                c.prepare("SELECT device, event_json FROM sync_pending ORDER BY digest")?;
            st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?
        } {
            c.execute(
                "DELETE FROM sync_pending WHERE digest=?1",
                [sha256_hex(text.as_bytes())],
            )?;
            let e = serde_json::from_str(&text)
                .map_err(|_| corrupt("a waiting sync event is damaged"))?;
            merge(c, &mut t, &device, e)?;
        }
        t.threads.extend(ids(
            c,
            "SELECT DISTINCT thread_id FROM sync_trash WHERE kind='session'",
            [],
        )?);
        for skill in ids(c, SKILLS, [])? {
            let of = |p: &String| {
                split_pack(p).is_some_and(|(id, _)| skill.split('/').next() == Some(id))
            };
            if t.packs.iter().any(of) {
                t.skills.insert(skill);
            }
        }
    }
    keep_unseen(c, &t)?;
    for p in &t.packs {
        settle_pack(c, p)?;
    }
    for id in &t.folders {
        places::settle_folder(c, id)?;
    }
    for id in &t.threads {
        settle_thread(c, id)?;
    }
    for id in &t.goals {
        places::settle_goal(c, id)?;
    }
    for skill in &t.tasks {
        marks::settle_task(c, skill)?;
    }
    for id in &t.notes {
        settle_note(c, id)?;
    }
    for name in &t.settings {
        settle_setting(c, name)?;
    }
    for skill in &t.skills {
        settle_review(c, skill)?;
    }
    Ok(Applied {
        threads: t.threads,
        notes: t.notes,
        reviews: t.answers || !t.skills.is_empty() || !t.tasks.is_empty(),
        settings: !t.settings.is_empty(),
        places: !(t.folders.is_empty() && t.goals.is_empty()),
    })
}
