//! What the host builds the cycle on (docs/sync.md, "Cycle"): connecting, moving to another
//! vault, when a snapshot is due, which writes should not wait, and saves over a text the
//! screen has not refreshed.

mod common;

use atlas_core::model::UtcMillis;
use atlas_store::sync::{Batch, Link, NOTE_SEPARATOR, SNAPSHOT_EVERY, parse_plain};
use atlas_store::*;
use common::*;

fn link(vault: &str) -> Link {
    Link {
        endpoint: "https://storage.test".into(),
        bucket: "b".into(),
        region: "auto".into(),
        vault_id: vault.into(),
        secret_id: "s1".into(),
        remember: false,
    }
}

fn own(id: &str) -> NewThread {
    NewThread {
        id: id.into(),
        subject: "mine".into(),
        title: id.into(),
        kind: ThreadKind::Own,
        topic: None,
    }
}

fn note(body: &str) -> Note {
    Note {
        id: "n".into(),
        topic: None,
        thread_id: None,
        body: body.into(),
        updated_utc: 0,
    }
}

fn message(id: &str, status: MessageStatus) -> NewMessage {
    NewMessage {
        id: id.into(),
        thread_id: "t".into(),
        kind: MessageKind::Tutor,
        body: "x".into(),
        attachment: None,
        status,
    }
}

/// A connected device whose first exchange is over.
fn connected(device: &str, now: UtcMillis) -> Store {
    let mut s = mem();
    s.sync_connect(&link("v1"), device, now).unwrap();
    s.sync_adopt(false, now).unwrap();
    s
}

type Sent = Vec<(u64, String, Batch)>;

fn send(s: &mut Store, now: UtcMillis) -> Sent {
    let mut out = Vec::new();
    while let Some(x) = s.sync_next_batch(now, |_, p| Ok(p.to_vec())).unwrap() {
        s.sync_batch_sent(x.seq, now).unwrap();
        out.push((x.seq, x.key, parse_plain(&x.bytes).unwrap()));
    }
    out
}

fn read(s: &mut Store, device: &str, sent: Sent, now: UtcMillis) {
    for (seq, key, batch) in sent {
        s.sync_apply_batch(device, seq, &key, batch, now).unwrap();
    }
}

fn titles(s: &mut Store) -> Vec<String> {
    let all = s.thread_list(true).unwrap();
    let mut titles: Vec<String> = all.into_iter().map(|t| t.title).collect();
    titles.sort();
    titles
}

#[test]
fn connecting_again_keeps_the_device_and_another_vault_gets_everything() {
    let mut a = connected("a", at(1));
    a.thread_create(&own("t"), at(2)).unwrap();
    send(&mut a, at(3));
    a.sync_disconnected(at(4)).unwrap();
    assert_eq!(a.sync_link().unwrap(), Some((link("v1"), false)));
    a.thread_create(&own("offline"), at(5)).unwrap();
    a.sync_connect(&link("v1"), "unused", at(6)).unwrap();
    assert_eq!(a.sync_position().unwrap().unwrap().device, "a");
    let sent = send(&mut a, at(7));
    assert_eq!(sent.len(), 1, "only what is new since the disconnect");
    assert_eq!(sent[0].0, 2);

    a.sync_connect(&link("v2"), "a2", at(8)).unwrap();
    let me = a.sync_position().unwrap().unwrap();
    assert_eq!((me.device.as_str(), me.seq), ("a2", 0));
    let mut b = connected("b", at(9));
    read(&mut b, "a2", send(&mut a, at(10)), at(11));
    assert_eq!(titles(&mut b), ["offline", "t"]);
    // What came over the earlier vault and still waits travels only in a snapshot.
    assert!(a.sync_snapshot_due().unwrap());
}

#[test]
fn a_restore_goes_on_as_active_also_after_a_restart_before_the_first_pull_ended() {
    let mut a = connected("a", at(1));
    a.thread_create(&own("t"), at(2)).unwrap();
    let backup = a.export_json(at(3)).unwrap();
    let mut b = connected("b", at(3));
    read(&mut b, "a", send(&mut a, at(4)), at(4));
    b.thread_delete("t", at(5)).unwrap();
    let deleted = send(&mut b, at(6));
    let staged = Store::stage_restore(&backup, at(7)).unwrap();
    let token = a.restore_preview(&staged).unwrap().token;
    a.restore(&staged, RestoreMode::Replace, &token, at(7))
        .unwrap();
    assert!(a.sync_paused().unwrap());
    a.sync_resume("a2", at(8)).unwrap();
    // The host restarted here: it no longer knows that this was a restore.
    read(&mut a, "b", deleted, at(9));
    a.sync_adopt(false, at(9)).unwrap();
    assert_eq!(titles(&mut a), ["t"]);
    read(&mut b, "a2", send(&mut a, at(10)), at(11));
    assert_eq!(titles(&mut b), ["t"], "the topic is back on every device");
}

