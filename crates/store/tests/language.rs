//! The interface languages that older builds do not know (D-104 extended to German, Spanish
//! and Brazilian Portuguese). An older build reads `auto`, `en` and `ru` only and takes
//! anything else for damaged data, so a newer language never stands where it reads: not in
//! the database, not in a backup, not in the sync.

mod common;

use atlas_store::sync::{Batch, Event, Snapshot};
use atlas_store::*;
use common::*;
use serde_json::{Value, json};

const NEW: [(Locale, &str); 3] = [
    (Locale::De, "de"),
    (Locale::Es, "es"),
    (Locale::PtBr, "pt-BR"),
];

/// What a build before the new languages reads, copied from commit 004f4ed.
mod old {
    use serde::Deserialize;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum Locale {
        Auto,
        En,
        Ru,
    }

    #[derive(Debug, Default, Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)]
    pub struct PreferencePatch {
        #[serde(default)]
        pub theme: Option<String>,
        #[serde(default)]
        pub grid: Option<bool>,
        #[serde(default)]
        pub mode: Option<String>,
        #[serde(default)]
        pub skills_off: Option<Vec<String>>,
        #[serde(default)]
        pub plan_view: Option<String>,
        #[serde(default)]
        pub locale: Option<Locale>,
    }

    /// `threads::preferences_set`: names it does not know are passed over, a value it does
    /// not know is `StoreError::Corrupt`.
    pub fn preferences_set(c: &rusqlite::Connection) -> Result<PreferencePatch, String> {
        let mut patch = PreferencePatch::default();
        let mut st = c
            .prepare("SELECT name, value_json FROM setting ORDER BY name")
            .unwrap();
        let rows = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .unwrap();
        for row in rows {
            let (name, value) = row.unwrap();
            let bad = |_| format!("a stored preference is invalid: {name} {value}");
            match name.as_str() {
                "theme" => patch.theme = serde_json::from_str(&value).map_err(bad)?,
                "grid" => patch.grid = serde_json::from_str(&value).map_err(bad)?,
                "mode" => patch.mode = serde_json::from_str(&value).map_err(bad)?,
                "plan_view" => patch.plan_view = serde_json::from_str(&value).map_err(bad)?,
                "locale" => patch.locale = Some(serde_json::from_str(&value).map_err(bad)?),
                _ => {}
            }
        }
        Ok(patch)
    }
}

fn raw(dir: &std::path::Path) -> rusqlite::Connection {
    rusqlite::Connection::open(dir.join(DB_FILE)).unwrap()
}

fn choose(s: &mut Store, l: Locale) -> Locale {
    let patch = PreferencePatch {
        locale: Some(l),
        ..Default::default()
    };
    s.preferences_update(&patch, at(1)).unwrap().locale
}

fn locale(s: &mut Store) -> Locale {
    s.preferences().unwrap().locale
}

fn conflicts(s: &mut Store, text: &str) -> Vec<&'static str> {
    let staged = Store::stage_restore(text, at(5)).unwrap();
    s.restore_preview(&staged).unwrap().conflicts.preferences
}

fn restore(s: &mut Store, text: &str, mode: RestoreMode) {
    let staged = Store::stage_restore(text, at(5)).unwrap();
    let token = s.restore_preview(&staged).unwrap().token;
    s.restore(&staged, mode, &token, at(5)).unwrap();
}

/// The preferences of a backup, read as an older build reads them.
fn exported(text: &str) -> old::PreferencePatch {
    let file: Value = serde_json::from_str(text).unwrap();
    serde_json::from_value(file["data"]["preferences"].clone()).expect("an older build reads it")
}

#[test]
fn every_language_is_kept_under_its_tag() {
    let tags: Vec<Value> = Locale::ALL.iter().map(|l| json!(l)).collect();
    assert_eq!(tags, ["auto", "en", "ru", "de", "es", "pt-BR"]);
    for wrong in ["fr", "pt", "pt_br", "DE", ""] {
        assert!(serde_json::from_value::<PreferencePatch>(json!({"locale": wrong})).is_err());
    }
    let dir = fresh_dir("language");
    for l in Locale::ALL.into_iter().chain([Locale::De, Locale::De]) {
        assert_eq!(choose(&mut open(&dir, at(0)), l), l);
        assert_eq!(locale(&mut open(&dir, at(2))), l, "after a restart");
    }
}

