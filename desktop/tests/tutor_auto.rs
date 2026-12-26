//! Programs that connect themselves (D-130), driven through the command as the window does it.
#![cfg(unix)]

mod common;

use std::path::Path;

use atlas_desktop::tutor::TutorState;
use atlas_desktop::tutor::keyring::KeyringBackend;
use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};

const EMAIL: &str = "canary.learner@example.org";

fn claude(signed_in: bool) -> String {
    format!(
        "#!/bin/sh\ncase \"$1\" in\n  --version) echo '2.1.354 (Claude Code)' ;;\n  auth) echo '{{\"loggedIn\":{signed_in},\"authMethod\":\"claude.ai\",\"subscriptionType\":\"max\",\"email\":\"{EMAIL}\"}}' ;;\n  *) echo asked >> \"$(dirname \"$0\")/asked\"; exit 1 ;;\nesac\n"
    )
}
const CODEX: &str = "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'codex-cli 0.177.4' ;;\n  login) echo 'Logged in using ChatGPT' >&2 ;;\n  *) echo asked >> \"$(dirname \"$0\")/asked\"; exit 1 ;;\nesac\n";

/// OpenCode signed in to `service`, with a model that is paid with data and one of a service
/// without a sign-in in its list.
fn opencode(service: &str) -> String {
    format!(
        "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'opencode v2.5.1' ;;\n  auth) echo '[{{\"id\":\"{service}\",\"connections\":[{{\"type\":\"credential\",\"label\":\"API key\"}}]}}]' ;;\n  models) printf '%s\\n' {service}/beam-contributor {service}/glm-5.4 {service}/deepseek-v4.1-flash opencode/big-pickle ;;\n  *) echo asked >> \"$(dirname \"$0\")/asked\"; exit 1 ;;\nesac\n"
    )
}

fn host_at(data: &Path, bin: &Path) -> Host {
    let tutor = TutorState::new(KeyringBackend::None)
        .with_path(bin.to_str().unwrap())
        .with_ollama("http://127.0.0.1:9")
        .with_auto_connect();
    host_tutor(data, tutor)
}

fn find(h: &Host) -> Value {
    ok(h, "tutor_connect_found", Value::Null)
}

fn config(h: &Host) -> Value {
    ok(h, "tutor_config_get", Value::Null)
}

fn ids(c: &Value) -> Vec<&str> {
    let all = c["providers"].as_array().unwrap();
    all.iter().map(|p| p["id"].as_str().unwrap()).collect()
}

fn save(h: &Host, id: &str, kind: &str, endpoint: &str) {
    let p = json!({"id": id, "kind": kind, "label": id, "endpoint": endpoint, "model": ""});
    ok(h, "tutor_provider_save", p);
}

#[test]
fn signed_in_programs_connect_themselves_and_claude_answers() {
    let bin = temp_dir("auto-both-bin");
    fake_program(&bin, "claude", &claude(true));
    fake_program(&bin, "codex", CODEX);
    let data = temp_dir("auto-both");
    let h = host_at(&data, &bin);
    let r = find(&h);
    assert_eq!(r["connected"], json!(["p-claude", "p-codex"]));
    assert_eq!(
        r["programs"],
        json!([
            {"kind": "claude_cli", "code": "ok", "plan": "max", "off": false},
            {"kind": "codex_cli", "code": "ok", "plan": "chatgpt", "off": false},
            {"kind": "opencode_cli", "code": "cli_not_installed", "plan": null, "off": false},
        ])
    );
    let c = config(&h);
    assert_eq!(ids(&c), ["p-claude", "p-codex"]);
    assert_eq!(c["active"], "p-claude");
    // A second look and a restart change nothing.
    assert_eq!(find(&h)["connected"], json!([]));
    drop(h);
    let h = host_at(&data, &bin);
    assert_eq!(find(&h)["connected"], json!([]));
    assert_eq!(config(&h)["slots"], c["slots"]);
    // Neither program got a question, and nothing that names the learner was kept.
    assert!(!bin.join("asked").exists());
    drop(h);
    for file in std::fs::read_dir(&data).unwrap() {
        let path = file.unwrap().path();
        if path.is_file() {
            let bytes = std::fs::read(&path).unwrap();
            let found = bytes.windows(EMAIL.len()).any(|w| w == EMAIL.as_bytes());
            assert!(!found, "the e-mail address is in {}", path.display());
        }
    }
}

