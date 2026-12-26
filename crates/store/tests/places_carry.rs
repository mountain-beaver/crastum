//! An app that does not know a kind or a field of a register keeps it and passes it on
//! (docs/sync.md, Versions). Folders, places and goals rely on it: they travel as registers
//! an earlier app has no screen for. This file was run on the code before migration 11 too.

mod common;

use atlas_store::sync::{Batch, Event, Hlc, Snapshot, parse_plain};
use common::*;
use serde_json::{Value, json};

fn field(kind: &str, id: &str, name: &str, value: Value, n: u32) -> Event {
    Event::Field {
        kind: kind.into(),
        id: id.into(),
        field: name.into(),
        hlc: Hlc::new(T0, n, "dev-new"),
        value,
    }
}

fn through_json<T: serde::Serialize + serde::de::DeserializeOwned>(x: &T) -> T {
    parse_plain(&serde_json::to_vec(x).unwrap()).unwrap()
}

#[test]
fn what_this_app_does_not_know_is_carried_on() {
    let mut s = mem();
    s.sync_journal_start("dev-old", at(0)).unwrap();
    s.thread_create(&own("t-own", "Bird migration"), at(1))
        .unwrap();
    let sent = vec![
        field("later_kind", "x-1", "name", json!("Finals"), 1),
        field("later_kind", "x-1", "later", json!({"a": [1, null]}), 2),
        field("thread", "t-own", "later_field", json!({"b": 1}), 3),
        // A topic that is not here yet.
        field("thread", "t-far", "later_field", json!("c"), 4),
    ];
    let batch = Batch {
        v: 1,
        device: "dev-new".into(),
        seq: 1,
        events: sent.clone(),
    };
    s.sync_apply_batch("dev-new", 1, "ops/dev-new/1", through_json(&batch), at(2))
        .unwrap();
    // A change of its own afterwards does not disturb them.
    s.thread_rename("t-own", "Birds", at(3)).unwrap();
    let snapshot: Snapshot = through_json(&s.sync_snapshot(1).unwrap());
    assert_eq!(snapshot.v, 1);
    for e in &sent {
        assert!(snapshot.events.contains(e), "{e:?}");
    }
    // A third device that starts from the snapshot has them too.
    let mut c = mem();
    c.sync_journal_start("dev-third", at(4)).unwrap();
    c.sync_apply_snapshot(snapshot, at(4)).unwrap();
    let again = c.sync_snapshot(2).unwrap();
    for e in &sent {
        assert!(again.events.contains(e), "{e:?}");
    }
}
