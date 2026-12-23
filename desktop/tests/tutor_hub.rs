//! MVP v2 provider hub: local detection, the active provider, automatic slots, consent
//! policies and the subscription and custom CLIs, through the registered commands. Fake
//! programs and loopback servers only.
#![cfg(unix)]
// The fake programs are shell scripts.
#![cfg(unix)]

mod common;

use std::path::Path;

use atlas_desktop::commands::CommandError;
use atlas_desktop::tutor::keyring::KeyringBackend;
use atlas_desktop::tutor::{Provider, TutorState};
use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};

const CODEX_SIGNED_OUT: &str = "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'codex-cli 0.146.0' ;;\n  login) echo 'Not logged in' >&2; exit 1 ;;\n  *) exit 1 ;;\nesac\n";
const VERSION_ONLY: &str = "#!/bin/sh\necho '1.0.0'\n";

fn reason(e: &CommandError) -> &str {
    e.detail
        .as_ref()
        .and_then(|d| d["reason"].as_str())
        .unwrap_or("")
}

fn hub(tag: &str, path: &Path) -> Host {
    // Port 9 (discard) refuses: no Ollama unless a test names one.
    let tutor = TutorState::new(KeyringBackend::None)
        .with_path(path.to_str().unwrap())
        .with_ollama("http://127.0.0.1:9");
    host_tutor(&temp_dir(tag), tutor)
}

fn save(h: &Host, id: &str, kind: &str, endpoint: &str) -> Value {
    ok(h, "tutor_provider_save", profile(id, kind, endpoint))
}

fn profile(id: &str, kind: &str, endpoint: &str) -> Value {
    json!({"id": id, "kind": kind, "label": id, "endpoint": endpoint, "model": "m"})
}

fn config(h: &Host) -> Value {
    ok(h, "tutor_config_get", Value::Null)
}

fn kind(c: &Value, kind: &str) -> Value {
    let kinds = c["kinds"].as_array().unwrap();
    kinds.iter().find(|k| k["kind"] == kind).unwrap().clone()
}

const LOCAL: &str = "http://127.0.0.1:9";

#[test]
fn a_cli_is_offered_exactly_when_its_program_is_found() {
    let bin = temp_dir("hub-kinds");
    let codex = fake_program(&bin, "codex", CODEX_SIGNED_OUT);
    let h = hub("hub-kinds-data", &bin);
    let c = config(&h);
    let k = kind(&c, "codex_cli");
    assert_eq!(k["offered"], true);
    assert_eq!(k["default_endpoint"], codex.as_str());
    assert_eq!(k["sign_in"], "codex login");
    let k = kind(&c, "gemini_cli");
    assert_eq!(k["offered"], false);
    assert_eq!(k["reason"], "cli_not_installed");
    assert_eq!(kind(&c, "custom_cli")["offered"], true);
    let e = err(&h, "tutor_provider_save", profile("p-g", "gemini_cli", ""));
    assert_eq!(reason(&e), "cli_not_installed");
    // A found program is probed for its sign-in too.
    assert_eq!(
        save(&h, "p-codex", "codex_cli", "")["endpoint"],
        codex.as_str()
    );
    let t = ok(&h, "tutor_test", json!({"id": "p-codex"}));
    assert_eq!(t["code"], "cli_not_authenticated");
    assert!(!t.to_string().contains("logged"), "program text leaked");
}

#[test]
fn the_first_provider_is_bound_and_active_without_a_visit_to_the_slots() {
    let h = hub("hub-bind", &temp_dir("hub-bind-bin"));
    assert_eq!(config(&h)["active"], Value::Null);
    save(&h, "p-1", "ollama", LOCAL);
    let c = config(&h);
    let bound = json!({"strong": "p-1", "cheap": "p-1", "vision": null});
    assert_eq!(c["slots"], bound);
    assert_eq!(c["active"], "p-1");
    // The second one and an edit of the first change nothing.
    save(&h, "p-2", "ollama", LOCAL);
    save(&h, "p-1", "ollama", LOCAL);
    assert_eq!(config(&h)["slots"], bound);
    // A slot emptied on purpose stays empty on an edit, and is filled by a new provider.
    ok(&h, "tutor_slots_set", json!({"strong": null}));
    save(&h, "p-2", "ollama", LOCAL);
    assert_eq!(config(&h)["slots"]["strong"], Value::Null);
    save(&h, "p-3", "ollama", LOCAL);
    assert_eq!(
        config(&h)["slots"],
        json!({"strong": "p-3", "cheap": "p-1", "vision": null})
    );
}

