//! The sync through the host's commands: whole devices (a store each) against one bucket in
//! memory (docs/sync.md). Never the network.

mod common;
#[path = "../examples/fake_bucket.rs"]
mod fake_bucket;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use atlas_desktop::store::{AppStore, now};
use atlas_desktop::tutor::TutorState;
use atlas_desktop::tutor::keyring::KeyringBackend;
use atlas_store::sync::{NOTE_SEPARATOR, SNAPSHOT_EVERY};
use atlas_store::{RestoreMode, Store, StoreError};
use atlas_sync::crypto::{
    HEADER_NAME, VaultHeader, VaultKey, create_vault, open, open_vault, seal,
};
use atlas_sync::names::parse_batch_key;
use common::fixture_host::{Host, Options};
use common::{call, err, host, ok, sine_session, temp_dir};
use fake_bucket::{FakeBucket, Fault};
use serde_json::{Value, json};
use tauri::Manager;

const PASSPHRASE: &str = "correct horse battery";

/// A device of its own, not connected.
fn device(tag: &str) -> Host {
    host(&temp_dir(tag))
}

fn settings(b: &FakeBucket) -> Value {
    json!({"endpoint": b.endpoint, "bucket": "test", "region": "auto",
           "access_key_id": "test-id", "secret_access_key": "test-secret"})
}

fn connection(b: &FakeBucket, passphrase: &str, create: bool) -> Value {
    let mut r = settings(b);
    r["passphrase"] = json!(passphrase);
    r["create"] = json!(create);
    r["remember"] = json!(false);
    r
}

/// Connects and runs the first cycle.
fn connect(h: &Host, b: &FakeBucket, create: bool) {
    ok(h, "sync_config_save", connection(b, PASSPHRASE, create));
    sync(h);
}

/// One run that must end well.
fn sync(h: &Host) -> Value {
    let status = ok(h, "sync_now", Value::Null);
    assert_eq!(status["state"], "idle", "{status}");
    status
}

fn topic(h: &Host, id: &str, title: &str) {
    ok(
        h,
        "thread_create",
        json!({"id": id, "subject": "mine", "title": title, "kind": "own", "topic": null}),
    );
}

fn titles(h: &Host) -> Vec<String> {
    let mut titles: Vec<String> = ok(h, "thread_list", json!({"include_archived": true}))
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap().to_owned())
        .collect();
    titles.sort();
    titles
}

fn reason(h: &Host, cmd: &str, request: Value) -> String {
    let e = err(h, cmd, request);
    assert_eq!(e.code, "sync");
    e.detail.unwrap()["reason"].as_str().unwrap().to_owned()
}

#[test]
fn two_devices_exchange_topics_through_the_bucket() {
    let b = FakeBucket::start();
    let (one, two) = (device("sync-one"), device("sync-two"));
    topic(&one, "t-one", "Written on one");
    topic(&two, "t-two", "Written on two");
    connect(&one, &b, true);
    connect(&two, &b, false);
    sync(&one);
    let both = ["Written on one", "Written on two"];
    assert_eq!(titles(&one), both);
    assert_eq!(titles(&two), both);
    // Nothing more to say: a run writes no further object.
    let objects = b.objects().len();
    sync(&one);
    sync(&two);
    assert_eq!(b.objects().len(), objects);
}

#[test]
fn a_wrong_passphrase_changes_neither_the_bucket_nor_the_database() {
    let b = FakeBucket::start();
    let (one, two) = (device("pass-one"), device("pass-two"));
    connect(&one, &b, true);
    topic(&two, "t-two", "Here only");
    let before = b.objects();
    let wrong = connection(&b, "another passphrase", false);
    assert_eq!(reason(&two, "sync_config_save", wrong), "wrong_passphrase");
    assert_eq!(b.objects(), before);
    assert_eq!(ok(&two, "sync_status", Value::Null)["state"], "off");
    assert_eq!(ok(&two, "sync_config_get", Value::Null)["endpoint"], "");
    assert_eq!(titles(&two), ["Here only"]);
}

#[test]
fn without_a_connected_bucket_nothing_is_requested() {
    let b = FakeBucket::start();
    let one = device("quiet");
    topic(&one, "t-one", "Local");
    ok(&one, "sync_now", Value::Null);
    ok(&one, "sync_status", Value::Null);
    connect(&one, &b, true);
    ok(&one, "sync_disconnect", Value::Null);
    b.take_seen();
    topic(&one, "t-more", "Local too");
    ok(&one, "sync_now", Value::Null);
    assert_eq!(b.take_seen(), []);
}

// ---- helpers ---------------------------------------------------------------------------

/// A store call past the commands, for what the page is never told.
fn store<T>(h: &Host, f: impl FnOnce(&mut Store) -> Result<T, StoreError>) -> T {
    let handle = h.handle();
    let result = handle.state::<AppStore>().with(f);
    result.unwrap()
}

fn device_id(h: &Host) -> String {
    store(h, Store::sync_position).unwrap().device
}

/// Waits until the clock moves, so that what follows is later on every device.
fn tick() {
    let before = now().0;
    while now().0 <= before {
        std::thread::yield_now();
    }
}

/// Two connected devices and their bucket.
fn pair(tag: &str) -> (FakeBucket, Host, Host) {
    let b = FakeBucket::start();
    let one = device(&format!("{tag}-one"));
    let two = device(&format!("{tag}-two"));
    connect(&one, &b, true);
    connect(&two, &b, false);
    (b, one, two)
}

/// Enough runs for everything to reach everyone; nothing may be left stopped or unsent.
fn settle(devices: &[&Host]) {
    for _ in 0..2 {
        for h in devices {
            sync(h);
        }
    }
    for h in devices {
        let status = sync(h);
        assert_eq!(status["stopped"], json!([]), "{status}");
        assert_eq!(status["waiting_out"], 0, "{status}");
        assert_eq!(status["waiting_in"], 0, "{status}");
    }
}

fn say(h: &Host, thread: &str, id: &str, body: &str) {
    ok(
        h,
        "message_append",
        json!({"id": id, "thread_id": thread, "kind": "learner", "body": body, "status": "complete"}),
    );
}

