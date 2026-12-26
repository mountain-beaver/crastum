//! Merges an event into the registers. The result does not depend on order or repetition.

use std::collections::{BTreeMap, BTreeSet};

use atlas_core::model::PackId;
use atlas_core::pack::Pack;
use atlas_core::pedagogy::episode::Phase;
use atlas_core::review::ReviewState;
use atlas_core::session::Session;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use super::events::{self, event_of};
use super::journal::{session_key, split_pack};
use super::*;
use crate::export::RESERVED_PACK_PREFIX;
use crate::learning::{self, load_pack};
use crate::model::{self, MessageStatus, ThreadKind, ThreadMode};
use crate::{study, threads};

use super::aside::*;

/// What a transaction has to settle.
#[derive(Default)]
pub(super) struct Touched {
    pub(super) threads: BTreeSet<String>,
    pub(super) notes: BTreeSet<String>,
    pub(super) settings: BTreeSet<String>,
    pub(super) skills: BTreeSet<String>,
    pub(super) packs: BTreeSet<String>,
    pub(super) folders: BTreeSet<String>,
    pub(super) goals: BTreeSet<String>,
    pub(super) tasks: BTreeSet<String>,
    pub(super) answers: bool,
    /// Topics with a message or session this device never held, and its latest time.
    unseen: BTreeMap<String, (i64, String)>,
}

impl Touched {
    fn unseen(&mut self, thread: &str, at: i64, hlc: &Hlc) {
        let h = hlc.as_str().to_owned();
        let last = self
            .unseen
            .entry(thread.to_owned())
            .or_insert((at, h.clone()));
        last.0 = at.max(last.0);
        if h < last.1 {
            last.1 = h;
        }
    }
}

/// Which of two values with these clocks stays: the later one, on a tie the greater text.
fn wins(new: (&Hlc, &str), old: (&Hlc, &str)) -> bool {
    new > old
}

pub(super) fn merge(
    c: &Connection,
    t: &mut Touched,
    device: &str,
    e: Event,
) -> Result<(), StoreError> {
    match e {
        Event::Field {
            kind,
            id,
            field,
            hlc,
            value,
        } => {
            observe(c, &hlc)?;
            merge_field(c, t, (&kind, &id, &field), &hlc, value)
        }
        Event::Message {
            order,
            hlc,
            message,
        } => {
            observe(c, &order)?;
            observe(c, &hlc)?;
            merge_message(c, t, order, hlc, message)
        }
        Event::Note { id, heads, seen } => {
            for h in seen.values().chain(heads.iter().map(|h| &h.hlc)) {
                observe(c, h)?;
            }
            merge_note(c, t, &id, heads, seen)
        }
        Event::Session { ref hlc, .. } => {
            observe(c, hlc)?;
            merge_session(c, t, e)
        }
        Event::ReviewAnswer { record, evidence } => merge_answer(c, t, device, record, evidence),
        Event::ReviewLog(line) => merge_line(c, t, &line),
        Event::ReviewBaseline {
            skill,
            at_utc,
            memory,
            kept,
        } => merge_baseline(c, t, &skill, at_utc, &memory, &kept),
        Event::Pack {
            id,
            rev,
            digest,
            body,
        } => merge_pack(c, t, device, id, rev, digest, body),
    }
}