#[test]
fn active_set_switches_the_model_in_one_call() {
    let h = hub("hub-active", &temp_dir("hub-active-bin"));
    save(&h, "p-1", "ollama", LOCAL);
    save(&h, "p-2", "ollama", LOCAL);
    let s = ok(&h, "tutor_active_set", json!({"provider_id": "p-2"}));
    assert_eq!(s, json!({"strong": "p-2", "cheap": "p-2", "vision": null}));
    assert_eq!(config(&h)["active"], "p-2");
    // Two different providers are the learner's choice: only the chat slot changes.
    ok(&h, "tutor_slots_set", json!({"cheap": "p-1"}));
    save(&h, "p-3", "ollama", LOCAL);
    let s = ok(&h, "tutor_active_set", json!({"provider_id": "p-3"}));
    assert_eq!(s, json!({"strong": "p-2", "cheap": "p-3", "vision": null}));
    let e = err(&h, "tutor_active_set", json!({"provider_id": "p-9"}));
    assert_eq!(e.code, "not_found");
}

#[test]
fn consent_policy_defaults_to_auto_and_survives_edits_and_a_restart() {
    // A profile stored before MVP v2 has neither field.
    let old: Provider = serde_json::from_value(json!({"id": "p", "kind": "ollama", "label": "L",
            "endpoint": LOCAL, "model": "m"}))
    .unwrap();
    assert_eq!(
        serde_json::to_value(&old).unwrap()["consent_policy"],
        "auto"
    );

    let data = temp_dir("hub-policy");
    {
        let h = host(&data);
        assert_eq!(save(&h, "p-1", "ollama", LOCAL)["consent_policy"], "auto");
        let mut r = profile("p-1", "ollama", LOCAL);
        r["consent_policy"] = json!("every");
        assert_eq!(ok(&h, "tutor_provider_save", r)["consent_policy"], "every");
        // An edit without the field keeps it; an unknown value is refused.
        assert_eq!(save(&h, "p-1", "ollama", LOCAL)["consent_policy"], "every");
        let mut r = profile("p-1", "ollama", LOCAL);
        r["consent_policy"] = json!("never");
        assert_eq!(err(&h, "tutor_provider_save", r).code, "invalid");
    }
    let c = config(&host(&data));
    assert_eq!(c["providers"][0]["consent_policy"], "every");
}

