//! Backups: JSON export round trip, Markdown export, restore preview and the three
//! choices on conflicting backups, refused files.

mod common;

use atlas_core::evidence::AnswerEvidence;
use atlas_core::model::UtcMillis;
use atlas_core::schedule::ReviewKind;
use atlas_store::export::{ExportFile, parse_export};
use atlas_store::*;
use common::*;
use serde_json::json;

fn data_of(s: &mut Store) -> serde_json::Value {
    let text = s.export_json(at(0)).unwrap();
    serde_json::from_str::<serde_json::Value>(&text).unwrap()["data"].clone()
}

fn restore(s: &mut Store, text: &str, mode: RestoreMode, now: UtcMillis) -> RestoreReceipt {
    let staged = Store::stage_restore(text, now).unwrap();
    let preview = s.restore_preview(&staged).unwrap();
    s.restore(&staged, mode, &preview.token, now).unwrap()
}

/// Two stores that start from one backup and then diverge.
fn diverged() -> (Store, Store, String) {
    let mut a = mem();
    populate(&mut a);
    let common = a.export_json(at(20)).unwrap();
    let mut b = mem();
    restore(&mut b, &common, RestoreMode::Replace, at(21));
    // Here (a): the shared thread gets a new note; a thread only here.
    a.thread_state_save(&state("t-own", 2, "here", "", 0), at(30))
        .unwrap();
    a.thread_create(&own("t-here", "Only here"), at(31))
        .unwrap();
    // There (b): the shared thread differs, a new thread, a new note, another theme,
    // a second plan revision, a new unthreaded run.
    b.thread_state_save(&state("t-own", 2, "there", "", 0), at(30))
        .unwrap();
    b.thread_create(&own("t-there", "Only there"), at(31))
        .unwrap();
    b.thread_state_save(&state("t-there", 1, "a private note", "a draft", 0), at(32))
        .unwrap();
    b.note_save(
        &Note {
            id: "n-there".into(),
            topic: None,
            thread_id: Some("t-there".into()),
            body: "from the other device".into(),
            updated_utc: 0,
        },
        at(33),
    )
    .unwrap();
    b.preferences_update(
        &PreferencePatch {
            theme: Some(Theme::Auto),
            grid: Some(false),
            ..Default::default()
        },
        at(34),
    )
    .unwrap();
    b.run_start(
        "r-there",
        None,
        atlas_core::assessment::AssessmentKind::QuickCheck,
        ("atlas.sine", 1),
        5,
        at(35),
    )
    .unwrap();
    let placement = b
        .plan_propose_placement(&[serde_json::from_value(json!("unit-circle")).unwrap()])
        .unwrap();
    b.plan_apply(placement, &Default::default(), at(36))
        .unwrap();
    let theirs = b.export_json(at(40)).unwrap();
    (a, b, theirs)
}

#[test]
fn json_round_trip_restores_every_record() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    let file = parse_export(&text).unwrap();
    assert_eq!(file.format, EXPORT_FORMAT);
    assert_eq!(file.version, PLAIN_EXPORT_VERSION);
    // A file older apps can read names a schema they accept.
    assert_eq!(file.schema, 9);
    assert_eq!(file.exported_utc, at(20).0);
    let mut b = mem();
    let staged = Store::stage_restore(&text, at(21)).unwrap();
    let preview = b.restore_preview(&staged).unwrap();
    assert_eq!(preview.conflicts.total, 0);
    assert_eq!(preview.incoming, a.status().unwrap().inventory);
    assert_eq!(
        preview.merge_adds, preview.incoming,
        "a merge into an empty store adds all"
    );
    b.restore(&staged, RestoreMode::Replace, &preview.token, at(21))
        .unwrap();
    assert_eq!(data_of(&mut b), data_of(&mut a));
    assert_eq!(b.status().unwrap().inventory, a.status().unwrap().inventory);
    // The restored session accepts input like the original (same replay identity).
    let replay = b
        .attempt_submit(
            "s-1",
            "e-2",
            answer(json!({"kind":"numeric","value":0.5})),
            at(22),
        )
        .unwrap();
    assert!(replay.replayed);
}

#[test]
fn json_round_trip_through_merge_into_an_empty_store() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    let mut b = mem();
    let r = restore(&mut b, &text, RestoreMode::Merge, at(21));
    assert!(r.changed);
    assert_eq!(data_of(&mut b), data_of(&mut a));
}

#[test]
fn export_holds_no_credentials_and_no_paths() {
    let dir = fresh_dir("export-paths");
    let mut a = open(&dir, at(0));
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    assert!(!text.contains(dir.to_str().unwrap()));
    for word in ["api_key", "token", "password", "secret"] {
        assert!(!text.to_lowercase().contains(word), "{word}");
    }
}

