//! One run of the cycle (docs/sync.md, "Cycle"): check the header, pull, adopt, push,
//! snapshot. Runs on a worker thread; the store is locked for single steps only, never
//! during a request. Every step first checks that the learner has not disconnected or
//! restored a backup meanwhile.

use std::collections::BTreeMap;

use atlas_store::sync::{Applied, Batch, Peer, Snapshot, parse_plain, valid_device};
use atlas_store::{Store, StoreError};
use atlas_sync::crypto::{HEADER_NAME, SealError, VaultHeader, check_key, open, random_id, seal};
use atlas_sync::names::{parse_batch_key, parse_snapshot_key, snapshot_key};
use atlas_sync::s3::{PutOutcome, S3Error};
use serde::de::DeserializeOwned;

use super::{Live, SyncState};
use crate::store::now;

const MAX_HEADER: usize = 16 * 1024;
/// A batch holds at most 4 MiB, or one larger event.
const MAX_BATCH: usize = 64 * 1024 * 1024;
const MAX_SNAPSHOT: usize = 256 * 1024 * 1024;
/// How many snapshots are tried, newest first, before a new device reads every batch.
const SNAPSHOT_TRIES: usize = 3;
/// How often a run starts over because this database turned out to be a copy.
const RESTARTS: usize = 3;

/// Why a run ended early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    /// A code of docs/sync.md, "Failures".
    Code(&'static str),
    /// Disconnected, connected anew, or paused by a restore.
    Cancelled,
    /// This database continues as another device: read and send again.
    Again,
}

impl From<S3Error> for Stop {
    fn from(e: S3Error) -> Stop {
        Stop::Code(e.code())
    }
}

impl From<SealError> for Stop {
    fn from(e: SealError) -> Stop {
        Stop::Code(e.code())
    }
}

/// Runs a request to its end on this worker thread.
pub(super) fn net<T>(request: impl Future<Output = Result<T, S3Error>>) -> Result<T, S3Error> {
    tauri::async_runtime::block_on(request)
}

/// The header of the bucket; `None` when there is none.
pub(super) fn read_header(live: &atlas_sync::s3::Bucket) -> Result<Option<VaultHeader>, Stop> {
    match net(live.get(HEADER_NAME, MAX_HEADER)) {
        Ok(None) => Ok(None),
        Ok(Some(bytes)) => Ok(Some(VaultHeader::parse(&bytes)?)),
        Err(S3Error::TooLarge) => Err(SealError::Corrupt.into()),
        Err(e) => Err(e.into()),
    }
}

/// Why a stored object can not be used; the rest of the run goes on.
type Refused = &'static str;

pub(super) struct Run<'a> {
    state: &'a SyncState,
    live: &'a Live,
    /// What changed so far, also when the run fails later.
    pub(super) applied: Applied,
    /// Everything on screen may have changed.
    pub(super) adopted: bool,
}