fn delete_topic(h: &Host, id: &str) {
    ok(h, "thread_delete", json!({"thread_id": id}));
}

fn save_note(h: &Host, id: &str, body: &str, base: Option<&str>) -> Value {
    ok(
        h,
        "note_save",
        json!({"id": id, "body": body, "base": base}),
    )
}

/// The text of a library note; `None` when the device does not show it.
fn note_body(h: &Host, id: &str) -> Option<String> {
    let notes = ok(h, "note_list", Value::Null);
    let note = notes.as_array().unwrap().iter().find(|n| n["id"] == id)?;
    Some(note["body"].as_str().unwrap().to_owned())
}

fn messages(h: &Host, thread: &str) -> Vec<(u64, String)> {
    let detail = ok(h, "thread_open", json!({"thread_id": thread}));
    detail["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let body = m["body"].as_str().unwrap().to_owned();
            (m["ordinal"].as_u64().unwrap(), body)
        })
        .collect()
}

fn export(h: &Host) -> Value {
    let text = store(h, |s| s.export_json(now()));
    serde_json::from_str::<Value>(&text).unwrap()["data"].take()
}

fn review_queue(h: &Host) -> Value {
    let handle = h.handle();
    let request = serde_json::from_value(json!({})).unwrap();
    let queue = tauri::async_runtime::block_on(atlas_desktop::commands_learning::review_queue(
        handle.state(),
        request,
    ));
    serde_json::to_value(queue.unwrap()).unwrap()
}

/// What the learner sees and the spec syncs. A note's time of saving is local.
fn content(h: &Host) -> Value {
    let mut threads = ok(h, "thread_list", json!({"include_archived": true}))
        .as_array()
        .unwrap()
        .clone();
    threads.sort_by_key(|t| t["id"].as_str().unwrap().to_owned());
    let topics: Vec<Value> = threads
        .into_iter()
        .map(|t| {
            let mut detail = ok(h, "thread_open", json!({"thread_id": t["id"]}));
            json!({"thread": t, "messages": detail["messages"].take()})
        })
        .collect();
    let mut notes = ok(h, "note_list", Value::Null).as_array().unwrap().clone();
    for note in &mut notes {
        note.as_object_mut().unwrap().remove("updated_utc");
    }
    notes.sort_by_key(|n| n["id"].as_str().unwrap().to_owned());
    json!({
        "topics": topics,
        "notes": notes,
        "queue": review_queue(h),
        "memory": export(h)["reviews"],
        "preferences": ok(h, "preferences_get", Value::Null),
    })
}

/// Each marker is in the device's content exactly once: neither lost nor doubled.
fn assert_once(h: &Host, markers: &[&str]) {
    let text = content(h).to_string();
    for marker in markers {
        assert_eq!(text.matches(marker).count(), 1, "{marker} in {text}");
    }
}

/// A topic with a message and a note, all carrying `mark`.
fn work(h: &Host, mark: &str) {
    let thread = format!("t-{mark}");
    topic(h, &thread, &format!("title {mark}."));
    say(
        h,
        &thread,
        &format!("m-{mark}"),
        &format!("message {mark}."),
    );
    save_note(h, &format!("n-{mark}"), &format!("note {mark}."), None);
}

fn markers(marks: &[&str]) -> Vec<String> {
    marks
        .iter()
        .flat_map(|m| {
            [
                format!("title {m}."),
                format!("message {m}."),
                format!("note {m}."),
            ]
        })
        .collect()
}

fn assert_work(h: &Host, marks: &[&str]) {
    let all = markers(marks);
    assert_once(h, &all.iter().map(String::as_str).collect::<Vec<_>>());
}

/// The batch numbers of every device in the bucket: from 1, no gap, none twice.
fn assert_numbered(b: &FakeBucket, devices: usize) {
    let mut seqs: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for key in b.objects().keys().filter(|k| k.starts_with("ops/")) {
        let name = parse_batch_key(key).expect("an object of another kind under ops/");
        seqs.entry(name.device.to_string())
            .or_default()
            .push(name.seq);
    }
    assert_eq!(seqs.len(), devices, "{seqs:?}");
    for (device, mut list) in seqs {
        list.sort_unstable();
        let whole: Vec<u64> = (1..=list.len() as u64).collect();
        assert_eq!(list, whole, "{device}");
    }
}

/// The batches of one device, in order.
fn batches_of(b: &FakeBucket, device: &str) -> Vec<String> {
    let prefix = format!("ops/{device}/");
    b.objects()
        .into_keys()
        .filter(|k| k.starts_with(&prefix))
        .collect()
}

fn assert_state(status: &Value, state: &str, code: &str) {
    assert_eq!(status["state"], state, "{status}");
    assert_eq!(status["code"], code, "{status}");
}

// ---- merging -----------------------------------------------------------------------------

#[test]
fn messages_written_offline_on_two_devices_get_one_order_and_are_never_doubled() {
    let (b, one, two) = pair("chat");
    topic(&one, "t-chat", "Shared");
    settle(&[&one, &two]);
    let written = [
        (&one, "first"),
        (&two, "second"),
        (&one, "third"),
        (&two, "fourth"),
    ];
    for (h, body) in written {
        tick();
        say(h, "t-chat", &format!("m-{body}"), body);
    }
    settle(&[&two, &one]);
    let expected: Vec<(u64, String)> = (1..)
        .zip(written.iter().map(|(_, body)| (*body).to_owned()))
        .collect();
    assert_eq!(messages(&one, "t-chat"), expected);
    assert_eq!(messages(&two, "t-chat"), expected);
    assert_eq!(content(&one), content(&two));
    let objects = b.objects();
    settle(&[&one, &two]);
    assert_eq!(b.objects(), objects);
    assert_eq!(messages(&one, "t-chat"), expected);
    assert_eq!(messages(&two, "t-chat"), expected);
}

