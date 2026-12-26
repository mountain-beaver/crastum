//! Stage 05ui security review follow-ups: CLI programs are resolved by the host only, and
//! keyring entries are bound to their profile's kind and origin.

// The tests with a fake CLI (a shell script) run on Unix only.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

mod common;

use std::path::Path;
use std::sync::Arc;

use atlas_desktop::tutor::TutorState;
use atlas_desktop::tutor::keyring::{KEYRING_SERVICE, KeyringBackend, LEGACY_KEYRING_SERVICE};
use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};

fn reason(e: &atlas_desktop::commands::CommandError) -> String {
    e.detail
        .as_ref()
        .and_then(|d| d.get("reason"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn provider(config: &Value, id: &str) -> Value {
    config["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no provider {id}"))
}

fn ask_question(h: &Host, request_id: &str) -> Value {
    ok(
        h,
        "tutor_ask",
        json!({"request_id": request_id, "skill": "question", "learner_text": "What is a sine?"}),
    )
}

fn tutor_on_path(path: &Path) -> TutorState {
    TutorState::new(KeyringBackend::None).with_path(path.to_str().unwrap())
}

fn save_cli(h: &Host, endpoint: &str) -> Result<Value, atlas_desktop::commands::CommandError> {
    call(
        h,
        "tutor_provider_save",
        json!({"id": "p-cli", "kind": "claude_cli", "label": "CLI", "endpoint": endpoint, "model": ""}),
    )
}

/// How often the fake program of a folder has run.
fn runs(bin: &Path) -> usize {
    std::fs::read_to_string(bin.join("claude.ran")).map_or(0, |s| s.lines().count())
}

// ---- CLI programs are resolved by the host ----------------------------------------------

#[cfg(unix)]
#[test]
fn tutor_cli_program_is_resolved_by_the_host_not_taken_from_the_page() {
    let bin = fake_claude_dir("tutor-cli-bin");
    let h = host_tutor(&temp_dir("tutor-cli"), tutor_on_path(&bin));
    let program = bin.join("claude").display().to_string();
    let c = ok(&h, "tutor_config_get", Value::Null);
    let claude = c["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["kind"] == "claude_cli")
        .cloned()
        .unwrap();
    assert_eq!(claude["default_endpoint"], program.as_str());
    // A path from the page is refused, whatever it is.
    for foreign in ["/bin/sh", "/usr/bin/env"] {
        let e = save_cli(&h, foreign).unwrap_err();
        assert_eq!(e.code, "invalid", "{foreign}");
    }
    // Empty (or the resolved program itself) stores the program the host found.
    assert_eq!(save_cli(&h, "").unwrap()["endpoint"], program.as_str());
    assert_eq!(
        save_cli(&h, &program).unwrap()["endpoint"],
        program.as_str()
    );
    let r = ok(&h, "tutor_test", json!({"id": "p-cli"}));
    assert_eq!(r["code"], "ok");
    assert!(
        bin.join("claude.ran").is_file(),
        "the probe ran the resolved program"
    );
    // A question is sent to the resolved program.
    let probes = runs(&bin);
    ok(
        &h,
        "tutor_slots_set",
        json!({"strong": "p-cli", "cheap": "p-cli"}),
    );
    assert_eq!(ask_question(&h, "r-cli")["route"], "finished");
    assert!(runs(&bin) > probes, "the resolved program answered");
    // Without a program in PATH a CLI profile cannot be saved.
    let none = host_tutor(
        &temp_dir("tutor-cli-none"),
        tutor_on_path(&temp_dir("empty-bin")),
    );
    assert_eq!(
        reason(&save_cli(&none, "").unwrap_err()),
        "cli_not_installed"
    );
}

#[cfg(unix)]
#[test]
fn tutor_stored_cli_profile_with_a_foreign_path_is_not_spawned() {
    let first = fake_claude_dir("tutor-cli-first");
    let data = temp_dir("tutor-cli-stored");
    {
        let h = host_tutor(&data, tutor_on_path(&first));
        save_cli(&h, "").unwrap();
        ok(
            &h,
            "tutor_slots_set",
            json!({"strong": "p-cli", "cheap": "p-cli"}),
        );
    }
    // The stored path now points at a program the host does not resolve.
    let second = fake_claude_dir("tutor-cli-second");
    let h = host_tutor(&data, tutor_on_path(&second));
    let r = ok(&h, "tutor_test", json!({"id": "p-cli"}));
    assert_eq!(r["code"], "ok");
    assert!(second.join("claude.ran").is_file());
    assert!(
        !first.join("claude.ran").exists(),
        "the stored path was spawned"
    );
    let probes = runs(&second);
    assert_eq!(ask_question(&h, "r-cli")["route"], "finished");
    assert!(runs(&second) > probes, "the resolved program answered");
    // With no program in PATH the stored profile is unusable.
    let h = host_tutor(&data, tutor_on_path(&temp_dir("empty-bin")));
    assert_eq!(
        ok(&h, "tutor_test", json!({"id": "p-cli"}))["code"],
        "cli_not_installed"
    );
    assert_eq!(
        ask_question(&h, "r-cli-2"),
        json!({"route": "unavailable", "code": "cli_not_installed"})
    );
    assert!(!first.join("claude.ran").exists());
}

// ---- keyring entries are bound to their profile ------------------------------------------

fn mock_keyring() -> Arc<keyring_core::CredentialStore> {
    keyring_core::mock::Store::new().unwrap()
}

fn keyring_entry(store: &Arc<keyring_core::CredentialStore>, id: &str) -> keyring_core::Entry {
    keyring_core::Entry::new_in_store(store, KEYRING_SERVICE, id).unwrap()
}

fn no_entry(store: &Arc<keyring_core::CredentialStore>, id: &str) -> bool {
    matches!(
        keyring_entry(store, id).get_password(),
        Err(keyring_core::Error::NoEntry)
    )
}

#[test]
fn tutor_keyring_key_is_used_only_with_its_binding() {
    let store = mock_keyring();
    let data = temp_dir("tutor-keyring-binding");
    {
        let h = host_with(&data, KeyringBackend::Store(store.clone()), None);
        ok(
            &h,
            "tutor_keyring_set",
            json!({"enabled": true, "consent": true}),
        );
        allow_address(&h, "https://api.example.test/v1");
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-x", "kind": "openai_compatible", "label": "X", "endpoint": "https://api.example.test/v1", "model": "m"}),
        );
        ok(&h, "tutor_key_set", json!({"id": "p-x", "key": CANARY}));
        // The entry holds the key together with its binding.
        let stored = keyring_entry(&store, "p-x").get_password().unwrap();
        assert!(stored.contains("https://api.example.test:443"));
        // The stored profile is moved to another origin behind the host's back.
        use tauri::Manager;
        h.handle()
            .state::<atlas_desktop::store::AppStore>()
            .with(|s| {
                s.tutor_setting_set(
                    "providers",
                    &json!([{"id": "p-x", "kind": "open_ai_compatible", "label": "X",
                             "endpoint": "https://elsewhere.example.test/v1", "model": "m"}]),
                    atlas_desktop::store::now(),
                )
            })
            .unwrap();
    }
    let h = host_with(&data, KeyringBackend::Store(store.clone()), None);
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(
        provider(&c, "p-x")["has_key"],
        false,
        "a key bound elsewhere is never used"
    );
    assert!(no_entry(&store, "p-x"), "the stale entry is removed");
    // An entry in an old or foreign format is not used either.
    keyring_entry(&store, "p-x")
        .set_password("plain-old-key")
        .unwrap();
    let h = host_with(&data, KeyringBackend::Store(store), None);
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(provider(&c, "p-x")["has_key"], false);
}

#[test]
fn tutor_keyring_failing_remove_refuses_the_change_and_never_moves_the_key() {
    let store = mock_keyring();
    let h = host_with(
        &temp_dir("tutor-keyring-fail"),
        KeyringBackend::Store(store.clone()),
        None,
    );
    ok(
        &h,
        "tutor_keyring_set",
        json!({"enabled": true, "consent": true}),
    );
    let save = |endpoint: &str| {
        allow_address(&h, endpoint);
        call(
            &h,
            "tutor_provider_save",
            json!({"id": "p-x", "kind": "openai_compatible", "label": "X", "endpoint": endpoint, "model": "m"}),
        )
    };
    save("https://api.example.test/v1").unwrap();
    ok(&h, "tutor_key_set", json!({"id": "p-x", "key": CANARY}));
    // The next keyring call on this entry fails once.
    let fail = || {
        let e = keyring_entry(&store, "p-x");
        let cred: &keyring_core::mock::Cred = e.as_any().downcast_ref().unwrap();
        cred.set_error(keyring_core::Error::PlatformFailure("mock".into()));
    };
    // Origin change with a failing remove: refused, nothing changes.
    fail();
    let e = save("https://other.example.test/v1").unwrap_err();
    assert_eq!((e.code, reason(&e).as_str()), ("tutor", "keyring_failed"));
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(
        provider(&c, "p-x")["endpoint"],
        "https://api.example.test/v1"
    );
    assert_eq!(provider(&c, "p-x")["has_key"], true);
    // Removing the profile and turning the keyring off report the failure too.
    fail();
    let e = err(&h, "tutor_provider_remove", json!({"id": "p-x"}));
    assert_eq!(reason(&e), "keyring_failed");
    fail();
    let e = err(
        &h,
        "tutor_keyring_set",
        json!({"enabled": false, "consent": false}),
    );
    assert_eq!(reason(&e), "keyring_failed");
    assert_eq!(
        ok(&h, "tutor_config_get", Value::Null)["keyring"]["enabled"],
        true
    );
    // Clearing the key forgets it in memory even when the keyring fails.
    fail();
    let e = err(&h, "tutor_key_clear", json!({"id": "p-x"}));
    assert_eq!(reason(&e), "keyring_failed");
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(provider(&c, "p-x")["has_key"], false);
    // Once the keyring works, the change goes through and the key is gone.
    ok(&h, "tutor_key_set", json!({"id": "p-x", "key": CANARY}));
    let v = save("https://other.example.test/v1").unwrap();
    assert_eq!(v["has_key"], false);
    assert!(no_entry(&store, "p-x"));
}

/// The entry of a profile under the service name from before the rename.
fn earlier_entry(store: &Arc<keyring_core::CredentialStore>, id: &str) -> keyring_core::Entry {
    keyring_core::Entry::new_in_store(store, LEGACY_KEYRING_SERVICE, id).unwrap()
}

#[test]
fn a_key_kept_under_the_earlier_name_is_picked_up_and_removed_for_good() {
    let store = mock_keyring();
    let data = temp_dir("tutor-keyring-renamed");
    let backend = || KeyringBackend::Store(store.clone());
    {
        let h = host_with(&data, backend(), None);
        let on = json!({"enabled": true, "consent": true});
        ok(&h, "tutor_keyring_set", on);
        allow_address(&h, "https://api.example.test/v1");
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-x", "kind": "openai_compatible", "label": "X", "endpoint": "https://api.example.test/v1", "model": "m"}),
        );
        ok(&h, "tutor_key_set", json!({"id": "p-x", "key": CANARY}));
    }
    // As the app before the rename left it: the same entry, under the earlier service.
    let sealed = keyring_entry(&store, "p-x").get_password().unwrap();
    keyring_entry(&store, "p-x").delete_credential().unwrap();
    earlier_entry(&store, "p-x").set_password(&sealed).unwrap();

    let h = host_with(&data, backend(), None);
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(provider(&c, "p-x")["has_key"], true);
    assert!(!c.to_string().contains(CANARY));
    assert_eq!(
        keyring_entry(&store, "p-x").get_password().unwrap(),
        sealed,
        "kept under the new name from now on"
    );

    // Removing the key removes both entries: it does not come back at the next start.
    ok(&h, "tutor_key_clear", json!({"id": "p-x"}));
    assert!(no_entry(&store, "p-x"));
    assert!(matches!(
        earlier_entry(&store, "p-x").get_password(),
        Err(keyring_core::Error::NoEntry)
    ));
    let h = host_with(&data, backend(), None);
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(provider(&c, "p-x")["has_key"], false);
}