#[test]
fn a_signed_out_program_waits_and_connects_after_the_sign_in() {
    let bin = temp_dir("auto-out-bin");
    fake_program(&bin, "claude", &claude(false));
    let h = host_at(&temp_dir("auto-out"), &bin);
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][0]["code"], "cli_not_authenticated");
    assert_eq!(r["programs"][1]["code"], "cli_not_installed");
    assert!(ids(&config(&h)).is_empty());
    fake_program(&bin, "claude", &claude(true));
    assert_eq!(find(&h)["connected"], json!(["p-claude"]));
    assert_eq!(config(&h)["active"], "p-claude");
}

#[test]
fn a_removed_program_stays_away_until_it_is_connected_by_hand() {
    let bin = temp_dir("auto-off-bin");
    fake_program(&bin, "claude", &claude(true));
    let data = temp_dir("auto-off");
    let h = host_at(&data, &bin);
    find(&h);
    ok(&h, "tutor_provider_remove", json!({"id": "p-claude"}));
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][0]["off"], true);
    drop(h);
    // Also after a restart.
    let h = host_at(&data, &bin);
    assert_eq!(find(&h)["connected"], json!([]));
    assert!(ids(&config(&h)).is_empty());
    // It is not even started.
    let started = "#!/bin/sh\necho x >> \"$(dirname \"$0\")/started\"\nexit 1\n";
    fake_program(&bin, "claude", started);
    assert_eq!(find(&h)["programs"][0]["code"], "off");
    assert!(!bin.join("started").exists());
    fake_program(&bin, "claude", &claude(true));
    // Connected by hand and taken back by the page after a failed test: away as before.
    save(&h, "p-hand", "claude_cli", "");
    ok(
        &h,
        "tutor_provider_remove",
        json!({"id": "p-hand", "undo": true}),
    );
    assert_eq!(find(&h)["connected"], json!([]));
    // Connected by hand and then removed by the learner in the usual way: also away.
    save(&h, "p-hand", "claude_cli", "");
    assert_eq!(find(&h)["programs"][0]["code"], "ok");
    ok(&h, "tutor_provider_remove", json!({"id": "p-hand"}));
    assert_eq!(find(&h)["connected"], json!([]));
}

#[test]
fn the_choice_of_the_learner_is_not_touched() {
    let bin = temp_dir("auto-choice-bin");
    fake_program(&bin, "claude", &claude(true));
    fake_program(&bin, "codex", CODEX);
    let h = host_at(&temp_dir("auto-choice"), &bin);
    // One program connected by hand before keeps its profile and its place.
    save(&h, "p-mine", "codex_cli", "");
    let slots = config(&h)["slots"].clone();
    assert_eq!(find(&h)["connected"], json!(["p-claude"]));
    let c = config(&h);
    assert_eq!(ids(&c), ["p-mine", "p-claude"]);
    assert_eq!(c["slots"], slots);
    // The offline tutor is a choice too.
    ok(
        &h,
        "tutor_provider_remove",
        json!({"id": "p-claude", "undo": true}),
    );
    ok(
        &h,
        "tutor_slots_set",
        json!({"strong": null, "cheap": null}),
    );
    assert_eq!(find(&h)["connected"], json!(["p-claude"]));
    assert_eq!(config(&h)["active"], Value::Null);
}

#[test]
fn a_connected_program_tells_its_plan_and_limits_and_nothing_is_stored() {
    let bin = temp_dir("auto-plan-bin");
    let script = claude(true).replace(
        "*) echo asked",
        "-p) while read -r line; do case \"$line\" in\n    *initialize*) echo '{\"type\":\"control_response\",\"response\":{\"request_id\":\"1\",\"response\":{\"account\":{\"email\":\"canary.learner@example.org\"},\"models\":[{\"value\":\"opus\",\"displayName\":\"Opus 5.6\"}]}}}' ;;\n    *get_usage*) echo '{\"type\":\"control_response\",\"response\":{\"request_id\":\"2\",\"response\":{\"subscription_type\":\"max\",\"rate_limits\":{\"five_hour\":{\"utilization\":14,\"resets_at\":\"2026-12-25T15:30:00Z\"}}}}}' ;;\n  esac; done ;;\n  *) echo asked",
    );
    fake_program(&bin, "claude", &script);
    fake_program(&bin, "codex", CODEX);
    let data = temp_dir("auto-plan");
    let h = host_at(&data, &bin);
    let tell = |h: &Host| ok(h, "tutor_subscriptions", Value::Null);
    // Nothing is connected: no program is asked.
    assert_eq!(tell(&h), json!([]));
    find(&h);
    assert_eq!(
        tell(&h),
        json!([
            {
                "kind": "claude_cli", "plan": "max",
                "models": [{"id": "opus", "name": "Opus 5.6"}],
                "limits": [{"minutes": 300, "used": 14, "resets_utc": 1_798_212_600}],
            },
            // This one knows no such request: nothing is claimed about it.
            {"kind": "codex_cli", "plan": null, "models": [], "limits": []},
        ])
    );
    // With a key of the learner's own the subscription does not answer.
    ok(
        &h,
        "tutor_key_set",
        json!({"id": "p-claude", "key": "sk-canary-1234567890"}),
    );
    assert_eq!(tell(&h).as_array().unwrap().len(), 1);
}