/// Both texts are in one note, and the text both started from is replaced.
fn assert_both_versions(devices: &[&Host], id: &str, replaced: &str) {
    let body = note_body(devices[0], id).unwrap();
    assert!(body.contains("edit of one"), "{body}");
    assert!(body.contains("edit of two"), "{body}");
    assert!(body.contains(NOTE_SEPARATOR), "{body}");
    assert!(!body.contains(replaced), "{body}");
    for h in devices {
        assert_eq!(note_body(h, id).as_deref(), Some(body.as_str()));
    }
}

#[test]
fn a_note_edited_on_two_devices_keeps_both_texts() {
    let (_b, one, two) = pair("note-edit");
    save_note(&one, "n-both", "the starting draft", None);
    settle(&[&one, &two]);
    save_note(&one, "n-both", "edit of one", Some("the starting draft"));
    save_note(&two, "n-both", "edit of two", Some("the starting draft"));
    settle(&[&two, &one]);
    assert_both_versions(&[&one, &two], "n-both", "starting draft");

    // The other version arrives while the screen still shows the old text.
    save_note(&one, "n-open", "the text on screen", None);
    settle(&[&one, &two]);
    save_note(&two, "n-open", "edit of two", Some("the text on screen"));
    sync(&two);
    sync(&one);
    let saved = save_note(&one, "n-open", "edit of one", Some("the text on screen"));
    assert_eq!(saved["body"].as_str(), note_body(&one, "n-open").as_deref());
    settle(&[&one, &two]);
    assert_both_versions(&[&one, &two], "n-open", "text on screen");
}

#[test]
fn deleting_a_note_keeps_a_text_the_screen_had_not_shown() {
    let (_b, one, two) = pair("note-delete");
    for id in ["n-stale", "n-offline", "n-gone"] {
        save_note(&one, id, "the shown text", None);
    }
    settle(&[&one, &two]);
    let delete = |id: &str| {
        ok(
            &one,
            "note_delete",
            json!({"note_id": id, "base": "the shown text"}),
        )
    };
    // Arrived before the deletion, but the screen did not show it yet.
    save_note(&two, "n-stale", "an unseen text", Some("the shown text"));
    sync(&two);
    sync(&one);
    assert_eq!(delete("n-stale")["body"], "an unseen text");
    // Written on the other computer, not yet exchanged.
    save_note(&two, "n-offline", "an offline text", Some("the shown text"));
    assert_eq!(delete("n-offline"), Value::Null);
    assert_eq!(delete("n-gone"), Value::Null);
    settle(&[&one, &two]);
    for h in [&one, &two] {
        assert_eq!(note_body(h, "n-stale").as_deref(), Some("an unseen text"));
        assert_eq!(
            note_body(h, "n-offline").as_deref(),
            Some("an offline text")
        );
        assert_eq!(note_body(h, "n-gone"), None);
    }
}

/// Solves the sine task in a session with the same id on every device; `event` names the
/// delivery of the answer, which the page draws at random.
fn solve(h: &Host, event: &str) {
    let session = sine_session(h, "review", "solo");
    ok(
        h,
        "attempt_submit",
        json!({"session_id": session, "client_event": event,
               "answer": {"kind": "unit_circle", "values": [90]}}),
    );
}

#[test]
fn a_task_solved_on_one_device_gives_the_other_the_same_review_memory() {
    let (_b, one, two) = pair("review");
    solve(&one, "e-one");
    settle(&[&one, &two]);
    let memory = export(&one)["reviews"].clone();
    assert_eq!(memory.as_array().map(Vec::len), Some(1), "{memory}");
    assert_eq!(export(&two)["reviews"], memory);
    assert_eq!(review_queue(&two), review_queue(&one));
    assert!(review_queue(&two)["next_due_utc"].is_i64());
    assert_eq!(content(&one), content(&two));
}

#[test]
fn one_task_solved_on_two_devices_offline_keeps_both_sessions_and_one_memory() {
    let (_b, one, two) = pair("review-twice");
    solve(&one, "e-one");
    tick();
    solve(&two, "e-two");
    settle(&[&one, &two]);
    for h in [&one, &two] {
        let sessions = export(h)["sessions"].clone();
        assert_eq!(sessions.as_array().map(Vec::len), Some(2), "{sessions}");
    }
    assert_eq!(content(&one), content(&two));
    let before = content(&one);
    settle(&[&two, &one]);
    assert_eq!(content(&one), before);
}

#[test]
fn a_deleted_topic_goes_from_the_other_device_and_stays_gone() {
    let (_b, one, two) = pair("delete");
    work(&one, "doomed");
    topic(&one, "t-kept", "Kept");
    settle(&[&one, &two]);
    delete_topic(&one, "t-doomed");
    settle(&[&one, &two]);
    assert_eq!(titles(&one), ["Kept"]);
    assert_eq!(titles(&two), ["Kept"]);
    settle(&[&two, &one]);
    assert_eq!(titles(&two), ["Kept"]);
    assert_eq!(content(&one), content(&two));
}

#[test]
fn work_that_did_not_know_of_a_deletion_brings_the_topic_back_whole() {
    let (_b, one, two) = pair("return");
    work(&one, "back");
    settle(&[&one, &two]);
    delete_topic(&one, "t-back");
    sync(&one);
    tick();
    say(&two, "t-back", "m-later", "written without knowing.");
    settle(&[&two, &one]);
    for h in [&one, &two] {
        assert_work(h, &["back"]);
        assert_once(h, &["written without knowing."]);
        assert_eq!(messages(h, "t-back").len(), 2);
    }
    assert_eq!(content(&one), content(&two));
}

// ---- interrupted runs --------------------------------------------------------------------

const FAULTS: [Fault; 3] = [
    Fault::StoreAndDrop,
    Fault::Drop,
    Fault::Refuse(503, "SlowDown"),
];

/// Applies `fault` once, to request number `at` from now on. The flag tells whether there
/// was such a request.
fn fault_at(b: &FakeBucket, at: usize, fault: Fault) -> Arc<AtomicBool> {
    let hit = Arc::new(AtomicBool::new(false));
    let flag = hit.clone();
    let mut n = 0;
    b.on_request(move |_| {
        let here = n == at;
        n += 1;
        if here {
            flag.store(true, Ordering::SeqCst);
        }
        here.then_some(fault)
    });
    hit
}

