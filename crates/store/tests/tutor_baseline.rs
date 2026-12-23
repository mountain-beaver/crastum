//! Baseline data of the tutor pedagogy work (docs/proposals/atlas-tutor, package WP-00):
//! a filled database of schema version 5 (as an SQL dump, so that the file is text and
//! reviewable) and an export file of version 2, written by the
//! code of revision 1021013 before any pedagogy change. Later packages migrate these
//! files, so the tests here only say that the files are what they claim to be and that
//! today's code reads them. Data is synthetic: no personal data.
//!
//! The files are regenerated only on purpose, on a revision that still writes the old
//! formats: `ATLAS_WRITE_TUTOR_FIXTURES=1 cargo test -p atlas-store --test tutor_baseline`.

mod common;

use atlas_core::model::{Mode, UtcMillis};
use atlas_core::session::Evidence;
use atlas_store::*;
use common::*;
use serde_json::json;

const DB_FIXTURE: &str = "atlas-schema5.sql";
const EXPORT_FIXTURE: &str = "backup-v2.json";

fn fixtures() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Everything `populate` writes, then the two traces the pedagogy work changes: the
/// options of `sign-210` picked one after another (wrong with a repair, then right), and a
/// worked example taken on `sine-210` before any attempt, then the right answer.
fn fill(s: &mut Store) {
    populate(s);
    s.session_begin(
        "t-sine",
        "s-cycle",
        ("atlas.sine", 1),
        "sign-210",
        Mode::Guided,
        7,
        at(20),
    )
    .unwrap();
    let wrong = s
        .attempt_submit(
            "s-cycle",
            "c-1",
            answer(json!({"kind":"choice","key":"pos"})),
            at(21),
        )
        .unwrap();
    assert_eq!(wrong.receipt.correct, Some(false));
    assert!(wrong.receipt.misconception.is_some());
    let right = s
        .attempt_submit(
            "s-cycle",
            "c-2",
            answer(json!({"kind":"choice","key":"neg"})),
            at(22),
        )
        .unwrap();
    assert_eq!(right.receipt.correct, Some(true));
    s.session_begin(
        "t-sine",
        "s-shown",
        ("atlas.sine", 1),
        "sine-210",
        Mode::Guided,
        7,
        at(23),
    )
    .unwrap();
    // The baseline files were written when a request could name the worked example as
    // its level, before any other, and answer after it. Since WP-03a the solution
    // follows the lower levels, an offer and a confirmation, and since WP-03b it finishes
    // the task, so this trace is not the one in the files: they are regenerated on
    // revision 210e9f4 only (see `write_fixtures`).
    s.hint_request("s-shown", "h-1", at(24)).unwrap();
    let shown = s
        .attempt_submit(
            "s-shown",
            "c-3",
            answer(json!({"kind":"numeric","value":-0.5})),
            at(25),
        )
        .unwrap();
    assert_eq!(shown.receipt.correct, Some(true));
}

/// Rewrites the files when asked to, once per process and before any test reads them (the
/// tests run on parallel threads).
fn regenerate_if_asked() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if std::env::var("ATLAS_WRITE_TUTOR_FIXTURES").as_deref() == Ok("1") {
        ONCE.call_once(write_fixtures);
    }
}

fn write_fixtures() {
    let dir = fresh_dir("tutor-baseline-write");
    let mut s = open(&dir, at(0));
    fill(&mut s);
    let export = s.export_json(at(30)).unwrap();
    drop(s);
    // The files hold data of the rules before WP-01, where the cycled options got a card
    // with a first success. A revision that no longer writes that card must not replace
    // them: regenerate on revision 210e9f4 or earlier.
    let data: serde_json::Value = serde_json::from_str(&export).unwrap();
    assert!(
        cards_of(&data["data"]).contains(&("atlas.sine/sign-210".into(), true, 0)),
        "this revision cannot write the baseline data; check out revision 210e9f4"
    );
    std::fs::write(fixtures().join(DB_FIXTURE), dump(&raw(&dir))).unwrap();
    std::fs::write(fixtures().join(EXPORT_FIXTURE), export).unwrap();
}

