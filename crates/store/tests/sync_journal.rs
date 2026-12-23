//! The sync journal (docs/sync.md, Journal): what is recorded, when, and what is not.

use atlas_core::model::UtcMillis;
use atlas_store::sync::{Batch, Event, NOTE_SEPARATOR};
use atlas_store::*;

const DAY: i64 = 1_797_400_000_000;

fn at(n: i64) -> UtcMillis {
    UtcMillis(DAY + n * 1000)
}

fn topic(id: &str) -> NewThread {
    NewThread {
        id: id.into(),
        subject: "math".into(),
        title: "Limits".into(),
        kind: ThreadKind::Own,
        topic: None,
    }
}

fn message(id: &str, status: MessageStatus, body: &str) -> NewMessage {
    NewMessage {
        id: id.into(),
        thread_id: "t".into(),
        kind: MessageKind::Tutor,
        body: body.into(),
        attachment: None,
        status,
    }
}

fn note(body: &str) -> Note {
    Note {
        id: "n-t".into(),
        topic: None,
        thread_id: Some("t".into()),
        body: body.into(),
        updated_utc: 0,
    }
}

fn started() -> Store {
    let mut s = Store::open_in_memory(at(0)).unwrap();
    s.sync_journal_start("d1", at(0)).unwrap();
    s
}

/// Seals and confirms everything that is ready.
fn drain(s: &mut Store, now: UtcMillis) -> Vec<Event> {
    let mut out = Vec::new();
    while let Some(b) = s
        .sync_next_batch(now, |_, plain| Ok(plain.to_vec()))
        .unwrap()
    {
        let batch: Batch = serde_json::from_slice(&b.bytes).unwrap();
        assert_eq!(batch.seq, b.seq);
        out.extend(batch.events);
        s.sync_batch_sent(b.seq, now).unwrap();
    }
    out
}

fn fields(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Field { kind, field, .. } => Some(format!("{kind}.{field}")),
            _ => None,
        })
        .collect()
}

#[test]
fn without_a_first_connection_nothing_is_recorded() {
    let mut s = Store::open_in_memory(at(0)).unwrap();
    s.thread_create(&topic("t"), at(1)).unwrap();
    s.note_save(&note("a"), at(2)).unwrap();
    s.thread_delete("t", at(3)).unwrap();
    assert_eq!(s.sync_waiting_out().unwrap(), 0);
}

#[test]
fn a_change_is_recorded_with_its_transaction_and_a_failed_one_is_not() {
    let mut s = started();
    s.inject_failure(Some(FailPoint::BeforeCommit));
    assert!(s.thread_create(&topic("t"), at(1)).is_err());
    s.inject_failure(None);
    assert_eq!(s.sync_waiting_out().unwrap(), 0);
    s.thread_create(&topic("t"), at(2)).unwrap();
    let events = drain(&mut s, at(3));
    assert!(fields(&events).contains(&"thread.created".to_owned()));
    assert_eq!(s.sync_waiting_out().unwrap(), 0);
    // Only the changed field travels; a pin is not activity.
    s.thread_pin("t", true, at(4)).unwrap();
    assert_eq!(fields(&drain(&mut s, at(5))), ["thread.pinned"]);
    s.thread_pin("t", true, at(6)).unwrap();
    assert_eq!(s.sync_waiting_out().unwrap(), 0);
}

#[test]
fn a_sealed_batch_is_offered_again_with_the_same_bytes_until_it_is_confirmed() {
    let mut s = started();
    s.thread_create(&topic("t"), at(1)).unwrap();
    let mut n = 0u8;
    let mut seal = |s: &mut Store| {
        n += 1;
        let tag = n;
        s.sync_next_batch(at(2), move |_, _| Ok(vec![tag]))
            .unwrap()
            .unwrap()
    };
    let first = seal(&mut s);
    assert_eq!(seal(&mut s), first);
    s.sync_batch_sent(first.seq, at(3)).unwrap();
    // The clock went back a day: the next name still sorts after the first.
    s.thread_pin("t", true, at(4)).unwrap();
    let next = s
        .sync_next_batch(UtcMillis(DAY - 86_400_000), |_, _| Ok(vec![9]))
        .unwrap()
        .unwrap();
    assert_eq!(next.seq, first.seq + 1);
    assert!(next.key > first.key);
}

#[test]
fn a_failed_seal_keeps_the_changes() {
    let mut s = started();
    s.thread_create(&topic("t"), at(1)).unwrap();
    let before = s.sync_waiting_out().unwrap();
    assert!(
        s.sync_next_batch(at(2), |_, _| Err(StoreError::WriteFailed))
            .is_err()
    );
    assert_eq!(s.sync_waiting_out().unwrap(), before);
}

