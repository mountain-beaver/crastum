//! Applies what other devices recorded (docs/sync.md, What is synced). Two steps, in one
//! transaction with the read position: an event is merged into the registers, which does
//! not depend on order or repetition; then `settle` makes the
//! learner's tables equal to what the registers say. What may not be shown (a deleted
//! topic) or can not be yet (its pack is not here) is kept aside in `sync_trash` or
//! `sync_pending`; nothing is dropped.

use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use super::events::event_of;
use super::journal::{self};
use super::*;

use super::aside::*;
use super::merge::{Touched, merge};
use super::settle::{WAITING_TOPICS, settle};

/// What an applied batch changed, for the screens that show it. No text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Applied {
    /// Topics.
    pub threads: BTreeSet<String>,
    /// Library notes.
    pub notes: BTreeSet<String>,
    /// Review memory or answers.
    pub reviews: bool,
    /// Preferences.
    pub settings: bool,
    /// Folders or goals. The places of topics are in `threads`; a folder that changed can
    /// move the topics in it, which are not listed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub places: bool,
}

/// How far another device was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Peer {
    /// Device.
    pub device: String,
    /// Last batch applied; 0 for none.
    pub seq: u64,
    /// Object name of that batch.
    pub last_key: String,
    /// Why reading stopped there, if it did.
    pub code: Option<String>,
}

/// The plaintext of a snapshot: everything this device holds, as events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    /// [`PLAIN_BATCH_VERSION`] or [`BATCH_VERSION`].
    pub v: u32,
    /// Its number, as in the object name.
    pub rev: u64,
    /// Per device the last batch contained in it, with its object name.
    pub read: BTreeMap<String, (u64, String)>,
    /// The events.
    pub events: Vec<Event>,
}

fn readable(v: u32) -> bool {
    (PLAIN_BATCH_VERSION..=BATCH_VERSION).contains(&v)
}

