//! The host side of the durable store: where the database lives (D-14), opening it with
//! the built-in packs, one writer behind a lock, the staged restore, and the clock.
//! Every store call runs on a blocking worker thread, never on the event loop.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use atlas_core::model::UtcMillis;
use atlas_core::pack::Pack;
use atlas_store::{Relocation, StagedRestore, Store, StoreError, relocate};

use crate::commands::CommandError;

/// Environment variable that overrides the data directory (tests, portable and disposable
/// profiles). It must be an absolute path.
pub const DATA_DIR_ENV: &str = "CRASTUM_DATA_DIR";
/// The variable's name before the product was renamed (D-107); still works, and
/// [`DATA_DIR_ENV`] wins when both are set.
pub const LEGACY_DATA_DIR_ENV: &str = "ATLAS_DATA_DIR";
/// Folder name under the platform data directory (`~/.local/share/crastum` on Linux).
pub const DATA_DIR_NAME: &str = "crastum";
/// The folder before the product was renamed: read once by [`open_moved`], never changed.
pub const LEGACY_DATA_DIR_NAME: &str = "atlas";

/// The built-in packs, compiled in and registered at every start.
pub const BUILTIN_PACKS: &[&str] = include!("../../packs/builtin.rs");

/// Where the learner's data is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataDir {
    /// The data directory.
    pub dir: PathBuf,
    /// The folder of the earlier product name, whose data is copied over when `dir` has no
    /// database yet. `None` with an override: the learner chose that exact folder.
    pub legacy: Option<PathBuf>,
}

/// The override of the data directory: the current variable, else the earlier one. An
/// empty value counts as not set.
pub fn data_dir_override(
    get: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<std::ffi::OsString> {
    [DATA_DIR_ENV, LEGACY_DATA_DIR_ENV]
        .iter()
        .filter_map(|name| get(name))
        .find(|v| !v.is_empty())
}

/// Picks the data directory: the override when set (absolute only), otherwise the
/// platform data directory joined with `crastum`.
pub fn resolve_data_dir(
    override_dir: Option<std::ffi::OsString>,
    platform_data_dir: Option<PathBuf>,
) -> Result<DataDir, StoreError> {
    match override_dir {
        Some(v) if !v.is_empty() => {
            let dir = PathBuf::from(v);
            if dir.is_absolute() {
                Ok(DataDir { dir, legacy: None })
            } else {
                Err(StoreError::Invalid {
                    field: DATA_DIR_ENV,
                    reason: "must be an absolute path",
                })
            }
        }
        _ => platform_data_dir
            .map(|d| DataDir {
                dir: d.join(DATA_DIR_NAME),
                legacy: Some(d.join(LEGACY_DATA_DIR_NAME)),
            })
            .ok_or(StoreError::Unavailable),
    }
}

/// Creates the data directory, private to the user on Unix.
pub fn ensure_dir(dir: &Path) -> Result<(), StoreError> {
    std::fs::create_dir_all(dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
            StoreError::ReadOnly
        }
        _ => StoreError::Unavailable,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Best effort: an existing folder owned by someone else keeps its mode.
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Current time in UTC milliseconds (moved forward by the debug-only smoke clock).
pub fn now() -> UtcMillis {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0);
    UtcMillis(ms.saturating_add(clock_offset_ms()))
}

/// Debug builds only: `ATLAS_SMOKE_CLOCK_MS` moves the host clock forward (stage 04 review
/// smoke: an answer falls due without waiting days). Release builds always return 0.
pub fn clock_offset_ms() -> i64 {
    #[cfg(debug_assertions)]
    {
        static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
        *OFFSET.get_or_init(|| parse_clock_offset(std::env::var(CLOCK_ENV).ok().as_deref()))
    }
    #[cfg(not(debug_assertions))]
    {
        0
    }
}

/// The smoke clock variable (debug builds only).
pub const CLOCK_ENV: &str = "ATLAS_SMOKE_CLOCK_MS";

/// A forward offset of at most 30 days; anything else is ignored (0).
pub fn parse_clock_offset(v: Option<&str>) -> i64 {
    const MAX: i64 = 30 * 86_400_000;
    v.and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|n| (0..=MAX).contains(n))
        .unwrap_or(0)
}

/// Earlier revisions of built-in packs, still read (packs/retired.rs).
pub const RETIRED_PACKS: &[&str] = include!("../../packs/retired.rs");

