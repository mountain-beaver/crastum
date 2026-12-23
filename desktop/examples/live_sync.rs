//! Manual check of the whole sync against a real test bucket; never part of a gate:
//! `cargo run -p atlas-desktop --example live_sync -- <settings file> <new folder>`. The file
//! is the one of `crates/sync/examples/live_bucket.rs`. Two fresh profiles in the folder
//! exchange made-up data; only step names, counts, times and codes are printed. The vault of
//! the bucket is opened, or created, with the passphrase below: use a bucket for tests only.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use atlas_desktop::store::{AppStore, now, open_store};
use atlas_desktop::sync::commands::{SyncSaveRequest, SyncTestRequest};
use atlas_desktop::sync::{Pace, SyncState};
use atlas_desktop::tutor::keyring::KeyringBackend;
use atlas_store::{MessageKind, MessageStatus, NewMessage, NewThread, Note, ThreadKind};

const PASSPHRASE: &str = "crastum live check";

struct Device {
    store: AppStore,
    sync: SyncState,
}

fn device(dir: &Path) -> Device {
    let dir = dir.to_path_buf();
    let store = AppStore::opening(Arc::new(move || open_store(&dir, now())));
    let sync = SyncState::new(store.clone(), KeyringBackend::None, Pace::default());
    store.open_now();
    Device { store, sync }
}

impl Device {
    fn run(&self, step: &str) {
        let t = Instant::now();
        let s = self.sync.sync_now().expect("sync_now");
        println!(
            "{step}: {} code={:?} out={} in={} stopped={} in {} ms",
            s.state,
            s.code,
            s.waiting_out,
            s.waiting_in,
            s.stopped.len(),
            t.elapsed().as_millis()
        );
        assert_eq!(s.state, "idle");
        assert!(s.stopped.is_empty() && s.waiting_out == 0);
    }

    fn say(&self, thread: &str, id: String) {
        let m = NewMessage {
            body: format!("made up {id}"),
            id,
            thread_id: thread.into(),
            kind: MessageKind::Learner,
            attachment: None,
            status: MessageStatus::Complete,
        };
        self.store
            .with(|s| s.message_append(&m, now()))
            .expect("message");
    }

    fn note(&self, id: &str, body: &str) {
        let n = Note {
            id: id.into(),
            topic: None,
            thread_id: None,
            body: body.into(),
            updated_utc: 0,
        };
        self.store.with(|s| s.note_save(&n, now())).expect("note");
    }

    /// What the learner sees of the data of this check.
    fn seen(&self, stamp: &str) -> (Vec<String>, Vec<String>) {
        self.store
            .with(|s| {
                let mut texts = Vec::new();
                for t in s.thread_list(true)? {
                    if t.id.contains(stamp) {
                        let messages = s.thread_open(&t.id)?.messages;
                        texts.extend(messages.into_iter().map(|m| m.id));
                    }
                }
                let notes = s.notes()?.into_iter().filter(|n| n.id.contains(stamp));
                Ok((texts, notes.map(|n| n.body).collect()))
            })
            .expect("read")
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let text = std::fs::read_to_string(args.next().expect("the settings file")).expect("settings");
    let dir = std::path::PathBuf::from(args.next().expect("a new folder"));
    let get = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    let request = |passphrase: &str| SyncSaveRequest {
        endpoint: get("endpoint"),
        bucket: get("bucket"),
        region: get("region"),
        access_key_id: get("access_key_id"),
        secret_access_key: get("secret_access_key"),
        passphrase: passphrase.into(),
        create: true,
        remember: false,
    };
    let stamp = now().0.to_string();
    let (one, two) = (device(&dir.join("one")), device(&dir.join("two")));

    let test = one.sync.test(&SyncTestRequest {
        endpoint: get("endpoint"),
        bucket: get("bucket"),
        region: get("region"),
        access_key_id: get("access_key_id"),
        secret_access_key: get("secret_access_key"),
    });
    println!("test: code={:?} vault={}", test.code, test.vault);
    let topic = format!("t-{stamp}");
    let t = NewThread {
        id: topic.clone(),
        subject: "mine".into(),
        title: "Live check".into(),
        kind: ThreadKind::Own,
        topic: None,
    };
    one.store
        .with(|s| s.thread_create(&t, now()))
        .expect("topic");
    one.say(&topic, format!("{stamp}-1"));
    let note = format!("n-{stamp}");
    one.note(&note, "first");
    one.sync.save(request(PASSPHRASE)).expect("connect one");
    one.run("one: first run");

    let wrong = two.sync.save(request("not the passphrase")).unwrap_err();
    println!("two: wrong passphrase: {:?}", wrong.detail);
    two.sync.save(request(PASSPHRASE)).expect("connect two");
    two.run("two: first run");
    assert_eq!(one.seen(&stamp), two.seen(&stamp));

    // Both write without seeing each other.
    one.say(&topic, format!("{stamp}-2"));
    two.say(&topic, format!("{stamp}-3"));
    one.note(&note, "edited on one");
    two.note(&note, "edited on two");
    for (d, step) in [(&one, "one"), (&two, "two"), (&one, "one again")] {
        d.run(step);
    }
    let (messages, notes) = one.seen(&stamp);
    assert_eq!((messages.clone(), notes.clone()), two.seen(&stamp));
    assert_eq!(messages.len(), 3);
    assert!(notes[0].contains("edited on one") && notes[0].contains("edited on two"));

    // Deleted here, gone there.
    one.store
        .with(|s| s.thread_delete(&topic, now()))
        .expect("delete");
    one.run("one: deleted");
    two.run("two: after the deletion");
    assert!(two.seen(&stamp).0.is_empty());
    println!("equal on both: messages, order, both note texts, deletion");
}
