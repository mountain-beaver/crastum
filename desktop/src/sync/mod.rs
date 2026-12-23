//! The background sync (docs/sync.md): the connection in memory, the worker that runs the
//! cycle, and the status the page shows. Without a connected bucket nothing here makes a
//! request; the keyring is opened when the page asks whether there is one.

pub mod commands;
mod cycle;
mod secrets;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use atlas_store::Store;
use atlas_store::sync::{Applied, Link};
use atlas_sync::crypto::{VaultKey, random_id};
use atlas_sync::s3::Bucket;
use serde::Serialize;

use crate::commands::CommandError;
use crate::store::{AppStore, now};
use crate::tutor::keyring::{KeyringBackend, KeyringSlot, KeyringStore};
use cycle::{Run, Stop};

/// When the worker runs.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// After a write.
    pub write: Duration,
    /// Between two runs without any other reason.
    pub every: Duration,
    /// After a run that left a message still arriving (longer than `REPLY_QUIET_MS`).
    pub quiet: Duration,
    /// Shortest time between a run and one because the window got the focus.
    pub focus: Duration,
    /// First pause after a failure; doubles up to `retry_max`.
    pub retry: Duration,
    /// Longest pause after failures.
    pub retry_max: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Pace {
            write: Duration::from_millis(2500),
            every: Duration::from_secs(5 * 60),
            quiet: Duration::from_secs(32),
            focus: Duration::from_secs(15),
            retry: Duration::from_secs(5),
            retry_max: Duration::from_secs(15 * 60),
        }
    }
}

/// `sync_status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncStatus {
    /// `off`, `idle`, `syncing`, `waiting`, `attention` or `paused_restore`.
    pub state: &'static str,
    /// Why it waits or needs attention.
    pub code: Option<&'static str>,
    /// When everything was last exchanged.
    pub last_synced_utc: Option<i64>,
    /// Changes of this computer not in the bucket yet.
    pub waiting_out: u32,
    /// Received changes that wait for something.
    pub waiting_in: u32,
    /// Devices whose objects can not be read further.
    pub stopped: Vec<StoppedDevice>,
}

/// A device whose reading stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StoppedDevice {
    /// Its id.
    pub device: String,
    /// Why.
    pub code: String,
}

/// What the page is told. No learner text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum Notice {
    /// The status changed.
    Status(SyncStatus),
    /// Data changed under the page.
    Applied {
        /// Which data.
        #[serde(flatten)]
        applied: Applied,
        /// The first exchange ended: anything may have changed.
        all: bool,
    },
}

/// One connection. Replaced as a whole; a run that holds an older one is refused by its
/// next step.
struct Live {
    bucket: Bucket,
    key: VaultKey,
    vault_id: String,
    /// One run at a time.
    running: Mutex<()>,
}