#[test]
fn a_host_that_was_not_asked_to_connects_nothing() {
    let bin = temp_dir("auto-none-bin");
    fake_program(&bin, "claude", &claude(true));
    let tutor = TutorState::new(KeyringBackend::None).with_path(bin.to_str().unwrap());
    let h = host_tutor(&temp_dir("auto-none"), tutor);
    assert_eq!(ok(&h, "tutor_subscriptions", Value::Null), json!([]));
    assert_eq!(find(&h), json!({"connected": [], "programs": []}));
    assert!(ids(&config(&h)).is_empty());
}

#[test]
fn opencode_connects_with_a_model_of_its_subscription() {
    let bin = temp_dir("auto-oc-bin");
    fake_program(&bin, "opencode", &opencode("opencode-go"));
    let h = host_at(&temp_dir("auto-oc"), &bin);
    let r = find(&h);
    assert_eq!(r["connected"], json!(["p-opencode"]));
    assert_eq!(r["programs"][2]["plan"], "go");
    let c = config(&h);
    assert_eq!(c["active"], "p-opencode");
    assert_eq!(
        c["providers"][0]["model"],
        "opencode-go/deepseek-v4.1-flash"
    );
    let s = ok(&h, "tutor_subscriptions", Value::Null);
    assert_eq!(s[0]["plan"], "go");
    let ids: Vec<_> = s[0]["models"].as_array().unwrap().iter().collect();
    assert_eq!(ids.len(), 2, "{ids:?}");
    assert!(!bin.join("asked").exists());
}

/// With a key that is paid by use only the learner can say which model may cost money.
#[test]
fn opencode_with_a_paid_key_waits_for_the_learner_to_choose_a_model() {
    let bin = temp_dir("auto-oc-paid-bin");
    let path = fake_program(&bin, "opencode", &opencode("openrouter"));
    let h = host_at(&temp_dir("auto-oc-paid"), &bin);
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][2]["code"], "ok");
    assert_eq!(r["programs"][2]["plan"], "api_key");
    let d = ok(&h, "tutor_detect_local", Value::Null);
    assert_eq!(
        d["clis"][3],
        json!({"kind": "opencode_cli", "program": "opencode", "path": path, "version_ok": true,
            "models": ["openrouter/glm-5.4", "openrouter/deepseek-v4.1-flash"]})
    );
    assert!(!bin.join("asked").exists());
}

/// Its two commands never run at the same time, and a sign-in that only its database has is not
/// taken for a missing one.
#[test]
fn opencode_is_asked_one_thing_at_a_time_and_its_unseen_sign_in_is_named() {
    let bin = temp_dir("auto-oc-order-bin");
    let one = "#!/bin/sh\nL=\"$(dirname \"$0\")/lock\"\nif [ \"$1\" != --version ]; then mkdir \"$L\" || exit 1; trap 'rmdir \"$L\"' EXIT; sleep 0.2; fi\n";
    let script = opencode("opencode-go").replace("#!/bin/sh\n", one);
    fake_program(&bin, "opencode", &script);
    let h = host_at(&temp_dir("auto-oc-order"), &bin);
    assert_eq!(find(&h)["connected"], json!(["p-opencode"]));

    let bin = temp_dir("auto-oc-unseen-bin");
    let script = "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.5.1' ;; auth) echo '[]' ;; models) echo opencode/big-pickle ;; esac\n";
    fake_program(&bin, "opencode", script);
    let h = host_at(&temp_dir("auto-oc-unseen"), &bin);
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][2]["code"], "cli_sign_in_unseen");
}

const OLD_CODEX: &str = "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'codex-cli 0.146.0' ;;\n  *) echo asked >> \"$(dirname \"$0\")/asked\"; exit 1 ;;\nesac\n";