#[test]
fn markdown_export_quotes_the_conversation_note_and_attempts() {
    let mut a = mem();
    populate(&mut a);
    a.message_append(
        &NewMessage {
            id: "m-x".into(),
            thread_id: "t-sine".into(),
            kind: MessageKind::Learner,
            body: "# not a heading\r\n<img src=x onerror=alert(1)>\r```\nafter".into(),
            attachment: None,
            status: MessageStatus::Complete,
        },
        at(30),
    )
    .unwrap();
    let md = a.thread_markdown("t-sine", at(40)).unwrap();
    assert!(md.starts_with("# Sine as height\n"), "{md}");
    assert!(
        md.contains("## Private note\n\nsin is the height\n"),
        "{md}"
    );
    assert!(
        md.contains("## Unsent draft\n\n```text\nwhy 0.5?\n```\n"),
        "{md}"
    );
    assert!(md.contains("```text\nWhat is sin 30?\n```"), "{md}");
    assert!(md.contains("**Tutor** (interrupted)"), "{md}");
    // A reply stays Markdown.
    assert!(md.contains("UTC\n\nLook at the **height**.\n"), "{md}");
    // Untrusted text sits in a fence longer than any backtick run inside it.
    assert!(
        md.contains("````text\n# not a heading\n<img src=x onerror=alert(1)>\n```\nafter\n````\n"),
        "{md}"
    );
    assert!(md.contains("| 1 | "), "{md}");
    assert!(md.contains("| not yet | 0 |"), "{md}");
    assert!(md.contains("| correct | 1 |"), "{md}");
    let own = a.thread_markdown("t-own", at(40)).unwrap();
    assert!(own.contains("No messages."), "{own}");
    assert!(!own.contains("## Attempts"), "{own}");
}

#[test]
fn markdown_export_escapes_html_and_markup_in_titles_and_subjects() {
    let mut a = mem();
    a.thread_create(
        &NewThread {
            id: "t-html".into(),
            subject: "<b>math</b> [x](javascript:alert(1))".into(),
            title: "# <script>alert(1)</script> ![i](http://e/p.png) `x`".into(),
            kind: ThreadKind::Own,
            topic: None,
        },
        at(1),
    )
    .unwrap();
    let md = a.thread_markdown("t-html", at(2)).unwrap();
    let first = md.lines().next().unwrap();
    assert_eq!(
        first,
        "# \\# &lt;script&gt;alert(1)&lt;/script&gt; \\!\\[i\\](http://e/p.png) \\`x\\`"
    );
    assert!(
        md.contains("- Subject: &lt;b&gt;math&lt;/b&gt; \\[x\\](javascript:alert(1))\n"),
        "{md}"
    );
    assert!(!md.contains("<script>") && !md.contains("<b>"), "{md}");
}

#[test]
fn conflict_preview_lists_what_differs_and_what_a_merge_adds() {
    let (mut a, _b, theirs) = diverged();
    let staged = Store::stage_restore(&theirs, at(50)).unwrap();
    let p = a.restore_preview(&staged).unwrap();
    assert_eq!(p.conflicts.threads, vec!["t-own".to_owned()]);
    assert_eq!(p.conflicts.preferences, vec!["theme"]);
    assert!(p.conflicts.plan);
    assert!(p.conflicts.notes.is_empty() && p.conflicts.packs.is_empty());
    assert_eq!(p.conflicts.total, 3);
    // A merge adds the new thread with its state, the note and the run; grid was not set
    // here, so it is added too.
    assert_eq!(p.merge_adds.threads, 1);
    assert_eq!(p.merge_adds.thread_states, 1);
    assert_eq!(p.merge_adds.notes, 1);
    assert_eq!(p.merge_adds.assessment_runs, 1);
    assert_eq!(p.merge_adds.plan_revisions, 0);
    assert_eq!(p.merge_adds.preferences, 1);
    assert_eq!(p.current, a.status().unwrap().inventory);
}

#[test]
fn conflict_keep_current_changes_nothing() {
    let (mut a, _b, theirs) = diverged();
    let before = data_of(&mut a);
    let rev = a.status().unwrap().data_rev;
    let r = restore(&mut a, &theirs, RestoreMode::Keep, at(50));
    assert!(!r.changed);
    assert_eq!(data_of(&mut a), before);
    assert_eq!(a.status().unwrap().data_rev, rev);
}

