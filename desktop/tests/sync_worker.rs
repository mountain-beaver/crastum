//! The background worker of the sync with short pauses: when it runs, when it waits, and
//! that it is silent without a connection (docs/sync.md, "Cycle" and "Failures").

mod common;
#[path = "../examples/fake_bucket.rs"]
mod fake_bucket;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use atlas_desktop::store::{AppStore, now, open_store};
use atlas_desktop::sync::commands::SyncSaveRequest;
use atlas_desktop::sync::{Notice, Pace, SyncState};
use atlas_desktop::tutor::keyring::KeyringBackend;
use atlas_store::{NewThread, ThreadKind};
use common::temp_dir;
use fake_bucket::{FakeBucket, Fault};

const HOUR: Duration = Duration::from_secs(3600);

/// Nothing happens by itself unless a test shortens one pause.
fn pace() -> Pace {
    Pace {
        write: Duration::from_millis(40),
        every: HOUR,
        quiet: HOUR,
        focus: Duration::from_millis(1),
        retry: Duration::from_millis(40),
        retry_max: Duration::from_millis(80),
    }
}

struct Device {
    store: AppStore,
    sync: SyncState,
}

fn device(tag: &str, pace: Pace) -> Device {
    let dir = temp_dir(tag);
    let store = AppStore::opening(Arc::new(move || open_store(&dir, now())));
    let sync = SyncState::new(store.clone(), KeyringBackend::None, pace);
    store.open_now();
    sync.start();
    Device { store, sync }
}

impl Device {
    fn connect(&self, b: &FakeBucket, create: bool) {
        self.sync
            .save(SyncSaveRequest {
                // As pasted from a dashboard: with the bucket, spaces and a line end.
                endpoint: format!(" {}/test/\n", b.endpoint),
                bucket: "test ".into(),
                region: String::new(),
                access_key_id: "test-id\n".into(),
                secret_access_key: " test-secret".into(),
                passphrase: "correct horse battery".into(),
                create,
                remember: false,
            })
            .unwrap();
    }

    fn topic(&self, id: &str) {
        let t = NewThread {
            id: id.into(),
            subject: "mine".into(),
            title: id.into(),
            kind: ThreadKind::Own,
            topic: None,
        };
        self.store.with(|s| s.thread_create(&t, now())).unwrap();
    }

    fn topics(&self) -> usize {
        self.store
            .with(|s| s.thread_list(true))
            .map_or(0, |l| l.len())
    }

    fn state(&self) -> (&'static str, Option<&'static str>) {
        let s = self.sync.status().unwrap();
        (s.state, s.code)
    }

    /// Idle with nothing left to send.
    fn settled(&self) -> bool {
        let s = self.sync.status().unwrap();
        s.state == "idle" && s.waiting_out == 0 && s.last_synced_utc.is_some()
    }
}

fn until(what: &str, check: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !check() {
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_write_is_sent_and_the_focus_brings_it_to_the_other_device() {
    let b = FakeBucket::start();
    let (one, two) = (device("w-one", pace()), device("w-two", pace()));
    let heard: Arc<Mutex<Vec<Notice>>> = Arc::default();
    let h = heard.clone();
    two.sync.watch(move |n| h.lock().unwrap().push(n));
    one.connect(&b, true);
    until("the first run", || one.settled());
    two.connect(&b, false);
    until("the second device", || two.settled());
    heard.lock().unwrap().clear();
    one.topic("t-one");
    until("sent by itself", || one.settled());
    assert_eq!(two.topics(), 0);
    until("read after the focus", || {
        two.sync.focused();
        two.topics() == 1
    });
    until("the page is told", || {
        heard.lock().unwrap().iter().any(|n| {
            matches!(n, Notice::Applied { applied, all: false } if applied.threads.contains("t-one"))
        })
    });
}

#[test]
fn a_failure_is_tried_again_and_only_the_learner_ends_a_refusal() {
    let b = FakeBucket::start();
    let d = device("w-retry", pace());
    d.connect(&b, true);
    until("the first run", || d.settled());
    b.on_request(|_| Some(Fault::Drop));
    d.topic("t-one");
    until("offline", || d.state() == ("waiting", Some("offline")));
    b.heal();
    until("back by itself", || d.settled());

    b.on_request(|_| Some(Fault::Refuse(403, "AccessDenied")));
    d.topic("t-two");
    until("refused", || {
        d.state() == ("attention", Some("access_denied"))
    });
    b.heal();
    b.take_seen();
    d.topic("t-three");
    d.sync.focused();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(b.take_seen(), [], "no automatic retry");
    d.connect(&b, false);
    until("new settings", || d.settled());
}

#[test]
fn a_run_that_is_going_on_can_not_write_after_a_disconnect() {
    let b = FakeBucket::start();
    let (one, two) = (device("w-stop-one", pace()), device("w-stop-two", pace()));
    one.connect(&b, true);
    one.topic("t-one");
    until("sent", || one.settled());
    // The second device disconnects while its batch download waits for the answer.
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let rx = Mutex::new(Some(rx));
    let reached = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let r = reached.clone();
    b.on_request(move |s| {
        if s.method == "GET" && s.key.starts_with("ops/") {
            r.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(rx) = rx.lock().unwrap().take() {
                let _ = rx.recv_timeout(Duration::from_secs(10));
            }
        }
        None
    });
    two.connect(&b, false);
    until("the download began", || {
        reached.load(std::sync::atomic::Ordering::SeqCst)
    });
    assert_eq!(two.sync.disconnect().unwrap().state, "off");
    tx.send(()).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(two.topics(), 0, "nothing was applied after the disconnect");
    assert_eq!(two.state(), ("off", None));
}

#[test]
fn a_device_that_never_connected_makes_no_request_and_a_disconnected_one_none_either() {
    let b = FakeBucket::start();
    let mut quick = pace();
    quick.every = Duration::from_millis(20);
    let d = device("w-silent", quick);
    d.topic("t-one");
    d.sync.focused();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(d.state(), ("off", None));
    d.connect(&b, true);
    until("runs on its own", || d.settled() && b.take_seen().len() > 3);
    d.sync.disconnect().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    b.take_seen();
    d.topic("t-two");
    d.sync.focused();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(b.take_seen(), []);
}