impl<'a> Run<'a> {
    pub(super) fn new(state: &'a SyncState, live: &'a Live) -> Run<'a> {
        Run {
            state,
            live,
            applied: Applied::default(),
            adopted: false,
        }
    }

    pub(super) fn run(&mut self) -> Result<(), Stop> {
        let header = read_header(&self.live.bucket)?.ok_or(Stop::Code("other_vault"))?;
        if header.vault_id != self.live.vault_id {
            return Err(Stop::Code("other_vault"));
        }
        check_key(&header, &self.live.key)?;
        if !self.state.waiting_tried() {
            let applied = self.step(|s| s.sync_retry_waiting(now()))?;
            self.add(applied);
        }
        for _ in 0..RESTARTS {
            match self.exchange() {
                Err(Stop::Again) => {}
                Ok(()) => {
                    self.step(|s| s.sync_finished(now()))?;
                    return Ok(());
                }
                stop => return stop,
            }
        }
        Err(Stop::Code("unexpected"))
    }

    fn exchange(&mut self) -> Result<(), Stop> {
        self.pull()?;
        if self.step(Store::sync_adopting)? {
            self.step(|s| s.sync_adopt(false, now()))?;
            self.adopted = true;
        }
        self.push()?;
        self.snapshot()
    }

    /// One store call, refused once this connection is not the learner's any more. Both
    /// are checked under the store's lock, as disconnecting and restoring hold it too.
    fn step<T>(&self, f: impl FnOnce(&mut Store) -> Result<T, StoreError>) -> Result<T, Stop> {
        self.state
            .store
            .with(|s| {
                if !self.state.is_live(self.live) || s.sync_paused()? {
                    return Ok(None);
                }
                f(s).map(Some)
            })
            .map_err(|_| Stop::Code("store"))?
            .ok_or(Stop::Cancelled)
    }

    fn add(&mut self, more: Applied) {
        self.applied.threads.extend(more.threads);
        self.applied.notes.extend(more.notes);
        self.applied.reviews |= more.reviews;
        self.applied.settings |= more.settings;
    }

    fn position(&self) -> Result<Peer, Stop> {
        self.step(Store::sync_position)?.ok_or(Stop::Code("store"))
    }

    /// Whether the bucket holds batches under this device's name that this database did not
    /// write: the file was copied or rolled back. `mine` is the batch being sent.
    fn copied(&self, me: &Peer, mine: Option<&str>) -> Result<bool, Stop> {
        let names = self.names_after(me)?;
        Ok(names.iter().any(|n| Some(n.as_str()) != mine))
    }

    /// The batches of a device after the last known one, in order.
    fn names_after(&self, of: &Peer) -> Result<Vec<String>, Stop> {
        let after = Some(of.last_key.as_str()).filter(|k| !k.is_empty());
        let prefix = format!("ops/{}/", of.device);
        let mut names = net(self.live.bucket.list(&prefix, after))?;
        names.retain(|n| parse_batch_key(n).is_some_and(|b| b.device == of.device));
        // A server that ignores `start-after` must not send us back to the beginning.
        names.retain(|n| *n > of.last_key);
        names.sort_unstable();
        Ok(names)
    }

    /// Goes on under a new name; the old one is read like any other device.
    fn rename(&self) -> Result<Stop, Stop> {
        let device = random_id()?;
        self.step(|s| s.sync_journal_start(&device, now()))?;
        Ok(Stop::Again)
    }

    fn pull(&mut self) -> Result<(), Stop> {
        let me = self.position()?;
        if me.seq == 0 && self.step(Store::sync_peers)?.is_empty() {
            self.start_from_snapshot()?;
        }
        let sealed = self.step(Store::sync_sealed_key)?;
        if self.copied(&me, sealed.as_deref())? {
            return Err(self.rename()?);
        }
        let known: BTreeMap<String, Peer> = self
            .step(Store::sync_peers)?
            .into_iter()
            .map(|p| (p.device.clone(), p))
            .collect();
        for dir in net(self.live.bucket.list_dirs("ops/"))? {
            let name = dir.strip_prefix("ops/").and_then(|d| d.strip_suffix('/'));
            let Some(device) = name.filter(|d| valid_device(d) && *d != me.device) else {
                continue;
            };
            let peer = known.get(device).cloned().unwrap_or_else(|| Peer {
                device: device.to_owned(),
                seq: 0,
                last_key: String::new(),
                code: None,
            });
            self.read_device(peer)?;
        }
        Ok(())
    }

    /// Applies what one device wrote, up to the first object that can not be used: its
    /// later events may depend on it. The other devices go on.
    fn read_device(&mut self, mut peer: Peer) -> Result<(), Stop> {
        let mut code = None;
        for name in self.names_after(&peer)? {
            let Some(batch) = parse_batch_key(&name) else {
                continue;
            };
            if batch.seq < peer.seq {
                continue;
            }
            if batch.seq > peer.seq + 1 {
                code = Some("missing_object");
                break;
            }
            let applied = match self.fetch::<Batch>(&name, MAX_BATCH)? {
                Ok(b) => {
                    self.apply(|s| s.sync_apply_batch(&peer.device, batch.seq, &name, b, now()))?
                }
                Err(code) => Err(code),
            };
            match applied {
                Ok(applied) => {
                    self.add(applied);
                    peer.seq = batch.seq;
                    peer.code = None;
                }
                Err(refused) => {
                    code = Some(refused);
                    break;
                }
            }
        }
        if peer.code.as_deref() != code {
            self.step(|s| s.sync_peer_code(&peer.device, code, now()))?;
        }
        Ok(())
    }

    /// Downloads, opens and reads one object. A failing connection ends the run; an object
    /// that is damaged, foreign or too new is only refused.
    fn fetch<T: DeserializeOwned>(
        &self,
        name: &str,
        max: usize,
    ) -> Result<Result<T, Refused>, Stop> {
        let sealed = match net(self.live.bucket.get(name, max)) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Ok(Err("missing_object")),
            Err(S3Error::TooLarge) => return Ok(Err("too_large")),
            Err(e) => return Err(e.into()),
        };
        let plain = match open(&self.live.key, &self.live.vault_id, name, &sealed) {
            Ok(plain) => plain,
            Err(e) => return Ok(Err(e.code())),
        };
        Ok(parse_plain(&plain).map_err(|e| refusal(&e).unwrap_or("corrupt_object")))
    }

    /// Applies an object: what is wrong with it is told from a failure of the store.
    fn apply(
        &self,
        f: impl FnOnce(&mut Store) -> Result<Applied, StoreError>,
    ) -> Result<Result<Applied, Refused>, Stop> {
        self.step(|s| match f(s) {
            Ok(applied) => Ok(Ok(applied)),
            Err(e) => refusal(&e).map(Err).ok_or(e),
        })
    }

    fn start_from_snapshot(&mut self) -> Result<(), Stop> {
        let mut names = net(self.live.bucket.list("snapshots/", None))?;
        names.retain(|n| parse_snapshot_key(n).is_some());
        names.sort_unstable();
        for name in names.iter().rev().take(SNAPSHOT_TRIES) {
            let snapshot = match self.fetch::<Snapshot>(name, MAX_SNAPSHOT) {
                Ok(Ok(snapshot)) => snapshot,
                // Also when the download failed: it is large, the batches are small and each
                // of them stays read. Without a connection the next request ends the run.
                Ok(Err(_)) | Err(Stop::Code(_)) => continue,
                Err(stop) => return Err(stop),
            };
            if Some(snapshot.rev) != parse_snapshot_key(name) {
                continue;
            }
            if let Ok(applied) = self.apply(|s| s.sync_apply_snapshot(snapshot, now()))? {
                self.add(applied);
                return Ok(());
            }
        }
        Ok(())
    }

    fn push(&mut self) -> Result<(), Stop> {
        let mut me = self.position()?;
        loop {
            let (key, vault) = (&self.live.key, &self.live.vault_id);
            let batch = self.step(|s| {
                s.sync_next_batch(now(), |name, plain| {
                    seal(key, vault, name, plain).map_err(|_| StoreError::WriteFailed)
                })
            })?;
            let Some(batch) = batch else {
                return Ok(());
            };
            if net(self.live.bucket.put_new(&batch.key, &batch.bytes))? == PutOutcome::Exists {
                // Ours if an earlier answer was lost; a copy of this database if not.
                match net(self.live.bucket.get(&batch.key, batch.bytes.len())) {
                    Ok(Some(there)) if there == batch.bytes => {}
                    Ok(Some(_)) | Err(S3Error::TooLarge) => return Err(self.rename()?),
                    Ok(None) => return Err(Stop::Code("server")),
                    Err(e) => return Err(e.into()),
                }
            }
            // Two copies may have written the same number at once under two names. The later
            // one sees both here, does not confirm its own and sends everything again.
            if self.copied(&me, Some(&batch.key))? {
                return Err(self.rename()?);
            }
            self.step(|s| s.sync_batch_sent(batch.seq, now()))?;
            me.last_key = batch.key;
        }
    }

    /// Writes a snapshot when one is due. It only makes a later first connection faster, so
    /// a failure is not a failure of the run.
    fn snapshot(&mut self) -> Result<(), Stop> {
        if !self.step(Store::sync_snapshot_due)? {
            return Ok(());
        }
        match self.write_snapshot() {
            Ok(rev) => self.step(|s| s.sync_snapshot_seen(rev, now())),
            Err(Stop::Cancelled) => Err(Stop::Cancelled),
            Err(_) => self.step(|s| s.sync_snapshot_failed(now())),
        }
    }

    fn write_snapshot(&self) -> Result<u64, Stop> {
        let known = self.step(Store::sync_snapshot_rev)?;
        let newer = net(self
            .live
            .bucket
            .list("snapshots/", Some(&snapshot_key(known))))?;
        if let Some(rev) = newer.iter().filter_map(|n| parse_snapshot_key(n)).max()
            && rev > known
        {
            return Ok(rev);
        }
        let rev = known + 1;
        let snapshot = self.step(|s| s.sync_snapshot(rev))?;
        let plain = serde_json::to_vec(&snapshot).map_err(|_| Stop::Code("unexpected"))?;
        drop(snapshot);
        let name = snapshot_key(rev);
        let sealed = seal(&self.live.key, &self.live.vault_id, &name, &plain)?;
        if sealed.len() > MAX_SNAPSHOT {
            return Err(Stop::Code("too_large"));
        }
        // "Exists": another device wrote this number in the same moment, which serves as well.
        net(self.live.bucket.put_new(&name, &sealed))?;
        Ok(rev)
    }
}

/// The code for an object the store refused; `None` when the store itself failed.
fn refusal(e: &StoreError) -> Option<Refused> {
    match e {
        StoreError::Invalid { .. } => Some("corrupt_object"),
        StoreError::NewerBackup { .. } => Some("newer_format"),
        StoreError::NotFound { .. } => Some("missing_object"),
        _ => None,
    }
}
