//! The learner's model and effort: `tutor_model_set`, what `tutor_config_get` shows, what is
//! stored (and read by an older build), the model a program names, and what the free chat
//! and a background job pass to a fake CLI. No real provider.

// The fake program is a shell script.
#![cfg(unix)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use atlas_desktop::store::{AppStore, now};
use atlas_desktop::tutor::TutorState;
use atlas_desktop::tutor::keyring::KeyringBackend;
use common::fixture_host::{Host, Options};
use common::*;
use serde::Deserialize;
use serde_json::{Value, json};

/// The profile exactly as the builds before the effort read it: unknown fields refused.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct OldProvider {
    id: String,
    kind: String,
    label: String,
    endpoint: String,
    model: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    consent_policy: String,
}

/// A fake Claude Code: notes its arguments and answers, naming `claude-opus-5-6`.
fn fake_claude(dir: &Path, fail: bool) -> PathBuf {
    let bin = dir.join("claude");
    let events = [
        json!({"type": "system", "subtype": "init", "model": "claude-opus-5-6"}),
        json!({"type": "result", "subtype": if fail { "error" } else { "success" },
               "is_error": fail, "result": "Yes.", "stop_reason": "end_turn"}),
    ];
    let script = format!(
        "#!/bin/sh\ncat >/dev/null\nprintf '%s\\n' \"$@\" >'{}'\nprintf '%s\\n' '{}' '{}'\n",
        dir.join("args").display(),
        events[0],
        events[1]
    );
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

/// A host over `data` that looks for programs in `dir`: a second one is a restart.
fn host_in(data: &Path, dir: &Path) -> Host {
    let path = format!("{}:/usr/bin:/bin", dir.display());
    let tutor = TutorState::new(KeyringBackend::None).with_path(&path);
    let opts = Options {
        dist: None,
        data: data.to_path_buf(),
        pdf: None,
        program: None,
    };
    Host::with_tutor(opts, tutor)
}

/// A host with the fake program and its profile `p-1`, and its two folders.
fn cli_host(tag: &str, fail: bool) -> (Host, PathBuf, PathBuf) {
    let dir = temp_dir(tag);
    fake_claude(&dir, fail);
    let data = temp_dir(&format!("{tag}-data"));
    let h = host_in(&data, &dir);
    save(&h, "p-1", "claude_cli", "", "");
    (h, dir, data)
}

fn save(h: &Host, id: &str, kind: &str, endpoint: &str, model: &str) -> Value {
    let p = json!({"id": id, "kind": kind, "label": "P", "endpoint": endpoint, "model": model});
    ok(h, "tutor_provider_save", p)
}

fn config(h: &Host) -> Value {
    ok(h, "tutor_config_get", Value::Null)
}

fn profile(h: &Host) -> Value {
    config(h)["providers"][0].clone()
}

/// `[model, effort, reported_model]` of the profile.
fn choice(h: &Host) -> Value {
    let p = profile(h);
    json!([p["model"], p["effort"], p["reported_model"]])
}

fn set(h: &Host, request: Value) -> Value {
    ok(h, "tutor_model_set", request)
}

fn store(h: &Host) -> AppStore {
    use tauri::Manager;
    h.handle().state::<AppStore>().inner().clone()
}

fn stored(h: &Host) -> std::collections::BTreeMap<String, Value> {
    store(h).with(|s| s.tutor_settings()).unwrap()
}

fn put(h: &Host, key: &str, value: Value) {
    let key = key.to_owned();
    store(h)
        .with(move |s| s.tutor_setting_set(&key, &value, now()))
        .unwrap();
}

fn chat(h: &Host, id: &str) -> Value {
    let message = json!({"request_id": id, "thread_id": "t-1", "topic_title": "T",
        "mode": "explain", "ui_locale": "en", "message": "Why?"});
    let (r, _) = stream(h, "chat_send", message);
    r.expect("chat_send")
}

fn thread(h: &Host) {
    let own = json!({"id": "t-1", "subject": "mine", "title": "T", "kind": "own"});
    ok(h, "thread_create", own);
}

fn args(dir: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join("args")).unwrap();
    text.lines().map(str::to_owned).collect()
}

fn follows(args: &[String], flag: &str) -> Option<String> {
    let i = args.iter().position(|a| a == flag)?;
    args.get(i + 1).cloned()
}