/// Every register and row that travels, as outbox rows name them.
pub(super) fn items(c: &Connection) -> Result<Vec<(String, String, String)>, StoreError> {
    let mut st = c.prepare(&format!(
        "SELECT kind, id, field FROM (
           SELECT CASE kind WHEN 'pack' THEN 0 WHEN 'thread' THEN 1 ELSE 5 END AS o, kind, id, field
             FROM sync_field WHERE {TRAVELS}
           UNION ALL SELECT 2, 'session', key, '' FROM (SELECT key FROM sync_session UNION SELECT id FROM sync_trash WHERE kind='session')
           UNION ALL SELECT 3, 'message', id, '' FROM (SELECT id FROM sync_message WHERE id IN (SELECT id FROM message)
             UNION SELECT id FROM sync_trash WHERE kind='message')
           UNION ALL SELECT 4, 'note', note_id, '' FROM (SELECT DISTINCT note_id FROM sync_note_seen)
           UNION ALL SELECT 6, 'review_answer', client_event, '' FROM review_answer
           UNION ALL SELECT 7, 'review_log', attempt_id, '' FROM review_log
           UNION ALL SELECT 7, 'review_baseline', skill, '' FROM review_baseline)
         ORDER BY o, kind, id, field"
    ))?;
    Ok(st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

/// This database continues as another device (see [`Store::sync_journal_start`]).
pub(super) fn rename_device(c: &Connection, old: &str, now: UtcMillis) -> Result<(), StoreError> {
    if let Some(key) = meta(c, "sent_key")? {
        c.execute(
            "INSERT OR REPLACE INTO sync_peer(device,seq,last_key) VALUES(?1,?2,?3)",
            params![old, meta_num(c, "sent_seq")?, key],
        )?;
    }
    let sealed: i64 = c.query_row("SELECT count(*) FROM sync_sealed", [], |r| r.get(0))?;
    if sealed > 0 {
        for (kind, id, field) in items(c)? {
            c.execute(
                "INSERT OR IGNORE INTO sync_outbox(kind,id,field,marked_utc) VALUES(?1,?2,?3,?4)",
                params![kind, id, field, now.0],
            )?;
        }
    }
    c.execute_batch(
        "DELETE FROM sync_sealed; DELETE FROM sync_meta WHERE key IN('seq','last_ts','sent_key','sent_seq');",
    )?;
    Ok(())
}

/// The versions of notes the bucket does not have yet get clocks of the new device, and of the
/// old one only what the bucket has counts as seen. Otherwise a text another copy wrote under
/// the old id would read as already replaced here, and this device would delete it everywhere.
pub(super) fn rename_notes(c: &Connection, old: &str, now: UtcMillis) -> Result<(), StoreError> {
    for id in ids(
        c,
        "SELECT note_id FROM sync_note_seen WHERE device=?1",
        [old],
    )? {
        let sent = field_get(c, "note", &id, SENT)?.map(|(hlc, _)| hlc);
        c.execute(
            "DELETE FROM sync_note_seen WHERE note_id=?1 AND device=?2",
            [&id, old],
        )?;
        if let Some(sent) = &sent {
            c.execute(
                "INSERT INTO sync_note_seen(note_id,device,hlc) VALUES(?1,?2,?3)",
                [&id, old, sent.as_str()],
            )?;
        }
        // Oldest first: the versions keep their order.
        for v in note_heads(c, &id)?.into_iter().rev() {
            if v.hlc.device() != old || sent.as_ref().is_some_and(|s| v.hlc <= *s) {
                continue;
            }
            let hlc = tick(c, now)?;
            c.execute(
                "UPDATE sync_note_version SET hlc=?3 WHERE note_id=?1 AND hlc=?2",
                [&id, v.hlc.as_str(), hlc.as_str()],
            )?;
            c.execute(
                "INSERT INTO sync_note_seen(note_id,device,hlc) VALUES(?1,?2,?3)
                 ON CONFLICT(note_id,device) DO UPDATE SET hlc=max(hlc,excluded.hlc)",
                [&id, hlc.device(), hlc.as_str()],
            )?;
            c.execute(
                "INSERT OR IGNORE INTO sync_outbox(kind,id,field,marked_utc) VALUES('note',?1,'',?2)",
                params![id, now.0],
            )?;
        }
    }
    c.execute(
        "DELETE FROM sync_field WHERE kind='note' AND field IN(?1,?2)",
        [SEALED, SENT],
    )?;
    Ok(())
}

fn position(c: &Connection, device: &str) -> Result<u64, StoreError> {
    let seq: Option<i64> = c
        .query_row("SELECT seq FROM sync_peer WHERE device=?1", [device], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(seq.unwrap_or(0).unsigned_abs())
}

fn last_key(c: &Connection, device: &str) -> Result<String, StoreError> {
    let key = c
        .query_row(
            "SELECT last_key FROM sync_peer WHERE device=?1",
            [device],
            |r| r.get(0),
        )
        .optional()?;
    Ok(key.unwrap_or_default())
}

fn advance(c: &Connection, device: &str, seq: u64, key: &str) -> Result<(), StoreError> {
    let seq = i64::try_from(seq).map_err(|_| bad("a batch number is out of range"))?;
    c.execute(
        "INSERT INTO sync_peer(device,seq,last_key,code) VALUES(?1,?2,?3,NULL)
         ON CONFLICT(device) DO UPDATE SET seq=excluded.seq, last_key=excluded.last_key, code=NULL",
        params![device, seq, key],
    )?;
    Ok(())
}

impl Store {
    /// Applies batch `seq` of `device` (object `key`) and moves the read position, in one
    /// transaction. A batch applied before changes nothing; a second object with the number
    /// of the last one (two copies of one database wrote at the same time) is applied too; a
    /// gap is `NotFound`; an event
    /// that fails validation is `Invalid` and nothing of the batch is written.
    pub fn sync_apply_batch(
        &mut self,
        device: &str,
        seq: u64,
        key: &str,
        batch: Batch,
        now: UtcMillis,
    ) -> Result<Applied, StoreError> {
        if !readable(batch.v) || batch.device != device || batch.seq != seq {
            return Err(bad("the batch is not the one its name says"));
        }
        self.write(now, |w| {
            if !journal_on(w)? || !valid_device(device) || super::device(w)? == device {
                return Err(bad("the batch is not from another device"));
            }
            let at = position(w, device)?;
            if seq < at || (seq == at && key <= last_key(w, device)?.as_str()) {
                w.unchanged();
                return Ok(Applied::default());
            }
            if seq > at + 1 {
                return Err(StoreError::NotFound { what: "sync batch" });
            }
            let mut t = Touched::default();
            for e in batch.events {
                merge(w, &mut t, device, e)?;
            }
            let out = settle(w, t)?;
            advance(w, device, seq, key)?;
            journal::clear_marks(w)?;
            Ok(out)
        })
    }

    /// Everything this device holds, as a snapshot named `rev` for a new device to start from.
    pub fn sync_snapshot(&mut self, rev: u64) -> Result<Snapshot, StoreError> {
        self.read(|c| {
            let mut events = Vec::new();
            for (kind, id, field) in items(c)? {
                events.extend(event_of(c, &kind, &id, &field)?);
            }
            for text in ids(c, "SELECT event_json FROM sync_pending ORDER BY digest", [])? {
                events.push(
                    serde_json::from_str(&text)
                        .map_err(|_| corrupt("a waiting sync event is damaged"))?,
                );
            }
            let mut read: BTreeMap<String, (u64, String)> = peers(c)?
                .into_iter()
                .filter(|p| p.seq > 0)
                .map(|p| (p.device, (p.seq, p.last_key)))
                .collect();
            if let Some(key) = meta(c, "sent_key")? {
                read.insert(
                    super::device(c)?,
                    (meta_num(c, "sent_seq")?.unsigned_abs(), key),
                );
            }
            Ok(Snapshot {
                v: version_of(&events),
                rev,
                read,
                events,
            })
        })
    }

    /// Applies a snapshot like a batch: it adds what is missing and moves every read
    /// position it is ahead of.
    pub fn sync_apply_snapshot(
        &mut self,
        snapshot: Snapshot,
        now: UtcMillis,
    ) -> Result<Applied, StoreError> {
        if !readable(snapshot.v) {
            return Err(bad("the snapshot has another version"));
        }
        self.write(now, |w| {
            if !journal_on(w)? {
                return Err(bad("the journal is off"));
            }
            let me = super::device(w)?;
            let mut t = Touched::default();
            for e in snapshot.events {
                merge(w, &mut t, &me, e)?;
            }
            let out = settle(w, t)?;
            for (device, (seq, key)) in &snapshot.read {
                if !valid_device(device) {
                    return Err(bad("the snapshot names an invalid device"));
                }
                if *device != me && *seq > position(w, device)? {
                    advance(w, device, *seq, key)?;
                }
            }
            let total = snapshot.read.values().map(|(seq, _)| *seq).sum::<u64>();
            let total = i64::try_from(total).map_err(|_| bad("a batch number is out of range"))?;
            super::link::snapshot_known(w, snapshot.rev, total)?;
            journal::clear_marks(w)?;
            Ok(out)
        })
    }

    /// Tries again what waits, for example after an update brought a built-in pack.
    pub fn sync_retry_waiting(&mut self, now: UtcMillis) -> Result<Applied, StoreError> {
        self.write(now, |w| {
            if !journal_on(w)? || waiting_in(w)? == 0 {
                w.unchanged();
                return Ok(Applied::default());
            }
            let mut t = Touched::default();
            t.threads.extend(ids(w, WAITING_TOPICS, [])?);
            t.packs.extend(ids(w, "SELECT id||'@'||rev FROM pack", [])?);
            let out = settle(w, t)?;
            journal::clear_marks(w)?;
            Ok(out)
        })
    }

    /// How far every other device was read.
    pub fn sync_peers(&mut self) -> Result<Vec<Peer>, StoreError> {
        self.read(peers)
    }

    /// Notes why reading `device` stopped, or that it goes on (`None`).
    pub fn sync_peer_code(
        &mut self,
        device: &str,
        code: Option<&str>,
        now: UtcMillis,
    ) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            w.execute(
                "INSERT INTO sync_peer(device,seq,last_key,code) VALUES(?1,0,'',?2)
                 ON CONFLICT(device) DO UPDATE SET code=excluded.code",
                params![device, code],
            )?;
            Ok(())
        })
    }

    /// This device's id and its last confirmed batch, once the journal runs.
    pub fn sync_position(&mut self) -> Result<Option<Peer>, StoreError> {
        self.read(|c| {
            let Some(device) = meta(c, "device")? else {
                return Ok(None);
            };
            Ok(Some(Peer {
                device,
                seq: meta_num(c, "sent_seq")?.unsigned_abs(),
                last_key: meta(c, "sent_key")?.unwrap_or_default(),
                code: None,
            }))
        })
    }

    /// Whether the first pull is not finished by [`Store::sync_adopt`] yet.
    pub fn sync_adopting(&mut self) -> Result<bool, StoreError> {
        self.read(adopting)
    }

    /// Received events that wait for something that is not here.
    pub fn sync_waiting_in(&mut self) -> Result<u32, StoreError> {
        self.read(waiting_in)
    }
}