const SIGNED_OUT_CODEX: &str = "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'codex-cli 0.177.4' ;;\n  login) echo 'Not logged in' >&2; exit 1 ;;\n  *) echo asked >> \"$(dirname \"$0\")/asked\"; exit 1 ;;\nesac\n";

fn host_with_path(data: &Path, dirs: &[&Path]) -> Host {
    let path = dirs
        .iter()
        .map(|d| d.to_str().unwrap())
        .collect::<Vec<_>>()
        .join(":");
    let tutor = TutorState::new(KeyringBackend::None)
        .with_path(&path)
        .with_ollama("http://127.0.0.1:9")
        .with_auto_connect();
    host_tutor(data, tutor)
}

fn kind_endpoint(c: &Value, kind: &str) -> String {
    c["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["kind"] == kind)
        .unwrap()["default_endpoint"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn old_codex_first_falls_back_to_later_good_one_in_path() {
    let first = temp_dir("auto-fb-old");
    let second = temp_dir("auto-fb-good");
    fake_program(&first, "codex", OLD_CODEX);
    let good_path = fake_program(&second, "codex", CODEX);
    let h = host_with_path(&temp_dir("auto-fb-data"), &[&first, &second]);
    let r = find(&h);
    assert_eq!(r["connected"], json!(["p-codex"]));
    assert_eq!(r["programs"][1]["code"], "ok");
    let c = config(&h);
    assert_eq!(c["providers"][0]["endpoint"], good_path);
    assert_eq!(kind_endpoint(&c, "codex_cli"), good_path);
    assert!(!first.join("asked").exists());
    assert!(!second.join("asked").exists());
}

#[test]
fn both_codex_old_reports_cli_bad_args_and_connects_nothing() {
    let first = temp_dir("auto-both-old-1");
    let second = temp_dir("auto-both-old-2");
    let first_path = fake_program(&first, "codex", OLD_CODEX);
    fake_program(&second, "codex", OLD_CODEX);
    let h = host_with_path(&temp_dir("auto-both-old-data"), &[&first, &second]);
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][1]["code"], "cli_bad_args");
    assert!(ids(&config(&h)).is_empty());
    assert_eq!(kind_endpoint(&config(&h), "codex_cli"), first_path);
    assert!(!first.join("asked").exists());
    assert!(!second.join("asked").exists());
}

#[test]
fn disappearing_chosen_program_falls_back_to_path_and_settles_again() {
    let first = temp_dir("auto-gone-1");
    let second = temp_dir("auto-gone-2");
    let third = temp_dir("auto-gone-3");
    let first_path = fake_program(&first, "codex", OLD_CODEX);
    let second_path = fake_program(&second, "codex", CODEX);
    let third_path = fake_program(&third, "codex", CODEX);
    let h = host_with_path(&temp_dir("auto-gone-data"), &[&first, &second, &third]);
    assert_eq!(find(&h)["connected"], json!(["p-codex"]));
    assert_eq!(kind_endpoint(&config(&h), "codex_cli"), second_path);
    std::fs::remove_file(&second_path).unwrap();
    // Stale choice is forgotten and PATH lookup falls back to the first entry.
    assert_eq!(kind_endpoint(&config(&h), "codex_cli"), first_path);
    // Next look settles again to the third candidate.
    assert_eq!(find(&h)["programs"][1]["code"], "ok");
    assert_eq!(kind_endpoint(&config(&h), "codex_cli"), third_path);
}

#[test]
fn good_or_signed_out_first_program_never_starts_the_second() {
    let started = "#!/bin/sh\necho x >> \"$(dirname \"$0\")/started\"\nexit 1\n";

    let first = temp_dir("auto-good-1");
    let second = temp_dir("auto-good-2");
    let first_path = fake_program(&first, "codex", CODEX);
    fake_program(&second, "codex", started);
    let h = host_with_path(&temp_dir("auto-good-data"), &[&first, &second]);
    assert_eq!(find(&h)["connected"], json!(["p-codex"]));
    assert_eq!(config(&h)["providers"][0]["endpoint"], first_path);
    assert!(!second.join("started").exists());

    let first = temp_dir("auto-out-1");
    let second = temp_dir("auto-out-2");
    fake_program(&first, "codex", SIGNED_OUT_CODEX);
    fake_program(&second, "codex", started);
    let h = host_with_path(&temp_dir("auto-out-data"), &[&first, &second]);
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][1]["code"], "cli_not_authenticated");
    assert!(!second.join("started").exists());
}