/// Runs `scenario` for every fault at every request index, until a run has no such request.
fn at_every_request(scenario: impl Fn(Fault, usize) -> bool + Sync) {
    let scenario = &scenario;
    std::thread::scope(|scope| {
        for fault in FAULTS {
            scope.spawn(move || {
                let requests = (0..64).find(|&at| !scenario(fault, at));
                assert!(requests.is_some_and(|n| n > 3), "{fault:?} {requests:?}");
            });
        }
    });
}

/// A connection attempt and a run that may both fail; a failure must be one that passes.
fn try_to_sync(h: &Host, b: &FakeBucket, connect_first: bool, create: bool) {
    let passing = |code: &str| matches!(code, "offline" | "server");
    if connect_first && let Err(e) = call(h, "sync_config_save", connection(b, PASSPHRASE, create))
    {
        let reason = e.detail.clone().unwrap_or_default();
        assert!(passing(reason["reason"].as_str().unwrap_or("")), "{reason}");
    }
    let status = ok(h, "sync_now", Value::Null);
    let fine = match status["state"].as_str() {
        Some("idle" | "off") => true,
        Some("waiting") => passing(status["code"].as_str().unwrap_or("")),
        _ => false,
    };
    assert!(fine, "{status}");
}

/// The learner tries again with the storage back.
fn recover(h: &Host, b: &FakeBucket, create: bool) {
    b.heal();
    if ok(h, "sync_config_get", Value::Null)["configured"] != true {
        ok(h, "sync_config_save", connection(b, PASSPHRASE, create));
    }
    sync(h);
}

#[test]
fn an_interrupted_first_upload_loses_nothing_at_any_request() {
    at_every_request(|fault, at| {
        let b = FakeBucket::start();
        let one = device("cut-first");
        work(&one, "first");
        let hit = fault_at(&b, at, fault);
        try_to_sync(&one, &b, true, true);
        recover(&one, &b, true);
        let fresh = device("cut-first-fresh");
        connect(&fresh, &b, false);
        settle(&[&one, &fresh]);
        assert_work(&one, &["first"]);
        assert_eq!(content(&one), content(&fresh), "{fault:?} at {at}");
        assert_numbered(&b, 1);
        hit.load(Ordering::SeqCst)
    });
}

#[test]
fn an_interrupted_joining_of_a_bucket_loses_nothing_at_any_request() {
    at_every_request(|fault, at| {
        let b = FakeBucket::start();
        let (one, two) = (device("cut-join-one"), device("cut-join-two"));
        work(&one, "theirs");
        connect(&one, &b, true);
        work(&two, "mine");
        let hit = fault_at(&b, at, fault);
        try_to_sync(&two, &b, true, false);
        recover(&two, &b, false);
        settle(&[&one, &two]);
        assert_work(&one, &["theirs", "mine"]);
        assert_eq!(content(&one), content(&two), "{fault:?} at {at}");
        assert_numbered(&b, 2);
        hit.load(Ordering::SeqCst)
    });
}

#[test]
fn an_interrupted_later_sync_loses_nothing_at_any_request() {
    at_every_request(|fault, at| {
        let (b, one, two) = pair("cut-later");
        work(&one, "early");
        settle(&[&one, &two]);
        work(&one, "local");
        work(&two, "remote");
        sync(&two);
        let hit = fault_at(&b, at, fault);
        try_to_sync(&one, &b, false, false);
        recover(&one, &b, false);
        settle(&[&two, &one]);
        assert_work(&two, &["early", "local", "remote"]);
        assert_eq!(content(&one), content(&two), "{fault:?} at {at}");
        assert_numbered(&b, 2);
        hit.load(Ordering::SeqCst)
    });
}

// ---- copies, clock, snapshots ------------------------------------------------------------

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn two_copies_of_one_data_folder_both_go_on_and_nothing_is_lost() {
    let b = FakeBucket::start();
    let (data, copy) = (temp_dir("copy-original"), temp_dir("copy-made"));
    {
        let h = host(&data);
        connect(&h, &b, true);
        work(&h, "shared");
        sync(&h);
        // Still unsent when the folder is copied: both copies hold it.
        work(&h, "unsent");
    }
    copy_dir(&data, &copy);
    let (one, two) = (host(&data), host(&copy));
    let old = device_id(&one);
    assert_eq!(device_id(&two), old);
    work(&one, "original");
    work(&two, "copied");
    connect(&one, &b, false);
    connect(&two, &b, false);
    settle(&[&one, &two]);
    assert_eq!(device_id(&one), old);
    assert_ne!(device_id(&two), old);
    let third = device("copy-third");
    connect(&third, &b, false);
    settle(&[&one, &two, &third]);
    let marks = ["shared", "unsent", "original", "copied"];
    for h in [&one, &two, &third] {
        assert_work(h, &marks);
    }
    assert_eq!(content(&one), content(&third));
    assert_eq!(content(&two), content(&third));
    assert_numbered(&b, 2);
}

/// The answer to an upload was lost, and then the name holds other bytes: a copy of this
/// database wrote the same number. Taking it for ours would drop what only we hold.
#[test]
fn an_unconfirmed_batch_is_ours_only_when_the_bytes_are() {
    let (b, one, two) = pair("same-name");
    work(&one, "held");
    let sent = Arc::new(std::sync::Mutex::new(None));
    let seen = sent.clone();
    b.on_request(move |r| {
        let ours = r.method == "PUT" && r.key.starts_with("ops/");
        ours.then(|| {
            *seen.lock().unwrap() = Some(r.key.clone());
            Fault::StoreAndDrop
        })
    });
    ok(&one, "sync_now", Value::Null);
    b.heal();
    let name = sent.lock().unwrap().clone().expect("no batch was sent");
    let header = VaultHeader::parse(&b.objects()[HEADER_NAME]).unwrap();
    let key = open_vault(&header, PASSPHRASE).unwrap();
    b.edit(|objects| {
        let bytes = objects.get_mut(&name).unwrap();
        let plain = open(&key, &header.vault_id, &name, bytes).unwrap();
        *bytes = seal(&key, &header.vault_id, &name, &plain).unwrap();
    });
    let (old, objects) = (device_id(&one), b.objects());
    settle(&[&one, &two]);
    assert_ne!(device_id(&one), old);
    assert_eq!(b.objects()[&name], objects[&name]);
    for h in [&one, &two] {
        assert_work(h, &["held"]);
    }
    assert_eq!(content(&one), content(&two));
}

