//! The journal of the sync through the learner's own bucket (docs/sync.md): clocks, events
//! and the bookkeeping they share. The store knows no network and no encryption: the host
//! gives it a device id and a function that seals a batch.

mod apply;
mod aside;
pub(crate) mod events;
pub(crate) mod journal;
mod lines;
pub(crate) mod link;
pub(crate) mod marks;
mod merge;
pub(crate) mod places;
mod settle;

use std::collections::BTreeMap;
use std::fmt;

pub use apply::{Applied, Peer, Snapshot, parse_plain};
use atlas_core::model::UtcMillis;
use atlas_core::review::Grade;
pub use link::{Link, SNAPSHOT_EVERY};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::export::KeptAttempt;
use crate::model::{MAX_TEXT_BYTES, Message};
use crate::study::{EvidenceRecord, ReviewAnswerRecord};
use crate::{Store, StoreError};

/// Newest version of the plaintext of a batch or snapshot this build reads and writes.
/// Version 2 holds something older builds cannot read (`crate::typed`): a typed text answer,
/// a task with variants, a review answer to one, an opened solution behind a card.
/// Version 3 holds an "I don't know" of the review. Everything else is still written as
/// [`PLAIN_BATCH_VERSION`].
pub const BATCH_VERSION: u32 = 3;
/// Version of a batch or snapshot with a typed answer or its like and no "I don't know".
pub const TYPED_BATCH_VERSION: u32 = 2;
/// Version of a batch or snapshot that older builds read.
pub const PLAIN_BATCH_VERSION: u32 = 1;
/// Largest plaintext of one sealed batch, in bytes (one larger event travels alone).
pub const MAX_BATCH_BYTES: usize = 4 * 1024 * 1024;
/// How long an `interrupted` message must be quiet before it is sent: a reply that is still
/// arriving is saved in parts.
pub const REPLY_QUIET_MS: i64 = 30_000;

pub(crate) fn corrupt(detail: &'static str) -> StoreError {
    StoreError::Corrupt { detail }
}

/// A hybrid logical clock: milliseconds, a counter, the device. Orders like its text.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hlc(String);

impl Hlc {
    /// Builds a clock. Times outside `0..=MAX_MS` are moved to the nearest end.
    pub fn new(ms: i64, n: u32, device: &str) -> Hlc {
        Hlc(format!(
            "{:015}-{n:010}-{device}",
            ms.clamp(0, Self::MAX_MS)
        ))
    }
    /// The largest time of a clock (fifteen digits).
    pub const MAX_MS: i64 = 999_999_999_999_999;
    /// The milliseconds.
    pub fn ms(&self) -> i64 {
        self.0[..15].parse().unwrap_or(0)
    }
    /// The counter.
    pub fn n(&self) -> u32 {
        self.0[16..26].parse().unwrap_or(0)
    }
    /// The device that made it.
    pub fn device(&self) -> &str {
        &self.0[27..]
    }
    /// The text form.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Hlc {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Hlc, &'static str> {
        let b = s.as_bytes();
        let digits = |r: &[u8]| r.iter().all(u8::is_ascii_digit);
        let ok = b.len() > 27
            && b.is_ascii()
            && digits(&b[..15])
            && b[15] == b'-'
            && digits(&b[16..26])
            && b[26] == b'-'
            && s[16..26].parse::<u32>().is_ok()
            && valid_device(&s[27..]);
        if ok { Ok(Hlc(s)) } else { Err("not a clock") }
    }
}

impl From<Hlc> for String {
    fn from(h: Hlc) -> String {
        h.0
    }
}

impl fmt::Debug for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A device id: 1 to 64 of `a-z 0-9 -`.
pub fn valid_device(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// One text of a note that no other version replaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteVersion {
    /// When it was written.
    pub hlc: Hlc,
    /// The text; `None` when the note was deleted.
    pub body: Option<String>,
    /// Time shown for it, UTC milliseconds.
    pub updated_utc: i64,
}