#[test]
fn model_set_keeps_resets_refuses_and_replies_the_whole_config() {
    let (h, dir, _) = cli_host("model-set", false);
    let all = json!(["low", "medium", "high", "xhigh", "max"]);
    assert_eq!(profile(&h)["efforts"], all);
    assert_eq!(choice(&h), json!(["", null, null]));

    let reply = set(
        &h,
        json!({"provider_id": "p-1", "model": " opus ", "effort": "xhigh"}),
    );
    assert_eq!(reply, config(&h));
    assert_eq!(choice(&h), json!(["opus", "xhigh", null]));
    // Absent keeps, and the same request again changes nothing.
    set(&h, json!({"provider_id": "p-1"}));
    set(&h, json!({"provider_id": "p-1", "effort": "xhigh"}));
    assert_eq!(choice(&h), json!(["opus", "xhigh", null]));

    for bad in ["ultra", "HIGH", "", "high --model x"] {
        let request = json!({"provider_id": "p-1", "model": "sonnet", "effort": bad});
        let e = err(&h, "tutor_model_set", request);
        assert_eq!(e.code, "invalid", "{bad}");
        assert_eq!(
            choice(&h),
            json!(["opus", "xhigh", null]),
            "nothing changed"
        );
    }
    for model in ["-x", "a b", &"m".repeat(129)] {
        let e = err(
            &h,
            "tutor_model_set",
            json!({"provider_id": "p-1", "model": model}),
        );
        assert_eq!(e.detail.unwrap()["reason"], "destination_bad_model");
    }
    let longest = "m".repeat(128);
    set(&h, json!({"provider_id": "p-1", "model": longest}));
    let e = err(&h, "tutor_model_set", json!({"provider_id": "p-none"}));
    assert_eq!(e.code, "not_found");
    let extra = json!({"provider_id": "p-1", "endpoint": "/bin/sh"});
    err(&h, "tutor_model_set", extra);
    assert_eq!(
        profile(&h)["endpoint"],
        dir.join("claude").display().to_string()
    );

    // A model that does not take the stored level loses it; `null` resets both.
    set(
        &h,
        json!({"provider_id": "p-1", "model": "claude-sonnet-4-6"}),
    );
    assert_eq!(profile(&h)["effort"], Value::Null, "no xhigh on 4.6");
    set(&h, json!({"provider_id": "p-1", "effort": "max"}));
    set(
        &h,
        json!({"provider_id": "p-1", "model": "claude-haiku-4-5"}),
    );
    assert_eq!(profile(&h)["efforts"], json!([]));
    assert_eq!(profile(&h)["effort"], Value::Null);
    set(
        &h,
        json!({"provider_id": "p-1", "model": null, "effort": "low"}),
    );
    set(&h, json!({"provider_id": "p-1", "effort": null}));
    assert_eq!(choice(&h), json!(["", null, null]));
}

#[test]
fn saving_the_profile_keeps_an_effort_its_model_takes_and_drops_the_rest() {
    let (h, ..) = cli_host("model-save", false);
    set(&h, json!({"provider_id": "p-1", "effort": "xhigh"}));
    save(&h, "p-1", "claude_cli", "", "opus");
    assert_eq!(choice(&h), json!(["opus", "xhigh", null]));
    save(&h, "p-1", "claude_cli", "", "claude-opus-4-6");
    assert_eq!(profile(&h)["effort"], Value::Null);
    assert_eq!(stored(&h)["provider_efforts"], json!({}));
}

#[test]
fn the_stored_profiles_stay_readable_by_an_older_build() {
    let (h, dir, data) = cli_host("model-old", false);
    set(&h, json!({"provider_id": "p-1", "effort": "high"}));
    thread(&h);
    assert_eq!(chat(&h, "c-1")["code"], "valid");
    let all = stored(&h);
    let old: Vec<OldProvider> = serde_json::from_value(all["providers"].clone()).unwrap();
    assert_eq!(old.len(), 1);
    assert_eq!(all["provider_efforts"]["p-1"]["effort"], "high");
    assert_eq!(all["reported_models"]["p-1"]["name"], "claude-opus-5-6");
    // Both survive a restart.
    drop(h);
    let h = host_in(&data, &dir);
    assert_eq!(choice(&h), json!(["", "high", "claude-opus-5-6"]));
}