#[test]
fn a_snapshot_is_due_after_many_batches_once_everything_is_sent_and_read() {
    let mut a = connected("a", at(1));
    for n in 1..SNAPSHOT_EVERY {
        a.sync_apply_batch(
            "b",
            n as u64,
            &format!("k{n:05}"),
            Batch {
                v: 1,
                device: "b".into(),
                seq: n as u64,
                events: vec![],
            },
            at(2),
        )
        .unwrap();
    }
    assert!(!a.sync_snapshot_due().unwrap());
    a.thread_create(&own("t"), at(3)).unwrap();
    assert!(!a.sync_snapshot_due().unwrap(), "a change is not sent yet");
    send(&mut a, at(4));
    assert!(a.sync_snapshot_due().unwrap());
    a.sync_peer_code("b", Some("corrupt_object"), at(5))
        .unwrap();
    assert!(!a.sync_snapshot_due().unwrap(), "a device is not read");
    a.sync_peer_code("b", None, at(5)).unwrap();
    a.sync_snapshot_failed(at(6)).unwrap();
    assert!(!a.sync_snapshot_due().unwrap(), "not again at once");
    a.sync_snapshot_seen(4, at(7)).unwrap();
    assert_eq!(a.sync_snapshot_rev().unwrap(), 4);
    // A device that starts from the snapshot counts from there.
    let snapshot = a.sync_snapshot(5).unwrap();
    let mut c = connected("c", at(8));
    c.sync_apply_snapshot(snapshot, at(8)).unwrap();
    assert_eq!(c.sync_snapshot_rev().unwrap(), 5);
    assert!(!c.sync_snapshot_due().unwrap());
}

#[test]
fn a_second_object_with_the_last_number_is_read_too() {
    let (mut a, mut b) = (connected("a", at(1)), connected("a", at(1)));
    let mut c = connected("c", at(1));
    a.thread_create(&own("one"), at(2)).unwrap();
    b.thread_create(&own("two"), at(3)).unwrap();
    // Two copies of one database wrote batch 1 in the same moment.
    let (x, y) = (send(&mut a, at(4)), send(&mut b, at(5)));
    assert!(x[0].0 == y[0].0 && x[0].1 < y[0].1);
    read(&mut c, "a", x.clone(), at(6));
    read(&mut c, "a", y, at(6));
    assert_eq!(titles(&mut c), ["one", "two"]);
    read(&mut c, "a", x, at(7));
    assert_eq!(c.sync_peers().unwrap()[0].seq, 1);
}

#[test]
fn only_changes_worth_a_run_ask_for_one() {
    let mut s = mem();
    s.thread_create(&own("t"), at(1)).unwrap();
    assert!(!s.sync_take_unsent(), "without a connection nobody is told");
    s.sync_connect(&link("v1"), "a", at(2)).unwrap();
    s.sync_adopt(false, at(2)).unwrap();
    s.sync_take_unsent();
    s.thread_rename("t", "New", at(3)).unwrap();
    assert!(s.sync_take_unsent());
    assert!(!s.sync_take_unsent(), "told once");
    let slider = ThreadStateSave {
        thread_id: "t".into(),
        seq: 1,
        note: String::new(),
        draft: String::new(),
        scene: serde_json::json!({"param": 30}),
        view: serde_json::Value::Null,
    };
    s.thread_state_save(&slider, at(4)).unwrap();
    assert!(!s.sync_take_unsent(), "activity waits for the next run");
    s.message_append(&message("m", MessageStatus::Interrupted), at(5))
        .unwrap();
    assert!(!s.sync_take_unsent(), "a reply that is still arriving");
    s.message_append(&message("m2", MessageStatus::Complete), at(6))
        .unwrap();
    assert!(s.sync_take_unsent());
}

#[test]
fn deleting_the_text_on_screen_keeps_one_that_was_not_shown() {
    let (mut a, mut b) = (connected("a", at(1)), connected("b", at(1)));
    a.note_save(&note("first"), at(2)).unwrap();
    read(&mut b, "a", send(&mut a, at(3)), at(3));
    b.note_save(&note("from b"), at(4)).unwrap();
    read(&mut a, "b", send(&mut b, at(5)), at(5));
    // The screen of `a` still shows "first".
    let left = a.note_delete_over("n", Some("first"), at(6)).unwrap();
    assert_eq!(left.unwrap().body, "from b");
    read(&mut b, "a", send(&mut a, at(7)), at(7));
    for s in [&mut a, &mut b] {
        assert_eq!(s.notes().unwrap()[0].body, "from b");
    }
    // Shown and deleted: gone on both. A screen that did not notice is not an error.
    assert_eq!(a.note_delete_over("n", Some("from b"), at(8)), Ok(None));
    read(&mut b, "a", send(&mut a, at(9)), at(9));
    assert!(b.notes().unwrap().is_empty());
    assert_eq!(b.note_delete_over("n", Some("from b"), at(10)), Ok(None));
    assert_eq!(
        b.note_delete_over("n", None, at(10)).unwrap_err().code(),
        "not_found"
    );
}

#[test]
fn deleting_one_of_two_texts_written_at_once_keeps_the_other() {
    let (mut a, mut b) = (connected("a", at(1)), connected("b", at(1)));
    a.note_save(&note("mine"), at(2)).unwrap();
    b.note_save(&note("theirs"), at(3)).unwrap();
    read(&mut a, "b", send(&mut b, at(4)), at(4));
    assert_eq!(
        a.notes().unwrap()[0].body,
        format!("theirs{NOTE_SEPARATOR}mine")
    );
    let left = a.note_delete_over("n", Some("mine"), at(5)).unwrap();
    assert_eq!(left.unwrap().body, "theirs");
}
