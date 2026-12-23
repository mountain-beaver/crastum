//! Stage 05ui host tests: the tutor commands through the same functions the app
//! registers (via the fixture host's dispatcher), against loopback fixture servers only.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use atlas_desktop::tutor::keyring::KeyringBackend;
use atlas_desktop::tutor::pdf;
use common::fixture_host::{Host, Options};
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

fn provider<'a>(config: &'a Value, id: &str) -> &'a Value {
    config["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
        .unwrap_or_else(|| panic!("no provider {id}"))
}

fn ask(h: &Host, request_id: &str, skill: &str, session: Option<&str>, text: &str) -> Value {
    let mut r = json!({"request_id": request_id, "skill": skill, "learner_text": text});
    if let Some(s) = session {
        r["session_id"] = json!(s);
    }
    ok(h, "tutor_ask", r)
}

fn mock_keyring() -> Arc<keyring_core::CredentialStore> {
    keyring_core::mock::Store::new().unwrap()
}

fn ollama_hint_server() -> ModelServer {
    ModelServer::start(|_, _| Reply::ok("application/x-ndjson", ollama_lines(HINT_REPLY, 9)))
}

// ---- configuration and keys -----------------------------------------------------------

#[test]
fn tutor_config_persists_across_reopen_but_keys_do_not() {
    let dir = temp_dir("tutor-config");
    {
        let h = host(&dir);
        let c = ok(&h, "tutor_config_get", Value::Null);
        assert_eq!(c["providers"], json!([]));
        assert_eq!(c["keyring"], json!({"available": false, "enabled": false}));
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-api", "kind": "openai_compatible", "label": "My API",
                   "endpoint": "http://127.0.0.1:9/v1", "model": "m-1"}),
        );
        let v = ok(&h, "tutor_key_set", json!({"id": "p-api", "key": CANARY}));
        assert_eq!(v["has_key"], true);
        assert_eq!(v["key_persistent"], false);
        assert!(!v.to_string().contains(CANARY));
        ok(
            &h,
            "tutor_instruction_set",
            json!({"skill": "hint", "text": "Give one short nudge."}),
        );
    }
    let h = host(&dir);
    let c = ok(&h, "tutor_config_get", Value::Null);
    let p = provider(&c, "p-api");
    assert_eq!(p["label"], "My API");
    assert_eq!(p["has_key"], false, "keys are memory only");
    assert_eq!(
        c["slots"],
        json!({"strong": "p-api", "cheap": "p-api", "vision": null})
    );
    let skills = ok(&h, "tutor_skills_get", Value::Null);
    let hint = skills
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hint")
        .unwrap();
    assert_eq!(hint["overridden"], true);
    assert_eq!(hint["instruction"], "Give one short nudge.");
    assert_ne!(hint["shipped_instruction"], hint["instruction"]);
    assert_eq!(skills.as_array().unwrap().len(), 20);
    // A slot change with an absent field keeps it; null unbinds.
    let s = ok(&h, "tutor_slots_set", json!({"cheap": "p-api"}));
    assert_eq!(s["strong"], "p-api");
    let s = ok(&h, "tutor_slots_set", json!({"strong": null}));
    assert_eq!(s["strong"], Value::Null);
    assert_eq!(s["cheap"], "p-api");
}

#[test]
fn a_failed_settings_write_leaves_slots_and_instructions_as_they_were() {
    use tauri::Manager;
    let h = host(&temp_dir("tutor-persist-fail"));
    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-api", "kind": "openai_compatible", "label": "My API",
               "endpoint": "http://127.0.0.1:9/v1", "model": "m-1"}),
    );
    let store = h
        .handle()
        .state::<atlas_desktop::store::AppStore>()
        .inner()
        .clone();
    let arm = |on: bool| {
        store
            .with(|s| {
                s.inject_failure(on.then_some(atlas_store::FailPoint::BeforeCommit));
                Ok(())
            })
            .unwrap()
    };
    arm(true);
    let e = err(
        &h,
        "tutor_slots_set",
        json!({"strong": null, "cheap": "p-api"}),
    );
    assert_eq!(e.code, "write_failed");
    let e = err(
        &h,
        "tutor_instruction_set",
        json!({"skill": "hint", "text": "Give one short nudge."}),
    );
    assert_eq!(e.code, "write_failed");
    arm(false);
    // Memory is as before the failed writes (what the next request would use)...
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(
        c["slots"],
        json!({"strong": "p-api", "cheap": "p-api", "vision": null})
    );
    let skills = ok(&h, "tutor_skills_get", Value::Null);
    let hint = skills
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "hint")
        .unwrap();
    assert_eq!(hint["overridden"], false);
    // ...and the next successful write stores only what it changes.
    ok(&h, "tutor_slots_set", json!({"vision": "p-api"}));
    drop(h);
}