#[test]
fn an_arriving_reply_is_sent_once_it_is_complete_or_quiet() {
    let mut s = started();
    s.thread_create(&topic("t"), at(1)).unwrap();
    drain(&mut s, at(1));
    let messages = |e: Vec<Event>| {
        e.into_iter()
            .filter_map(|e| match e {
                Event::Message { message, .. } => Some(message.body),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let part = |b| message("m", MessageStatus::Interrupted, b);
    s.message_reply_save(&part("one"), at(2)).unwrap();
    assert!(messages(drain(&mut s, at(3))).is_empty());
    s.message_reply_save(&part("one two"), at(4)).unwrap();
    assert_eq!(messages(drain(&mut s, at(40))), ["one two"]);
    s.message_reply_save(&message("m", MessageStatus::Complete, "all"), at(41))
        .unwrap();
    assert_eq!(messages(drain(&mut s, at(42))), ["all"]);
}

#[test]
fn a_save_over_an_older_text_keeps_the_newer_one_beside_it() {
    let mut s = started();
    s.thread_create(&topic("t"), at(1)).unwrap();
    s.note_save(&note("one"), at(2)).unwrap();
    s.note_save_over(&note("two"), Some("one"), at(3)).unwrap();
    // This screen still shows "one": it never saw "two".
    let kept = s
        .note_save_over(&note("three"), Some("one"), at(4))
        .unwrap();
    assert_eq!(kept.body, format!("three{NOTE_SEPARATOR}two"));
    assert_eq!(s.notes().unwrap()[0].body, kept.body);
    let edited = s
        .note_save_over(&note("both"), Some(&kept.body), at(5))
        .unwrap();
    assert_eq!(edited.body, "both");
    s.note_delete("n-t", at(6)).unwrap();
    let last = drain(&mut s, at(7));
    let Some(Event::Note { heads, .. }) = last.iter().find(|e| matches!(e, Event::Note { .. }))
    else {
        panic!("no note event")
    };
    assert_eq!(heads.len(), 1);
    assert_eq!(heads[0].body, None);
}

#[test]
fn a_deleted_topic_leaves_a_tombstone_and_its_unsent_messages_still_travel() {
    let mut s = started();
    s.thread_create(&topic("t"), at(1)).unwrap();
    s.message_append(&message("m", MessageStatus::Complete, "kept"), at(2))
        .unwrap();
    s.thread_delete("t", at(3)).unwrap();
    let events = drain(&mut s, at(4));
    assert!(fields(&events).contains(&"thread.deleted".to_owned()));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Message { message, .. } if message.body == "kept"))
    );
}

#[test]
fn rows_from_before_the_first_connection_are_adopted_once() {
    let mut s = Store::open_in_memory(at(0)).unwrap();
    s.thread_create(&topic("t"), at(1)).unwrap();
    for i in 0..3 {
        let m = message(&format!("m{i}"), MessageStatus::Complete, "x");
        // A clock that went back does not change the order of the conversation.
        s.message_append(&m, at(10 - i)).unwrap();
    }
    s.note_save(&note("a"), at(20)).unwrap();
    s.sync_journal_start("d1", at(30)).unwrap();
    s.sync_adopt(false, at(30)).unwrap();
    let mut orders: Vec<(String, String)> = drain(&mut s, at(31))
        .into_iter()
        .filter_map(|e| match e {
            Event::Message { order, message, .. } => Some((order.as_str().to_owned(), message.id)),
            _ => None,
        })
        .collect();
    orders.sort();
    let ids: Vec<_> = orders.iter().map(|o| o.1.as_str()).collect();
    assert_eq!(ids, ["m0", "m1", "m2"]);
    s.sync_adopt(false, at(32)).unwrap();
    assert_eq!(s.sync_waiting_out().unwrap(), 0);
}

#[test]
fn a_replace_restore_deletes_nothing_elsewhere_and_waits_for_the_learner() {
    let mut s = started();
    s.thread_create(&topic("t"), at(1)).unwrap();
    let backup = s.export_json(at(2)).unwrap();
    s.thread_create(&topic("later"), at(3)).unwrap();
    drain(&mut s, at(4));
    let staged = Store::stage_restore(&backup, at(5)).unwrap();
    let token = s.restore_preview(&staged).unwrap().token;
    s.restore(&staged, RestoreMode::Replace, &token, at(6))
        .unwrap();
    assert!(s.sync_paused().unwrap());
    assert_eq!(s.sync_waiting_out().unwrap(), 0, "no tombstone for `later`");
    // Work goes on meanwhile and is found when the learner continues.
    s.thread_create(&topic("during"), at(7)).unwrap();
    assert_eq!(s.sync_waiting_out().unwrap(), 0);
    s.sync_resume("d2", at(8)).unwrap();
    s.sync_adopt(true, at(8)).unwrap();
    assert!(!s.sync_paused().unwrap());
    let events = drain(&mut s, at(9));
    assert!(!fields(&events).contains(&"thread.deleted".to_owned()));
    for id in ["t", "during"] {
        assert!(events.iter().any(|e| matches!(e,
            Event::Field { id: x, field, hlc, .. } if x == id && field == "act:" && hlc.ms() >= at(8).0)));
    }
}

#[test]
fn a_merge_restore_travels_like_a_change() {
    let mut other = Store::open_in_memory(at(0)).unwrap();
    other.thread_create(&topic("t"), at(1)).unwrap();
    let backup = other.export_json(at(2)).unwrap();
    let mut s = started();
    let staged = Store::stage_restore(&backup, at(3)).unwrap();
    let token = s.restore_preview(&staged).unwrap().token;
    s.restore(&staged, RestoreMode::Merge, &token, at(4))
        .unwrap();
    assert!(fields(&drain(&mut s, at(5))).contains(&"thread.created".to_owned()));
}