/// (a) The database after a downgrade.
#[test]
fn an_older_build_follows_the_system_and_its_own_choice_counts_afterwards() {
    for (l, _) in NEW {
        let dir = fresh_dir("language-downgrade");
        choose(&mut open(&dir, at(0)), Locale::Ru);
        choose(&mut open(&dir, at(0)), l);
        assert_eq!(old::preferences_set(&raw(&dir)).unwrap().locale, None);
        // The learner picks a language there; the row of the newer build stays beside it.
        raw(&dir)
            .execute(
                "INSERT INTO setting(name, value_json) VALUES('locale','\"en\"')
                 ON CONFLICT(name) DO UPDATE SET value_json=excluded.value_json",
                [],
            )
            .unwrap();
        let mut s = open(&dir, at(3));
        assert_eq!(locale(&mut s), Locale::En);
        // The row that lost does not come back when a backup names no language.
        let plain = mem().export_json(at(4)).unwrap();
        restore(&mut s, &plain, RestoreMode::Replace);
        assert_eq!(locale(&mut s), Locale::Auto);
        assert_eq!(choose(&mut s, l), l, "and it can be chosen again");
    }
}

#[test]
fn a_language_of_a_newer_build_reads_as_auto() {
    let dir = fresh_dir("language-newer");
    open(&dir, at(0));
    for value in ["\"fr\"", "\"ru\"", "{", ""] {
        raw(&dir)
            .execute(
                "INSERT INTO setting(name, value_json) VALUES('interface_language',?1)
                 ON CONFLICT(name) DO UPDATE SET value_json=excluded.value_json",
                [value],
            )
            .unwrap();
        assert_eq!(locale(&mut open(&dir, at(1))), Locale::Auto, "{value}");
    }
}

#[test]
fn a_failed_write_keeps_the_language() {
    let mut s = mem();
    choose(&mut s, Locale::Ru);
    s.inject_failure(Some(FailPoint::BeforeCommit));
    let patch: PreferencePatch = serde_json::from_value(json!({"locale": "de"})).unwrap();
    assert!(s.preferences_update(&patch, at(2)).is_err());
    s.inject_failure(None);
    assert_eq!(locale(&mut s), Locale::Ru);
}

/// (b) A backup.
#[test]
fn a_backup_leaves_the_language_out_and_the_other_side_keeps_its_own() {
    for (l, tag) in NEW {
        let mut a = mem();
        populate(&mut a);
        let before = a.export_json(at(2)).unwrap();
        choose(&mut a, l);
        let text = a.export_json(at(2)).unwrap();
        assert_eq!(exported(&text).locale, None);
        assert!(!text.contains("interface_language") && !text.contains(&format!("\"{tag}\"")));
        // The same file, digest and all, as before the choice.
        assert_eq!(text, before);

        let mut b = mem();
        choose(&mut b, Locale::Ru);
        assert_eq!(conflicts(&mut b, &text), [""; 0]);
        restore(&mut b, &text, RestoreMode::Merge);
        assert_eq!(locale(&mut b), Locale::Ru);
        // This computer keeps its language when its own backup comes back, twice too.
        for mode in [
            RestoreMode::Replace,
            RestoreMode::Replace,
            RestoreMode::Merge,
        ] {
            restore(&mut a, &text, mode);
            assert_eq!(locale(&mut a), l);
        }
    }
}

#[test]
fn a_backup_with_a_language_is_a_conflict_for_a_merge_and_the_answer_of_a_replace() {
    let mut other = mem();
    choose(&mut other, Locale::Ru);
    let russian = other.export_json(at(2)).unwrap();
    assert_eq!(exported(&russian).locale, Some(old::Locale::Ru));
    let mut a = mem();
    choose(&mut a, Locale::De);
    assert_eq!(conflicts(&mut a, &russian), ["locale"]);
    restore(&mut a, &russian, RestoreMode::Merge);
    assert_eq!(locale(&mut a), Locale::De);
    restore(&mut a, &russian, RestoreMode::Replace);
    assert_eq!(locale(&mut a), Locale::Ru);
    // No conflict where nothing was chosen, as before.
    let mut fresh = mem();
    assert_eq!(conflicts(&mut fresh, &russian), [""; 0]);
    restore(&mut fresh, &russian, RestoreMode::Merge);
    assert_eq!(locale(&mut fresh), Locale::Ru);
}