#[test]
fn detect_local_lists_the_programs_and_ollama_and_saves_nothing() {
    let bin = temp_dir("hub-detect");
    let claude = fake_program(&bin, "claude", VERSION_ONLY);
    fake_program(&bin, "codex", "#!/bin/sh\nexit 3\n");
    fake_program(&bin, "opencode", VERSION_ONLY);
    let server = ModelServer::start(|_, _| {
        Reply::ok(
            "application/json",
            vec![r#"{"models":[{"name":"qwen2.5:7b"}]}"#.into()],
        )
    });
    let tutor = TutorState::new(KeyringBackend::None)
        .with_path(bin.to_str().unwrap())
        .with_ollama(&server.url);
    let h = host_tutor(&temp_dir("hub-detect-data"), tutor);
    let d = ok(&h, "tutor_detect_local", Value::Null);
    let clis = d["clis"].as_array().unwrap();
    let names: Vec<_> = clis
        .iter()
        .map(|c| c["program"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["claude", "codex", "gemini", "opencode"]);
    assert_eq!(
        clis[0],
        json!({"kind": "claude_cli", "program": "claude", "path": claude, "version_ok": true})
    );
    assert_eq!(
        clis[1]["version_ok"], false,
        "a broken program is found, not usable"
    );
    assert_eq!(clis[2]["path"], Value::Null);
    assert_eq!(clis[3]["kind"], "custom_cli");
    assert_eq!(
        d["ollama"],
        json!({"endpoint": server.url, "models": ["qwen2.5:7b"]})
    );
    assert_eq!(config(&h)["providers"], json!([]));
}

#[test]
fn detect_local_gives_up_on_a_silent_ollama_in_time() {
    // Accepts connections (backlog) and never answers.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let tutor = TutorState::new(KeyringBackend::None)
        .with_path(temp_dir("hub-empty").to_str().unwrap())
        .with_ollama(&format!("http://{}", silent.local_addr().unwrap()));
    let h = host_tutor(&temp_dir("hub-silent"), tutor);
    let started = std::time::Instant::now();
    let d = ok(&h, "tutor_detect_local", Value::Null);
    assert_eq!(d["ollama"], Value::Null);
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
}

#[test]
fn a_custom_cli_is_saved_with_its_arguments_and_answers() {
    let bin = temp_dir("hub-custom");
    let program = fake_program(
        &bin,
        "my-model",
        &format!(
            "#!/bin/sh\ncat > /dev/null\n[ \"$1\" = run ] || exit 9\ncat <<'EOF'\n{HINT_REPLY}\nEOF\n"
        ),
    );
    let h = hub("hub-custom-data", &temp_dir("hub-custom-path"));
    // A path the learner never chose in the dialog is not run, whoever asks.
    let e = err(
        &h,
        "tutor_provider_save",
        profile("p-c", "custom_cli", &program),
    );
    assert_eq!(reason(&e), "program_not_picked");
    allow_program(&h, &program);
    let mut r = profile("p-c", "custom_cli", &program);
    r["args"] = json!(["run"]);
    assert_eq!(ok(&h, "tutor_provider_save", r)["args"], json!(["run"]));
    assert_eq!(
        save(&h, "p-c", "custom_cli", &program)["args"],
        json!(["run"])
    );

    let session = sine_session(&h, "custom", "guided");
    let a = ok(
        &h,
        "tutor_ask",
        json!({"request_id": "r-1", "skill": "hint", "session_id": session, "learner_text": "?"}),
    );
    assert_eq!(a["preview"]["endpoint"], program.as_str());
    assert_eq!(a["preview"]["args"], json!(["run"]));
    let (r, _) = stream(
        &h,
        "tutor_run",
        json!({"request_id": "r-1", "digest": a["preview"]["digest"]}),
    );
    assert_eq!(r.unwrap()["outcome"]["code"], "valid");

    std::fs::rename(&program, bin.join("moved")).unwrap();
    let t = ok(&h, "tutor_test", json!({"id": "p-c"}));
    assert_eq!(t["code"], "cli_not_installed");
}

#[test]
fn a_custom_cli_is_never_a_shell_or_a_missing_program() {
    let bin = temp_dir("hub-shell");
    let link = bin.join("innocent");
    std::os::unix::fs::symlink("/bin/sh", &link).unwrap();
    let h = hub("hub-shell-data", &bin);
    let missing = bin.join("missing");
    for (endpoint, code) in [
        ("/bin/sh", "destination_shell"),
        (link.to_str().unwrap(), "destination_shell"),
        (missing.to_str().unwrap(), "cli_not_installed"),
        ("my-model", "destination_relative_binary"),
    ] {
        let e = err(
            &h,
            "tutor_provider_save",
            profile("p-c", "custom_cli", endpoint),
        );
        assert_eq!(reason(&e), code, "{endpoint}");
    }
    assert_eq!(config(&h)["providers"], json!([]));
}

/// `python` with other arguments is another program: one choice covers one save.
#[test]
fn new_arguments_of_a_custom_cli_need_a_new_choice() {
    let program = fake_program(&temp_dir("hub-args-bin"), "tool", VERSION_ONLY);
    let h = hub("hub-args-data", &temp_dir("hub-args-path"));
    let with = |args: Value| {
        let mut r = profile("p-a", "custom_cli", &program);
        r["args"] = args;
        r
    };
    allow_program(&h, &program);
    ok(&h, "tutor_provider_save", with(json!(["--plain"])));
    // The same again, as after a change of the policy, needs no dialog.
    ok(&h, "tutor_provider_save", with(json!(["--plain"])));
    let e = err(&h, "tutor_provider_save", with(json!(["-c", "other"])));
    assert_eq!(reason(&e), "program_not_picked");
    allow_program(&h, &program);
    ok(&h, "tutor_provider_save", with(json!(["--json"])));
}

/// The conversation goes to the address of the provider: an unknown one is the learner's choice.
#[test]
fn an_unknown_address_is_saved_only_when_confirmed_and_once() {
    let h = hub("hub-address-data", &temp_dir("hub-address-path"));
    let at = |url: &str| profile("p-u", "openai_compatible", url);
    let refused = |url: &str| {
        let e = err(&h, "tutor_provider_save", at(url));
        assert_eq!(reason(&e), "address_not_confirmed", "{url}");
    };
    refused("https://llm.example.test/v1");
    let c = ok(&h, "tutor_config_get", Value::Null);
    assert_eq!(c["providers"], json!([]), "nothing was saved");
    allow_address(&h, "https://llm.example.test/v1");
    refused("https://other.example.test/v1");
    ok(&h, "tutor_provider_save", at("https://llm.example.test/v1"));
    // Another path or policy on the same server asks nothing.
    let mut r = at("https://llm.example.test/v2");
    r["consent_policy"] = json!("every");
    ok(&h, "tutor_provider_save", r);
    // Away and back is a new choice: a confirmation covers one save.
    ok(&h, "tutor_provider_save", at("http://127.0.0.1:9/v1"));
    refused("https://llm.example.test/v1");
    // The services the app names itself and this computer need none.
    ok(
        &h,
        "tutor_provider_save",
        at("https://openrouter.ai/api/v1"),
    );
}