fn merge_field(
    c: &Connection,
    t: &mut Touched,
    (kind, id, field): (&str, &str, &str),
    hlc: &Hlc,
    value: Value,
) -> Result<(), StoreError> {
    if [LOCAL, SEALED, SENT].contains(&field) || (kind == "pack" && field == "body") {
        return Err(bad("names a register that never travels"));
    }
    check_field(kind, id, field, &value)?;
    let old = field_get(c, kind, id, field)?;
    let next = match (field, old) {
        (_, None) => Some((hlc.clone(), value)),
        ("created", Some((h, v))) if kind == "thread" => {
            // Fixed at creation: the first one stays, with the earliest time.
            let at = |v: &Value| v["created_utc"].as_i64().unwrap_or(0);
            let least = at(&v).min(at(&value));
            let bare = |v: &Value| {
                let mut v = v.clone();
                v["created_utc"] = Value::Null;
                v.to_string()
            };
            let first = (&h, std::cmp::Reverse(bare(&v))) <= (hlc, std::cmp::Reverse(bare(&value)));
            let (nh, mut nv) = if first {
                (h.clone(), v.clone())
            } else {
                (hlc.clone(), value)
            };
            nv["created_utc"] = json!(least);
            ((&nh, &nv) != (&h, &v)).then_some((nh, nv))
        }
        (f, Some((h, v))) if kind == "thread" && f.starts_with("act:") => {
            let latest = v.as_i64().max(value.as_i64());
            let nh = h.clone().max(hlc.clone());
            let nv = json!(latest);
            ((&nh, &nv) != (&h, &v)).then_some((nh, nv))
        }
        (_, Some((h, v))) => {
            wins((hlc, &value.to_string()), (&h, &v.to_string())).then(|| (hlc.clone(), value))
        }
    };
    let Some((hlc, value)) = next else {
        return Ok(());
    };
    field_set(c, kind, id, field, &hlc, &value)?;
    match kind {
        "thread" => t.threads.insert(id.to_owned()),
        "note" => t.notes.insert(id.to_owned()),
        "setting" => t.settings.insert(id.to_owned()),
        "pack" => t.packs.insert(id.to_owned()),
        "folder" => t.folders.insert(id.to_owned()),
        "goal" => t.goals.insert(id.to_owned()),
        "task" => t.tasks.insert(id.to_owned()),
        // A kind of a later build is kept, not shown.
        _ => false,
    };
    Ok(())
}

fn check_field(kind: &str, id: &str, field: &str, v: &Value) -> Result<(), StoreError> {
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let optional = |v: &Value| v.is_null() || v.is_string();
    let ok = match (kind, field) {
        ("thread", _) if model::id("thread", id).is_err() => false,
        ("note", _) if model::id("note", id).is_err() => false,
        ("thread", "created") => {
            v["created_utc"].is_i64()
                && optional(&v["topic"])
                && created_ok(id, v)
                && v.as_object().is_some_and(|o| o.len() == 4)
        }
        ("thread", "title") => {
            text(v).is_some_and(|s| model::label("title", &s, model::MAX_TITLE_CHARS).is_ok())
        }
        ("thread", "archived" | "pinned") => v.is_boolean(),
        ("thread", "deleted") => v == &Value::Bool(true),
        ("thread", "chat_mode") => text(v).is_some_and(|s| ThreadMode::parse(&s).is_ok()),
        ("thread", "pack") => v.is_object() && model::state("view", &json!({"pack": v})).is_ok(),
        ("thread", f) if f.starts_with("act:") => {
            v.is_i64() && (f.len() == 4 || Hlc::try_from(f[4..].to_owned()).is_ok())
        }
        ("note", "link") => ["topic", "thread_id"].iter().all(|k| {
            v[*k].is_null() || text(&v[*k]).is_some_and(|s| model::id("note", &s).is_ok())
        }),
        ("pack", "record") => {
            v.is_object()
                && split_pack(id).is_some_and(|(p, _)| {
                    PackId::new(p).is_ok() && !p.starts_with(RESERVED_PACK_PREFIX)
                })
        }
        ("task", _) => marks::field_ok(id, v),
        // Settings and fields of a later build are kept; only what is known is shown.
        _ => places::field_ok(kind, id, field, v),
    };
    if ok {
        Ok(())
    } else {
        Err(bad("a field has an invalid value"))
    }
}

fn created_ok(id: &str, v: &Value) -> bool {
    created_of(v).is_some_and(|(subject, kind, topic)| {
        model::NewThread {
            id: id.to_owned(),
            title: subject.clone(),
            subject,
            kind,
            topic,
        }
        .validate_stored()
        .is_ok()
    })
}

pub(super) fn created_of(v: &Value) -> Option<(String, ThreadKind, Option<String>)> {
    Some((
        v["subject"].as_str()?.to_owned(),
        ThreadKind::parse(v["kind"].as_str()?).ok()?,
        v["topic"].as_str().map(str::to_owned),
    ))
}

/// Notes the last deletion made here under the id `old`, when this database gets another one
/// (it moved to a new vault): it still knows what it had then. Later deletions under that id
/// are of a copy of the database that kept it.
pub(super) fn keep_own_deletions(c: &Connection, old: &str) -> Result<(), StoreError> {
    let mut last: Option<Hlc> = None;
    let sql = "SELECT hlc FROM sync_field WHERE kind='thread' AND field='deleted'";
    for text in ids(c, sql, [])? {
        let hlc = hlc_of(text)?;
        if hlc.device() == old {
            last = last.max(Some(hlc));
        }
    }
    match last {
        Some(hlc) => set_meta(c, &format!("deleted_as:{old}"), hlc.as_str()),
        None => Ok(()),
    }
}