fn sql_literal(v: rusqlite::types::ValueRef<'_>) -> String {
    use rusqlite::types::ValueRef::*;
    match v {
        Null => "NULL".into(),
        Integer(i) => i.to_string(),
        // The shortest text that reads back as the same f64.
        Real(x) => format!("{x:?}"),
        Text(s) => format!("'{}'", String::from_utf8_lossy(s).replace('\'', "''")),
        Blob(b) => format!(
            "X'{}'",
            b.iter().map(|x| format!("{x:02x}")).collect::<String>()
        ),
    }
}

/// The whole database as SQL text: `user_version`, every table, index, trigger and view as
/// stored in `sqlite_master`, and every row, in a fixed order.
fn dump(c: &rusqlite::Connection) -> String {
    let version: i64 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    let mut out = format!(
        "-- Atlas store, schema version {version}, written by revision 1021013 (tests/tutor_baseline.rs).\n\
         PRAGMA user_version = {version};\n"
    );
    let objects = |kind: &str| -> Vec<(String, String)> {
        c.prepare(
            "SELECT name, sql FROM sqlite_master WHERE type = ?1 AND sql IS NOT NULL \
             AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .unwrap()
        .query_map([kind], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
    };
    let tables = objects("table");
    for (_, sql) in &tables {
        out += &format!("{sql};\n");
    }
    for (name, _) in &tables {
        let mut q = c
            .prepare(&format!("SELECT * FROM \"{name}\" ORDER BY rowid"))
            .unwrap();
        let n = q.column_count();
        let mut rows = q.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            let values: Vec<String> = (0..n).map(|i| sql_literal(r.get_ref(i).unwrap())).collect();
            out += &format!("INSERT INTO \"{name}\" VALUES({});\n", values.join(","));
        }
    }
    for kind in ["index", "trigger", "view"] {
        for (_, sql) in objects(kind) {
            out += &format!("{sql};\n");
        }
    }
    out
}

/// A database file in `dir` rebuilt from the dump.
fn load_dump(dir: &std::path::Path) {
    let sql = std::fs::read_to_string(fixtures().join(DB_FIXTURE)).unwrap();
    let c = raw(dir);
    // Rows come in table-name order, so references are checked once everything is in.
    c.execute_batch(&format!("PRAGMA foreign_keys = OFF;\nBEGIN;\n{sql}COMMIT;"))
        .unwrap();
    let broken: i64 = c
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0, "the dump holds dangling references");
    let integrity: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
}

/// The cards of the two traces as the export lists them: (task, first success set, lapses).
fn cards_of(data: &serde_json::Value) -> Vec<(String, bool, u64)> {
    let mut v: Vec<_> = data["reviews"]
        .as_array()
        .expect("reviews")
        .iter()
        .map(|r| {
            (
                r["skill"].as_str().expect("skill").to_owned(),
                r["memory"]["first_success_utc"].is_u64(),
                r["memory"]["lapses"].as_u64().unwrap_or(0),
            )
        })
        .collect();
    v.sort();
    v
}

/// Rows per table of the dump. A lost row anywhere changes a number here.
const ROWS: &[(&str, i64)] = &[
    ("answer_evidence", 0),
    ("assessment_run", 1),
    ("attempt", 5),
    ("diagnostic_evidence", 0),
    ("generated_pack", 0),
    ("message", 7),
    ("meter_record", 0),
    ("note", 1),
    ("pack", 3),
    ("plan", 1),
    ("plan_node", 3),
    ("resume", 0),
    ("review", 3),
    ("review_answer", 0),
    ("schema_migration", 5),
    ("session", 3),
    ("setting", 1),
    ("skill_preference", 2),
    ("source_record", 0),
    ("store_meta", 2),
    ("submission", 5),
    ("thread", 2),
    ("thread_state", 2),
    ("tutor_setting", 0),
];

