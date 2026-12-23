//! What the learner's tables do not show, kept as events: the content of deleted topics and
//! what waits for something that is not here (docs/sync.md). Also whether a topic is shown.

use atlas_core::digest::sha256_hex;
use rusqlite::{Connection, OptionalExtension, params};

use super::*;
use crate::threads;

/// Whether a topic is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Life {
    /// Deleted; the clock of the tombstone.
    Dead(String),
    /// Shown, with what is newer than this tombstone (empty: everything).
    Alive(String),
}

/// Reads the state of a topic from its registers. Activity after the newest tombstone
/// keeps it; the oldest tombstone such activity names is the line below which nothing is
/// shown, so doubt is decided in favour of showing more.
pub(crate) fn life(c: &Connection, id: &str) -> Result<Life, StoreError> {
    let Some((dead, _)) = field_get(c, "thread", id, "deleted")? else {
        return Ok(Life::Alive(String::new()));
    };
    let floor: Option<String> = c.query_row(
        "SELECT min(substr(field,5)) FROM sync_field
         WHERE kind='thread' AND id=?1 AND substr(field,1,4)='act:' AND hlc>?2",
        [id, dead.as_str()],
        |r| r.get(0),
    )?;
    Ok(match floor {
        Some(f) => Life::Alive(f),
        None => Life::Dead(dead.as_str().to_owned()),
    })
}

pub(super) fn bad(reason: &'static str) -> StoreError {
    StoreError::Invalid {
        field: "sync event",
        reason,
    }
}

pub(super) fn text_of<T: Serialize>(v: &T) -> Result<String, StoreError> {
    serde_json::to_string(v).map_err(|_| StoreError::WriteFailed)
}

pub(super) fn aside_get(c: &Connection, kind: &str, id: &str) -> Result<Option<Event>, StoreError> {
    c.query_row(
        "SELECT event_json FROM sync_trash WHERE kind=?1 AND id=?2",
        [kind, id],
        |r| r.get::<_, String>(0),
    )
    .optional()?
    .map(|t| serde_json::from_str(&t).map_err(|_| corrupt("a kept sync event is damaged")))
    .transpose()
}

pub(super) fn aside_put(
    c: &Connection,
    thread: &str,
    kind: &str,
    id: &str,
    e: &Event,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO sync_trash(thread_id,kind,id,event_json) VALUES(?1,?2,?3,?4)
         ON CONFLICT(kind,id) DO UPDATE SET thread_id=excluded.thread_id, event_json=excluded.event_json",
        params![thread, kind, id, text_of(e)?],
    )?;
    Ok(())
}

pub(super) fn aside_drop(c: &Connection, kind: &str, id: &str) -> Result<(), StoreError> {
    c.execute("DELETE FROM sync_trash WHERE kind=?1 AND id=?2", [kind, id])?;
    Ok(())
}

pub(super) fn aside_of(c: &Connection, thread: &str, kind: &str) -> Result<Vec<Event>, StoreError> {
    ids(
        c,
        "SELECT event_json FROM sync_trash WHERE thread_id=?1 AND kind=?2 ORDER BY id",
        [thread, kind],
    )?
    .iter()
    .map(|t| serde_json::from_str(t).map_err(|_| corrupt("a kept sync event is damaged")))
    .collect()
}

/// Keeps an event that waits for something that is not here.
pub(super) fn wait(
    c: &Connection,
    device: &str,
    reason: &str,
    e: &Event,
) -> Result<(), StoreError> {
    let text = text_of(e)?;
    c.execute(
        "INSERT OR IGNORE INTO sync_pending(digest,device,reason,event_json) VALUES(?1,?2,?3,?4)",
        params![sha256_hex(text.as_bytes()), device, reason, text],
    )?;
    Ok(())
}

/// Puts a message aside with its clocks and removes its row; settling its topic brings it
/// back to its place. `None` when the message has no clocks yet.
pub(super) fn lift_message(c: &Connection, id: &str) -> Result<Option<Event>, StoreError> {
    let Some(mut message) = threads::message_get(c, id)? else {
        return Ok(None);
    };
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
    message.ordinal = 0;
    Ok(Some(Event::Message {
        order: hlc_of(order)?,
        hlc: hlc_of(hlc)?,
        message,
    }))
}

pub(super) fn message_aside(c: &Connection, id: &str) -> Result<bool, StoreError> {
    let Some(e) = lift_message(c, id)? else {
        return Ok(false);
    };
    if let Event::Message { message, .. } = &e {
        aside_put(c, &message.thread_id, "message", id, &e)?;
        c.execute("DELETE FROM message WHERE id=?1", [id])?;
    }
    Ok(true)
}