#[test]
fn conflict_merge_keeps_what_is_here_and_adds_what_is_missing() {
    let (mut a, _b, theirs) = diverged();
    restore(&mut a, &theirs, RestoreMode::Merge, at(50));
    // Conflicting objects keep the current version.
    assert_eq!(a.thread_state("t-own").unwrap().unwrap().note, "here");
    let p = a.preferences().unwrap();
    assert_eq!(p.theme, Theme::Light, "current value kept");
    assert!(!p.grid, "missing preference added");
    assert_eq!(
        a.plan_book().unwrap().revisions().len(),
        1,
        "current plan kept"
    );
    // Missing objects arrive with what they own.
    let ids: Vec<String> = a
        .thread_list(true)
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    for id in ["t-sine", "t-own", "t-here", "t-there"] {
        assert!(ids.contains(&id.to_owned()), "{id} in {ids:?}");
    }
    assert_eq!(
        a.thread_state("t-there").unwrap().unwrap().note,
        "a private note"
    );
    assert!(a.notes().unwrap().iter().any(|n| n.id == "n-there"));
    assert!(a.run_status("r-there").is_ok());
    // Merging the same backup again adds nothing.
    let again = Store::stage_restore(&theirs, at(51)).unwrap();
    let p = a.restore_preview(&again).unwrap();
    assert_eq!(p.merge_adds, Inventory::default());
}

#[test]
fn conflict_replace_takes_the_backup_after_a_safety_copy() {
    let dir = fresh_dir("replace");
    let (_a, mut b, _theirs) = diverged();
    let mut here = open(&dir, at(0));
    populate(&mut here);
    here.thread_create(&own("t-local", "Local only"), at(40))
        .unwrap();
    let theirs = b.export_json(at(41)).unwrap();
    let r = restore(&mut here, &theirs, RestoreMode::Replace, at(50));
    let copy = r.safety_copy.expect("a copy of the replaced data");
    assert!(copy.starts_with("before-restore-"));
    assert_eq!(data_of(&mut here), data_of(&mut b));
    assert_eq!(here.preferences().unwrap().theme, Theme::Auto);
    assert!(
        here.thread_list(true)
            .unwrap()
            .iter()
            .all(|t| t.id != "t-local")
    );
    // The safety copy is a complete store with the replaced data.
    let old_dir = fresh_dir("replace-copy");
    std::fs::copy(dir.join(BACKUP_DIR).join(&copy), old_dir.join(DB_FILE)).unwrap();
    let mut old = open(&old_dir, at(60));
    assert!(
        old.thread_list(true)
            .unwrap()
            .iter()
            .any(|t| t.id == "t-local")
    );
}

#[test]
fn conflict_replace_resets_preferences_the_backup_does_not_set() {
    let mut a = mem();
    a.preferences_update(
        &PreferencePatch {
            grid: Some(false),
            ..Default::default()
        },
        at(1),
    )
    .unwrap();
    let empty = Store::open_in_memory(at(0))
        .unwrap()
        .export_json(at(2))
        .unwrap();
    restore(&mut a, &empty, RestoreMode::Replace, at(3));
    assert_eq!(a.preferences().unwrap(), Preferences::default());
}

#[test]
fn conflict_stale_preview_is_refused() {
    let (mut a, _b, theirs) = diverged();
    let staged = Store::stage_restore(&theirs, at(50)).unwrap();
    let preview = a.restore_preview(&staged).unwrap();
    a.thread_state_save(&state("t-own", 3, "newer", "", 0), at(51))
        .unwrap();
    let err = a
        .restore(&staged, RestoreMode::Replace, &preview.token, at(52))
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    assert_eq!(a.thread_state("t-own").unwrap().unwrap().note, "newer");
}

#[test]
fn refused_files_newer_tampered_or_not_a_backup() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut newer = v.clone();
    // One version past this build's (written against 2 when that was the newest; the export
    // went to version 3 with stage MVP).
    let next = atlas_store::export::EXPORT_VERSION + 1;
    newer["version"] = json!(next);
    assert_eq!(
        Store::stage_restore(&newer.to_string(), at(21)).unwrap_err(),
        StoreError::NewerBackup {
            found: next,
            supported: atlas_store::export::EXPORT_VERSION
        }
    );
    let mut newer_schema = v.clone();
    newer_schema["schema"] = json!(99);
    assert_eq!(
        Store::stage_restore(&newer_schema.to_string(), at(21))
            .unwrap_err()
            .code(),
        "unsupported_version"
    );
    // A changed note without a matching digest.
    v["data"]["notes"][0]["body"] = json!("edited");
    let err = Store::stage_restore(&v.to_string(), at(21)).unwrap_err();
    assert_eq!(
        err,
        StoreError::NotBackup {
            detail: "the digest does not match the content"
        }
    );
    for (text, code) in [
        ("not json", "not_backup"),
        ("{}", "not_backup"),
        (
            r#"{"format":"atlas-backup","version":1,"items":{}}"#,
            "not_backup",
        ),
        (r#"{"format":"atlas-export","version":1}"#, "not_backup"),
        (r#"{"format":"atlas-export","version":0}"#, "not_backup"),
    ] {
        assert_eq!(
            Store::stage_restore(text, at(21)).unwrap_err().code(),
            code,
            "{text}"
        );
    }
    let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
    assert_eq!(
        Store::stage_restore(&deep, at(21)).unwrap_err().code(),
        "not_backup"
    );
}

#[test]
fn backup_with_a_forged_attempt_is_refused_even_with_a_fresh_digest() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    let mut file: ExportFile = serde_json::from_str(&text).unwrap();
    // Claim the wrong first attempt was correct, and recompute the digest.
    file.data.sessions[0].snapshot["attempts"][0]["correct"] = json!(true);
    file.digest = file.data.digest().unwrap();
    let err = Store::stage_restore(&serde_json::to_string(&file).unwrap(), at(21)).unwrap_err();
    assert_eq!(
        err,
        StoreError::NotBackup {
            detail: "a session snapshot fails validation"
        }
    );
    // A message pointing at a thread that is not in the backup.
    let mut file: ExportFile = serde_json::from_str(&text).unwrap();
    file.data.messages[0].thread_id = "t-missing".into();
    file.digest = file.data.digest().unwrap();
    let err = Store::stage_restore(&serde_json::to_string(&file).unwrap(), at(21)).unwrap_err();
    assert!(matches!(err.code(), "not_backup" | "conflict"), "{err:?}");
    // A preference outside the whitelist is refused by the typed parse.
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["data"]["preferences"]["api_key"] = json!("x");
    assert_eq!(
        Store::stage_restore(&v.to_string(), at(21))
            .unwrap_err()
            .code(),
        "not_backup"
    );
}

