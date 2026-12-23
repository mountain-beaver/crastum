//! The diagnostics file: scrubbing, and that nothing private reaches it or the log.

mod common;

use atlas_desktop::diagnostics::{Scrubber, gather, report};
use atlas_desktop::log;
use atlas_desktop::store::{AppStore, Slot};
use atlas_desktop::tutor::TutorState;
use atlas_desktop::tutor::keyring::KeyringBackend;
use atlas_store::StoreError;
use common::*;
use serde_json::json;
use tauri::Manager;

#[test]
fn the_scrubber_hides_a_unix_home_and_user() {
    let s = Scrubber::new(Some("/home/alice"), &["bob".to_owned()], false);
    for (from, to) in [
        ("open /home/alice/x.db", "open ~/x.db"),
        ("file:///%2Fhome%2Falice%2Fx", "file:///~%2Fx"),
        ("%2fhome%2falice", "~"),
        ("/home/alicia stays", "/home/alicia stays"),
        ("alice, bob and alice-pc", "<user>, <user> and <user>-pc"),
        ("malice bobby alice_2", "malice bobby alice_2"),
        ("%2Fmnt%2Falice", "%2Fmnt%2F<user>"),
        ("Alice", "Alice"),
    ] {
        assert_eq!(s.line(from), to, "{from}");
    }
}

#[test]
fn the_scrubber_hides_a_windows_home_in_any_case_and_separator() {
    let s = Scrubber::new(Some(r"C:\Users\Jane Doe"), &[], true);
    for (from, to) in [
        (r"C:\Users\Jane Doe\a", r"~\a"),
        ("c:/users/jane doe/a", "~/a"),
        (r#""C:\\Users\\Jane Doe\\a""#, r#""~\\a""#),
        ("c%3a%5cusers%5cjane%20doe", "~"),
        ("file:///C:/Users/Jane%20Doe/a", "file:///~/a"),
        ("JANE DOE signed in", "<user> signed in"),
    ] {
        assert_eq!(s.line(from), to, "{from}");
    }
}

#[test]
fn a_short_or_missing_name_is_not_replaced_as_a_word() {
    let s = Scrubber::new(Some("/home/a"), &[String::new(), "b".to_owned()], false);
    assert_eq!(s.line("a b /home/a/c"), "a b ~/c");
    assert_eq!(Scrubber::new(Some("/"), &[], false).line("/x"), "/x");
}

#[test]
fn a_report_is_made_when_the_store_could_not_be_opened() {
    let store = AppStore::new(Slot::Unavailable(StoreError::ReadOnly));
    let input = gather(&store, Vec::new(), Scrubber::default());
    let text = report(&input);
    assert!(text.contains("schema: unknown\n"), "{text}");
    assert!(text.contains("store error: read_only\n"), "{text}");
    assert!(text.contains("providers: none\n"), "{text}");
}

#[test]
fn private_text_reaches_neither_the_log_nor_the_report() {
    const TEXT: &str = "CANARY-MESSAGE-41d2 what is my secret";
    let data = temp_dir("diag-canary");
    log::init(&data);
    let server = ModelServer::start(|_, _| Reply::status("500 Internal Server Error"));
    let h = host_tutor(
        &data,
        TutorState::new(KeyringBackend::None).with_ollama(&server.url),
    );
    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-local", "kind": "ollama", "label": "Local model", "endpoint": server.url,
               "model": OLLAMA_MODEL, "consent_policy": "auto"}),
    );
    ok(&h, "tutor_key_set", json!({"id": "p-local", "key": CANARY}));
    ok(
        &h,
        "thread_create",
        json!({"id": "t-1", "subject": "mine", "title": TEXT, "kind": "own"}),
    );
    let (chat, _) = stream(
        &h,
        "chat_send",
        json!({"request_id": "r-1", "thread_id": "t-1", "topic_title": TEXT, "mode": "explain",
               "ui_locale": "ru", "message": TEXT}),
    );
    assert!(
        !server.seen().is_empty(),
        "the model was not asked: {chat:?}"
    );
    let note = call(
        &h,
        "note_save",
        json!({"id": "n-1", "thread_id": "t-1", "body": TEXT}),
    );
    // A refused call, so an error line is there too.
    let _ = call(&h, "note_save", json!({"id": "bad id", "body": TEXT}));
    let input = gather(
        &h.handle().state::<AppStore>(),
        log::files(),
        Scrubber::default(),
    );
    let text = report(&input);
    let logged: String = log::files().into_iter().map(|f| f.1).collect();
    assert!(logged.contains("name=tutor_key_set"), "{logged}");
    assert!(note.is_ok(), "{note:?}");
    assert!(logged.contains("name=note_save\n"), "{logged}");
    assert!(logged.contains("name=note_save error=invalid"), "{logged}");
    assert!(text.contains("providers: ollama\n"), "{text}");
    assert!(text.contains("notes: "), "{text}");
    let private = [
        CANARY,
        "CANARY-MESSAGE",
        OLLAMA_MODEL,
        server.url.as_str(),
        "p-local",
        "Local model",
        data.to_str().unwrap(),
    ];
    for secret in private {
        assert!(!logged.contains(secret), "the log has {secret:.6}");
        assert!(!text.contains(secret), "the report has {secret:.6}");
    }
}