/// The built-in packs, parsed once per process: they are part of the program (a broken
/// built-in pack is a build defect: the tests catch it).
pub fn builtin_packs() -> Result<&'static [Pack], StoreError> {
    static PACKS: OnceLock<Result<Vec<Pack>, StoreError>> = OnceLock::new();
    PACKS
        .get_or_init(|| {
            BUILTIN_PACKS
                .iter()
                .map(|text| Pack::parse(text).map_err(|cause| StoreError::Pack { cause }))
                .collect()
        })
        .as_deref()
        .map_err(Clone::clone)
}

/// Parses the earlier revisions.
pub fn retired_packs() -> Result<Vec<Pack>, StoreError> {
    RETIRED_PACKS
        .iter()
        .map(|text| Pack::parse(text).map_err(|cause| StoreError::Pack { cause }))
        .collect()
}

/// Opens the store in `dir` and registers the built-in packs.
pub fn open_store(dir: &Path, now: UtcMillis) -> Result<Store, StoreError> {
    ensure_dir(dir)?;
    let mut store = Store::open(dir, now)?;
    // The earlier revisions first: history pinned to them must load on a new device too.
    store.register_builtin_packs(&retired_packs()?, now)?;
    store.register_builtin_packs(builtin_packs()?, now)?;
    Ok(store)
}

/// Opens the store of `at`, first copying the data of the earlier folder when there is no
/// database yet. A failed copy is an error, never an empty store: the learner's topics are
/// still in the earlier folder, and an empty database here would stop them from moving.
pub fn open_moved(at: &DataDir, now: UtcMillis) -> Result<Store, StoreError> {
    if let Some(legacy) = &at.legacy {
        ensure_dir(&at.dir)?;
        if relocate(legacy, &at.dir)? == Relocation::Moved {
            eprintln!("atlas-desktop: data copied from the earlier folder");
        }
    }
    open_store(&at.dir, now)
}

/// The open store, or why it could not be opened (shown by `store_status`; every other
/// command returns this error).
#[derive(Debug)]
pub enum Slot {
    /// Being opened off the window path; commands wait for it.
    Opening,
    /// Ready.
    Ready(Box<Store>),
    /// Not available, with the reason.
    Unavailable(StoreError),
}

/// A validated backup waiting for the learner's choice, with the preview token.
#[derive(Debug)]
pub struct Staged {
    /// The staged data.
    pub restore: StagedRestore,
    /// Token of the preview shown.
    pub token: String,
}

/// Host-held state between two commands: the staged restore and the last plan proposal
/// (the UI applies the proposal it was shown by reference, it never sends one back).
#[derive(Debug, Default)]
pub struct Pending {
    /// Backup chosen in the open dialog, waiting for keep / merge / replace.
    pub staged: Option<Staged>,
    /// The last proposal shown.
    pub proposal: Option<atlas_core::plan::Proposal>,
}

#[derive(Debug)]
struct Inner {
    slot: Slot,
    pending: Pending,
}

/// Opens the store (the data directory and clock are bound in).
pub type Opener = Arc<dyn Fn() -> Result<Store, StoreError> + Send + Sync>;

struct Shared {
    inner: Mutex<Inner>,
    opened: Condvar,
    opener: Option<Opener>,
    /// Told after a write that the sync should send soon.
    unsent: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

/// Managed state: the single writer behind one lock, plus what is pending. The store is
/// opened on a background thread after the window exists; commands that arrive earlier
/// wait for it. A retryable open failure (`busy`, `storage_full`, `write_failed`) is
/// retried by the next command instead of being kept for the life of the process.
#[derive(Clone)]
pub struct AppStore {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for AppStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AppStore")
    }
}

fn log_open(r: &Result<Store, StoreError>) {
    match r {
        Ok(s) => {
            let m = s.migration();
            eprintln!(
                "atlas-desktop: store ready schema={} migrated_from={}",
                m.to, m.from
            );
        }
        Err(e) => eprintln!("atlas-desktop: store unavailable error={}", e.code()),
    }
}

fn slot_of(r: Result<Store, StoreError>) -> Slot {
    match r {
        Ok(s) => Slot::Ready(Box::new(s)),
        Err(e) => Slot::Unavailable(e),
    }
}

impl AppStore {
    /// Wraps an open result (tests, and a host without a reopen path).
    pub fn new(slot: Slot) -> AppStore {
        AppStore::build(slot, None)
    }

    /// A store still to be opened by [`AppStore::open_now`] with `opener`.
    pub fn opening(opener: Opener) -> AppStore {
        AppStore::build(Slot::Opening, Some(opener))
    }

