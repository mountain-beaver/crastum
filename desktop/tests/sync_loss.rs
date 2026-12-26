//! A promise of docs/sync.md through the host's commands: what the learner wrote and a deletion
//! on another computer had not seen stays.

mod common;
#[path = "../examples/fake_bucket.rs"]
mod fake_bucket;

use common::fixture_host::Host;
use common::{host, ok, temp_dir};
use fake_bucket::FakeBucket;
use serde_json::{Value, json};

fn connect(h: &Host, b: &FakeBucket, create: bool) {
    ok(
        h,
        "sync_config_save",
        json!({"endpoint": b.endpoint, "bucket": "test", "region": "auto",
               "access_key_id": "test-id", "secret_access_key": "test-secret",
               "passphrase": "correct horse battery", "create": create, "remember": false}),
    );
    sync(h);
}

fn sync(h: &Host) -> Value {
    let status = ok(h, "sync_now", Value::Null);
    assert_eq!(status["state"], "idle", "{status}");
    status
}

fn say(h: &Host, thread: &str, id: &str) {
    ok(
        h,
        "message_append",
        json!({"id": id, "thread_id": thread, "kind": "learner", "body": id, "status": "complete"}),
    );
}

fn pair(tag: &str) -> (FakeBucket, Host, Host) {
    let b = FakeBucket::start();
    let one = host(&temp_dir(&format!("{tag}-one")));
    let two = host(&temp_dir(&format!("{tag}-two")));
    ok(
        &one,
        "thread_create",
        json!({"id": "t", "subject": "mine", "title": "Birds", "kind": "own", "topic": null}),
    );
    say(&one, "t", "first");
    connect(&one, &b, true);
    connect(&two, &b, false);
    (b, one, two)
}

fn shows(h: &Host, text: &str) -> bool {
    let threads = ok(h, "thread_list", json!({"include_archived": true}));
    threads.as_array().unwrap().iter().any(|t| {
        ok(h, "thread_open", json!({"thread_id": t["id"]}))["messages"]
            .to_string()
            .contains(text)
    })
}

#[test]
fn work_a_deletion_had_not_seen_stays() {
    let (_b, one, two) = pair("unseen");
    say(&two, "t", "a-long-thought");
    std::thread::sleep(std::time::Duration::from_millis(5));
    ok(&one, "thread_delete", json!({"thread_id": "t"}));
    for _ in 0..3 {
        sync(&one);
        sync(&two);
    }
    assert!(
        shows(&two, "a-long-thought"),
        "the message is gone from the computer it was written on"
    );
}