/// The sine pack under another identity or title (a "learner" or forged pack).
fn variant(id: &str, rev: u32, title: &str) -> atlas_core::pack::Pack {
    let mut v: serde_json::Value = serde_json::from_str(SINE).unwrap();
    v["id"] = json!(id);
    v["rev"] = json!(rev);
    v["title"] = json!(title);
    atlas_core::pack::Pack::parse(&v.to_string()).unwrap()
}

/// A backup from a store (without built-ins) holding one session on `pack`.
fn backup_with_session_on(pack: &atlas_core::pack::Pack) -> String {
    let mut src = Store::open_in_memory(at(0)).unwrap();
    src.pack_register(pack, at(0)).unwrap();
    src.thread_create(&lesson("t-x", "Pack test"), at(1))
        .unwrap();
    src.session_begin(
        "t-x",
        "s-x",
        (pack.id().as_str(), pack.rev().0),
        "sine-30",
        atlas_core::model::Mode::Guided,
        1,
        at(2),
    )
    .unwrap();
    src.export_json(at(3)).unwrap()
}

#[test]
fn conflict_backup_cannot_replace_a_built_in_pack() {
    let forged = variant("atlas.sine", 1, "Forged sine");
    assert_ne!(forged.digest(), sine().digest());
    let text = backup_with_session_on(&forged);
    let mut here = mem();
    populate(&mut here);
    let before = here.export_json(at(0)).unwrap();
    let staged = Store::stage_restore(&text, at(50)).unwrap();
    let p = here.restore_preview(&staged).unwrap();
    assert_eq!(p.conflicts.packs, vec!["atlas.sine@1".to_owned()]);
    for mode in [RestoreMode::Merge, RestoreMode::Replace] {
        let err = here.restore(&staged, mode, &p.token, at(51)).unwrap_err();
        assert_eq!(err.code(), "conflict", "{mode:?}");
    }
    assert_eq!(here.export_json(at(0)).unwrap(), before, "nothing changed");
    // The built-in pack still opens sessions with its own body.
    let opened = here.session_open("s-1").unwrap();
    assert_eq!(opened.view.pack.digest, sine().digest());
}

#[test]
fn conflict_backup_cannot_pre_claim_a_built_in_revision_or_id() {
    for (id, rev) in [("atlas.sine", 2), ("atlas.evil", 1)] {
        let text = backup_with_session_on(&variant(id, rev, "Claimed"));
        let mut here = mem();
        let staged = Store::stage_restore(&text, at(50)).unwrap();
        let p = here.restore_preview(&staged).unwrap();
        let listed: Vec<(String, u32, bool)> = p
            .new_packs
            .iter()
            .map(|n| (n.id.clone(), n.rev, n.allowed))
            .collect();
        assert_eq!(listed, vec![(id.to_owned(), rev, false)], "{id}");
        assert_eq!(p.conflicts.packs, vec![format!("{id}@{rev}")]);
        for mode in [RestoreMode::Merge, RestoreMode::Replace] {
            let err = here.restore(&staged, mode, &p.token, at(51)).unwrap_err();
            assert_eq!(err.code(), "conflict", "{id} {mode:?}");
        }
        assert!(here.thread_list(true).unwrap().is_empty());
    }
}