pub(super) fn peers(c: &Connection) -> Result<Vec<Peer>, StoreError> {
    let mut st = c.prepare("SELECT device, seq, last_key, code FROM sync_peer ORDER BY device")?;
    Ok(st
        .query_map([], |r| {
            Ok(Peer {
                device: r.get(0)?,
                seq: r.get::<_, i64>(1)?.unsigned_abs(),
                last_key: r.get(2)?,
                code: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn waiting_in(c: &Connection) -> Result<u32, StoreError> {
    let mut n: u32 = c.query_row("SELECT count(*) FROM sync_pending", [], |r| r.get(0))?;
    for id in ids(c, WAITING_TOPICS, [])? {
        if let Life::Alive(floor) = life(c, &id)? {
            n += c.query_row(
                "SELECT count(*) FROM sync_trash WHERE thread_id=?1
                   AND coalesce(json_extract(event_json,'$.order'), json_extract(event_json,'$.hlc'))>?2",
                [&id, &floor],
                |r| r.get::<_, u32>(0),
            )?;
        }
    }
    Ok(n)
}

/// Reads the plaintext of a batch or snapshot: a later version is told from damage.
pub fn parse_plain<T: serde::de::DeserializeOwned>(plain: &[u8]) -> Result<T, StoreError> {
    let v: Value = serde_json::from_slice(plain).map_err(|_| bad("is not JSON"))?;
    match v["v"].as_u64() {
        Some(n) if n > u64::from(BATCH_VERSION) => Err(StoreError::NewerBackup {
            found: u32::try_from(n).unwrap_or(u32::MAX),
            supported: BATCH_VERSION,
        }),
        _ => serde_json::from_value(v).map_err(|_| bad("does not have the known form")),
    }
}