#[test]
fn a_skewed_clock_waits_and_recovers_without_touching_anything() {
    let (b, one, two) = pair("clock");
    work(&one, "waiting");
    let (objects, before) = (b.objects(), content(&one));
    b.on_request(|_| Some(Fault::Refuse(403, "RequestTimeTooSkewed")));
    let status = ok(&one, "sync_now", Value::Null);
    assert_state(&status, "waiting", "clock_skew");
    assert_eq!(b.objects(), objects);
    assert_eq!(content(&one), before);
    b.heal();
    settle(&[&one, &two]);
    assert_work(&two, &["waiting"]);
}

/// Sends what waits as one batch, past the host's cycle: hundreds of runs would take long.
fn send_batch(h: &Host, b: &FakeBucket, vault: &str, key: &VaultKey) {
    let batch = store(h, |s| {
        s.sync_next_batch(now(), |name, plain| {
            seal(key, vault, name, plain).map_err(|_| StoreError::WriteFailed)
        })
    })
    .unwrap();
    b.edit(|objects| {
        objects.insert(batch.key.clone(), batch.bytes.clone());
    });
    store(h, |s| s.sync_batch_sent(batch.seq, now()));
}

/// The object names read since the last look at the requests.
fn downloads(b: &FakeBucket) -> Vec<String> {
    b.take_seen()
        .into_iter()
        .filter(|s| s.method == "GET" && !s.key.is_empty() && s.key != HEADER_NAME)
        .map(|s| s.key)
        .collect()
}

#[test]
fn a_new_device_starts_from_a_snapshot_and_without_it_reads_every_batch() {
    let b = FakeBucket::start();
    let one = device("snap-one");
    connect(&one, &b, true);
    work(&one, "old");
    let header = VaultHeader::parse(&b.objects()[HEADER_NAME]).unwrap();
    let key = open_vault(&header, PASSPHRASE).unwrap();
    let send = || send_batch(&one, &b, &header.vault_id, &key);
    send();
    for n in 1..SNAPSHOT_EVERY {
        let title = format!("renamed {n}");
        store(&one, |s| s.thread_rename("t-old", &title, now()));
        send();
    }
    store(&one, |s| s.thread_rename("t-old", "title old.", now()));
    send();
    sync(&one);
    let snapshot = "snapshots/0000000001.bin.enc".to_owned();
    assert!(b.objects().contains_key(&snapshot));
    let covered = batches_of(&b, &device_id(&one));
    work(&one, "new");
    sync(&one);
    let later: Vec<String> = batches_of(&b, &device_id(&one))
        .into_iter()
        .filter(|k| !covered.contains(k))
        .collect();
    assert_eq!(later.len(), 1);

    let third = device("snap-third");
    b.take_seen();
    connect(&third, &b, false);
    let mut expected = vec![snapshot.clone()];
    expected.extend(later.clone());
    assert_eq!(downloads(&b), expected);
    assert_eq!(content(&third), content(&one));
    assert_work(&third, &["old", "new"]);

    b.edit(|objects| {
        let bytes = objects.get_mut(&snapshot).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
    });
    let fourth = device("snap-fourth");
    b.take_seen();
    connect(&fourth, &b, false);
    let read = downloads(&b);
    for key in covered.iter().chain(&later) {
        assert!(read.contains(key), "{key} was not read");
    }
    assert_eq!(content(&fourth), content(&one));
}

// ---- damaged and foreign objects ---------------------------------------------------------

type Objects = BTreeMap<String, Vec<u8>>;

/// Ways to spoil the batch `first`; `other` is an earlier batch of the same device.
fn spoil(how: &str, objects: &mut Objects, first: &str, other: &str) {
    let mut bytes = objects.remove(first).unwrap();
    let (dir, file) = first.rsplit_once('/').unwrap();
    let (ts, rest) = file.split_once('-').unwrap();
    let name = match how {
        "flipped" => {
            let middle = bytes.len() / 2;
            bytes[middle] ^= 1;
            first.to_owned()
        }
        "truncated" => {
            bytes.truncate(bytes.len() / 2);
            first.to_owned()
        }
        "emptied" => {
            bytes.clear();
            first.to_owned()
        }
        "replaced" => {
            bytes = objects[other].clone();
            first.to_owned()
        }
        "renamed" => {
            let earlier = ts.parse::<u64>().unwrap() - 1;
            format!("{dir}/{earlier:013}-{rest}")
        }
        "unparsable" => format!("{dir}/not a batch"),
        "removed" => return,
        _ => unreachable!("{how}"),
    };
    objects.insert(name, bytes);
}