#[test]
fn backup_brings_an_older_built_in_revision_and_learner_packs_it_uses() {
    // This build ships sine revision 2; a backup from an older build pins revision 1.
    let fresh = || {
        let mut s = Store::open_in_memory(at(0)).unwrap();
        s.register_builtin_packs(&[variant("atlas.sine", 2, "Sine, second edition")], at(0))
            .unwrap();
        s
    };
    // Without the retired digest, or with a forged body, an "old built-in" is refused.
    let forged_old = backup_with_session_on(&variant("atlas.sine", 1, "Forged old sine"));
    for (retired, text) in [(false, backup_with_session_on(&sine())), (true, forged_old)] {
        let mut here = fresh();
        if retired {
            here.register_retired_builtins(&[("atlas.sine", 1, sine().digest())]);
        }
        let staged = Store::stage_restore(&text, at(50)).unwrap();
        let p = here.restore_preview(&staged).unwrap();
        assert!(!p.new_packs[0].allowed, "retired registered: {retired}");
        assert_eq!(p.conflicts.packs, vec!["atlas.sine@1".to_owned()]);
        for mode in [RestoreMode::Merge, RestoreMode::Replace] {
            let err = here.restore(&staged, mode, &p.token, at(51)).unwrap_err();
            assert_eq!(err.code(), "conflict");
        }
        assert!(here.thread_list(true).unwrap().is_empty());
    }
    // The genuine retired revision, registered with its digest, is accepted.
    let mut here = fresh();
    here.register_retired_builtins(&[("atlas.sine", 1, sine().digest())]);
    let text = backup_with_session_on(&sine());
    let staged = Store::stage_restore(&text, at(50)).unwrap();
    let p = here.restore_preview(&staged).unwrap();
    assert_eq!(p.new_packs.len(), 1);
    assert_eq!(
        (p.new_packs[0].id.as_str(), p.new_packs[0].rev),
        ("atlas.sine", 1)
    );
    assert!(p.new_packs[0].allowed);
    assert_eq!(p.new_packs[0].title, sine().title());
    assert_eq!(p.conflicts.total, 0);
    here.restore(&staged, RestoreMode::Replace, &p.token, at(51))
        .unwrap();
    assert_eq!(here.session_open("s-x").unwrap().view.pack.rev.0, 1);
    // A learner pack outside the reserved namespace is listed and imported too.
    let mine = variant("my.sine", 1, "My own sine notes");
    let text = backup_with_session_on(&mine);
    let mut there = mem();
    let staged = Store::stage_restore(&text, at(52)).unwrap();
    let p = there.restore_preview(&staged).unwrap();
    assert_eq!(p.new_packs.len(), 1);
    assert_eq!(p.new_packs[0].title, "My own sine notes");
    assert!(p.new_packs[0].allowed);
    there
        .restore(&staged, RestoreMode::Merge, &p.token, at(53))
        .unwrap();
    assert_eq!(
        there.session_open("s-x").unwrap().view.pack.id.as_str(),
        "my.sine"
    );
}

#[test]
fn backup_packs_no_record_refers_to_are_not_imported() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    let mut file: ExportFile = serde_json::from_str(&text).unwrap();
    let extra = variant("my.unused", 1, "Unused");
    file.data.packs.push(atlas_store::export::ExportPack {
        id: "my.unused".into(),
        rev: 1,
        digest: extra.digest().to_owned(),
        body: extra.canonical_json(),
    });
    file.digest = file.data.digest().unwrap();
    let text = serde_json::to_string(&file).unwrap();
    let mut b = mem();
    let staged = Store::stage_restore(&text, at(21)).unwrap();
    let p = b.restore_preview(&staged).unwrap();
    assert!(
        p.new_packs.iter().all(|n| n.id != "my.unused"),
        "{:?}",
        p.new_packs
    );
    b.restore(&staged, RestoreMode::Replace, &p.token, at(22))
        .unwrap();
    let after = b.export_json(at(23)).unwrap();
    assert!(!after.contains("my.unused"));
    // Nothing references it, so it was never stored.
    assert!(
        b.session_begin(
            "t-sine",
            "s-new",
            ("my.unused", 1),
            "sine-30",
            atlas_core::model::Mode::Guided,
            1,
            at(24)
        )
        .unwrap_err()
        .code()
            == "not_found"
    );
}

#[test]
fn conflict_preview_lists_every_stored_pack_a_replace_overwrites() {
    // A learner pack is stored here but no record uses it.
    let mut here = mem();
    here.pack_register(&variant("my.sine", 1, "Mine, first body"), at(0))
        .unwrap();
    // The backup brings the same id and revision with another body, used by a session.
    let theirs = variant("my.sine", 1, "Mine, other body");
    let text = backup_with_session_on(&theirs);
    let staged = Store::stage_restore(&text, at(50)).unwrap();
    let p = here.restore_preview(&staged).unwrap();
    assert_eq!(p.replaced_packs, vec!["my.sine@1".to_owned()]);
    assert_eq!(p.conflicts.packs, vec!["my.sine@1".to_owned()]);
    assert!(p.new_packs.is_empty());
    let err = here
        .restore(&staged, RestoreMode::Merge, &p.token, at(51))
        .unwrap_err();
    assert_eq!(err.code(), "conflict");
    here.restore(&staged, RestoreMode::Replace, &p.token, at(52))
        .unwrap();
    let opened = here.session_open("s-x").unwrap();
    assert_eq!(opened.view.pack.digest, theirs.digest());
}