// ------------------------------------------------------------------ (c) the sync

/// Seals and confirms everything that waits.
fn drain(s: &mut Store) -> Vec<Batch> {
    let mut out = Vec::new();
    while let Some(b) = s
        .sync_next_batch(at(9), |_, plain| Ok(plain.to_vec()))
        .unwrap()
    {
        out.push(serde_json::from_slice(&b.bytes).unwrap());
        s.sync_batch_sent(b.seq, at(9)).unwrap();
    }
    out
}

/// Every setting among the events, as an older build would take it.
fn settings(events: &[Event]) -> Vec<(String, Value)> {
    let text = serde_json::to_value(events).unwrap();
    let mut out = Vec::new();
    for e in text.as_array().unwrap() {
        let text = e.to_string();
        assert!(!text.contains("interface_language"), "{text}");
        if let (Some("setting"), Some(name)) = (e["kind"].as_str(), e["id"].as_str()) {
            let patch = json!({ name: e["value"] });
            serde_json::from_value::<old::PreferencePatch>(patch).expect("an older build reads it");
            out.push((name.to_owned(), e["value"].clone()));
        }
    }
    out
}

fn sent(batches: &[Batch]) -> Vec<(String, Value)> {
    batches.iter().flat_map(|b| settings(&b.events)).collect()
}

fn device(id: &str, l: Option<Locale>) -> Store {
    let mut s = mem();
    if let Some(l) = l {
        choose(&mut s, l);
    }
    s.sync_journal_start(id, at(2)).unwrap();
    s.sync_adopt(false, at(2)).unwrap();
    s
}

fn apply(s: &mut Store, from: &str, batches: Vec<Batch>) {
    for b in batches {
        s.sync_apply_batch(from, b.seq, "k", b, at(10)).unwrap();
    }
}

#[test]
fn the_sync_never_carries_a_new_language_nor_changes_one() {
    for (l, _) in NEW {
        // Chosen before the first connection: nothing to adopt. Chosen after: nothing to send.
        let mut early = device("a", Some(l));
        assert_eq!(sent(&drain(&mut early)), []);
        let mut a = device("a", Some(Locale::Ru));
        let ru = ("locale".to_owned(), json!("ru"));
        let first = drain(&mut a);
        assert_eq!(sent(&first), std::slice::from_ref(&ru));
        choose(&mut a, l);
        assert_eq!(sent(&drain(&mut a)), [], "neither the choice nor its end");
        assert_eq!(settings(&a.sync_snapshot(1).unwrap().events), [ru]);

        // The other computer keeps its own, and its next choice does not reach this one.
        let mut b = device("b", None);
        apply(&mut b, "a", first);
        assert_eq!(locale(&mut b), Locale::Ru);
        choose(&mut b, Locale::En);
        apply(&mut a, "b", drain(&mut b));
        assert_eq!(locale(&mut a), l);
        // A language every build knows is shared again.
        choose(&mut a, Locale::Ru);
        let back = drain(&mut a);
        assert_eq!(sent(&back), [("locale".to_owned(), json!("ru"))]);
        apply(&mut b, "a", back);
        assert_eq!(locale(&mut b), Locale::Ru);
    }
}

#[test]
fn a_snapshot_does_not_change_the_language_of_this_computer() {
    let mut a = device("a", Some(Locale::Ru));
    let text = serde_json::to_vec(&a.sync_snapshot(1).unwrap()).unwrap();
    let mut b = mem();
    choose(&mut b, Locale::De);
    b.sync_journal_start("b", at(2)).unwrap();
    let snapshot: Snapshot = serde_json::from_slice(&text).unwrap();
    b.sync_apply_snapshot(snapshot, at(3)).unwrap();
    b.sync_adopt(false, at(3)).unwrap();
    assert_eq!(locale(&mut b), Locale::De);
    assert_eq!(sent(&drain(&mut b)), []);
}