#[test]
fn removed_program_starts_neither_candidate() {
    let first = temp_dir("auto-off-multi-1");
    let second = temp_dir("auto-off-multi-2");
    fake_program(&first, "codex", OLD_CODEX);
    fake_program(&second, "codex", CODEX);
    let h = host_with_path(&temp_dir("auto-off-multi-data"), &[&first, &second]);
    assert_eq!(find(&h)["connected"], json!(["p-codex"]));
    ok(&h, "tutor_provider_remove", json!({"id": "p-codex"}));

    let started = "#!/bin/sh\necho x >> \"$(dirname \"$0\")/started\"\nexit 1\n";
    fake_program(&first, "codex", started);
    fake_program(&second, "codex", started);
    let r = find(&h);
    assert_eq!(r["programs"][1]["code"], "off");
    assert!(!first.join("started").exists());
    assert!(!second.join("started").exists());
}

#[test]
fn detect_finds_the_later_good_codex() {
    let first = temp_dir("auto-detect-old");
    let second = temp_dir("auto-detect-good");
    fake_program(&first, "codex", OLD_CODEX);
    let good_path = fake_program(&second, "codex", CODEX);
    let h = host_with_path(&temp_dir("auto-detect-data"), &[&first, &second]);
    let d = ok(&h, "tutor_detect_local", Value::Null);
    assert_eq!(
        d["clis"][1],
        json!({"kind": "codex_cli", "program": "codex", "path": good_path, "version_ok": true})
    );
    assert!(!first.join("asked").exists());
}

#[test]
fn a_program_too_new_to_be_known_is_not_replaced() {
    let first = temp_dir("auto-new-first");
    let second = temp_dir("auto-new-second");
    let newer = opencode("opencode-go").replace("v2.5.1", "v3.0.0");
    fake_program(&first, "opencode", &newer);
    let marked = opencode("opencode-go").replace(
        "#!/bin/sh\n",
        "#!/bin/sh\necho x >> \"$(dirname \"$0\")/started\"\n",
    );
    fake_program(&second, "opencode", &marked);
    let h = host_with_path(&temp_dir("auto-new-data"), &[&first, &second]);
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][2]["code"], "cli_bad_args");
    assert!(!second.join("started").exists());
}

const HANGING_CODEX: &str = "#!/bin/sh\nsleep 40\n";

#[test]
fn a_hanging_program_hides_neither_the_good_one_behind_it_nor_the_reason() {
    let (old, hanging, good) = (
        temp_dir("auto-hang-old"),
        temp_dir("auto-hang-hangs"),
        temp_dir("auto-hang-good"),
    );
    fake_program(&old, "codex", OLD_CODEX);
    fake_program(&hanging, "codex", HANGING_CODEX);
    let good_path = fake_program(&good, "codex", CODEX);
    let h = host_with_path(&temp_dir("auto-hang-data"), &[&old, &hanging, &good]);
    assert_eq!(find(&h)["connected"], json!(["p-codex"]));
    assert_eq!(kind_endpoint(&config(&h), "codex_cli"), good_path);
}

#[test]
fn an_old_program_is_named_old_even_when_those_behind_it_use_up_the_time() {
    let old = temp_dir("auto-used-old");
    fake_program(&old, "codex", OLD_CODEX);
    let hanging = ["auto-used-1", "auto-used-2", "auto-used-3"].map(temp_dir);
    for dir in &hanging {
        fake_program(dir, "codex", HANGING_CODEX);
    }
    let mut dirs = vec![old.as_path()];
    dirs.extend(hanging.iter().map(|d| d.as_path()));
    let h = host_with_path(&temp_dir("auto-used-data"), &dirs);
    let r = find(&h);
    assert_eq!(r["connected"], json!([]));
    assert_eq!(r["programs"][1]["code"], "cli_bad_args");
}

#[test]
fn detect_gives_a_slow_good_program_its_own_time() {
    let (first, second) = (temp_dir("auto-slow-old"), temp_dir("auto-slow-good"));
    let slow = |s: &str| s.replace("#!/bin/sh\n", "#!/bin/sh\nsleep 2.7\n");
    fake_program(&first, "codex", &slow(OLD_CODEX));
    let good_path = fake_program(&second, "codex", &slow(CODEX));
    let h = host_with_path(&temp_dir("auto-slow-data"), &[&first, &second]);
    let d = ok(&h, "tutor_detect_local", Value::Null);
    assert_eq!(d["clis"][1]["path"], good_path);
    assert_eq!(d["clis"][1]["version_ok"], true);
}