/// What travels between devices. Applying any set of events in any order, any number of
/// times, gives the same data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    /// A last-writer register: `kind` is `thread`, `note`, `setting`, `pack`, `folder`,
    /// `goal` or `task`. One this build does not know is kept and passed on.
    Field {
        /// What it belongs to.
        kind: String,
        /// Identifier (a pack: `id@rev`).
        id: String,
        /// Field; see `journal` for the names.
        field: String,
        /// Clock.
        hlc: Hlc,
        /// Value.
        value: Value,
    },
    /// A message with the clocks of its creation (its place) and of its last write.
    /// `message.ordinal` is always 0: the reader numbers the thread.
    Message {
        /// Clock of the creation.
        order: Hlc,
        /// Clock of the last write.
        hlc: Hlc,
        /// The message.
        message: Message,
    },
    /// The state of a note: its versions, and per device the newest version seen.
    Note {
        /// Note.
        id: String,
        /// Versions not replaced.
        heads: Vec<NoteVersion>,
        /// Newest version seen per device.
        seen: BTreeMap<String, Hlc>,
    },
    /// A finished session. `key` names its content; the id inside `snapshot` is local.
    Session {
        /// Content key ([`journal::session_key`]).
        key: String,
        /// Clock of the end.
        hlc: Hlc,
        /// Thread.
        thread_id: String,
        /// Start, UTC milliseconds.
        started_utc: i64,
        /// The core snapshot.
        snapshot: Value,
        /// Reasoning and confidence of its attempts.
        evidence: Vec<EvidenceRecord>,
    },
    /// An answer from the review queue.
    ReviewAnswer {
        /// The answer.
        record: ReviewAnswerRecord,
        /// Reasoning and confidence.
        evidence: Option<EvidenceRecord>,
    },
    /// One line of the review log.
    ReviewLog(ReviewLine),
    /// Review memory the log cannot explain.
    ReviewBaseline {
        /// Skill (`pack/task`).
        skill: String,
        /// Time of the last review it contains.
        at_utc: i64,
        /// The memory (`ReviewState`).
        memory: Value,
        /// The attempt behind the card.
        kept: KeptAttempt,
    },
    /// A pack that is not built in.
    Pack {
        /// Identifier.
        id: String,
        /// Revision.
        rev: u32,
        /// SHA-256 of the canonical JSON.
        digest: String,
        /// Canonical JSON.
        body: String,
    },
}

/// One finished task or review answer, as review memory reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewLine {
    /// Skill (`pack/task`).
    pub skill: String,
    /// The grade before the delayed-transfer rule, which the scheduler applies.
    pub grade: Grade,
    /// A success after a wrong pick: it never creates a card.
    pub eliminated: bool,
    /// The attempt that ended the task: its id and time order the log.
    pub kept: KeptAttempt,
}

/// The version a batch or snapshot with these events is written as.
pub(crate) fn version_of(events: &[Event]) -> u32 {
    if crate::typed::unknown_in_events(events) {
        BATCH_VERSION
    } else if crate::typed::in_events(events) {
        TYPED_BATCH_VERSION
    } else {
        PLAIN_BATCH_VERSION
    }
}

/// The plaintext of a batch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    /// [`PLAIN_BATCH_VERSION`] or [`BATCH_VERSION`].
    pub v: u32,
    /// The device that wrote it.
    pub device: String,
    /// Its number.
    pub seq: u64,
    /// The events.
    pub events: Vec<Event>,
}

/// A sealed batch waiting for its upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    /// Its number.
    pub seq: u64,
    /// Object name.
    pub key: String,
    /// Encrypted bytes.
    pub bytes: Vec<u8>,
}

// ------------------------------------------------------------------ bookkeeping