#[test]
fn tutor_key_set_refuses_long_or_control_keys_without_echoing_them() {
    let h = host(&temp_dir("tutor-key-rules"));
    ok(
        &h,
        "tutor_provider_save",
        json!({"id": "p-a", "kind": "anthropic", "label": "A", "endpoint": "https://api.anthropic.com", "model": "claude-haiku-4-5"}),
    );
    for bad in [format!("{CANARY}\n"), "k".repeat(513), String::new()] {
        let e = err(&h, "tutor_key_set", json!({"id": "p-a", "key": bad}));
        assert_eq!(e.code, "invalid");
        assert!(!serde_json::to_string(&e).unwrap().contains(CANARY));
    }
    let e = err(&h, "tutor_key_set", json!({"id": "p-none", "key": "x"}));
    assert_eq!(e.code, "not_found");
}

#[test]
fn tutor_keyring_opt_in_with_mock_backend_persists_keys_and_refuses_without_consent() {
    let dir = temp_dir("tutor-keyring");
    let store = mock_keyring();
    {
        let h = host_with(&dir, KeyringBackend::Store(store.clone()), None);
        let c = ok(&h, "tutor_config_get", Value::Null);
        assert_eq!(c["keyring"], json!({"available": true, "enabled": false}));
        let e = err(
            &h,
            "tutor_keyring_set",
            json!({"enabled": true, "consent": false}),
        );
        assert_eq!(e.code, "invalid");
        let e = err(&h, "tutor_keyring_set", json!({"enabled": true}));
        assert_eq!(e.code, "invalid");
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-api", "kind": "openai_compatible", "label": "API", "endpoint": "http://127.0.0.1:9/v1", "model": "m"}),
        );
        // A key set before the opt-in moves into the keyring when it is enabled.
        ok(&h, "tutor_key_set", json!({"id": "p-api", "key": CANARY}));
        let k = ok(
            &h,
            "tutor_keyring_set",
            json!({"enabled": true, "consent": true}),
        );
        assert_eq!(k, json!({"available": true, "enabled": true}));
        let c = ok(&h, "tutor_config_get", Value::Null);
        assert_eq!(provider(&c, "p-api")["key_persistent"], true);
    }
    {
        // Restart: the key comes back from the keyring.
        let h = host_with(&dir, KeyringBackend::Store(store.clone()), None);
        let c = ok(&h, "tutor_config_get", Value::Null);
        assert_eq!(c["keyring"]["enabled"], true);
        assert_eq!(provider(&c, "p-api")["has_key"], true);
        assert_eq!(provider(&c, "p-api")["key_persistent"], true);
        // Turning it off removes Atlas's entries; the key stays in memory for now.
        ok(
            &h,
            "tutor_keyring_set",
            json!({"enabled": false, "consent": false}),
        );
        let c = ok(&h, "tutor_config_get", Value::Null);
        assert_eq!(provider(&c, "p-api")["has_key"], true);
        assert_eq!(provider(&c, "p-api")["key_persistent"], false);
    }
    let h = host_with(&dir, KeyringBackend::Store(store), None);
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(provider(&c, "p-api")["has_key"], false);
    for f in files_of(&dir) {
        let bytes = std::fs::read(&f).unwrap();
        assert!(
            !contains(&bytes, CANARY.as_bytes()),
            "key found in a data file"
        );
    }
}

#[test]
fn tutor_keyring_unavailable_backend_reports_available_false() {
    let h = host_with(&temp_dir("tutor-nokeyring"), KeyringBackend::None, None);
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(c["keyring"]["available"], false);
    let e = err(
        &h,
        "tutor_keyring_set",
        json!({"enabled": true, "consent": true}),
    );
    assert_eq!(e.code, "unavailable");
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(c["keyring"]["enabled"], false);
}

#[test]
fn tutor_key_is_forgotten_when_kind_or_endpoint_origin_changes() {
    let store = mock_keyring();
    let h = host_with(
        &temp_dir("tutor-key-binding"),
        KeyringBackend::Store(store.clone()),
        None,
    );
    ok(
        &h,
        "tutor_keyring_set",
        json!({"enabled": true, "consent": true}),
    );
    let save = |kind: &str, endpoint: &str| {
        allow_address(&h, endpoint);
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-x", "kind": kind, "label": "X", "endpoint": endpoint, "model": "m"}),
        )
    };
    let base = "https://api.example.test/v1";
    for (kind, endpoint) in [
        ("anthropic", base),                                       // kind change
        ("openai_compatible", "https://other.example.test/v1"),    // host change
        ("openai_compatible", "https://api.example.test:8443/v1"), // port change
        ("openai_compatible", "http://127.0.0.1:9/v1"),            // scheme and host change
    ] {
        save("openai_compatible", base);
        let v = ok(&h, "tutor_key_set", json!({"id": "p-x", "key": CANARY}));
        assert_eq!(v["key_persistent"], true);
        let v = save(kind, endpoint);
        assert_eq!(v["has_key"], false, "{kind} {endpoint}");
        assert_eq!(v["key_persistent"], false);
        // Gone from the keyring too.
        let e = keyring_core::Entry::new_in_store(
            &store,
            atlas_desktop::tutor::keyring::KEYRING_SERVICE,
            "p-x",
        )
        .unwrap();
        assert!(matches!(
            e.get_password(),
            Err(keyring_core::Error::NoEntry)
        ));
    }
}