/// Whether this database made the deletion, under its id or an earlier one.
fn deleted_here(c: &Connection, dead: &Hlc) -> Result<bool, StoreError> {
    if dead.device() == super::device(c)? {
        return Ok(true);
    }
    let last = meta(c, &format!("deleted_as:{}", dead.device()))?;
    Ok(last.is_some_and(|l| dead.as_str() <= l.as_str()))
}

/// A deletion takes only what the deleting device had. A topic this device deleted and of
/// which it now reads work it never held counts as used: it comes back whole, whatever the
/// clocks say. Only the database that deleted can tell, so only it does this.
///
/// Called when everything received is merged: work of a device that knew of the deletion (a
/// built-in topic opened again) brings activity that says so, and that is a fresh start.
pub(super) fn keep_unseen(c: &Connection, t: &Touched) -> Result<(), StoreError> {
    for (thread, (at, first)) in &t.unseen {
        let line = match life(c, thread)? {
            Life::Dead(dead) => dead,
            Life::Alive(floor) if !floor.is_empty() && *first <= floor => floor,
            Life::Alive(_) => continue,
        };
        if deleted_here(c, &hlc_of(line)?)? {
            let soon = UtcMillis(0);
            let hlc = tick(c, soon)?;
            super::journal::set_activity(c, thread, "act:", hlc, *at, soon)?;
        }
    }
    Ok(())
}

fn merge_message(
    c: &Connection,
    t: &mut Touched,
    order: Hlc,
    hlc: Hlc,
    mut m: Message,
) -> Result<(), StoreError> {
    m.ordinal = 0;
    let valid = [
        model::id("message", &m.id),
        model::id("message", &m.thread_id),
        m.attempt_id
            .as_deref()
            .map_or(Ok(()), |a| model::id("message", a)),
        model::text("message", &m.body, MAX_TEXT_BYTES),
        m.attachment
            .as_ref()
            .map_or(Ok(()), |a| model::attachment(a).map(|_| ())),
    ];
    if valid.iter().any(Result::is_err) {
        return Err(bad("a message fails validation"));
    }
    let id = m.id.clone();
    let mut held = match aside_get(c, "message", &id)? {
        Some(e) => Some(e),
        None => lift_message(c, &id)?,
    };
    let mut local_wins = false;
    if held.is_none()
        && let Some(mut here) = threads::message_get(c, &id)?
    {
        // A row not adopted yet, for example from a copy of the same backup.
        here.ordinal = 0;
        local_wins = here.status == MessageStatus::Complete
            && m.status == MessageStatus::Interrupted
            && here.body != m.body;
        held = Some(Event::Message {
            order: order.clone(),
            hlc: if local_wins {
                hlc.clone()
            } else {
                Hlc::new(0, 0, hlc.device())
            },
            message: here,
        });
    }
    let next = match held.as_ref() {
        Some(Event::Message {
            order: o,
            hlc: h,
            message,
        }) => {
            let rank = |m: &Message, h: &Hlc| -> Result<_, StoreError> {
                Ok((m.status == MessageStatus::Complete, h.clone(), text_of(m)?))
            };
            let mine = rank(message, h)? >= rank(&m, &hlc)?;
            t.threads.insert(message.thread_id.clone());
            Event::Message {
                order: o.clone().min(order),
                hlc: if mine { h.clone() } else { hlc },
                message: if mine { message.clone() } else { m },
            }
        }
        _ => {
            let had: i64 = c.query_row(
                "SELECT count(*) FROM sync_message WHERE id=?1",
                [&id],
                |r| r.get(0),
            )?;
            if had == 0 {
                t.unseen(&m.thread_id, m.created_utc, &hlc);
            }
            Event::Message {
                order,
                hlc,
                message: m,
            }
        }
    };
    if held.as_ref() == Some(&next) && !local_wins {
        return Ok(());
    }
    if let Event::Message {
        order,
        hlc,
        message,
    } = &next
    {
        t.threads.insert(message.thread_id.clone());
        c.execute("DELETE FROM message WHERE id=?1", [&id])?;
        aside_put(c, &message.thread_id, "message", &id, &next)?;
        c.execute(
            "INSERT INTO sync_message(id,order_hlc,hlc) VALUES(?1,?2,?3)
             ON CONFLICT(id) DO UPDATE SET order_hlc=excluded.order_hlc, hlc=excluded.hlc",
            [&id, order.as_str(), hlc.as_str()],
        )?;
        if local_wins {
            // The bucket has less of this reply than this device: send it.
            c.execute(
                "INSERT OR IGNORE INTO sync_outbox(kind,id,field,marked_utc) VALUES('message',?1,'',0)",
                [&id],
            )?;
        }
    }
    Ok(())
}

