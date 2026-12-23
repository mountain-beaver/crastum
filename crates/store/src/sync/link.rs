//! What the host remembers about its bucket between starts (docs/sync.md, "Cycle"): the
//! address, the vault, and when a snapshot is due. Never a credential.

use rusqlite::Connection;

use super::apply::{items, peers};
use super::*;

/// Batches in the bucket after the last known snapshot that make a new one worth writing.
pub const SNAPSHOT_EVERY: i64 = 500;
/// After a snapshot could not be written: this many more batches before the next attempt.
const SNAPSHOT_RETRY: i64 = 50;

/// The bucket this database is connected to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// Address of the storage.
    pub endpoint: String,
    /// Bucket.
    pub bucket: String,
    /// Region.
    pub region: String,
    /// The vault found there.
    pub vault_id: String,
    /// Name of the entry in the OS keyring; the entry itself is not here.
    pub secret_id: String,
    /// Whether the learner asked to keep the access in the OS keyring.
    pub remember: bool,
}

fn link(c: &Connection) -> Result<Option<Link>, StoreError> {
    meta(c, "link")?
        .map(|t| serde_json::from_str(&t).map_err(|_| corrupt("the sync address is damaged")))
        .transpose()
}

fn is_connected(c: &Connection) -> Result<bool, StoreError> {
    Ok(meta(c, "connected")?.as_deref() == Some("1"))
}

/// All batches this device sent or read.
fn batches(c: &Connection) -> Result<i64, StoreError> {
    let read: i64 = c.query_row("SELECT coalesce(sum(seq),0) FROM sync_peer", [], |r| {
        r.get(0)
    })?;
    Ok(read + meta_num(c, "sent_seq")?)
}

pub(super) fn snapshot_known(c: &Connection, rev: u64, total: i64) -> Result<(), StoreError> {
    set_meta(c, "snap_rev", &rev.to_string())?;
    set_meta(c, "snap_total", &total.to_string())
}

/// The bucket holds nothing of what this database knows: everything is sent again, and no
/// other device has been read there. What waits in `sync_pending` came from the earlier
/// bucket and travels only in a snapshot, so one is due at once.
fn new_vault(c: &Connection, now: UtcMillis) -> Result<(), StoreError> {
    c.execute_batch(
        "DELETE FROM sync_sealed; DELETE FROM sync_peer;
         DELETE FROM sync_meta WHERE key IN('seq','last_ts','sent_key','sent_seq','synced_utc');",
    )?;
    for (kind, id, field) in items(c)? {
        c.execute(
            "INSERT OR IGNORE INTO sync_outbox(kind,id,field,marked_utc) VALUES(?1,?2,?3,?4)",
            params![kind, id, field, now.0],
        )?;
    }
    snapshot_known(c, 0, -SNAPSHOT_EVERY)
}

impl Store {
    /// The bucket of the last connection and whether it is still connected.
    pub fn sync_link(&mut self) -> Result<Option<(Link, bool)>, StoreError> {
        self.read(|c| {
            let connected = is_connected(c)?;
            Ok(link(c)?.map(|l| (l, connected)))
        })
    }

    /// A copy of the database in `backups/`, made before the first pull from a vault.
    pub fn sync_safety_copy(&mut self, now: UtcMillis) -> Result<(), StoreError> {
        self.safety_copy("before-sync", now).map(drop)
    }