#[test]
fn backup_round_trips_migrated_threads_and_run_sessions_and_keeps_reference_rows() {
    let dir = fresh_dir("legacy-export");
    drop({
        let mut s = open(&dir, at(0));
        populate(&mut s);
        s
    });
    {
        // As migration 3 leaves a schema 2 thread: a lesson without a topic; and a run
        // linked to a session, as schema 2 runs are.
        let c = raw(&dir);
        c.execute("UPDATE thread SET topic=NULL WHERE id='t-sine'", [])
            .unwrap();
        c.execute(
            "UPDATE assessment_run SET session_id='s-1' WHERE id='r-exam'",
            [],
        )
        .unwrap();
    }
    let mut a = open(&dir, at(1));
    let text = a.export_json(at(2)).unwrap();
    let staged = Store::stage_restore(&text, at(3)).unwrap();
    let target = fresh_dir("legacy-import");
    drop(open(&target, at(0)));
    raw(&target)
        .execute(
            "INSERT INTO source_record VALUES('src-1','abc','notes.txt','kept')",
            [],
        )
        .unwrap();
    let mut b = open(&target, at(4));
    let p = b.restore_preview(&staged).unwrap();
    b.restore(&staged, RestoreMode::Replace, &p.token, at(5))
        .unwrap();
    let t = b
        .thread_list(true)
        .unwrap()
        .into_iter()
        .find(|t| t.id == "t-sine")
        .unwrap();
    assert_eq!((t.kind, t.topic), (ThreadKind::Lesson, None));
    drop(b);
    let c = raw(&target);
    let sid: Option<String> = c
        .query_row(
            "SELECT session_id FROM assessment_run WHERE id='r-exam'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(sid.as_deref(), Some("s-1"));
    let kept: i64 = c
        .query_row("SELECT count(*) FROM source_record", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        kept, 1,
        "replace keeps reference rows the export does not carry"
    );
}

#[test]
fn newer_schema_backup_with_new_fields_is_unsupported_not_damaged() {
    let mut a = mem();
    populate(&mut a);
    let mut v: serde_json::Value = serde_json::from_str(&a.export_json(at(1)).unwrap()).unwrap();
    v["schema"] = json!(SCHEMA_VERSION + 1);
    v["data"]["flashcards"] = json!([{"id": "f-1"}]);
    v["data"]["threads"][0]["colour"] = json!("blue");
    let err = Store::stage_restore(&v.to_string(), at(2)).unwrap_err();
    assert_eq!(err.code(), "unsupported_version");
    assert_eq!(
        err,
        StoreError::NewerBackup {
            found: SCHEMA_VERSION + 1,
            supported: SCHEMA_VERSION
        }
    );
}

#[test]
fn conflict_merge_of_an_already_merged_backup_changes_nothing() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    let mut b = mem();
    let staged = Store::stage_restore(&text, at(21)).unwrap();
    let p = b.restore_preview(&staged).unwrap();
    assert!(
        b.restore(&staged, RestoreMode::Merge, &p.token, at(22))
            .unwrap()
            .changed
    );
    let rev = b.status().unwrap().data_rev;
    let p = b.restore_preview(&staged).unwrap();
    assert_eq!(p.merge_adds, Inventory::default());
    let receipt = b
        .restore(&staged, RestoreMode::Merge, &p.token, at(23))
        .unwrap();
    assert!(!receipt.changed);
    assert_eq!(
        b.status().unwrap().data_rev,
        rev,
        "no write, no new data_rev"
    );
}

#[test]
fn backup_with_misnumbered_messages_is_refused() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    for ordinal in [0u32, 3, 10_000] {
        let mut file: ExportFile = serde_json::from_str(&text).unwrap();
        let m = file
            .data
            .messages
            .iter_mut()
            .find(|m| m.thread_id == "t-sine")
            .unwrap();
        m.ordinal = ordinal;
        file.digest = file.data.digest().unwrap();
        let err = Store::stage_restore(&serde_json::to_string(&file).unwrap(), at(21)).unwrap_err();
        assert_eq!(err.code(), "not_backup", "ordinal {ordinal}");
    }
}

#[test]
fn markdown_export_lists_the_attempts_of_every_session() {
    let mut a = mem();
    populate(&mut a);
    // The learner moves on to another task: a second session on the same thread.
    a.session_begin(
        "t-sine",
        "s-2",
        ("atlas.sine", 1),
        "sine-210",
        atlas_core::model::Mode::Guided,
        1,
        at(30),
    )
    .unwrap();
    a.attempt_submit(
        "s-2",
        "e-9",
        answer(json!({"kind":"numeric","value":-0.4})),
        at(31),
    )
    .unwrap();
    let md = a.thread_markdown("t-sine", at(40)).unwrap();
    let first = md.find("### Task `sine-30`").expect(&md);
    let second = md.find("### Task `sine-210`").expect(&md);
    assert!(first < second, "oldest session first");
    assert!(md[first..second].contains("| correct |"), "{md}");
    assert!(md[second..].contains("| not yet |"), "{md}");
}