fn merge_note(
    c: &Connection,
    t: &mut Touched,
    id: &str,
    heads: Vec<NoteVersion>,
    seen: BTreeMap<String, Hlc>,
) -> Result<(), StoreError> {
    let invalid = model::id("note", id).is_err()
        || heads.iter().any(|h| {
            h.body
                .as_deref()
                .is_some_and(|b| model::text("note", b, MAX_TEXT_BYTES).is_err())
                || seen.get(h.hlc.device()).is_none_or(|s| *s < h.hlc)
        })
        || seen.iter().any(|(d, h)| h.device() != d);
    if invalid {
        return Err(bad("a note fails validation"));
    }
    let (my_heads, my_seen) = (note_heads(c, id)?, note_seen(c, id)?);
    let covers = |s: &BTreeMap<String, Hlc>, h: &Hlc| s.get(h.device()).is_some_and(|x| x >= h);
    for h in &my_heads {
        // Seen there and not held there: replaced there.
        if covers(&seen, &h.hlc) && !heads.iter().any(|x| x.hlc == h.hlc) {
            c.execute(
                "DELETE FROM sync_note_version WHERE note_id=?1 AND hlc=?2",
                [id, h.hlc.as_str()],
            )?;
            t.notes.insert(id.to_owned());
        }
    }
    for h in heads {
        if covers(&my_seen, &h.hlc) {
            continue;
        }
        c.execute(
            "INSERT INTO sync_note_version(note_id,hlc,body,updated_utc) VALUES(?1,?2,?3,?4)",
            params![id, h.hlc.as_str(), h.body, h.updated_utc],
        )?;
        t.notes.insert(id.to_owned());
    }
    for (d, h) in seen {
        c.execute(
            "INSERT INTO sync_note_seen(note_id,device,hlc) VALUES(?1,?2,?3)
             ON CONFLICT(note_id,device) DO UPDATE SET hlc=max(hlc,excluded.hlc)",
            [id, &d, h.as_str()],
        )?;
    }
    Ok(())
}

/// The snapshot without the local name of its session.
fn nameless(snapshot: &Value) -> String {
    let mut v = snapshot.clone();
    v["id"] = Value::Null;
    v.to_string()
}

