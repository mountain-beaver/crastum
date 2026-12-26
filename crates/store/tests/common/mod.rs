//! Shared fixtures for the store tests. Data is synthetic: no personal data.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use atlas_core::answer::Answer;
use atlas_core::assessment::AssessmentKind;
use atlas_core::model::{Mode, UtcMillis};
use atlas_core::pack::Pack;
use atlas_store::*;
use serde_json::json;

pub const SINE: &str = include_str!("../../../../packs/sine.json");
/// The store tests name revision 1: the parabola pack as it was then (packs/retired.rs).
pub const PARABOLA: &str = include_str!("../../../../packs/retired/parabola.r1.json");

/// A fixed instant: 2026-12-16 09:00 UTC.
pub const T0: i64 = 1_797_411_600_000;

pub fn at(minutes: i64) -> UtcMillis {
    UtcMillis(T0 + minutes * 60_000)
}

pub fn sine() -> Pack {
    Pack::parse(SINE).expect("sine pack")
}

pub fn parabola() -> Pack {
    Pack::parse(PARABOLA).expect("parabola pack")
}

/// The built-in packs the test stores ship (as the desktop host registers them).
pub fn builtins() -> Vec<Pack> {
    vec![sine(), parabola()]
}

/// An in-memory store with the built-in packs registered.
pub fn mem() -> Store {
    let mut s = Store::open_in_memory(at(0)).unwrap();
    s.register_builtin_packs(&builtins(), at(0)).unwrap();
    s
}

/// A file store with the built-in packs registered, as the host opens it.
pub fn open(dir: &std::path::Path, now: UtcMillis) -> Store {
    let mut s = Store::open(dir, now).unwrap();
    s.register_builtin_packs(&builtins(), now).unwrap();
    s
}

pub fn answer(v: serde_json::Value) -> Answer {
    serde_json::from_value(v).expect("answer")
}

/// A fresh directory under Cargo's target tmp dir (never reused, never deleted).
pub fn fresh_dir(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "store-{name}-{}-{stamp}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn lesson(id: &str, title: &str) -> NewThread {
    NewThread {
        id: id.into(),
        subject: "math".into(),
        title: title.into(),
        kind: ThreadKind::Lesson,
        topic: Some("sine".into()),
    }
}

pub fn own(id: &str, title: &str) -> NewThread {
    NewThread {
        id: id.into(),
        subject: "mine".into(),
        title: title.into(),
        kind: ThreadKind::Own,
        topic: None,
    }
}

pub fn state(thread: &str, seq: u64, note: &str, draft: &str, angle: i64) -> ThreadStateSave {
    ThreadStateSave {
        thread_id: thread.into(),
        seq,
        note: note.into(),
        draft: draft.into(),
        scene: json!({"angle": angle}),
        view: json!({"table_open": true}),
    }
}

/// A store holding a bit of everything: two threads (lesson and own topic), working
/// states with a private note and drafts, a library note, a guided session with a wrong
/// then a correct attempt and a hint, an interrupted exam with partial input, a plan with
/// two revisions and some preferences.
pub fn populate(s: &mut Store) {
    s.pack_register(&sine(), at(0)).unwrap();
    s.thread_create(&lesson("t-sine", "Sine as height"), at(1))
        .unwrap();
    s.thread_create(&own("t-own", "Bird migration"), at(2))
        .unwrap();
    s.session_begin(
        "t-sine",
        "s-1",
        ("atlas.sine", 1),
        "sine-30",
        Mode::Guided,
        7,
        at(3),
    )
    .unwrap();
    s.thread_state_save(
        &state("t-sine", 1, "sin is the height", "why 0.5?", 58),
        at(4),
    )
    .unwrap();
    s.thread_state_save(&state("t-own", 1, "", "where do they go", 0), at(5))
        .unwrap();
    s.message_append(
        &NewMessage {
            id: "m-1".into(),
            thread_id: "t-sine".into(),
            kind: MessageKind::Learner,
            body: "What is sin 30?".into(),
            attachment: Some(json!({"angle": 30})),
            status: MessageStatus::Complete,
        },
        at(5),
    )
    .unwrap();
    s.message_append(
        &NewMessage {
            id: "m-2".into(),
            thread_id: "t-sine".into(),
            kind: MessageKind::Tutor,
            body: "Look at the **height**.".into(),
            attachment: None,
            status: MessageStatus::Interrupted,
        },
        at(6),
    )
    .unwrap();
    s.attempt_submit(
        "s-1",
        "e-1",
        answer(json!({"kind":"numeric","value":0.8})),
        at(7),
    )
    .unwrap();
    s.hint_request("s-1", "h-1", at(8)).unwrap();
    s.attempt_submit(
        "s-1",
        "e-2",
        answer(json!({"kind":"numeric","value":0.5})),
        at(9),
    )
    .unwrap();
    s.note_save(
        &Note {
            id: "n-1".into(),
            topic: Some("sine".into()),
            thread_id: None,
            body: "Unit circle: x = cos, y = sin".into(),
            updated_utc: 0,
        },
        at(10),
    )
    .unwrap();
    s.run_start(
        "r-exam",
        Some("t-sine"),
        AssessmentKind::Exam,
        ("atlas.sine", 1),
        11,
        at(11),
    )
    .unwrap();
    let first = s.run_status("r-exam").unwrap();
    s.run_answer("r-exam", any_answer_for(&first), at(12))
        .unwrap();
    s.run_pending_save("r-exam", "0.4", at(13)).unwrap();
    let proposal = s
        .plan_propose(
            "Trigonometry basics",
            atlas_core::plan::StudyConstraints {
                days_per_week: 4,
                minutes_per_session: 30,
                weeks: 4,
            },
            plan_nodes(),
        )
        .unwrap();
    s.plan_apply(proposal, &Default::default(), at(14)).unwrap();
    s.preferences_update(
        &PreferencePatch {
            theme: Some(Theme::Light),
            skills_off: Some(vec!["socratic".into()]),
            ..Default::default()
        },
        at(15),
    )
    .unwrap();
}