/// A store whose export is about `mib` MiB: messages of 60 KiB of plain text.
fn store_of_size(mib: usize) -> Store {
    let mut s = mem();
    s.thread_create(&own("t-big", "Big"), at(0)).unwrap();
    let body = "a".repeat(60 * 1024);
    for i in 0..(mib * 1024 / 60) {
        s.message_append(
            &NewMessage {
                id: format!("m-{i}"),
                thread_id: "t-big".into(),
                kind: MessageKind::Learner,
                body: body.clone(),
                attachment: None,
                status: MessageStatus::Complete,
            },
            at(1),
        )
        .unwrap();
    }
    s
}

#[test]
fn backup_export_never_writes_what_restore_would_refuse() {
    // More than earlier builds accepted (32 MiB): exported and restored.
    let mut a = store_of_size(40);
    let text = a.export_json(at(2)).unwrap();
    assert!(text.len() > 39 * 1024 * 1024);
    let staged = Store::stage_restore(&text, at(3)).unwrap();
    let mut b = mem();
    let p = b.restore_preview(&staged).unwrap();
    b.restore(&staged, RestoreMode::Replace, &p.token, at(4))
        .unwrap();
    assert_eq!(
        b.status().unwrap().inventory.messages,
        a.status().unwrap().inventory.messages
    );
    // Over the limit: a typed refusal instead of a file restore cannot read.
    let mut big = store_of_size(97);
    let err = big.export_json(at(5)).unwrap_err();
    assert_eq!(err.code(), "too_large");
    assert!(
        matches!(err, StoreError::TooLarge { limit, bytes } if limit == MAX_EXPORT_BYTES && bytes > limit)
    );
}

#[test]
fn a_file_at_the_limit_is_read_and_one_byte_more_is_not() {
    let mut a = mem();
    populate(&mut a);
    let mut text = a.export_json(at(2)).unwrap();
    text.push_str(&" ".repeat(MAX_EXPORT_BYTES - text.len()));
    parse_export(&text).unwrap();
    text.push(' ');
    assert_eq!(
        parse_export(&text).unwrap_err(),
        StoreError::NotBackup {
            detail: "the file is too large"
        }
    );
}

/// Another process commits between the preview and the restore's write transaction
/// (after the checks outside it and after the safety copy): the restore must refuse.
#[test]
fn conflict_write_by_another_process_before_the_restore_transaction_is_kept() {
    for mode in [RestoreMode::Merge, RestoreMode::Replace] {
        let dir = fresh_dir("restore-race");
        let mut a = open(&dir, at(0));
        populate(&mut a);
        let mut other = mem();
        other
            .thread_create(&own("t-theirs", "Theirs"), at(1))
            .unwrap();
        let staged = Store::stage_restore(&other.export_json(at(2)).unwrap(), at(3)).unwrap();
        let p = a.restore_preview(&staged).unwrap();
        let race_dir = dir.clone();
        a.on_before_restore_write(move || {
            let mut b = Store::open(&race_dir, at(10)).unwrap();
            b.note_save(
                &Note {
                    id: "n-race".into(),
                    topic: None,
                    thread_id: None,
                    body: "written by another process".into(),
                    updated_utc: 0,
                },
                at(10),
            )
            .unwrap();
        });
        let err = a.restore(&staged, mode, &p.token, at(11)).unwrap_err();
        assert_eq!(err.code(), "conflict", "{mode:?}");
        let notes = a.notes().unwrap();
        assert!(
            notes.iter().any(|n| n.id == "n-race"),
            "{mode:?}: the other write survives"
        );
        assert!(
            notes.iter().any(|n| n.id == "n-1"),
            "{mode:?}: nothing was replaced"
        );
        assert!(
            a.thread_list(true)
                .unwrap()
                .iter()
                .all(|t| t.id != "t-theirs"),
            "{mode:?}: nothing was merged"
        );
    }
}

#[test]
fn backup_with_oversized_plan_nodes_is_refused() {
    let mut a = mem();
    populate(&mut a);
    let text = a.export_json(at(20)).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["data"]["plan"]["revisions"][0]["content"]["nodes"][0]["title"] =
        json!("x".repeat(MAX_TITLE_CHARS + 1));
    let mut file: ExportFile = serde_json::from_value(v).unwrap();
    file.digest = file.data.digest().unwrap();
    let err = Store::stage_restore(&serde_json::to_string(&file).unwrap(), at(21)).unwrap_err();
    assert_eq!(err.code(), "not_backup");
}