fn merge_session(c: &Connection, t: &mut Touched, e: Event) -> Result<(), StoreError> {
    let Event::Session {
        key,
        hlc,
        thread_id,
        started_utc,
        snapshot,
        evidence,
    } = e
    else {
        return Ok(());
    };
    let session: Session = serde_json::from_value(snapshot.clone())
        .map_err(|_| bad("a session snapshot fails validation"))?;
    let own = |a: &Option<String>| {
        session
            .attempts()
            .iter()
            .any(|x| Some(x.id.as_str()) == a.as_deref())
    };
    let hex = key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit());
    if session.phase() != Phase::Done
        || !hex
        || model::id("thread", &thread_id).is_err()
        || (!session.attempts().is_empty() && session_key(&session)? != key)
        || evidence
            .iter()
            .any(|e| !own(&e.attempt_id) || e.run_id.is_some() || e.item.is_some())
    {
        return Err(bad("a session fails validation"));
    }
    for e in &evidence {
        check_evidence(e)?;
    }
    let row: Option<String> = c
        .query_row(
            "SELECT session_id FROM sync_session WHERE key=?1",
            [&key],
            |r| r.get(0),
        )
        .optional()?;
    let held = match &row {
        Some(_) => events::session_event(c, &key)?,
        None => aside_get(c, "session", &key)?,
    };
    let Some(Event::Session {
        hlc: h,
        thread_id: th,
        started_utc: st,
        snapshot: sn,
        evidence: mut ev,
        ..
    }) = held.clone()
    else {
        t.threads.insert(thread_id.clone());
        t.unseen(&thread_id, started_utc, &hlc);
        let event = Event::Session {
            key: key.clone(),
            hlc,
            thread_id: thread_id.clone(),
            started_utc,
            snapshot,
            evidence,
        };
        return aside_put(c, &thread_id, "session", &key, &event);
    };
    let mut added = Vec::new();
    for e in evidence {
        if !ev.iter().any(|x| x.attempt_id == e.attempt_id) {
            added.push(e.clone());
            ev.push(e);
        }
    }
    ev.sort_by(|a, b| a.attempt_id.cmp(&b.attempt_id));
    let newer = nameless(&snapshot) > nameless(&sn);
    let mut best = if newer { snapshot } else { sn.clone() };
    best["id"] = sn["id"].clone();
    let next = Event::Session {
        key: key.clone(),
        hlc: h.clone().min(hlc),
        thread_id: th.clone(),
        started_utc: st.min(started_utc),
        snapshot: best.clone(),
        evidence: ev,
    };
    let Some(row) = row else {
        if held.as_ref() != Some(&next) {
            t.threads.insert(th.clone());
            aside_put(c, &th, "session", &key, &next)?;
        }
        return Ok(());
    };
    if let Event::Session {
        hlc, started_utc, ..
    } = &next
        && (*hlc != h || *started_utc != st)
    {
        c.execute(
            "UPDATE sync_session SET hlc=?2 WHERE key=?1",
            [&key, hlc.as_str()],
        )?;
        c.execute(
            "UPDATE session SET started_utc=?2 WHERE id=?1",
            params![row, started_utc],
        )?;
        t.threads.insert(th.clone());
    }
    if newer {
        // The same answers; only what surrounds them differs (two copies of one backup).
        let s: Session =
            serde_json::from_value(best).map_err(|_| bad("a session snapshot fails validation"))?;
        let pack = load_pack(c, s.pack().id.as_str(), s.pack().rev.0)?;
        if s.verify_against(&pack).is_ok() {
            learning::update_session(c, &s)?;
            t.threads.insert(th.clone());
        }
    }
    for e in added {
        study::insert_evidence_record(c, &e)?;
        t.threads.insert(th.clone());
    }
    Ok(())
}

fn check_evidence(e: &EvidenceRecord) -> Result<(), StoreError> {
    let same = study::checked_evidence(Some(e.evidence.clone()))
        .is_ok_and(|n| n.as_ref() == Some(&e.evidence));
    if same && model::text("evidence", &e.topic, 64).is_ok() {
        Ok(())
    } else {
        Err(bad("evidence fails validation"))
    }
}

fn merge_answer(
    c: &Connection,
    t: &mut Touched,
    device: &str,
    record: ReviewAnswerRecord,
    evidence: Option<EvidenceRecord>,
) -> Result<(), StoreError> {
    let attempt = study::review_attempt_id(&record.client_event);
    if model::id("client_event", &record.client_event).is_err()
        || PackId::new(record.pack.0.clone()).is_err()
        || evidence.as_ref().is_some_and(|e| {
            e.attempt_id.as_deref() != Some(&attempt) || e.run_id.is_some() || e.item.is_some()
        })
    {
        return Err(bad("a review answer fails validation"));
    }
    if let Some(e) = &evidence {
        check_evidence(e)?;
    }
    let known: i64 = c.query_row(
        "SELECT count(*) FROM review_answer WHERE client_event=?1",
        [&record.client_event],
        |r| r.get(0),
    )?;
    if known == 0 {
        let inner = evidence.as_ref().map(|e| &e.evidence);
        let blocked = match load_pack(c, &record.pack.0, record.pack.1) {
            Err(StoreError::NotFound { .. }) => Some("pack"),
            Err(e) => return Err(e),
            Ok(pack) => atlas_core::history::receipt_for(&pack, &record)
                .is_err()
                .then_some("pack_conflict"),
        };
        if let Some(reason) = blocked {
            return wait(c, device, reason, &Event::ReviewAnswer { record, evidence });
        }
        study::import_review_answer(c, &record, inner)?;
        t.answers = true;
        // Its due date says by which rule its line is replayed, and the line may be here.
        t.skills
            .insert(format!("{}/{}", record.pack.0, record.task));
    }
    if let Some(e) = evidence
        && study::evidence_of(c, &attempt)?.is_none()
    {
        study::insert_evidence_record(c, &e)?;
        t.answers = true;
    }
    Ok(())
}