#[test]
fn tutor_key_survives_label_and_model_edits() {
    let h = host(&temp_dir("tutor-key-keep"));
    allow_address(&h, "https://api.example.test/v1");
    let save = |label: &str, endpoint: &str, model: &str| {
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-x", "kind": "openai_compatible", "label": label, "endpoint": endpoint, "model": model}),
        )
    };
    save("X", "https://api.example.test/v1", "m-1");
    ok(&h, "tutor_key_set", json!({"id": "p-x", "key": CANARY}));
    assert_eq!(
        save("Renamed", "https://api.example.test/v1", "m-2")["has_key"],
        true
    );
    // Same origin, other path (and the explicit default port): still the same origin.
    assert_eq!(
        save("Renamed", "https://api.example.test:443/v2", "m-2")["has_key"],
        true
    );
}

#[test]
fn tutor_run_after_endpoint_change_sends_no_authorization() {
    let sse = vec![
        "data: {\"id\":\"c1\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"x\"}}]}\n\n"
            .to_owned(),
        "data: [DONE]\n\n".to_owned(),
    ];
    let a = ModelServer::start({
        let sse = sse.clone();
        move |_, _| Reply::ok("text/event-stream", sse.clone())
    });
    let b = ModelServer::start(move |_, _| Reply::ok("text/event-stream", sse.clone()));
    let h = host(&temp_dir("tutor-key-move"));
    let save = |url: &str| {
        ok(
            &h,
            "tutor_provider_save",
            json!({"id": "p-x", "kind": "openai_compatible", "label": "X", "endpoint": format!("{url}/v1"), "model": "m"}),
        )
    };
    save(&a.url);
    ok(&h, "tutor_key_set", json!({"id": "p-x", "key": CANARY}));
    ok(
        &h,
        "tutor_slots_set",
        json!({"strong": "p-x", "cheap": "p-x"}),
    );
    let run = |rid: &str| {
        let reply = ask(&h, rid, "question", None, "What is a sine?");
        assert_eq!(reply["route"], "consent");
        let digest = reply["preview"]["digest"].clone();
        let (r, _) = stream(
            &h,
            "tutor_run",
            json!({"request_id": rid, "digest": digest}),
        );
        r.unwrap()
    };
    run("r-before");
    let seen = a.seen();
    assert_eq!(seen.len(), 1);
    assert!(
        seen[0].contains(CANARY),
        "the key is sent to its own endpoint"
    );
    assert_eq!(save(&b.url)["has_key"], false);
    run("r-after");
    let seen = b.seen();
    assert_eq!(seen.len(), 1);
    assert!(!seen[0].to_ascii_lowercase().contains("authorization:"));
    assert!(!seen[0].contains(CANARY));
}

// ---- canary -----------------------------------------------------------------------------

const CANARY_DIR_ENV: &str = "ATLAS_TEST_CANARY_DIR";

