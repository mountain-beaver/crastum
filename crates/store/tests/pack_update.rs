//! A new revision of a built-in pack keeps the learner's history and cards
//! (packs/retired.rs): on the same device, from a backup and over the sync.

mod common;

use atlas_core::model::{Mode, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::review::DAY_MS;
use atlas_store::sync::{Batch, parse_plain};
use atlas_store::*;
use common::*;
use serde_json::json;

const OLD: &[&str] = include!("../../../packs/retired.rs");
const NEW: &[&str] = include!("../../../packs/builtin.rs");

fn parsed(texts: &[&str]) -> Vec<Pack> {
    texts.iter().map(|t| Pack::parse(t).unwrap()).collect()
}

/// The build before the update: rev 1 of the packs under test.
fn before(s: &mut Store) {
    s.register_builtin_packs(&parsed(OLD), at(0)).unwrap();
}

/// The build after it, registering as the desktop host does.
fn after(s: &mut Store) {
    before(s);
    s.register_builtin_packs(&parsed(NEW), at(0)).unwrap();
}

fn skills(s: &mut Store) -> usize {
    s.skill_list(None, at(30)).unwrap().len()
}

/// Two solved tasks on the old build: two review cards.
fn study(s: &mut Store) {
    s.thread_create(&lesson("t-a", "Lines"), at(1)).unwrap();
    for (id, pack, task, answer_) in [
        (
            "s-slope",
            "atlas.slope",
            "rise-over-run",
            json!({"kind": "numeric", "value": 2}),
        ),
        (
            "s-parabola",
            "atlas.parabola",
            "vertex-x",
            json!({"kind": "integer", "value": 3}),
        ),
    ] {
        s.session_begin("t-a", id, (pack, 1), task, Mode::Guided, 0, at(2))
            .unwrap();
        s.attempt_submit(id, &format!("ce-{id}"), answer(answer_), at(3))
            .unwrap();
    }
    assert_eq!(skills(s), 2);
}

#[test]
fn every_task_of_a_retired_revision_is_still_there() {
    let mut new = parsed(NEW);
    new.push(atlas_core::lab::solids_pack().unwrap());
    for old in parsed(OLD) {
        let now = new.iter().find(|p| p.id() == old.id()).expect("same pack");
        assert!(now.rev().0 > old.rev().0, "{}", old.id().as_str());
        for view in old.summary().tasks {
            let was = old.resolve(&view.id).unwrap();
            let is = now
                .resolve(&view.id)
                .expect("a card is keyed by pack and task");
            assert_eq!(was.answer.kind_name(), is.answer.kind_name());
        }
    }
}

#[test]
fn cards_stay_after_the_update_and_are_reviewed_on_the_new_revision() {
    let dir = fresh_dir("pack-update");
    let mut s = Store::open(&dir, at(0)).unwrap();
    before(&mut s);
    study(&mut s);
    drop(s);

    let mut s = Store::open(&dir, at(10)).unwrap();
    after(&mut s);
    assert_eq!(skills(&mut s), 2);
    // The old session is read, and begun again only at its own revision.
    s.session_open("s-slope").unwrap();
    let again = |s: &mut Store, rev| {
        s.session_begin(
            "t-a",
            "s-slope",
            ("atlas.slope", rev),
            "rise-over-run",
            Mode::Guided,
            0,
            at(11),
        )
    };
    assert!(again(&mut s, 2).is_err());
    again(&mut s, 1).unwrap();

    let later = UtcMillis(at(0).0 + 40 * DAY_MS);
    let queue = s.review_queue(None, None, later).unwrap();
    let item = queue
        .items
        .iter()
        .find(|q| q.item.task.as_str() == "rise-over-run")
        .expect("the card is due");
    assert_eq!((item.pack_rev, item.variant), (2, 1));
    let out = s
        .review_answer(
            ReviewAnswerRequest {
                client_event: "ce-review".into(),
                pack_id: "atlas.slope".into(),
                pack_rev: item.pack_rev,
                task_id: "rise-over-run".into(),
                variant: item.variant,
                kind: item.item.kind,
                answer: answer(json!({"kind": "numeric", "value": 4})),
                evidence: None,
            },
            later,
        )
        .unwrap();
    assert!(out.receipt.correct);
    assert_eq!(skills(&mut s), 2);
}

#[test]
fn a_backup_from_the_old_build_restores_on_a_new_device() {
    let mut old = Store::open_in_memory(at(0)).unwrap();
    before(&mut old);
    study(&mut old);
    let text = old.export_json(at(20)).unwrap();
    for mode in [RestoreMode::Replace, RestoreMode::Merge] {
        let mut s = Store::open_in_memory(at(0)).unwrap();
        after(&mut s);
        let staged = Store::stage_restore(&text, at(21)).unwrap();
        let preview = s.restore_preview(&staged).unwrap();
        s.restore(&staged, mode, &preview.token, at(22)).unwrap();
        assert_eq!(skills(&mut s), 2);
    }
    // Why the old bodies are shipped: without them the backup is refused.
    let mut bare = Store::open_in_memory(at(0)).unwrap();
    bare.register_builtin_packs(&parsed(NEW), at(0)).unwrap();
    let staged = Store::stage_restore(&text, at(21)).unwrap();
    let preview = bare.restore_preview(&staged).unwrap();
    assert!(
        bare.restore(&staged, RestoreMode::Replace, &preview.token, at(22))
            .is_err()
    );
}

#[test]
fn cards_of_the_old_build_reach_a_new_device_over_the_sync() {
    let mut old = Store::open_in_memory(at(0)).unwrap();
    before(&mut old);
    old.sync_journal_start("device-a", at(0)).unwrap();
    old.sync_adopt(false, at(0)).unwrap();
    study(&mut old);
    let mut sent = Vec::new();
    while let Some(x) = old.sync_next_batch(at(20), |_, p| Ok(p.to_vec())).unwrap() {
        old.sync_batch_sent(x.seq, at(20)).unwrap();
        sent.push(x);
    }
    let mut s = Store::open_in_memory(at(0)).unwrap();
    after(&mut s);
    s.sync_journal_start("device-b", at(0)).unwrap();
    s.sync_adopt(false, at(0)).unwrap();
    for x in sent {
        let batch: Batch = parse_plain(&x.bytes).unwrap();
        s.sync_apply_batch("device-a", x.seq, &x.key, batch, at(21))
            .unwrap();
    }
    assert_eq!(skills(&mut s), 2);
}