/// What the files hold, read through today's store. Nothing here depends on how a session
/// is graded, so a grading fix does not touch these assertions.
fn assert_baseline_content(s: &mut Store) {
    // The cycled options: two attempts, no hint.
    let (cycle, _) = s.session_with_pack("s-cycle").unwrap();
    assert_eq!((cycle.attempts().len(), cycle.hints().len()), (2, 0));
    assert!(!cycle.attempts()[0].correct);
    assert!(cycle.attempts()[1].correct);
    // The worked example before any attempt: one hint, then one right answer.
    let (shown, _) = s.session_with_pack("s-shown").unwrap();
    assert_eq!((shown.attempts().len(), shown.hints().len()), (1, 1));
    let data: serde_json::Value =
        serde_json::from_str::<serde_json::Value>(&s.export_json(at(40)).unwrap()).unwrap()["data"]
            .clone();
    let cards = cards_of(&data);
    // Stored review memory as written by the old rules: the cycled options started the
    // delayed-transfer clock (F-08), and a task finished with help has a card (R-14).
    assert!(
        cards.contains(&("atlas.sine/sign-210".into(), true, 0)),
        "{cards:?}"
    );
    assert!(
        cards.iter().any(|c| c.0 == "atlas.sine/sine-210" && !c.1),
        "{cards:?}"
    );
    // The repair text of the wrong pick is stored with its message.
    assert!(
        data["messages"].to_string().contains("quadrant-sign"),
        "the stored receipt carries the misconception"
    );
}

fn restored() -> Store {
    let text = std::fs::read_to_string(fixtures().join(EXPORT_FIXTURE)).unwrap();
    let mut s = mem();
    let staged = Store::stage_restore(&text, at(31)).unwrap();
    let preview = s.restore_preview(&staged).unwrap();
    let r = s
        .restore(&staged, RestoreMode::Replace, &preview.token, at(31))
        .unwrap();
    assert_eq!(r.inventory.sessions, 3);
    s
}

/// The grading of the two stored traces by today's rules (TST-00a at the store level).
/// Before WP-01 the cycled options were `Evidence::AfterRetries`, an independent success;
/// since WP-01 they are a correction after a wrong pick. The two tests about reading the
/// files stay as they are: the stored card written by the old rule is not rewritten.
#[test]
fn baseline_traces_are_graded_by_todays_rules() {
    regenerate_if_asked();
    let mut s = restored();
    let (cycle, _) = s.session_with_pack("s-cycle").unwrap();
    assert_eq!(cycle.evidence(), Evidence::Eliminated);
    assert!(cycle.is_solved());
    assert!(cycle.is_weak_evidence());
    assert_eq!(
        atlas_core::review::Grade::from_session(&cycle),
        Some(atlas_core::review::Grade::NotYet)
    );
    let (shown, _) = s.session_with_pack("s-shown").unwrap();
    assert_eq!(shown.evidence(), Evidence::Assisted);
}

#[test]
fn baseline_export_version_2_restores() {
    regenerate_if_asked();
    let text = std::fs::read_to_string(fixtures().join(EXPORT_FIXTURE)).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        (v["version"].as_u64(), v["schema"].as_u64()),
        (Some(2), Some(5))
    );
    let mut s = restored();
    assert_baseline_content(&mut s);
}

#[test]
fn baseline_database_version_5_opens() {
    regenerate_if_asked();
    // The database is rebuilt from the dump in a fresh directory, never opened in place.
    let dir = fresh_dir("tutor-baseline-read");
    load_dump(&dir);
    let c = raw(&dir);
    let user: i64 = c
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    let recorded: i64 = c
        .query_row("SELECT max(version) FROM schema_migration", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!((user, recorded), (5, 5), "written by schema version 5");
    // Loading and dumping agree (this alone does not show the file is whole; the row counts
    // below and the content assertions do that).
    assert_eq!(
        dump(&c),
        std::fs::read_to_string(fixtures().join(DB_FIXTURE)).unwrap()
    );
    let rows: Vec<(String, i64)> = ROWS
        .iter()
        .map(|(table, _)| ((*table).to_owned(), count(&c, table)))
        .collect();
    let expected: Vec<(String, i64)> = ROWS.iter().map(|(t, n)| ((*t).to_owned(), *n)).collect();
    assert_eq!(rows, expected, "rows per table");
    let tables: i64 = c
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, ROWS.len() as i64, "every table is listed in ROWS");
    drop(c);
    let mut s = open(&dir, UtcMillis(T0 + 3_600_000));
    assert_eq!(s.schema_version().unwrap(), SCHEMA_VERSION);
    assert_baseline_content(&mut s);
}