fn files_of(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(files_of(&p));
        } else {
            out.push(p);
        }
    }
    out
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Runs in a child process (see the next test) so its stderr, the host's log, can be
/// scanned. Does nothing unless the parent set the data directory.
#[test]
fn canary_child_flow() {
    let Some(dir) = std::env::var_os(CANARY_DIR_ENV).map(PathBuf::from) else {
        return;
    };
    let denied = ModelServer::start(|_, _| Reply::status("401 Unauthorized"));
    let h = host(&dir);
    let mut outputs: Vec<String> = Vec::new();
    let mut keep = |r: Result<Value, atlas_desktop::commands::CommandError>| {
        outputs.push(match r {
            Ok(v) => v.to_string(),
            Err(e) => serde_json::to_string(&e).unwrap(),
        });
    };
    keep(call(
        &h,
        "tutor_provider_save",
        json!({"id": "p-api", "kind": "openai_compatible", "label": "API", "endpoint": format!("{}/v1", denied.url), "model": "m"}),
    ));
    keep(call(
        &h,
        "tutor_key_set",
        json!({"id": "p-api", "key": CANARY}),
    ));
    keep(call(
        &h,
        "tutor_key_set",
        json!({"id": "p-api", "key": format!("{CANARY}\u{7}")}),
    ));
    keep(call(
        &h,
        "tutor_slots_set",
        json!({"strong": "p-api", "cheap": "p-api"}),
    ));
    keep(call(&h, "tutor_test", json!({"id": "p-api"})));
    let session = sine_session(&h, "canary", "guided");
    let reply = ask(&h, "r-canary", "hint", Some(&session), "I am stuck");
    keep(Ok(reply.clone()));
    let (r, events) = stream(
        &h,
        "tutor_run",
        json!({"request_id": "r-canary", "digest": reply["preview"]["digest"]}),
    );
    assert_eq!(r.as_ref().unwrap()["outcome"]["code"], "http_unauthorized");
    keep(r);
    keep(Ok(Value::Array(events)));
    keep(call(&h, "tutor_meter_get", Value::Null));
    keep(call(&h, "tutor_config_get", Value::Null));
    keep(call(&h, "backup_export", Value::Null));
    // The server got the key (so it was really in use), and nothing else did.
    assert!(denied.seen().iter().any(|r| r.contains(CANARY)));
    for (i, o) in outputs.iter().enumerate() {
        assert!(!o.contains(CANARY), "canary in output {i}");
    }
    eprintln!("canary child done");
}

#[test]
fn tutor_canary_key_never_reaches_sqlite_wal_export_errors_or_logs() {
    let dir = temp_dir("tutor-canary");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "canary_child_flow",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CANARY_DIR_ENV, &dir)
        .output()
        .unwrap();
    let (stdout, stderr) = (out.stdout, out.stderr);
    assert!(out.status.success(), "the child flow failed");
    assert!(contains(&stderr, b"canary child done"));
    assert!(contains(
        &stderr,
        b"atlas-desktop: command tutor_key_set ok"
    ));
    assert!(contains(&stderr, b"atlas-desktop: command tutor_run ok"));
    assert!(!contains(&stdout, CANARY.as_bytes()), "canary in stdout");
    assert!(!contains(&stderr, CANARY.as_bytes()), "canary in the log");
    let files = files_of(&dir);
    assert!(files.iter().any(|f| f.ends_with("fixture-backup.json")));
    for name in ["atlas.sqlite3", "atlas.sqlite3-wal"] {
        assert!(files.iter().any(|f| f.ends_with(name)), "{name} missing");
    }
    for f in files {
        let bytes = std::fs::read(&f).unwrap();
        assert!(
            !contains(&bytes, CANARY.as_bytes()),
            "canary in {}",
            f.file_name().unwrap().to_string_lossy()
        );
    }
}

// ---- asking -----------------------------------------------------------------------------

#[test]
fn tutor_ask_routes_local_when_no_slot_is_bound() {
    let h = host(&temp_dir("tutor-local"));
    let session = sine_session(&h, "local", "guided");
    let r = ask(&h, "r-1", "hint", Some(&session), "");
    assert_eq!(r["route"], "local");
    assert_eq!(r["skill"], "hint");
    assert!(r["output"].is_object());
}

#[test]
fn tutor_ask_routes_consent_when_a_slot_is_bound() {
    let server = ollama_hint_server();
    let h = host(&temp_dir("tutor-consent"));
    bind_ollama(&h, &server.url);
    let session = sine_session(&h, "consent", "guided");
    let r = ask(&h, "r-1", "hint", Some(&session), "Where do I start?");
    assert_eq!(r["route"], "consent");
    let p = &r["preview"];
    assert_eq!(p["request_id"], "r-1");
    assert!(p["digest"].as_str().is_some_and(|d| !d.is_empty()));
    assert!(p["user"].as_str().unwrap().contains("Where do I start?"));
    assert!(r["network"].is_object() || r["network"].is_string());
    // Nothing is sent before the run.
    assert!(server.seen().is_empty());
    // Declining drops the prepared request.
    ok(&h, "tutor_cancel", json!({"request_id": "r-1"}));
    let (e, _) = stream(
        &h,
        "tutor_run",
        json!({"request_id": "r-1", "digest": p["digest"]}),
    );
    assert_eq!(e.unwrap_err().code, "not_found");
}