pub fn plan_nodes() -> Vec<atlas_core::plan::PlanNode> {
    serde_json::from_value(json!([
        {"id": "unit-circle", "title": "Unit circle", "requires": [], "minutes": 60},
        {"id": "sine", "title": "Sine", "requires": ["unit-circle"], "minutes": 90},
        {"id": "waves", "title": "Waves", "requires": ["sine"], "minutes": 120}
    ]))
    .unwrap()
}

/// A well-formed answer of the kind the current item expects (correctness irrelevant).
pub fn any_answer_for(r: &RunStatus) -> Answer {
    let item = r.current.as_ref().expect("an open item");
    let input = serde_json::to_value(&item.input).unwrap();
    let kind = input["kind"].as_str().unwrap().to_owned();
    match kind.as_str() {
        "numeric" => answer(json!({"kind":"numeric","value":0.25})),
        "integer" => answer(json!({"kind":"integer","value":1})),
        "boolean" => answer(json!({"kind":"boolean","value":true})),
        "choice" => {
            let key = input["options"][0]["key"].as_str().unwrap().to_owned();
            answer(json!({"kind":"choice","key":key}))
        }
        "multi_select" => {
            let key = input["options"][0]["key"].as_str().unwrap().to_owned();
            answer(json!({"kind":"multi_select","keys":[key]}))
        }
        "sequence" => {
            let keys: Vec<String> = input["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["key"].as_str().unwrap().to_owned())
                .collect();
            answer(json!({"kind":"sequence","keys":keys}))
        }
        "scene" => {
            let scene = item
                .scene
                .as_ref()
                .map(|s| serde_json::to_value(s).unwrap());
            let start = scene
                .as_ref()
                .and_then(|s| s.get("start").cloned())
                .unwrap_or(json!({"kind":"unit_circle","values":[45]}));
            serde_json::from_value(start).unwrap()
        }
        other => panic!("no fixture answer for {other}: {input}"),
    }
}

/// Raw read access to a store file for assertions.
pub fn raw(dir: &std::path::Path) -> rusqlite::Connection {
    rusqlite::Connection::open(dir.join(DB_FILE)).unwrap()
}

pub fn count(c: &rusqlite::Connection, table: &str) -> i64 {
    c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

/// Takes a database back to what schema 11 left: the registers of the sync stay, as an app of
/// that schema keeps what it does not know.
pub const TO_SCHEMA_11: &str = "DROP TABLE task_mark; DROP TABLE thread_aside;
    DELETE FROM sync_meta WHERE key='marks_unsettled';
    DELETE FROM schema_migration WHERE version>=12; PRAGMA user_version=11;";

/// The same for schema 10.
pub const TO_SCHEMA_10: &str = "DROP TABLE task_mark; DROP TABLE thread_aside;
    DELETE FROM sync_meta WHERE key='marks_unsettled';
    DELETE FROM schema_migration WHERE version>=12; DROP TABLE folder; DROP TABLE goal;
    ALTER TABLE thread DROP COLUMN place_subject; ALTER TABLE thread DROP COLUMN folder_id;
    ALTER TABLE thread DROP COLUMN label_subject; ALTER TABLE thread DROP COLUMN search_words;
    DELETE FROM sync_meta WHERE key='places_unsettled';
    DELETE FROM schema_migration WHERE version=11; PRAGMA user_version=10;";