pub(crate) fn meta(c: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    Ok(
        c.query_row("SELECT value FROM sync_meta WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

pub(crate) fn meta_num(c: &Connection, key: &str) -> Result<i64, StoreError> {
    match meta(c, key)? {
        None => Ok(0),
        Some(v) => v.parse().map_err(|_| corrupt("a sync counter is damaged")),
    }
}

pub(crate) fn set_meta(c: &Connection, key: &str, value: &str) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO sync_meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Whether changes are recorded (from the first connection on, also after a disconnect).
pub(crate) fn journal_on(c: &Connection) -> Result<bool, StoreError> {
    Ok(meta(c, "journal")?.as_deref() == Some("1"))
}

pub(crate) fn device(c: &Connection) -> Result<String, StoreError> {
    meta(c, "device")?.ok_or(corrupt("the sync journal has no device"))
}

/// The next clock of this device: later than every clock seen.
pub(crate) fn tick(c: &Connection, now: UtcMillis) -> Result<Hlc, StoreError> {
    let (last, n) = (meta_num(c, "clock_ms")?, meta_num(c, "clock_n")?);
    let (ms, n) = if now.0 > last {
        (now.0, 0)
    } else {
        (last, n + 1)
    };
    set_meta(c, "clock_ms", &ms.to_string())?;
    set_meta(c, "clock_n", &n.to_string())?;
    let n = u32::try_from(n).map_err(|_| corrupt("the sync clock is exhausted"))?;
    Ok(Hlc::new(ms, n, &device(c)?))
}

/// Moves this device's clock past `seen`.
pub(crate) fn observe(c: &Connection, seen: &Hlc) -> Result<(), StoreError> {
    let last = (meta_num(c, "clock_ms")?, meta_num(c, "clock_n")?);
    if (seen.ms(), i64::from(seen.n())) > last {
        set_meta(c, "clock_ms", &seen.ms().to_string())?;
        set_meta(c, "clock_n", &seen.n().to_string())?;
    }
    Ok(())
}

pub(crate) fn hlc_of(s: String) -> Result<Hlc, StoreError> {
    Hlc::try_from(s).map_err(|_| corrupt("a stored sync clock is damaged"))
}

pub(crate) fn field_get(
    c: &Connection,
    kind: &str,
    id: &str,
    field: &str,
) -> Result<Option<(Hlc, Value)>, StoreError> {
    c.query_row(
        "SELECT hlc, value_json FROM sync_field WHERE kind=?1 AND id=?2 AND field=?3",
        [kind, id, field],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    )
    .optional()?
    .map(|(h, v)| Ok((hlc_of(h)?, crate::threads::json(&v)?)))
    .transpose()
}

pub(crate) fn field_set(
    c: &Connection,
    kind: &str,
    id: &str,
    field: &str,
    hlc: &Hlc,
    value: &Value,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO sync_field(kind,id,field,hlc,value_json) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(kind,id,field) DO UPDATE SET hlc=excluded.hlc, value_json=excluded.value_json",
        params![kind, id, field, hlc.as_str(), value.to_string()],
    )?;
    Ok(())
}

/// The versions of a note, newest first.
pub(crate) fn note_heads(c: &Connection, id: &str) -> Result<Vec<NoteVersion>, StoreError> {
    let mut st = c.prepare(
        "SELECT hlc, body, updated_utc FROM sync_note_version WHERE note_id=?1 ORDER BY hlc DESC",
    )?;
    let rows = st
        .query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(h, body, updated_utc)| {
            Ok(NoteVersion {
                hlc: hlc_of(h)?,
                body,
                updated_utc,
            })
        })
        .collect()
}

pub(crate) fn note_seen(c: &Connection, id: &str) -> Result<BTreeMap<String, Hlc>, StoreError> {
    let mut st = c.prepare("SELECT device, hlc FROM sync_note_seen WHERE note_id=?1")?;
    let rows = st
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter().map(|(d, h)| Ok((d, hlc_of(h)?))).collect()
}

/// The line between two texts of one note that were written at the same time.
pub const NOTE_SEPARATOR: &str = "\n\n--- other version ---\n\n";

/// The text shown for the versions of a note (newest first): every distinct text that fits
/// into one note, and the clocks of the versions it holds. No text when only deletions are
/// left. A version that does not fit stays and is shown once the others got shorter.
pub(crate) fn note_shown(heads: &[NoteVersion]) -> (Option<String>, Vec<Hlc>) {
    let (mut texts, mut shown, mut size) = (Vec::<&str>::new(), Vec::new(), 0);
    for h in heads {
        let Some(t) = h.body.as_deref() else { continue };
        if !texts.contains(&t) {
            let len = t.len()
                + if texts.is_empty() {
                    0
                } else {
                    NOTE_SEPARATOR.len()
                };
            if size + len > MAX_TEXT_BYTES && !texts.is_empty() {
                continue;
            }
            size += len;
            texts.push(t);
        }
        shown.push(h.hlc.clone());
    }
    (
        (!texts.is_empty()).then(|| texts.join(NOTE_SEPARATOR)),
        shown,
    )
}

pub(crate) fn note_text(heads: &[NoteVersion]) -> Option<String> {
    note_shown(heads).0
}

/// The time shown for a note: its newest text.
pub(crate) fn note_time(heads: &[NoteVersion]) -> i64 {
    let texts = heads.iter().filter(|h| h.body.is_some());
    texts.map(|h| h.updated_utc).max().unwrap_or(0)
}

/// Register of a topic or note that was here before the first connection (or came with a
/// backup) and is not adopted yet. Never sent; while it stands nothing of the row is removed.
pub(crate) const LOCAL: &str = "local";

/// Registers of a note, never sent: the newest version of this device in the batch being sent,
/// and in the confirmed ones. A copy of this database shares the device id, so only these
/// tell what the bucket already has under that id.
pub(crate) const SEALED: &str = "sealed";
pub(crate) const SENT: &str = "sent";
/// SQL condition of the registers that travel.
pub(crate) const TRAVELS: &str = "field NOT IN('local','sealed','sent')";

pub(crate) fn is_local(c: &Connection, kind: &str, id: &str) -> Result<bool, StoreError> {
    Ok(field_get(c, kind, id, LOCAL)?.is_some())
}

/// Whether rows from before the connection still wait for [`Store::sync_adopt`].
pub(crate) fn adopting(c: &Connection) -> Result<bool, StoreError> {
    Ok(meta(c, "adopting")?.as_deref() == Some("1"))
}

impl Store {
    /// Turns the journal on for `device`, or keeps it on. Existing rows are put in the
    /// outbox by [`Store::sync_adopt`]. A new device id for a running journal (the database
    /// file was copied) makes the old one a device to read; if
    /// batches sealed under the old name were not sent, everything is sent again.
    pub fn sync_journal_start(&mut self, device: &str, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            start(w, device, now)
        })
    }
}