#[test]
fn tutor_ask_unavailable_needs_model_skill_off_and_exam_blocked() {
    let h = host(&temp_dir("tutor-unavailable"));
    let guided = sine_session(&h, "guided", "guided");
    // The lesson skill has no local tutor and no slot is bound.
    let r = ask(&h, "r-1", "lesson", None, "Teach me sines");
    assert_eq!(r, json!({"route": "unavailable", "code": "needs_model"}));
    let r = ask(&h, "r-2", "hint", Some(&guided), "");
    assert_eq!(r["route"], "local");
    ok(&h, "preferences_update", json!({"skills_off": ["hint"]}));
    let r = ask(&h, "r-3", "hint", Some(&guided), "");
    assert_eq!(r, json!({"route": "unavailable", "code": "skill_off"}));
    ok(&h, "preferences_update", json!({"skills_off": []}));
    let exam = sine_session(&h, "exam", "exam");
    let r = ask(&h, "r-4", "hint", Some(&exam), "");
    assert_eq!(r["route"], "unavailable");
    assert!(r["code"].as_str().unwrap().starts_with("blocked_mode_"));
    let e = err(
        &h,
        "tutor_ask",
        json!({"request_id": "bad id!", "skill": "hint", "learner_text": ""}),
    );
    assert_eq!(reason(&e), "bad_request_id");
}

// ---- running ----------------------------------------------------------------------------

#[test]
fn tutor_run_streams_deltas_then_one_done_with_outcome_code() {
    let server = ollama_hint_server();
    let h = host(&temp_dir("tutor-run"));
    bind_ollama(&h, &server.url);
    let session = sine_session(&h, "run", "guided");
    let r = ask(&h, "r-run", "hint", Some(&session), "Help");
    let (res, events) = stream(
        &h,
        "tutor_run",
        json!({"request_id": "r-run", "digest": r["preview"]["digest"]}),
    );
    let summary = res.unwrap();
    assert_eq!(summary["outcome"]["code"], "valid");
    assert_eq!(summary["record"]["code"], "valid");
    assert_eq!(summary["session"]["requests"], 1);
    assert!(events.len() >= 3);
    let (last, deltas) = events.split_last().unwrap();
    assert!(deltas.iter().all(|e| e["body"]["kind"] == "delta"));
    assert_eq!(last["body"]["kind"], "done");
    assert_eq!(last["body"]["outcome"]["code"], "valid");
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]));
    // The same digest cannot run twice.
    let (again, _) = stream(
        &h,
        "tutor_run",
        json!({"request_id": "r-run", "digest": r["preview"]["digest"]}),
    );
    assert_eq!(again.unwrap_err().code, "not_found");
    // A wrong digest is refused.
    let r2 = ask(&h, "r-run-2", "hint", Some(&session), "Help");
    let (bad, _) = stream(
        &h,
        "tutor_run",
        json!({"request_id": "r-run-2", "digest": "0000"}),
    );
    assert_eq!(reason(&bad.unwrap_err()), "consent_digest_mismatch");
    drop(r2);
    let m = ok(&h, "tutor_meter_get", Value::Null);
    assert_eq!(m["all_time"]["requests"], 1);
    assert_eq!(m["recent"][0]["code"], "valid");
    assert_eq!(m["recent"][0]["skill"], "hint");
}

#[test]
fn tutor_run_cancel_mid_stream_ends_cancelled() {
    let server = ModelServer::start(|_, _| {
        let mut r = Reply::ok("application/x-ndjson", ollama_lines(HINT_REPLY, 2));
        r.delay = Duration::from_millis(150);
        r
    });
    let h = host(&temp_dir("tutor-cancel"));
    bind_ollama(&h, &server.url);
    let session = sine_session(&h, "cancel", "guided");
    let r = ask(&h, "r-cancel", "hint", Some(&session), "Help");
    let handle = h.handle();
    let fired = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let f = fired.clone();
    let res = h.call(
        "tutor_run",
        json!({"request": {"request_id": "r-cancel", "digest": r["preview"]["digest"]}, "onEvent": "__CHANNEL__:7"}),
        move |e| {
            if e["body"]["kind"] == "delta" && !f.swap(true, std::sync::atomic::Ordering::SeqCst) {
                let handle = handle.clone();
                std::thread::spawn(move || {
                    use tauri::Manager;
                    let req = serde_json::from_value(json!({"request_id": "r-cancel"})).unwrap();
                    tauri::async_runtime::block_on(atlas_desktop::commands::tutor_cancel(
                        handle.state(),
                        req,
                    ))
                    .unwrap();
                });
            }
        },
    );
    let summary = res.unwrap();
    assert_eq!(summary["outcome"]["code"], "cancelled");
    let m = ok(&h, "tutor_meter_get", Value::Null);
    assert_eq!(m["recent"][0]["code"], "cancelled");
}