/// How the last run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    /// Tried again by itself.
    Waiting(&'static str),
    /// Waits for the learner.
    Attention(&'static str),
}

#[derive(Debug)]
struct Board {
    phase: Phase,
    syncing: bool,
    failures: u32,
    due: Option<Instant>,
    /// When the last run ended.
    ended: Option<Instant>,
    /// The connection of the last session was looked up.
    loaded: bool,
}

type Watcher = Box<dyn Fn(Notice) + Send + Sync>;

struct Shared {
    live: Mutex<Option<Arc<Live>>>,
    board: Mutex<Board>,
    wake: Condvar,
    /// Connecting and disconnecting, one after another.
    changing: Mutex<()>,
    watcher: Mutex<Option<Watcher>>,
    waiting_tried: AtomicBool,
    backend: KeyringBackend,
    keyring: KeyringSlot,
    pace: Pace,
}

/// Managed state.
#[derive(Clone)]
pub struct SyncState {
    store: AppStore,
    shared: Arc<Shared>,
}

impl std::fmt::Debug for SyncState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SyncState")
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether only the learner can end this failure.
fn needs_learner(code: &str) -> bool {
    matches!(
        code,
        "needs_credentials"
            | "access_denied"
            | "bucket_missing"
            | "wrong_passphrase"
            | "other_vault"
            | "newer_format"
            | "corrupt_object"
    )
}

impl SyncState {
    /// The sync of `store`. Nothing happens before [`SyncState::start`] or a command.
    pub fn new(store: AppStore, backend: KeyringBackend, pace: Pace) -> SyncState {
        let state = SyncState {
            store: store.clone(),
            shared: Arc::new(Shared {
                live: Mutex::new(None),
                board: Mutex::new(Board {
                    phase: Phase::Idle,
                    syncing: false,
                    failures: 0,
                    due: None,
                    ended: None,
                    loaded: false,
                }),
                wake: Condvar::new(),
                changing: Mutex::new(()),
                watcher: Mutex::new(None),
                waiting_tried: AtomicBool::new(false),
                backend,
                keyring: KeyringSlot::default(),
                pace,
            }),
        };
        let weak = Arc::downgrade(&state.shared);
        store.on_unsent(move || {
            if let Some(shared) = weak.upgrade() {
                shared.written();
            }
        });
        state
    }

    /// Starts the worker: it looks up the last connection, then runs the cycle when due.
    pub fn start(&self) {
        let me = self.clone();
        std::thread::spawn(move || me.work());
    }

    fn work(&self) {
        loop {
            if !lock(&self.shared.board).loaded && self.load().is_err() {
                // The database is not open: nothing to sync, and no reason to hurry.
                std::thread::sleep(self.shared.pace.retry);
                continue;
            }
            let mut board = lock(&self.shared.board);
            loop {
                board = match board
                    .due
                    .map(|t| t.saturating_duration_since(Instant::now()))
                {
                    Some(Duration::ZERO) => break,
                    Some(wait) => {
                        self.shared
                            .wake
                            .wait_timeout(board, wait)
                            .unwrap_or_else(PoisonError::into_inner)
                            .0
                    }
                    None => self
                        .shared
                        .wake
                        .wait(board)
                        .unwrap_or_else(PoisonError::into_inner),
                };
            }
            board.due = None;
            drop(board);
            self.run();
        }
    }

    fn keyring(&self) -> Option<&KeyringStore> {
        self.shared.keyring.get(&self.shared.backend)
    }

    /// Takes the connection of the last session from the keyring, if the learner keeps it
    /// there.
    fn load(&self) -> Result<(), CommandError> {
        let _one = lock(&self.shared.changing);
        self.load_held()
    }

    fn load_held(&self) -> Result<(), CommandError> {
        if self.live().is_some() {
            return Ok(());
        }
        let link = self.store.with(Store::sync_link)?;
        if let Some((link, true)) = link {
            let live = link
                .remember
                .then(|| secrets::read(self.keyring()?, &link))
                .flatten();
            match live {
                Some(live) => self.replace(Some(live)),
                None => {
                    lock(&self.shared.board).phase = Phase::Attention("needs_credentials");
                    self.changed();
                }
            }
        }
        lock(&self.shared.board).loaded = true;
        Ok(())
    }

    fn live(&self) -> Option<Arc<Live>> {
        lock(&self.shared.live).clone()
    }

    fn is_live(&self, live: &Live) -> bool {
        lock(&self.shared.live)
            .as_deref()
            .is_some_and(|l| std::ptr::eq(l, live))
    }

    /// Puts a connection in place (or none) and forgets how the earlier one did.
    fn replace(&self, live: Option<Live>) {
        let due = live.is_some().then(Instant::now);
        *lock(&self.shared.live) = live.map(Arc::new);
        *lock(&self.shared.board) = Board {
            phase: Phase::Idle,
            syncing: false,
            failures: 0,
            due,
            ended: None,
            loaded: true,
        };
        self.shared.wake.notify_all();
    }

    fn waiting_tried(&self) -> bool {
        self.shared.waiting_tried.swap(true, Ordering::SeqCst)
    }

    /// The window got the focus: another computer may have written meanwhile, or the
    /// connection may be back.
    pub fn focused(&self) {
        let mut board = lock(&self.shared.board);
        if lock(&self.shared.live).is_some() && !matches!(board.phase, Phase::Attention(_)) {
            // Switching between windows must not become a stream of requests.
            let soon = board.ended.map(|t| t + self.shared.pace.focus);
            let at = soon.map_or_else(Instant::now, |t| t.max(Instant::now()));
            board.due = Some(board.due.map_or(at, |t| t.min(at)));
            self.shared.wake.notify_all();
        }
    }

    /// One run of the cycle, after the one that is going on. Never on the event loop.
    pub(crate) fn run(&self) {
        let Some(live) = self.live() else { return };
        let _one = lock(&live.running);
        if !self.is_live(&live) || self.store.with(Store::sync_paused).unwrap_or(false) {
            return self.changed();
        }
        lock(&self.shared.board).syncing = true;
        self.changed();
        let mut run = Run::new(self, &live);
        let ended = run.run();
        let (applied, all) = (std::mem::take(&mut run.applied), run.adopted);
        let waiting = self.store.with(Store::sync_waiting_out).unwrap_or(0);
        self.ended(&live, ended, waiting);
        if all || applied != Applied::default() {
            self.tell(Notice::Applied { applied, all });
        }
        self.changed();
    }

    fn ended(&self, live: &Live, ended: Result<(), Stop>, waiting: u32) {
        let mut board = lock(&self.shared.board);
        if !self.is_live(live) {
            return;
        }
        board.syncing = false;
        board.ended = Some(Instant::now());
        let pace = &self.shared.pace;
        match ended {
            Ok(()) => {
                board.phase = Phase::Idle;
                board.failures = 0;
                let next = if waiting > 0 { pace.quiet } else { pace.every };
                let next = Instant::now() + next;
                // A write during the run already asked for an earlier one.
                board.due = Some(board.due.map_or(next, |t| t.min(next)));
            }
            Err(Stop::Cancelled) => board.due = None,
            Err(stop) => {
                let code = match stop {
                    Stop::Code(code) => code,
                    _ => "unexpected",
                };
                crate::log::event("sync", &[("error", code.into())]);
                if needs_learner(code) {
                    board.phase = Phase::Attention(code);
                    board.due = None;
                } else {
                    board.phase = Phase::Waiting(code);
                    board.due = Some(Instant::now() + backoff(pace, board.failures));
                    board.failures += 1;
                }
            }
        }
    }

    /// The learner asked: runs now, also after a failure only they can end, and goes on
    /// after a restore.
    pub fn sync_now(&self) -> Result<SyncStatus, CommandError> {
        {
            let _one = lock(&self.shared.changing);
            self.load_held()?;
            if let Some(live) = self.live()
                && self.store.with(Store::sync_paused)?
            {
                // A run the restore interrupted must be over: what it knows of the bucket and
                // of this database is from before.
                let _over = lock(&live.running);
                let device = random_id().map_err(|_| CommandError::internal())?;
                self.store.with(|s| s.sync_resume(&device, now()))?;
            }
        }
        self.run();
        self.status()
    }

    /// The status, read from the store and the last run.
    pub fn status(&self) -> Result<SyncStatus, CommandError> {
        let (link, paused, last, out, waiting_in, peers) = self.store.with(|s| {
            Ok((
                s.sync_link()?,
                s.sync_paused()?,
                s.sync_last_finished()?,
                s.sync_waiting_out()?,
                s.sync_waiting_in()?,
                s.sync_peers()?,
            ))
        })?;
        if !link.is_some_and(|(_, connected)| connected) {
            return Ok(SyncStatus {
                state: "off",
                code: None,
                last_synced_utc: last,
                waiting_out: 0,
                waiting_in: 0,
                stopped: Vec::new(),
            });
        }
        let board = lock(&self.shared.board);
        let (state, code) = match board.phase {
            _ if paused => match board.phase {
                // To go on, the learner has to enter the access first.
                Phase::Attention(code) => ("paused_restore", Some(code)),
                _ => ("paused_restore", None),
            },
            _ if board.syncing => ("syncing", None),
            Phase::Idle => ("idle", None),
            Phase::Waiting(code) => ("waiting", Some(code)),
            Phase::Attention(code) => ("attention", Some(code)),
        };
        Ok(SyncStatus {
            state,
            code,
            last_synced_utc: last,
            waiting_out: out,
            waiting_in,
            stopped: peers
                .into_iter()
                .filter_map(|p| {
                    let device = p.device;
                    p.code.map(|code| StoppedDevice { device, code })
                })
                .collect(),
        })
    }

    /// Tells the page the status as it is now.
    pub fn changed(&self) {
        if let Ok(status) = self.status() {
            self.tell(Notice::Status(status));
        }
    }

    /// Who is told about changes from now on (one page; a reload replaces it).
    pub fn watch(&self, watcher: impl Fn(Notice) + Send + Sync + 'static) {
        *lock(&self.shared.watcher) = Some(Box::new(watcher));
        self.changed();
    }

    fn tell(&self, notice: Notice) {
        if let Some(watcher) = &*lock(&self.shared.watcher) {
            watcher(notice);
        }
    }

    /// Connects: the access works and the passphrase is right. `live` starts to sync.
    fn connect(&self, live: Live, link: Link, stored: secrets::Stored) -> Result<(), CommandError> {
        let before = self.store.with(|s| {
            let before = s.sync_link()?.map(|(l, _)| l);
            // The learner enters the access again after a restart too: only a vault this
            // database does not know yet is worth a copy.
            if before.as_ref().is_none_or(|l| l.vault_id != link.vault_id) {
                s.sync_safety_copy(now())?;
            }
            Ok(before)
        })?;
        let mut link = link;
        link.remember = link.remember
            && self
                .keyring()
                .is_some_and(|k| secrets::write(k, &link.secret_id, &stored).is_ok());
        let device = random_id().map_err(|_| CommandError::internal())?;
        // A run over the old connection must not write into the state of the new one: from
        // here on its next step is refused.
        let old = lock(&self.shared.live).take();
        if let Err(e) = self.store.with(|s| s.sync_connect(&link, &device, now())) {
            if link.remember
                && let Some(k) = self.keyring()
            {
                let _ = secrets::remove(k, &link.secret_id);
            }
            *lock(&self.shared.live) = old;
            lock(&self.shared.board).due = Some(Instant::now());
            self.shared.wake.notify_all();
            return Err(e);
        }
        self.replace(Some(live));
        // What can not be deleted now is tried again with the next connection or disconnect.
        let old = before.filter(|l| l.remember && l.secret_id != link.secret_id);
        let _ = self.forget(old.map(|l| l.secret_id));
        Ok(())
    }

    /// Deletes an entry of the keyring and those an earlier attempt left. Says whether none
    /// is left.
    fn forget(&self, secret_id: Option<String>) -> Result<bool, CommandError> {
        let mut names = self.store.with(Store::sync_secrets_left)?;
        names.extend(secret_id);
        if names.is_empty() {
            return Ok(true);
        }
        names.retain(|id| {
            self.keyring()
                .is_none_or(|k| secrets::remove(k, id).is_err())
        });
        self.store
            .with(|s| s.sync_set_secrets_left(&names, now()))?;
        Ok(names.is_empty())
    }

    /// Forgets the access and stops; the data here and in the bucket stays.
    pub fn disconnect(&self) -> Result<SyncStatus, CommandError> {
        let _one = lock(&self.shared.changing);
        let link = self.store.with(|s| {
            s.sync_disconnected(now())?;
            s.sync_link()
        })?;
        self.replace(None);
        let kept = link.filter(|(l, _)| l.remember).map(|(l, _)| l.secret_id);
        let gone = self.forget(kept)?;
        self.store.with(|s| s.sync_forgotten(now()))?;
        self.changed();
        if !gone {
            return Err(commands::refused("keyring_failed", true));
        }
        self.status()
    }
}

impl Shared {
    /// A write left something to send.
    fn written(&self) {
        let mut board = lock(&self.board);
        if board.phase == Phase::Idle && lock(&self.live).is_some() {
            let at = Instant::now() + self.pace.write;
            board.due = Some(board.due.map_or(at, |t| t.min(at)));
            self.wake.notify_all();
        }
    }
}

/// 5 s, 10 s, 20 s... up to 15 minutes, each up to a quarter longer, so that computers
/// that failed together do not come back together.
fn backoff(pace: &Pace, failures: u32) -> Duration {
    let pause = pace
        .retry
        .saturating_mul(2u32.saturating_pow(failures))
        .min(pace.retry_max);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    pause + pause.mul_f64(f64::from(nanos) / 4e9)
}