    /// Connects to `to`. `device` is a fresh id; it is taken when this database starts to
    /// sync, continues after a replace restore, or moves to another vault.
    pub fn sync_connect(
        &mut self,
        to: &Link,
        device: &str,
        now: UtcMillis,
    ) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            let same = link(w)?.is_some_and(|l| l.vault_id == to.vault_id);
            if meta(w, "paused")?.as_deref() == Some("1") {
                resume(w, device, now)?;
            } else if !journal_on(w)? {
                start(w, device, now)?;
            } else if !same {
                new_vault(w, now)?;
                start(w, device, now)?;
            }
            let text = serde_json::to_string(to).map_err(|_| StoreError::WriteFailed)?;
            set_meta(w, "link", &text)?;
            set_meta(w, "connected", "1")
        })
    }

    /// The learner disconnected. The address stays for the form, the journal goes on.
    pub fn sync_disconnected(&mut self, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            set_meta(w, "connected", "0")
        })
    }

    /// Nothing is in the OS keyring for this database any more.
    pub fn sync_forgotten(&mut self, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            if let Some(l) = link(w)? {
                let l = Link {
                    remember: false,
                    ..l
                };
                let text = serde_json::to_string(&l).map_err(|_| StoreError::WriteFailed)?;
                set_meta(w, "link", &text)?;
            }
            Ok(())
        })
    }

    /// Entries of the OS keyring that are not used any more but could not be deleted yet.
    pub fn sync_secrets_left(&mut self) -> Result<Vec<String>, StoreError> {
        self.read(|c| {
            meta(c, "secrets_left")?.map_or_else(
                || Ok(Vec::new()),
                |t| serde_json::from_str(&t).map_err(|_| corrupt("a sync list is damaged")),
            )
        })
    }

    /// See [`Store::sync_secrets_left`].
    pub fn sync_set_secrets_left(
        &mut self,
        names: &[String],
        now: UtcMillis,
    ) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            let text = serde_json::to_string(names).map_err(|_| StoreError::WriteFailed)?;
            set_meta(w, "secrets_left", &text)
        })
    }

    /// Object name of a sealed batch whose upload is not confirmed.
    pub fn sync_sealed_key(&mut self) -> Result<Option<String>, StoreError> {
        self.read(|c| {
            Ok(c.query_row(
                "SELECT object_key FROM sync_sealed ORDER BY seq LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
        })
    }

    /// A run of the cycle reached its end.
    pub fn sync_finished(&mut self, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            set_meta(w, "synced_utc", &now.0.to_string())
        })
    }

    /// When a run last reached its end.
    pub fn sync_last_finished(&mut self) -> Result<Option<i64>, StoreError> {
        self.read(|c| Ok(Some(meta_num(c, "synced_utc")?).filter(|t| *t > 0)))
    }

    /// Whether enough batches were added since the last snapshot, and everything of this
    /// device is in the bucket and nothing of another device stopped.
    pub fn sync_snapshot_due(&mut self) -> Result<bool, StoreError> {
        self.read(|c| {
            let unsent: i64 = c.query_row(
                "SELECT (SELECT count(*) FROM sync_outbox)+(SELECT count(*) FROM sync_sealed)",
                [],
                |r| r.get(0),
            )?;
            let whole = unsent == 0 && peers(c)?.iter().all(|p| p.code.is_none());
            Ok(whole && batches(c)? - meta_num(c, "snap_total")? >= SNAPSHOT_EVERY)
        })
    }

    /// The newest snapshot this device wrote, read or saw.
    pub fn sync_snapshot_rev(&mut self) -> Result<u64, StoreError> {
        self.read(|c| Ok(meta_num(c, "snap_rev")?.unsigned_abs()))
    }

    /// The bucket has snapshot `rev`, which counts as holding everything known here now.
    pub fn sync_snapshot_seen(&mut self, rev: u64, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            snapshot_known(w, rev, batches(w)?)
        })
    }

    /// A snapshot could not be written: tried again after some more batches.
    pub fn sync_snapshot_failed(&mut self, now: UtcMillis) -> Result<(), StoreError> {
        self.write(now, |w| {
            w.quiet();
            let total = batches(w)? - SNAPSHOT_EVERY + SNAPSHOT_RETRY;
            set_meta(w, "snap_total", &total.to_string())
        })
    }

    /// Whether a write since the last call left something worth sending soon: more than the
    /// activity of a topic or a reply that is still arriving.
    pub fn sync_take_unsent(&mut self) -> bool {
        std::mem::take(&mut self.unsent)
    }
}

/// Whether the transaction at `now` put something into the outbox that should not wait.
pub(crate) fn unsent_since(c: &Connection, now: UtcMillis) -> Result<bool, StoreError> {
    Ok(c.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_outbox o WHERE marked_utc=?1 AND field NOT LIKE 'act:%'
           AND NOT (kind='message' AND EXISTS(SELECT 1 FROM message m WHERE m.id=o.id AND m.status='interrupted')))",
        [now.0],
        |r| r.get(0),
    )?)
}
