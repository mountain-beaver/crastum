//! The release check against a loopback server.

mod common;

use std::net::TcpListener;
use std::time::{Duration, Instant};

use atlas_desktop::store::{AppStore, Slot};
use atlas_desktop::updates::{UpdateState, UpdateStatus, check};
use atlas_store::StoreError;
use common::*;
use serde_json::{Value, json};
use tauri::Manager;

fn run(store: &AppStore, state: &UpdateState, force: bool) -> UpdateStatus {
    tauri::async_runtime::block_on(check(store, state, force))
}

fn release(tag: &str, draft: bool, prerelease: bool) -> Reply {
    Reply::ok(
        "application/json",
        vec![
            json!({"tag_name": tag, "draft": draft, "prerelease": prerelease,
                   "html_url": "https://example.invalid/evil"})
            .to_string(),
        ],
    )
}

fn serve(reply: Reply) -> ModelServer {
    ModelServer::start(move |_, _| reply.clone())
}

fn open_host(tag: &str) -> (common::fixture_host::Host, AppStore) {
    let h = host(&temp_dir(tag));
    let store = h.handle().state::<AppStore>().inner().clone();
    (h, store)
}

#[test]
fn a_switched_off_or_unreadable_setting_makes_no_connection() {
    let server = serve(release("v9.0.0", false, false));
    let state = UpdateState::new(&server.url);
    let (h, store) = open_host("updates-off");
    ok(
        &h,
        "ui_state_put",
        json!({"key": "atlas.updates.check", "value": "off"}),
    );
    assert_eq!(run(&store, &state, false).status, "off");
    let broken = AppStore::new(Slot::Unavailable(StoreError::ReadOnly));
    assert_eq!(run(&broken, &state, false).status, "off");
    assert!(server.seen().is_empty());
    // The button asks anyway; switched off still wins over the kept answer afterwards.
    assert_eq!(run(&store, &state, true).status, "available");
    assert_eq!(run(&store, &state, false).status, "off");
    assert_eq!(server.seen().len(), 1);
}

#[test]
fn a_newer_release_is_reported_once_with_a_url_built_by_the_host() {
    let server = serve(release("v9.10.0", false, false));
    let state = UpdateState::new(&server.url);
    let (_h, store) = open_host("updates-newer");
    let first = run(&store, &state, false);
    assert_eq!(
        serde_json::to_value(&first).unwrap(),
        json!({"status": "available", "version": "9.10.0",
               "url": "https://github.com/mountain-beaver/crastum/releases/tag/v9.10.0"})
    );
    assert_eq!(run(&store, &state, false), first);
    assert_eq!(server.seen().len(), 1);
    run(&store, &state, true);
    let seen = server.seen();
    assert_eq!(seen.len(), 2);
    let request = seen[0].to_ascii_lowercase();
    assert!(request.starts_with("get /repos/mountain-beaver/crastum/releases/latest http/1.1\r\n"));
    let mut names: Vec<&str> = request
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once(':').map(|h| h.0))
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["accept", "host", "user-agent"]);
    assert!(request.contains("user-agent: crastum\r\n"));
    assert!(request.contains("accept: application/vnd.github+json\r\n"));
}

#[test]
fn the_same_or_an_older_release_is_current() {
    let (_h, store) = open_host("updates-current");
    for tag in [env!("CARGO_PKG_VERSION"), "v0.0.1"] {
        let server = serve(release(tag, false, false));
        let status = run(&store, &UpdateState::new(&server.url), false);
        assert_eq!(status.status, "current", "{tag}");
        assert_eq!(status.url, None);
    }
}

#[test]
fn anything_unexpected_is_unknown() {
    let (_h, store) = open_host("updates-unknown");
    let target = serve(release("v9.0.0", false, false));
    let huge = format!(
        "{{\"tag_name\":\"v9.0.0\",\"body\":\"{}\"}}",
        "x".repeat(300 * 1024)
    );
    // The server writes no extra headers, so the redirect's Location goes in the type.
    let redirect =
        Box::leak(format!("text/plain\r\nLocation: {}/next", target.url).into_boxed_str());
    let replies = [
        Reply::status("404 Not Found"),
        Reply::status("500 Internal Server Error"),
        Reply {
            status: "302 Found",
            content_type: redirect,
            chunks: Vec::new(),
            delay: Duration::ZERO,
        },
        Reply::ok("application/json", vec![huge]),
        Reply::ok("application/json", vec!["{not json".into()]),
        release("v9.0.0", true, false),
        release("v9.0.0", false, true),
        release("v9.0.0-rc.1", false, false),
        release("v9.0", false, false),
        release("v9.0.0/../../x", false, false),
    ];
    for (n, reply) in replies.into_iter().enumerate() {
        let server = serve(reply);
        let state = UpdateState::new(&server.url);
        let status = run(&store, &state, false);
        assert_eq!(
            serde_json::to_value(&status).unwrap(),
            json!({"status": "unknown", "version": Value::Null, "url": Value::Null}),
            "reply {n}"
        );
        // Not kept: the next call asks again.
        run(&store, &state, false);
        assert_eq!(server.seen().len(), 2, "reply {n}");
    }
    assert!(target.seen().is_empty(), "a redirect was followed");
}

#[test]
fn a_refused_or_hanging_server_is_unknown_within_the_limit() {
    let (_h, store) = open_host("updates-hang");
    let closed = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", l.local_addr().unwrap())
    };
    assert_eq!(
        run(&store, &UpdateState::new(&closed), false).status,
        "unknown"
    );
    // Accepted by the system, never answered.
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let state = UpdateState::new(&format!("http://{}", silent.local_addr().unwrap()));
    let start = Instant::now();
    assert_eq!(run(&store, &state, false).status, "unknown");
    let took = start.elapsed();
    assert!(
        took >= Duration::from_secs(4) && took < Duration::from_secs(9),
        "{took:?}"
    );
}
