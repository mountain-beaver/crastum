//! Builds the event of a register or row from the current data.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use super::journal::{review_answer, split_pack};
use super::*;
use crate::learning::load_session;
use crate::{study, threads};

/// The event of an outbox row from the current data; `None` when it must not travel (yet).
pub(crate) fn event_of(
    c: &Connection,
    kind: &str,
    id: &str,
    field: &str,
) -> Result<Option<Event>, StoreError> {
    // A deleted topic keeps its events aside; one not sent yet still goes out.
    let trashed: Option<String> = c
        .query_row(
            "SELECT event_json FROM sync_trash WHERE kind=?1 AND id=?2",
            [kind, id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(t) = trashed {
        return serde_json::from_str(&t)
            .map(Some)
            .map_err(|_| corrupt("a kept sync event is damaged"));
    }
    match kind {
        "pack" if field == "body" => {
            let Some((pid, rev)) = split_pack(id) else {
                return Err(corrupt("a pack mark is damaged"));
            };
            let row: Option<(String, String)> = c
                .query_row(
                    "SELECT digest, body FROM pack WHERE id=?1 AND rev=?2",
                    params![pid, rev],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            Ok(row.map(|(digest, body)| Event::Pack {
                id: pid.to_owned(),
                rev,
                digest,
                body,
            }))
        }
        "message" => message_event(c, id),
        "note" if field.is_empty() => Ok(Some(Event::Note {
            id: id.to_owned(),
            heads: note_heads(c, id)?,
            seen: note_seen(c, id)?,
        })),
        "session" => session_event(c, id),
        "review_answer" => {
            let Some(record) = review_answer(c, id)? else {
                return Ok(None);
            };
            let evidence = study::evidence_of(c, &study::review_attempt_id(id))?;
            Ok(Some(Event::ReviewAnswer { record, evidence }))
        }
        "review_log" => line_event(c, id),
        "review_baseline" => baseline_event(c, id),
        _ => Ok(
            field_get(c, kind, id, field)?.map(|(hlc, value)| Event::Field {
                kind: kind.to_owned(),
                id: id.to_owned(),
                field: field.to_owned(),
                hlc,
                value,
            }),
        ),
    }
}

fn message_event(c: &Connection, id: &str) -> Result<Option<Event>, StoreError> {
    let Some(mut message) = threads::message_get(c, id)? else {
        return Ok(None);
    };
    if let Some(a) = &message.attempt_id {
        let finished: i64 = c.query_row(
            "SELECT count(*) FROM submission s JOIN sync_session y ON y.session_id=s.session_id WHERE s.attempt_id=?1",
            [a],
            |r| r.get(0),
        )?;
        // The row of an answer two sessions share may name the one that is still open.
        if finished == 0 && !in_finished_session(c, &message.thread_id, a)? {
            return Ok(None);
        }
    }
    message.ordinal = 0;
    let clocks: Option<(String, String)> = c
        .query_row(
            "SELECT order_hlc, hlc FROM sync_message WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((order, hlc)) = clocks else {
        return Ok(None);
    };
    Ok(Some(Event::Message {
        order: hlc_of(order)?,
        hlc: hlc_of(hlc)?,
        message,
    }))
}

fn in_finished_session(c: &Connection, thread: &str, attempt: &str) -> Result<bool, StoreError> {
    Ok(c.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_session y JOIN session s ON s.id=y.session_id,
           json_each(s.snapshot,'$.attempts') a
           WHERE s.thread_id=?1 AND json_extract(a.value,'$.id')=?2)",
        [thread, attempt],
        |r| r.get(0),
    )?)
}

pub(crate) fn session_event(c: &Connection, key: &str) -> Result<Option<Event>, StoreError> {
    let row: Option<(String, String)> = c
        .query_row(
            "SELECT session_id, hlc FROM sync_session WHERE key=?1",
            [key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((id, hlc)) = row else {
        return Ok(None);
    };
    let l = load_session(c, &id)?;
    let mut evidence = Vec::new();
    for a in l.session.attempts() {
        evidence.extend(study::evidence_of(c, a.id.as_str())?);
    }
    Ok(Some(Event::Session {
        key: key.to_owned(),
        hlc: hlc_of(hlc)?,
        thread_id: l.thread_id,
        started_utc: l.started_utc,
        snapshot: serde_json::to_value(&l.session).map_err(|_| StoreError::WriteFailed)?,
        evidence,
    }))
}

fn line_event(c: &Connection, id: &str) -> Result<Option<Event>, StoreError> {
    let row: Option<(String, String, bool, String)> = c
        .query_row(
            "SELECT skill, grade, eliminated, kept_json FROM review_log WHERE attempt_id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let bad = |_| corrupt("a review log line is damaged");
    row.map(|(skill, grade, eliminated, kept)| {
        Ok(Event::ReviewLog(ReviewLine {
            skill,
            grade: serde_json::from_value(Value::String(grade)).map_err(bad)?,
            eliminated,
            kept: serde_json::from_str(&kept).map_err(bad)?,
        }))
    })
    .transpose()
}

fn baseline_event(c: &Connection, skill: &str) -> Result<Option<Event>, StoreError> {
    let row: Option<(i64, String, String)> = c
        .query_row(
            "SELECT at_utc, memory_json, kept_json FROM review_baseline WHERE skill=?1",
            [skill],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    row.map(|(at_utc, memory, kept)| {
        Ok(Event::ReviewBaseline {
            skill: skill.to_owned(),
            at_utc,
            memory: threads::json(&memory)?,
            kept: serde_json::from_str(&kept)
                .map_err(|_| corrupt("a review baseline is damaged"))?,
        })
    })
    .transpose()
}

/// Keeps the events of a topic that is about to be deleted. Without the journal nothing is
/// kept: deleting works as before.
pub(crate) fn trash(c: &Connection, thread: &str) -> Result<(), StoreError> {
    if !journal_on(c)? {
        return Ok(());
    }
    for (kind, sql) in [
        (
            "message",
            "SELECT id FROM message WHERE thread_id=?1 AND id IN (SELECT id FROM sync_message)",
        ),
        (
            "session",
            "SELECT y.key FROM sync_session y JOIN session s ON s.id=y.session_id WHERE s.thread_id=?1",
        ),
    ] {
        let ids: Vec<String> = {
            let mut st = c.prepare(sql)?;
            st.query_map([thread], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        for id in ids {
            if let Some(e) = event_of(c, kind, &id, "")? {
                c.execute(
                    "INSERT INTO sync_trash(thread_id,kind,id,event_json) VALUES(?1,?2,?3,?4)
                     ON CONFLICT(kind,id) DO UPDATE SET event_json=excluded.event_json",
                    params![
                        thread,
                        kind,
                        id,
                        serde_json::to_string(&e).map_err(|_| StoreError::WriteFailed)?
                    ],
                )?;
            }
        }
    }
    c.execute(
        "DELETE FROM sync_session WHERE session_id IN (SELECT id FROM session WHERE thread_id=?1)",
        [thread],
    )?;
    Ok(())
}