    fn build(slot: Slot, opener: Option<Opener>) -> AppStore {
        AppStore {
            shared: Arc::new(Shared {
                inner: Mutex::new(Inner {
                    slot,
                    pending: Pending::default(),
                }),
                opened: Condvar::new(),
                opener,
                unsent: OnceLock::new(),
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // A panic while the lock was held leaves the data consistent (SQLite rolled the
        // transaction back), so a poisoned lock is recovered rather than fatal.
        self.shared
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Opens the store (run on a background thread) and wakes waiting commands.
    pub fn open_now(&self) {
        let Some(opener) = self.shared.opener.clone() else {
            return;
        };
        let opened = opener();
        log_open(&opened);
        let mut guard = self.lock();
        if matches!(guard.slot, Slot::Opening) {
            guard.slot = slot_of(opened);
        }
        drop(guard);
        self.shared.opened.notify_all();
    }

    /// Runs `f` with the store and the pending state on the calling thread.
    pub fn with_host<T>(
        &self,
        f: impl FnOnce(&mut Store, &mut Pending) -> Result<T, CommandError>,
    ) -> Result<T, CommandError> {
        let mut guard = self.lock();
        while matches!(guard.slot, Slot::Opening) {
            guard = self
                .shared
                .opened
                .wait(guard)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        if let Slot::Unavailable(e) = &guard.slot
            && e.retryable()
            && let Some(opener) = &self.shared.opener
        {
            let again = opener();
            log_open(&again);
            guard.slot = slot_of(again);
        }
        let Inner { slot, pending } = &mut *guard;
        let (out, unsent) = match slot {
            Slot::Ready(store) => (f(store, pending), store.sync_take_unsent()),
            Slot::Unavailable(e) => return Err(CommandError::from(e.clone())),
            Slot::Opening => return Err(CommandError::internal()),
        };
        // Without the lock: whoever listens may use the store.
        drop(guard);
        if unsent && let Some(tell) = self.shared.unsent.get() {
            tell();
        }
        out
    }

    /// Calls `f` after every write with something to sync (the first caller stays).
    pub fn on_unsent(&self, f: impl Fn() + Send + Sync + 'static) {
        let _ = self.shared.unsent.set(Box::new(f));
    }

    /// Runs `f` with the store on the calling thread.
    pub fn with<T>(
        &self,
        f: impl FnOnce(&mut Store) -> Result<T, StoreError>,
    ) -> Result<T, CommandError> {
        self.with_host(|s, _| f(s).map_err(CommandError::from))
    }

    /// Runs `f` with the store on a blocking worker thread, never on the event loop.
    pub async fn run<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Store) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, CommandError> {
        let me = self.clone();
        tauri::async_runtime::spawn_blocking(move || me.with(f))
            .await
            .map_err(|_| CommandError::internal())?
    }

    /// Runs `f` with the store and the pending state on a blocking worker thread.
    pub async fn run_host<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Store, &mut Pending) -> Result<T, CommandError> + Send + 'static,
    ) -> Result<T, CommandError> {
        let me = self.clone();
        tauri::async_runtime::spawn_blocking(move || me.with_host(f))
            .await
            .map_err(|_| CommandError::internal())?
    }

    /// The reason the store is unavailable, if it is (`None` while ready or opening).
    pub fn unavailable(&self) -> Option<StoreError> {
        match &self.lock().slot {
            Slot::Unavailable(e) => Some(e.clone()),
            Slot::Ready(_) | Slot::Opening => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counting(
        results: Vec<Result<(), StoreError>>,
    ) -> (Opener, Arc<std::sync::atomic::AtomicUsize>) {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let c = calls.clone();
        let opener: Opener = Arc::new(move || {
            let n = c.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            match results.get(n).cloned().unwrap_or(Ok(())) {
                Ok(()) => Store::open_in_memory(now()),
                Err(e) => Err(e),
            }
        });
        (opener, calls)
    }

    #[test]
    fn a_busy_open_is_retried_by_the_next_command() {
        let (opener, calls) = counting(vec![Err(StoreError::Busy)]);
        let store = AppStore::opening(opener);
        store.open_now();
        assert_eq!(store.unavailable().unwrap().code(), "busy");
        let status = store.with(|s| s.status()).unwrap();
        assert_eq!(status.schema_version, atlas_store::SCHEMA_VERSION);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(store.unavailable().is_none());
    }

    #[test]
    fn a_permanent_open_failure_is_not_retried() {
        let (opener, calls) = counting(vec![Err(StoreError::NewerSchema {
            found: 9,
            supported: 3,
        })]);
        let store = AppStore::opening(opener);
        store.open_now();
        for _ in 0..3 {
            let err = store.with(|s| s.status()).unwrap_err();
            assert_eq!(err.code, "unsupported_version");
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn commands_wait_while_the_store_opens_in_the_background() {
        let opener: Opener = Arc::new(|| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            Store::open_in_memory(now())
        });
        let store = AppStore::opening(opener);
        let bg = store.clone();
        let t = std::thread::spawn(move || bg.open_now());
        // Issued before the open finishes: waits instead of failing.
        let status = store.with(|s| s.status()).unwrap();
        assert_eq!(status.schema_version, atlas_store::SCHEMA_VERSION);
        t.join().unwrap();
    }

    #[test]
    fn data_dir_is_named_after_the_product_and_follows_the_override() {
        let platform = Some(PathBuf::from("/home/u/.local/share"));
        let own = DataDir {
            dir: PathBuf::from("/home/u/.local/share/crastum"),
            legacy: Some(PathBuf::from("/home/u/.local/share/atlas")),
        };
        assert_eq!(resolve_data_dir(None, platform.clone()).unwrap(), own);
        assert_eq!(
            resolve_data_dir(Some("".into()), platform.clone()).unwrap(),
            own,
            "an empty override is ignored"
        );
        let chosen = std::env::temp_dir().join("profile");
        assert_eq!(
            resolve_data_dir(Some(chosen.clone().into()), platform.clone()).unwrap(),
            DataDir {
                dir: chosen,
                legacy: None
            },
            "a chosen folder never takes the data of another one"
        );
        assert_eq!(
            resolve_data_dir(Some("relative/dir".into()), platform)
                .unwrap_err()
                .code(),
            "invalid"
        );
        assert_eq!(
            resolve_data_dir(None, None).unwrap_err().code(),
            "unavailable"
        );
    }

    #[test]
    fn both_override_variables_work_and_the_new_one_wins() {
        let env = |pairs: &'static [(&str, &str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| std::ffi::OsString::from(v))
            }
        };
        let pick = |pairs| data_dir_override(env(pairs));
        assert_eq!(pick(&[]), None);
        assert_eq!(pick(&[("ATLAS_DATA_DIR", "/a")]), Some("/a".into()));
        assert_eq!(pick(&[("CRASTUM_DATA_DIR", "/c")]), Some("/c".into()));
        assert_eq!(
            pick(&[("ATLAS_DATA_DIR", "/a"), ("CRASTUM_DATA_DIR", "/c")]),
            Some("/c".into())
        );
        assert_eq!(
            pick(&[("ATLAS_DATA_DIR", "/a"), ("CRASTUM_DATA_DIR", "")]),
            Some("/a".into())
        );
    }

    #[test]
    fn every_builtin_pack_parses_and_uses_the_reserved_namespace() {
        let packs = builtin_packs().unwrap();
        let ids: std::collections::BTreeSet<_> = packs.iter().map(|p| p.id().as_str()).collect();
        assert_eq!(ids.len(), packs.len(), "every pack has an ID of its own");
        assert!(
            std::ptr::eq(packs, builtin_packs().unwrap()),
            "parsed once per process"
        );
        for p in packs {
            assert!(
                p.id()
                    .as_str()
                    .starts_with(atlas_store::RESERVED_PACK_PREFIX)
            );
        }
    }

    #[test]
    fn the_store_opens_in_a_new_folder_with_the_builtin_packs() {
        let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../target/tmp"))
            .join(format!("desktop-open-{}-{}", std::process::id(), now().0));
        let mut store = open_store(&dir, now()).unwrap();
        assert!(dir.join(atlas_store::DB_FILE).exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o700);
        }
        // Built-in packs can start sessions right away; reopening registers nothing new.
        store
            .thread_create(
                &atlas_store::NewThread {
                    id: "t".into(),
                    subject: "math".into(),
                    title: "Sine".into(),
                    kind: atlas_store::ThreadKind::Lesson,
                    topic: Some("sine".into()),
                },
                now(),
            )
            .unwrap();
        store
            .session_begin(
                "t",
                "s",
                ("atlas.sine", 1),
                "sine-30",
                atlas_core::model::Mode::Guided,
                1,
                now(),
            )
            .unwrap();
        drop(store);
        let mut again = open_store(&dir, now()).unwrap();
        assert_eq!(again.status().unwrap().inventory.sessions, 1);
    }
}