/// See [`Store::sync_journal_start`].
fn start(w: &Connection, device: &str, now: UtcMillis) -> Result<(), StoreError> {
    if !valid_device(device) {
        return Err(StoreError::Invalid {
            field: "device",
            reason: "must be 1-64 characters of a-z 0-9 -",
        });
    }
    if !journal_on(w)? {
        let zero = Hlc::new(0, 0, device);
        for (kind, sql) in [
            ("thread", "SELECT id FROM thread"),
            ("note", "SELECT id FROM note"),
            ("folder", "SELECT id FROM folder"),
            ("goal", "SELECT id FROM goal"),
        ] {
            for id in ids(w, sql, [])? {
                field_set(w, kind, &id, LOCAL, &zero, &Value::Bool(true))?;
            }
        }
        journal::mark_explained(w, now)?;
        set_meta(w, "adopting", "1")?;
        set_meta(w, "device", device)?;
    } else if let Some(old) = meta(w, "device")?.filter(|d| d != device) {
        apply::rename_device(w, &old, now)?;
        merge::keep_own_deletions(w, &old)?;
        set_meta(w, "device", device)?;
        apply::rename_notes(w, &old, now)?;
    }
    set_meta(w, "journal", "1")
}

/// See [`Store::sync_resume`]. That the topics count as used now is kept until
/// [`Store::sync_adopt`] ran, also over a restart.
fn resume(w: &Connection, device: &str, now: UtcMillis) -> Result<(), StoreError> {
    start(w, device, now)?;
    set_meta(w, "adopt_active", "1")?;
    set_meta(w, "paused", "0")
}

/// The first column of a query, as texts.
pub(crate) fn ids(
    c: &Connection,
    sql: &str,
    p: impl rusqlite::Params,
) -> Result<Vec<String>, StoreError> {
    let mut st = c.prepare(sql)?;
    Ok(st
        .query_map(p, |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}
