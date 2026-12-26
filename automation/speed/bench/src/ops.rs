//! What the desktop host asks the store, one closure per operation.
use atlas_core::model::UtcMillis;
use atlas_core::pack::Pack;
use atlas_store::*;
use serde_json::{Value, json};
use std::path::Path;

pub const PACKS: &[&str] = include!("../../../../packs/builtin.rs");
/// A fixed clock after the last event of the synthetic year, so that counts repeat.
pub const NOW: UtcMillis = UtcMillis(1_798_156_800_000);

pub fn packs() -> Vec<Pack> {
    PACKS.iter().map(|t| Pack::parse(t).unwrap()).collect()
}

fn keep<T: serde::Serialize>(v: T) {
    std::hint::black_box(serde_json::to_string(&v).unwrap().len());
}

pub fn open(dir: &Path) -> Store {
    let mut s = Store::open(dir, NOW).unwrap();
    s.register_builtin_packs(&packs(), NOW).unwrap();
    s
}

pub type Op = (&'static str, fn(&mut Store));

pub const READS: &[Op] = &[
    ("thread_rows", |s| keep(s.thread_rows(true).unwrap())),
    ("thread_open", |s| keep(s.thread_open("own-3").unwrap())),
    ("thread_memory", |s| {
        drop(std::hint::black_box(s.thread_memory("own-3", 12)))
    }),
    ("review_queue", |s| {
        keep(s.review_queue(None, None, NOW).unwrap())
    }),
    ("skill_list", |s| keep(s.skill_list(None, NOW).unwrap())),
    ("goal_list", |s| keep(s.goal_list(None, NOW).unwrap())),
    ("calibration", |s| keep(s.calibration().unwrap())),
    ("knowledge_map", |s| {
        keep(s.knowledge_map("atlas.sine", 1).unwrap())
    }),
    ("export_json", |s| {
        drop(std::hint::black_box(s.export_json(NOW).unwrap()))
    }),
];

fn draft(s: &mut Store) {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let seq = 2 * NOW.0 as u64 + SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let st = ThreadStateSave {
        thread_id: "own-3".into(),
        seq,
        note: String::new(),
        draft: "d".into(),
        scene: Value::Null,
        view: Value::Null,
    };
    s.thread_state_save(&st, NOW).unwrap();
}

fn pref(s: &mut Store) {
    s.preferences_update(
        &serde_json::from_value(json!({"grid": false})).unwrap(),
        NOW,
    )
    .unwrap();
}

pub const WRITES: &[Op] = &[("write_draft", draft), ("write_preference", pref)];