#[test]
fn a_damaged_object_stops_only_its_device_and_is_read_once_it_is_whole_again() {
    let b = FakeBucket::start();
    let (bad, good, reader) = (
        device("spoil-bad"),
        device("spoil-good"),
        device("spoil-reader"),
    );
    connect(&bad, &b, true);
    work(&bad, "start");
    sync(&bad);
    connect(&good, &b, false);
    connect(&reader, &b, false);
    let writer = device_id(&bad);
    let cases = [
        ("flipped", "corrupt_object"),
        ("truncated", "corrupt_object"),
        ("emptied", "corrupt_object"),
        ("replaced", "corrupt_object"),
        ("renamed", "corrupt_object"),
        ("unparsable", "missing_object"),
        ("removed", "missing_object"),
    ];
    for (how, code) in cases {
        let known = batches_of(&b, &writer);
        let (one, two) = (format!("{how}-a"), format!("{how}-b"));
        work(&bad, &one);
        sync(&bad);
        work(&bad, &two);
        sync(&bad);
        work(&good, how);
        sync(&good);
        let whole = b.objects();
        let first = batches_of(&b, &writer)[known.len()].clone();
        b.edit(|objects| spoil(how, objects, &first, &known[0]));
        let spoiled = b.objects();

        let stopped = json!([{"device": writer, "code": code}]);
        assert_eq!(sync(&reader)["stopped"], stopped, "{how}");
        assert_work(&reader, &[how]);
        let kept = content(&reader);
        let text = kept.to_string();
        assert!(!text.contains(&one) && !text.contains(&two), "{how}");
        assert_eq!(sync(&reader)["stopped"], stopped, "{how}");
        assert_eq!(content(&reader), kept, "{how}");
        assert_eq!(b.objects(), spoiled, "{how}");

        b.edit(|objects| *objects = whole);
        assert_eq!(sync(&reader)["stopped"], json!([]), "{how}");
        assert_work(&reader, &[how, &one, &two, "start"]);
    }
    settle(&[&bad, &good, &reader]);
    assert_eq!(content(&reader), content(&bad));
    assert_eq!(content(&reader), content(&good));
}

#[test]
fn a_missing_or_foreign_header_stops_everything_before_any_write() {
    let (b, one, two) = pair("header");
    work(&one, "held");
    let header = b.objects()[HEADER_NAME].clone();
    let foreign = create_vault("somebody else's passphrase")
        .unwrap()
        .0
        .to_bytes();
    for replacement in [None, Some(foreign)] {
        b.edit(|objects| match &replacement {
            Some(bytes) => {
                objects.insert(HEADER_NAME.to_owned(), bytes.clone());
            }
            None => {
                objects.remove(HEADER_NAME);
            }
        });
        let (objects, before) = (b.objects(), content(&one));
        b.take_seen();
        let status = ok(&one, "sync_now", Value::Null);
        assert_state(&status, "attention", "other_vault");
        assert!(b.take_seen().iter().all(|s| s.method != "PUT"));
        assert_eq!(b.objects(), objects);
        assert_eq!(content(&one), before);
    }
    b.edit(|objects| {
        objects.insert(HEADER_NAME.to_owned(), header);
    });
    connect(&one, &b, false);
    settle(&[&one, &two]);
    assert_work(&two, &["held"]);
}

#[test]
fn refused_access_waits_for_the_learner_and_works_again_on_request() {
    let (b, one, two) = pair("denied");
    work(&one, "held");
    let refusals = [
        (403, "AccessDenied", "access_denied"),
        (404, "NoSuchBucket", "bucket_missing"),
    ];
    for (http, s3, code) in refusals {
        let objects = b.objects();
        b.on_request(move |_| Some(Fault::Refuse(http, s3)));
        let status = ok(&one, "sync_now", Value::Null);
        assert_state(&status, "attention", code);
        assert_state(&ok(&one, "sync_status", Value::Null), "attention", code);
        assert_eq!(b.objects(), objects);
        b.heal();
        sync(&one);
    }
    settle(&[&one, &two]);
    assert_work(&two, &["held"]);
}

// ---- privacy and credentials -------------------------------------------------------------

const KEYRING_SERVICE: &str = "io.github.mountain-beaver.crastum.sync";

fn keyring_host(data: &Path, keyring: &Arc<keyring_core::CredentialStore>) -> Host {
    Host::with_sync(
        Options {
            dist: None,
            data: data.to_path_buf(),
            pdf: None,
            program: None,
        },
        TutorState::new(KeyringBackend::None),
        KeyringBackend::Store(keyring.clone()),
    )
}

fn connect_remembering(h: &Host, b: &FakeBucket, create: bool, remember: bool) {
    let mut request = connection(b, PASSPHRASE, create);
    request["remember"] = json!(remember);
    ok(h, "sync_config_save", request);
    sync(h);
}

/// The keyring entry of the device's connection.
fn entry(h: &Host, keyring: &Arc<keyring_core::CredentialStore>) -> keyring_core::Entry {
    let (link, _) = store(h, Store::sync_link).unwrap();
    keyring_core::Entry::new_in_store(keyring, KEYRING_SERVICE, &link.secret_id).unwrap()
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

/// Every file under `dir`, by path with `/` between the names on every system.
fn files(dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else {
            let name = path.display().to_string().replace('\\', "/");
            out.push((name, std::fs::read(&path).unwrap()));
        }
    }
}

const PRIVATE: [&str; 7] = [
    "t-private-id",
    "Private title of a topic",
    "m-private-id",
    "Private message text",
    "n-private-id",
    "Private note text",
    "private-skill-off",
];

fn write_private_things(h: &Host) {
    topic(h, PRIVATE[0], PRIVATE[1]);
    say(h, PRIVATE[0], PRIVATE[2], PRIVATE[3]);
    save_note(h, PRIVATE[4], PRIVATE[5], None);
    ok(
        h,
        "preferences_update",
        json!({"theme": "light", "skills_off": [PRIVATE[6]]}),
    );
}

/// The bucket shows nothing of what was written; its plain header has only its own fields.
fn assert_unreadable(b: &FakeBucket) {
    let objects = b.objects();
    assert!(objects.keys().any(|k| k.starts_with("ops/")));
    for (key, bytes) in &objects {
        for text in PRIVATE {
            assert!(!key.contains(text), "{key} names {text}");
            assert!(!contains(bytes, text), "{key} shows {text}");
        }
    }
    let header: Value = serde_json::from_slice(&objects[HEADER_NAME]).unwrap();
    let fields = |v: &Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    let mut top = fields(&header);
    top.sort();
    assert_eq!(top, ["check", "format", "kdf", "vault_id", "version"]);
    let mut kdf = fields(&header["kdf"]);
    kdf.sort();
    assert_eq!(kdf, ["alg", "m_kib", "p", "salt", "t"]);
    assert_eq!(header["format"], "crastum-sync");
    assert_eq!(header["version"], 1);
    assert_eq!(header["kdf"]["alg"], "argon2id");
}