#[test]
fn tutor_test_probes_the_profile_without_learner_text() {
    let server = ModelServer::start(|_, _| {
        Reply::ok(
            "application/json",
            vec![r#"{"models":[{"name":"qwen2.5:7b"}]}"#.into()],
        )
    });
    let h = host(&temp_dir("tutor-probe"));
    bind_ollama(&h, &server.url);
    let r = ok(&h, "tutor_test", json!({"id": "p-local"}));
    assert_eq!(r["code"], "ok");
    assert_eq!(r["models"], json!(["qwen2.5:7b"]));
    assert!(server.seen()[0].starts_with("GET /api/tags"));
}

// ---- drafts and generated packs ---------------------------------------------------------

fn gen_id(raw: &str) -> String {
    let i = raw.find("gen.").expect("pack id in the request");
    raw[i..i + 36].to_owned()
}

fn draft_server() -> ModelServer {
    let example = atlas_tutor::generate::prompt::full_example().to_owned();
    ModelServer::start(move |n, raw| {
        let id = gen_id(raw);
        let valid = example.replace("example.ohm", &id);
        // The first reply breaks the pack contract (an unknown field), the repair is valid.
        let text = if n == 0 {
            valid.replacen("\"title\"", "\"colour\": \"blue\", \"title\"", 1)
        } else {
            valid
        };
        Reply::ok("application/x-ndjson", ollama_lines(&text, 400))
    })
}

fn draft_request(request_id: &str) -> Value {
    json!({
        "request_id": request_id,
        "topic": "Ohm's law",
        "goal": "Compute currents and write the law for a 4 ohm resistor.",
        "source": {
            "title": "Physics notes, chapter 3",
            "text": "The current through a resistor is the voltage divided by the resistance: I = U / R.",
            "location": {"pages": [41, 42]}
        }
    })
}

fn answer_for(item: &Value, wrong_choice: bool) -> Value {
    let prompt = item["prompt"].as_str().unwrap_or("");
    match item["answer_kind"].as_str().unwrap() {
        "numeric" => json!({"kind": "numeric", "value": 1.5}),
        "choice" => {
            json!({"kind": "choice", "key": if wrong_choice { "halves" } else { "doubles" }})
        }
        "expression" => json!({"kind": "expression", "text": "U/4"}),
        scene => {
            assert!(prompt.contains("voltage"), "unexpected item {prompt}");
            json!({"kind": scene, "values": [8]})
        }
    }
}

fn placement(h: &Host, run_id: &str, pack_id: &str, wrong_choice: bool) {
    let mut st = ok(
        h,
        "run_start",
        json!({"run_id": run_id, "kind": "placement", "pack_id": pack_id, "pack_rev": 1}),
    );
    while let Some(item) = st.get("current").filter(|c| !c.is_null()).cloned() {
        st = ok(
            h,
            "run_answer",
            json!({"run_id": run_id, "answer": answer_for(&item, wrong_choice)}),
        );
    }
    ok(h, "run_finish", json!({"run_id": run_id}));
}

#[test]
fn tutor_draft_run_repairs_an_invalid_reply_then_saves_lists_and_runs_placement() {
    let server = draft_server();
    let h = host(&temp_dir("tutor-draft"));
    bind_ollama(&h, &server.url);
    let r = ok(&h, "draft_ask", draft_request("d-1"));
    assert_eq!(r["route"], "consent");
    let (res, events) = stream(
        &h,
        "draft_run",
        json!({"request_id": "d-1", "digest": r["preview"]["digest"]}),
    );
    let summary = res.unwrap();
    assert_eq!(summary["outcome"], "accepted");
    assert_eq!(summary["code"], "valid");
    assert_eq!(summary["max_attempts"], 3);
    let attempts = summary["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0]["record"]["code"], "invalid_output");
    assert!(!attempts[0]["problems"].as_array().unwrap().is_empty());
    assert_eq!(attempts[1]["record"]["code"], "valid");
    let kinds: Vec<&str> = events
        .iter()
        .map(|e| e["body"]["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.first(), Some(&"attempt_start"));
    assert_eq!(kinds.last(), Some(&"done"));
    let done = events.last().unwrap();
    assert_eq!(done["body"]["outcome"]["code"], "valid");
    // The review preview carries no answer keys.
    let preview = &summary["pack"];
    let pack_id = preview["pack_id"].as_str().unwrap().to_owned();
    assert!(pack_id.starts_with("gen."));
    assert_eq!(preview["tasks"].as_array().unwrap().len(), 4);
    let shown = format!("{preview}{done}");
    assert!(!shown.contains("\"correct\"") && !shown.contains("U/4"));
    // Two meter rows, one per attempt.
    let m = ok(&h, "tutor_meter_get", Value::Null);
    assert_eq!(m["all_time"]["requests"], 2);

    let item = ok(&h, "generated_save", json!({"pack_id": pack_id}));
    assert_eq!(item["generated"], true);
    let list = ok(&h, "generated_list", Value::Null);
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["pack_id"], pack_id);
    // Saving twice: the draft is no longer held.
    assert_eq!(
        err(&h, "generated_save", json!({"pack_id": pack_id})).code,
        "not_found"
    );

    ok(
        &h,
        "thread_create",
        json!({"id": "t-gen", "subject": "physics", "title": "Ohm", "kind": "lesson", "topic": "ohm"}),
    );
    let s = ok(
        &h,
        "session_begin",
        json!({"thread_id": "t-gen", "session_id": "s-gen", "pack_id": pack_id, "pack_rev": 1, "task_id": "current", "mode": "guided"}),
    );
    assert!(s.is_object());
    let st = ok(
        &h,
        "run_start",
        json!({"run_id": "run-gen-0", "kind": "placement", "pack_id": pack_id, "pack_rev": 1}),
    );
    assert!(st["total"].as_u64().unwrap() >= 2);
}

#[test]
fn tutor_generated_clear_passes_with_a_correct_run_and_refuses_a_failing_goal() {
    let server = draft_server();
    let h = host(&temp_dir("tutor-clear"));
    bind_ollama(&h, &server.url);
    let r = ok(&h, "draft_ask", draft_request("d-2"));
    let (res, _) = stream(
        &h,
        "draft_run",
        json!({"request_id": "d-2", "digest": r["preview"]["digest"]}),
    );
    let pack_id = res.unwrap()["pack"]["pack_id"].as_str().unwrap().to_owned();
    ok(&h, "generated_save", json!({"pack_id": pack_id}));

    placement(&h, "run-fail", &pack_id, true);
    let e = err(
        &h,
        "generated_clear",
        json!({"pack_id": pack_id, "run_id": "run-fail"}),
    );
    assert_eq!(e.code, "tutor");
    assert_eq!(reason(&e), "goal_not_passed");
    assert_eq!(ok(&h, "generated_list", Value::Null)[0]["generated"], true);

    placement(&h, "run-pass", &pack_id, false);
    let item = ok(
        &h,
        "generated_clear",
        json!({"pack_id": pack_id, "run_id": "run-pass"}),
    );
    assert_eq!(item["generated"], false);
    assert_eq!(item["placement"]["run_id"], "run-pass");
    assert_eq!(ok(&h, "generated_list", Value::Null)[0]["generated"], false);
}

#[test]
fn tutor_generated_discard_drops_the_accepted_draft() {
    let server = draft_server();
    let h = host(&temp_dir("tutor-discard"));
    bind_ollama(&h, &server.url);
    let r = ok(&h, "draft_ask", draft_request("d-3"));
    let (res, _) = stream(
        &h,
        "draft_run",
        json!({"request_id": "d-3", "digest": r["preview"]["digest"]}),
    );
    let pack_id = res.unwrap()["pack"]["pack_id"].as_str().unwrap().to_owned();
    ok(&h, "generated_discard", json!({"pack_id": pack_id}));
    assert_eq!(
        err(&h, "generated_save", json!({"pack_id": pack_id})).code,
        "not_found"
    );
    assert_eq!(ok(&h, "generated_list", Value::Null), json!([]));
}

// ---- PDF --------------------------------------------------------------------------------

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn tutor_pdf_import_extracts_text_from_the_fixture_and_refuses_non_pdf() {
    let h = host_with(
        &temp_dir("tutor-pdf"),
        KeyringBackend::None,
        Some(fixture("notes.pdf")),
    );
    let t = ok(&h, "pdf_import", Value::Null);
    assert_eq!(t["file_name"], "notes.pdf");
    assert_eq!(t["pages"], 1);
    assert_eq!(t["truncated"], false);
    assert!(t["text"].as_str().unwrap().contains("I = U / R"));

    let none = host(&temp_dir("tutor-pdf-none"));
    assert_eq!(ok(&none, "pdf_import", Value::Null), Value::Null);

    for (file, code) in [("blank.pdf", "no_text"), ("make_pdfs.py", "not_pdf")] {
        let h = host_with(
            &temp_dir("tutor-pdf-bad"),
            KeyringBackend::None,
            Some(fixture(file)),
        );
        let e = err(&h, "pdf_import", Value::Null);
        assert_eq!((e.code, reason(&e).as_str()), ("tutor", code), "{file}");
    }
    let big = vec![b' '; pdf::MAX_PDF_BYTES as usize + 1];
    assert_eq!(pdf::extract(&big, "big.pdf"), Err(pdf::PdfError::TooLarge));
    // Text over the cap is cut and marked.
    let long = pdf::extract(&std::fs::read(fixture("notes.pdf")).unwrap(), "notes.pdf").unwrap();
    assert!(long.text.chars().count() <= pdf::MAX_PDF_TEXT_CHARS);
}

// ---- the fixture host over TCP ----------------------------------------------------------

fn http(addr: std::net::SocketAddr, method: &str, path: &str, body: &str) -> (String, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut text = String::new();
    s.read_to_string(&mut text).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head.to_owned(), body.to_owned())
}

fn invoke_ok(addr: std::net::SocketAddr, cmd: &str, args: Value) -> Value {
    let (head, body) = http(addr, "POST", &format!("/invoke/{cmd}"), &args.to_string());
    assert!(head.starts_with("HTTP/1.1 200"), "{cmd}");
    let v: Value = serde_json::from_str(&body).unwrap();
    v.get("ok")
        .cloned()
        .unwrap_or_else(|| panic!("{cmd} failed: {}", v["err"]["code"]))
}

#[test]
fn tutor_fixture_host_serves_config_static_files_and_streams_ndjson_in_order() {
    let dist = temp_dir("fixture-dist");
    std::fs::write(
        dist.join("index.html"),
        "<!doctype html><title>Atlas</title>",
    )
    .unwrap();
    std::fs::create_dir_all(dist.join("assets")).unwrap();
    std::fs::write(dist.join("assets/app.js"), "console.log(1)").unwrap();
    let h = Host::new(
        Options {
            dist: Some(dist),
            data: temp_dir("fixture-data"),
            pdf: None,
            program: None,
        },
        KeyringBackend::None,
    );
    let addr = h.serve().unwrap();
    assert!(addr.ip().is_loopback());

    let (head, body) = http(addr, "GET", "/", "");
    assert!(head.contains("Content-Type: text/html"));
    assert!(body.contains("<title>Atlas</title>"));
    let (head, _) = http(addr, "GET", "/settings/models", "");
    assert!(head.starts_with("HTTP/1.1 200") && head.contains("text/html"));
    let (head, _) = http(addr, "GET", "/assets/app.js", "");
    assert!(head.contains("Content-Type: text/javascript"));
    let (head, _) = http(addr, "GET", "/assets/missing.js", "");
    assert!(head.starts_with("HTTP/1.1 404"));
    let (head, _) = http(addr, "GET", "/../Cargo.toml", "");
    assert!(head.starts_with("HTTP/1.1 404"));

    let c = invoke_ok(addr, "tutor_config_get", json!({}));
    assert_eq!(c["providers"], json!([]));
    let (_, body) = http(
        addr,
        "POST",
        "/invoke/tutor_key_set",
        r#"{"request":{"id":"p-none","key":"x"}}"#,
    );
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["err"]["code"], "not_found");

    let server = ollama_hint_server();
    invoke_ok(
        addr,
        "tutor_provider_save",
        json!({"request": {"id": "p-local", "kind": "ollama", "label": "Local", "endpoint": server.url, "model": OLLAMA_MODEL}}),
    );
    invoke_ok(
        addr,
        "tutor_slots_set",
        json!({"request": {"strong": "p-local", "cheap": "p-local"}}),
    );
    invoke_ok(
        addr,
        "thread_create",
        json!({"request": {"id": "t-tcp", "subject": "math", "title": "Sine", "kind": "lesson", "topic": "sine"}}),
    );
    let rev = invoke_ok(addr, "pack_list", json!({}))
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "atlas.sine")
        .unwrap()["rev"]
        .clone();
    invoke_ok(
        addr,
        "session_begin",
        json!({"request": {"thread_id": "t-tcp", "session_id": "s-tcp", "pack_id": "atlas.sine", "pack_rev": rev, "task_id": "highest-point", "mode": "guided"}}),
    );
    let reply = invoke_ok(
        addr,
        "tutor_ask",
        json!({"request": {"request_id": "r-tcp", "skill": "hint", "session_id": "s-tcp", "learner_text": "Help"}}),
    );
    assert_eq!(reply["route"], "consent");

    let args = json!({"request": {"request_id": "r-tcp", "digest": reply["preview"]["digest"]}, "onEvent": "__CHANNEL__:3"});
    let mut s = TcpStream::connect(addr).unwrap();
    let body = args.to_string();
    write!(
        s,
        "POST /invoke/tutor_run HTTP/1.1\r\nHost: {addr}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut reader = BufReader::new(s);
    let mut head = String::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if line == "\r\n" {
            break;
        }
        head.push_str(&line);
    }
    assert!(head.contains("Content-Type: application/x-ndjson"));
    let lines: Vec<Value> = reader
        .lines()
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();
    let (last, events) = lines.split_last().unwrap();
    assert_eq!(last["ok"]["outcome"]["code"], "valid");
    assert!(events.len() >= 2);
    assert!(events.iter().all(|l| l.get("event").is_some()));
    let seqs: Vec<u64> = events
        .iter()
        .map(|l| l["event"]["seq"].as_u64().unwrap())
        .collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(events.last().unwrap()["event"]["body"]["kind"], "done");
}