#[test]
fn a_profile_from_before_and_damaged_new_keys_still_load() {
    let dir = temp_dir("model-before-path");
    let bin = fake_claude(&dir, false);
    let data = temp_dir("model-before");
    let h = host_in(&data, &dir);
    let providers = json!([{"id": "p-1", "kind": "claude_cli", "label": "P",
        "endpoint": bin.display().to_string(), "model": "opus"}]);
    put(&h, "providers", providers);
    drop(h);
    let mut h = host_in(&data, &dir);
    assert_eq!(choice(&h), json!(["opus", null, null]));

    let effort = |e: &str, kind: &str| json!({"p-1": {"kind": kind, "effort": e}});
    let named = |name: &str, model: &str| {
        json!({"p-1": {"kind": "claude_cli", "endpoint": bin.display().to_string(),
                       "model": model, "name": name}})
    };
    for (efforts, reported) in [
        (json!("garbage"), json!(7)),
        (json!({"p-1": null}), json!({"p-1": []})),
        (effort("ultra", "claude_cli"), named("a\nb", "opus")),
        // Written for another kind or model: not this profile's.
        (effort("high", "codex_cli"), named("claude-x", "sonnet")),
        (
            effort("high", "claude_cli"),
            named(&"m".repeat(129), "opus"),
        ),
    ] {
        put(&h, "provider_efforts", efforts.clone());
        put(&h, "reported_models", reported);
        drop(h);
        h = host_in(&data, &dir);
        let want = if efforts == effort("high", "claude_cli") {
            json!(["opus", "high", null])
        } else {
            json!(["opus", null, null])
        };
        assert_eq!(choice(&h), want, "{efforts}");
    }
}

#[test]
fn the_named_model_leaves_with_the_model_or_the_profile_it_was_named_for() {
    let (h, dir, data) = cli_host("model-reported", false);
    thread(&h);
    assert_eq!(chat(&h, "c-1")["code"], "valid");
    assert_eq!(choice(&h), json!(["", null, "claude-opus-5-6"]));
    // A new label keeps it; a new model drops it, also after changing back.
    save(&h, "p-1", "claude_cli", "", "");
    assert_eq!(profile(&h)["reported_model"], "claude-opus-5-6");
    set(&h, json!({"provider_id": "p-1", "model": "opus"}));
    set(&h, json!({"provider_id": "p-1", "model": null}));
    drop(h);
    let h = host_in(&data, &dir);
    assert_eq!(choice(&h), json!(["", null, null]));

    assert_eq!(chat(&h, "c-2")["code"], "valid");
    set(&h, json!({"provider_id": "p-1", "effort": "low"}));
    ok(&h, "tutor_provider_remove", json!({"id": "p-1"}));
    assert_eq!(stored(&h)["reported_models"], json!({}));
    assert_eq!(stored(&h)["provider_efforts"], json!({}));
    save(&h, "p-1", "claude_cli", "", "");
    assert_eq!(choice(&h), json!(["", null, null]));
}

#[test]
fn a_failed_reply_names_no_model() {
    let (h, ..) = cli_host("model-failed", true);
    thread(&h);
    assert_ne!(chat(&h, "c-1")["code"], "valid");
    assert_eq!(profile(&h)["reported_model"], Value::Null);
}

#[test]
fn the_chat_takes_the_effort_and_a_background_job_does_not() {
    let (h, dir, _) = cli_host("model-args", false);
    thread(&h);
    chat(&h, "c-1");
    assert_eq!(follows(&args(&dir), "--effort"), None);
    assert_eq!(follows(&args(&dir), "--model"), None);

    set(
        &h,
        json!({"provider_id": "p-1", "model": "opus", "effort": "high"}),
    );
    chat(&h, "c-2");
    assert_eq!(follows(&args(&dir), "--effort").as_deref(), Some("high"));
    assert_eq!(follows(&args(&dir), "--model").as_deref(), Some("opus"));

    std::fs::remove_file(dir.join("args")).unwrap();
    let label = json!({"request_id": "l-1", "thread_id": "t-1", "ui_locale": "en"});
    ok(&h, "topic_label", label);
    assert_eq!(follows(&args(&dir), "--effort"), None, "naming a topic");
    assert_eq!(follows(&args(&dir), "--model").as_deref(), Some("opus"));
}

#[test]
fn haiku_is_asked_for_low_until_the_learner_chooses() {
    let (h, dir, _) = cli_host("haiku-low", false);
    thread(&h);
    let sent = |id: &str, request: Value| {
        set(&h, request);
        chat(&h, id);
        follows(&args(&dir), "--effort")
    };
    let default = || profile(&h)["default_effort"].clone();
    let model = |m: &str| json!({"provider_id": "p-1", "model": m});
    let effort = |e: Value| json!({"provider_id": "p-1", "effort": e});

    assert_eq!(sent("c-1", model("opus")), None, "only Haiku");
    assert_eq!(default(), Value::Null);
    // What the picker is told is what is sent, and it is not stored as a choice.
    assert_eq!(sent("c-2", model("haiku")).as_deref(), Some("low"));
    assert_eq!(default(), "low");
    assert_eq!(profile(&h)["effort"], Value::Null);
    // The learner's choice wins, and taking it back brings the default again.
    let high = sent("c-3", effort(json!("high")));
    assert_eq!(high.as_deref(), Some("high"));
    let back = sent("c-4", effort(Value::Null));
    assert_eq!(back.as_deref(), Some("low"));
    // A Haiku that takes no level is sent none.
    assert_eq!(sent("c-5", model("claude-haiku-4-5")), None);
}