#[test]
fn the_bucket_shows_no_text_and_no_file_holds_a_credential() {
    const SECRETS: [&str; 3] = [
        "passphrase-CANARY-5d1e9a",
        "ACCESSKEYCANARY7f3a9c",
        "SecretCanary/9c1d+4b7e",
    ];
    let b = FakeBucket::start();
    let data = temp_dir("private");
    atlas_desktop::log::init(&data);
    let keyring: Arc<keyring_core::CredentialStore> = keyring_core::mock::Store::new().unwrap();
    let h = keyring_host(&data, &keyring);
    write_private_things(&h);
    let mut request = connection(&b, SECRETS[0], true);
    request["access_key_id"] = json!(SECRETS[1]);
    request["secret_access_key"] = json!(SECRETS[2]);
    request["remember"] = json!(true);
    ok(&h, "sync_config_save", request.clone());
    sync(&h);
    // A failure and a refusal: neither may carry a credential into the log or the page.
    b.on_request(|_| Some(Fault::Refuse(403, "AccessDenied")));
    let mut answers = vec![ok(&h, "sync_now", Value::Null).to_string()];
    let refused = err(&h, "sync_config_save", request);
    answers.push(serde_json::to_string(&refused).unwrap());
    b.heal();
    sync(&h);
    assert_unreadable(&b);
    ok(&h, "backup_export", Value::Null);

    let stored: Value = serde_json::from_str(&entry(&h, &keyring).get_password().unwrap()).unwrap();
    let master = stored["key"].as_str().unwrap().to_owned();
    let mut needles: Vec<&str> = SECRETS.to_vec();
    needles.push(&master);
    for name in ["sync_config_get", "sync_status"] {
        answers.push(ok(&h, name, Value::Null).to_string());
    }
    let logs = atlas_desktop::log::files();
    assert!(logs.iter().any(|(_, text)| text.contains("access_denied")));
    answers.extend(logs.into_iter().map(|(_, text)| text));
    for answer in &answers {
        for needle in &needles {
            assert!(!answer.contains(needle), "a credential in an answer or log");
        }
    }
    // The store is still open, so its write-ahead log is among the files.
    let mut found = Vec::new();
    files(&data, &mut found);
    for kind in ["-wal", "backups/", "fixture-backup.json", "logs/"] {
        assert!(found.iter().any(|(name, _)| name.contains(kind)), "{kind}");
    }
    for (name, bytes) in &found {
        for needle in &needles {
            assert!(!contains(bytes, needle), "a credential in {name}");
        }
    }
}

#[test]
fn a_remembered_connection_survives_a_restart_and_disconnect_forgets_it() {
    let b = FakeBucket::start();
    let keyring: Arc<keyring_core::CredentialStore> = keyring_core::mock::Store::new().unwrap();
    let data = temp_dir("remember");
    {
        let h = keyring_host(&data, &keyring);
        connect_remembering(&h, &b, true, true);
        work(&h, "before");
        sync(&h);
    }
    let other = device("remember-other");
    connect(&other, &b, false);
    work(&other, "meanwhile");
    sync(&other);
    let h = keyring_host(&data, &keyring);
    assert_eq!(ok(&h, "sync_config_get", Value::Null)["remembered"], true);
    sync(&h);
    assert_work(&h, &["before", "meanwhile"]);

    let entry = entry(&h, &keyring);
    assert!(entry.get_password().is_ok());
    assert_eq!(ok(&h, "sync_disconnect", Value::Null)["state"], "off");
    assert!(matches!(
        entry.get_password(),
        Err(keyring_core::Error::NoEntry)
    ));
    assert_work(&h, &["before", "meanwhile"]);
    drop(h);
    let h = keyring_host(&data, &keyring);
    b.take_seen();
    assert_eq!(ok(&h, "sync_now", Value::Null)["state"], "off");
    assert_eq!(b.take_seen(), []);
}

#[test]
fn without_remember_a_restart_waits_for_the_access_and_loses_no_change() {
    let b = FakeBucket::start();
    let keyring: Arc<keyring_core::CredentialStore> = keyring_core::mock::Store::new().unwrap();
    let data = temp_dir("forget");
    {
        let h = keyring_host(&data, &keyring);
        connect_remembering(&h, &b, true, false);
    }
    let h = keyring_host(&data, &keyring);
    assert_eq!(ok(&h, "sync_config_get", Value::Null)["remembered"], false);
    b.take_seen();
    let status = ok(&h, "sync_now", Value::Null);
    assert_state(&status, "attention", "needs_credentials");
    assert_eq!(b.take_seen(), []);
    work(&h, "offline");
    connect_remembering(&h, &b, false, false);
    let other = device("forget-other");
    connect(&other, &b, false);
    assert_work(&other, &["offline"]);
}

// ---- connecting again ----------------------------------------------------------------------

#[test]
fn work_done_while_disconnected_arrives_after_connecting_again() {
    let (b, one, two) = pair("again");
    work(&one, "shared");
    work(&one, "dropped");
    settle(&[&one, &two]);
    ok(&two, "sync_disconnect", Value::Null);
    work(&two, "offline");
    delete_topic(&two, "t-dropped");
    say(&two, "t-shared", "m-added", "added while disconnected.");
    work(&one, "elsewhere");
    sync(&one);
    connect(&two, &b, false);
    settle(&[&two, &one]);
    assert_work(&one, &["shared", "offline", "elsewhere"]);
    assert_once(&one, &["added while disconnected."]);
    assert!(!titles(&one).contains(&"title dropped.".to_owned()));
    assert_eq!(content(&one), content(&two));
}