/// The reader builds no tree of the file: what it reads from the old fixtures must be what a
/// tree of them holds.
#[test]
fn old_backups_read_the_same_as_through_a_tree_of_the_file() {
    for text in [
        include_str!("fixtures/backup-v1.json"),
        include_str!("fixtures/backup-v2.json"),
    ] {
        let tree: serde_json::Value = serde_json::from_str(text).unwrap();
        let through_tree: ExportFile = serde_json::from_value(tree).unwrap();
        assert_eq!(parse_export(text).unwrap(), through_tree);
        Store::stage_restore(text, at(1)).unwrap();
    }
}

/// A tree keeps the last of two values under one key, so a hand-edited file could say one
/// thing to a reader of the text and another to us. Such a file is refused.
#[test]
fn a_field_written_twice_is_refused() {
    let text = include_str!("fixtures/backup-v2.json");
    let digest: serde_json::Value = serde_json::from_str(text).unwrap();
    let digest = format!("\"digest\": \"{}\"", digest["digest"].as_str().unwrap());
    assert!(text.contains(&digest), "the fixture names its digest once");
    for doubled in [
        text.replacen('{', "{\"format\": \"atlas-export\",", 1),
        text.replacen(&digest, &format!("{digest}, {digest}"), 1),
        text.replacen("\"data\": {", "\"data\": {\"messages\": [],", 1),
    ] {
        assert_ne!(doubled, text);
        assert_eq!(
            parse_export(&doubled).unwrap_err(),
            StoreError::NotBackup {
                detail: "the file does not have the export structure"
            }
        );
    }
}

/// A header field of the wrong type is named as before, whatever it holds.
#[test]
fn header_fields_of_another_type_are_named() {
    let cases = [
        (r#"[1,2]"#, "the file is not a Crastum export"),
        (
            r#"["atlas-export",4,9]"#,
            "the file is not a Crastum export",
        ),
        (r#"{"format":[0,0]}"#, "the file is not a Crastum export"),
        (r#"{"format":"atlas-export"}"#, "the version is missing"),
        (
            r#"{"format":"atlas-export","version":{"a":1}}"#,
            "the version is missing",
        ),
        (
            r#"{"format":"atlas-export","version":-4}"#,
            "the version is missing",
        ),
        (
            r#"{"format":"atlas-export","version":4.0}"#,
            "the version is missing",
        ),
        (
            r#"{"format":"atlas-export","version":4"#,
            "the file is not JSON",
        ),
        ("", "the file is not JSON"),
    ];
    for (text, want) in cases {
        match parse_export(text).unwrap_err() {
            StoreError::NotBackup { detail } => assert_eq!(detail, want, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }
}

/// The evidence of each review answer is found by its attempt: it has to stay with its own
/// answer through a restore, never with another one.
#[test]
fn each_review_answer_keeps_its_own_evidence() {
    let mut a = mem();
    populate(&mut a);
    for (i, confidence) in [1i64, 4, 2, 3].into_iter().enumerate() {
        a.review_answer(
            ReviewAnswerRequest {
                pack_id: "atlas.sine".into(),
                pack_rev: 1,
                task_id: ["sine-30", "sine-210"][i % 2].into(),
                kind: ReviewKind::Review,
                client_event: format!("r-{i}"),
                answer: serde_json::from_value(
                    json!({"kind":"numeric","value": ([0.5, -0.5][i % 2])}),
                )
                .unwrap(),
                evidence: Some(AnswerEvidence {
                    reasoning: None,
                    confidence: Some(confidence),
                }),
                variant: 0,
            },
            at(30 + i as i64),
        )
        .unwrap();
    }
    let want = data_of(&mut a);
    let text = a.export_json(at(40)).unwrap();
    for mode in [RestoreMode::Replace, RestoreMode::Merge] {
        let mut b = mem();
        restore(&mut b, &text, mode, at(41));
        let got = data_of(&mut b);
        assert_eq!(got["evidence"], want["evidence"], "{mode:?}");
        assert_eq!(got["review_answers"], want["review_answers"], "{mode:?}");
        // Merging the same file again finds nothing to add and nothing that differs.
        let again = b.restore_preview(&Store::stage_restore(&text, at(42)).unwrap());
        assert_eq!(again.unwrap().conflicts.total, 0);
    }
}

#[test]
fn an_export_source_reads_the_same_store_and_only_a_file_has_one() {
    assert!(mem().export_source().unwrap().is_none());
    let dir = fresh_dir("export-source");
    let mut a = Store::open(&dir, at(0)).unwrap();
    a.register_builtin_packs(&builtins(), at(0)).unwrap();
    populate(&mut a);
    let mut source = a.export_source().unwrap().unwrap();
    assert_eq!(
        source.export_json(at(2)).unwrap(),
        a.export_json(at(2)).unwrap()
    );
    // Nothing can be written through it.
    source.thread_create(&own("t-x", "X"), at(3)).unwrap_err();
}