/// The fake program notes the number of each process it runs as.
fn note_starts(dir: &Path) {
    let program = dir.join("claude");
    let script = std::fs::read_to_string(&program).unwrap();
    let noting = format!("#!/bin/sh\necho $$ >>'{}'\n", dir.join("starts").display());
    std::fs::write(&program, script.replacen("#!/bin/sh\n", &noting, 1)).unwrap();
}

fn starts(dir: &Path) -> Vec<String> {
    let all = std::fs::read_to_string(dir.join("starts")).unwrap_or_default();
    all.lines().map(str::to_owned).collect()
}

fn soon(done: &dyn Fn() -> bool) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !done() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    done()
}

/// Ended, though its parent may not have collected it yet (a zombie answers `kill -0`).
fn gone(pid: &str) -> bool {
    let r = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap();
    let state = String::from_utf8_lossy(&r.stdout).trim().to_owned();
    state.is_empty() || state.starts_with(['Z', 'X'])
}

/// The message the learner is typing.
fn typing() -> Value {
    json!({"request_id": "r-1", "thread_id": "t-1", "topic_title": "T",
        "mode": "explain", "ui_locale": "en", "message": "W"})
}

#[test]
fn claude_starts_while_the_learner_types_only_when_turned_on() {
    let (h, dir, data) = cli_host("claude-ready", false);
    thread(&h);
    note_starts(&dir);
    let starts = || starts(&dir);
    let typing = typing();

    assert_eq!(config(&h)["claude_ready"], false, "off by default");
    ok(&h, "chat_ready", typing.clone());
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(starts().is_empty(), "off: nothing starts");

    assert_eq!(
        ok(&h, "tutor_claude_ready_set", json!({"enabled": true})),
        true
    );
    assert_eq!(config(&h)["claude_ready"], true);
    assert_eq!(stored(&h)["claude_ready"], true);
    ok(&h, "chat_ready", typing.clone());
    assert!(soon(&|| starts().len() == 1));
    let shown = ok(&h, "thread_open", json!({"thread_id": "t-1"}));
    assert_eq!(shown["messages"], json!([]), "typing stores nothing");
    assert_eq!(chat(&h, "c-1")["code"], "valid");
    assert_eq!(starts().len(), 1, "the waiting program answered");

    // Turned off: what waits ends, and typing starts nothing.
    ok(&h, "chat_ready", typing.clone());
    assert!(soon(&|| starts().len() == 2));
    let pid = starts()[1].clone();
    ok(&h, "tutor_claude_ready_set", json!({"enabled": false}));
    assert!(soon(&|| gone(&pid)));
    ok(&h, "chat_ready", typing);
    assert_eq!(starts().len(), 2);

    // Kept over a restart.
    ok(&h, "tutor_claude_ready_set", json!({"enabled": true}));
    drop(h);
    assert_eq!(config(&host_in(&data, &dir))["claude_ready"], true);
}

#[test]
fn a_waiting_claude_ends_when_its_provider_its_key_or_its_model_changes() {
    let (h, dir, _data) = cli_host("claude-ready-changes", false);
    thread(&h);
    note_starts(&dir);
    ok(&h, "tutor_claude_ready_set", json!({"enabled": true}));
    let p1 = json!({"id": "p-1"});
    let changes = [
        (
            "tutor_model_set",
            json!({"provider_id": "p-1", "model": "haiku"}),
        ),
        (
            "tutor_key_set",
            json!({"id": "p-1", "key": "ATLAS-CANARY-KEY-1"}),
        ),
        ("tutor_key_clear", p1.clone()),
        ("tutor_active_set", json!({"provider_id": "p-1"})),
        ("tutor_provider_remove", p1),
    ];
    for (n, (command, change)) in changes.into_iter().enumerate() {
        ok(&h, "chat_ready", typing());
        assert!(soon(&|| starts(&dir).len() == n + 1), "{command}: started");
        let pid = starts(&dir)[n].clone();
        assert!(!gone(&pid), "{command}: waits");
        ok(&h, command, change);
        assert!(soon(&|| gone(&pid)), "{command}: ended");
    }
    ok(&h, "chat_ready", typing());
    assert_eq!(starts(&dir).len(), 5, "nobody is left to start");
}