#[test]
fn moving_to_a_new_bucket_fills_it_completely() {
    let (old, one, two) = pair("move");
    work(&one, "mine");
    work(&two, "theirs");
    work(&one, "dropped");
    solve(&two, "e-two");
    settle(&[&one, &two]);
    delete_topic(&one, "t-dropped");
    settle(&[&one, &two]);
    let left = old.objects();
    let new = FakeBucket::start();
    connect(&one, &new, true);
    let fresh = device("move-fresh");
    connect(&fresh, &new, false);
    settle(&[&one, &fresh]);
    assert_work(&fresh, &["mine", "theirs"]);
    assert_eq!(content(&fresh), content(&one));
    assert!(!titles(&fresh).contains(&"title dropped.".to_owned()));
    assert_eq!(export(&fresh)["reviews"], export(&one)["reviews"]);
    assert_eq!(export(&fresh)["sessions"].as_array().map(Vec::len), Some(1));
    assert_numbered(&new, 1);
    assert_eq!(old.objects(), left);
}

#[test]
fn a_replaced_store_waits_for_the_learner_and_then_joins_backup_and_bucket() {
    let (b, one, two) = pair("restore");
    work(&one, "saved");
    let backup = store(&one, |s| s.export_json(now()));
    work(&one, "later");
    settle(&[&one, &two]);
    delete_topic(&two, "t-saved");
    settle(&[&two, &one]);
    assert!(!titles(&one).contains(&"title saved.".to_owned()));

    let old = device_id(&one);
    let staged = Store::stage_restore(&backup, now()).unwrap();
    let token = store(&one, |s| s.restore_preview(&staged)).token;
    let objects = b.objects();
    b.take_seen();
    store(&one, |s| {
        s.restore(&staged, RestoreMode::Replace, &token, now())
    });
    assert_eq!(
        ok(&one, "sync_status", Value::Null)["state"],
        "paused_restore"
    );
    assert_work(&one, &["saved"]);
    assert_eq!(titles(&one), ["title saved."]);
    assert_eq!(b.take_seen(), []);
    // The other device goes on and loses nothing meanwhile.
    sync(&two);
    assert_work(&two, &["later"]);
    assert_eq!(b.objects(), objects);

    settle(&[&one, &two]);
    assert_ne!(device_id(&one), old);
    for h in [&one, &two] {
        assert_work(h, &["saved", "later"]);
    }
    assert_eq!(content(&one), content(&two));
}

#[test]
fn a_bucket_of_a_newer_version_is_left_alone() {
    let (b, one, _two) = pair("newer");
    work(&one, "held");
    b.edit(|objects| {
        let bytes = objects.get_mut(HEADER_NAME).unwrap();
        let mut header: Value = serde_json::from_slice(bytes).unwrap();
        header["version"] = json!(2);
        *bytes = serde_json::to_vec(&header).unwrap();
    });
    let (objects, before) = (b.objects(), content(&one));
    let status = ok(&one, "sync_now", Value::Null);
    assert_state(&status, "attention", "newer_format");
    let fresh = device("newer-fresh");
    let refused = connection(&b, PASSPHRASE, false);
    assert_eq!(reason(&fresh, "sync_config_save", refused), "newer_format");
    assert_eq!(b.objects(), objects);
    assert_eq!(content(&one), before);
}

#[test]
fn a_restore_before_a_restart_asks_for_the_access_and_then_goes_on() {
    let b = FakeBucket::start();
    let data = temp_dir("restore-restart");
    let backup = {
        let h = host(&data);
        work(&h, "saved");
        let backup = store(&h, |s| s.export_json(now()));
        connect(&h, &b, true);
        work(&h, "later");
        sync(&h);
        let staged = Store::stage_restore(&backup, now()).unwrap();
        let token = store(&h, |s| s.restore_preview(&staged)).token;
        store(&h, |s| {
            s.restore(&staged, RestoreMode::Replace, &token, now())
        });
        backup
    };
    assert!(!backup.contains("title later."));
    let h = host(&data);
    b.take_seen();
    let status = ok(&h, "sync_now", Value::Null);
    assert_state(&status, "paused_restore", "needs_credentials");
    assert_eq!(b.take_seen(), []);
    connect(&h, &b, false);
    assert_work(&h, &["saved", "later"]);
}

#[test]
fn a_snapshot_that_can_not_be_downloaded_does_not_stop_a_new_device() {
    let b = FakeBucket::start();
    let one = device("snap-drop-one");
    connect(&one, &b, true);
    work(&one, "all");
    sync(&one);
    b.edit(|objects| {
        objects.insert("snapshots/0000000001.bin.enc".to_owned(), vec![0; 64]);
    });
    b.on_request(|r| {
        let snapshot = r.method == "GET" && r.key.starts_with("snapshots/");
        snapshot.then_some(Fault::Drop)
    });
    let two = device("snap-drop-two");
    connect(&two, &b, false);
    assert_work(&two, &["all"]);
    assert_eq!(content(&one), content(&two));
}

#[test]
fn an_entry_the_keyring_did_not_delete_is_deleted_later() {
    let b = FakeBucket::start();
    let keyring: Arc<keyring_core::CredentialStore> = keyring_core::mock::Store::new().unwrap();
    let h = keyring_host(&temp_dir("left"), &keyring);
    let refuse_next = |e: &keyring_core::Entry| {
        let cred: &keyring_core::mock::Cred = e.as_any().downcast_ref().unwrap();
        cred.set_error(keyring_core::Error::Invalid("mock".into(), "locked".into()));
    };
    let gone =
        |e: &keyring_core::Entry| matches!(e.get_password(), Err(keyring_core::Error::NoEntry));
    connect_remembering(&h, &b, true, true);
    let first = entry(&h, &keyring);
    refuse_next(&first);
    // Connected again: the old entry could not be deleted.
    connect_remembering(&h, &b, false, true);
    let second = entry(&h, &keyring);
    assert!(first.get_password().is_ok());
    refuse_next(&second);
    assert_eq!(reason(&h, "sync_disconnect", Value::Null), "keyring_failed");
    let config = ok(&h, "sync_config_get", Value::Null);
    assert_eq!(
        (&config["configured"], &config["remembered"]),
        (&json!(false), &json!(true))
    );
    assert!(gone(&first));
    assert_eq!(ok(&h, "sync_disconnect", Value::Null)["state"], "off");
    assert!(gone(&second));
    assert_eq!(ok(&h, "sync_config_get", Value::Null)["remembered"], false);
}