fn kept_ok(skill: &str, k: &KeptAttempt) -> bool {
    skill == format!("{}/{}", k.pack.0, k.task)
        && PackId::new(k.pack.0.clone()).is_ok()
        && atlas_core::model::TaskId::new(k.task.clone()).is_ok()
        && atlas_core::model::AttemptId::new(k.id.clone()).is_ok()
        && matches!(k.mode.as_str(), "practice" | "exam" | "review")
        && k.answer_ok()
}

fn merge_line(c: &Connection, t: &mut Touched, l: &ReviewLine) -> Result<(), StoreError> {
    if !kept_ok(&l.skill, &l.kept) {
        return Err(bad("a review log line fails validation"));
    }
    if lines::is_miss(l) {
        crate::memory::mark(c, &l.kept.id)?;
    }
    if !lines::insert_line(c, l)? {
        let Some(Event::ReviewLog(here)) = event_of(c, "review_log", &l.kept.id, "")? else {
            return Ok(());
        };
        if text_of(&here)? >= text_of(l)? {
            return Ok(());
        }
        t.skills.insert(here.skill);
        c.execute("DELETE FROM review_log WHERE attempt_id=?1", [&l.kept.id])?;
        lines::insert_line(c, l)?;
    }
    t.skills.insert(l.skill.clone());
    Ok(())
}

fn merge_baseline(
    c: &Connection,
    t: &mut Touched,
    skill: &str,
    at: i64,
    memory: &Value,
    kept: &KeptAttempt,
) -> Result<(), StoreError> {
    let parsed: Result<ReviewState, _> = serde_json::from_value(memory.clone());
    let Ok(parsed) = parsed else {
        return Err(bad("a review baseline fails validation"));
    };
    if !kept_ok(skill, kept) || parsed.last_utc.0 != at {
        return Err(bad("a review baseline fails validation"));
    }
    // One text for one memory, whoever wrote it.
    let (memory, kept_json) = (text_of(&parsed)?, text_of(kept)?);
    let here: Option<(i64, String, String, String)> = c
        .query_row(
            "SELECT at_utc, attempt_id, memory_json, kept_json FROM review_baseline WHERE skill=?1",
            [skill],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let new = (at, kept.id.clone(), memory, kept_json);
    if here.is_some_and(|h| h >= new) {
        return Ok(());
    }
    c.execute(
        "INSERT INTO review_baseline(skill,at_utc,attempt_id,memory_json,kept_json) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(skill) DO UPDATE SET at_utc=excluded.at_utc, attempt_id=excluded.attempt_id,
           memory_json=excluded.memory_json, kept_json=excluded.kept_json",
        params![skill, new.0, new.1, new.2, new.3],
    )?;
    t.skills.insert(skill.to_owned());
    Ok(())
}

fn merge_pack(
    c: &Connection,
    t: &mut Touched,
    device: &str,
    id: String,
    rev: u32,
    digest: String,
    body: String,
) -> Result<(), StoreError> {
    let pack = Pack::parse(&body).map_err(|_| bad("a pack fails validation"))?;
    if pack.id().as_str() != id
        || pack.rev().0 != rev
        || pack.digest() != digest
        || id.starts_with(RESERVED_PACK_PREFIX)
    {
        return Err(bad("a pack does not match its identity"));
    }
    let key = format!("{id}@{rev}");
    match learning::put_pack(c, &pack) {
        Ok(_) => {}
        Err(StoreError::Conflict { .. }) => {
            let event = Event::Pack {
                id,
                rev,
                digest,
                body,
            };
            return wait(c, device, "pack_conflict", &event);
        }
        Err(e) => return Err(e),
    }
    if field_get(c, "pack", &key, "body")?.is_none() {
        // Known in the bucket: this device need not send it.
        let zero = Hlc::new(0, 0, &super::device(c)?);
        field_set(c, "pack", &key, "body", &zero, &json!(digest))?;
        t.packs.insert(key);
    }
    Ok(())
}
